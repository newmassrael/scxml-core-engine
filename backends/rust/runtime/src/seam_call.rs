// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A call of a seam operation that waits (docs/adr/0243, D1): an operation
//! declared `<sce:operation waits="true">` ends off the engine's thread.
//!
//! The machine's start site checks the call's preconditions and starts a
//! host-run invocation of the type [`SEAM_INVOKE_TYPE`], which the root of the
//! tree of sessions serves for every session of it
//! ([`Engine::serve_seam_calls`]): each start is handed, as a [`SeamCall`], to
//! the one [`SeamCallRunner`] the host keeps, which runs the body where it
//! chooses, never on the engine's thread, and delivers what it answered through
//! the root's inbox (docs/adr/0084) to the session that made the call, as a
//! host-run invocation's ending is.
//!
//! The body runs over the session's own host, which the machine holds once, as
//! a [`SharedHost`]: its acts reach the host through the same lock, so a body
//! and an act of one machine never reach the host at once. So the call is a running invocation of the saved
//! state, a restore starts it again with `restarted` set under the identity it
//! had ([`seam_call_identity`]), a cancel tells the runner, and an ending that
//! arrives after the start it names ended is refused by the token check.
//!
//! The operation's `<sce:returns within>` is the invocation's deadline on the
//! engine's clock: a call not completed by then ends with `error.seam.timeout`
//! and is cancelled. A breach of a clause the call checks after its body ran
//! ends it with `error.seam.contract`, in place of `done.invoke.<id>`.
//!
//! [`SEAM_INVOKE_TYPE`]: crate::host_processor::SEAM_INVOKE_TYPE
//! [`Engine::serve_seam_calls`]: crate::Engine::serve_seam_calls

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::SceSink;

use crate::host_processor::{
    HostInvokeEvent, HostInvokeHandler, HostInvokeRequest, HostInvokeResponse,
};

/// What the body of a call that waits answered, carried into the machine as
/// the ending of its invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeamCallOutcome {
    /// The operation answered: the JSON of the call's completion record, the
    /// `_event.data` of `done.invoke.<id>`.
    Done(String),
    /// A clause of the operation's contract the call checks did not hold of
    /// it: the JSON of the breach (`SeamBreach::data`), the `_event.data` of
    /// `error.seam.contract`.
    Broke(String),
    /// An operation that pulls answered (docs/adr/0243, D2): the JSON of the
    /// call's completion record, as [`Self::Done`] holds it, and the page it
    /// took, which the session takes in with the completion, and not at all
    /// when the completion is refused (a cancel, a deadline, a restore that
    /// started the call again).
    Pulled {
        /// The JSON of the call's completion record, the `_event.data` of
        /// `done.invoke.<id>`.
        data: String,
        /// The page.
        page: PulledPage,
    },
}

/// The page a call of an operation that pulls took (docs/adr/0243, D2): each
/// change an entry of the observed stream the call names, in the source's
/// order, and the cursor the session keeps for the stream after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulledPage {
    /// The observed stream the call names (`sce:observes`).
    pub stream: &'static str,
    /// The cursor the session keeps for the stream once the page is taken in:
    /// the source's next cursor after a page pulled, the empty cursor after a
    /// cursor the source no longer serves, so the next call reads the whole
    /// state again; `None` for an outcome that leaves the cursor as it was.
    pub cursor: Option<Vec<u8>>,
    /// The changes, in the source's order.
    pub changes: Vec<PulledChange>,
}

/// One change of a page a pull took (docs/adr/0243, D2 and D3): the entry of
/// the observed stream it is, with the source's id of the item it changed and
/// the source's version of the change; or one a machine says of another
/// system's thing (docs/adr/0238, step 8), named by its `sce:origin` and its
/// `sce:version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulledChange {
    /// The source's id of the item the change changed.
    pub origin: String,
    /// The source's version of the change, opaque; empty where the source
    /// states none, and the host that appends it names the change by its
    /// record then (D3).
    pub version: Vec<u8>,
    /// The entry: the record's deterministic CBOR, its schema's id and
    /// revision, and the valid time the schema marks.
    pub entry: crate::journal::JournalEntry<crate::NoPrincipal>,
}

