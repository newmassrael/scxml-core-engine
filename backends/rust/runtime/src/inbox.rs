// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The inbox of an engine: the one part of it that a thread which does not own
//! the engine may use (docs/adr/0084, ARCHITECTURE.md "Engine Threading").
//!
//! What may be posted is closed ([`InboxInput`]). Each input carries what the
//! owner-thread operation of the same name takes, and the owner applies it by
//! calling that operation, at its next macrostep boundary, before the external
//! queue is consulted, in the order the inbox took the posts. A posted input and
//! a direct call therefore cannot differ in what they do.
//!
//! One inbox per session, of the kind its profile has:
//!
//! - `EngineInbox`, the `std` profile's: the engine's own, handed out by
//!   `Engine::inbox`. Unbounded, on the standard library's channel, whose send
//!   takes no lock. A post is refused only once the engine is gone.
//! - `BoundedInbox`, the bare-metal profile's: declared by the deployment in a
//!   `static`, of the capacity it names, and handed to the engine with
//!   `Engine::attach_inbox`. A post to a full one is refused. It is present
//!   with the crate's `bounded-inbox` feature, which `std` asks for, on every
//!   target with compare-and-swap of 32 bits and of a pointer, so a bare-metal
//!   crate that names the feature still compiles in a build that turns `std`
//!   on (docs/adr/0053). A bare-metal build that names neither feature has no
//!   inbox to drain, and its engine carries no drain: no field for an inbox,
//!   no call at a macrostep boundary and none before an external enqueue.
//!
//! An engine holds one of the two, never both (`SessionInbox`). Two inboxes
//! drained one after the other would apply a post to the second ahead of an
//! earlier post to the first, though the two posts did not overlap in time,
//! and the door promises the order the posts linearized in
//! (docs/formal/InboxService.tla; docs/adr/0147, D1). The `std` profile has
//! `BoundedInbox` only so that a bare-metal crate's code compiles and runs in a
//! build that unifies `std` in (docs/adr/0053), and a session such code
//! attaches one to has that one alone: `Engine::inbox` and
//! `Engine::attach_inbox` each refuse a session that holds the other kind.
//!
//! A refused post gives its input back ([`InboxRefusal`]), so nothing posted is
//! dropped without the poster being told.
//!
//! What the owner decides when it drains (whether a drain begins, one at a
//! time; how many inputs it takes from the inbox; whether an event of its own
//! waits for a drain) is the submodule `drain`'s, a value with a
//! transition function that Verus proves refines the owner's actions of
//! `docs/formal/EngineInbox.tla` (docs/adr/0147, D4). The engine moves the
//! inputs, through the channel and the ring here, and decides none of it.
//!
//! Every session of a tree has its own `std` inbox, a child's as well as the
//! root's, and the tree keeps one waker and, once a second session joins it,
//! one directory of them (`TreeInboxes`; ARCHITECTURE.md "Engine Threading",
//! item 3). An input that names another session of the tree is posted
//! straight to that session's inbox when it is posted, and each session
//! applies its own inbox. A tree of one session keeps no directory, and a
//! program none of whose trees holds a second session links none of its code.
//!
//! A `std` inbox holds what was posted without the machine's types
//! (`HeldInput`): an external event as the number and fields the external
//! queue holds it by, with its payload beside it when the machine's events
//! carry one. So the channel, the code that takes from it and the code that
//! drops what it still holds are compiled once for every machine of a
//! program, not once for each, and the tree's directory holds every
//! session's inbox as one type.
//!
//! Neither inbox closes when a run ends. A post taken after the run reached a
//! top-level final state, or was stopped, is applied where the owner next
//! reaches the end of its loop, as the direct call made at that moment would
//! be: an external event is counted with the machine's unseen events
//! (`EngineState::unseen_external_events`), and an ending finds its invocation over.
//! A closing gate would need the owner to wait for the posts in flight to
//! finish, which a bare-metal owner sharing one core with its posters cannot
//! do.
//!
//! A Mesh delivery is not an input here. The Rust Mesh endpoint and a child
//! session's router hold what arrives until the owner pulls it
//! (`EngineState::apply_mesh_calls`, the endpoint crate's `apply_to`), so no Mesh
//! delivery has a caller on another thread, and the set is the inputs that
//! have one.

// The owner's decisions in a drain, proved by Verus: only in a build that has
// an inbox to drain, as the engine's drain is.
#[cfg(any(feature = "std", feature = "bounded-inbox"))]
pub(crate) mod drain;

// The queue of `BoundedInbox`, present where it is.
#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
mod ring;

/// docs/adr/0147, D5: where a test preempts a post to a `BoundedInbox`.
#[cfg(all(
    feature = "inbox-preemption",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
pub use ring::preemption::preempt_next_post;

#[cfg(feature = "std")]
use std::any::Any;
#[cfg(feature = "std")]
use std::collections::HashMap;
#[cfg(feature = "std")]
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

#[cfg(any(
    feature = "std",
    all(
        feature = "bounded-inbox",
        target_has_atomic = "32",
        target_has_atomic = "ptr"
    )
))]
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::event::{EventMetadata, EventWithMetadata};
#[cfg(any(
    feature = "std",
    all(
        feature = "bounded-inbox",
        target_has_atomic = "32",
        target_has_atomic = "ptr"
    )
))]
use crate::hal::Hal;
#[cfg(feature = "std")]
use crate::helpers::event_queue::QueuedEvent;
use crate::policy::StatePolicy;

