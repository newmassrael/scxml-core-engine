// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The host half of a Rust Mesh endpoint: the [`Router`] core put to work
//! with a transport, a clock and a source of randomness, and joined to an
//! engine.
//!
//! The router decides and this module performs. A transmission that fails
//! is retried on the binding's schedule (§mesh-10.10) or given up as its
//! §mesh-16.7 row; an event the router releases, and every row it raises, becomes
//! an [`EngineEvent`] carrying the `_event` fields the C++ core gives the
//! same event (sce/include/mesh/MeshDispatch.h), so a document cannot tell
//! which core it runs beside. A Mesh request the router ends becomes the
//! call that ends its invocation (§mesh-9.5).
//!
//! What the engine must be told is queued rather than handed back from the
//! send handler. The engine raises a handler's answer with no origin, where
//! the C++ core raises a row as an envelope from its own machine; one queue,
//! drained by [`apply_to`], is what keeps the two cores' `_event` identical
//! for a row observed while sending and one observed while receiving, and
//! keeps an invocation's end in order with the events around it.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{
    BlobDoor, Engine, EventMetadata, HostInvokeEvent, HostInvokeRequest, HostInvokeResponse,
    HostSendRequest, MeshCall, Principal, PrincipalSlot, RevokedPerson, StatePolicy,
};

use crate::addressed::{self, Addressee, Behind};
use crate::causal::{CausalLayer, Dot, Refusal, Start};
use crate::checkpoint::{Checkpoint, CheckpointError, Clocks, EndpointSection, RetryState};
use crate::generated::rpc_status::RpcStatus;
use crate::outbound::{AfterFailure, Attempts};
use crate::quote::Quoted;
use crate::router::{
    is_request, Effect, Invoked, Router, RouterError, Standing, StoredRefusal, ENDED_INCARNATION,
    ENDED_PERSON, UNBOUND,
};
use crate::rpc::parse_uuid_text;
use crate::signal::Signal;

/// The `<send type>` a Mesh send is lowered to — the runtime's constant, so
/// the type this crate serves is the one the engine's router door registers.
pub use sce_rust_runtime::MESH_PROCESSOR_TYPE;

/// The `<invoke type>` a Mesh request is lowered to, and the
/// `_event.origintype` of the event that ends it (§mesh-9.5).
pub use sce_rust_runtime::MESH_RPC_INVOKE_TYPE;

/// `_event.origin` of a Mesh-delivered event is this scheme and the sending
/// machine's name (§mesh-10.7) — the C++ core's `kMeshOriginScheme`. The
/// runtime's constant, so the origin this crate writes is the one the engine
/// writes when it ends a Mesh request.
pub use sce_rust_runtime::MESH_ORIGIN_SCHEME;

/// Why a transport declined a transmission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportFailure {
    /// Whether sending the same bytes again could succeed — the transport's
    /// reading of its own failure. A terminal one is given up at once.
    pub retryable: bool,
    /// The transport's own words, carried as the row's `transport_error`.
    pub message: Option<String>,
    /// `Some(depth)` when the transport's own queue for the peer already held `depth` envelopes
    /// and took no more (the HTTPS binding's mailbox, SCE_MESH.md section 22.3): §mesh-16.7 row 9,
    /// `backpressureDrop`, raised at once and never retried, since sending again only meets the
    /// same full queue. `None` for every other failure.
    pub queue_full: Option<u32>,
}

impl TransportFailure {
    /// The end of an envelope written for an incarnation of an instance that ended before it was
    /// sent, which is sent to no other (docs/adr/0116, D1): the instance may act for another
    /// person now. Its one user is the HTTPS server's mailbox.
    #[cfg(feature = "https")]
    pub(crate) fn of_an_ended_incarnation() -> Self {
        Self {
            retryable: false,
            message: Some(ENDED_INCARNATION.to_string()),
            queue_full: None,
        }
    }

    /// The end of an envelope to an instance where the one its address was given for does not
    /// stand, for the reason `why` (docs/adr/0116, the amendment of 2026-12-28).
    #[cfg(feature = "https")]
    pub(crate) fn of_an_address(why: &str) -> Self {
        Self {
            retryable: false,
            message: Some(why.to_string()),
            queue_full: None,
        }
    }
}

/// An envelope the endpoint sends ([`Transport::transmit_attempt`]), with what the endpoint knows
/// of it beside its peer. A transport that wraps another hands it on whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sending<'a> {
    /// The envelope's bytes.
    pub bytes: &'a [u8],
    /// The attempts made to send it before this one (§mesh-16.7 row 3), none for a new one.
    pub attempts: Attempts,
    /// The incarnation it was written for of the instance of an open machine the peer is
    /// (docs/adr/0116, D1); `None` for a peer that is no instance, and for one whose incarnation
    /// the machine was not told. A transport that keeps what it is given for an instance until its
    /// next exchange (the HTTPS binding's mailbox) refuses one written for an incarnation that
    /// ended, and gives the next incarnation nothing that was written for the last.
    ///
    /// Where the machine itself is an instance that dials the peer, the incarnation under which it
    /// acts for a person there ([`Endpoint::act_under`]), and `None` while it acts for nobody. The
    /// client of such an instance refuses one sent for another than who acts by then, so nothing is
    /// carried for a person that was sent for somebody else.
    pub under: Option<u64>,
    /// Who the incarnation `under` of the instance acts for, as the machine was told; `None` where it
    /// was told of none, and where the machine's instances act for no person.
    pub behind: Option<Behind>,
    /// For whom the address it was sent to was given (docs/adr/0116, the amendment of 2026-12-28). A
    /// transport that keeps what it is given for an instance gives it to nobody else.
    pub addressed: Addressee,
}

impl<'a> Sending<'a> {
    /// `bytes`, sent for the first time, for no incarnation known and to no address that names
    /// anybody.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            attempts: Attempts::default(),
            under: None,
            behind: None,
            addressed: Addressee::Incarnation,
        }
    }
}

/// Moves envelope bytes to a peer. Bytes that arrive go to
/// [`Endpoint::receive`]; how they arrive is the transport's.
pub trait Transport: Send {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure>;

    /// Move the envelope `sending` to `peer`. The endpoint transmits every
    /// envelope through this.
    ///
    /// A transport that answers a transmission at once, as it took it or
    /// failed it, keeps nothing of [`Sending::attempts`]: the endpoint counts
    /// the failure it is answered. One that takes the bytes into a queue of its
    /// own and may hand them back later, unsent ([`crate::link::LinkEvent::Unsent`]:
    /// the WebSocket link that closed before writing them, the HTTPS exchange
    /// that did not deliver them), keeps them with the bytes and hands them
    /// back with the bytes, so that the endpoint counts on from them and a
    /// send its peer keeps refusing runs out of its retries.
    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        self.transmit(peer, sending.bytes)
    }

    /// Move envelope bytes to one member of the group the causal peer `peer`
    /// is: the machine `member` of its view, whose `causalVector` they answer
    /// (docs/adr/0085, section 3.4). The member must read them as it reads
    /// what `peer` carries, so that they reach its causal binding and no
    /// other.
    ///
    /// Every transport says how, and none inherits an answer; each sends them
    /// to that member alone. One whose medium lets the sender choose the name
    /// the member reads them by (a Zenoh inbox key, a simulated link that
    /// carries the group's name) puts them under that name. One whose way to
    /// the group is a relay every member dialled by the group's name (the
    /// WebSocket and HTTPS bindings) puts them on the link to the relay in a
    /// link frame that names the member (SCE_MESH.md sections 18.2 and 22.2),
    /// which the relay forwards over that member's link alone.
    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure>;

    /// Subscribe this machine to, or end its subscription to, a value `peer` publishes
    /// (docs/adr/0152, D6), as `ask` says. `Some` when this transport carries the subscriptions
    /// to `peer`'s values itself, the HTTPS binding's dialing side as patterns 10 to 13, with
    /// whether it took the ask: what the subscription delivers it tells as
    /// [`crate::link::LinkEvent::Notified`] and [`crate::link::LinkEvent::Unsubscribed`]. `None`
    /// when it does not, and the endpoint sends the ask as it sends any event.
    fn subscribe(
        &mut self,
        peer: &str,
        ask: &ValueAsk<'_>,
    ) -> Option<Result<(), TransportFailure>> {
        let _ = (peer, ask);
        None
    }
}

/// A machine's ask of a value a peer publishes (docs/adr/0152, D6): `event.subscribe.<value>` or
/// `event.unsubscribe.<value>` sent to the peer, with the event's data, from which a publisher
/// that keys its sessions by a field of it reads the session's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueAsk<'a> {
    /// The name of the value: the id of the publisher's variable.
    pub value: &'a str,
    /// Whether the ask ends the subscription.
    pub ends: bool,
    /// The event's data, JSON text.
    pub data: &'a str,
}

impl<'a> ValueAsk<'a> {
    /// The ask an event named `event`, with `data`, makes of a value: `None` for an event of
    /// another name.
    pub fn of(event: &'a str, data: &'a str) -> Option<Self> {
        let (value, ends) = match event.strip_prefix("event.subscribe.") {
            Some(value) => (value, false),
            None => (event.strip_prefix("event.unsubscribe.")?, true),
        };
        (!value.is_empty()).then_some(ValueAsk { value, ends, data })
    }
}

/// What the core leaves to the host: the time, and the randomness an
/// envelope id and a retry's jitter need.
pub trait Environment: Send {
    /// A monotonic clock, in milliseconds.
    fn now_ms(&mut self) -> i64;
    /// The wall clock, in milliseconds since the Unix epoch — what a
    /// request's `deadline_unix_ms` is written in (§mesh-9.5).
    fn now_unix_ms(&mut self) -> u64;
    /// A fresh UUID v7 (§mesh-7.5): an envelope's id, or the wire
    /// `invoke_id` a request is correlated by.
    fn envelope_id(&mut self) -> [u8; 16];
    /// A non-negative number drawn uniformly, for a retry's jitter.
    fn jitter_draw(&mut self) -> i64;
}

/// An event for the engine's external queue, by name, with its `_event`.
#[derive(Debug, Clone)]
pub struct EngineEvent {
    pub name: String,
    pub metadata: EventMetadata,
    /// The person the instance that sent it acted for when its edge took it in
    /// (docs/adr/0116, D3; [`Endpoint::receive_member_for`]), `None` for every
    /// other event. No field of `_event`: [`apply_to`] tells it to a machine
    /// whose document reads a person, beside the event, and a machine whose
    /// document reads none holds none.
    pub principal: Option<Box<Principal>>,
}

/// One thing the host must tell its engine, in the order the endpoint came
/// to know it.
#[derive(Debug, Clone)]
pub enum EngineCall {
    /// Raise this event on the external queue.
    Raise(EngineEvent),
    /// End the start `token` of the Mesh request `invoke_id` — with
    /// `done.invoke`, or with `error.invoke` when `failed` — carrying `data`
    /// as `_event.data`. `source` is the machine that answered, `None` for a
    /// deadline the requester reached itself.
    EndInvoke {
        invoke_id: String,
        token: u64,
        failed: bool,
        data: String,
        source: Option<String>,
    },
}

/// What the runtime applies: the one body that tells an engine what its
/// endpoint has for it ([`EngineState::apply_mesh_call`](sce_rust_runtime::EngineState::apply_mesh_call)), for a top-level
/// machine ([`apply_to`]) and for a child session alike.
impl From<EngineCall> for MeshCall {
    fn from(call: EngineCall) -> Self {
        match call {
            // No `MeshCall` holds a person: a machine is told one through
            // [`apply_to`], and a child session, whose events come from no edge
            // of an instance, is told none (docs/adr/0116, D3).
            EngineCall::Raise(EngineEvent { name, metadata, .. }) => {
                MeshCall::Raise { name, metadata }
            }
            EngineCall::EndInvoke {
                invoke_id,
                token,
                failed,
                data,
                source,
            } => MeshCall::EndInvoke {
                invoke_id,
                token,
                failed,
                data,
                source,
            },
        }
    }
}

/// What the endpoint has to tell its engine, kept as what makes the call, so
/// that a checkpoint can hold it (SCE_MESH.md section 10.11); the call is built
/// when the host takes it ([`Endpoint::take_calls`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Told {
    /// An event that arrived from `source`, or a row this machine raises as
    /// `source`, with the `_event` fields a Mesh event carries.
    Event {
        name: String,
        data: String,
        source: String,
        send_id: String,
        invoke_id: String,
        /// The person the instance `source` acted for when its edge took the event in
        /// (`_x.principal`, docs/adr/0116, D3; [`Endpoint::receive_member_for`]), `None` for
        /// every other event. A checkpoint holds none ([`Endpoint::seal`]). Boxed: few
        /// events carry one, and an event said for nobody costs a pointer.
        principal: Option<Box<Principal>>,
    },
    /// The end of the start `token` of the Mesh request `invoke_id`.
    End {
        invoke_id: String,
        token: u64,
        failed: bool,
        data: String,
        source: Option<String>,
    },
}

impl Told {
    fn call(self) -> EngineCall {
        match self {
            Told::Event {
                name,
                data,
                source,
                send_id,
                invoke_id,
                principal,
            } => EngineCall::Raise(EngineEvent {
                name,
                metadata: EventMetadata {
                    // §mesh-10.7: an inbound request's invokeid, which a
                    // reply sent while it is handled carries back.
                    invoke_id,
                    ..mesh_metadata(data, &source, send_id)
                },
                principal,
            }),
            Told::End {
                invoke_id,
                token,
                failed,
                data,
                source,
            } => EngineCall::EndInvoke {
                invoke_id,
                token,
                failed,
                data,
                source,
            },
        }
    }
}

/// A transmission waiting out its backoff.
struct Retry {
    peer: String,
    bytes: Vec<u8>,
    attempts: Attempts,
    due_ms: i64,
    addressed: Addressee,
}

/// One machine's Mesh endpoint on a host.
pub struct Endpoint<T, E> {
    router: Router,
    transport: T,
    environment: E,
    retries: Vec<Retry>,
    to_engine: Vec<Told>,
    host_errors: Vec<RouterError>,
    /// The events a link may not deliver to the machine, by link
    /// ([`Self::forbid_events_from`]).
    forbidden: std::collections::BTreeMap<String, Vec<String>>,
    /// What decides, event by event, whether what arrived may reach the machine
    /// ([`Self::set_admission`]).
    admission: Option<Box<dyn Admission>>,
    /// What the host writes into an event as it leaves ([`Self::set_sealer`]).
    sealer: Option<Box<dyn Sealer>>,
    /// For whom each request the machine starts is asked ([`Self::set_quoter`]).
    quoter: Option<Box<dyn Quoter>>,
    /// The verdicts of the causal layers on the changes the machine sent, in
    /// the order they were given ([`Self::take_verdicts`]).
    verdicts: Vec<CausalVerdict>,
    /// What the machine holds of its subscriptions to the values each peer
    /// publishes, as its link last told it (docs/adr/0152, D7;
    /// [`Self::peer_values_held`]), by peer: kept by the next checkpoint.
    values: std::collections::BTreeMap<String, crate::values::holding::Holding>,
    /// The observed stream the machine's observations are entries of
    /// ([`Self::observe_into`]).
    observes: Option<&'static str>,
    /// Whether the write that keeps the machine's state ends the persons the
    /// machine says stand no more ([`Self::serve_revocations`]).
    revokes: bool,
    /// Those the machine said, and nobody took yet ([`Self::take_revoked`]).
    revoked: Vec<RevokedPerson>,
    /// What every reference to a blob the machine's sessions pass is held to
    /// ([`Self::open_blob_door`]).
    blob_door: Option<Arc<dyn BlobDoor>>,
    /// What holds the references of an event that crosses to or from another party
    /// ([`Self::hold_blobs_by`]).
    blob_crossing: Option<Arc<dyn BlobCrossing>>,
}

/// The verdict of a causal peer's layer on a change the machine sent to it
/// (docs/adr/0085, section 3, "offer and verdict").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CausalVerdict {
    /// Tagged with `dot`. The host records it with its dot in the copy's
    /// journal and then calls [`Endpoint::committed`], which releases it.
    Accepted { peer: String, dot: Dot },
    /// Refused: it took no number and no copy takes it in.
    Refused { peer: String, refusal: Refusal },
}