/// A change a pull of the machine took in, or one the machine said, that the
/// host has not appended yet (docs/adr/0243, D2; docs/adr/0238, step 8): the
/// observed stream its call names, or the one the host names the machine
/// (`EngineState::observe_into`), and the change (`EngineState::take_observed`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedChange {
    /// The observed stream.
    pub stream: &'static str,
    /// The change.
    pub change: PulledChange,
}

/// The body of the calls of one `<invoke type="sce:seam">` that waits, as the
/// generated machine writes it over `S`, the host's `<Machine>Seams`: it reads
/// the call's arguments from the request it was started with, hands the seam's
/// checked caller the call's identity and the arguments, and answers what the
/// caller answered.
pub type SeamCallBody<S> = fn(&mut S, &HostInvokeRequest, &[u8]) -> SeamCallOutcome;

/// The generated machine's table of the bodies of its calls that wait, by the
/// id of the `<invoke>` that makes each; `None` for an id of no such call.
pub type SeamCallBodies<S> = fn(&str) -> Option<SeamCallBody<S>>;

/// A call of a seam that waits, as the machine's document declares it: what
/// the engine names a call that ran past its deadline by
/// (`StatePolicy::waiting_seam_call`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitingSeamCall {
    /// The name of the seam's document.
    pub seam: &'static str,
    /// The operation called.
    pub operation: &'static str,
    /// The operation's `<sce:returns within>` in microseconds, the call's
    /// deadline on the engine's clock; `None` for an operation that declares
    /// none, whose call has no deadline.
    pub within_us: Option<u64>,
    /// The journal whose entry the call is made for (`sce:for`, docs/adr/0243,
    /// D6): each start of it is named by the entry the session took last of the
    /// journal ([`CarriedEntry`]); `None` for a call made for none, which is
    /// named by its invocation.
    pub made_for: Option<&'static str>,
}

/// What names the calls a follower makes for the entries it carries out
/// (docs/adr/0243, D6): the store whose journals it follows, its machine, and
/// the entry of each journal it took last. The host hands it to a machine it
/// started or restored ([`EngineState::follow`](crate::EngineState::follow)),
/// and then tells the machine of each entry before it hands it the entry
/// ([`Engine::took_entry`](crate::Engine::took_entry)). Not part of
/// a saved state: the host keeps the positions beside it, written with what
/// each entry did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follower {
    /// The identity of the store that keeps the journals (docs/adr/0182, D1),
    /// which a position is an entry of.
    pub store: String,
    /// The machine, by its name in the deployment.
    pub machine: String,
    /// The position of the last entry it took of each journal, by the
    /// journal's name; none for a journal it took no entry of.
    pub taken: std::collections::BTreeMap<String, u64>,
}

/// The entry of a journal a start of a call is made for, and the call
/// (docs/adr/0243, D6): what names the start in place of its invocation, so
/// every start of the call for the entry is one operation, whichever session,
/// incarnation and start of the `<invoke>` makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedEntry {
    /// The identity of the store the entry is of.
    pub store: String,
    /// The entry's position.
    pub position: u64,
    /// The follower's machine, by its name in the deployment.
    pub machine: String,
    /// The name of the seam's document.
    pub seam: String,
    /// The operation called.
    pub operation: String,
}

/// What runs the calls of seams that wait, kept by the host: a task of the
/// host's executor, a thread, or a test's script. Never the engine's thread,
/// which a call that waits must not hold (docs/adr/0243, D1).
///
/// Called on the engine's thread, while the engine starts or cancels the
/// invocation, so neither method runs the call itself: `start` hands it on,
/// and the runner runs it later with [`SeamCall::run`], or in two parts with
/// [`SeamCall::perform`] and [`SeamCallMade::deliver`].
pub trait SeamCallRunner: Send {
    /// Run `call`, which the machine has just started, or a restore has
    /// started again ([`SeamCall::restarted`]).
    fn start(&mut self, call: SeamCall);