/// One input a thread that does not own an engine may post to its inbox.
///
/// `E` is the machine's event type and `D` its payload type; [`InboxInputOf`]
/// names the input of a machine by its policy. Marked `non_exhaustive` because
/// the `std` profile adds arms the bare-metal profile does not have.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum InboxInput<E, D = ()> {
    /// An external event, applied with `EngineState::raise_external_with_meta`.
    /// [`InboxInput::external`] builds the one `EngineState::raise_external` raises.
    ExternalEvent(EventWithMetadata<E, D>),
    /// An external event named by text, applied with
    /// `EngineState::raise_external_by_name_with_meta`: delivered as the document's
    /// event of that name, or of the longest token prefix of it the document
    /// writes, when the input is applied, and dropped then if the document has
    /// none.
    #[cfg(feature = "std")]
    ExternalEventByName {
        /// The name the event arrived under.
        name: String,
        /// Its `_event` fields.
        metadata: EventMetadata,
    },
    /// The end of one start of a host-run invocation of a session of the
    /// tree, applied by that session with `EngineState::complete_host_invoke` or
    /// `EngineState::fail_host_invoke`. With no `session_id`, or with the id of
    /// the session whose inbox takes the post, it is that session's own; with
    /// the id of another session, [`EngineInbox::post`] posts it to that
    /// session's inbox, and refuses it when the tree does not hold that
    /// session. The token check is made when the input is applied, so an
    /// ending posted for a start that was cancelled or started again by then
    /// raises nothing, as a direct one would.
    ///
    /// A [`BoundedInbox`] reaches only the engine it is attached to: it takes
    /// an ending that names that engine's session, and refuses one that names
    /// another when it is posted.
    #[cfg(feature = "std")]
    HostInvokeEnding {
        /// The session of the tree whose invocation ends; `None` for the
        /// session whose inbox takes the post.
        session_id: Option<String>,
        /// The `type` the request named.
        processor_type: String,
        /// The invocation's id, as the request named it.
        invoke_id: String,
        /// The token the request carried.
        token: u64,
        /// `true` for a completion (`done.invoke`), `false` for a failure
        /// (`error.invoke`).
        done: bool,
        /// `_event.data` of the event the ending raises.
        data: String,
        /// `_event.origin` and `_event.origintype` of that event, in the
        /// host's own terms (docs/adr/0090, section 2); `None` for a host
        /// that names no party.
        origin: Option<crate::EventOrigin>,
        /// The page a call of an operation that pulls took beside its
        /// completion (docs/adr/0243, D2), which the session takes in only
        /// when the token check admits the ending; `None` for every other
        /// ending.
        pulled: Option<Box<crate::seam_call::PulledPage>>,
    },
}

/// The input of the inbox of an engine whose policy is `P`.
pub type InboxInputOf<P> = InboxInput<<P as StatePolicy>::Event, <P as StatePolicy>::Payload>;

impl<E, D: Default> InboxInput<E, D> {
    /// The external event `EngineState::raise_external(event, data)` raises, as an
    /// input: `data` as `_event.data`, and no origin (docs/adr/0090, section
    /// 3). `data` is dropped in the bare-metal profile, as that call drops it.
    pub fn external(event: E, data: &str) -> Self {
        let mut raised = EventWithMetadata::new(event);
        raised.metadata = EventMetadata::external("");
        raised.set_event_data(data);
        InboxInput::ExternalEvent(raised)
    }

    /// The external event `EngineState::raise_external_typed(event, payload)`
    /// raises, as an input: `payload` its typed data, which every reader reads
    /// and no lift reads again, and no origin (docs/adr/0090, section 3).
    pub fn external_typed(event: E, payload: D) -> Self {
        let mut raised = EventWithMetadata::new(event);
        raised.metadata = EventMetadata::external("");
        raised.payload = payload;
        InboxInput::ExternalEvent(raised)
    }

    /// The external event `EngineState::raise_external_typed_with_data(event,
    /// payload, data)` raises, as an input: `payload` its typed data, and
    /// `data` the same data on the `_event.data` wire, for a machine whose
    /// own readers read the wire too (a script engine, an autoforwarded child);
    /// no origin.
    #[cfg(feature = "std")]
    pub fn external_typed_with_data(event: E, payload: D, data: &str) -> Self {
        let mut raised = EventWithMetadata::new(event);
        raised.metadata = EventMetadata::external("");
        raised.payload = payload;
        raised.set_event_data(data);
        InboxInput::ExternalEvent(raised)
    }

    /// The external event `EngineState::raise_external_from(event, data, origin)`
    /// raises, as an input: `origin` is the pair the host names for it in its
    /// own terms, `None` for no party (docs/adr/0090, section 2).
    #[cfg(feature = "std")]
    pub fn external_from(event: E, data: &str, origin: Option<crate::EventOrigin>) -> Self {
        let mut raised = EventWithMetadata::new(event);
        raised.metadata = EventMetadata::external("");
        raised.metadata.origin = origin;
        raised.set_event_data(data);
        InboxInput::ExternalEvent(raised)
    }
}

#[cfg(feature = "std")]
impl<E, D> InboxInput<E, D> {
    /// The external event named `name`, carrying `data` as `_event.data`: what
    /// `EngineState::raise_external_by_name(name, data)` raises, as an input.
    pub fn external_by_name(name: &str, data: &str) -> Self {
        let mut metadata = EventMetadata::external("");
        metadata.data = crate::sce_string_from_str(data);
        InboxInput::ExternalEventByName {
            name: name.to_string(),
            metadata,
        }
    }

    /// `ending`, of the machine whose inbox this is when `session_id` is
    /// `None` and of that session of the tree otherwise, as an input.
    pub fn host_invoke_ending(
        session_id: Option<&str>,
        ending: crate::host_processor::HostInvokeEnding<'_>,
    ) -> Self {
        InboxInput::HostInvokeEnding {
            session_id: session_id.map(str::to_string),
            processor_type: ending.processor_type.to_string(),
            invoke_id: ending.invoke_id.to_string(),
            token: ending.token,
            done: ending.done,
            data: ending.data.to_string(),
            origin: ending.origin.cloned(),
            pulled: None,
        }
    }

    /// [`Self::host_invoke_ending`] of the completion of a call of an
    /// operation that pulls, with `page`, the page the call took
    /// (docs/adr/0243, D2).
    pub fn pulled_ending(
        session_id: Option<&str>,
        ending: crate::host_processor::HostInvokeEnding<'_>,
        page: crate::seam_call::PulledPage,
    ) -> Self {
        let mut input = Self::host_invoke_ending(session_id, ending);
        if let InboxInput::HostInvokeEnding { pulled, .. } = &mut input {
            *pulled = Some(Box::new(page));
        }
        input
    }
}

/// Why an inbox did not take a post. The input comes back, so the poster
/// decides what becomes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboxRefusal<I> {
    /// A bounded inbox held its capacity.
    Full(I),
    /// The engine the inbox belonged to is gone, so nothing would apply it.
    EngineGone(I),
    /// The input names a session the tree does not hold: it was never
    /// started, or it has ended. Nothing in the tree would apply it.
    UnknownSession(I),
}

impl<I> InboxRefusal<I> {
    /// The input the inbox did not take.
    pub fn into_inner(self) -> I {
        match self {
            InboxRefusal::Full(input)
            | InboxRefusal::EngineGone(input)
            | InboxRefusal::UnknownSession(input) => input,
        }
    }

