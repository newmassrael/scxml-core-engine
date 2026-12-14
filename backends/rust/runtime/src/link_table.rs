// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table a machine keeps of the instances of the links it imports, and the
//! dials it asks for (docs/adr/0111, D1, as amended 2026-11-28 and
//! 2026-12-06).
//!
//! A statechart that imports a link (`<sce:import kind="link" as="alias"/>`)
//! keeps a table of that link's instances, as many entries as the link's
//! `<sce:instances capacity>` declares, each indexed by a [`SlotIndex`], the
//! handle the document holds in a variable of the type `link:alias`. An
//! instance enters the table in one of two ways, and both mint its handle here:
//!
//! - **The machine asks for a dial**, `<invoke type="sce:link-dial">`, a
//!   host-run invocation of the reserved type [`DIAL_TYPE`]. The engine serves
//!   the type itself and hands each start to the dialer the host registered
//!   for the dial's link ([`EngineState::register_link_dialer`]), which makes
//!   one attempt at the one locator the dial names. The host completes it with
//!   the instance it opened ([`EngineState::complete_link_dial`]), past the
//!   token check every host-run completion passes; then, in the same call, the
//!   instance enters the table, its handle is minted, and `done.invoke.<id>` is
//!   queued with the record `sce:std/link/opened.scxml`. A completion the token
//!   check refuses (after a cancel, a deadline or a restart, or a second one)
//!   mints nothing and hands the instance back ([`Refused`]). A failure is the
//!   record `sce:std/link/dial_failed.scxml` ([`EngineState::fail_link_dial`]),
//!   and so is the dial's deadline and a table with no free entry.
//! - **The host opens it on its own** ([`EngineState::open_link`]), and the
//!   link's `<sce:opened event>` is posted with the same record. A link that
//!   names its listeners (`<sce:listeners>`, as amended 2026-12-08) is opened
//!   by [`EngineState::accept_link`], which names the listener the instance
//!   came in on, and its event carries that listener after the record's
//!   fields.
//!
//! The handle event is the instance's first event. If the macrostep that takes
//! it selects no transition, the only copy of the handle is discarded with it:
//! the engine closes the instance (`unclaimed`), tells the dialer to close what
//! it opened, posts the link's `closed`, and reports `link/unclaimed` to the
//! observer ([`EngineState::set_link_observer`]). A host's own close of an
//! instance posts `closed` too ([`EngineState::close_link`]).
//!
//! **The machine sends over an instance** (`<send type="sce:link">`, D3, as
//! amended 2026-12-08): the statement hands one value of a row of the link to
//! the instance its handle names ([`EngineState::send_link`]). The table is
//! asked first, so a stale handle sends nothing; a handle it holds is handed,
//! with the value, to the sender the host registered for the link
//! ([`EngineState::register_link_sender`]), which answers before the
//! statement ends. The value and the answer are the link's own types
//! ([`LinkSends`]), so the sender is the instance's own `send`.
//!
//! **The machine asks an instance closed** (`<sce:link-close>`, D3, as
//! amended 2026-12-14; [`EngineState::ask_link_close`],
//! [`EngineState::ask_every_link_close`]): an instance the machine may use is
//! marked asked, from then on a send over it answers stale, and the dialer the
//! host registered for the link is told ([`DialerEvent::Ask`]). The host
//! completes the ask by its close, whose `closed` carries the machine's
//! reason. The mark is the engine's and no save's.
//!
//! A saved state holds each entry's generation and whether it was open, never
//! an instance: a restore closes every entry that was open, its generation
//! advanced so each saved handle that named it is stale, and posts `closed`
//! (`restored`) behind the saved queue; a dial running at the save starts
//! again, restarted.
//!
//! Each step of the table is told to the observer as a [`LinkStep`], the
//! actions of the dial and the table `docs/formal/LinkChannel.tla` names.
//!
//! A table lives in the engine's `std` profile, which runs host-run
//! invocations and writes the JSON of the records the table's events carry.

use std::any::Any;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sce_contract_observer::{
    CloseAsk, ContractObserver, DialEnd, DoorStep, HostCause, LinkOp, LinkStep, Report,
};
use sce_portable_bytes::SlotIndex;

use crate::engine::EngineState;
use crate::host_processor::{HostInvokeEnding, HostInvokeEvent, HostInvokeResponse};
use crate::json::Value;
use crate::{EventMetadata, StatePolicy};

/// The reserved type of a dial: SCE's, served by the engine through the
/// dialer a host registers per link.
pub const DIAL_TYPE: &str = "sce:link-dial";

/// The `<param>` that hands a dial the one locator it reaches.
pub const LOCATOR_PARAM: &str = "locator";

/// A link a machine imports, as its table is made: the alias the document
/// imports it as, how many instances the table holds, and the events its
/// table posts, each where the link declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkKindShape {
    /// The alias of the `<sce:import kind="link">`.
    pub alias: &'static str,
    /// The entries of the table, the link's `<sce:instances capacity>`.
    pub capacity: u32,
    /// The event the host's own open of an instance posts, the link's
    /// `<sce:opened event>`.
    pub opened: Option<&'static str>,
    /// The event an instance's close posts, the link's `<sce:closed event>`.
    pub closed: Option<&'static str>,
}

/// A dial a document asks for: the id of its `<invoke type="sce:link-dial">`
/// and the position, among the links it imports, of the link it dials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkDial {
    /// The `<invoke>`'s id.
    pub id: &'static str,
    /// The position of its link in [`StatePolicy::LINK_KINDS`].
    pub kind: usize,
}

/// One link a machine imports, as a type: what an instance of it is typed by,
/// so the entry of one link takes no instance of another. The generated
/// machine declares one per `<sce:import kind="link">`.
pub trait LinkKind: 'static {
    /// The machine that imports it.
    type Policy: StatePolicy;
    /// Its position in the machine's [`StatePolicy::LINK_KINDS`].
    const AT: usize;
}

/// A link that names no listener: its host opens an instance of it naming
/// none ([`EngineState::open_link`]). The generated machine declares it for
/// each such link it imports.
pub trait Unlistened: LinkKind {}

/// A link that names its listeners (`<sce:listeners>`, docs/adr/0111, D1, as
/// amended 2026-12-08): its host opens an instance of it naming the one the
/// instance came in on ([`EngineState::accept_link`]). The generated machine
/// declares it for each such link it imports.
pub trait Listened: LinkKind {
    /// The machine's own enum of the link's listeners, a variant for each
    /// name the link declares, so a host names no listener the link does not.
    type Listener: Copy;
    /// The name the link declares for `listener`, which the event of the open
    /// carries it as.
    fn listener_name(listener: Self::Listener) -> &'static str;
}

/// A link a machine sends over (`<send type="sce:link">`, docs/adr/0111, D3,
/// as amended 2026-12-08), in the link's own types. The generated machine
/// declares it for each link a statement of its document sends over.
pub trait LinkSends: LinkKind {
    /// One value of a row of the link, as a send hands it to an instance: the
    /// link's own `Sent`, which borrows nothing.
    type Sent: 'static;
    /// Why an instance did not hand a value's frame to its driver: the link's
    /// own `SendError`.
    type Refused: 'static;
}

/// The sender a host registers for one link: handed the handle of an instance
/// the machine's table holds and the value a send hands it, it answers whether
/// the instance's driver took the frame.
pub type LinkSender<K> = Box<
    dyn FnMut(SlotIndex, &<K as LinkSends>::Sent) -> Result<(), <K as LinkSends>::Refused> + Send,
>;

/// A [`LinkSender`] as the engine keeps it beside the senders of the other
/// links, whose types differ: what it is, until a send of its link names it.
type HeldSender = Box<dyn Any + Send>;