    /// The start `cancel` names ended before its call completed: its state
    /// exited, or its deadline passed. A runner that can stop the call stops
    /// it; what the call delivers afterwards is refused by the engine, so one
    /// that cannot stop it may let it run out.
    fn cancel(&mut self, cancel: SeamCallCancel);
}

/// A start of a call of a seam that waits that ended before its call
/// completed, as the runner of the tree is told it: the session that made the
/// call, since the sessions of one tree number their starts each on its own,
/// the `<invoke>` that made it, and the start's token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamCallCancel {
    /// The session whose call it is.
    pub session_id: String,
    /// The id of the `<invoke>` that made the call.
    pub invoke_id: String,
    /// The token of the start that ended.
    pub token: u64,
}

impl SeamCallCancel {
    /// Whether `call` is the start this cancel names.
    pub fn names(&self, call: &SeamCall) -> bool {
        call.session_id == self.session_id
            && call.invoke_id == self.invoke_id
            && call.token == self.token
    }
}

/// The work of a call: its body over the host's seams.
type Work = Box<dyn FnOnce() -> SeamCallOutcome + Send>;

/// The delivery of what a call answered to the engine's inbox: whether the
/// inbox took it.
type Delivery = Box<dyn FnOnce(SeamCallOutcome) -> bool + Send>;

/// The making of the work of a call from the request that starts it and its
/// identity: `None` for an `<invoke>` that makes no call that waits.
type MakeWork = Box<dyn Fn(&HostInvokeRequest, &[u8]) -> Option<Work> + Send>;

/// The delivery of what a call answered to the root's inbox, as the ending of
/// the start of `<invoke id>` `invoke_id` of token `token` in the session
/// `session_id`: whether the inbox took it.
type Deliver = Arc<dyn Fn(&str, &str, u64, SeamCallOutcome) -> bool + Send + Sync>;

/// The host of a machine whose document calls an operation that waits
/// (docs/adr/0243, D1), held once: the machine reaches it through
/// [`SharedHost::held`] for each of its acts, and the bodies of its calls
/// reach the same value on the runner's threads ([`SharedHost::seam_calls`]).
/// So the host is handed to the machine once, and no second value of its seams
/// can drift from the one the machine acts on.
///
/// A body holds the host for the time it runs, so an act of the machine that
/// comes while a body runs waits for it.
pub struct SharedHost<A>(Arc<Mutex<A>>);

impl<A> SharedHost<A> {
    /// Hold `host`.
    pub fn new(host: A) -> Self {
        Self(Arc::new(Mutex::new(host)))
    }

    /// The host, for as long as the guard lives. A body or an act that
    /// panicked left the host as it was, and it is still the machine's.
    pub fn held(&self) -> MutexGuard<'_, A> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The calls of seams that wait this host serves: each runs the body
    /// `bodies`, the generated machine's table of them, gives for its
    /// `<invoke>`, over this host.
    pub fn seam_calls(&self, bodies: SeamCallBodies<A>) -> SeamCalls
    where
        A: Send + 'static,
    {
        let host = Arc::clone(&self.0);
        SeamCalls(Box::new(move |request, identity| {
            let body = bodies(&request.invoke_id)?;
            let host = Arc::clone(&host);
            let request = request.clone();
            let identity = identity.to_vec();
            let work: Work = Box::new(move || {
                let mut host = host.lock().unwrap_or_else(PoisonError::into_inner);
                body(&mut *host, &request, &identity)
            });
            Some(work)
        }))
    }
}

impl<A> core::fmt::Debug for SharedHost<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SharedHost").finish_non_exhaustive()
    }
}

/// The calls of seams that wait one session makes, as its machine serves them
/// (`StatePolicy::seam_calls`): the work of each start, its body over the
/// session's host.
pub struct SeamCalls(MakeWork);

impl core::fmt::Debug for SeamCalls {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCalls").finish_non_exhaustive()
    }
}