    /// The same refusal, its input made into what `f` answers of it: a poster
    /// that has no use for the input it posted keeps the reason alone.
    pub fn map<J>(self, f: impl FnOnce(I) -> J) -> InboxRefusal<J> {
        match self {
            InboxRefusal::Full(input) => InboxRefusal::Full(f(input)),
            InboxRefusal::EngineGone(input) => InboxRefusal::EngineGone(f(input)),
            InboxRefusal::UnknownSession(input) => InboxRefusal::UnknownSession(f(input)),
        }
    }
}

/// Why the post of an event that holds the slot of its frame was not taken
/// (docs/adr/0111, D4, as amended 2026-12-09): the event of a row of a link
/// that receives into its receive pool, whose record views the frame where
/// the pool's slot holds it. Whichever it says, nothing is held once the post
/// returns: the record the post made is dropped, and its views with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramePostRefusal {
    /// The inbox did not take the post, for the reason it says.
    Inbox(InboxRefusal<()>),
    /// The event's record could not be made over the frame: the index names
    /// no slot the pool holds lent, or a text or a byte string of the value
    /// does not lie in that slot, as one decoded from other bytes does not.
    Unfit,
}

/// What an engine drains at each macrostep boundary: an inbox seen from its
/// owner. Only with the crate's `bounded-inbox` feature, whose
/// `BoundedInbox` is the one inbox an engine is handed this way.
#[cfg(feature = "bounded-inbox")]
pub(crate) trait InboxSource<I> {
    /// The oldest input posted and not yet taken, if any.
    fn take(&self) -> Option<I>;
    /// How many inputs one boundary takes at most, so posters that never stop
    /// cannot hold the owner at a boundary.
    fn per_boundary(&self) -> usize;
    /// The token the next host-run start of an engine attached to this inbox
    /// receives, once `next`, the one the asking engine would give, is
    /// counted: the greatest such token any engine attached to it has asked
    /// with. The inbox outlives the engine it is attached to, and an ending it
    /// took for one engine is applied by the engine attached to it next, which
    /// refuses it by the token check only while no start is given that token
    /// again (docs/adr/0084, D2).
    #[cfg(feature = "std")]
    fn host_invoke_tokens_from(&self, next: u64) -> u64;
}

/// An inbox a deployment declared in a `static` and attached to the engine
/// whose policy is `P`, as the engine holds it.
#[cfg(feature = "bounded-inbox")]
pub(crate) type AttachedInbox<P> = &'static (dyn InboxSource<InboxInputOf<P>> + Sync);

/// The one inbox of a session, as its engine holds it (docs/adr/0084, D2;
/// docs/adr/0147, D1): its own, in the `std` profile, or one a deployment
/// declared and attached. One value of one type, so an engine cannot hold two,
/// whose drains one after the other would take two posts that did not overlap
/// in time out of the order they linearized in. Which kind a session holds is
/// fixed by the first of the two doors its host takes (`Engine::inbox`,
/// `Engine::attach_inbox`), and the other door then refuses; attaching again
/// replaces an attached one. The bare-metal profile has the attached kind
/// alone.
#[cfg(any(feature = "std", feature = "bounded-inbox"))]
pub(crate) enum SessionInbox<P: StatePolicy> {
    /// The session's own, in the `std` profile: made by the first
    /// `Engine::inbox` call, or when the session joins its parent's tree.
    #[cfg(feature = "std")]
    Owned(OwnedInbox),
    /// One a deployment declared in a `static` and handed to
    /// `Engine::attach_inbox`.
    // Made only by `Engine::attach_inbox`, which a target without
    // compare-and-swap of 32 bits and of a pointer does not have, since it has
    // no `BoundedInbox` to attach.
    #[cfg(feature = "bounded-inbox")]
    #[cfg_attr(
        not(all(target_has_atomic = "32", target_has_atomic = "ptr")),
        allow(dead_code)
    )]
    Attached(AttachedInbox<P>),
}