/// Why a close of a link asked nothing ([`EngineState::ask_link_close`],
/// [`EngineState::ask_every_link_close`]): the host registered no dialer for
/// the link, which an ask is told to, so no one would complete it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkCloseUnserved;

/// Why a send over a link handed no frame to a driver
/// ([`EngineState::send_link`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkSendFailure<R> {
    /// The machine's table no longer holds the instance the handle names, or
    /// the machine asked it closed, so no sender was asked.
    Stale,
    /// The host registered no sender for the link.
    Unserved,
    /// The sender answered that the instance did not send, with the link's
    /// own reason.
    Refused(R),
}

/// The facts of an instance the host opened, as the record
/// `sce:std/link/opened.scxml` carries them beside its handle: its limits at
/// run time, and what the transport it was opened over is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// The length of a slot its pool lends it.
    pub slot_length: u32,
    /// The longest frame it sends.
    pub frame_limit: u32,
    /// The transport is a byte stream, so the link writes its length prefix.
    pub streamed: bool,
    /// The transport delivers what it accepts, in order and without loss, or
    /// reports the link lost.
    pub reliable: bool,
}

/// An instance of the link `K` the host opened, handed to the machine's table
/// by a dial's completion or the host's own open. Typed by its link, so it
/// enters no other link's table.
pub struct LinkInstance<K> {
    opened: Opened,
    kind: PhantomData<fn() -> K>,
}

impl<K: LinkKind> LinkInstance<K> {
    /// An instance of `K` with the facts `opened`.
    pub const fn new(opened: Opened) -> Self {
        Self {
            opened,
            kind: PhantomData,
        }
    }

    /// Its facts.
    pub const fn opened(&self) -> Opened {
        self.opened
    }
}

impl<K> core::fmt::Debug for LinkInstance<K> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LinkInstance")
            .field("opened", &self.opened)
            .finish()
    }
}

/// An instance the table did not take, handed back to the host, which closes
/// it with its driver: a completion the token check refused, or one or a
/// host's own open that found no free entry.
#[derive(Debug)]
pub struct Refused<I>(pub I);

/// Why a dial failed (`sce:std/link/dial_cause.scxml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialCause {
    /// The locator's name did not resolve.
    Unresolved,
    /// No route to the peer, or no answer from it.
    Unreachable,
    /// The peer refused the connection.
    Refused,
    /// The host does not carry the locator's scheme or one of its options.
    Unsupported,
    /// The locator cannot be read.
    InvalidLocator,
    /// The host lacked what a dial needs, the table's free entry among them.
    Resources,
    /// The dial's deadline passed: the engine's.
    Deadline,
    /// None of these.
    Other,
}

impl DialCause {
    /// The variant's name in `sce:std/link/dial_cause.scxml`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unresolved => "unresolved",
            Self::Unreachable => "unreachable",
            Self::Refused => "refused",
            Self::Unsupported => "unsupported",
            Self::InvalidLocator => "invalidLocator",
            Self::Resources => "resources",
            Self::Deadline => "deadline",
            Self::Other => "other",
        }
    }
}

/// The record a dial fails with (`sce:std/link/dial_failed.scxml`): why, and
/// whether the same locator may succeed if it is tried again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialFailed {
    cause: DialCause,
    retriable: bool,
}

impl DialFailed {
    /// A failure of `cause`, which the same locator may recover from where
    /// `retriable` says so. Whether it may is fixed for three causes: never
    /// for [`DialCause::InvalidLocator`] and [`DialCause::Unsupported`],
    /// which no second try changes, and always for [`DialCause::Deadline`];
    /// `retriable` is the host's judgement for the rest.
    pub const fn new(cause: DialCause, retriable: bool) -> Self {
        let retriable = match cause {
            DialCause::InvalidLocator | DialCause::Unsupported => false,
            DialCause::Deadline => true,
            _ => retriable,
        };
        Self { cause, retriable }
    }

    /// The failure the engine makes when a dial's deadline passes.
    pub const fn deadline() -> Self {
        Self::new(DialCause::Deadline, true)
    }

    /// Why it failed.
    pub const fn cause(self) -> DialCause {
        self.cause
    }

    /// Whether the same locator may succeed if it is tried again.
    pub const fn retriable(self) -> bool {
        self.retriable
    }

    /// The record as the `_event.data` of the dial's `error.invoke`.
    pub fn json(self) -> String {
        crate::json::write(&Value::Object(vec![
            (
                "cause".to_string(),
                Value::Text(self.cause.name().to_string()),
            ),
            ("retriable".to_string(), Value::Bool(self.retriable)),
        ]))
    }
}

/// Why an instance closed (`sce:std/link/close_reason.scxml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    /// The machine's `<sce:link-close>`.
    Asked,
    /// The machine's `<sce:link-close armed="discard">`.
    Discarded,
    /// The host's close: its driver saw the peer close or lost the transport.
    Peer,
    /// The host's close by its own decision.
    Host,
    /// The engine's: the handle of the instance no transition took.
    Unclaimed,
    /// The engine's: an instance a saved state held open, which a restore does
    /// not reopen.
    Restored,
    /// The host's value of the instance ended without its close.
    Dropped,
}

impl CloseReason {
    /// The variant's name in `sce:std/link/close_reason.scxml`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Discarded => "discarded",
            Self::Peer => "peer",
            Self::Host => "host",
            Self::Unclaimed => "unclaimed",
            Self::Restored => "restored",
            Self::Dropped => "dropped",
        }
    }

    /// The record `sce:std/link/closed.scxml` of a close for this reason, as
    /// the `_event.data` of the link's `closed`: the table returns no armed
    /// slot, so `unsent` is none.
    pub fn json(self) -> String {
        crate::json::write(&Value::Object(vec![
            ("reason".to_string(), Value::Text(self.name().to_string())),
            ("unsent".to_string(), Value::Number("0".to_string())),
        ]))
    }
}

impl From<HostCause> for CloseReason {
    fn from(cause: HostCause) -> Self {
        match cause {
            HostCause::Peer => Self::Peer,
            HostCause::Host => Self::Host,
        }
    }
}

impl From<CloseAsk> for CloseReason {
    fn from(ask: CloseAsk) -> Self {
        match ask {
            CloseAsk::Asked => Self::Asked,
            CloseAsk::Discarded => Self::Discarded,
        }
    }
}

/// The record `sce:std/link/opened.scxml` of the instance at `handle` with the
/// facts `opened`, as the `_event.data` of its handle event: the handle as the
/// record `sce:std/collection/slot_index.scxml`, its 64-bit generation as the
/// text of its digits.
pub fn opened_json(handle: SlotIndex, opened: Opened) -> String {
    crate::json::write(&Value::Object(opened_fields(handle, opened)))
}

/// The record a link that names its listeners posts for the instance at
/// `handle` its host accepted on the listener the link names `listener`
/// (docs/adr/0111, D1, as amended 2026-12-08): the fields of
/// [`opened_json`] and, after them, the listener by the name the link
/// declares, as a value of an enum is written.
pub fn accepted_json(handle: SlotIndex, opened: Opened, listener: &str) -> String {
    let mut fields = opened_fields(handle, opened);
    fields.push(("listener".to_string(), Value::Text(listener.to_string())));
    crate::json::write(&Value::Object(fields))
}

/// The fields of the record `sce:std/link/opened.scxml`, in its order.
fn opened_fields(handle: SlotIndex, opened: Opened) -> Vec<(String, Value)> {
    vec![
        (
            "link".to_string(),
            Value::Object(vec![
                ("slot".to_string(), Value::Number(handle.slot.to_string())),
                (
                    "generation".to_string(),
                    Value::Text(handle.generation.to_string()),
                ),
            ]),
        ),
        (
            "slot_length".to_string(),
            Value::Number(opened.slot_length.to_string()),
        ),
        (
            "frame_limit".to_string(),
            Value::Number(opened.frame_limit.to_string()),
        ),
        ("streamed".to_string(), Value::Bool(opened.streamed)),
        ("reliable".to_string(), Value::Bool(opened.reliable)),
    ]
}