/// The serving of the calls of seams that wait of a whole tree of sessions
/// (docs/adr/0045): the one runner the host gave the root
/// ([`Engine::serve_seam_calls`](crate::Engine::serve_seam_calls)), and the
/// delivery of what a call answered to the session that made it, through the
/// root's inbox. Each session is served by an invoker of its own
/// ([`SeamServing::invoker`]), which runs the session's bodies over the
/// session's host and hands the call to this runner.
pub(crate) struct SeamServing {
    runner: Mutex<Box<dyn SeamCallRunner>>,
    deliver: Deliver,
}

impl SeamServing {
    /// Serve with `runner`, delivering through `deliver`.
    pub(crate) fn new(runner: Box<dyn SeamCallRunner>, deliver: Deliver) -> Self {
        Self {
            runner: Mutex::new(runner),
            deliver,
        }
    }

    /// The runner, for one start or cancel. A runner that panicked is the
    /// host's still.
    fn runner(&self) -> MutexGuard<'_, Box<dyn SeamCallRunner>> {
        self.runner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The invoker of the calls of one session, whose machine serves them as
    /// `calls`: each start is handed to the runner as a [`SeamCall`] whose
    /// work is the body `calls` makes, and whose answer is delivered as the
    /// ending of that start in the session that made it; a cancel is handed to
    /// the runner, naming `session_id`, the session's. A start whose
    /// `<invoke>` makes no call that waits is refused, and the document
    /// receives `error.execution`.
    pub(crate) fn invoker(
        serving: &Arc<Self>,
        session_id: String,
        calls: SeamCalls,
    ) -> HostInvokeHandler {
        let serving = Arc::clone(serving);
        Box::new(move |event, _acting| {
            let request = match event {
                HostInvokeEvent::Start(request) => request,
                HostInvokeEvent::Cancel(cancel) => {
                    serving.runner().cancel(SeamCallCancel {
                        session_id: session_id.clone(),
                        invoke_id: cancel.invoke_id,
                        token: cancel.token,
                    });
                    return None;
                }
            };
            let identity = seam_call_identity(&request);
            let Some(work) = (calls.0)(&request, &identity) else {
                return Some(HostInvokeResponse {
                    refusal: Some(crate::json::quote(&format!(
                        "no call of a seam that waits is made at <invoke id='{}'>",
                        request.invoke_id
                    ))),
                    ..HostInvokeResponse::default()
                });
            };
            let deliver = Arc::clone(&serving.deliver);
            let session = request.session_id.clone();
            let ended = request.invoke_id.clone();
            let token = request.token;
            let delivery: Delivery =
                Box::new(move |outcome| deliver(&session, &ended, token, outcome));
            let call = SeamCall::new(
                request.session_id,
                request.invoke_id,
                token,
                request.restarted,
                identity,
                work,
                delivery,
            );
            serving.runner().start(call);
            None
        })
    }
}

/// One start of a call of a seam that waits, handed to the host's
/// [`SeamCallRunner`].
pub struct SeamCall {
    session_id: String,
    invoke_id: String,
    token: u64,
    restarted: bool,
    identity: Vec<u8>,
    work: Work,
    delivery: Delivery,
}

impl SeamCall {
    /// A start of the call made at `<invoke id="invoke_id">` in the session
    /// `session_id`, its token `token`, under `identity`, whose body is
    /// `work` and whose answer is handed to `delivery`.
    pub(crate) fn new(
        session_id: String,
        invoke_id: String,
        token: u64,
        restarted: bool,
        identity: Vec<u8>,
        work: Work,
        delivery: Delivery,
    ) -> Self {
        Self {
            session_id,
            invoke_id,
            token,
            restarted,
            identity,
            work,
            delivery,
        }
    }

    /// The session that makes the call.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// The id of the `<invoke>` that makes the call.
    pub fn invoke_id(&self) -> &str {
        &self.invoke_id
    }

    /// The token of this start, which a [`SeamCallCancel`] for it carries.
    pub fn token(&self) -> u64 {
        self.token
    }

    /// Whether a restore started this call again, the call a saved machine was
    /// running, and not the machine's own start.
    pub fn restarted(&self) -> bool {
        self.restarted
    }