/// What the host asks of an event that arrived before the machine is told of it. It sees the
/// link the event came on (which the host authenticated), the event's name, and its data as
/// the sender wrote it, and answers with the reason when the event may not reach the machine.
///
/// An admission is where a rule that needs the event's content is kept, which a machine of the
/// statically typed data model cannot do for itself: it reads no `_event` but the payload, so
/// it cannot tell who sent an event, or check a signature the payload carries.
pub trait Admission: Send {
    /// `Ok(None)` when `event`, which `peer`'s link delivered with `data` for its payload, may
    /// reach the machine as it is; `Ok(Some(data))` when it may, with `data` in place of what
    /// arrived (the admission took out what was written for the host and not for the machine);
    /// `Err` with the reason when it may not.
    fn admit(&mut self, peer: &str, event: &str, data: &str) -> Result<Option<String>, String>;
}

/// What the host writes into an event as it leaves, after the machine sent it and before it is
/// put in an envelope: the half of an [`Admission`] that is on the sending side. A machine
/// that does not carry a proof of its own sends (a signature, a token) leaves the host to add
/// it, and the receiving host's admission takes it out again.
pub trait Sealer: Send {
    /// `Ok(Some(data))` when `event`, which the machine sent to `target` with `data`, leaves with
    /// other data; `Ok(None)` when it leaves as it is; and `Err` with the reason when it must not
    /// leave at all (a write the host cannot sign or seal as the list requires): it is dropped,
    /// told to the host as [`RouterError::EventNotSealed`], and nothing else is sent in its place.
    fn seal(&mut self, target: &str, event: &str, data: &str) -> Result<Option<String>, String>;
}

/// What holds the references to blobs of an event that crosses between the machine and another
/// party (docs/adr/0153, D3). A session holds its blobs by handles of its own, so within its tree a
/// reference goes in transit ([`BlobDoor`]); a client is given handles it asks the store by, and
/// what it sends back names them.
pub(crate) trait BlobCrossing: Send + Sync {
    /// The data `event` leaves for `peer` with in place of `data`, each reference of it as `peer`
    /// is to have it; `None` where it holds none to write.
    fn leaves(&self, peer: &str, event: &str, data: &str) -> Option<String>;

    /// The data `event` of `peer` reaches the machine with in place of `data`, each reference of it
    /// in transit; `None` where it holds none to write, and the reason where it names a blob that
    /// `peer` does not hold.
    fn arrives(&self, peer: &str, event: &str, data: &str) -> Result<Option<String>, &'static str>;

    /// `envelope`, an answer `peer` was given before, goes to it again.
    fn repeats(&self, peer: &str, envelope: &[u8]);
}

/// For whom the host's machine asks, of each request it starts (docs/adr/0194, A1): a gate that
/// judged the credential of a caller says so here, and the request leaves quoting them. A document
/// cannot say it, nor an event it is told: who a caller is is the host's to judge.
pub trait Quoter: Send {
    /// `Ok(Some(quoted))` when `request` is asked for `quoted`; `Ok(None)` when it is the machine's
    /// own; and `Err` with the reason when it must not leave, as one for a caller the host cannot
    /// name must not: the machine is told that it could not start, and the host
    /// [`RouterError::RequestNotQuoted`].
    fn quote(&mut self, request: &HostInvokeRequest) -> Result<Option<Quoted>, String>;
}

impl<T: Transport, E: Environment> Endpoint<T, E> {
    pub fn new(router: Router, transport: T, environment: E) -> Self {
        Self {
            router,
            transport,
            environment,
            retries: Vec::new(),
            to_engine: Vec::new(),
            host_errors: Vec::new(),
            forbidden: std::collections::BTreeMap::new(),
            admission: None,
            sealer: None,
            quoter: None,
            verdicts: Vec::new(),
            values: std::collections::BTreeMap::new(),
            observes: None,
            revokes: false,
            revoked: Vec::new(),
            blob_door: None,
            blob_crossing: None,
        }
    }

    /// Hold every reference to a blob that leaves a session of the machine's
    /// tree, and every one it takes in, to `door` (docs/adr/0153, D3): called
    /// before [`register`], which hands it to the engine, so that the machine's
    /// initial configuration passes it as every later run does.
    pub fn open_blob_door(&mut self, door: Arc<dyn BlobDoor>) {
        self.blob_door = Some(door);
    }

    /// Hold every reference to a blob of an event the machine sends another party, and of one it is
    /// sent, to `crossing`: an event that names a blob its sender does not hold is dropped and told
    /// to the host as [`RouterError::EventNotAdmitted`], and a request is answered with the refusal.
    pub(crate) fn hold_blobs_by(&mut self, crossing: Arc<dyn BlobCrossing>) {
        self.blob_crossing = Some(crossing);
    }

    /// The door the endpoint was given for the machine's references to blobs.
    pub(crate) fn blob_door(&self) -> Option<Arc<dyn BlobDoor>> {
        self.blob_door.clone()
    }

    /// Name `stream` the observed stream the observations its machine's
    /// document says are entries of (docs/adr/0238, step 8): the stream its
    /// deployment names the machine the `inbound` of. The document names none, so
    /// a machine served by an endpoint that was told none is refused each it says.
    /// Called before [`register`], which hands it to the engine, so that the
    /// machine's initial configuration may say one as every later run may.
    pub fn observe_into(&mut self, stream: &'static str) {
        self.observes = Some(stream);
    }

    /// Serve the machine the processor by which its document says that a person
    /// stands no more (docs/adr/0238, step 8): called before [`register`], which
    /// registers it, by a host whose write of the machine's state ends every
    /// incarnation that acts for whom [`Self::take_revoked`] names. The machine of
    /// an endpoint that was told nothing has no such processor, and the send is its
    /// `error.execution`.
    pub fn serve_revocations(&mut self) {
        self.revokes = true;
    }

    /// Keep `person`, whom the machine says stands no more, after those it said
    /// before: what the processor [`register`] registers does with each.
    pub fn revoke(&mut self, person: RevokedPerson) {
        self.revoked.push(person);
    }

    /// The persons the machine said stand no more since the last take, in the
    /// order said, leaving none: what the host's write of the checkpoint that
    /// holds the machine's state now ends with it.
    pub fn take_revoked(&mut self) -> Vec<RevokedPerson> {
        core::mem::take(&mut self.revoked)
    }

    /// Start the causal layer of the causal peer `peer` (see
    /// [`Router::start_causal`]).
    pub fn start_causal(
        &mut self,
        peer: &str,
        start: Start,
        room: usize,
        announce_every_ms: i64,
    ) -> Result<(), RouterError> {
        self.router
            .start_causal(peer, start, room, announce_every_ms)
    }

    /// The verdicts of the causal layers on what the machine sent, in order.
    /// The host records each accepted change in the copy's journal, calls
    /// [`Self::committed`] once the record is committed, and tells the copy of
    /// each refusal.
    pub fn take_verdicts(&mut self) -> Vec<CausalVerdict> {
        core::mem::take(&mut self.verdicts)
    }

    /// The causal layer of the causal peer `peer`, once the host started it
    /// (see [`Router::causal_layer`]): its replica, its delivered vector, what
    /// it holds and what its log keeps.
    pub fn causal_layer(&self, peer: &str) -> Option<&CausalLayer<Vec<u8>>> {
        self.router.causal_layer(peer)
    }

    /// When a causal layer with work is next owed its `causalVector` (see
    /// [`Router::next_announce_due_ms`]): with [`Self::next_retry_due_ms`],
    /// the time a host that owns time sleeps until before its next
    /// [`tick`](Self::tick).
    pub fn next_announce_due_ms(&self) -> Option<i64> {
        self.router.next_announce_due_ms()
    }

    /// The host committed the journal record of `dot`, a change sent to the
    /// causal peer `peer`: it, and every accepted change before it, leaves.
    pub fn committed(&mut self, peer: &str, dot: Dot) {
        let now = self.environment.now_ms();
        let effects = self.router.committed(peer, dot, now);
        self.apply(effects);
    }

    /// Put `sealer` behind the machine: what the machine sends is shown to it, and leaves with
    /// the data it answers with. Replaces the one set before.
    pub fn set_sealer(&mut self, sealer: Box<dyn Sealer>) {
        self.sealer = Some(sealer);
    }

    /// Put `quoter` behind the machine: every request the machine starts is shown to it, and quotes
    /// whom it answers with ([`Router::invoke_quoting`]). Replaces the one set before.
    pub fn set_quoter(&mut self, quoter: Box<dyn Quoter>) {
        self.quoter = Some(quoter);
    }

    /// Put `admission` in front of the machine: every event that arrives and is not already
    /// forbidden by its link ([`Self::forbid_events_from`]) is shown to it, and one it does
    /// not admit is dropped and told to the host as [`RouterError::EventNotAdmitted`]. Replaces
    /// the one set before.
    pub fn set_admission(&mut self, admission: Box<dyn Admission>) {
        self.admission = Some(admission);
    }

    /// The events the link `peer` may not deliver to the machine: what arrives on it under
    /// one of these names is dropped before the machine is told, and the host is told
    /// instead ([`RouterError::EventForbidden`]). An empty list lifts it.
    ///
    /// The link is what the host authenticated when it accepted the connection (the token it
    /// checked, the certificate it verified), and the envelope is whatever the peer wrote,
    /// its `source` among it: so what a link may say is decided here, where the link is known,
    /// and not by a machine that is told who sent an event by the event. A hub that lets a
    /// member write by its role forbids the writes on the links of the members that may not.
    pub fn forbid_events_from(&mut self, peer: &str, events: &[&str]) {
        if events.is_empty() {
            self.forbidden.remove(peer);
        } else {
            self.forbidden.insert(
                peer.to_string(),
                events.iter().map(|event| (*event).to_string()).collect(),
            );
        }
    }

    /// Perform a `<send type="sce:mesh">` the engine handed its host. A subscribe to a value of
    /// a peer, or its end, is the transport's when it carries the peer's subscriptions
    /// (docs/adr/0152, D6; [`Transport::subscribe`]); a transport that does not take it fails it
    /// as a send, section 16.7 row 2.
    pub fn send(&mut self, request: &HostSendRequest) {
        if let (Some(ask), Some(peer)) = (
            ValueAsk::of(&request.event_name, &request.event_data),
            sce_rust_runtime::helpers::send::mesh_peer(&request.target),
        ) {
            match self.transport.subscribe(peer, &ask) {
                Some(Ok(())) => return,
                Some(Err(failure)) => {
                    self.raise(
                        Some(peer),
                        &Signal::SendFailed {
                            transport_error: failure.message,
                        },
                    );
                    return;
                }
                None => {}
            }
        }
        let id = self.environment.envelope_id();
        let now = self.environment.now_ms();
        let sealed = match self.sealer.as_mut() {
            Some(sealer) => {
                match sealer.seal(&request.target, &request.event_name, &request.event_data) {
                    Ok(sealed) => sealed,
                    Err(reason) => {
                        self.host_errors.push(RouterError::EventNotSealed {
                            target: request.target.clone(),
                            event: request.event_name.clone(),
                            reason,
                        });
                        return;
                    }
                }
            }
            None => None,
        };
        let named = self.blob_crossing.as_ref().and_then(|crossing| {
            let peer = sce_rust_runtime::helpers::send::mesh_peer(&request.target)?;
            let data = sealed.as_deref().unwrap_or(&request.event_data);
            crossing.leaves(peer, &request.event_name, data)
        });
        let effects = match named.or(sealed) {
            Some(event_data) => self.router.send(
                &HostSendRequest {
                    event_data,
                    ..request.clone()
                },
                id,
                now,
            ),
            None => self.router.send(request, id, now),
        };
        self.apply(effects);
    }

    /// Start an `<invoke type="sce:mesh-rpc">` the engine handed its host,
    /// answering the engine as a host invoker does: with nothing when the
    /// request is on its way — its end is queued later — or with a refusal
    /// when it cannot reach the wire (§mesh-9.5's pre-envelope tier).
    pub fn invoke(&mut self, request: &HostInvokeRequest) -> HostInvokeResponse {
        let wire_id = self.environment.envelope_id();
        let id = self.environment.envelope_id();
        let now = self.environment.now_ms();
        let now_unix = self.environment.now_unix_ms();
        let quoted = match self.quoter.as_mut().map(|quoter| quoter.quote(request)) {
            None => Ok(None),
            Some(asked) => asked.map_err(|reason| RouterError::RequestNotQuoted {
                target: request.src.clone(),
                reason,
            }),
        };
        let invoked = quoted.and_then(|quoted| match quoted {
            Some(quoted) => self
                .router
                .invoke_quoting(request, &quoted, wire_id, id, now, now_unix),
            None => self.router.invoke(request, wire_id, id, now, now_unix),
        });
        match invoked {
            Ok(Invoked::Started(effects)) => {
                self.apply(Ok(effects));
                HostInvokeResponse::default()
            }
            Ok(Invoked::Refused(data)) => HostInvokeResponse {
                refusal: Some(data),
                ..HostInvokeResponse::default()
            },
            // Only the host can act on it; the document is told the request
            // could not start rather than left waiting on one that never
            // left.
            Err(error) => {
                let refusal = alloc::format!("{error:?}");
                self.host_errors.push(error);
                HostInvokeResponse {
                    refusal: Some(refusal),
                    ..HostInvokeResponse::default()
                }
            }
        }
    }

    /// The state that started the start `token` of the Mesh request
    /// `invoke_id` exited.
    pub fn cancel_invoke(&mut self, invoke_id: &str, token: u64) {
        self.router.cancel_invoke(invoke_id, token);
    }

    /// Envelope `bytes` the transport received from `peer`.
    pub fn receive(&mut self, peer: &str, bytes: Vec<u8>) {
        let now = self.environment.now_ms();
        let effects = self.router.receive(peer, bytes, now);
        self.take_in(peer, effects);
    }

    /// Envelope `bytes` the session `key` of the machine `peer`, bound over the store, sent this
    /// machine, read from the queue of the two (docs/adr/0182, D3 and D4; see
    /// [`Router::receive_stored`]): taken in as one from `peer`'s link, and told as sent by the
    /// session, whose origin `mesh://<peer>/<key>` a document answers.
    pub fn receive_stored(&mut self, peer: &str, key: &str, bytes: Vec<u8>) {
        let now = self.environment.now_ms();
        let effects = self.router.receive_stored(peer, key, bytes, now);
        self.take_in(peer, effects);
    }

    /// Tell the session `key` of the machine `peer`, bound over the store, that this session
    /// refused the envelope `bytes` it sent, read from the queue of the two, for `why` (see
    /// [`Router::refuse_stored`]), and answer whether the notice is held for that session. The
    /// machine is told nothing of the envelope. No notice is held when none can be written: the
    /// envelope cannot be read, which the machine is told as of any other, or the router refuses
    /// the notice, which the host is told.
    pub fn refuse_stored(
        &mut self,
        peer: &str,
        key: &str,
        bytes: &[u8],
        why: &StoredRefusal,
    ) -> bool {
        let id = self.environment.envelope_id();
        let now = self.environment.now_ms();
        let effects = self.router.refuse_stored(peer, key, bytes, why, id, now);
        let held = matches!(&effects, Ok(effects) if effects.is_empty());
        self.apply(effects);
        held
    }

    /// Envelope `bytes` of a link frame from `peer` that names `member` (SCE_MESH.md sections
    /// 18.2 and 22.2), which asks the node it reaches to forward it to that member alone. An
    /// endpoint forwards nothing: it takes the envelope as `peer`'s when `member` is its own
    /// machine, and drops one for another member, which it has no link to forward on.
    pub fn receive_addressed(&mut self, peer: &str, member: &str, bytes: Vec<u8>) {
        if member == self.router.machine() {
            self.receive(peer, bytes);
        }
    }

    /// [`Self::receive`], for a host that answers its sender by what became of the envelope: an
    /// envelope of an instance of an open machine that would be bound while `max_instances` of
    /// it are ([`RouterError::InstancesFull`], docs/adr/0113, D6) is returned rather than
    /// reported, for the host to shed (`503`) as it sheds one judged by completion records
    /// ([`Self::receive_member`]). Nothing of it was taken in.
    ///
    /// `acting` is the person the incarnation of an instance acts for, which each event the
    /// envelope raises on its behalf carries, as [`Self::receive_member_for`] has it; `None` for
    /// any other sender.
    pub fn receive_within_bound(
        &mut self,
        peer: &str,
        acting: Option<Principal>,
        bytes: Vec<u8>,
    ) -> Result<(), RouterError> {
        let from = self.to_engine.len();
        let now = self.environment.now_ms();
        match self.router.receive(peer, bytes, now) {
            Err(refused @ RouterError::InstancesFull { .. }) => Err(refused),
            effects => {
                self.take_in(peer, effects);
                self.act_for(from, peer, acting);
                Ok(())
            }
        }
    }