/// What the engine tells the dialer of one link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialerEvent {
    /// Make one attempt at a locator, and complete or fail the dial with the
    /// request's token.
    Dial(DialRequest),
    /// Stop the attempt the dial with this token is making: the machine left
    /// the state that asked for it, or its deadline passed.
    Cancel(DialCancel),
    /// Close the instance the handle names, which the engine closed in the
    /// machine's table.
    Close(LinkClose),
    /// Close the instance the handle names, which the machine asked closed
    /// (`<sce:link-close>`): once what it armed is taken, or at once for
    /// [`CloseAsk::Discarded`]. The table holds the instance until the host
    /// closes it ([`EngineState::close_link`]), whose `closed` carries the
    /// machine's reason.
    Ask(LinkCloseAsk),
}

/// One attempt at one locator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialRequest {
    /// The dial's id.
    pub invoke_id: String,
    /// Which start of the dial this is, handed back to complete or fail it.
    pub token: u64,
    /// The locator to reach.
    pub locator: String,
    /// Whether this start resumes a dial a saved machine was running.
    pub restarted: bool,
    /// The session that asked for it.
    pub session_id: String,
}

/// A dial to stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialCancel {
    /// The dial's id.
    pub invoke_id: String,
    /// The start to stop.
    pub token: u64,
}

/// An instance the engine closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkClose {
    /// Its handle.
    pub handle: SlotIndex,
    /// Why.
    pub reason: CloseReason,
}

/// An instance the machine asked closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkCloseAsk {
    /// Its handle.
    pub handle: SlotIndex,
    /// How, the reason its close carries.
    pub reason: CloseAsk,
}

/// The dialer a host registers for one link.
pub type LinkDialer = Box<dyn FnMut(DialerEvent) + Send>;

/// The dialers of every link a machine imports, by its position, shared with
/// the invoker the engine serves [`DIAL_TYPE`] by.
type SharedDialers = Arc<Mutex<Vec<Option<LinkDialer>>>>;

/// The dialers, whatever a dialer that panicked left them as.
fn held(dialers: &SharedDialers) -> MutexGuard<'_, Vec<Option<LinkDialer>>> {
    dialers.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One entry of a link's table: the generation of the handle it was last taken
/// at, or of the next one, and whether an instance holds it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkEntry {
    /// The entry's generation.
    pub generation: u64,
    /// An instance holds it.
    pub open: bool,
}

impl LinkEntry {
    /// An entry no instance has held.
    pub const EMPTY: Self = Self {
        generation: 0,
        open: false,
    };
}

/// The tables of every link a machine imports, made at their first use from
/// [`StatePolicy::LINK_KINDS`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LinkTable {
    kinds: Vec<Vec<LinkEntry>>,
    /// How the machine asked the instance each entry holds closed, by the
    /// entry: none where it has not (the `asked` of
    /// `docs/formal/LinkChannel.tla`). The engine's alone: a save holds no
    /// ask, and a restore closes every instance one could name.
    asked: Vec<Vec<Option<CloseAsk>>>,
}

impl LinkTable {
    /// Make every table of `shapes` where none was made yet.
    fn made(&mut self, shapes: &[LinkKindShape]) {
        if self.kinds.len() != shapes.len() {
            self.kinds = shapes
                .iter()
                .map(|shape| vec![LinkEntry::EMPTY; shape.capacity as usize])
                .collect();
            self.asked = shapes
                .iter()
                .map(|shape| vec![None; shape.capacity as usize])
                .collect();
        }
    }

    /// The table of the link at `kind`, made with every other one of `shapes`
    /// where none was made yet.
    fn entries(&mut self, shapes: &[LinkKindShape], kind: usize) -> &mut Vec<LinkEntry> {
        self.made(shapes);
        &mut self.kinds[kind]
    }

    /// Take the first entry of the link at `kind` no instance holds and that is
    /// not retired, and name it; none when every entry is held or retired.
    pub(crate) fn mint(&mut self, shapes: &[LinkKindShape], kind: usize) -> Option<SlotIndex> {
        let entries = self.entries(shapes, kind);
        let (slot, entry) = entries
            .iter_mut()
            .enumerate()
            .find(|(_, entry)| !entry.open && !SlotIndex::is_retired(entry.generation))?;
        entry.open = true;
        let handle = SlotIndex::new(slot as u32, entry.generation);
        // A new instance is asked nothing.
        self.asked[kind][slot] = None;
        Some(handle)
    }

    /// Whether `handle` names an instance of the link at `kind` the table holds.
    pub(crate) fn holds(
        &mut self,
        shapes: &[LinkKindShape],
        kind: usize,
        handle: SlotIndex,
    ) -> bool {
        self.entries(shapes, kind)
            .get(handle.slot as usize)
            .is_some_and(|entry| entry.open && entry.generation == handle.generation)
    }

    /// Let go of the instance `handle` names, its entry's generation advanced
    /// so the handle is stale: whether it held one.
    pub(crate) fn close(
        &mut self,
        shapes: &[LinkKindShape],
        kind: usize,
        handle: SlotIndex,
    ) -> bool {
        if !self.holds(shapes, kind, handle) {
            return false;
        }
        let entry = &mut self.entries(shapes, kind)[handle.slot as usize];
        entry.open = false;
        entry.generation = SlotIndex::next_generation(entry.generation);
        self.asked[kind][handle.slot as usize] = None;
        true
    }

    /// How the machine asked the instance `handle` names among those of the
    /// link at `kind` closed; none where it has not, or the table does not
    /// hold it.
    pub(crate) fn asked(
        &mut self,
        shapes: &[LinkKindShape],
        kind: usize,
        handle: SlotIndex,
    ) -> Option<CloseAsk> {
        if !self.holds(shapes, kind, handle) {
            return None;
        }
        self.asked[kind][handle.slot as usize]
    }

    /// Mark the instance `handle` names among those of the link at `kind`
    /// asked closed `reason`: whether the table holds it and it was asked
    /// nothing before, which alone marks it.
    pub(crate) fn ask(
        &mut self,
        shapes: &[LinkKindShape],
        kind: usize,
        handle: SlotIndex,
        reason: CloseAsk,
    ) -> bool {
        if !self.holds(shapes, kind, handle) {
            return false;
        }
        let asked = &mut self.asked[kind][handle.slot as usize];
        if asked.is_some() {
            return false;
        }
        *asked = Some(reason);
        true
    }

    /// The handle of each instance of the link at `kind` the table holds, in
    /// the order of their slots.
    pub(crate) fn open_handles(&mut self, shapes: &[LinkKindShape], kind: usize) -> Vec<SlotIndex> {
        self.entries(shapes, kind)
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.open)
            .map(|(slot, entry)| SlotIndex::new(slot as u32, entry.generation))
            .collect()
    }

    /// Every entry of the link at `kind`, as a save writes them: none held
    /// yet where the table was never made.
    pub(crate) fn saved(&self, shapes: &[LinkKindShape], kind: usize) -> Vec<LinkEntry> {
        match self.kinds.get(kind) {
            Some(entries) if self.kinds.len() == shapes.len() => entries.clone(),
            _ => vec![LinkEntry::EMPTY; shapes[kind].capacity as usize],
        }
    }

    /// Stand as `saved` holds the link at `kind`, every entry it held open
    /// closed with its generation advanced: the handle of each, which the
    /// restore closes.
    pub(crate) fn restore(
        &mut self,
        shapes: &[LinkKindShape],
        kind: usize,
        saved: &[LinkEntry],
    ) -> Vec<SlotIndex> {
        self.made(shapes);
        for asked in &mut self.asked[kind] {
            *asked = None;
        }
        let entries = self.entries(shapes, kind);
        let mut closed = Vec::new();
        for (slot, (entry, saved)) in entries.iter_mut().zip(saved).enumerate() {
            *entry = *saved;
            if entry.open {
                closed.push(SlotIndex::new(slot as u32, entry.generation));
                entry.open = false;
                entry.generation = SlotIndex::next_generation(entry.generation);
            }
        }
        closed
    }
}