    /// The call's identity ([`seam_call_identity`]): the same for a start and
    /// the start a restore makes of it again, and the world's handle of the
    /// call is made of it.
    pub fn identity(&self) -> &[u8] {
        &self.identity
    }

    /// Run the call's body, and hold what it answered until it is delivered.
    pub fn perform(self) -> SeamCallMade {
        SeamCallMade {
            outcome: (self.work)(),
            delivery: self.delivery,
        }
    }

    /// Run the call's body and deliver what it answered: whether the engine's
    /// inbox took it, which it does not once the engine is gone.
    pub fn run(self) -> bool {
        self.perform().deliver()
    }
}

impl core::fmt::Debug for SeamCall {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCall")
            .field("session_id", &self.session_id)
            .field("invoke_id", &self.invoke_id)
            .field("token", &self.token)
            .field("restarted", &self.restarted)
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

/// A call whose body has run, holding what it answered until it is delivered.
pub struct SeamCallMade {
    outcome: SeamCallOutcome,
    delivery: Delivery,
}

impl SeamCallMade {
    /// What the body answered.
    pub fn outcome(&self) -> &SeamCallOutcome {
        &self.outcome
    }

    /// Post what the body answered to the engine's inbox, as the ending of the
    /// start that made the call: whether the inbox took it. The engine applies
    /// it at its next boundary, and refuses it there when that start has ended
    /// since (a cancel, a deadline, a restore that started the call again).
    pub fn deliver(self) -> bool {
        (self.delivery)(self.outcome)
    }
}

impl core::fmt::Debug for SeamCallMade {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCallMade")
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

/// The identity of the call `request` starts. A call made for the entry of a
/// journal is named by the entry (docs/adr/0243, D6): the deterministic CBOR
/// array `["fact", store identity, position, machine, seam, operation]`, the
/// same for every start of the call for the entry ([`CarriedEntry`]). Any other
/// is named by its invocation: the array
/// `[session id, incarnation, invoke id, start]` (docs/adr/0243, D1; ADR 0150,
/// D6), the incarnation a byte string of its 16 bytes, which a restore keeps,
/// since it starts the call again in the same session under the start number it
/// had (docs/adr/0107, D4). A start the document makes after the call ended
/// takes the next number, and a session made again under the id it had holds
/// another incarnation, so each makes a new identity. A session restored from a
/// saved state that held no incarnation is named by the array without the
/// member, the identity its calls were started under. The bytes are the ones a
/// host tags an invocation's identity by (`sce_rust_crypto::credential`,
/// `identity_array`), so a call and an operation of the host agree on them. The
/// two arrays never have one length, so no identity of one form is one of the
/// other.
pub fn seam_call_identity(request: &HostInvokeRequest) -> Vec<u8> {
    let mut sink = Identity(Vec::new());
    let written = match &request.carried {
        Some(entry) => write_carried(&mut sink, entry),
        None => write_invocation(&mut sink, request),
    };
    match written {
        Ok(()) => sink.0,
        Err(never) => match never {},
    }
}

/// The first member of the identity of a call made for the entry of a journal.
const CARRIED: &str = "fact";

/// Write the identity of a call made for `entry`.
fn write_carried(
    sink: &mut Identity,
    entry: &CarriedEntry,
) -> Result<(), core::convert::Infallible> {
    cbor::write_array_head(sink, 6)?;
    cbor::write_text(sink, CARRIED)?;
    cbor::write_text(sink, &entry.store)?;
    cbor::write_uint(sink, entry.position)?;
    cbor::write_text(sink, &entry.machine)?;
    cbor::write_text(sink, &entry.seam)?;
    cbor::write_text(sink, &entry.operation)
}

/// Write the identity of the invocation `request` starts.
fn write_invocation(
    sink: &mut Identity,
    request: &HostInvokeRequest,
) -> Result<(), core::convert::Infallible> {
    cbor::write_array_head(sink, 3 + u64::from(request.incarnation.is_some()))?;
    cbor::write_text(sink, &request.session_id)?;
    if let Some(incarnation) = &request.incarnation {
        cbor::write_bytes(sink, incarnation)?;
    }
    cbor::write_text(sink, &request.invoke_id)?;
    cbor::write_uint(sink, request.start)
}

/// The bytes of an identity as they are written.
struct Identity(Vec<u8>);

impl SceSink for Identity {
    type Error = core::convert::Infallible;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }

    fn position(&self) -> usize {
        self.0.len()
    }

    fn write_u8(&mut self, b: u8) -> Result<(), Self::Error> {
        self.0.push(b);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(session_id: &str, invoke_id: &str, start: u64) -> HostInvokeRequest {
        HostInvokeRequest {
            processor_type: crate::host_processor::SEAM_INVOKE_TYPE.to_string(),
            invoke_id: invoke_id.to_string(),
            session_id: session_id.to_string(),
            start,
            ..HostInvokeRequest::default()
        }
    }

    /// The identity is the array of four, each item in its shortest head, and
    /// of three where the session holds no incarnation. Red if an item is left
    /// out, or the order changes.
    #[test]
    fn an_identity_is_the_session_its_incarnation_the_invocation_and_the_start() {
        let none = request("s", "f", 1);
        assert_eq!(
            seam_call_identity(&none),
            [0x83, 0x61, b's', 0x61, b'f', 0x01]
        );
        let held = HostInvokeRequest {
            incarnation: Some([7; 16]),
            ..none
        };
        let mut written = vec![0x84, 0x61, b's', 0x50];
        written.extend([7; 16]);
        written.extend([0x61, b'f', 0x01]);
        assert_eq!(seam_call_identity(&held), written);
    }

    /// A restart keeps the identity, whatever its token; the next start does
    /// not. Red if the token, or the restart's mark, were read into it.
    #[test]
    fn a_restart_keeps_the_identity_and_the_next_start_does_not() {
        let first = request("root", "fetch", 1);
        let mut again = first.clone();
        again.token = 7;
        again.restarted = true;
        assert_eq!(seam_call_identity(&first), seam_call_identity(&again));
        assert_ne!(
            seam_call_identity(&first),
            seam_call_identity(&request("root", "fetch", 2))
        );
    }

    /// docs/adr/0243, D6: a call made for the entry of a journal is the array of
    /// six, each item in its shortest head, whatever the session, its
    /// incarnation, the `<invoke>` and the start that make it. Red if an item is
    /// left out, the order changes, or one of those four is read into it.
    #[test]
    fn a_call_made_for_an_entry_is_named_by_the_entry() {
        let made = HostInvokeRequest {
            carried: Some(Box::new(CarriedEntry {
                store: "s".to_string(),
                position: 7,
                machine: "m".to_string(),
                seam: "t".to_string(),
                operation: "c".to_string(),
            })),
            ..request("root", "create", 1)
        };
        let mut written = vec![0x86, 0x64];
        written.extend(b"fact");
        written.extend([0x61, b's', 0x07, 0x61, b'm', 0x61, b't', 0x61, b'c']);
        assert_eq!(seam_call_identity(&made), written);
        let made_again = HostInvokeRequest {
            session_id: "another-root".to_string(),
            incarnation: Some([2; 16]),
            invoke_id: "create_again".to_string(),
            start: 9,
            ..made.clone()
        };
        assert_eq!(seam_call_identity(&made_again), written);
        let next = HostInvokeRequest {
            carried: made.carried.map(|mut entry| {
                entry.position = 8;
                entry
            }),
            ..request("root", "create", 1)
        };
        assert_ne!(seam_call_identity(&next), written, "another entry");
    }

    /// A session made again under the id it had makes another call at the same
    /// start. Red if the incarnation is not read into the identity.
    #[test]
    fn a_session_made_again_makes_another_call() {
        let first = HostInvokeRequest {
            incarnation: Some([1; 16]),
            ..request("root", "fetch", 1)
        };
        let made_again = HostInvokeRequest {
            incarnation: Some([2; 16]),
            ..first.clone()
        };
        assert_ne!(seam_call_identity(&first), seam_call_identity(&made_again));
    }
}