#[cfg(feature = "std")]
impl<P: StatePolicy> SessionInbox<P> {
    /// The session's own inbox, when that is the one it holds.
    pub(crate) fn owned(&self) -> Option<&OwnedInbox> {
        match self {
            SessionInbox::Owned(owned) => Some(owned),
            SessionInbox::Attached(_) => None,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────
// The std profile: each session's own inbox, unbounded, and the tree's
// directory of them
// ─────────────────────────────────────────────────────────────────────

/// A waker a host installs on an engine's inbox (`EngineInbox::wake_with`),
/// called on the posting thread after each post the inbox took.
#[cfg(feature = "std")]
pub type InboxWaker = Arc<dyn Fn() + Send + Sync>;

/// The inboxes of one tree of sessions in the `std` profile (ARCHITECTURE.md
/// "Engine Threading", item 3): the tree's one waker, and, once a second
/// session joins the tree, a directory from the id of each of its sessions to
/// that session's inbox, which any thread may read.
///
/// The engine the host built makes it, and a parent hands its own to each
/// child it starts or resumes, before the child's first macrostep
/// ([`EngineState::share_tree_inboxes_with`]). That hand-over opens the
/// directory: from then on it names the parent's inbox, once the parent has
/// one, and every inbox made in the tree or joining it (docs/adr/0084, D2 as
/// amended at step 10), so a post naming any session of the tree reaches it; a
/// child leaves when it ends ([`Engine::leave_tree_inboxes`]), and an inbox
/// whose engine is gone is named no longer. A tree no second session joins
/// opens no directory, and a post through it naming another session is
/// refused as naming one the tree does not hold, as its directory would refuse
/// it; a program none of whose trees is joined links none of the directory's
/// code (docs/adr/0084, "Decided while making a tree of one session cost
/// nothing for a directory"). Opaque: the generated parent only passes it on.
///
/// [`EngineState::share_tree_inboxes_with`]: crate::EngineState::share_tree_inboxes_with
/// [`Engine::leave_tree_inboxes`]: crate::Engine::leave_tree_inboxes
#[cfg(feature = "std")]
#[derive(Clone, Default)]
pub struct TreeInboxes(Arc<TreeShared>);

/// What every handle of [`TreeInboxes`] shares.
#[cfg(feature = "std")]
#[derive(Default)]
struct TreeShared {
    /// What `EngineInbox::wake_with` installed, through the handle of any
    /// session of the tree: a post to any of them wakes the tree's one owner.
    waker: Mutex<Option<InboxWaker>>,
    /// The tree's directory, opened when a second session joins the tree
    /// ([`TreeInboxes::open_with`], [`OwnedInbox::join`]) and never before.
    /// A trait object made in that one place: the code that enters a session,
    /// looks one up and removes one is reached through it alone, so a program
    /// in which no tree is joined does not link it.
    directory: OnceLock<Box<dyn SessionDirectory>>,
    /// How many inputs the sessions of the tree have taken from their inboxes,
    /// counted round ([`TreeInboxes::count_taken`]).
    taken: AtomicUsize,
}

/// The directory of a tree, from the id of each of its sessions to that
/// session's inbox, as the tree's handles use it once it is open.
#[cfg(feature = "std")]
trait SessionDirectory: Send + Sync {
    /// The session whose inbox `shared` is, is in the tree from now on: the
    /// directory names that inbox under the session's id.
    fn enter(&self, shared: &Arc<Shared>);

    /// The inbox `shared` leaves the directory, if the directory still names
    /// it: a session that has left already, or whose id another inbox took
    /// since, is left as it is.
    fn leave_if_named(&self, shared: &Arc<Shared>);

    /// Session `session_id` has ended: a post naming it is refused from now
    /// on, and none is pushed onto its inbox once this returns.
    fn remove(&self, session_id: &str);

    /// Push `held`, an input of session `session_id` with its address
    /// resolved, onto that session's inbox; `held` back when the directory
    /// does not name the session or the engine of the inbox it names is gone,
    /// a session the tree holds no longer either way.
    // The refusal hands the input back, as `Shared::push` does.
    #[allow(clippy::result_large_err)]
    fn post_to(&self, session_id: &str, held: HeldInput) -> Result<(), HeldInput>;
}

/// The sessions a directory names: each one's inbox, by the session's id.
#[cfg(feature = "std")]
type Directory = HashMap<String, Weak<Shared>>;

/// The one [`SessionDirectory`]. It names an inbox without holding it, so an
/// inbox and the tree it is in do not hold each other: the inbox is freed with
/// its engine and the last handle to it, whether or not it left, and the
/// engine leaves nothing for its drop to do in the tree.
#[cfg(feature = "std")]
#[derive(Default)]
struct NamedInboxes(Mutex<Directory>);

#[cfg(feature = "std")]
impl NamedInboxes {
    /// The sessions it names. A post naming one pushes onto its inbox with
    /// this held, and a session leaves with this held, so no post reaches the
    /// inbox of a session once it has left.
    fn named(&self) -> MutexGuard<'_, Directory> {
        // A poster that panicked left the directory as it was.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(feature = "std")]
impl SessionDirectory for NamedInboxes {
    fn enter(&self, shared: &Arc<Shared>) {
        self.named()
            .insert(shared.session_id.clone(), Arc::downgrade(shared));
    }

    fn leave_if_named(&self, shared: &Arc<Shared>) {
        let mut named = self.named();
        if named
            .get(&shared.session_id)
            .is_some_and(|inbox| core::ptr::eq(inbox.as_ptr(), Arc::as_ptr(shared)))
        {
            named.remove(&shared.session_id);
        }
    }

    fn remove(&self, session_id: &str) {
        self.named().remove(session_id);
    }

    #[allow(clippy::result_large_err)]
    fn post_to(&self, session_id: &str, held: HeldInput) -> Result<(), HeldInput> {
        let named = self.named();
        // An inbox whose engine is gone is named no longer: nothing holds it
        // any more and it does not upgrade, or a handle still does and the
        // push finds the owner's half of its channel gone.
        match named.get(session_id).and_then(Weak::upgrade) {
            Some(inbox) => inbox.push(held),
            None => Err(held),
        }
    }
}

/// Why a post did not reach the session it was posted for.
#[cfg(feature = "std")]
enum TreeRefusal {
    /// The tree does not hold the session.
    UnknownSession,
    /// The session's engine is gone.
    EngineGone,
}

#[cfg(feature = "std")]
impl TreeInboxes {
    /// The tree's directory, if a second session has joined the tree.
    fn directory(&self) -> Option<&dyn SessionDirectory> {
        self.0.directory.get().map(|directory| &**directory)
    }

    /// The tree's directory, opened now if no second session had joined the
    /// tree, and whether this call opened it.
    fn open(&self) -> (&dyn SessionDirectory, bool) {
        let mut opened = false;
        let directory = self.0.directory.get_or_init(|| {
            opened = true;
            Box::<NamedInboxes>::default()
        });
        (&**directory, opened)
    }

    /// The session that holds this tree hands it to a second session: the
    /// directory opens, if it was not open, and names `own`, that session's
    /// inbox, if it has made one. An inbox made in the tree after is entered
    /// when it is made ([`OwnedInbox::new`]), and one that joins it when it
    /// joins ([`OwnedInbox::join`]).
    pub(crate) fn open_with(&self, own: Option<&OwnedInbox>) {
        let (directory, opened) = self.open();
        if let (true, Some(own)) = (opened, own) {
            directory.enter(&own.shared);
        }
    }

    /// Session `session_id` has ended: a post naming it is refused from now
    /// on, and none is pushed onto its inbox once this returns. A tree that
    /// opened no directory names no session to refuse.
    pub(crate) fn remove(&self, session_id: &str) {
        if let Some(directory) = self.directory() {
            directory.remove(session_id);
        }
    }

    /// Push `held`, an input of session `session_id` with its address
    /// resolved, onto that session's inbox; `held` back when the tree does not
    /// hold the session, which a tree no second session joined never does.
    // The refusal hands the input back, as `Shared::push` does.
    #[allow(clippy::result_large_err)]
    fn post_to(&self, session_id: &str, held: HeldInput) -> Result<(), HeldInput> {
        match self.directory() {
            Some(directory) => directory.post_to(session_id, held),
            None => Err(held),
        }
    }

    /// A session of the tree took `inputs` more inputs from its inbox.
    pub(crate) fn count_taken(&self, inputs: usize) {
        self.0.taken.fetch_add(inputs, Ordering::AcqRel);
    }

    /// How many inputs the sessions of the tree have taken from their inboxes,
    /// counted round: two readings that differ had an input taken between them.
    pub(crate) fn taken(&self) -> usize {
        self.0.taken.load(Ordering::Acquire)
    }

    fn install_waker(&self, waker: Option<InboxWaker>) {
        *self.0.waker.lock().unwrap_or_else(PoisonError::into_inner) = waker;
    }

    /// Call the installed waker, if there is one, on this thread.
    fn wake(&self) {
        let waker = self
            .0
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(waker) = waker {
            (*waker)();
        }
    }
}

/// What a session's own inbox holds in the `std` profile: an [`InboxInput`]
/// without the machine's types, and with its address resolved, so what
/// it holds is its own session's and the owner applies it without reading
/// whose it is.
#[cfg(feature = "std")]
pub(crate) enum HeldInput {
    /// [`InboxInput::ExternalEvent`].
    ExternalEvent {
        /// The event as the external queue holds it: its number, its
        /// `_event` fields and its target.
        queued: QueuedEvent,
        /// Its typed payload, for a machine whose events carry one; `None`
        /// for one whose payload type has no size, `()` among them.
        payload: Option<Box<dyn Any + Send>>,
    },
    /// [`InboxInput::ExternalEventByName`].
    ExternalEventByName {
        /// The name the event arrived under.
        name: String,
        /// Its `_event` fields.
        metadata: EventMetadata,
    },
    /// [`InboxInput::HostInvokeEnding`] of the inbox's own session.
    HostInvokeEnding(HeldEnding),
}

/// The end of one start of a host-run invocation as an inbox holds it: what
/// [`HostInvokeEnding`](crate::host_processor::HostInvokeEnding) borrows,
/// owned.
#[cfg(feature = "std")]
pub(crate) struct HeldEnding {
    processor_type: String,
    invoke_id: String,
    token: u64,
    done: bool,
    data: String,
    origin: Option<crate::EventOrigin>,
    pulled: Option<Box<crate::seam_call::PulledPage>>,
}

#[cfg(feature = "std")]
impl HeldEnding {
    /// The page a call of an operation that pulls took beside the ending,
    /// taken out of it (docs/adr/0243, D2).
    pub(crate) fn take_pulled(&mut self) -> Option<Box<crate::seam_call::PulledPage>> {
        self.pulled.take()
    }

    /// The ending, as the owner-thread operations take it.
    pub(crate) fn as_ending(&self) -> crate::host_processor::HostInvokeEnding<'_> {
        crate::host_processor::HostInvokeEnding {
            processor_type: &self.processor_type,
            invoke_id: &self.invoke_id,
            token: self.token,
            done: self.done,
            data: &self.data,
            origin: self.origin.as_ref(),
        }
    }
}

#[cfg(feature = "std")]
impl HeldInput {
    /// `input`, posted to the inbox of an engine whose policy is `P`, as the
    /// inbox holds it, and the session an ending names, which the post
    /// resolves: `None` for every other input.
    fn of<P: StatePolicy>(input: InboxInputOf<P>) -> (Self, Option<String>)
    where
        P::Payload: Send,
    {
        match input {
            InboxInput::ExternalEvent(EventWithMetadata {
                event,
                payload,
                metadata,
                target,
            }) => {
                let payload: Option<Box<dyn Any + Send>> =
                    if core::mem::size_of::<P::Payload>() == 0 {
                        None
                    } else {
                        Some(Box::new(payload))
                    };
                let queued = QueuedEvent {
                    event: P::event_id(event),
                    metadata,
                    target,
                };
                (HeldInput::ExternalEvent { queued, payload }, None)
            }
            InboxInput::ExternalEventByName { name, metadata } => {
                (HeldInput::ExternalEventByName { name, metadata }, None)
            }
            InboxInput::HostInvokeEnding {
                session_id,
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            } => (
                HeldInput::HostInvokeEnding(HeldEnding {
                    processor_type,
                    invoke_id,
                    token,
                    done,
                    data,
                    origin,
                    pulled,
                }),
                session_id,
            ),
        }
    }

    /// The input this was made from by [`of`](Self::of), with the session
    /// `session_id` an ending named: what a refused post hands back.
    fn into_input<P: StatePolicy>(self, session_id: Option<String>) -> InboxInputOf<P> {
        match self {
            HeldInput::ExternalEvent { queued, payload } => {
                let QueuedEvent {
                    event,
                    metadata,
                    target,
                } = queued;
                InboxInput::ExternalEvent(EventWithMetadata {
                    event: P::event_of(event),
                    payload: payload_of(payload),
                    metadata,
                    target,
                })
            }
            HeldInput::ExternalEventByName { name, metadata } => {
                InboxInput::ExternalEventByName { name, metadata }
            }
            HeldInput::HostInvokeEnding(HeldEnding {
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            }) => InboxInput::HostInvokeEnding {
                session_id,
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            },
        }
    }
}

/// The payload of type `D` an inbox held for an external event: what
/// [`HeldInput::of`] boxed, or `D`'s default for a type with no size, whose
/// value the inbox did not hold.
///
/// # Panics
///
/// When `payload` holds a value of another type: an inbox takes external
/// events only through its own engine's handle, whose policy names `D`.
#[cfg(feature = "std")]
pub(crate) fn payload_of<D: Default + 'static>(payload: Option<Box<dyn Any + Send>>) -> D {
    payload.map_or_else(D::default, |held| {
        *held
            .downcast::<D>()
            .expect("an inbox holds the payload of another machine's events")
    })
}

/// What a session's inbox and every handle to it share.
#[cfg(feature = "std")]
struct Shared {
    /// The channel's sending half. `Sync`, so every handle posts through this
    /// one without a lock.
    sender: mpsc::Sender<HeldInput>,
    /// Posts taken and not yet taken off by the owner: what a boundary drains,
    /// read once when it is reached.
    held: AtomicUsize,
    /// The id of the session whose inbox this is.
    session_id: String,
    /// The tree the session is in now: a child resumed with its parent is
    /// moved to the tree of the parent's host when that parent is
    /// ([`OwnedInbox::join`]).
    tree: Mutex<TreeInboxes>,
    /// The book of the session's link tables, which the engine writes and a
    /// post of an event of a link's row reads (docs/adr/0111, amendment of
    /// 2026-12-14).
    links: Arc<crate::link_table::ListenerBook>,
}

#[cfg(feature = "std")]
impl Shared {
    /// Push `input` onto the channel; the input back when the owner's half of
    /// it is gone with the engine.
    // The refusal hands the input back, as `std::sync::mpsc`'s `SendError`
    // does, so the poster's refusal can give the caller its own input.
    #[allow(clippy::result_large_err)]
    fn push(&self, input: HeldInput) -> Result<(), HeldInput> {
        self.sender.send(input).map_err(|refused| refused.0)?;
        self.held.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// The tree the session is in now.
    fn tree(&self) -> TreeInboxes {
        self.tree
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The engine's own hold on its inbox in the `std` profile: the receiving half
/// of the channel, which only the owner reads, and what the handles share.
/// Dropped with the engine, which is what refuses a post made after it. It has
/// no drop of its own: a tree's directory names it without holding it
/// (`NamedInboxes`), so dropping it drops its two fields and reaches no tree.
///
/// Of no machine's types, so every engine of a program holds the same type
/// here and its code exists once.
#[cfg(feature = "std")]
pub(crate) struct OwnedInbox {
    shared: Arc<Shared>,
    receiver: mpsc::Receiver<HeldInput>,
}

#[cfg(feature = "std")]
impl OwnedInbox {
    /// An empty inbox of session `session_id`, in `tree`. Once a second
    /// session has joined the tree, its directory names this inbox from now on
    /// (docs/adr/0084, D2 as amended at step 10): a post through the directory
    /// that names the session, the root as well as a child, reaches it. A tree
    /// no second session has joined keeps no directory, and names the inbox
    /// when one joins ([`TreeInboxes::open_with`]). `links` is the book of the
    /// session's link tables, which a post of an event of a link's row reads.
    pub(crate) fn new(
        session_id: &str,
        tree: TreeInboxes,
        links: Arc<crate::link_table::ListenerBook>,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let shared = Arc::new(Shared {
            sender,
            held: AtomicUsize::new(0),
            session_id: session_id.to_string(),
            tree: Mutex::new(tree.clone()),
            links,
        });
        if let Some(directory) = tree.directory() {
            directory.enter(&shared);
        }
        Self { shared, receiver }
    }

    /// Put this inbox in `tree`, which another session handed this one: its
    /// session is in that tree from now on, and the tree's directory, open
    /// from now on if it was not, names this inbox under the session's id. The
    /// tree it was in before names it no longer.
    pub(crate) fn join(&self, tree: &TreeInboxes) {
        let previous = core::mem::replace(
            &mut *self
                .shared
                .tree
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            tree.clone(),
        );
        if let Some(directory) = previous.directory() {
            directory.leave_if_named(&self.shared);
        }
        tree.open().0.enter(&self.shared);
    }

    /// The oldest input posted and not yet taken, if any.
    pub(crate) fn take(&self) -> Option<HeldInput> {
        let input = self.receiver.try_recv().ok()?;
        self.shared.held.fetch_sub(1, Ordering::AcqRel);
        Some(input)
    }

    /// How many inputs one boundary takes at most: what the inbox held when
    /// the boundary was reached, so a post made while the owner applies these
    /// waits for the next boundary.
    pub(crate) fn per_boundary(&self) -> usize {
        self.shared.held.load(Ordering::Acquire)
    }
}

/// The handle a thread that does not own an engine posts to its inbox through
/// (`Engine::inbox`), in the `std` profile.
///
/// `Send` and `Sync`: what it posts is held without the machine's types.
/// Posting an external event asks the machine's payload type to be `Send`,
/// which a generated machine's is. Cheap to clone, and every clone names the
/// same inbox. It stays valid after the engine is gone, and its posts are
/// refused from then on.
#[cfg(feature = "std")]
pub struct EngineInbox<P: StatePolicy> {
    shared: Arc<Shared>,
    machine: core::marker::PhantomData<fn() -> P>,
}

#[cfg(feature = "std")]
impl<P: StatePolicy> Clone for EngineInbox<P> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            machine: core::marker::PhantomData,
        }
    }
}

#[cfg(feature = "std")]
impl<P: StatePolicy> EngineInbox<P> {
    /// A handle to `owned`, the inbox of an engine whose policy is `P`.
    pub(crate) fn of(owned: &OwnedInbox) -> Self {
        Self {
            shared: Arc::clone(&owned.shared),
            machine: core::marker::PhantomData,
        }
    }

    /// What the book of the engine's link tables says of the instance of the
    /// link at `kind`, its position in [`StatePolicy::LINK_KINDS`], that
    /// `handle` names, read from this thread (docs/adr/0111, amendment of
    /// 2026-12-14): `Some` of the name of the listener the host accepted it on,
    /// or of none for an instance the machine dialed; none where the entry was
    /// opened for another instance since, or never. What the coupling a
    /// generation writes asks of a link that names its listeners where it
    /// posts an event of the link, as the engine's own receive asks the engine
    /// ([`crate::EngineState::link_listening`]).
    pub fn link_listening(
        &self,
        kind: usize,
        handle: sce_portable_bytes::SlotIndex,
    ) -> Option<Option<&'static str>> {
        self.shared.links.listening(kind, handle)
    }

    /// Post `input`. Taken unless its engine is gone, and then the owner
    /// applies it at its next macrostep boundary. After a post the inbox took,
    /// the policy's HAL is woken (`Hal::wake`) and then the waker installed
    /// with [`wake_with`](Self::wake_with), both on this thread.
    ///
    /// An ending that names another session of the tree
    /// ([`InboxInput::HostInvokeEnding`]) is posted to that session's inbox
    /// now, through the tree's directory, and that session applies it at its
    /// own boundary or before an event of its own joins its external queue
    /// (ARCHITECTURE.md "Engine Threading", items 3 and 4). It wakes the same
    /// owner: one waker serves the whole tree.
    ///
    /// # Errors
    ///
    /// [`InboxRefusal::EngineGone`], with the input, when the engine of the
    /// session it is for was dropped; [`InboxRefusal::UnknownSession`] when it
    /// names a session the tree does not hold, never started or ended.
    // The refusal hands the caller's input back, as `std::sync::mpsc`'s
    // `SendError` does, so its size is the machine's event and payload types',
    // not this crate's to box; the bounded inbox beside this one has no
    // allocator to box it with.
    #[allow(clippy::result_large_err)]
    pub fn post(&self, input: InboxInputOf<P>) -> Result<(), InboxRefusal<InboxInputOf<P>>>
    where
        P::Payload: Send,
    {
        let tree = self.shared.tree();
        let (held, session_id) = HeldInput::of::<P>(input);
        // The address of an ending is resolved now, not when it is drained
        // (ARCHITECTURE.md "Engine Threading", item 3): this session's own, or
        // one that names no session, goes onto this inbox without it, another
        // session's onto that session's inbox.
        let posted = match session_id.as_deref() {
            Some(other) if other != self.shared.session_id => tree
                .post_to(other, held)
                .map_err(|held| (TreeRefusal::UnknownSession, held)),
            _ => self
                .shared
                .push(held)
                .map_err(|held| (TreeRefusal::EngineGone, held)),
        };
        if let Err((refusal, held)) = posted {
            let input = held.into_input::<P>(session_id);
            return Err(match refusal {
                TreeRefusal::UnknownSession => InboxRefusal::UnknownSession(input),
                TreeRefusal::EngineGone => InboxRefusal::EngineGone(input),
            });
        }
        <P::Hal as Hal>::wake();
        tree.wake();
        Ok(())
    }

    /// Install `waker`, called on the posting thread after each post the inbox
    /// took, so a host that drives the engine itself (`step`, `tick`) learns
    /// there is something to apply. `None` removes it. One waker per tree:
    /// installing through any handle replaces what any handle installed, and
    /// a post to any session of the tree calls it.
    ///
    /// The policy's HAL is woken as well; this is for a host whose machine's
    /// HAL it does not choose, as a generated `std` machine's is
    /// [`StdHal`](crate::StdHal), whose wake does nothing.
    pub fn wake_with(&self, waker: Option<InboxWaker>) {
        self.shared.tree().install_waker(waker);
    }
}

// ─────────────────────────────────────────────────────────────────────
// The bare-metal profile: an inbox the deployment declares, bounded
// ─────────────────────────────────────────────────────────────────────

/// An inbox of `N` inputs that a deployment declares in a `static` and hands
/// to the engine whose policy is `P` with `Engine::attach_inbox`: the bare-metal
/// profile's door for an interrupt handler or another task, with the crate's
/// `bounded-inbox` feature. Present in the `std` profile too, which asks for
/// that feature, as every name of the bare-metal profile is (docs/adr/0053).
///
/// ```ignore
/// static INBOX: BoundedInbox<MachinePolicy, 8, BoardHal> = BoundedInbox::new();
///
/// engine.attach_inbox(&INBOX);
/// // in an interrupt handler:
/// let _ = INBOX.post(InboxInput::external(MachineEvent::ButtonPressed, ""));
/// ```
///
/// `N` is a power of two from 2 to 128; another value fails to compile where the
/// `static` is declared. The queue (the submodule `ring`) keeps the inputs in
/// `N` slots and their order in a ring of slot indices, where a post claims
/// and fills its place in one compare-and-swap: a post takes no lock, so an
/// interrupt handler may post, and the owner's take never waits for a post,
/// whatever the post is doing, so a poster the owner preempts on its own core
/// does not stop it. A post that returned is never left behind an event of the
/// owner's own, and a post still being written when the owner drains holds its
/// slot and no place in the order, so it is taken by a later drain once it
/// returns (docs/adr/0147, D1 and D5). The owner takes at most `N` inputs at
/// one boundary. A post is refused only when every slot holds an input, one
/// the owner is reading out or one a post is still writing.
///
/// `W` is the HAL whose `Hal::wake` a post the inbox took calls, on the posting
/// thread: the waker the deployment installs. A generated bare-metal machine's
/// own HAL is `NoOpHal`, whose wake stops the program, so the deployment names
/// its board's HAL here.
///
/// What the queue still holds is dropped with it. In a `static`, which is what
/// it is for, it is never dropped.
#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
pub struct BoundedInbox<P: StatePolicy, const N: usize, W> {
    queue: ring::Ring<InboxInputOf<P>, N>,
    /// Posts refused because the inbox was full.
    refused: AtomicUsize,
    /// The session id of the engine this inbox is attached to, recorded by
    /// the owner in `Engine::attach_inbox`: the one session an ending posted
    /// here may name. `None` until it is attached.
    #[cfg(feature = "std")]
    session_id: Mutex<Option<String>>,
    /// The token the next host-run start of an engine attached to this inbox
    /// receives at the least: no engine attached to it has given a start this
    /// token or a later one (`InboxSource::host_invoke_tokens_from`).
    #[cfg(feature = "std")]
    host_invoke_tokens: Mutex<u64>,
    waker: core::marker::PhantomData<fn() -> W>,
}

#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
impl<P: StatePolicy, const N: usize, W: Hal> BoundedInbox<P, N, W> {
    /// An empty inbox, for a `static`.
    pub const fn new() -> Self {
        Self {
            queue: ring::Ring::new(),
            refused: AtomicUsize::new(0),
            #[cfg(feature = "std")]
            session_id: Mutex::new(None),
            #[cfg(feature = "std")]
            host_invoke_tokens: Mutex::new(0),
            waker: core::marker::PhantomData,
        }
    }