/// A handle event queued and not yet taken: the token it was stamped with,
/// the link and the handle it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Claim {
    token: u64,
    kind: usize,
    handle: SlotIndex,
}

/// The instance an entry of a link's table was last opened for, as the book
/// of the tables keeps it: its generation, and the listener it came in on,
/// none for an instance the machine dialed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BookEntry {
    generation: u64,
    listener: Option<&'static str>,
}

/// The entries of the book of one link's table, at their slots.
type BookEntries = Vec<Option<BookEntry>>;

/// The book of a machine's link tables (docs/adr/0111, amendment of
/// 2026-12-14): for each entry of each link's table, the instance it was last
/// opened for and the listener that instance came in on.
///
/// The table is the engine's alone. The book is what a thread that does not
/// own the engine reads of it, so a post of an event of a link's row names
/// the listener its instance came in on, as the engine's own receive does: the
/// coupling of a link that names its listeners writes it into every record of
/// the link's events. Shared by the engine and its inbox, and written where an
/// instance enters the table, before the host is handed its handle, so a post
/// of the handle finds the instance. A post of an instance whose entry was
/// opened for another since finds none, and is dropped: the engine would
/// discard the event when it took it, as it discards one of an instance its
/// table no longer holds.
#[derive(Debug, Default)]
pub(crate) struct ListenerBook {
    kinds: Mutex<Vec<BookEntries>>,
}

impl ListenerBook {
    /// The instance `handle` names entered the table of the link at `kind`,
    /// one of `shapes`, on `listener`: none for one the machine dialed.
    pub(crate) fn opened(
        &self,
        shapes: &[LinkKindShape],
        kind: usize,
        handle: SlotIndex,
        listener: Option<&'static str>,
    ) {
        let mut kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        if kinds.len() != shapes.len() {
            *kinds = shapes
                .iter()
                .map(|shape| vec![None; shape.capacity as usize])
                .collect();
        }
        if let Some(entry) = kinds
            .get_mut(kind)
            .and_then(|entries| entries.get_mut(handle.slot as usize))
        {
            *entry = Some(BookEntry {
                generation: handle.generation,
                listener,
            });
        }
    }

    /// What the book says of the instance `handle` names among those of the
    /// link at `kind`: `Some` of the listener it came in on, or of none where
    /// the machine dialed it; none where its entry was opened for another
    /// instance since, or never.
    pub(crate) fn listening(&self, kind: usize, handle: SlotIndex) -> Option<Option<&'static str>> {
        let kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = (*kinds.get(kind)?.get(handle.slot as usize)?)?;
        (entry.generation == handle.generation).then_some(entry.listener)
    }
}

/// What an engine keeps of the links its document imports: the table and its
/// book, the dialers and the senders the host registered, the handle events
/// queued and not yet taken, the one being taken, and the observer told each
/// step.
#[derive(Default)]
pub(crate) struct Links {
    pub(crate) table: LinkTable,
    /// The book of the table, which the engine's inbox shares.
    pub(crate) book: Arc<ListenerBook>,
    dialers: Option<SharedDialers>,
    /// The sender of each link, by the link's position; empty until the host
    /// registers the first.
    senders: Vec<Option<HeldSender>>,
    claims: Vec<Claim>,
    taking: Option<Claim>,
    observer: Option<Box<dyn ContractObserver + Send>>,
}

impl Links {
    /// No table made, no dialer, nothing queued and no observer.
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

/// The invoker the engine serves [`DIAL_TYPE`] by: a start goes to the
/// dialer of the link the dial names, and is refused when the host registered
/// none for it; a cancel goes to the same dialer.
fn dispatch(
    dialers: &SharedDialers,
    dials: &'static [LinkDial],
    event: HostInvokeEvent,
) -> Option<HostInvokeResponse> {
    let invoke_id = match &event {
        HostInvokeEvent::Start(request) => request.invoke_id.as_str(),
        HostInvokeEvent::Cancel(cancel) => cancel.invoke_id.as_str(),
    };
    let dial = dials.iter().find(|dial| dial.id == invoke_id);
    let mut held = held(dialers);
    let dialer = dial.and_then(|dial| held.get_mut(dial.kind).and_then(Option::as_mut));
    match (event, dialer) {
        (HostInvokeEvent::Start(request), Some(dialer)) => {
            let locator = request
                .params
                .get(LOCATOR_PARAM)
                .and_then(|values| values.first())
                .cloned()
                .unwrap_or_default();
            dialer(DialerEvent::Dial(DialRequest {
                invoke_id: request.invoke_id,
                token: request.token,
                locator,
                restarted: request.restarted,
                session_id: request.session_id,
            }));
            None
        }
        (HostInvokeEvent::Start(request), None) => Some(HostInvokeResponse {
            refusal: Some(format!(
                "<invoke type=\"{DIAL_TYPE}\" id=\"{}\"> dials a link the host registered no \
                 dialer for",
                request.invoke_id
            )),
            ..Default::default()
        }),
        (HostInvokeEvent::Cancel(cancel), Some(dialer)) => {
            dialer(DialerEvent::Cancel(DialCancel {
                invoke_id: cancel.invoke_id,
                token: cancel.token,
            }));
            None
        }
        (HostInvokeEvent::Cancel(_), None) => None,
    }
}

impl<P: StatePolicy> EngineState<P> {
    /// Register `dialer` for the link `K`, replacing any registered for it
    /// (docs/adr/0111, D1): each dial of `K` the machine starts is handed to it
    /// as a [`DialerEvent::Dial`], each it must stop as a [`DialerEvent::Cancel`],
    /// each instance of `K` the engine closes as a [`DialerEvent::Close`], and
    /// each the machine asks closed as a [`DialerEvent::Ask`], so a host
    /// registers a dialer for a link the machine closes whether or not it dials
    /// it. A dial of a link the host registered no dialer for raises
    /// `error.execution` and starts nothing, as an invocation no invoker runs
    /// does.
    pub fn register_link_dialer<K: LinkKind<Policy = P>>(
        &mut self,
        dialer: impl FnMut(DialerEvent) + Send + 'static,
    ) {
        let dialers = match &self.links.dialers {
            Some(dialers) => dialers.clone(),
            None => {
                let dialers: SharedDialers =
                    Arc::new(Mutex::new(P::LINK_KINDS.iter().map(|_| None).collect()));
                let served = dialers.clone();
                self.host_processors.register_invoker(
                    DIAL_TYPE,
                    Box::new(move |event, _acting| dispatch(&served, P::LINK_DIALS, event)),
                );
                self.links.dialers = Some(dialers.clone());
                dialers
            }
        };
        let mut registered = held(&dialers);
        if let Some(slot) = registered.get_mut(K::AT) {
            *slot = Some(Box::new(dialer));
        }
    }

    /// Tell `observer` each step of the machine's link table and each report
    /// it makes (docs/adr/0111, D1): a handle no transition took is reported
    /// `link/unclaimed` at its slot. Setting another replaces it.
    pub fn set_link_observer(&mut self, observer: impl ContractObserver + Send + 'static) {
        self.links.observer = Some(Box::new(observer));
    }