    /// Envelope `bytes` the transport received from `peer`, an instance of an open machine, which
    /// its edge took in under the incarnation `made_under` while the store held its member as
    /// `standing` (see [`Router::receive_member`]), which is taken first as [`Self::stand`] takes
    /// it.
    ///
    /// Two refusals are the host's to answer the instance with, and are returned rather than
    /// reported (docs/adr/0113, D4 and D6): [`RouterError::Fenced`], whose exchange is answered
    /// `412`, and [`RouterError::InstancesFull`], whose exchange is shed (`503`). Nothing of
    /// the envelope was taken in by either.
    pub fn receive_member(
        &mut self,
        peer: &str,
        made_under: u64,
        standing: Standing,
        bytes: Vec<u8>,
    ) -> Result<(), RouterError> {
        self.stand(peer, standing);
        let now = self.environment.now_ms();
        match self
            .router
            .receive_member(peer, made_under, standing, bytes, now)
        {
            Err(refused @ (RouterError::Fenced { .. } | RouterError::InstancesFull { .. })) => {
                Err(refused)
            }
            effects => {
                self.take_in(peer, effects);
                Ok(())
            }
        }
    }

    /// Whether what arrives on `peer`'s link is judged by its instance's completion records (see
    /// [`Router::judges_by_records`]).
    pub fn judges_by_records(&self, peer: &str) -> bool {
        self.router.judges_by_records(peer)
    }

    /// Whether what `peer` sent, `judged` as its edge judged it, is of an incarnation that still
    /// stands (see [`Router::judge`]): what a host asks of a request it answers itself, of which
    /// the endpoint takes in nothing.
    pub fn judge(&self, peer: &str, judged: Option<(u64, Standing)>) -> Result<(), RouterError> {
        self.router.judge(peer, judged)
    }

    /// The instances of open machines the endpoint's router bound since the host last asked (see
    /// [`Router::take_bound`]).
    pub fn take_bound(&mut self) -> Vec<String> {
        self.router.take_bound()
    }

    /// As [`Self::receive_member`], for an instance whose incarnation `made_under` acts for a
    /// person (docs/adr/0116, D1 and D3): `acting` is the person of the delegation the server's
    /// store holds for that incarnation, which the edge read where it took the envelope in, or
    /// `None` for an incarnation that acts for nobody. Each event the envelope raises on the
    /// instance's behalf carries it, and a document reads it as `_x.principal`; a row the
    /// endpoint raises as its own machine does not (docs/adr/0116, D1, invariant 12 of SCE_MESH.md
    /// section 10.9: what a machine reads of a person comes from the delegation its own server
    /// holds for the link the event came on, and from no field of an envelope). A refusal is
    /// [`Self::receive_member`]'s, and an envelope refused raises nothing to carry the person.
    pub fn receive_member_for(
        &mut self,
        peer: &str,
        made_under: u64,
        standing: Standing,
        acting: Option<Principal>,
        bytes: Vec<u8>,
    ) -> Result<(), RouterError> {
        let from = self.to_engine.len();
        self.receive_member(peer, made_under, standing, bytes)?;
        self.act_for(from, peer, acting);
        Ok(())
    }

    /// Each event told the engine from `from` on that `peer` raised carries `acting`, the person
    /// `peer`'s incarnation acts for; a row the endpoint raises as its own machine does not.
    fn act_for(&mut self, from: usize, peer: &str, acting: Option<Principal>) {
        let Some(person) = acting.map(Box::new) else {
            return;
        };
        for told in &mut self.to_engine[from..] {
            if let Told::Event {
                source, principal, ..
            } = told
            {
                if addressed::is_of(source, peer) {
                    *principal = Some(person.clone());
                }
            }
        }
    }

    /// Take `standing`, the store's latest answer for the member whose instance is `peer` (see
    /// [`Router::stand`]). Under a later incarnation than the one known before, a transmission to
    /// the last that waits out its backoff ends with what the router holds for it, and is not made
    /// to the next (docs/adr/0116, D1).
    pub fn stand(&mut self, peer: &str, standing: Standing) {
        let known = self.router.stands_under(peer);
        let effects = self.router.stand(peer, standing);
        if known.is_some_and(|known| known < standing.incarnation) {
            self.give_up_retries(peer, ENDED_INCARNATION);
        }
        self.apply(Ok(effects));
    }

    /// Make no transmission to `peer` that waits out its backoff, for the reason `why`: each is given
    /// up as its row, but a request, whose own row the router raises.
    fn give_up_retries(&mut self, peer: &str, why: &str) {
        let (ended, waiting) = core::mem::take(&mut self.retries)
            .into_iter()
            .partition::<Vec<_>, _>(|retry| retry.peer == peer);
        self.retries = waiting;
        let policy = self.router.retry_policy(peer);
        for retry in ended.into_iter().filter(|retry| !is_request(&retry.bytes)) {
            let given_up = retry
                .attempts
                .given_up(policy.as_ref(), Some(why.to_string()));
            self.raise(Some(peer), &given_up);
        }
    }

    /// The incarnation `incarnation` of the member whose instance is `peer` ended (docs/adr/0113,
    /// D4 and D6): the instance is unbound ([`Self::remove_peer`]). One that stands under a later
    /// incarnation, which it can have confirmed before this is told, stays as it is.
    pub fn end_member(&mut self, peer: &str, incarnation: u64) {
        if self
            .router
            .stands_under(peer)
            .is_some_and(|known| known > incarnation)
        {
            return;
        }
        self.remove_peer(peer);
    }

    /// The latest incarnation the instance `peer` was told to stand under (see
    /// [`Router::stands_under`]).
    pub fn stands_under(&self, peer: &str) -> Option<u64> {
        self.router.stands_under(peer)
    }

    /// The incarnations the run the last checkpoint sealed keeps was made under (see
    /// [`Router::sealed_under`]).
    pub fn sealed_under(&self) -> &[(String, u64)] {
        self.router.sealed_under()
    }