    /// Record `session_id`, the id of the engine this inbox is attached to
    /// now, so a post resolves an ending's address against it.
    #[cfg(feature = "std")]
    pub(crate) fn attached_to(&self, session_id: &str) {
        *self
            .session_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(session_id.to_string());
    }

    /// `input` as this inbox holds it, its address resolved now: an ending
    /// that names the session of the engine it is attached to loses the
    /// address, as the engine's own inbox does, and one that names any other
    /// session is refused, since this inbox reaches no other session.
    #[cfg(feature = "std")]
    // As `post`: the refusal hands the caller's input back.
    #[allow(clippy::result_large_err)]
    fn addressed(
        &self,
        input: InboxInputOf<P>,
    ) -> Result<InboxInputOf<P>, InboxRefusal<InboxInputOf<P>>> {
        let (session_id, processor_type, invoke_id, token, done, data, origin, pulled) = match input
        {
            InboxInput::HostInvokeEnding {
                session_id: Some(session_id),
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            } => (
                session_id,
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            ),
            other => return Ok(other),
        };
        let own = self
            .session_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref()
            == Some(session_id.as_str());
        if own {
            Ok(InboxInput::HostInvokeEnding {
                session_id: None,
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            })
        } else {
            Err(InboxRefusal::UnknownSession(InboxInput::HostInvokeEnding {
                session_id: Some(session_id),
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            }))
        }
    }