    /// Complete the dial whose start the host was handed `token` with
    /// `instance`, an instance of its link the host opened: the instance enters
    /// the link's table, its handle is minted, and `done.invoke.<id>` is
    /// queued with the record `opened` over it. The handle is returned, for
    /// the host to keep beside its instance.
    ///
    /// `Err` hands the instance back, minting nothing, when no dial of `K` is
    /// running under `token`: it was cancelled, its deadline passed, it was
    /// started again, or it already ended. It is handed back too when the
    /// table holds no free entry, and the dial then fails with the cause
    /// `resources`. Either way the host closes it with its driver.
    pub fn complete_link_dial<K: LinkKind<Policy = P>>(
        &mut self,
        token: u64,
        instance: LinkInstance<K>,
    ) -> Result<SlotIndex, Refused<LinkInstance<K>>> {
        let Some(dial) = self.running_dial(token).filter(|dial| dial.kind == K::AT) else {
            return Err(Refused(instance));
        };
        let Some(handle) = self.links.table.mint(P::LINK_KINDS, K::AT) else {
            self.end_dial(dial, token, DialFailed::new(DialCause::Resources, true));
            return Err(Refused(instance));
        };
        // An instance the machine dialed came in on no listener.
        self.links.book.opened(P::LINK_KINDS, K::AT, handle, None);
        self.link_step(
            K::AT,
            LinkOp::CompleteDial {
                dial: dial.id,
                slot: handle.slot,
                generation: handle.generation,
            },
        );
        let data = opened_json(handle, instance.opened());
        let queued = self.end_host_invoke(HostInvokeEnding {
            processor_type: DIAL_TYPE,
            invoke_id: dial.id,
            token,
            done: true,
            data: &data,
            origin: None,
        });
        self.handle_posted(
            Claim {
                token,
                kind: K::AT,
                handle,
            },
            queued == Some(true),
        );
        Ok(handle)
    }

    /// Fail the dial whose start the host was handed `token` with `failed`:
    /// `error.invoke.<id>` is queued with the record `dial_failed`. `false`,
    /// queuing nothing, when no dial is running under `token`.
    pub fn fail_link_dial(&mut self, token: u64, failed: DialFailed) -> bool {
        let Some(dial) = self.running_dial(token) else {
            return false;
        };
        self.end_dial(dial, token, failed);
        true
    }

    /// The host opened an instance of `K` on its own: it enters the link's
    /// table, its handle is minted, and the link's `<sce:opened event>` is
    /// queued with the record `opened` over it. The handle is returned. A
    /// link that declares no such event makes the handle known first as the
    /// origin of the instance's first event. `Err` hands the instance back
    /// when the table holds no free entry.
    ///
    /// `K` names no listener ([`Unlistened`]); an instance of a link that
    /// names its listeners enters by [`Self::accept_link`].
    pub fn open_link<K: Unlistened<Policy = P>>(
        &mut self,
        instance: LinkInstance<K>,
    ) -> Result<SlotIndex, Refused<LinkInstance<K>>> {
        self.enter_link(instance, None)
    }

    /// The host accepted an instance of `K`, a link that names its listeners,
    /// on `listener` (docs/adr/0111, D1, as amended 2026-12-08): it enters the
    /// link's table as an instance [`Self::open_link`] hands it does, and the
    /// link's `<sce:opened event>` is queued with the record `opened` over it
    /// and, after its fields, the listener by the name the link declares. The
    /// handle is returned; `Err` hands the instance back when the table holds
    /// no free entry.
    pub fn accept_link<K: Listened<Policy = P>>(
        &mut self,
        instance: LinkInstance<K>,
        listener: K::Listener,
    ) -> Result<SlotIndex, Refused<LinkInstance<K>>> {
        self.enter_link(instance, Some(K::listener_name(listener)))
    }

    /// Take `instance`, which the host opened on its own, into the table of
    /// `K`, and queue the link's `<sce:opened event>` for it, with the
    /// listener it came in on where the link names its listeners.
    fn enter_link<K: LinkKind<Policy = P>>(
        &mut self,
        instance: LinkInstance<K>,
        listener: Option<&'static str>,
    ) -> Result<SlotIndex, Refused<LinkInstance<K>>> {
        let Some(handle) = self.links.table.mint(P::LINK_KINDS, K::AT) else {
            return Err(Refused(instance));
        };
        self.links
            .book
            .opened(P::LINK_KINDS, K::AT, handle, listener);
        self.link_step(
            K::AT,
            match listener {
                Some(listener) => LinkOp::HostAccept {
                    slot: handle.slot,
                    generation: handle.generation,
                    listener,
                },
                None => LinkOp::HostOpen {
                    slot: handle.slot,
                    generation: handle.generation,
                },
            },
        );
        if let Some(event) = P::LINK_KINDS[K::AT].opened {
            let token = self.issue_engine_token();
            let mut metadata = EventMetadata::external("");
            let data = match listener {
                Some(listener) => accepted_json(handle, instance.opened(), listener),
                None => opened_json(handle, instance.opened()),
            };
            metadata.data = crate::sce_string_from_str(&data);
            metadata.host_invoke_token = Some(token);
            let queued = match Self::arriving_event(event, metadata) {
                Some(meta) => {
                    self.enqueue_external(meta);
                    true
                }
                None => false,
            };
            self.handle_posted(
                Claim {
                    token,
                    kind: K::AT,
                    handle,
                },
                queued,
            );
        }
        Ok(handle)
    }

    /// The host closed the instance of `K` that `handle` names, for `cause`:
    /// it leaves the table, so the handle is stale, and the link's `closed` is
    /// queued, for the reason the machine asked it closed by where it did
    /// ([`Self::ask_link_close`]), whose ask the close completes, and for
    /// `cause` otherwise. `false`, queuing nothing, when the table holds no
    /// instance under `handle`.
    pub fn close_link<K: LinkKind<Policy = P>>(
        &mut self,
        handle: SlotIndex,
        cause: HostCause,
    ) -> bool {
        let asked = self.links.table.asked(P::LINK_KINDS, K::AT, handle);
        if !self.links.table.close(P::LINK_KINDS, K::AT, handle) {
            return false;
        }
        self.link_step(
            K::AT,
            LinkOp::HostClose {
                slot: handle.slot,
                generation: handle.generation,
                cause,
            },
        );
        let reason = asked.map_or(CloseReason::from(cause), CloseReason::from);
        self.post_closed(K::AT, reason);
        true
    }

    /// Ask the host to close the instance of `K` that `handle` names, how
    /// `reason` says (`<sce:link-close link>`, docs/adr/0111, D3, as amended
    /// 2026-12-14): the call a generated close makes, the model's
    /// `MachineClose`. An instance is asked only while the machine may use
    /// it: the table holds it, the event that carried its handle was taken
    /// (the one being taken counts, since a statement of the transition that
    /// takes it names it), and it was asked nothing before. An ask of any
    /// other changes nothing and answers `Ok`. An instance asked is marked
    /// so, a send over it answers [`LinkSendFailure::Stale`] from then on, the
    /// observer is told the step, and the dialer the host registered for `K`
    /// is told [`DialerEvent::Ask`]; the host completes the ask by its close
    /// ([`Self::close_link`]), whose `closed` carries `reason`.
    ///
    /// `Err`, asking nothing, where the instance may be asked and the host
    /// registered no dialer for `K`: no one would be told, and the ask would
    /// never complete. A generated close raises `error.execution` for it.
    pub fn ask_link_close<K: LinkKind<Policy = P>>(
        &mut self,
        handle: SlotIndex,
        reason: CloseAsk,
    ) -> Result<(), LinkCloseUnserved> {
        if !self.link_usable(K::AT, handle) {
            return Ok(());
        }
        if !self.link_dialer_registered(K::AT) {
            return Err(LinkCloseUnserved);
        }
        self.ask_close(K::AT, handle, reason);
        Ok(())
    }