    /// Apply what the router made of what arrived on `peer`'s link, past the events the link may
    /// not deliver ([`Self::forbid_events_from`]), the host's admission ([`Self::set_admission`])
    /// and the blobs `peer` holds ([`Self::hold_blobs_by`]).
    fn take_in(&mut self, peer: &str, mut effects: Result<Vec<Effect>, RouterError>) {
        let mut refused: Vec<RouterError> = Vec::new();
        // Each request refused for a blob, its event and its wire `invoke_id`.
        let mut unheld: Vec<(String, [u8; 16], &'static str)> = Vec::new();
        if let Ok(list) = effects.as_mut() {
            let forbidden = self.forbidden.get(peer);
            let admission = &mut self.admission;
            let crossing = self.blob_crossing.as_deref();
            list.retain_mut(|effect| {
                let (event, data, invoke_id) = match effect {
                    Effect::Deliver {
                        event,
                        data,
                        invoke_id,
                        ..
                    } => (event, data, invoke_id),
                    // What an arrival has leave at once is the answer a repeat of a request is given.
                    Effect::Transmit { peer, bytes, .. } => {
                        if let Some(crossing) = crossing {
                            crossing.repeats(peer, bytes);
                        }
                        return true;
                    }
                    _ => return true,
                };
                if forbidden.is_some_and(|events| events.contains(event)) {
                    refused.push(RouterError::EventForbidden {
                        peer: peer.to_string(),
                        event: event.clone(),
                    });
                    return false;
                }
                match admission.as_mut().map(|a| a.admit(peer, event, data)) {
                    Some(Err(reason)) => {
                        refused.push(RouterError::EventNotAdmitted {
                            peer: peer.to_string(),
                            event: event.clone(),
                            reason,
                        });
                        return false;
                    }
                    Some(Ok(Some(admitted))) => *data = admitted,
                    Some(Ok(None)) | None => {}
                }
                match crossing.map_or(Ok(None), |c| c.arrives(peer, event, data)) {
                    Ok(Some(named)) => *data = named,
                    Ok(None) => {}
                    Err(why) => {
                        refused.push(RouterError::EventNotAdmitted {
                            peer: peer.to_string(),
                            event: event.clone(),
                            reason: why.to_string(),
                        });
                        let request = invoke_id.as_deref().and_then(parse_uuid_text);
                        unheld.extend(request.map(|invoke| (event.clone(), invoke, why)));
                        return false;
                    }
                }
                true
            });
        }
        self.host_errors.append(&mut refused);
        self.apply(effects);
        for (event, invoke, why) in unheld {
            let why = StoredRefusal {
                status: RpcStatus::InvalidArgument,
                reason: why.to_string(),
            };
            let id = self.environment.envelope_id();
            let now = self.environment.now_ms();
            let effects = self
                .router
                .refuse_request(peer, &invoke, &event, &why, id, now);
            self.apply(effects);
        }
    }

    /// `peer`'s transport became ready.
    pub fn peer_ready(&mut self, peer: &str) {
        let now = self.environment.now_ms();
        let effects = self.router.peer_ready(peer, now);
        self.apply(effects);
    }

    /// `peer`'s transport stopped being ready, and the link is lost: each
    /// request waiting on it is forgotten ([`Router::peer_not_ready`]).
    pub fn peer_not_ready(&mut self, peer: &str) {
        let effects = self.router.peer_not_ready(peer);
        self.apply(effects);
    }

    /// `peer`'s transport stopped being ready while `peer` keeps what it holds
    /// for this machine: a request waiting on it stays waiting
    /// ([`Router::peer_interrupted`]).
    pub fn peer_interrupted(&mut self, peer: &str) {
        let effects = self.router.peer_interrupted(peer);
        self.apply(effects);
    }

    /// `peer` started again without what it held for this machine: each
    /// request waiting on it is sent again ([`Router::peer_restarted`]).
    pub fn peer_restarted(&mut self, peer: &str) {
        let now = self.environment.now_ms();
        let effects = self.router.peer_restarted(peer, now);
        self.apply(effects);
    }

    /// `peer` fenced this machine, an instance of an open machine that dials
    /// it (docs/adr/0113, D4): what left under the incarnation that ended ends
    /// with an unknown outcome, as section 16.7 row 20, and is never sent
    /// again ([`Router::peer_fenced`]), a transmission of `unacknowledged`
    /// waiting out its backoff among it.
    pub fn peer_fenced(&mut self, peer: &str, unacknowledged: &[Vec<u8>]) {
        self.retries
            .retain(|retry| retry.peer != peer || !unacknowledged.contains(&retry.bytes));
        let effects = self.router.peer_fenced(peer, unacknowledged);
        self.apply(effects);
    }

    /// This machine, an instance of an open machine that dials `peer`, acts there for the person
    /// `person` names, or for nobody, from now on, as its link tells it
    /// ([`crate::link::LinkEvent::Person`]; docs/adr/0117, the amendment of 2026-12-27). Where
    /// another acts than before, nothing that waits is sent for them ([`Router::act_under`]): a
    /// transmission waiting out its backoff is given up with it, and what the machine sends from now
    /// on says whom it is sent for ([`Sending::under`]).
    pub fn act_under(&mut self, peer: &str, person: Option<u64>) {
        let before = self.router.acts_under(peer);
        let effects = self.router.act_under(peer, person);
        if self.router.acts_under(peer) != before {
            self.give_up_retries(peer, ENDED_PERSON);
        }
        self.apply(effects);
    }

    /// An answer that arrived as `peer`'s did not prove it came from `peer`
    /// (SCE_MESH.md section 22.9), and the link took nothing of it: the
    /// machine is told, as section 16.7 row 19. Readiness, what waits and
    /// what is queued are the link's to keep as they were, since nothing
    /// of the answer is believed.
    pub fn peer_unauthenticated(&mut self, peer: &str) {
        self.raise(Some(peer), &Signal::ResponseUnauthenticated);
    }

    /// A value `peer` publishes, which this machine subscribed to, changed (docs/adr/0152, D6):
    /// the machine is told `field.notify.<value>` from `peer`, its data the whole value.
    pub fn peer_notified(&mut self, peer: &str, value: &str, data: String) {
        self.to_engine.push(Told::Event {
            name: alloc::format!("field.notify.{value}"),
            data,
            source: peer.to_string(),
            send_id: String::new(),
            invoke_id: String::new(),
            principal: None,
        });
    }

    /// `peer` ended this machine's subscription to `value`, which it did not ask to end, for the
    /// reason `why` (docs/adr/0152, D6): the machine is told `error.communication`, as a send
    /// that failed (section 16.7 row 2), its words naming the value and the reason.
    pub fn peer_unsubscribed(&mut self, peer: &str, value: &str, why: &str) {
        self.raise(
            Some(peer),
            &Signal::SendFailed {
                transport_error: Some(alloc::format!("the subscription to {value} ended: {why}")),
            },
        );
    }

    /// What the machine holds now of its subscriptions to the values `peer` publishes, as its
    /// link tells it after each move (docs/adr/0152, D7; [`crate::link::LinkEvent::ValuesHeld`]):
    /// kept in place of what was held before, and written by the next checkpoint
    /// ([`Self::seal`]), after what the link told of the values that moved it, so the two are
    /// one write.
    pub fn peer_values_held(&mut self, peer: &str, held: crate::values::holding::Holding) {
        self.values.insert(peer.to_string(), held);
    }

    /// What the machine held of its subscriptions to the values `peer` publishes, as the
    /// checkpoint this endpoint was restored from kept it, or as its link last told it: what a
    /// host gives the link it starts for `peer` (`ClientSettings::values`). `None` when the
    /// machine holds none.
    pub fn values_held(&self, peer: &str) -> Option<&crate::values::holding::Holding> {
        self.values.get(peer)
    }

    /// Bind `peer` while the endpoint runs: a device a host learned of after it built its router (a
    /// person who joined a list). Replaces the binding when `peer` is bound already, and with it
    /// what that binding held.
    pub fn add_peer(&mut self, peer: &str, config: crate::router::PeerConfig) {
        self.router.add_peer(peer, config);
    }

    /// Bind the instances of the open machine `machine` as they arrive, at most `max_instances` at
    /// once (see [`Router::open_machine`]).
    pub fn open_machine(
        &mut self,
        machine: &str,
        config: crate::router::PeerConfig,
        max_instances: usize,
    ) -> Result<(), RouterError> {
        self.router.open_machine(machine, config, max_instances)
    }

    /// Unbind `peer`, which has left for good: its link's state and what it forbids are let go, and
    /// so is everything held for it, of which the machine is told (see [`Router::remove_peer`]). A
    /// transmission that waits out its backoff is given up with the attempts made of it. A peer that
    /// is not bound is left as it is.
    pub fn remove_peer(&mut self, peer: &str) {
        self.give_up_retries(peer, UNBOUND);
        // The rows name the binding, which the router knows only while it holds the peer.
        let effects = self.router.let_go_of(peer);
        self.apply(Ok(effects));
        self.router.remove_peer(peer);
        self.forbidden.remove(peer);
    }

    /// Whether `peer` is bound.
    pub fn has_peer(&self, peer: &str) -> bool {
        self.router.has_peer(peer)
    }

    /// Whether the endpoint holds nothing that a later call would still act
    /// on: nothing for the engine, no transmission waiting out its backoff, no
    /// request waiting for its answer, nothing buffered for a peer that is
    /// not ready, and nothing held for a checkpoint not yet durable or for a
    /// durable receiver's acknowledgement ([`Router::holds_for_durability`]).
    /// An endpoint dropped while it holds one of these loses it, so a host
    /// that drops idle machines asks this first.
    pub fn is_quiet(&self) -> bool {
        self.to_engine.is_empty()
            && self.retries.is_empty()
            && !self.router.awaits_replies()
            && !self.router.holds_outbound()
            && !self.router.holds_for_durability()
    }

    /// Whether the request the machine sent under the wire `invoke_id`
    /// `wire_id` still waits for its answer (see [`Router::awaits_reply`]).
    pub fn awaits_reply(&self, wire_id: &[u8; 16]) -> bool {
        self.router.awaits_reply(wire_id)
    }

    /// An exchange `peer` answered carried `envelopes`, which it answers only
    /// once a durable checkpoint of its own holds them: under `receipt:
    /// durable` on the `https` binding, each is acknowledged and held no more
    /// ([`Router::carried`]; docs/adr/0109, D10).
    pub fn peer_carried(&mut self, peer: &str, envelopes: &[Vec<u8>]) {
        self.router.carried(peer, envelopes);
    }

    /// The link to `peer` withdrew the request `bytes` past its deadline, which no
    /// exchange carries again: it ends as its deadline ends it ([`Self::tick`]),
    /// once, whichever of the two comes first ([`Router::expired`]).
    pub fn peer_expired(&mut self, peer: &str, bytes: &[u8]) {
        let effects = self.router.expired(peer, bytes);
        self.apply(Ok(effects));
    }

    /// Every envelope to `peer` takes a place in `window` first (see
    /// [`Router::bound_window`]): an `https` server's outbox (docs/adr/0109,
    /// D10).
    pub fn bound_window(
        &mut self,
        peer: &str,
        window: Arc<dyn crate::router::Window>,
    ) -> Result<(), RouterError> {
        self.router.bound_window(peer, window)
    }

    /// How many envelopes the machine produced for `peer` that no durable
    /// checkpoint released yet ([`Router::held_for`]).
    pub fn held_for(&self, peer: &str) -> usize {
        self.router.held_for(peer)
    }

    /// How many envelopes the machine sent the sessions of `machine`, bound over the store, that
    /// no durable checkpoint holds yet (docs/adr/0182, D6).
    pub fn held_over_store(&self, machine: &str) -> usize {
        self.router.held_over_store(machine)
    }

    /// Whether the machine `machine` is bound over the store ([`Router::binds_over_store`]).
    pub fn binds_over_store(&self, machine: &str) -> bool {
        self.router.binds_over_store(machine)
    }

    /// Whether the machine is checkpointed ([`Router::is_checkpointed`]): what it produces is held
    /// until the host reports durable a checkpoint that holds it ([`Self::durable`]).
    pub fn is_checkpointed(&self) -> bool {
        self.router.is_checkpointed()
    }

    /// An envelope the machine sent `peer` was let go by `peer`'s outbox
    /// `age_ms` after it was sent, without `peer` acknowledging it: kept longer
    /// than the binding's `retain_ms` (docs/adr/0109, D10), or sent to an
    /// incarnation of the instance `peer` that ended (docs/adr/0116, D1). The
    /// machine is told, as SCE_MESH.md section 16.7 row 15, with `retain_ms`
    /// as the bound of the outbox.
    pub fn outbox_expired(&mut self, peer: &str, age_ms: u64, retain_ms: u64) {
        let bound = |ms: u64| i64::try_from(ms).unwrap_or(i64::MAX);
        self.raise(
            Some(peer),
            &Signal::OutboundStaleDrop {
                age_ms: bound(age_ms),
                max_age_ms: bound(retain_ms),
            },
        );
    }

    /// End the ordering gaps that have waited out their timeout, and send
    /// again what has waited out its backoff. The host calls this on its own
    /// schedule; nothing else makes time pass for the core.
    pub fn tick(&mut self) {
        let now = self.environment.now_ms();
        // What waited behind a gap is judged as what its link delivers at once: a sender that
        // leaves a number out has nothing more taken in for it.
        match self.router.end_gaps(now) {
            Ok(ended) => {
                for (peer, effects) in ended {
                    self.take_in(&peer, Ok(effects));
                }
            }
            Err(error) => self.host_errors.push(error),
        }
        let effects = self.router.keep_time(now);
        self.apply(Ok(effects));
        let (due, waiting) = core::mem::take(&mut self.retries)
            .into_iter()
            .partition::<Vec<_>, _>(|retry| retry.due_ms <= now);
        self.retries = waiting;
        for retry in due {
            self.transmit(retry.peer, retry.bytes, retry.addressed, retry.attempts);
        }
    }

    /// When the earliest transmission waiting out its backoff is due, in the
    /// environment's milliseconds: the time at which the host's next
    /// [`tick`](Self::tick) has something to send. `None` when nothing waits,
    /// which is what lets a host that owns time (a simulation) sleep until the
    /// next thing happens and not poll.
    pub fn next_retry_due_ms(&self) -> Option<i64> {
        self.retries
            .iter()
            .map(|retry| retry.due_ms)
            .chain(self.router.next_resend_due_ms())
            .min()
    }

    /// Seal the checkpoint `sequence` of the machine this endpoint serves
    /// (SCE_MESH.md section 10.11): what the machine produced since the last
    /// seal belongs to it, and is released when the host reports it durable
    /// ([`Self::durable`]). Called between two drives of the machine, when the
    /// host saved it; `sequence` is above every number this endpoint was
    /// sealed or restored with. Answers what the checkpoint holds of this
    /// endpoint: its router's state, what waits out a backoff, and what was
    /// released for the machine that the host has not yet applied, every
    /// moment on the environment's wall clock.
    pub fn seal(&mut self, sequence: u64) -> Result<EndpointSection, CheckpointError> {
        // docs/adr/0116, D6: an event said for a person is never run as nobody's, and a
        // checkpoint holds no person. Refused before the router is sealed, so the same number
        // seals once the host has applied and run it.
        if let Some(Told::Event { name, source, .. }) = self.to_engine.iter().find(|told| {
            matches!(
                told,
                Told::Event {
                    principal: Some(_),
                    ..
                }
            )
        }) {
            return Err(CheckpointError::Person(alloc::format!(
                "the event '{name}' of the instance '{source}' was said for a person and the host \
                 has not applied it"
            )));
        }
        let clocks = self.clocks();
        let router = self
            .router
            .seal(sequence, clocks)
            .map_err(CheckpointError::Router)?;
        Ok(EndpointSection {
            machine: self.router.machine().to_string(),
            router,
            retries: self
                .retries
                .iter()
                .map(|retry| RetryState {
                    peer: retry.peer.clone(),
                    envelope: retry.bytes.clone(),
                    made: retry.attempts.made(),
                    backoff: retry.attempts.last_backoff_ms(),
                    due: clocks.to_wall(retry.due_ms),
                    addressed: addressed::kept(
                        self.router.acts_for_persons(&retry.peer),
                        retry.addressed,
                    ),
                })
                .collect(),
            calls: self.to_engine.clone(),
            values: self
                .values
                .iter()
                .map(|(peer, held)| (peer.clone(), held.clone()))
                .collect(),
        })
    }

    /// The checkpoint `sequence` of a machine whose tree has this one
    /// endpoint: `state`, the machine's saved state, and this endpoint sealed
    /// with `sequence` ([`Self::seal`]). `clean` when the host stopped
    /// admitting before it (an orderly shutdown, its links closed first).
    pub fn checkpoint(
        &mut self,
        sequence: u64,
        state: SavedState,
        clean: bool,
    ) -> Result<Checkpoint, CheckpointError> {
        Ok(Checkpoint {
            sequence,
            clean,
            state,
            endpoints: alloc::vec![self.seal(sequence)?],
            followed: alloc::collections::BTreeMap::new(),
            queues: alloc::collections::BTreeMap::new(),
            pulled: alloc::collections::BTreeMap::new(),
            tables: None,
        })
    }

    /// The host wrote the checkpoint `sequence` durably: release what it, and
    /// every checkpoint before it, holds (SCE_MESH.md section 10.11).
    pub fn durable(&mut self, sequence: u64) {
        let now = self.environment.now_ms();
        let effects = self.router.durable(sequence, now);
        self.apply(effects);
    }

    /// Take this endpoint back to what `checkpoint`, the last durable
    /// checkpoint of its machine, holds of it (SCE_MESH.md section 10.11): the
    /// endpoint is the one the host built from the deployment, checkpointing
    /// and with its durable receipt declared, before anything was sent or
    /// received through it. What the checkpoint held unreleased leaves; what
    /// was released for the machine and not applied is queued for it again,
    /// followed, unless the checkpoint is clean, by a `restored` row (§mesh-16.7
    /// row 17) for each peer source the endpoint holds state for whose route
    /// can lose what it sent (`Router::restore`). A refused restore leaves the
    /// endpoint in no state to use.
    ///
    /// `checkpoint` is the latest one the host's store holds durably, never an
    /// earlier one: a read of stable storage returns the last write, and an
    /// earlier checkpoint would take back marks and numbers the machine has
    /// gone past.
    ///
    /// An instance of an open machine (docs/adr/0113, D4) is restored as a
    /// recovery, which ends the incarnation of its membership that the
    /// checkpoint's contents were said under: what the checkpoint held for its
    /// server, a transmission waiting out its backoff among it, ends as a
    /// fence ends it, as row 20, and none of it is sent again
    /// ([`Router::speak_as_instance`] is called before the restore). Its link
    /// is one that holds no incarnation, a client of the host's new start,
    /// which joins anew, and nothing it tells reaches the endpoint before the
    /// restore.
    pub fn restore(&mut self, checkpoint: &Checkpoint) -> Result<(), CheckpointError> {
        let clocks = self.clocks();
        let section = checkpoint
            .endpoint(self.router.machine())
            .ok_or_else(|| CheckpointError::NoSection(self.router.machine().to_string()))?;
        let effects = self.router.restore(
            &section.router,
            &section.retries,
            checkpoint.sequence,
            checkpoint.clean,
            clocks,
        )?;
        // docs/adr/0113, D4: the restore of a router that speaks as an instance ended every
        // transmission waiting out its backoff with the rest of what the checkpoint held, and
        // makes none of it under the next incarnation.
        let keeps_retries = self.router.instance().is_none();
        self.retries = section
            .retries
            .iter()
            .filter(|_| keeps_retries)
            .map(|retry| Retry {
                peer: retry.peer.clone(),
                bytes: retry.envelope.clone(),
                attempts: Attempts::resumed(retry.made, retry.backoff),
                due_ms: clocks.to_monotonic(retry.due),
                addressed: addressed::held(
                    self.router.acts_for_persons(&retry.peer),
                    retry.addressed,
                ),
            })
            .collect();
        self.to_engine = section.calls.clone();
        // docs/adr/0152, D7: what the machine held of its subscriptions is kept with what it did
        // with the values, and an instance's recovery keeps it too: what a subscription is owed
        // is read from its cursor and the value's changelog alone (D3), so the link started
        // again under the next incarnation names the cursors and is owed no reset.
        self.values = section.values.iter().cloned().collect();
        self.apply(Ok(effects));
        Ok(())
    }

    /// The last checkpoint this endpoint was sealed with ([`Router::sealed_through`]).
    pub fn sealed_through(&self) -> u64 {
        self.router.sealed_through()
    }

    /// The last checkpoint reported durable ([`Router::durable_through`]).
    pub fn durable_through(&self) -> u64 {
        self.router.durable_through()
    }

    /// The environment's two clocks now.
    fn clocks(&mut self) -> Clocks {
        Clocks {
            monotonic_ms: self.environment.now_ms(),
            wall_ms: self.environment.now_unix_ms(),
        }
    }

    /// A transmission the transport accepted and then could not complete —
    /// an envelope still queued on a link that closed (SCE_MESH.md
    /// §mesh-18.3), or one an HTTPS exchange did not deliver (SCE_MESH.md
    /// section 22.4).
    /// `attempts` are the attempts made before the one that failed, as the
    /// transport was handed them ([`Transport::transmit_attempt`]): the
    /// failure is counted on from them, and the envelope is sent again on the
    /// binding's schedule or given up as its row, so a send its peer keeps
    /// refusing is given up after the policy's last retry. A transport hands
    /// back the bytes and not for whom they were addressed, so at an instance
    /// that may act for a person they are for nobody then.
    pub fn transmit_failed(
        &mut self,
        peer: &str,
        bytes: Vec<u8>,
        attempts: Attempts,
        failure: TransportFailure,
    ) {
        let addressed = addressed::held(self.router.acts_for_persons(peer), None);
        self.after_failure(peer.to_string(), bytes, addressed, attempts, failure);
    }

    /// What the engine must now be told, in the order it arose.
    pub fn take_calls(&mut self) -> Vec<EngineCall> {
        core::mem::take(&mut self.to_engine)
            .into_iter()
            .map(Told::call)
            .collect()
    }

    /// What went wrong that only the host can act on — a peer it never
    /// bound, a limit of this receiver. None of these reaches the document
    /// (§mesh-16.7, "Scope of synthesis").
    pub fn take_host_errors(&mut self) -> Vec<RouterError> {
        core::mem::take(&mut self.host_errors)
    }

    fn apply(&mut self, effects: Result<Vec<Effect>, RouterError>) {
        let effects = match effects {
            Ok(effects) => effects,
            Err(error) => return self.host_errors.push(error),
        };
        for effect in effects {
            match effect {
                Effect::Transmit {
                    peer,
                    bytes,
                    addressed,
                } => self.transmit(peer, bytes, addressed, Attempts::default()),
                Effect::Deliver {
                    event,
                    data,
                    source,
                    send_id,
                    invoke_id,
                } => self.to_engine.push(Told::Event {
                    name: event,
                    data,
                    source,
                    send_id: send_id.unwrap_or_default(),
                    invoke_id: invoke_id.unwrap_or_default(),
                    // The person an instance acts for is the edge's to tell
                    // ([`Self::receive_member_for`]), never the envelope's.
                    principal: None,
                }),
                Effect::Raise { peer, signal } => self.raise(peer.as_deref(), &signal),
                Effect::Complete {
                    invoke_id,
                    token,
                    data,
                    source,
                } => self.to_engine.push(Told::End {
                    invoke_id,
                    token,
                    failed: false,
                    data,
                    source: Some(source),
                }),
                Effect::Fail {
                    invoke_id,
                    token,
                    data,
                    source,
                } => self.to_engine.push(Told::End {
                    invoke_id,
                    token,
                    failed: true,
                    data,
                    source,
                }),
                Effect::AcknowledgeDue { peer } => {
                    let id = self.environment.envelope_id();
                    match self.router.acknowledge(&peer, id) {
                        // A lost acknowledgement is repaired by the next one
                        // (SCE_MESH.md section 10.11), so a failed send of one
                        // is neither retried nor raised.
                        Ok(bytes) => {
                            let _ = self.transport.transmit(&peer, &bytes);
                        }
                        Err(error) => self.host_errors.push(error),
                    }
                }
                Effect::Accepted { peer, dot } => {
                    self.verdicts.push(CausalVerdict::Accepted { peer, dot })
                }
                Effect::Refused { peer, refusal } => {
                    self.verdicts.push(CausalVerdict::Refused { peer, refusal })
                }
                Effect::AnnounceDue { peer } => {
                    let id = self.environment.envelope_id();
                    let now = self.environment.now_ms();
                    let announced = self.router.announce(&peer, id, now);
                    self.apply(announced);
                }
                // docs/adr/0085, section 3.4: a repair the next vector asks
                // for again, so a failed send of one is neither retried nor
                // raised.
                Effect::TransmitTo {
                    peer,
                    member,
                    bytes,
                } => {
                    let _ = self.transport.transmit_to(&peer, &member, &bytes);
                }
            }
        }
    }

    /// Transmit `bytes` to `peer`, for whom `addressed` says, the attempts
    /// before this one being `attempts`. A failure waits out the binding's
    /// backoff or is given up as its row.
    ///
    /// Where the instances of the peer's machine act for persons, a request
    /// the transport refuses for good was not kept for the instance, and an
    /// answer to it can never come: its invocation ends with the row
    /// (docs/adr/0116, the amendment of 2026-12-28).
    fn transmit(&mut self, peer: String, bytes: Vec<u8>, addressed: Addressee, attempts: Attempts) {
        let sending = Sending {
            bytes: &bytes,
            attempts,
            under: self
                .router
                .stands_under(&peer)
                .or_else(|| self.router.acts_under(&peer)),
            behind: self.router.acts_behind(&peer),
            addressed,
        };
        let Err(failure) = self.transport.transmit_attempt(&peer, sending) else {
            return;
        };
        let undeliverable = (!failure.retryable && self.router.acts_for_persons(&peer))
            .then(|| (bytes.clone(), failure.message.clone().unwrap_or_default()));
        self.after_failure(peer, bytes, addressed, attempts, failure);
        if let Some((bytes, why)) = undeliverable {
            self.request_undelivered(&bytes, &why);
        }
    }

    /// The envelope `bytes` was given to nobody and never will be, for the reason `why`: where it
    /// is a request the machine waits on, its invocation ends ([`Router::undeliverable`]). The row
    /// that says the envelope was given up is told apart from it.
    pub fn request_undelivered(&mut self, bytes: &[u8], why: &str) {
        let ended = self.router.undeliverable(bytes, why);
        self.apply(Ok(ended));
    }

    /// A send to `peer` failed after `attempts`: wait out the binding's
    /// backoff, or give it up as its row.
    fn after_failure(
        &mut self,
        peer: String,
        bytes: Vec<u8>,
        addressed: Addressee,
        attempts: Attempts,
        failure: TransportFailure,
    ) {
        // SCE_MESH.md section 10.11: what a binding with durable receipt sends
        // is held until acknowledged and sent again by the router, so a failed
        // send of it is neither retried here nor given up, nor dropped when the
        // transport's queue is full.
        if self.router.holds_until_acknowledged(&peer) {
            return;
        }
        self.count_failure(peer, bytes, addressed, attempts, failure);
    }

    /// Count a failed send of `bytes` to `peer` on from `attempts`: a full
    /// queue is its row at once, and any other failure waits out the
    /// binding's backoff or is given up as its row.
    fn count_failure(
        &mut self,
        peer: String,
        bytes: Vec<u8>,
        addressed: Addressee,
        mut attempts: Attempts,
        failure: TransportFailure,
    ) {
        if let Some(depth) = failure.queue_full {
            return self.raise(Some(&peer), &Signal::BackpressureDrop { depth });
        }
        let policy = self.router.retry_policy(&peer);
        let draw = self.environment.jitter_draw();
        match attempts.after_failure(policy.as_ref(), failure.retryable, failure.message, draw) {
            Ok(AfterFailure::RetryIn { wait_ms }) => {
                let due_ms = self.environment.now_ms().saturating_add(wait_ms);
                self.retries.push(Retry {
                    peer,
                    bytes,
                    attempts,
                    due_ms,
                    addressed,
                });
            }
            Ok(AfterFailure::GiveUp(signal)) => self.raise(Some(&peer), &signal),
            Err(error) => self.host_errors.push(RouterError::Rule(error)),
        }
    }

    /// `peer` refused `bytes` for good, by a status the same envelope sent
    /// again does not change (docs/adr/0181, D13; SCE_MESH.md section 22.4):
    /// it is given up at once, counted on from `attempts`, with `words` as
    /// the row's `transport_error`: section 16.7 row 3 under the binding's
    /// retry policy, row 2 without one. Under durable receipt it is a dead
    /// letter besides ([`Router::refused`]): held no more, it is not sent
    /// again, nor after a restore, since the checkpoint that holds the row
    /// holds its leaving, and a restore from one sealed before holds neither.
    pub fn peer_refused(&mut self, peer: &str, bytes: Vec<u8>, attempts: Attempts, words: String) {
        self.router.refused(peer, &bytes);
        // Given up at once, whoever it was for.
        self.count_failure(
            peer.to_string(),
            bytes,
            Addressee::Incarnation,
            attempts,
            TransportFailure {
                retryable: false,
                message: Some(words),
                queue_full: None,
            },
        );
    }

    /// Queue the `error.communication` a row raises. The C++ core raises it
    /// as an envelope from its own machine, so it carries that origin.
    fn raise(&mut self, peer: Option<&str>, signal: &Signal) {
        let data = signal.event_data(self.router.binding(peer));
        let machine = self.router.machine().to_string();
        self.to_engine.push(Told::Event {
            name: "error.communication".to_string(),
            data,
            source: machine,
            send_id: signal.send_id().to_string(),
            invoke_id: String::new(),
            principal: None,
        });
    }
}

/// The `_event` of an event that arrived over Mesh from `source`, as
/// §mesh-10.7 tabulates it and the C++ core fills it: external, origin
/// `mesh://<source>`, the SCXML processor as origin type (every envelope is
/// SCE's own, so the traffic is inter-SCXML by construction), and the send
/// id the envelope carried. Built by the runtime's one function for it, which
/// is also what a child session's event is built by.
fn mesh_metadata(data: String, source: &str, send_id: String) -> EventMetadata {
    sce_rust_runtime::mesh_event_metadata(data, source, send_id)
}

#[cfg(test)]
impl<T, E> Endpoint<T, E> {
    /// The transport, for a test that reads what it was handed.
    pub(crate) fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// The environment, for a test that moves its clock.
    pub(crate) fn environment_mut(&mut self) -> &mut E {
        &mut self.environment
    }
}

/// Tell `engine` what `calls` say, in order. An event name the machine does
/// not declare is dropped, as the engine drops any such event; an
/// invocation's end the engine no longer waits for — its state exited, or
/// it was started again — is refused by the engine's own token check.
///
/// An answer carries `_event.origin` `mesh://<source>` and origin type
/// `sce:mesh-rpc` (§mesh-9.5); a deadline the requester reached itself has
/// no peer to name, and carries neither. Applied by the engine's own
/// [`EngineState::apply_mesh_call`](sce_rust_runtime::EngineState::apply_mesh_call), the body a child session's calls go through.
///
/// An event an instance sent is told beside the person its edge stamped on it
/// (docs/adr/0116, D3), in the slot the machine's policy holds a person in: the
/// person for a machine whose document reads `_x.principal`, and nothing for one
/// whose document reads none ([`PrincipalSlot::told`]).
pub fn apply_to<P: StatePolicy>(engine: &mut Engine<P>, calls: Vec<EngineCall>) {
    for call in calls {
        match call {
            EngineCall::Raise(EngineEvent {
                name,
                metadata,
                principal,
            }) => engine.raise_external_by_name_for(
                &name,
                &metadata,
                <P::Principal as PrincipalSlot>::told(principal),
            ),
            call => engine.apply_mesh_call(call.into()),
        }
    }
}

/// An endpoint shared by the engine's send handler and the host loop that
/// feeds it receipts and ticks.
pub type SharedEndpoint<T, E> = Arc<Mutex<Endpoint<T, E>>>;

/// Serve `<send type="sce:mesh">` and `<invoke type="sce:mesh-rpc">` on
/// `engine` with `endpoint`.
///
/// The send handler answers the engine with nothing, and a request that
/// starts is answered with nothing too: what either produces for the
/// document is queued on the endpoint, and the host applies it with
/// [`apply_to`] after the step that sent it. The engine is told the observed
/// stream the endpoint was named ([`Endpoint::observe_into`]) with them, its
/// references to blobs are held to the door the endpoint was given
/// ([`Endpoint::open_blob_door`]), and where the endpoint serves it
/// ([`Endpoint::serve_revocations`]), the processor of a
/// `<send type="sce:revocation">` is registered too.
pub fn register<P, T, E>(engine: &mut Engine<P>, endpoint: &SharedEndpoint<T, E>)
where
    P: StatePolicy,
    T: Transport + 'static,
    E: Environment + 'static,
{
    const HELD: &str =
        "a Mesh endpoint is never left mid-update: nothing in it panics while locked";
    let (observes, revokes, blob_door) = {
        let endpoint = endpoint.lock().expect(HELD);
        (endpoint.observes, endpoint.revokes, endpoint.blob_door())
    };
    if let Some(door) = blob_door {
        engine.open_blob_door(door);
    }
    if let Some(stream) = observes {
        engine.observe_into(stream);
    }
    if revokes {
        let kept = Arc::clone(endpoint);
        engine.register_revocation_processor(move |person| {
            kept.lock().expect(HELD).revoke(person);
        });
    }
    let sender = Arc::clone(endpoint);
    engine.register_mesh_router(move |request| {
        sender.lock().expect(HELD).send(&request);
        Vec::new()
    });
    let invoker = Arc::clone(endpoint);
    engine.register_mesh_rpc_invoker(move |event| {
        let mut endpoint = invoker.lock().expect(HELD);
        match event {
            HostInvokeEvent::Start(request) => Some(endpoint.invoke(&request)),
            HostInvokeEvent::Cancel(cancel) => {
                endpoint.cancel_invoke(&cancel.invoke_id, cancel.token);
                None
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbound::Delivery;
    use crate::outbound::RetryPolicy;
    use crate::router::{PeerConfig, Responders};
    use crate::testing::{Fixed, Recorder};
    use alloc::vec;
    use sce_rust_runtime::helpers::scxml_constants::SCXML_EVENT_PROCESSOR_TYPE;
    use sce_rust_runtime::EventType;

    /// The events `endpoint` queued, which in these tests are all it queued.
    fn raised(endpoint: &mut Endpoint<Recorder, Fixed>) -> Vec<EngineEvent> {
        endpoint
            .take_calls()
            .into_iter()
            .map(|call| match call {
                EngineCall::Raise(event) => event,
                other => panic!("expected only events, got {other:?}"),
            })
            .collect()
    }

    fn config(peer: &'static str, retry: Option<RetryPolicy>) -> PeerConfig {
        PeerConfig {
            transport: "wss",
            buffer: Some(crate::outbound::OutboundBuffer {
                max_pending: 4,
                max_age_ms: 0,
            }),
            retry,
            stamp_sequence: false,
            delivery: Delivery {
                dedup: true,
                ordered: false,
            },
            // A generated peer table holds this as a `const`; a test names
            // its peer at run time, so the one-element set is leaked.
            responders: Responders::Named(Box::leak(Box::new([peer]))),
            deadline_ms: None,
            reply_events: &[],
            causal: None,
        }
    }

    fn endpoint(
        machine: &str,
        peer: &'static str,
        retry: Option<RetryPolicy>,
    ) -> Endpoint<Recorder, Fixed> {
        let mut router = Router::new(machine, 8, 50).unwrap();
        router.add_peer(peer, config(peer, retry));
        let mut endpoint = Endpoint::new(router, Recorder::default(), Fixed::default());
        endpoint.peer_ready(peer);
        endpoint
    }

    fn send(event: &str, send_id: &str) -> HostSendRequest {
        HostSendRequest {
            processor_type: MESH_PROCESSOR_TYPE.to_string(),
            event_name: event.to_string(),
            target: "#hmi".to_string(),
            send_id: send_id.to_string(),
            event_data: r#"{"a":1}"#.to_string(),
            ..HostSendRequest::default()
        }
    }

    fn failure(retryable: bool) -> TransportFailure {
        TransportFailure {
            retryable,
            message: Some("reset".to_string()),
            queue_full: None,
        }
    }

    /// SCE_MESH.md section 22.9: an answer that did not verify is told to
    /// the machine as row 19, naming the binding it arrived on, and leaves
    /// the link as ready as it was. Red if `deliver` drops the event, or if
    /// it ends readiness as row 1 would.
    #[test]
    fn an_answer_that_did_not_verify_is_row_19_and_leaves_the_link_ready() {
        use crate::link::{deliver, LinkEvent};

        let mut hmi = endpoint("ecu", "hmi", None);
        deliver(
            &mut hmi,
            LinkEvent::Unauthenticated("hmi".to_string(), "no signature".to_string()),
        );
        let events = raised(&mut hmi);
        let [event] = events.as_slice() else {
            panic!("expected one error event, got {events:?}");
        };
        assert_eq!(event.name, "error.communication");
        assert_eq!(
            event.metadata.data,
            r#"{"errorName":"communication","reason":"responseUnauthenticated","target":"hmi","transport":"wss"}"#
        );
        hmi.send(&send("note", "after"));
        assert_eq!(
            hmi.transport.sent.len(),
            1,
            "the link is still ready, so a send leaves at once"
        );
    }

    /// docs/adr/0152, D6: a subscribe to a value is the transport's when it carries the peer's
    /// subscriptions, and leaves as no envelope; what the subscription delivers is told as
    /// `field.notify.<value>` from the peer, and an end not asked for, or a subscribe the
    /// transport refused, as row 2 naming the value. Red if `send` routes the subscribe as an
    /// event, or if `deliver` drops either event.
    #[test]
    fn a_subscription_is_the_transports_and_what_it_delivers_is_field_notify() {
        use crate::link::{deliver, LinkEvent};

        let mut hmi = endpoint("ecu", "hmi", None);
        hmi.transport.subscribes = true;
        hmi.send(&send("event.subscribe.board", "s-1"));
        hmi.send(&send("event.unsubscribe.board", "s-2"));
        assert!(
            hmi.transport.sent.is_empty(),
            "a subscribe left as an envelope"
        );
        assert_eq!(
            hmi.transport.asks,
            vec![
                ("hmi".to_string(), "board".to_string(), false),
                ("hmi".to_string(), "board".to_string(), true),
            ]
        );
        deliver(
            &mut hmi,
            LinkEvent::Notified(
                "hmi".to_string(),
                "board".to_string(),
                r#"{"n":1}"#.to_string(),
            ),
        );
        deliver(
            &mut hmi,
            LinkEvent::Unsubscribed(
                "hmi".to_string(),
                "board".to_string(),
                "notInAudience".to_string(),
            ),
        );
        hmi.transport.failures.push_back(failure(false));
        hmi.send(&send("event.subscribe.tasks", "s-3"));
        let events = raised(&mut hmi);
        let [notified, ended, refused] = events.as_slice() else {
            panic!("expected three events, got {events:?}");
        };
        assert_eq!(notified.name, "field.notify.board");
        assert_eq!(notified.metadata.data, r#"{"n":1}"#);
        assert_eq!(notified.metadata.origin_address(), "mesh://hmi");
        assert_eq!(ended.name, "error.communication");
        assert!(
            ended.metadata.data.contains(r#""reason":"sendFailed""#)
                && ended
                    .metadata
                    .data
                    .contains("the subscription to board ended: notInAudience"),
            "{}",
            ended.metadata.data
        );
        assert_eq!(refused.name, "error.communication");
        assert!(refused
            .metadata
            .data
            .contains(r#""transport_error":"reset""#));
    }

    /// A transport that does not carry subscriptions sends a subscribe as it sends any event,
    /// and an event of another name is never an ask. Red if `ValueAsk::of` reads a name that is
    /// no subscribe, or an empty value.
    #[test]
    fn a_subscribe_a_transport_does_not_carry_is_sent_as_an_event() {
        let mut hmi = endpoint("ecu", "hmi", None);
        hmi.send(&send("event.subscribe.board", "s-1"));
        assert_eq!(hmi.transport.sent.len(), 1);
        assert!(hmi.transport.asks.is_empty());
        assert_eq!(
            ValueAsk::of("event.unsubscribe.board", "{}"),
            Some(ValueAsk {
                value: "board",
                ends: true,
                data: "{}"
            })
        );
        assert_eq!(ValueAsk::of("event.subscribe.", "{}"), None);
        assert_eq!(ValueAsk::of("field.notify.board", "{}"), None);
    }

    /// docs/adr/0113, D4: a fence ends what the binding held that its server
    /// had not acknowledged as row 20, naming the envelope and the binding,
    /// and a transmission of it waiting out its backoff is not made. Red if
    /// `deliver` drops the event, or if the retry is left to run under the
    /// next incarnation.
    #[test]
    fn a_fence_ends_what_was_sent_as_row_20_and_retries_none_of_it() {
        use crate::generated::envelope::Envelope;
        use crate::link::{deliver, LinkEvent};

        let retry = RetryPolicy {
            max_retries: 3,
            initial_backoff_ms: 100,
            backoff_multiplier: 2.0,
            max_backoff_ms: 300,
            jitter_pct: 0,
        };
        let mut hmi = endpoint("ecu", "hmi", Some(retry));
        hmi.send(&send("note", "s-1"));
        let (_, bytes) = hmi.transport.sent.pop().expect("sent at once");
        hmi.transmit_failed("hmi", bytes.clone(), Attempts::default(), failure(true));
        assert!(!hmi.is_quiet(), "a retry waits out its backoff");
        deliver(
            &mut hmi,
            LinkEvent::Fenced("hmi".to_string(), vec![bytes.clone()]),
        );
        let id = Envelope::decode(&mut sce_forge_runtime::codec::SceCursor::new(&bytes))
            .unwrap()
            .id;
        let events = raised(&mut hmi);
        let [event] = events.as_slice() else {
            panic!("expected one error event, got {events:?}");
        };
        assert_eq!(event.name, "error.communication");
        assert_eq!(
            event.metadata.data,
            format!(
                r#"{{"errorName":"communication","reason":"outcomeUnknown","envelope_id":"{}","target":"hmi","transport":"wss"}}"#,
                crate::rpc::uuid_text(&<[u8; 16]>::from(id))
            )
        );
        assert!(hmi.is_quiet(), "the retry is not made");
    }

    /// docs/adr/0117, the amendment of 2026-12-27: however a person's time ends, a transmission of
    /// theirs that waits out its backoff and one that waits for the link are given up and told, and
    /// neither is made for the next; and each the machine sends says whom it is sent for. Red if
    /// `deliver` drops the person's end, if a retry is left to run under the next person, or if the
    /// transport is not told who acts.
    #[test]
    fn what_a_person_sent_is_given_up_with_them_and_sent_for_nobody_else() {
        use crate::link::{deliver, EndedBy, LinkEvent, PersonEvent};

        let retry = RetryPolicy {
            max_retries: 3,
            initial_backoff_ms: 100,
            backoff_multiplier: 2.0,
            max_backoff_ms: 300,
            jitter_pct: 0,
        };
        let person = |event| LinkEvent::Person("hmi".to_string(), event);
        for by in [EndedBy::Server, EndedBy::Confirmation, EndedBy::Leave] {
            let mut ecu = endpoint("ecu", "hmi", Some(retry));
            deliver(&mut ecu, person(PersonEvent::SignedIn { incarnation: 7 }));
            ecu.send(&send("note", "s-1"));
            assert_eq!(ecu.transport.under, [Some(7)]);
            let (_, bytes) = ecu.transport.sent.pop().expect("sent at once");
            ecu.transmit_failed("hmi", bytes, Attempts::default(), failure(true));
            deliver(
                &mut ecu,
                LinkEvent::Interrupted("hmi".to_string(), "away".to_string()),
            );
            ecu.send(&send("note", "s-2"));
            assert_eq!(raised(&mut ecu).len(), 1, "the link is away");
            deliver(&mut ecu, person(PersonEvent::Ended { by }));
            let events = raised(&mut ecu);
            assert_eq!(events.len(), 2, "{events:?}");
            assert!(
                events
                    .iter()
                    .all(|event| event.metadata.data.contains(ENDED_PERSON)),
                "{events:?}"
            );
            assert!(ecu.is_quiet(), "nothing of theirs waits");
            deliver(&mut ecu, person(PersonEvent::SignedIn { incarnation: 9 }));
            deliver(&mut ecu, LinkEvent::Ready("hmi".to_string()));
            assert!(ecu.transport.sent.is_empty(), "nothing of theirs is sent");
            ecu.send(&send("note", "s-3"));
            assert_eq!(ecu.transport.under.last(), Some(&Some(9)));
        }
    }

    /// What the machine is told when it sends to `target` and no binding for it is held: one
    /// `error.communication`, row 1 (`transportUnavailable`), that names the target and no
    /// transport, because the deployment bound none.
    fn assert_unbound(hub: &mut Endpoint<Recorder, Fixed>, target: &str) {
        hub.send(&HostSendRequest {
            target: format!("#{target}"),
            ..send("note", "unbound")
        });
        let events = raised(hub);
        let [event] = events.as_slice() else {
            panic!("expected one error event, got {events:?}");
        };
        assert_eq!(event.name, "error.communication");
        assert!(
            event.metadata.data.contains("transportUnavailable")
                && event
                    .metadata
                    .data
                    .contains(&format!("\"target\":\"{target}\""))
                && !event.metadata.data.contains("\"transport\""),
            "{}",
            event.metadata.data
        );
        assert!(hub.transport.sent.is_empty(), "nothing was transmitted");
        assert!(hub.take_host_errors().is_empty());
    }

    /// A peer bound after the endpoint was built is one the machine can send to and hear from, and a
    /// peer that was never bound is neither: a send to it is `error.communication`.
    #[test]
    fn a_peer_bound_while_the_endpoint_runs_is_one_it_can_send_to() {
        let mut hub = endpoint("hub", "dev-0", None);
        assert!(!hub.has_peer("dev-1"));
        assert_unbound(&mut hub, "dev-1");

        hub.add_peer("dev-1", config("dev-1", None));
        assert!(hub.has_peer("dev-1"));
        hub.peer_ready("dev-1");
        hub.send(&HostSendRequest {
            target: "#dev-1".to_string(),
            ..send("note", "n-2")
        });
        assert!(hub.take_host_errors().is_empty());
        assert!(raised(&mut hub).is_empty(), "nothing was raised");
        let sent = hub.transport.sent.pop().unwrap();
        assert_eq!(sent.0, "dev-1");
    }

    /// A peer that left is unbound: a send to it is `error.communication`, what it had sent is not
    /// remembered (so the same envelope is delivered again if a peer of that name comes back),
    /// and what the endpoint held to retry to it is dropped. Another peer is not touched.
    #[test]
    fn a_peer_that_left_is_forgotten_and_the_others_are_not() {
        let mut ecu = endpoint("ecu", "hub", None);
        ecu.send(&HostSendRequest {
            target: "#hub".to_string(),
            ..send("go", "s-1")
        });
        let (_, bytes) = ecu.transport.sent.pop().unwrap();

        let mut hub = endpoint("hub", "ecu", None);
        hub.add_peer("other", config("other", None));
        hub.peer_ready("other");
        hub.receive("ecu", bytes.clone());
        hub.receive("ecu", bytes.clone());
        assert_eq!(raised(&mut hub).len(), 1, "the second is a duplicate");

        hub.remove_peer("ecu");
        assert!(!hub.has_peer("ecu"));
        assert!(hub.has_peer("other"));
        // A link that was ready and is gone is the one edge a binding raises (§mesh-18.3), and the
        // machine is told it once, as when the link is lost.
        let edge = raised(&mut hub);
        assert_eq!(edge.len(), 1, "{edge:?}");
        assert_eq!(edge[0].name, "error.communication");
        assert_unbound(&mut hub, "ecu");

        // The peer is bound again by the host: what it sent before is new to the window.
        hub.add_peer("ecu", config("ecu", None));
        hub.receive("ecu", bytes);
        assert_eq!(raised(&mut hub).len(), 1, "its window did not outlive it");

        hub.send(&HostSendRequest {
            target: "#other".to_string(),
            ..send("note", "n-2")
        });
        assert!(hub.take_host_errors().is_empty(), "the other peer is bound");
        assert!(raised(&mut hub).is_empty());
        assert_eq!(hub.transport.sent.pop().unwrap().0, "other");
    }

    /// An envelope a link delivers in another machine's name is told to the host and to no
    /// engine, and leaves that machine's stream as it was (SCE_MESH.md section 10.9, invariant
    /// 10): ecu's envelope, played again on hud's link, is refused, and ecu's own copy is then
    /// delivered once, with ecu's origin. Red if the router takes `source` over the link: the
    /// copy on hud's link is then delivered as ecu's, and ecu's own is dropped as a duplicate.
    #[test]
    fn an_envelope_on_another_machines_link_reaches_the_host_and_not_the_machine() {
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.send(&send("go", "s-1"));
        let (_, bytes) = ecu.transport.sent.pop().unwrap();

        let mut hmi = endpoint("hmi", "ecu", None);
        hmi.add_peer("hud", config("hud", None));
        hmi.receive("hud", bytes.clone());
        assert_eq!(
            hmi.take_host_errors(),
            vec![RouterError::SourceNotLink {
                peer: "hud".to_string(),
                source: "ecu".to_string(),
            }]
        );
        assert!(hmi.take_calls().is_empty(), "no engine is told");

        hmi.receive("ecu", bytes);
        let events = raised(&mut hmi);
        let [event] = events.as_slice() else {
            panic!("expected ecu's event once, got {events:?}");
        };
        assert_eq!(event.name, "go");
        assert_eq!(event.metadata.origin_address(), "mesh://ecu");
        assert!(hmi.take_host_errors().is_empty());
    }

    /// An endpoint is quiet only while it holds nothing a later call acts on: a request
    /// waiting for its answer, a send waiting out its backoff and a send buffered for a peer
    /// that is not ready each keep it from being quiet, and each, once it ends, lets it be.
    #[test]
    fn an_endpoint_is_quiet_only_while_it_holds_nothing_pending() {
        let mut ecu = endpoint("ecu", "hmi", None);
        assert!(ecu.is_quiet());

        // A request waits for its answer until its deadline ends it.
        let mut params = std::collections::HashMap::new();
        params.insert(
            crate::rpc::MESH_EVENT_PARAM.to_string(),
            vec!["service.request.force".to_string()],
        );
        params.insert(
            crate::rpc::MESH_DEADLINE_PARAM.to_string(),
            vec!["50".to_string()],
        );
        let started = ecu.invoke(&HostInvokeRequest {
            processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
            invoke_id: "ask".to_string(),
            src: "#hmi".to_string(),
            params,
            token: 1,
            ..HostInvokeRequest::default()
        });
        assert!(started.refusal.is_none(), "{started:?}");
        let (_, request) = ecu.transport.sent.pop().unwrap();
        let envelope = crate::generated::envelope::Envelope::decode(
            &mut sce_forge_runtime::codec::SceCursor::new(&request),
        )
        .unwrap();
        let wire: [u8; 16] = envelope.invoke_id.unwrap().into();
        assert!(ecu.awaits_reply(&wire));
        assert!(
            !ecu.awaits_reply(&[0xEE; 16]),
            "no request went out under it"
        );
        assert!(!ecu.is_quiet(), "a request waits");
        ecu.environment.now = 50;
        ecu.tick();
        assert!(!ecu.awaits_reply(&wire));
        assert!(!ecu.is_quiet(), "its end is still for the engine");
        ecu.take_calls();
        assert!(ecu.is_quiet());

        // A send waits out its backoff.
        let policy = RetryPolicy {
            max_retries: 1,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut retrying = endpoint("ecu", "hmi", Some(policy));
        retrying.transport.failures.push_back(failure(true));
        retrying.send(&send("go", "s-1"));
        assert!(!retrying.is_quiet(), "a send waits out its backoff");
        retrying.environment.now = 10;
        retrying.tick();
        assert!(retrying.is_quiet());

        // A send is buffered for a peer that is not ready.
        let mut buffered = endpoint("ecu", "hmi", None);
        buffered.peer_not_ready("hmi");
        buffered.take_calls();
        buffered.send(&send("go", "s-2"));
        assert!(!buffered.is_quiet(), "a send is buffered");
        buffered.peer_ready("hmi");
        assert!(buffered.is_quiet());
    }

    /// The order an HTTPS exchange that lost its response hands the client its events in
    /// (SCE_MESH.md section 22.4): the exchange that carried a request fails after the server
    /// took it, so the request comes back unsent and the link is interrupted, and only then does
    /// the reply arrive, from the mailbox or answering the copy sent again. Handed to the
    /// endpoint as the binding hands them, the request stays waiting through the failure, its
    /// copy goes again under the retry policy, and the reply ends the invocation once. Red if an
    /// interrupted link is applied as a lost one: the reply then finds nothing waiting, and the
    /// invocation never ends.
    #[test]
    fn a_reply_after_an_interrupted_exchange_ends_the_request_once() {
        use crate::link::{deliver, LinkEvent};

        let policy = RetryPolicy {
            max_retries: 3,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        let mut params = std::collections::HashMap::new();
        params.insert(
            crate::rpc::MESH_EVENT_PARAM.to_string(),
            vec!["service.request.force".to_string()],
        );
        let started = ecu.invoke(&HostInvokeRequest {
            processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
            invoke_id: "ask".to_string(),
            src: "#hmi".to_string(),
            params,
            token: 1,
            ..HostInvokeRequest::default()
        });
        assert!(started.refusal.is_none(), "{started:?}");
        let (_, request) = ecu.transport.sent.pop().unwrap();
        let envelope = crate::generated::envelope::Envelope::decode(
            &mut sce_forge_runtime::codec::SceCursor::new(&request),
        )
        .unwrap();
        let wire: [u8; 16] = envelope.invoke_id.unwrap().into();

        // The server's machine took the request and answered it.
        let mut hmi = Endpoint::new(
            Router::new("hmi", 8, 50).unwrap(),
            Recorder::default(),
            Fixed::default(),
        );
        hmi.add_peer(
            "ecu",
            PeerConfig {
                reply_events: &["service.response.force"],
                ..config("ecu", None)
            },
        );
        hmi.peer_ready("ecu");
        hmi.receive("ecu", request.clone());
        assert_eq!(raised(&mut hmi).len(), 1, "the request reached the machine");
        hmi.send(&HostSendRequest {
            target: "#ecu".to_string(),
            invoke_id: crate::rpc::uuid_text(&wire),
            ..send("service.response.force", "")
        });
        let (_, answer) = hmi.transport.sent.pop().unwrap();

        // The response that would have carried it was lost.
        deliver(
            &mut ecu,
            LinkEvent::Unsent("hmi".to_string(), request.clone(), Attempts::default()),
        );
        deliver(
            &mut ecu,
            LinkEvent::Interrupted("hmi".to_string(), "the connection closed".to_string()),
        );
        let edge = raised(&mut ecu);
        assert_eq!(edge.len(), 1, "{edge:?}");
        assert!(
            edge[0].metadata.data.contains("transportUnavailable"),
            "row 1, and no row 5: {}",
            edge[0].metadata.data
        );
        assert!(ecu.awaits_reply(&wire), "the request still waits");

        ecu.environment.now = 10;
        ecu.tick();
        assert_eq!(
            ecu.transport.sent.pop(),
            Some(("hmi".to_string(), request)),
            "the copy goes again"
        );
        deliver(&mut ecu, LinkEvent::Ready("hmi".to_string()));
        deliver(
            &mut ecu,
            LinkEvent::Received("hmi".to_string(), answer.clone()),
        );
        deliver(&mut ecu, LinkEvent::Received("hmi".to_string(), answer));
        let ended: Vec<EngineCall> = ecu.take_calls();
        assert!(
            matches!(
                ended.as_slice(),
                [EngineCall::EndInvoke { invoke_id, failed: false, .. }] if invoke_id == "ask"
            ),
            "{ended:?}"
        );
        assert!(!ecu.awaits_reply(&wire));
    }

    /// SCE_MESH.md section 22.4: a request its link withdrew past its deadline ends with the
    /// deadline's own error, once, whether the link or the endpoint's clock comes first. Red if
    /// `deliver` passes the withdrawal over, or either of the two ends a request the other ended.
    #[test]
    fn a_request_withdrawn_past_its_deadline_is_answered_once() {
        use crate::link::{deliver, LinkEvent};

        for link_first in [true, false] {
            let mut ecu = endpoint("ecu", "hmi", None);
            let mut params = std::collections::HashMap::new();
            params.insert(
                crate::rpc::MESH_EVENT_PARAM.to_string(),
                vec!["service.request.force".to_string()],
            );
            params.insert(
                crate::rpc::MESH_DEADLINE_PARAM.to_string(),
                vec!["50".to_string()],
            );
            let started = ecu.invoke(&HostInvokeRequest {
                processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
                invoke_id: "ask".to_string(),
                src: "#hmi".to_string(),
                params,
                token: 1,
                ..HostInvokeRequest::default()
            });
            assert!(started.refusal.is_none(), "{started:?}");
            let (_, request) = ecu.transport.sent.pop().unwrap();
            let withdrawn = LinkEvent::Expired("hmi".to_string(), request);

            if link_first {
                deliver(&mut ecu, withdrawn);
                ecu.environment.now = 50;
                ecu.tick();
            } else {
                ecu.environment.now = 50;
                ecu.tick();
                deliver(&mut ecu, withdrawn);
            }
            let ended: Vec<EngineCall> = ecu.take_calls();
            assert!(
                matches!(
                    ended.as_slice(),
                    [EngineCall::EndInvoke { invoke_id, failed: true, data, source: None, .. }]
                        if invoke_id == "ask" && data.contains("deadlineExceeded")
                ),
                "{ended:?}"
            );
            assert!(ecu.is_quiet());
            assert!(ecu.take_host_errors().is_empty());
        }
    }

    #[test]
    fn removing_a_peer_that_is_not_bound_changes_nothing() {
        let mut hub = endpoint("hub", "ecu", None);
        hub.remove_peer("nobody");
        assert!(hub.has_peer("ecu"));
        assert!(hub.take_host_errors().is_empty());
        assert!(hub.take_calls().is_empty());
    }

    /// SCE_MESH.md section 18.2: an endpoint forwards nothing, so it takes the envelope of a frame
    /// that names its own machine as the link's, and drops one that names another member. Red if
    /// `deliver` hands the core an envelope a frame meant for another member, or drops one meant
    /// for this machine.
    #[test]
    fn an_endpoint_takes_a_frame_for_itself_and_drops_one_for_another_member() {
        use crate::link::{deliver, LinkEvent};

        let mut ecu = endpoint("ecu", "hmi", None);
        let mut hmi = endpoint("hmi", "ecu", None);
        ecu.send(&send("go", "s-7"));
        let (_, bytes) = ecu.transport.sent.pop().unwrap();

        deliver(
            &mut hmi,
            LinkEvent::Addressed("ecu".to_string(), "tablet".to_string(), bytes.clone()),
        );
        assert!(raised(&mut hmi).is_empty(), "a frame for another member");
        deliver(
            &mut hmi,
            LinkEvent::Addressed("ecu".to_string(), "hmi".to_string(), bytes),
        );
        assert_eq!(raised(&mut hmi).len(), 1, "a frame for this machine");
    }

    #[test]
    fn a_delivered_event_carries_the_fields_the_cpp_core_gives_it() {
        let mut ecu = endpoint("ecu", "hmi", None);
        let mut hmi = endpoint("hmi", "ecu", None);
        ecu.send(&send("go", "s-7"));
        let (peer, bytes) = ecu.transport.sent.pop().unwrap();
        assert_eq!(peer, "hmi");
        hmi.receive("ecu", bytes);

        let events = raised(&mut hmi);
        let [event] = events.as_slice() else {
            panic!("expected one event, got {events:?}");
        };
        assert_eq!(event.name, "go");
        assert_eq!(event.metadata.data, r#"{"a":1}"#);
        assert_eq!(event.metadata.event_type, EventType::External);
        assert_eq!(event.metadata.origin_address(), "mesh://ecu");
        assert_eq!(
            event.metadata.origin_processor(),
            SCXML_EVENT_PROCESSOR_TYPE
        );
        assert!(event.metadata.sender.is_empty());
        assert_eq!(event.metadata.send_id, "s-7");
    }

    /// docs/adr/0113, D2: an event from an instance of an open machine carries the instance's own
    /// origin, `mesh://<machine>/<instance>`, and a send to that origin reaches the instance's
    /// link. Red if the origin names the machine alone, which every instance shares.
    #[test]
    fn an_instances_event_carries_its_origin_and_a_send_to_it_reaches_it() {
        let mut phone = endpoint("phone", "cloud", None);
        let mut cloud = Endpoint::new(
            Router::new("cloud", 8, 50).unwrap(),
            Recorder::default(),
            Fixed::default(),
        );
        cloud
            .open_machine(
                "phone",
                PeerConfig {
                    responders: Responders::Instance,
                    ..config("phone", None)
                },
                4,
            )
            .unwrap();
        phone.send(&HostSendRequest {
            target: "#cloud".to_string(),
            ..send("go", "s-1")
        });
        let (_, sent) = phone.transport.sent.pop().unwrap();
        // The instance's host names it in the envelope (docs/adr/0113, D1).
        let mut envelope = crate::generated::envelope::Envelope::decode(
            &mut sce_forge_runtime::codec::SceCursor::new(&sent),
        )
        .unwrap();
        envelope.instance = Some(crate::router::within("a1").unwrap());
        cloud.receive("phone/a1", envelope.encode_to_vec());
        let events = raised(&mut cloud);
        let [event] = events.as_slice() else {
            panic!("expected one event, got {events:?}");
        };
        assert_eq!(event.metadata.origin_address(), "mesh://phone/a1");

        cloud.peer_ready("phone/a1");
        cloud.send(&HostSendRequest {
            target: event.metadata.origin_address().to_string(),
            ..send("back", "s-2")
        });
        let (peer, _) = cloud.transport.sent.pop().unwrap();
        assert_eq!(peer, "phone/a1");
    }

    /// A link the host authenticated may be forbidden some events: they are dropped before the
    /// machine is told, whatever source the envelope names, and the host is told instead; the
    /// others go through, and a link that is not forbidden is untouched.
    #[test]
    fn a_link_may_be_forbidden_events() {
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.send(&send("go", "s-1"));
        let (_, go) = ecu.transport.sent.pop().unwrap();
        ecu.send(&send("stop", "s-2"));
        let (_, stop) = ecu.transport.sent.pop().unwrap();

        let mut hmi = endpoint("hmi", "ecu", None);
        hmi.forbid_events_from("ecu", &["go"]);
        hmi.receive("ecu", go.clone());
        hmi.receive("ecu", stop.clone());
        let events = raised(&mut hmi);
        assert_eq!(
            events.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["stop"],
            "what the link may not deliver never reaches the machine"
        );
        assert_eq!(
            hmi.take_host_errors(),
            vec![RouterError::EventForbidden {
                peer: "ecu".to_string(),
                event: "go".to_string()
            }]
        );

        // Lifted, it is delivered; and a link nothing was forbidden on is not touched.
        hmi.forbid_events_from("ecu", &[]);
        let mut again = endpoint("hmi", "ecu", None);
        again.receive("ecu", go);
        assert_eq!(raised(&mut again).len(), 1);
        assert!(again.take_host_errors().is_empty());
    }

    /// SCE_MESH.md section 10.6.4: what waited behind a gap is released when the gap has waited out
    /// its timeout, and the link may deliver no more then than it may at once: one of a forbidden
    /// event, and one the admission refuses, are told to the host and not to the machine. Red if the
    /// tick applies what it released without asking: a sender that leaves a number out would be past
    /// both for all it sends after it.
    #[test]
    fn what_a_gap_held_is_judged_as_what_its_link_delivers() {
        struct NoStop;
        impl Admission for NoStop {
            fn admit(
                &mut self,
                peer: &str,
                event: &str,
                _data: &str,
            ) -> Result<Option<String>, String> {
                assert_eq!(peer, "ecu");
                match event {
                    "stop" => Err("no stop".to_string()),
                    _ => Ok(None),
                }
            }
        }
        let ordered = |machine: &str, peer: &'static str| {
            let mut router = Router::new(machine, 8, 50).unwrap();
            router.add_peer(
                peer,
                PeerConfig {
                    stamp_sequence: true,
                    delivery: Delivery {
                        dedup: true,
                        ordered: true,
                    },
                    ..config(peer, None)
                },
            );
            let mut endpoint = Endpoint::new(router, Recorder::default(), Fixed::default());
            endpoint.peer_ready(peer);
            endpoint
        };
        let mut ecu = ordered("ecu", "hmi");
        let mut hmi = ordered("hmi", "ecu");
        hmi.forbid_events_from("ecu", &["go"]);
        hmi.set_admission(Box::new(NoStop));
        for event in ["lost", "go", "stop", "stay"] {
            ecu.send(&send(event, "s"));
        }
        // The first is lost, and the rest wait for it.
        let sent: Vec<Vec<u8>> = ecu.transport.sent.drain(..).map(|(_, b)| b).collect();
        for bytes in &sent[1..] {
            hmi.receive("ecu", bytes.clone());
        }
        assert!(raised(&mut hmi).is_empty());
        assert!(hmi.take_host_errors().is_empty());

        hmi.environment.now = 50;
        hmi.tick();
        let events = raised(&mut hmi);
        assert_eq!(
            events.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["stay", "error.communication"]
        );
        assert_eq!(
            hmi.take_host_errors(),
            vec![
                RouterError::EventForbidden {
                    peer: "ecu".to_string(),
                    event: "go".to_string(),
                },
                RouterError::EventNotAdmitted {
                    peer: "ecu".to_string(),
                    event: "stop".to_string(),
                    reason: "no stop".to_string(),
                },
            ]
        );
    }

    /// docs/adr/0194, A1: the host says for whom each request the machine starts is asked, and it
    /// leaves quoting them, or quoting nobody; one the host cannot name anybody for is not sent, the
    /// machine is told so, and the host too. Red if the quote is left out, kept for the request after,
    /// or if a request the host refused leaves without one.
    #[test]
    fn a_quoter_says_for_whom_each_request_is_asked() {
        struct ByInvocation;
        impl Quoter for ByInvocation {
            fn quote(&mut self, request: &HostInvokeRequest) -> Result<Option<Quoted>, String> {
                match request.invoke_id.as_str() {
                    "for-alice" => Ok(Some(Quoted::Principal {
                        issuer: "https://id.example".to_string(),
                        subject: "alice".to_string(),
                    })),
                    "own" => Ok(None),
                    other => Err(alloc::format!("nobody is known for '{other}'")),
                }
            }
        }
        let mut gate = endpoint("gate", "cloud", None);
        gate.add_peer(
            "cloud",
            PeerConfig {
                transport: "https",
                buffer: None,
                ..config("cloud", None)
            },
        );
        gate.set_quoter(Box::new(ByInvocation));
        let mut params = std::collections::HashMap::new();
        params.insert(
            crate::rpc::MESH_EVENT_PARAM.to_string(),
            vec!["service.request.tasks".to_string()],
        );
        let ask = |id: &str| HostInvokeRequest {
            processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
            invoke_id: id.to_string(),
            src: "#cloud".to_string(),
            params: params.clone(),
            token: 1,
            ..HostInvokeRequest::default()
        };
        for (id, whom) in [("for-alice", Some("alice")), ("own", None)] {
            let started = gate.invoke(&ask(id));
            assert!(started.refusal.is_none(), "{started:?}");
            let (_, request) = gate.transport.sent.pop().unwrap();
            let envelope = crate::generated::envelope::Envelope::decode(
                &mut sce_forge_runtime::codec::SceCursor::new(&request),
            )
            .unwrap();
            assert_eq!(
                envelope.quoted_subject.map(|subject| subject.to_string()),
                whom.map(str::to_string)
            );
        }
        assert!(gate.invoke(&ask("stranger")).refusal.is_some());
        assert!(gate.transport.sent.is_empty(), "it did not leave");
        assert_eq!(
            gate.take_host_errors(),
            vec![RouterError::RequestNotQuoted {
                target: "#cloud".to_string(),
                reason: "nobody is known for 'stranger'".to_string(),
            }]
        );
    }

    /// What decides an event's admission is shown the link, the name and the data the sender
    /// wrote; an event it does not admit never reaches the machine and the host is told why,
    /// and one it admits goes through.
    #[test]
    fn an_admission_decides_what_reaches_the_machine() {
        struct OnlyShort;
        impl Admission for OnlyShort {
            fn admit(
                &mut self,
                peer: &str,
                event: &str,
                data: &str,
            ) -> Result<Option<String>, String> {
                assert_eq!(peer, "ecu");
                if event == "go" {
                    // What the sealer wrote for the host is taken out before the machine
                    // is told.
                    Ok(data.strip_suffix("+seal").map(str::to_string))
                } else {
                    Err(alloc::format!("{event} is not for this link"))
                }
            }
        }
        struct Seal;
        impl Sealer for Seal {
            fn seal(
                &mut self,
                target: &str,
                event: &str,
                data: &str,
            ) -> Result<Option<String>, String> {
                assert_eq!(target, "#hmi");
                if event == "never" {
                    return Err("this one does not leave".to_string());
                }
                Ok(Some(alloc::format!("{data}+seal")))
            }
        }
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.set_sealer(Box::new(Seal));
        ecu.send(&send("go", "s-1"));
        let (_, go) = ecu.transport.sent.pop().unwrap();
        ecu.send(&send("stop", "s-2"));
        let (_, stop) = ecu.transport.sent.pop().unwrap();

        let mut hmi = endpoint("hmi", "ecu", None);
        hmi.set_admission(Box::new(OnlyShort));
        hmi.receive("ecu", go);
        hmi.receive("ecu", stop);
        let events = raised(&mut hmi);
        assert_eq!(
            events.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["go"]
        );
        assert_eq!(
            events[0].metadata.data, r#"{"a":1}"#,
            "the machine is told what it sent, without what the host wrote"
        );
        assert_eq!(
            hmi.take_host_errors(),
            vec![RouterError::EventNotAdmitted {
                peer: "ecu".to_string(),
                event: "stop".to_string(),
                reason: "stop is not for this link".to_string(),
            }]
        );

        // A send the sealer says must not leave is dropped, told to the host, and nothing goes
        // in its place.
        ecu.send(&send("never", "s-3"));
        assert!(ecu.transport.sent.is_empty());
        assert_eq!(
            ecu.take_host_errors(),
            vec![RouterError::EventNotSealed {
                target: "#hmi".to_string(),
                event: "never".to_string(),
                reason: "this one does not leave".to_string(),
            }]
        );
    }

    /// docs/adr/0153, D3: each reference to a blob is written as the party its event goes to, or comes
    /// from, has it. An event that names a blob its sender does not hold never reaches the machine:
    /// the host is told why, and where it is a request its sender is too, by the request's one answer,
    /// which a repeat of the request is given again. Red if the machine is told of it, if its sender
    /// waits for an answer that no one makes, or if the crossing is not told that the answer goes again.
    #[test]
    fn an_event_that_names_a_blob_its_sender_does_not_hold_is_refused() {
        #[derive(Default)]
        struct Names {
            repeated: Mutex<Vec<(String, Vec<u8>)>>,
        }
        impl BlobCrossing for Names {
            fn leaves(&self, peer: &str, _event: &str, data: &str) -> Option<String> {
                data.contains("own")
                    .then(|| data.replace("own", &alloc::format!("of {peer}")))
            }
            fn arrives(
                &self,
                peer: &str,
                _event: &str,
                data: &str,
            ) -> Result<Option<String>, &'static str> {
                assert_eq!(peer, "ecu");
                if data.contains("another's") {
                    return Err("unknown_blob");
                }
                let named = data.contains("of hmi");
                Ok(named.then(|| data.replace("of hmi", "in transit")))
            }
            fn repeats(&self, peer: &str, envelope: &[u8]) {
                let mut repeated = self.repeated.lock().unwrap();
                repeated.push((peer.to_string(), envelope.to_vec()));
            }
        }
        let names = Arc::new(Names::default());
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.hold_blobs_by(names.clone());
        let mut hmi = endpoint("hmi", "ecu", None);
        hmi.hold_blobs_by(names.clone());
        let told = |photo: &str| HostSendRequest {
            event_data: alloc::format!(r#"{{"photo":"{photo}"}}"#),
            ..send("go", "")
        };
        for photo in ["own", "another's", "none"] {
            ecu.send(&told(photo));
            let (_, bytes) = ecu.transport.sent.pop().unwrap();
            hmi.receive("ecu", bytes);
        }
        let events = raised(&mut hmi);
        let data: Vec<&str> = events.iter().map(|e| e.metadata.data.as_str()).collect();
        assert_eq!(data, [r#"{"photo":"in transit"}"#, r#"{"photo":"none"}"#]);
        let refused = |event: &str| RouterError::EventNotAdmitted {
            peer: "ecu".to_string(),
            event: event.to_string(),
            reason: "unknown_blob".to_string(),
        };
        assert_eq!(hmi.take_host_errors(), [refused("go")]);

        let mut params = std::collections::HashMap::new();
        params.insert(
            crate::rpc::MESH_EVENT_PARAM.to_string(),
            vec!["service.request.look".to_string()],
        );
        let started = ecu.invoke(&HostInvokeRequest {
            processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
            invoke_id: "look".to_string(),
            src: "#hmi".to_string(),
            params,
            event_data: told("another's").event_data,
            token: 1,
            ..HostInvokeRequest::default()
        });
        assert!(started.refusal.is_none(), "{started:?}");
        let (_, request) = ecu.transport.sent.pop().unwrap();
        hmi.receive("ecu", request.clone());
        assert!(raised(&mut hmi).is_empty());
        assert_eq!(hmi.take_host_errors(), [refused("service.request.look")]);
        let (_, answer) = hmi.transport.sent.pop().expect("its answer");
        assert_eq!(*names.repeated.lock().unwrap(), []);

        hmi.receive("ecu", request);
        assert!(raised(&mut hmi).is_empty());
        assert_eq!(hmi.take_host_errors(), []);
        let again = hmi.transport.sent.pop().expect("its answer again");
        assert_eq!(again, ("ecu".to_string(), answer.clone()));
        assert_eq!(*names.repeated.lock().unwrap(), [again]);

        ecu.receive("hmi", answer);
        let ended = ecu.take_calls();
        assert_eq!(ended.len(), 1, "{ended:?}");
        let ended = alloc::format!("{ended:?}");
        assert!(ended.contains("unknown_blob"), "{ended}");
        assert!(ecu.is_quiet(), "its request ended");
    }

    #[test]
    fn a_send_without_an_id_arrives_without_one() {
        let mut ecu = endpoint("ecu", "hmi", None);
        let mut hmi = endpoint("hmi", "ecu", None);
        ecu.send(&send("go", ""));
        let (_, bytes) = ecu.transport.sent.pop().unwrap();
        hmi.receive("ecu", bytes);
        assert_eq!(raised(&mut hmi)[0].metadata.send_id, "");
    }

    #[test]
    fn a_failed_send_with_no_retry_policy_is_lost_as_send_failed() {
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.transport.failures.push_back(failure(true));
        ecu.send(&send("go", "s-1"));

        let events = raised(&mut ecu);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        assert_eq!(event.name, "error.communication");
        assert_eq!(
            event.metadata.data,
            r#"{"errorName":"communication","reason":"sendFailed","target":"hmi","transport":"wss","transport_error":"reset"}"#
        );
        // Raised as the C++ core raises it: an envelope from its own machine.
        assert_eq!(event.metadata.origin_address(), "mesh://ecu");
        assert_eq!(event.metadata.send_id, "");
    }

    #[test]
    fn a_retryable_failure_is_sent_again_after_its_backoff() {
        let policy = RetryPolicy {
            max_retries: 2,
            initial_backoff_ms: 100,
            backoff_multiplier: 2.0,
            max_backoff_ms: 1000,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        ecu.transport.failures.push_back(failure(true));
        ecu.send(&send("go", "s-1"));
        assert!(ecu.transport.sent.is_empty());
        assert!(raised(&mut ecu).is_empty());

        ecu.environment.now = 99;
        ecu.tick();
        assert!(ecu.transport.sent.is_empty(), "sent before its backoff");

        ecu.environment.now = 100;
        ecu.tick();
        assert_eq!(ecu.transport.sent.len(), 1);
        assert!(raised(&mut ecu).is_empty());
    }

    /// The router of `cloud`, bound to the instances of the open machine `phone` under `retry`.
    fn open_router(retry: Option<RetryPolicy>) -> Router {
        let mut router = Router::new("cloud", 8, 50).unwrap();
        router
            .open_machine(
                "phone",
                PeerConfig {
                    transport: "https",
                    buffer: None,
                    responders: Responders::Instance,
                    ..config("phone", retry)
                },
                4,
            )
            .unwrap();
        router
    }

    /// The endpoint of [`open_router`].
    fn open_cloud(retry: Option<RetryPolicy>) -> Endpoint<Recorder, Fixed> {
        Endpoint::new(open_router(retry), Recorder::default(), Fixed::default())
    }

    /// The send of `event` to the instance a1 of `phone`.
    fn to_a1(event: &str) -> HostSendRequest {
        HostSendRequest {
            target: "mesh://phone/a1".to_string(),
            ..send(event, "s-1")
        }
    }

    fn standing(incarnation: u64) -> Standing {
        Standing {
            incarnation,
            mark: 1,
            behind: None,
        }
    }

    /// docs/adr/0116, D1: the transport is told the incarnation each envelope was written for, and
    /// one that waits out its backoff ends with that incarnation, told with the attempts made of
    /// it: it is not made again for the next. One sent before any incarnation was known is whoever
    /// stands first's. Red if `stand` leaves the retries: the reminder of the last incarnation then
    /// goes to the next at its backoff; and if the transport is told no incarnation: a mailbox that
    /// another exchange began for the next incarnation takes what was written for the last.
    #[test]
    fn a_transmission_waiting_out_its_backoff_ends_with_the_incarnation_it_was_for() {
        let policy = RetryPolicy {
            max_retries: 3,
            initial_backoff_ms: 100,
            backoff_multiplier: 1.0,
            max_backoff_ms: 100,
            jitter_pct: 0,
        };
        let mut cloud = open_cloud(Some(policy));
        cloud.transport.failures.push_back(failure(true));
        cloud.send(&to_a1("before"));
        cloud.stand("phone/a1", standing(7));
        cloud.environment.now = 100;
        cloud.tick();
        cloud.send(&to_a1("known"));
        assert_eq!(cloud.transport.under, [Some(7), Some(7)]);
        assert!(raised(&mut cloud).is_empty());

        cloud.transport.failures.push_back(failure(true));
        cloud.send(&to_a1("late"));
        cloud.stand("phone/a1", standing(9));
        let events = raised(&mut cloud);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        let data = &event.metadata.data;
        assert!(
            data.contains(r#""reason":"deliveryExhausted""#)
                && data.contains(r#""attempts":1"#)
                && data.contains(ENDED_INCARNATION),
            "{data}"
        );
        cloud.environment.now = 200;
        cloud.tick();
        assert_eq!(cloud.transport.sent.len(), 2, "sent to the next");
        cloud.send(&to_a1("next"));
        assert_eq!(cloud.transport.under.last(), Some(&Some(9)));
    }

    /// docs/adr/0116, the amendment of 2026-12-28: where the instances of a machine act for persons a
    /// request the transport refuses for good was kept for nobody, so its invocation ends beside the
    /// row, once. One that waits out its backoff ends when it comes, and where they act for nobody the
    /// request waits for its deadline as it did. Red if the document hears the row alone: it waits for
    /// an answer that cannot come.
    #[test]
    fn a_request_the_transport_refuses_for_good_ends_where_persons_are_served() {
        for (persons, retryable, ended) in [(true, false, 1), (true, true, 0), (false, false, 0)] {
            let mut router = open_router(Some(RetryPolicy {
                max_retries: 3,
                initial_backoff_ms: 100,
                backoff_multiplier: 1.0,
                max_backoff_ms: 100,
                jitter_pct: 0,
            }));
            let target = if persons {
                router.open_to_persons("phone").unwrap();
                "mesh://phone/a1;for=nobody"
            } else {
                "mesh://phone/a1"
            };
            let mut cloud = Endpoint::new(router, Recorder::default(), Fixed::default());
            cloud.transport.failures.push_back(failure(retryable));
            let mut params = std::collections::HashMap::new();
            params.insert(
                crate::rpc::MESH_EVENT_PARAM.to_string(),
                vec!["service.request.force".to_string()],
            );
            let started = cloud.invoke(&HostInvokeRequest {
                processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
                invoke_id: "ask".to_string(),
                src: target.to_string(),
                params,
                token: 1,
                ..HostInvokeRequest::default()
            });
            assert!(started.refusal.is_none(), "{started:?}");
            let calls = cloud.take_calls();
            let ends = calls
                .iter()
                .filter(|call| {
                    matches!(call, EngineCall::EndInvoke { invoke_id, token: 1, failed: true, data, .. }
                        if invoke_id == "ask" && data.contains("reset"))
                })
                .count();
            assert_eq!(ends, ended, "{persons} {retryable}: {calls:?}");
            let rows = usize::from(!retryable);
            assert_eq!(calls.len(), ended + rows, "{calls:?}");
        }
    }

    /// A transmission that waits out its backoff ends when the member it was for does, told with the
    /// attempts made of it and the binding it was for, and is not made at its backoff to whoever is
    /// bound there by then. Red if `remove_peer` lets the retries go in silence: the document takes the
    /// reminder for sent.
    #[test]
    fn a_transmission_waiting_out_its_backoff_is_told_when_its_member_ends() {
        let mut cloud = open_cloud(Some(RetryPolicy {
            max_retries: 3,
            initial_backoff_ms: 100,
            backoff_multiplier: 1.0,
            max_backoff_ms: 100,
            jitter_pct: 0,
        }));
        cloud.stand("phone/a1", standing(7));
        cloud.transport.failures.push_back(failure(true));
        cloud.send(&to_a1("remind"));
        assert!(raised(&mut cloud).is_empty(), "it waits out its backoff");

        cloud.end_member("phone/a1", 7);
        let events = raised(&mut cloud);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        let data = &event.metadata.data;
        for said in [
            r#""reason":"deliveryExhausted""#,
            r#""attempts":1"#,
            r#""transport":"https""#,
            r#""target":"phone/a1""#,
            UNBOUND,
        ] {
            assert!(data.contains(said), "{said}: {data}");
        }
        cloud.stand("phone/a1", standing(9));
        cloud.environment.now = 100;
        cloud.tick();
        assert!(cloud.transport.sent.is_empty(), "sent to the next");
    }

    /// The rows of what a peer held when it was unbound name its binding, a declared peer's as an
    /// instance's. Red if they are raised once the router holds the peer no longer.
    #[test]
    fn the_rows_of_a_peer_that_left_name_its_binding() {
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.router.peer_interrupted("hmi").unwrap();
        ecu.send(&send("go", "s-1"));
        assert!(raised(&mut ecu).is_empty(), "it waits for the link");
        ecu.remove_peer("hmi");
        let events = raised(&mut ecu);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        let data = &event.metadata.data;
        for said in [r#""reason":"sendFailed""#, r#""transport":"wss""#, UNBOUND] {
            assert!(data.contains(said), "{said}: {data}");
        }
        assert!(!ecu.has_peer("hmi"));
    }

    /// docs/adr/0113, D4: the end of an incarnation unbinds the instance that stood under it, and
    /// lets go of nothing of one that confirmed a later incarnation before it was told. Red if
    /// `end_member` unbinds whoever the instance is by then.
    #[test]
    fn the_end_of_an_incarnation_unbinds_no_later_one() {
        let mut cloud = open_cloud(None);
        cloud.send(&to_a1("go"));
        cloud.stand("phone/a1", standing(9));
        cloud.end_member("phone/a1", 7);
        assert!(cloud.router.has_peer("phone/a1"));
        cloud.end_member("phone/a1", 9);
        assert!(!cloud.router.has_peer("phone/a1"));
    }

    /// docs/adr/0085, section 3.4: the answer to a vector is handed to the
    /// transport for the one member it answers, and a lost one is neither
    /// sent again nor raised, since that member's next vector asks again. Red
    /// if the endpoint hands it to `transmit` (it is then sent the group's
    /// way), or retries it under the binding's policy.
    #[test]
    fn an_answer_to_a_vector_goes_to_its_member_and_a_lost_one_is_not_sent_again() {
        let policy = RetryPolicy {
            max_retries: 2,
            initial_backoff_ms: 100,
            backoff_multiplier: 2.0,
            max_backoff_ms: 1000,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        let answer = |byte: u8| Effect::TransmitTo {
            peer: "hmi".to_string(),
            member: "laptop".to_string(),
            bytes: vec![byte],
        };
        ecu.transport.failures.push_back(failure(true));
        ecu.apply(Ok(vec![answer(1)]));
        ecu.apply(Ok(vec![answer(2)]));
        assert_eq!(
            ecu.transport.sent_to,
            [("hmi".to_string(), "laptop".to_string(), vec![2])]
        );
        assert!(
            ecu.transport.sent.is_empty(),
            "nothing went the group's way"
        );

        ecu.environment.now = 1_000;
        ecu.tick();
        assert_eq!(ecu.transport.sent_to.len(), 1, "the lost answer went again");
        assert!(ecu.transport.sent.is_empty());
        assert!(raised(&mut ecu).is_empty());
        assert!(ecu.take_host_errors().is_empty());
    }

    #[test]
    fn retries_that_run_out_are_delivery_exhausted() {
        let policy = RetryPolicy {
            max_retries: 1,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        ecu.transport
            .failures
            .extend([failure(true), failure(true)]);
        ecu.send(&send("go", "s-1"));
        ecu.environment.now = 10;
        ecu.tick();

        let events = raised(&mut ecu);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(
            events[0].metadata.data,
            r#"{"errorName":"communication","reason":"deliveryExhausted","target":"hmi","transport":"wss","transport_error":"reset","attempts":2}"#
        );
    }

    /// §mesh-16.7 row 3 for a link that queues: each envelope it hands back
    /// unsent comes with the attempts the endpoint gave it, and the endpoint
    /// counts the failure on from them, so a send the link hands back every
    /// time is given up after the policy's last retry, three attempts made,
    /// and is not sent again. Red if a hand-back is counted as the envelope's
    /// first failure: the send then goes again at the first backoff forever.
    #[test]
    fn a_send_the_link_hands_back_every_time_runs_out_of_retries() {
        use crate::link::{deliver, LinkEvent};

        let policy = RetryPolicy {
            max_retries: 2,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        ecu.send(&send("go", "s-1"));
        for attempt in 0..3_u32 {
            let (_, bytes) = ecu.transport.sent.pop().expect("a transmission");
            let attempts = ecu.transport.attempts.pop().expect("its attempts");
            assert_eq!(attempts.made(), attempt, "the attempts made before it");
            deliver(
                &mut ecu,
                LinkEvent::Unsent("hmi".to_string(), bytes, attempts),
            );
            ecu.environment.now += 10;
            ecu.tick();
        }
        let events = raised(&mut ecu);
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(
            events[0]
                .metadata
                .data
                .contains(r#""reason":"deliveryExhausted""#)
                && events[0].metadata.data.contains(r#""attempts":3"#),
            "{}",
            events[0].metadata.data
        );
        assert!(ecu.transport.sent.is_empty(), "not sent again");
        assert!(ecu.is_quiet());
    }

    #[test]
    fn a_terminal_failure_is_not_retried() {
        let policy = RetryPolicy {
            max_retries: 5,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        ecu.transport.failures.push_back(failure(false));
        ecu.send(&send("go", "s-1"));
        let events = raised(&mut ecu);
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].metadata.data.contains(r#""attempts":1"#));
        ecu.environment.now = 1000;
        ecu.tick();
        assert!(ecu.transport.sent.is_empty());
    }

    /// A transport whose own queue for the peer is full (the HTTPS binding's mailbox) drops the
    /// envelope as `backpressureDrop`, row 9, with the depth it found: not `sendFailed`, and not
    /// retried, even under a policy that would retry any other failure.
    #[test]
    fn a_full_transport_queue_is_backpressure_drop_and_never_retried() {
        let policy = RetryPolicy {
            max_retries: 5,
            initial_backoff_ms: 10,
            backoff_multiplier: 1.0,
            max_backoff_ms: 10,
            jitter_pct: 0,
        };
        let mut ecu = endpoint("ecu", "hmi", Some(policy));
        ecu.transport.failures.push_back(TransportFailure {
            retryable: true,
            message: Some("the mailbox is full".to_string()),
            queue_full: Some(3),
        });
        ecu.send(&send("go", "s-1"));
        let events = raised(&mut ecu);
        let [event] = events.as_slice() else {
            panic!("expected one row, got {events:?}");
        };
        assert_eq!(
            event.metadata.data,
            r#"{"errorName":"communication","reason":"backpressureDrop","target":"hmi","transport":"wss","queue_depth":3}"#
        );
        assert_eq!(
            ecu.next_retry_due_ms(),
            None,
            "nothing waits to be sent again"
        );
        ecu.environment.now = 1000;
        ecu.tick();
        assert!(ecu.transport.sent.is_empty());
    }

    #[test]
    fn what_only_the_host_can_act_on_never_reaches_the_document() {
        let mut ecu = endpoint("ecu", "hmi", None);
        ecu.receive("stranger", vec![0xFF]);
        assert!(raised(&mut ecu).is_empty());
        assert_eq!(
            ecu.take_host_errors(),
            vec![RouterError::UnknownPeer("stranger".to_string())]
        );
    }

    /// `cloud`, checkpointing, whose instances of `phone` send to it with durable receipt
    /// (docs/adr/0113, D5): the binding a server whose document reads a person is held to.
    fn durable_cloud() -> Endpoint<Recorder, Fixed> {
        let mut router = open_router(None);
        router.enable_checkpoints();
        router.receive_durably("phone").unwrap();
        Endpoint::new(router, Recorder::default(), Fixed::default())
    }

    /// `ping`, which the instance `a1` of `phone` numbered `number` in its incarnation.
    fn ping_of_a1(number: u8) -> Vec<u8> {
        use crate::generated::envelope::Envelope;
        use crate::generated::pattern_kind::PatternKind;
        use crate::generated::payload_codec::PayloadCodec;
        use crate::router::within;
        Envelope {
            id: (&[0x40 + number; 16]).into(),
            source: within("phone").unwrap(),
            instance: Some(within("a1").unwrap()),
            event_type: within("ping").unwrap(),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::None,
            sequence_no: Some(u64::from(number)),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    fn alice() -> Principal {
        Principal {
            issuer: "https://id.example".to_string(),
            subject: "alice".to_string(),
            proved_ms: 1_000,
            method: "test".to_string(),
            instance: "a1".to_string(),
        }
    }

    /// docs/adr/0116, D1 and D3: an event an instance
    /// sent while its incarnation acts for a person carries the person the edge read from the
    /// store, and one it sent under an incarnation that acts for nobody carries none. Red if
    /// `receive_member_for` does not stamp the events the envelope raised, or if `Told::call`
    /// drops the person on the way to the engine.
    #[test]
    fn an_instances_event_carries_the_person_its_incarnation_acts_for() {
        let mut cloud = durable_cloud();
        let standing = Standing {
            incarnation: 7,
            mark: 1,
            behind: None,
        };
        cloud
            .receive_member_for("phone/a1", 7, standing, Some(alice()), ping_of_a1(1))
            .expect("an incarnation that stands is taken in");
        cloud
            .receive_member("phone/a1", 7, standing, ping_of_a1(2))
            .expect("an incarnation that stands is taken in");
        let events = raised(&mut cloud);
        let people: Vec<(&str, Option<&Principal>)> = events
            .iter()
            .map(|event| (event.name.as_str(), event.principal.as_deref()))
            .collect();
        assert_eq!(
            people,
            [("ping", Some(&alice())), ("ping", None)],
            "{:?}",
            cloud.take_host_errors()
        );
    }

    /// docs/adr/0116, D6: a checkpoint holds no person, so an endpoint that holds an event said
    /// for one and not yet applied refuses to seal, and seals the same number once the host has
    /// taken it. Red if `seal` writes the event without its person, which a restore would then
    /// run as nobody's.
    #[test]
    fn an_endpoint_that_holds_an_event_of_a_person_seals_only_once_it_is_applied() {
        let mut cloud = durable_cloud();
        let standing = Standing {
            incarnation: 7,
            mark: 1,
            behind: None,
        };
        cloud
            .receive_member_for("phone/a1", 7, standing, Some(alice()), ping_of_a1(1))
            .expect("an incarnation that stands is taken in");
        assert!(
            matches!(cloud.seal(1), Err(CheckpointError::Person(_))),
            "an unapplied event of a person is not sealed"
        );
        assert_eq!(raised(&mut cloud).len(), 1);
        assert!(
            cloud.seal(1).is_ok(),
            "the same number seals once it is taken"
        );
    }
}