    /// Post `input`. Taken unless the inbox holds `N` inputs, and then the
    /// owner applies it at its next macrostep boundary. After a post the inbox
    /// took, `W`'s `Hal::wake` is called on this thread.
    ///
    /// # Errors
    ///
    /// [`InboxRefusal::Full`], with the input, when the inbox holds `N` inputs;
    /// the refusal is counted ([`refused_posts`](Self::refused_posts)). In the
    /// `std` profile, [`InboxRefusal::UnknownSession`] for an ending that names
    /// a session other than that of the engine the inbox is attached to, or
    /// any session before it is attached: this inbox reaches no other session
    /// (ARCHITECTURE.md "Engine Threading", item 3).
    // The refusal hands the caller's input back, as `std::sync::mpsc`'s
    // `TrySendError` does, so its size is the machine's event and payload
    // types', not this crate's to box, and a bare-metal deployment has no
    // allocator to box it with.
    #[allow(clippy::result_large_err)]
    pub fn post(&self, input: InboxInputOf<P>) -> Result<(), InboxRefusal<InboxInputOf<P>>> {
        #[cfg(feature = "std")]
        let input = self.addressed(input)?;
        if let Err(input) = self.queue.enqueue(input) {
            self.count_refusal();
            return Err(InboxRefusal::Full(input));
        }
        W::wake();
        Ok(())
    }