    /// Ask the host to close each instance of `K` the machine may use, as
    /// [`Self::ask_link_close`] asks one, in the order of their slots
    /// (`<sce:link-close every>`). The link's listeners are the host's and
    /// stay open. `Err`, asking none, where one may be asked and the host
    /// registered no dialer for `K`.
    pub fn ask_every_link_close<K: LinkKind<Policy = P>>(
        &mut self,
        reason: CloseAsk,
    ) -> Result<(), LinkCloseUnserved> {
        let open = self.links.table.open_handles(P::LINK_KINDS, K::AT);
        let usable: Vec<SlotIndex> = open
            .into_iter()
            .filter(|handle| self.link_usable(K::AT, *handle))
            .collect();
        if usable.is_empty() {
            return Ok(());
        }
        if !self.link_dialer_registered(K::AT) {
            return Err(LinkCloseUnserved);
        }
        for handle in usable {
            self.ask_close(K::AT, handle, reason);
        }
        Ok(())
    }

    /// Whether the machine may use the instance `handle` names among those of
    /// the link at `kind` (`Usable` of `docs/formal/LinkChannel.tla`): the
    /// table holds it, it was asked nothing, and the event that carried its
    /// handle is queued no longer.
    fn link_usable(&mut self, kind: usize, handle: SlotIndex) -> bool {
        self.links.table.holds(P::LINK_KINDS, kind, handle)
            && self
                .links
                .table
                .asked(P::LINK_KINDS, kind, handle)
                .is_none()
            && !self
                .links
                .claims
                .iter()
                .any(|claim| claim.kind == kind && claim.handle == handle)
    }

    /// Whether the host registered a dialer for the link at `kind`.
    fn link_dialer_registered(&self, kind: usize) -> bool {
        self.links
            .dialers
            .as_ref()
            .is_some_and(|dialers| held(dialers).get(kind).is_some_and(Option::is_some))
    }

    /// Ask the host to close the instance `handle` names among those of the
    /// link at `kind`, which the machine may use, how `reason` says: the
    /// handle event being taken that carries it is claimed first, the
    /// instance is marked asked, and the observer and the link's dialer are
    /// told.
    fn ask_close(&mut self, kind: usize, handle: SlotIndex, reason: CloseAsk) {
        if self
            .links
            .taking
            .is_some_and(|claim| claim.kind == kind && claim.handle == handle)
        {
            self.settle_link_claim(true);
        }
        if !self.links.table.ask(P::LINK_KINDS, kind, handle, reason) {
            return;
        }
        self.link_step(
            kind,
            LinkOp::MachineClose {
                slot: handle.slot,
                generation: handle.generation,
                reason,
            },
        );
        if let Some(dialers) = &self.links.dialers {
            if let Some(dialer) = held(dialers).get_mut(kind).and_then(Option::as_mut) {
                dialer(DialerEvent::Ask(LinkCloseAsk { handle, reason }));
            }
        }
    }

    /// What the book of the machine's link tables says of the instance of the
    /// link at `kind`, its position in [`StatePolicy::LINK_KINDS`], that
    /// `handle` names (docs/adr/0111, amendment of 2026-12-14): `Some` of the
    /// name of the listener the host accepted it on, or of none for an instance
    /// the machine dialed; none where the entry was opened for another instance
    /// since, or never. What the coupling a generation writes asks of a link
    /// that names its listeners, where it receives an event of the link under
    /// the drive; a post asks the engine's inbox the same
    /// ([`crate::EngineInbox::link_listening`]).
    pub fn link_listening(&self, kind: usize, handle: SlotIndex) -> Option<Option<&'static str>> {
        self.links.book.listening(kind, handle)
    }

    /// Register `sender` for the link `K`, replacing any registered for it
    /// (docs/adr/0111, D3, as amended 2026-12-08): each value a
    /// `<send type="sce:link">` of the machine hands an instance of `K` is
    /// handed to it with the instance's handle, inside the macrostep the
    /// statement runs in, and what it answers is the statement's outcome. So
    /// it hands the frame to the instance's driver and does not wait. A send
    /// over a link the host registered no sender for raises
    /// `error.execution`, as a send to a processor no host registered does.
    pub fn register_link_sender<K: LinkSends<Policy = P>>(
        &mut self,
        sender: impl FnMut(SlotIndex, &K::Sent) -> Result<(), K::Refused> + Send + 'static,
    ) {
        let senders = &mut self.links.senders;
        if senders.len() != P::LINK_KINDS.len() {
            senders.resize_with(P::LINK_KINDS.len(), || None);
        }
        let sender: LinkSender<K> = Box::new(sender);
        if let Some(held) = senders.get_mut(K::AT) {
            *held = Some(Box::new(sender));
        }
    }

    /// Hand `value`, one value of a row of the link `K`, to the instance
    /// `handle` names, through the sender the host registered for `K`: the
    /// call a generated `<send type="sce:link">` makes (docs/adr/0111, D3).
    /// The table is asked first, so a sender is never handed the handle of an
    /// instance the machine no longer holds, or one it asked closed
    /// ([`Self::ask_link_close`]).
    pub fn send_link<K: LinkSends<Policy = P>>(
        &mut self,
        handle: SlotIndex,
        value: &K::Sent,
    ) -> Result<(), LinkSendFailure<K::Refused>> {
        if !self.links.table.holds(P::LINK_KINDS, K::AT, handle)
            || self
                .links
                .table
                .asked(P::LINK_KINDS, K::AT, handle)
                .is_some()
        {
            return Err(LinkSendFailure::Stale);
        }
        let Some(sender) = self
            .links
            .senders
            .get_mut(K::AT)
            .and_then(Option::as_mut)
            .and_then(|held| held.downcast_mut::<LinkSender<K>>())
        else {
            return Err(LinkSendFailure::Unserved);
        };
        sender(handle, value).map_err(LinkSendFailure::Refused)
    }

    /// The dial a start of `DIAL_TYPE` running under `token` is, if any.
    fn running_dial(&self, token: u64) -> Option<LinkDial> {
        let started = self.host_processors.running().find(|started| {
            started.token == token && started.request.processor_type == DIAL_TYPE
        })?;
        P::LINK_DIALS
            .iter()
            .find(|dial| dial.id == started.request.invoke_id)
            .copied()
    }

    /// End the running dial `dial`, started under `token`, with `failed`.
    fn end_dial(&mut self, dial: LinkDial, token: u64, failed: DialFailed) {
        let data = failed.json();
        if self
            .end_host_invoke(HostInvokeEnding {
                processor_type: DIAL_TYPE,
                invoke_id: dial.id,
                token,
                done: false,
                data: &data,
                origin: None,
            })
            .is_some()
        {
            self.link_step(
                dial.kind,
                LinkOp::EndDial {
                    dial: dial.id,
                    ended: DialEnd::Failed,
                },
            );
        }
    }

    /// The `_event.data` of the failure of an invocation of `processor_type`
    /// whose deadline passed: a dial's record `dial_failed`, and the string
    /// `"deadline"` of any other.
    pub(crate) fn deadline_data(processor_type: &str) -> String {
        if processor_type == DIAL_TYPE {
            DialFailed::deadline().json()
        } else {
            "\"deadline\"".to_string()
        }
    }

    /// The invocation `invoke_id` of `processor_type` started, or ended with
    /// no instance as `ended` says: the step, when it is a dial of the
    /// document.
    pub(crate) fn dial_stepped(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        ended: Option<DialEnd>,
    ) {
        if processor_type != DIAL_TYPE {
            return;
        }
        let Some(dial) = P::LINK_DIALS.iter().find(|dial| dial.id == invoke_id) else {
            return;
        };
        let op = match ended {
            None => LinkOp::StartDial { dial: dial.id },
            Some(ended) => LinkOp::EndDial {
                dial: dial.id,
                ended,
            },
        };
        self.link_step(dial.kind, op);
    }

    /// The handle event of `claim` was posted, or could not be, the machine
    /// naming no such event: one posted waits to be taken; one that could not
    /// be is no transition's, and its instance is closed at once as one a
    /// transition did not take.
    fn handle_posted(&mut self, claim: Claim, queued: bool) {
        if queued {
            self.links.claims.push(claim);
        } else {
            self.unclaim(claim);
        }
    }

    /// Whether the table of the link at `kind` holds the instance `handle`
    /// names: an instance a row's event came from that is still open.
    pub(crate) fn holds_link(&mut self, kind: usize, handle: SlotIndex) -> bool {
        self.links.table.holds(P::LINK_KINDS, kind, handle)
    }

    /// The external event being taken carries `token`: the handle event it
    /// is, if any, is the one being taken.
    pub(crate) fn take_link_claim(&mut self, token: Option<u64>) {
        self.links.taking = token.and_then(|token| {
            let at = self
                .links
                .claims
                .iter()
                .position(|claim| claim.token == token)?;
            Some(self.links.claims.remove(at))
        });
    }

    /// The external event taken is over: a handle event a transition took is
    /// claimed, and one none took is unclaimed.
    pub(crate) fn settle_link_claim(&mut self, claimed: bool) {
        let Some(claim) = self.links.taking.take() else {
            return;
        };
        if claimed {
            self.link_step(
                claim.kind,
                LinkOp::Claim {
                    slot: claim.handle.slot,
                    generation: claim.handle.generation,
                },
            );
        } else {
            self.unclaim(claim);
        }
    }

    /// No transition took the handle of `claim`: the instance, if the table
    /// still holds it, is closed, its dialer told, its `closed` posted, and
    /// `link/unclaimed` reported.
    fn unclaim(&mut self, claim: Claim) {
        if !self
            .links
            .table
            .close(P::LINK_KINDS, claim.kind, claim.handle)
        {
            return;
        }
        self.link_step(
            claim.kind,
            LinkOp::Unclaim {
                slot: claim.handle.slot,
                generation: claim.handle.generation,
            },
        );
        if let Some(observer) = &self.links.observer {
            observer.report(Report::LinkUnclaimed, claim.handle.slot as usize);
        }
        if let Some(dialers) = &self.links.dialers {
            if let Some(dialer) = held(dialers).get_mut(claim.kind).and_then(Option::as_mut) {
                dialer(DialerEvent::Close(LinkClose {
                    handle: claim.handle,
                    reason: CloseReason::Unclaimed,
                }));
            }
        }
        self.post_closed(claim.kind, CloseReason::Unclaimed);
    }

    /// Queue the `closed` of the link at `kind` for `reason`, where the link
    /// declares one.
    fn post_closed(&mut self, kind: usize, reason: CloseReason) {
        let Some(event) = P::LINK_KINDS[kind].closed else {
            return;
        };
        let mut metadata = EventMetadata::external("");
        metadata.data = crate::sce_string_from_str(&reason.json());
        if let Some(meta) = Self::arriving_event(event, metadata) {
            self.enqueue_external(meta);
        }
    }

    /// Tell the observer the step `op` of the link at `kind`.
    fn link_step(&self, kind: usize, op: LinkOp) {
        if let Some(observer) = &self.links.observer {
            observer.stepped(DoorStep::Link(LinkStep {
                op,
                kind: P::LINK_KINDS[kind].alias,
            }));
        }
    }

    /// The tables as a save writes them: each link by its alias with every
    /// entry of its table. None for a machine that imports no link.
    pub(crate) fn saved_links(&self) -> Vec<(String, Vec<LinkEntry>)> {
        (0..P::LINK_KINDS.len())
            .map(|kind| {
                (
                    P::LINK_KINDS[kind].alias.to_string(),
                    self.links.table.saved(P::LINK_KINDS, kind),
                )
            })
            .collect()
    }

    /// Stand as `saved` holds the tables, judged against the document
    /// ([`judge_saved_links`]): every entry the save held open is closed, its
    /// generation advanced, and the link's `closed` queued for it (`restored`)
    /// behind what is queued already.
    pub(crate) fn restore_links(&mut self, saved: &[(String, Vec<LinkEntry>)]) {
        for (alias, entries) in saved {
            let Some(kind) = P::LINK_KINDS.iter().position(|shape| shape.alias == alias) else {
                continue;
            };
            for _ in self.links.table.restore(P::LINK_KINDS, kind, entries) {
                self.post_closed(kind, CloseReason::Restored);
            }
        }
    }
}