    /// Count one post refused because the inbox was full, as
    /// [`post`](Self::post) counts each it refuses so. A host that drives the
    /// door's operations one at a time and decides a post as refused for room
    /// where the door's promise allows it, though this inbox had room for it
    /// then, counts the refusal it gave here (docs/adr/0178, D5), so
    /// [`refused_posts`](Self::refused_posts) reads every refusal a poster was
    /// given.
    pub fn count_refusal(&self) {
        // A count that stops at its ceiling rather than wraps to zero, which
        // would read as no refusal at all. The compare-exchange loop is the
        // saturating step every toolchain from the workspace's `rust-version`
        // on spells the same way (`fetch_update` is renamed in later ones, and
        // its new name is newer than that version).
        let mut count = self.refused.load(Ordering::Relaxed);
        while count != usize::MAX {
            match self.refused.compare_exchange_weak(
                count,
                count + 1,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(seen) => count = seen,
            }
        }
    }

    /// How many posts this inbox refused because it was full: what a poster
    /// that could not act on the refusal, an interrupt handler among them,
    /// leaves the deployment to read.
    pub fn refused_posts(&self) -> usize {
        self.refused.load(Ordering::Relaxed)
    }
}

#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
impl<P: StatePolicy, const N: usize, W: Hal> Default for BoundedInbox<P, N, W> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(all(
    feature = "bounded-inbox",
    target_has_atomic = "32",
    target_has_atomic = "ptr"
))]
impl<P: StatePolicy, const N: usize, W> InboxSource<InboxInputOf<P>> for BoundedInbox<P, N, W> {
    fn take(&self) -> Option<InboxInputOf<P>> {
        self.queue.dequeue()
    }