/// Refuse the tables `saved` holds unless they can be the tables of a machine
/// that imports the links `shapes` describes: each link one it imports, named
/// once, with as many entries as its table holds.
pub(crate) fn judge_saved_links(
    shapes: &[LinkKindShape],
    saved: &[(String, Vec<LinkEntry>)],
) -> Result<(), String> {
    for (at, (alias, entries)) in saved.iter().enumerate() {
        let Some(shape) = shapes.iter().find(|shape| shape.alias == alias) else {
            return Err(format!(
                "links names '{alias}', a link the document does not import"
            ));
        };
        if saved[..at].iter().any(|(earlier, _)| earlier == alias) {
            return Err(format!("links names '{alias}' twice"));
        }
        if entries.len() != shape.capacity as usize {
            return Err(format!(
                "links.{alias} holds {} entries, and the document's table of it holds {}",
                entries.len(),
                shape.capacity
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: &[LinkKindShape] = &[
        LinkKindShape {
            alias: "dialed",
            capacity: 2,
            opened: Some("dialed.opened"),
            closed: Some("dialed.closed"),
        },
        LinkKindShape {
            alias: "datagram",
            capacity: 1,
            opened: None,
            closed: Some("datagram.closed"),
        },
    ];

    /// A table mints its free entries in order, each at its generation, and
    /// none once every entry is held; a close frees an entry at the next
    /// generation, so the handle it had is stale and the next mint of it is
    /// not that handle. Turns red if a close leaves the generation, or a mint
    /// takes a held entry.
    #[test]
    fn a_table_mints_free_entries_and_a_close_makes_the_handle_stale() {
        let mut table = LinkTable::default();
        let first = table.mint(SHAPES, 0).expect("a free entry");
        let second = table.mint(SHAPES, 0).expect("a second free entry");
        assert_eq!(
            (first, second),
            (SlotIndex::new(0, 0), SlotIndex::new(1, 0))
        );
        assert_eq!(table.mint(SHAPES, 0), None, "two entries, both held");
        assert!(table.holds(SHAPES, 0, first));
        assert!(table.close(SHAPES, 0, first));
        assert!(!table.holds(SHAPES, 0, first), "the closed handle is stale");
        assert!(
            !table.close(SHAPES, 0, first),
            "a stale handle closes nothing"
        );
        assert_eq!(table.mint(SHAPES, 0), Some(SlotIndex::new(0, 1)));
        assert_eq!(table.mint(SHAPES, 1), Some(SlotIndex::new(0, 0)));
    }

    /// An instance is asked closed once, while the table holds it: a second
    /// ask, an ask of a stale handle and an ask of a closed instance mark
    /// nothing, the close of an entry forgets its ask, and so does a restore
    /// and the next mint of the entry. Turns red if a close, a mint or a
    /// restore leaves the ask of an earlier instance on the entry, which would
    /// make a later instance's sends stale and its close carry another
    /// reason.
    #[test]
    fn an_instance_is_asked_closed_once_and_its_entry_forgets_the_ask() {
        let mut table = LinkTable::default();
        let first = table.mint(SHAPES, 0).expect("a free entry");
        let second = table.mint(SHAPES, 0).expect("a second free entry");
        assert_eq!(table.asked(SHAPES, 0, first), None, "asked nothing yet");
        assert!(table.ask(SHAPES, 0, first, CloseAsk::Discarded));
        assert!(
            !table.ask(SHAPES, 0, first, CloseAsk::Asked),
            "asked once already"
        );
        assert_eq!(table.asked(SHAPES, 0, first), Some(CloseAsk::Discarded));
        assert_eq!(table.asked(SHAPES, 0, second), None, "another entry");
        assert!(
            !table.ask(SHAPES, 0, SlotIndex::new(0, 7), CloseAsk::Asked),
            "a handle of another generation names no instance"
        );
        assert_eq!(table.open_handles(SHAPES, 0), vec![first, second]);
        assert!(table.close(SHAPES, 0, first));
        assert_eq!(table.asked(SHAPES, 0, first), None, "closed");
        assert!(!table.ask(SHAPES, 0, first, CloseAsk::Asked));
        let again = table.mint(SHAPES, 0).expect("the entry closed is free");
        assert_eq!(again, SlotIndex::new(0, 1));
        assert_eq!(table.asked(SHAPES, 0, again), None, "a new instance");
        assert!(table.ask(SHAPES, 0, second, CloseAsk::Asked));
        table.restore(
            SHAPES,
            0,
            &[
                LinkEntry {
                    generation: 1,
                    open: false,
                },
                LinkEntry {
                    generation: 0,
                    open: false,
                },
            ],
        );
        let after = table
            .mint(SHAPES, 0)
            .expect("a free entry after the restore");
        assert_eq!(table.asked(SHAPES, 0, after), None);
        let other = table.mint(SHAPES, 0).expect("the second entry");
        assert_eq!(other, second);
        assert_eq!(
            table.asked(SHAPES, 0, other),
            None,
            "the restore forgot the ask of the entry's earlier instance"
        );
    }

    /// The book names the listener of the instance its entry was last opened
    /// for, none for one the machine dialed, and nothing of an earlier
    /// instance of the entry, of an entry never opened, or of a link the
    /// machine does not import. Turns red if the book answers a handle of
    /// another generation of the entry.
    #[test]
    fn the_book_names_the_listener_of_the_instance_its_entry_was_opened_for() {
        let book = ListenerBook::default();
        let accepted = SlotIndex::new(0, 0);
        assert_eq!(book.listening(0, accepted), None, "nothing entered yet");
        book.opened(SHAPES, 0, accepted, Some("primary"));
        assert_eq!(book.listening(0, accepted), Some(Some("primary")));
        assert_eq!(book.listening(0, SlotIndex::new(1, 0)), None);
        assert_eq!(book.listening(2, accepted), None);
        let dialed = SlotIndex::new(0, 1);
        book.opened(SHAPES, 0, dialed, None);
        assert_eq!(book.listening(0, dialed), Some(None));
        assert_eq!(
            book.listening(0, accepted),
            None,
            "the entry was opened for another instance since"
        );
    }

    /// An entry whose generation would pass the last is retired: never minted
    /// again. Turns red if a mint takes a retired entry.
    #[test]
    fn a_retired_entry_is_never_minted_again() {
        let mut table = LinkTable::default();
        table.restore(
            SHAPES,
            1,
            &[LinkEntry {
                generation: SlotIndex::RETIRED - 1,
                open: true,
            }],
        );
        assert_eq!(table.saved(SHAPES, 1)[0].generation, SlotIndex::RETIRED);
        assert_eq!(table.mint(SHAPES, 1), None);
    }

    /// A restore closes every entry the save held open, at the next
    /// generation, naming each handle it closed, and keeps every other entry as
    /// it was saved. Turns red if a restore leaves an entry open, or keeps its
    /// generation, which would let a saved handle name a later instance.
    #[test]
    fn a_restore_closes_what_was_open_and_advances_its_generation() {
        let mut table = LinkTable::default();
        let closed = table.restore(
            SHAPES,
            0,
            &[
                LinkEntry {
                    generation: 3,
                    open: true,
                },
                LinkEntry {
                    generation: 5,
                    open: false,
                },
            ],
        );
        assert_eq!(closed, vec![SlotIndex::new(0, 3)]);
        assert_eq!(
            table.saved(SHAPES, 0),
            vec![
                LinkEntry {
                    generation: 4,
                    open: false
                },
                LinkEntry {
                    generation: 5,
                    open: false
                },
            ]
        );
        assert!(!table.holds(SHAPES, 0, SlotIndex::new(0, 3)));
    }

    /// A saved table names a link the document imports, once, with its table's
    /// entries. Turns red if any of the three is let through.
    #[test]
    fn a_saved_table_is_judged_against_the_links_imported() {
        let two = vec![LinkEntry::EMPTY; 2];
        assert_eq!(
            judge_saved_links(SHAPES, &[("dialed".into(), two.clone())]),
            Ok(())
        );
        assert!(judge_saved_links(SHAPES, &[("stream".into(), two.clone())])
            .is_err_and(|why| why.contains("does not import")));
        assert!(judge_saved_links(
            SHAPES,
            &[
                ("dialed".into(), two.clone()),
                ("dialed".into(), two.clone())
            ]
        )
        .is_err_and(|why| why.contains("twice")));
        assert!(judge_saved_links(SHAPES, &[("datagram".into(), two)])
            .is_err_and(|why| why.contains("holds 2 entries")));
    }

    /// The records the table's events carry are written as the library's
    /// records read them: a handle's generation as the text of its digits, an
    /// enum by its variant's name, and a failure the same locator cannot
    /// recover from never retriable. Turns red if a field is renamed, or a
    /// 64-bit generation written as a JSON number.
    #[test]
    fn each_record_is_written_as_the_library_reads_it() {
        assert_eq!(
            opened_json(
                SlotIndex::new(1, 4_294_967_296),
                Opened {
                    slot_length: 1500,
                    frame_limit: 1400,
                    streamed: true,
                    reliable: false,
                }
            ),
            r#"{"link":{"slot":1,"generation":"4294967296"},"slot_length":1500,"frame_limit":1400,"streamed":true,"reliable":false}"#
        );
        assert_eq!(
            accepted_json(
                SlotIndex::new(0, 2),
                Opened {
                    slot_length: 64,
                    frame_limit: 32,
                    streamed: false,
                    reliable: true,
                },
                "legacy"
            ),
            r#"{"link":{"slot":0,"generation":"2"},"slot_length":64,"frame_limit":32,"streamed":false,"reliable":true,"listener":"legacy"}"#
        );
        assert_eq!(
            DialFailed::deadline().json(),
            r#"{"cause":"deadline","retriable":true}"#
        );
        assert_eq!(
            DialFailed::new(DialCause::InvalidLocator, true).json(),
            r#"{"cause":"invalidLocator","retriable":false}"#
        );
        assert!(!DialFailed::new(DialCause::Unsupported, true).retriable());
        assert!(DialFailed::new(DialCause::Deadline, false).retriable());
        assert!(DialFailed::new(DialCause::Refused, true).retriable());
        assert!(!DialFailed::new(DialCause::Unreachable, false).retriable());
        assert_eq!(
            CloseReason::Unclaimed.json(),
            r#"{"reason":"unclaimed","unsent":0}"#
        );
        assert_eq!(CloseReason::from(HostCause::Peer), CloseReason::Peer);
    }
}