    fn per_boundary(&self) -> usize {
        N
    }

    #[cfg(feature = "std")]
    fn host_invoke_tokens_from(&self, next: u64) -> u64 {
        let mut tokens = self
            .host_invoke_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *tokens = (*tokens).max(next);
        *tokens
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::{HeldInput, OwnedInbox, TreeInboxes};
    use crate::event::EventMetadata;

    // docs/adr/0084, "Decided while making a tree of one session cost nothing
    // for a directory": an inbox made in a tree no second session joined opens
    // no directory, and neither does its drop nor the end of its session.
    #[test]
    fn a_tree_no_second_session_joined_keeps_no_directory() {
        let tree = TreeInboxes::default();
        let inbox = OwnedInbox::new("root", tree.clone(), Default::default());
        assert!(
            tree.directory().is_none(),
            "an inbox made in a tree of one session opened its directory"
        );
        tree.remove("root");
        drop(inbox);
        assert!(
            tree.directory().is_none(),
            "the end of the one session of a tree opened its directory"
        );
    }

    // The engine's own inbox has no drop of its own, so dropping it reaches no
    // tree. Moving the fields out of a value compiles only for a type that does
    // not implement `Drop` (E0509): this stops compiling once one is added.
    #[test]
    fn an_inbox_is_dropped_by_dropping_its_fields_alone() {
        let tree = TreeInboxes::default();
        let OwnedInbox { shared, receiver } =
            OwnedInbox::new("root", tree.clone(), Default::default());
        assert_eq!(shared.session_id, "root");
        assert!(
            receiver.try_recv().is_err(),
            "an inbox no one posted to held an input"
        );
        assert!(tree.directory().is_none());
    }

    // A second session joins: the directory opens with the inbox of the session
    // that handed the tree on, made before it opened, and names the one that
    // joined; each is named no longer once its engine is gone.
    #[test]
    fn a_joined_tree_names_the_inbox_made_before_it_opened() {
        let tree = TreeInboxes::default();
        let root = OwnedInbox::new("root", tree.clone(), Default::default());
        tree.open_with(Some(&root));
        let child = OwnedInbox::new("child", TreeInboxes::default(), Default::default());
        child.join(&tree);
        // What a post through the directory naming `session_id` is answered.
        let named = |session_id: &str| {
            tree.directory().is_some_and(|directory| {
                directory
                    .post_to(
                        session_id,
                        HeldInput::ExternalEventByName {
                            name: "ping".to_string(),
                            metadata: EventMetadata::default(),
                        },
                    )
                    .is_ok()
            })
        };
        assert!(
            named("root"),
            "the directory did not name the inbox made before it opened"
        );
        assert!(
            named("child"),
            "the directory did not name the inbox that joined it"
        );
        assert_eq!(root.per_boundary(), 1);
        drop(root);
        assert!(
            !named("root"),
            "the directory named an inbox whose engine is gone"
        );
        assert!(named("child"));
    }

    // A typed post for a machine whose own readers read the wire too carries
    // its data on both carriers, as `raise_external_typed_with_data` raises it.
    #[test]
    fn a_typed_post_with_its_data_carries_the_payload_and_the_wire() {
        match super::InboxInput::<u8, u16>::external_typed_with_data(3, 7, r#"{"n":7}"#) {
            super::InboxInput::ExternalEvent(raised) => {
                assert_eq!(raised.event, 3);
                assert_eq!(raised.payload, 7, "the typed payload rides");
                assert_eq!(
                    raised.metadata.data.as_str(),
                    r#"{"n":7}"#,
                    "the wire rides"
                );
            }
            other => panic!("posted as something other than an external event: {other:?}"),
        }
    }

    // A refusal mapped keeps its reason and holds what the map made of its input.
    #[test]
    fn a_refusal_mapped_keeps_its_reason() {
        use super::InboxRefusal;
        assert_eq!(
            InboxRefusal::Full(2).map(|n| n * 10),
            InboxRefusal::Full(20)
        );
        assert_eq!(
            InboxRefusal::EngineGone(2).map(|_| ()),
            InboxRefusal::EngineGone(())
        );
        assert_eq!(
            InboxRefusal::UnknownSession("a").map(str::len),
            InboxRefusal::UnknownSession(1)
        );
    }
}
