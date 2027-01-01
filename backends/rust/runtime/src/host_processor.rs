// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Host-supplied Event I/O Processors — the payload types a host
//! registers a handler for.
//!
//! §scxml-6.2.5 makes a `<send>` `type` an extensible identifier, so the
//! set of Event I/O Processors is open by design. SCE implements two of
//! them; anything else was refused with `error.execution` and there was
//! no way for a platform to widen the set — a consumer could name a
//! processor and be refused, but could not name one and be served.
//!
//! A host declares the types it serves at build time (so codegen emits a
//! dispatch instead of a refusal) and registers a handler for each at
//! run time. The two halves must agree: a type dispatched with nothing
//! registered raises `error.execution` exactly as an undeclared one
//! would, because from the document's point of view nothing performed
//! the act either way.
//!
//! Shaped after `crate::http` (the `http-send` feature), which is the same
//! idea fixed to one type: a request struct carrying what `<send>` said, and
//! an optional response the engine turns back into an event. The difference
//! is the key — this one is looked up by the `type` string.
//!
//! Gated to `!no_std` for the reason the HTTP hook is: the registry is a
//! heap-allocated map of boxed closures, and a `no_std` build has no
//! allocator to hold it.

#![cfg(feature = "std")]

use std::collections::HashMap;

/// What a `<send>` addressed to a host-served processor said.
///
/// Every field is what the document wrote, not an interpretation of it:
/// a handler that wants to reject a malformed request needs to see the
/// same thing the author typed.
#[derive(Debug, Clone, Default)]
pub struct HostSendRequest {
    /// The `type` this send named. Present even though the handler was
    /// looked up by it, because one handler may be registered for
    /// several types and would otherwise have to be told which it is by
    /// a closure capture per registration.
    pub processor_type: String,
    /// `<send event="...">`, or the value `eventexpr` evaluated to.
    pub event_name: String,
    /// `<send target="...">`, empty when the document named none.
    /// §scxml-6.2 leaves the meaning of a target to the processor, so
    /// SCE passes it through without interpreting it.
    pub target: String,
    /// Inline `<content>`, empty when the document carried none.
    pub content: String,
    /// `<param>` values, keyed by name. A repeated name keeps every
    /// value in document order rather than the last one winning —
    /// §scxml-6.2 permits repetition and dropping it would lose data the
    /// author wrote.
    pub params: HashMap<String, Vec<String>>,
    /// The send's id (§scxml-6.2.4), auto-generated when the document
    /// declared none. A handler correlating a reply, or honouring a
    /// `<cancel>`, needs it.
    pub send_id: String,
    /// The event's data exactly as a local delivery of this send would carry
    /// it in `_event.data` (§scxml-5.10): the namelist and `<param>` pairs as
    /// JSON, or the `<content>`, or empty. Computed once by the generated
    /// send site, so a host that forwards the event — the Mesh router puts it
    /// in an envelope — forwards the engine's serialisation rather than a
    /// second one made from `params` that could differ from it.
    pub event_data: String,
    /// `_event.invokeid` of the event being processed when the `<send>`
    /// executed, empty when it had none. A send made while handling an
    /// event carries its invokeid back out, as a W3C child's send to its
    /// parent does (§scxml-6.4.1); a Mesh router matches the reply a document
    /// sends to the request it received by nothing else (SCE_MESH.md
    /// §mesh-10.7). Taken when the send executes, so a delayed one carries
    /// the invokeid current then, not when it fires.
    pub invoke_id: String,
    /// The message as the value the generated code holds, for a processor
    /// whose messages are values and never encodings: the test profile's
    /// test-port processor, whose send carries its specific template's value,
    /// a record of the type the event schema's unit declares
    /// (docs/SCE_TEST_PROFILE.md §12.3; docs/adr/0091, C2). None for every
    /// other send, whose data is `event_data`.
    ///
    /// Shared rather than boxed so that the request stays `Clone`; a value is
    /// never changed once sent. A saved state does not carry it: a test-port
    /// send has no delay (the test profile's P6), so none is pending when a
    /// machine is saved.
    pub value: Option<crate::test::MessageValue>,
}

/// One event a host-served act produced.
///
/// The engine raises each on the external queue, which is where a reply
/// from outside the machine belongs (§scxml-C-1).
///
/// A handler answers with a LIST of these, in the order the document
/// should see them — see `HostSendHandler`. Empty is "performed,
/// nothing to report", which is the common case for a fire-and-forget
/// act and for real work that will answer later through the host's own
/// loop.
///
/// Named without a link because this type is `pub` and that one is
/// `pub(crate)`: an intra-doc link from public documentation to a
/// private item is what `rustdoc-links` refuses.
#[derive(Debug, Clone, Default)]
pub struct HostSendResponse {
    /// Event to raise. An unknown name is dropped, matching what the
    /// engine does with any event the generated machine does not
    /// declare.
    pub event_name: String,
    /// `_event.data` for the raised event (§scxml-5.10.1).
    pub event_data: String,
    /// `_event.origin` and `_event.origintype` of the reply, in the host's
    /// own terms (docs/adr/0090, section 2): the host processor's type and
    /// the address a `<send>` of that type reaches the party at. `None` when
    /// the reply names no party, and then both fields read empty; the engine
    /// never fills in the SCXML processor's type for a host.
    pub origin: Option<crate::EventOrigin>,
}

/// A registered handler and the type it answers for.
///
/// Answers with the events the act produced, IN ORDER. A list rather
/// than a single reply, for one reason: an act can produce two
/// observations the document must see in a particular order, and every
/// other way of expressing that costs portability or hides state.
///
/// `examples/ai_loop/` is the case. Its `priming` state leaves on
/// `prompt.sent` — "the session has been told what it is here for" — and
/// only then is the machine somewhere a turn result means anything; its
/// own comment says reporting the turn first leaves the run sitting in
/// `priming` forever. So prompting a fresh session produces exactly two
/// events with exactly one correct order.
///
/// The two alternatives were measured and rejected:
///
/// * Let the handler re-enter the engine and raise the extra events. A
///   C++ handler can, because it is called through a `std::function`
///   while only the queue is being mutated; this one cannot, because
///   [`HostProcessorRegistry::handler_for`] hands out a `&mut` borrowed
///   from the engine. A host written against the C++ freedom would not
///   port — the single-engine door this surface exists to remove.
/// * Return one event and have the host deliver the rest on its next
///   step. That works on both engines and puts a pending slot back in
///   the host — the hidden host-side state that moving an act into the
///   document is supposed to remove.
///
/// A list needs no re-entrancy on any backend, so the engines are
/// equivalent by construction rather than by agreement, and the order is
/// the one the host wrote down.
pub(crate) type HostSendHandler =
    Box<dyn FnMut(HostSendRequest) -> Vec<HostSendResponse> + Send + 'static>;

/// One schema of a machine's table of answer schemas (docs/adr/0087, section
/// 4.1, item 2): the schemas its invokes of `sce-host-model-generate` name with
/// `sce:answer`, which a generated machine declares as `ANSWER_SCHEMAS`. A host
/// resolves the `answer_schema` of a request through it, with no file and no
/// second copy of a grammar, and hands its provider the form it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerSchema {
    /// `urn:sce:schema:<document name>:<revision>`: what the request carries.
    pub id: &'static str,
    /// The payload as a JSON Schema (2020-12), every bound as the build
    /// resolved it.
    pub json_schema: &'static str,
    /// The payload as a GBNF grammar, every text's bound counted in bytes.
    pub gbnf: &'static str,
}

/// The reserved `<param>` a host-run `<invoke>` names its deadline with, in
/// milliseconds. The engine reads it and does not hand it to the host: past
/// the deadline, an invocation still running is cancelled and the document
/// receives `error.invoke.<id>` instead of its completion. A neutral name
/// rather than `sce:mesh-rpc`'s `_mesh_deadline_ms`, so the two invoke types
/// converge on one spelling.
pub const HOST_INVOKE_DEADLINE_PARAM: &str = "_sce_deadline_ms";

/// Read the text of a [`HOST_INVOKE_DEADLINE_PARAM`] value as milliseconds.
///
/// One or more ASCII digits, optionally followed by `.` and one or more `0` —
/// a `<param expr>` reaches the request as the text of its value, and a script
/// engine may render a whole number `5000.0` — within a signed 64-bit count.
/// Anything else is `None`: no sign, no whitespace, no exponent, no digit
/// separator.
///
/// Spelled out rather than left to a number parser because every runtime
/// implements it and the languages' parsers disagree (Go reads hex floats,
/// Python reads `1_000`); the table they are all held to is
/// `sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`.
pub fn parse_host_invoke_deadline_ms(written: &str) -> Option<u64> {
    let (whole, fraction) = match written.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (written, None),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if let Some(fraction) = fraction {
        if fraction.is_empty() || !fraction.bytes().all(|b| b == b'0') {
            return None;
        }
    }
    // All ASCII digits, so the only way this fails is a value past i64::MAX.
    whole.parse::<i64>().ok().map(|ms| ms as u64)
}

/// The prefix SCE keeps for the Event I/O Processors and invoke types it
/// defines itself: [`MESH_PROCESSOR_TYPE`], `sce:mesh-rpc` and
/// [`REVOCATION_PROCESSOR_TYPE`] among them.
///
/// §scxml-6.2.5 leaves the processor set open to the platform, and SCE shares
/// that namespace with its host. A host registering a handler under `sce:`
/// would not add a processor but replace one of SCE's, with nothing on the
/// wire saying so — so registration refuses it, as the build refuses the same
/// declaration (`cli/reserved-host-type`).
pub const RESERVED_TYPE_PREFIX: &str = "sce:";

/// The `<send type>` a Mesh send is lowered to on every backend whose Mesh
/// router the host registers — see `EngineState::register_mesh_router`.
pub const MESH_PROCESSOR_TYPE: &str = "sce:mesh";

/// The `<send type>` by which a machine says that a person stands no more
/// (docs/adr/0238, step 8) — see `EngineState::register_revocation_processor`.
pub const REVOCATION_PROCESSOR_TYPE: &str = "sce:revocation";

/// The person a `<send type="sce:revocation">` says stands no more: an issuer and
/// a subject, which together are one person (docs/adr/0116, D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokedPerson {
    /// Who the subject is known to.
    pub issuer: String,
    /// Who the person is there.
    pub subject: String,
}

impl RevokedPerson {
    /// The person `request` names, or `None` where it does not name one issuer and
    /// one subject, which the build writes no send that does not.
    pub(crate) fn named_by(request: &HostSendRequest) -> Option<Self> {
        let given = |field: &str| match request.params.get(field).map(Vec::as_slice) {
            Some([text]) => Some(text.clone()),
            _ => None,
        };
        Some(Self {
            issuer: given("issuer")?,
            subject: given("subject")?,
        })
    }
}

/// The `<invoke type>` a call of a seam is: run where it starts for an
/// operation that does not wait (docs/adr/0170, the amendment of order step
/// 6), and a host-run invocation the engine serves for an operation that does
/// (docs/adr/0243, D1; `crate::seam_call`).
pub const SEAM_INVOKE_TYPE: &str = "sce:seam";

/// The event a machine receives when a call it made of a seam broke a clause
/// of the operation's contract the call checks (docs/adr/0170, the amendment of
/// order step 6, item 5).
pub const SEAM_CONTRACT_EVENT: &str = "error.seam.contract";

/// The event a machine receives when a call it made of a seam returned later
/// than the operation's `<sce:returns within>` (docs/adr/0170, the amendment of
/// order step 6, item 5).
pub const SEAM_TIMEOUT_EVENT: &str = "error.seam.timeout";

/// A breach of a seam's contract at a call a machine made (docs/adr/0170, the
/// amendment of order step 6, item 5): which event the machine receives for it,
/// and what its `_event.data` says. The generated machine builds it from the
/// fault its seam's checked caller answered, naming the seam by its document's
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamBreach<'a> {
    /// A clause of the operation `operation` that reads only its parameters
    /// and its result did not hold of the call: `clause` as the seam's
    /// document writes it, after `requires` or `ensures`.
    Contract {
        /// The name of the seam's document.
        seam: &'a str,
        /// The operation called.
        operation: &'a str,
        /// The clause that did not hold, after `requires` or `ensures`.
        clause: &'a str,
    },
    /// The operation `operation` returned `took_us` microseconds after it was
    /// called, later than the `within_us` its contract allows.
    Timeout {
        /// The name of the seam's document.
        seam: &'a str,
        /// The operation called.
        operation: &'a str,
        /// The microseconds the operation's `<sce:returns within>` allows.
        within_us: u64,
        /// The microseconds the call took, by the deployment's clock.
        took_us: u64,
    },
}

impl SeamBreach<'_> {
    /// The event the breach raises: [`SEAM_CONTRACT_EVENT`] or
    /// [`SEAM_TIMEOUT_EVENT`].
    pub fn event_name(&self) -> &'static str {
        match self {
            Self::Contract { .. } => SEAM_CONTRACT_EVENT,
            Self::Timeout { .. } => SEAM_TIMEOUT_EVENT,
        }
    }

    /// The breach's `_event.data`, a JSON object: `{"seam", "operation",
    /// "clause"}` for a broken clause, `{"seam", "operation", "within_us",
    /// "took_us"}` for a late return.
    pub fn data(&self) -> String {
        match self {
            Self::Contract {
                seam,
                operation,
                clause,
            } => format!(
                "{{\"seam\":{},\"operation\":{},\"clause\":{}}}",
                crate::json::quote(seam),
                crate::json::quote(operation),
                crate::json::quote(clause)
            ),
            Self::Timeout {
                seam,
                operation,
                within_us,
                took_us,
            } => format!(
                "{{\"seam\":{},\"operation\":{},\"within_us\":{within_us},\"took_us\":{took_us}}}",
                crate::json::quote(seam),
                crate::json::quote(operation)
            ),
        }
    }

    /// Make `raised`, the event [`Self::event_name`] names, the breach of a
    /// call an action made: the processor's own error, as every `error.*` it
    /// raises is, with [`Self::data`] as its `_event.data`. The generated
    /// machine fills the event it raises on its internal queue with it.
    pub fn fill<E, P>(&self, raised: &mut crate::EventWithMetadata<E, P>) {
        raised.metadata.event_type = crate::EventType::Platform;
        raised.metadata.data = crate::sce_string_from_str(&self.data());
    }
}

/// The `<invoke type>` a Mesh request/reply is: SCE_MESH.md §mesh-9.5's
/// `sce:mesh-rpc`, run by the host's Mesh router like any host-run invoke —
/// see `EngineState::register_mesh_rpc_invoker`.
pub const MESH_RPC_INVOKE_TYPE: &str = "sce:mesh-rpc";

/// `_event.origin` of a Mesh-delivered event is this scheme and the sending
/// machine's name (SCE_MESH.md §mesh-10.7) — the C++ core's
/// `kMeshOriginScheme` — or the sending instance's `<machine>/<instance>`
/// (docs/adr/0113, D2). Kept with the predicate that reads it back as a peer
/// (`helpers::send::mesh_peer`), which a build without `std` has too.
pub use crate::helpers::send::MESH_ORIGIN_SCHEME;

/// The `_event` of an event that arrived over Mesh from `source`, as
/// SCE_MESH.md §mesh-10.7 tabulates it: external, origin `mesh://<source>`,
/// the SCXML processor as origin type (every envelope is SCE's own, so the
/// traffic is inter-SCXML by construction), and the send id the envelope
/// carried. The Mesh transport writes the pair where it builds the event
/// (docs/adr/0090, section 2); the event has no sender, since no session of
/// this tree sent it.
///
/// The one place it is built: a host core's endpoint builds what it hands a
/// top-level machine with it, and what it hands a child session (SCE_MESH.md
/// §mesh-21.4, Child Sessions in Mesh), so a child cannot tell a peer's event
/// from the one its parent would have been given.
pub fn mesh_event_metadata(data: String, source: &str, send_id: String) -> crate::EventMetadata {
    crate::EventMetadata {
        data,
        event_type: crate::EventType::External,
        send_id,
        origin: Some(crate::EventOrigin::new(
            crate::helpers::scxml_constants::SCXML_EVENT_PROCESSOR_TYPE,
            format!("{MESH_ORIGIN_SCHEME}{source}"),
        )),
        ..crate::EventMetadata::default()
    }
}

/// One thing a Mesh endpoint has for the engine it serves, in the order the
/// endpoint came to know it: what [`EngineState::apply_mesh_calls`] applies.
///
/// [`EngineState::apply_mesh_calls`]: crate::EngineState::apply_mesh_calls
#[derive(Debug, Clone)]
pub enum MeshCall {
    /// Raise this event on the external queue, with the `_event` the
    /// endpoint built for it ([`mesh_event_metadata`] for a peer's event).
    Raise {
        /// The event's name.
        name: String,
        /// The `_event` the endpoint built for it.
        metadata: crate::EventMetadata,
    },
    /// End the start `token` of the Mesh request `invoke_id` — with
    /// `done.invoke`, or with `error.invoke` when `failed` — carrying `data`
    /// as `_event.data`. `source` is the machine that answered, `None` for a
    /// deadline the requester reached itself.
    EndInvoke {
        /// The id of the Mesh request's `<invoke>`.
        invoke_id: String,
        /// The start of that `<invoke>` this ends; an older start's answer is
        /// not this one's.
        token: u64,
        /// `error.invoke` rather than `done.invoke`.
        failed: bool,
        /// What `_event.data` carries.
        data: String,
        /// The machine that answered, `None` for a deadline the requester
        /// reached itself.
        source: Option<String>,
    },
}

/// The Mesh router a child session is given by its parent (SCE_MESH.md, Child
/// Sessions in Mesh; docs/adr/0043): the child's endpoint attached to that one
/// session.
///
/// What a host installs on a machine it starts, the parent installs on the
/// child it starts, before the child initializes, since an `<onentry>` of the
/// child's initial state may already send: the child's `<send type="sce:mesh">`
/// goes to [`Self::send`] and its `<invoke type="sce:mesh-rpc">` to
/// [`Self::invoke`], as [`EngineState::register_mesh_router`] and
/// [`EngineState::register_mesh_rpc_invoker`] route a machine's. What arrives for
/// the child waits here until the parent drives the child, which takes it with
/// [`Self::take_calls`] before the child's macrostep. When the session ends the
/// parent says so with [`Self::detach`], after the child has stopped.
///
/// [`EngineState::register_mesh_router`]: crate::EngineState::register_mesh_router
/// [`EngineState::register_mesh_rpc_invoker`]: crate::EngineState::register_mesh_rpc_invoker
pub trait ChildMeshRouter: Send {
    /// A `<send type="sce:mesh">` of the child. Answered as a registered
    /// router answers: the events to raise at once, usually none.
    fn send(&mut self, request: HostSendRequest) -> Vec<HostSendResponse>;

    /// An `<invoke type="sce:mesh-rpc">` of the child starting or being
    /// cancelled, answered as a registered invoker answers.
    fn invoke(&mut self, event: HostInvokeEvent) -> Option<HostInvokeResponse>;

    /// What arrived for the child since it was last asked, oldest first.
    fn take_calls(&mut self) -> Vec<MeshCall>;

    /// The session this router was attached to has ended (§mesh-21.5): it
    /// reached a top-level `<final>`, or its parent left the invoking state and
    /// cancelled it. Called once, after the child has stopped, so a send the
    /// child made while it was being stopped has been handed over.
    fn detach(&mut self);

    /// The router of a child this child starts, asked as the parent's
    /// factory is asked ([`ChildMeshRouters`]). None by default: a child
    /// whose router answers none starts children with no router, whose peer
    /// sends raise `error.execution` in them.
    fn child_router(
        &mut self,
        invoke_id: &str,
        document: &str,
    ) -> Option<Box<dyn ChildMeshRouter>> {
        let _ = (invoke_id, document);
        None
    }
}

/// The factory of the routers of a machine's children (§mesh-21.3), registered
/// with [`Engine::register_child_mesh_routers`]: asked, each time an invocation
/// starts a child, with the invoke's id and the stem of the child's document
/// (empty for a child written inline), as a parent's host is asked for the
/// child's host. `None` leaves the child with no router.
///
/// [`Engine::register_child_mesh_routers`]: crate::Engine::register_child_mesh_routers
pub type ChildMeshRouters =
    Box<dyn FnMut(&str, &str) -> Option<Box<dyn ChildMeshRouter>> + Send + 'static>;

/// A child's router as the engine holds it: shared by the send handler, the
/// request handler and the factory of the child's own children it is
/// installed as, and by the engine, which takes what arrived and detaches it.
pub(crate) type SharedChildMeshRouter = std::sync::Arc<std::sync::Mutex<Box<dyn ChildMeshRouter>>>;

/// Whether a host may not register `processor_type`: it starts with
/// [`RESERVED_TYPE_PREFIX`], spelled exactly.
///
/// The runtime's copy of the rule the build applies to a declaration. Every
/// copy reads `sce-build/tests/fixtures/host_processor/reserved_type_cases.json`,
/// so a type one of them refuses is one they all refuse.
pub fn is_reserved_type(processor_type: &str) -> bool {
    processor_type.starts_with(RESERVED_TYPE_PREFIX)
}

/// Panic when a host registers under [`RESERVED_TYPE_PREFIX`], naming the
/// call and the type — the refusal both registrations share.
pub(crate) fn refuse_reserved_type(call: &str, processor_type: &str) {
    assert!(
        !is_reserved_type(processor_type),
        "{call}({processor_type:?}): the `{RESERVED_TYPE_PREFIX}` prefix is reserved for the \
         processors SCE defines itself; register a Mesh router with register_mesh_router and \
         register_mesh_rpc_invoker, and give a host type another prefix, such as `x-`"
    );
}

/// An `<invoke>` the host runs, at the point the state was entered.
///
/// §scxml-6.4.1 leaves the invokable set to the platform in the same
/// words §scxml-6.2.5 uses for `<send>`, so a host may implement its own
/// `type` here too — but an invoke is not a send. It has a lifetime: it
/// starts when the state is entered, it is cancelled if the state exits,
/// and the document may be waiting on `done.invoke.<id>`. That is why
/// the handler receives a [`HostInvokeEvent`] rather than a bare request.
#[derive(Debug, Clone, Default)]
pub struct HostInvokeRequest {
    /// The `type` this `<invoke>` named.
    pub processor_type: String,
    /// The invoke's id (§scxml-6.4.1), auto-generated when the document
    /// declared none. This is the name the document waits on: a
    /// completion is `done.invoke.<invoke_id>`, so a host that finishes
    /// asynchronously must keep it.
    pub invoke_id: String,
    /// `<invoke src="...">`, empty when the document named none. SCE does
    /// not interpret it — what a src means is the invoked processor's
    /// business (§scxml-6.4.1).
    pub src: String,
    /// `<param>` values, keyed by name; a repeated name keeps every value
    /// in document order.
    pub params: std::collections::HashMap<String, Vec<String>>,
    /// The namelist and `<param>` pairs as JSON, typed as the data model
    /// holds them — the text a local `<send>` with the same pairs would carry
    /// in `_event.data` (§scxml-5.10) — or empty when there are none. Params
    /// the build marked as envelope metadata (SCE_MESH.md §mesh-9.5's
    /// `_mesh_*`) are left out. Computed once by the generated invoke site, so
    /// a host that forwards the request — the Mesh router puts it in an
    /// envelope — forwards the engine's serialisation rather than a second one
    /// made from `params`, which are text and have lost their types.
    pub event_data: String,
    /// Inline `<content>`, empty when the document carried none.
    pub content: String,
    /// Which start of this invoke this is. The engine assigns it, and a host
    /// that finishes later hands it back to `EngineState::complete_host_invoke`.
    ///
    /// The id alone cannot say it: a state that exits and is entered again
    /// starts the same `<invoke>` a second time under the same id, and a
    /// result the first run produces after it was cancelled would otherwise
    /// read as the second run's (§scxml-6.4 — once the state has exited, what
    /// the cancelled process sends is ignored). Distinct for every start of
    /// every invocation within one engine.
    pub token: u64,
    /// Which start of this `<invoke>` in its session this is, counted from 1
    /// (docs/SCE_HOST_FEATURES.md, section 1, "Identity"). The engine assigns
    /// it, and a saved state carries it with the invocation and the count of
    /// each `<invoke>`'s starts.
    ///
    /// With [`Self::session_id`] and [`Self::invoke_id`] it names the
    /// invocation across a save and a restore, which [`Self::token`] does not:
    /// a restore starts a running invocation again under the start number it
    /// had, so a host that kept what it answered under that identity answers
    /// the repeat with it (docs/adr/0107, D4). A start the document makes after
    /// the earlier one ended takes the next number.
    pub start: u64,
    /// Whether this start resumes an invocation a saved machine was running
    /// (SCE Accepted Subset §2.15, "Saving and restoring") and not one the
    /// document just began.
    ///
    /// The process that ran it is gone with the process that saved it, so the
    /// engine starts it again from the request it saved: the same id, the same
    /// parameters, the same [`Self::start`], a new `token`, and the deadline it
    /// had left. A host with no memory of the invocation takes it as any other
    /// start, which is the right reading; one that kept its own record of the
    /// work under the invocation's identity may answer with it instead of
    /// beginning again. Always `false` for an invocation the document starts.
    pub restarted: bool,
    /// The session that started the invocation (`_sessionid`; docs/adr/0045):
    /// the root the host built, or a child session of it, `<parent>.<invokeid>`.
    /// The engine fills it as it starts the invocation.
    ///
    /// The invokers a host registers serve the whole tree of sessions, as the
    /// processor's set of invocable types is the processor's and not one
    /// session's (§scxml-6.4.1). A host that means to serve a type for part of
    /// the tree only refuses the others by this id
    /// ([`HostInvokeResponse::refusal`]); there is no second registration. It
    /// is also the id a host hands back with the token to end the invocation
    /// ([`Engine::complete_host_invoke_in`]), which reaches the session that
    /// started it wherever it stands in the tree.
    ///
    /// [`Engine::complete_host_invoke_in`]: crate::Engine::complete_host_invoke_in
    pub session_id: String,
    /// The incarnation of the root of [`Self::session_id`]'s tree (ADR 0150,
    /// D6; docs/SCE_HOST_FEATURES.md, section 1, "Identity"): with the session's
    /// id, the invoke's id and [`Self::start`] it names the invocation over
    /// time, so a session made again under the id it had (a new process, the
    /// same id) is not answered with what its earlier life was given. A restore
    /// keeps it. `None` for a session restored from a saved state that held
    /// none (format 4 and before), whose identity is the one it had then. The
    /// engine fills it as it starts the invocation.
    pub incarnation: Option<crate::helpers::session_id::Incarnation>,
    /// The milliseconds the invocation's deadline had left when this start was
    /// made: the `_sce_deadline_ms` the document gave, for a start the document
    /// made, and what was left of it, for a start a restore made again. `None`
    /// when the document gave none. The engine took the param out of
    /// [`Self::params`] and ends the invocation when the deadline passes; a host
    /// reads this to bound a wait of its own within it, as one that waits
    /// between the attempts of a request does (docs/adr/0150, D6). The engine
    /// fills it as it starts the invocation.
    pub deadline_ms: Option<u64>,
    /// The entry of a followed journal a call of a seam is made for
    /// (`sce:for`, docs/adr/0243, D6), which names the call in place of the
    /// invocation; `None` for a call made for none and for an invocation of any
    /// other type. The engine fills it as it starts the invocation, and a saved
    /// state does not hold it: the entry the session took last cannot move while
    /// the call runs, so a restore that starts the call again names it by the
    /// same one.
    pub carried: Option<Box<crate::seam_call::CarriedEntry>>,
    /// What the host may ask of the blobs of [`Self::session_id`] (docs/adr/0150,
    /// D2; docs/adr/0153, D3); `None` where the host of its tree opened no door
    /// ([`Engine::open_blob_door`](crate::Engine::open_blob_door)), and for a machine
    /// that holds no blob. With it, a reference of [`Self::params`] and of
    /// [`Self::event_data`] is in transit: its handle is empty, and its size and
    /// digest are those of a blob the session holds. A host completes the
    /// invocation with a reference in transit likewise, to a blob it holds for the
    /// session until the write that keeps the session past the invocation. Without
    /// it a reference is the document's text, and proves nothing. The engine fills
    /// it as it starts the invocation.
    pub blobs: Option<crate::SessionBlobs>,
}

/// How a host ends a host-run invocation of some session of a tree
/// ([`Engine::end_host_invoke_in`]): the start it ends, and whether it
/// completed (`done.invoke`) or failed (`error.invoke`), with `data` as the
/// event's `_event.data`.
///
/// [`Engine::end_host_invoke_in`]: crate::Engine::end_host_invoke_in
#[derive(Debug, Clone, Copy)]
pub struct HostInvokeEnding<'a> {
    /// The `type` the request named.
    pub processor_type: &'a str,
    /// The invocation's id, as the request named it.
    pub invoke_id: &'a str,
    /// The token the request carried.
    pub token: u64,
    /// `true` for a completion, `false` for a failure.
    pub done: bool,
    /// `_event.data` of the event the ending raises.
    pub data: &'a str,
    /// `_event.origin` and `_event.origintype` of that event, for a host whose
    /// invocation stands for a party it can name, in the host's own terms
    /// (docs/adr/0090, section 2): its declared type and the address a
    /// `<send>` of that type reaches the party at. `None` for a host that
    /// names no party.
    pub origin: Option<&'a crate::EventOrigin>,
}

/// Why an ending a host reported for some session of a tree was refused
/// (docs/adr/0045): no session of that id runs in the tree, or that session
/// is not running that start of the invocation (it was cancelled, ended, or
/// started again since). Nothing was raised; the reason says which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInvokeEndRefusal(String);

impl HostInvokeEndRefusal {
    /// The session `session_id` is not in the tree.
    pub fn unknown_session(session_id: &str) -> Self {
        Self(format!(
            "no session '{session_id}' runs in this tree: it was never started, or it has ended"
        ))
    }

    /// The session `session_id` is not running start `ending.token` of the
    /// invocation `ending` names.
    pub fn not_running(session_id: &str, ending: &HostInvokeEnding<'_>) -> Self {
        Self(format!(
            "session '{session_id}' is not running start {} of the '{}' invocation '{}': it \
             was cancelled, has ended, or was started again since",
            ending.token, ending.processor_type, ending.invoke_id
        ))
    }

    /// Why.
    pub fn reason(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for HostInvokeEndRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HostInvokeEndRefusal {}

/// The invokers a host registered for the types it serves, shared by every
/// session of one tree (docs/adr/0045): the engine the host built makes it,
/// and a parent hands its own to each child it starts or resumes. Opaque: a
/// host registers through [`EngineState::register_invoker`], and the generated
/// parent only passes it on.
///
/// It holds too the serving of the tree's calls of seams that wait, once the
/// host gave the root its runner ([`crate::Engine::serve_seam_calls`]): each
/// session that makes such a call is served by an invoker of its own over its
/// own host, and every one hands its calls to that runner (docs/adr/0243, D1).
/// It counts the starts of those calls still running, of any session of the
/// tree ([`crate::EngineState::runs_seam_calls`]). And it holds the door the
/// references to blobs of every session of the tree pass
/// ([`crate::Engine::open_blob_door`]; docs/adr/0153, D3).
///
/// [`EngineState::register_invoker`]: crate::EngineState::register_invoker
#[derive(Clone, Default)]
pub struct TreeInvokers {
    handlers: std::sync::Arc<std::sync::Mutex<HashMap<String, HostInvokeHandler>>>,
    seam_serving: SeamServingSlot,
    seam_calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    blob_door: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<dyn crate::BlobDoor>>>,
}

/// The mark of one start of a call of a seam that waits, counted among its
/// tree's while it is held: kept beside the start it marks, so a start that
/// ends in any way, its engine dropped with it, is counted no longer.
#[derive(Debug)]
pub(crate) struct RunningSeamCall(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Drop for RunningSeamCall {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

/// Where a tree keeps the serving of its calls of seams that wait: empty until
/// the host gives the root a runner.
type SeamServingSlot =
    std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<crate::seam_call::SeamServing>>>>;

impl TreeInvokers {
    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<String, HostInvokeHandler>> {
        // A handler that panicked left the map as it was; the registrations
        // in it are still the host's.
        self.handlers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Serve the tree's calls of seams that wait with `serving`, in place of
    /// any serving before it.
    pub(crate) fn serve_seam_calls(&self, serving: crate::seam_call::SeamServing) {
        *self
            .seam_serving
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(std::sync::Arc::new(serving));
    }

    /// The serving of the tree's calls of seams that wait, `None` before the
    /// host gave the root a runner.
    pub(crate) fn seam_serving(&self) -> Option<std::sync::Arc<crate::seam_call::SeamServing>> {
        self.seam_serving
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Open `door` to the references of every session of the tree; the first one
    /// given stays.
    pub(crate) fn open_blob_door(&self, door: std::sync::Arc<dyn crate::BlobDoor>) {
        let _ = self.blob_door.set(door);
    }

    /// The door the tree's references pass, `None` where its host opened none.
    pub(crate) fn blob_door(&self) -> Option<&std::sync::Arc<dyn crate::BlobDoor>> {
        self.blob_door.get()
    }

    /// Count one more start of a call of a seam that waits, until its mark is
    /// dropped.
    fn seam_call_started(&self) -> RunningSeamCall {
        self.seam_calls
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        RunningSeamCall(std::sync::Arc::clone(&self.seam_calls))
    }

    /// How many starts of calls of seams that wait run, of every session of
    /// the tree.
    pub(crate) fn running_seam_calls(&self) -> usize {
        self.seam_calls.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// An `<invoke>` the host was running, at the point its state exited.
#[derive(Debug, Clone, Default)]
pub struct HostInvokeCancel {
    /// The `type` the `<invoke>` named.
    pub processor_type: String,
    /// The invoke being cancelled — the same id its
    /// [`HostInvokeEvent::Start`] carried.
    pub invoke_id: String,
    /// The token its [`HostInvokeEvent::Start`] carried, so a host running
    /// more than one start of the same id stops the right one.
    pub token: u64,
}

/// One turn of a host-run invoke's lifecycle.
///
/// Both arms go to one registered handler rather than to two separately
/// registered callbacks, because a host that can start an invocation and
/// cannot stop it is not a working invoker — and two registrations make
/// that state reachable. One handler means the pair is registered
/// together or not at all.
#[derive(Debug, Clone)]
pub enum HostInvokeEvent {
    /// §scxml-6.4: the state was entered and the macrostep has settled.
    /// Begin the invoked process. In a box: a request is several times a
    /// cancel, and the event is handed on by value.
    Start(Box<HostInvokeRequest>),
    /// §scxml-6.4: the state exited. Stop it.
    ///
    /// Delivered only for an invocation that is still running: one that
    /// never started (its state exited before the macrostep ended) has
    /// nothing to tear down, and one that already completed has nothing left
    /// to stop — `done.invoke` said the process is over.
    Cancel(HostInvokeCancel),
}

/// A host invoker's answer to [`HostInvokeEvent::Start`].
///
/// Read only for `Start`; a response to a `Cancel` is ignored, because
/// there is nothing left for it to mean.
#[derive(Debug, Clone, Default)]
pub struct HostInvokeResponse {
    /// Payload for an immediate `done.invoke.<invoke_id>`, for an
    /// invocation that completed before returning.
    ///
    /// `None` is the ordinary case: the work outlives the call, and the
    /// host reports it through `EngineState::complete_host_invoke` with the
    /// request's token when it finishes. SCE does not synthesise a completion
    /// the host did not report — an invoked process that never terminates
    /// never fires `done.invoke`, which is what §scxml-6.4 says.
    pub done_data: Option<String>,
    /// The host could not start the invocation at all: `_event.data` for the
    /// `error.execution` the engine raises instead (§scxml-6.4.1 — an
    /// invocation that cannot be started is an error of the element, not an
    /// `error.invoke` of a process that ran). Text, or JSON when the host
    /// reports a structured reason, as a Mesh router does with SCE_MESH.md
    /// §mesh-10.7.1's `{"reason":"invokeSrcNotFound", …}`.
    ///
    /// A refused invocation never started: no deadline is armed, no cancel
    /// follows, and a completion reported for it later is refused. It
    /// overrides [`Self::done_data`], since nothing ran to complete.
    pub refusal: Option<String>,
}

/// A registered invoke-lifecycle handler: the event, and the person the
/// macrostep that starts the invocation acts for (docs/adr/0116, D7), `None`
/// for nobody and on a cancel. Lent for the call and not part of the request,
/// so a request holds no person and a machine whose document reads none hands
/// over a pointer that is never set.
pub(crate) type HostInvokeHandler = Box<
    dyn FnMut(HostInvokeEvent, Option<&crate::event::Principal>) -> Option<HostInvokeResponse>
        + Send
        + 'static,
>;

/// The set of processors a host has registered handlers for.
///
/// A map rather than a list of `(type, handler)` pairs because dispatch
/// happens per `<send>` execution and the lookup is on the hot path of
/// every host-served send.
#[derive(Default)]
pub(crate) struct HostProcessorRegistry {
    handlers: HashMap<String, HostSendHandler>,
    /// The invokers of the types SCE serves on a session's behalf
    /// ([`RESERVED_TYPE_PREFIX`]: a Mesh request), this session's alone: a
    /// child's are its router's, never its parent's, which would send under
    /// the parent's name (docs/adr/0043).
    invokers: HashMap<String, HostInvokeHandler>,
    /// The invokers of the host's own types, shared by the whole tree of
    /// sessions ([`TreeInvokers`]; docs/adr/0045).
    tree_invokers: TreeInvokers,
    /// `(processor_type, invoke_id)` → token for every invocation that was
    /// started and has neither completed nor been cancelled.
    ///
    /// Held here rather than left to the generated machine because "is
    /// this one still running?" is the question both the cancel path and a
    /// completion have to answer, and answering it in each backend's
    /// template would be the same bookkeeping written once per language. It
    /// also keeps the emitted exit chain to an unconditional call: the
    /// engine decides whether there is anything to cancel.
    ///
    /// One entry per key is enough: an `<invoke>` belongs to one state and a
    /// state is in the configuration at most once, so the same id is never
    /// running twice. A second start under the same id replaces the entry,
    /// and its new token is what makes the first run's late reply stale.
    ///
    /// The request each start was made with is kept beside its token: a saved
    /// machine writes it down, and a restore starts the invocation again from
    /// it rather than evaluating the element a second time. A map ordered by
    /// `(type, id)`, so the order a save lists them in is every backend's.
    started: std::collections::BTreeMap<(String, String), StartedInvoke>,
    /// The token the next start receives.
    next_token: u64,
    /// How many times each `<invoke>` has started in this session, by its id,
    /// for each started at least once: what numbers a start
    /// ([`HostInvokeRequest::start`]). Sorted by the id's bytes, the order a
    /// saved state writes them in, and each id once.
    ///
    /// A sorted vector rather than an ordered map: a session holds as many
    /// entries as its document has `<invoke>` ids, and a `BTreeMap<String,
    /// u64>` is a type of its own wherever the runtime is linked, whose drop and
    /// iteration code a consumer measured at about 2.7 KB of text, with its
    /// unwind tables, in a library that held no other map of that type
    /// (2026-11-21). The vector's search is the map's order.
    starts: Vec<(String, u64)>,
}

/// A host-run invocation that was started and has neither completed nor been
/// cancelled: the start's token and the request that made it.
#[derive(Debug)]
pub(crate) struct StartedInvoke {
    /// Which start this is ([`HostInvokeRequest::token`]).
    pub(crate) token: u64,
    /// The request the host was handed, as the engine recorded it.
    pub(crate) request: HostInvokeRequest,
    /// Whether the macrostep that started it acts for a person (docs/adr/0116,
    /// D7): a saved state holds no person, so a machine running one is saved
    /// once it ends ([`crate::saved_state::save`]), and a restart is made for
    /// nobody.
    pub(crate) for_a_person: bool,
    /// A start of a call of a seam that waits is counted among its tree's
    /// while it runs; `None` for a start of any other type.
    _seam_call: Option<RunningSeamCall>,
}

impl HostProcessorRegistry {
    /// Register `handler` for `processor_type`, replacing any handler
    /// already registered for it.
    ///
    /// Replacing rather than refusing: registration is host
    /// configuration, and a host that re-registers during setup means
    /// the later call. Refusing would make the order of two setup
    /// functions load-bearing.
    pub(crate) fn register(&mut self, processor_type: &str, handler: HostSendHandler) {
        self.handlers.insert(processor_type.to_string(), handler);
    }

    /// The handler for `processor_type`, or `None` when the host
    /// declared the type at build time and never registered one.
    pub(crate) fn handler_for(&mut self, processor_type: &str) -> Option<&mut HostSendHandler> {
        self.handlers.get_mut(processor_type)
    }

    /// Whether a handler is registered for `processor_type`.
    ///
    /// Distinct from "the handler ran and returned `None`", which is the
    /// ordinary fire-and-forget reply. Without this question a generated
    /// send site cannot tell a processor that did its work silently from
    /// one that was never wired up — and it must, because only the
    /// second is an error.
    pub(crate) fn is_registered(&self, processor_type: &str) -> bool {
        self.handlers.contains_key(processor_type)
    }

    /// Register `handler` as the invoker for `processor_type`: a type SCE
    /// serves for this session alone, a host's own type for the whole tree.
    pub(crate) fn register_invoker(&mut self, processor_type: &str, handler: HostInvokeHandler) {
        if is_reserved_type(processor_type) {
            self.invokers.insert(processor_type.to_string(), handler);
        } else {
            self.tree_invokers
                .held()
                .insert(processor_type.to_string(), handler);
        }
    }

    /// Whether an invoker is registered for `processor_type`.
    pub(crate) fn invoker_is_registered(&self, processor_type: &str) -> bool {
        if is_reserved_type(processor_type) {
            self.invokers.contains_key(processor_type)
        } else {
            self.tree_invokers.held().contains_key(processor_type)
        }
    }

    /// The invokers of the host's own types this session is served by.
    pub(crate) fn tree_invokers(&self) -> &TreeInvokers {
        &self.tree_invokers
    }

    /// Be served by `invokers`, the tree's, in place of this session's own.
    pub(crate) fn adopt_tree_invokers(&mut self, invokers: &TreeInvokers) {
        self.tree_invokers = invokers.clone();
    }

    /// Hand `event` to the invoker of `processor_type`: its answer, or `None`
    /// when none is registered.
    fn call_invoker(
        &mut self,
        processor_type: &str,
        event: HostInvokeEvent,
        acting: Option<&crate::event::Principal>,
    ) -> Option<Option<HostInvokeResponse>> {
        if is_reserved_type(processor_type) {
            let handler = self.invokers.get_mut(processor_type)?;
            Some(handler(event, acting))
        } else {
            let mut held = self.tree_invokers.held();
            let handler = held.get_mut(processor_type)?;
            Some(handler(event, acting))
        }
    }

    /// Start an invocation, recording it so the cancel path can find it.
    ///
    /// `None` when no invoker is registered — the caller turns that into
    /// the §scxml-6.4.1 `error.execution`, because an invoke nobody ran
    /// is the same fact whether the type was undeclared or the handler
    /// was never wired up.
    ///
    /// The token is assigned and recorded BEFORE the handler runs, so a
    /// handler that completes synchronously is completing an invocation the
    /// engine already knows is running. Returned beside the response for
    /// that synchronous completion to name.
    ///
    /// A start the document makes is numbered on from the count of its
    /// `<invoke>`; a restart keeps the number the saved state gave it, whose
    /// count the restore carried on, since it repeats that start rather than
    /// making another (docs/adr/0107, D4).
    ///
    /// `acting` is the person the macrostep that starts it acts for, lent to the
    /// invoker for the call (docs/adr/0116, D7); the set records only that there
    /// was one.
    pub(crate) fn start_invoke(
        &mut self,
        mut request: HostInvokeRequest,
        acting: Option<&crate::event::Principal>,
    ) -> Option<(u64, Option<HostInvokeResponse>)> {
        if !self.invoker_is_registered(&request.processor_type) {
            return None;
        }
        let token = self.issue_token();
        request.token = token;
        if !request.restarted {
            request.start = match self
                .starts
                .binary_search_by(|(id, _)| id.as_str().cmp(request.invoke_id.as_str()))
            {
                Ok(at) => {
                    let count = &mut self.starts[at].1;
                    *count = count.saturating_add(1);
                    *count
                }
                Err(at) => {
                    self.starts.insert(at, (request.invoke_id.clone(), 1));
                    1
                }
            };
        }
        let processor_type = request.processor_type.clone();
        self.started.insert(
            (request.processor_type.clone(), request.invoke_id.clone()),
            StartedInvoke {
                token,
                request: request.clone(),
                for_a_person: acting.is_some(),
                _seam_call: (processor_type == SEAM_INVOKE_TYPE)
                    .then(|| self.tree_invokers.seam_call_started()),
            },
        );
        let response = self
            .call_invoker(
                &processor_type,
                HostInvokeEvent::Start(Box::new(request)),
                acting,
            )
            .flatten();
        Some((token, response))
    }

    /// The invocations running now, ordered by `(type, id)`.
    pub(crate) fn running(&self) -> impl Iterator<Item = &StartedInvoke> {
        self.started.values()
    }

    /// A token no start of this registry has had or will have: the next one,
    /// taken. A start takes one, and so does the completion of a call of a
    /// seam, which is admitted as a host-run invocation's is
    /// (`EngineState::complete_seam_call`).
    pub(crate) fn issue_token(&mut self) -> u64 {
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        token
    }

    /// The token the next start receives.
    pub(crate) fn next_token(&self) -> u64 {
        self.next_token
    }

    /// Hand out tokens from `next` on: what a restore does so that a start it
    /// makes is never given a token an earlier run of the machine already
    /// handed to a host that may still answer with it.
    pub(crate) fn set_next_token(&mut self, next: u64) {
        self.next_token = next;
    }

    /// How many times each `<invoke>` has started in this session, by its id,
    /// ordered by the id's bytes.
    pub(crate) fn starts(&self) -> impl Iterator<Item = (&str, u64)> {
        self.starts.iter().map(|(id, count)| (id.as_str(), *count))
    }

    /// Number starts on from `starts`, the counts a saved state carried: what a
    /// restore does so that a start it makes is never given the number of one
    /// a host already saw, and a restart keeps the number it had.
    ///
    /// The counts are held sorted by id with each id once; an id given twice
    /// keeps the count given last, as collecting them into a map would.
    pub(crate) fn set_starts(&mut self, starts: impl IntoIterator<Item = (String, u64)>) {
        let mut held: Vec<(String, u64)> = Vec::new();
        for (id, count) in starts {
            match held.binary_search_by(|(held_id, _)| held_id.as_str().cmp(id.as_str())) {
                Ok(at) => held[at].1 = count,
                Err(at) => held.insert(at, (id, count)),
            }
        }
        self.starts = held;
    }

    /// Take the running invocation `(processor_type, invoke_id, token)` out of
    /// the set, reporting whether it was there.
    ///
    /// This is the one door a completion goes through: taking it is what
    /// makes the completion exactly-once, since a second completion, a
    /// cancel, or a stale token from an earlier start all find nothing.
    pub(crate) fn take_started(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
    ) -> bool {
        let key = (processor_type.to_string(), invoke_id.to_string());
        if self.started.get(&key).map(|s| s.token) != Some(token) {
            return false;
        }
        self.started.remove(&key);
        true
    }

    /// The session that started `ending.token`, where that start is running.
    pub(crate) fn started_by(&self, ending: &HostInvokeEnding<'_>) -> Option<&str> {
        let named = |started: &&StartedInvoke| {
            started.token == ending.token
                && started.request.processor_type == ending.processor_type
                && started.request.invoke_id == ending.invoke_id
        };
        let started = self.started.values().find(named)?;
        Some(&started.request.session_id)
    }

    /// End start `ending.token` of the running invocation `ending` names, as
    /// its host reported (§scxml-6.4): take it out of the set, and give the
    /// name and `_event` fields of the event the document receives, which
    /// carries the ending's origin as the host named it. `None`, and nothing
    /// taken, when that start is not running: cancelled, ended, or started
    /// again since.
    ///
    /// The part of an ending that is the same for every machine, so it is
    /// compiled once; the engine drops the start's deadline and queues the
    /// event by its own machine's names.
    pub(crate) fn end_started(
        &mut self,
        ending: HostInvokeEnding<'_>,
    ) -> Option<(String, crate::EventMetadata)> {
        let HostInvokeEnding {
            processor_type,
            invoke_id,
            token,
            done,
            data,
            origin,
        } = ending;
        if !self.take_started(processor_type, invoke_id, token) {
            return None;
        }
        // The specific `done.invoke.<id>` / `error.invoke.<id>`, which the
        // engine delivers as the document's own event of that name or as the
        // generic one its descriptor matches, as an SCXML child's completion
        // is. Looking up only the specific name lost every completion a
        // document handled generically.
        let event_name = if done {
            crate::invoke::create_done_invoke_event_name(invoke_id)
        } else if processor_type == SEAM_INVOKE_TYPE {
            // docs/adr/0243, D1: a call of a seam that waits fails only by a
            // breach of a clause the call checks, which is the seam's event.
            SEAM_CONTRACT_EVENT.to_string()
        } else {
            format!("{}{invoke_id}", crate::invoke::ERROR_INVOKE_PREFIX)
        };
        // docs/adr/0090, section 2: the pair the host named, as it named it, or
        // none; never the SCXML processor's type by default.
        let mut metadata = crate::EventMetadata::external("");
        metadata.origin = origin.cloned();
        metadata.data = crate::sce_string_from_str(data);
        // §scxml-5.10.1: the completion is an event of the invocation, so
        // `_event.invokeid` is the invocation's id, the one the event names
        // and the host was handed.
        metadata.invoke_id = crate::sce_string_from_str(invoke_id);
        metadata.host_invoke_token = Some(token);
        Some((event_name, metadata))
    }

    /// Cancel an invocation, if it is still running.
    ///
    /// Returns the token of the start that was cancelled, or `None` when no
    /// `Cancel` was delivered. One whose state exited before the macrostep
    /// settled never started, and one that already completed is over, so
    /// neither has anything to tear down. The token is what lets the engine
    /// drop that start's pending deadline.
    pub(crate) fn cancel_invoke(&mut self, processor_type: &str, invoke_id: &str) -> Option<u64> {
        let key = (processor_type.to_string(), invoke_id.to_string());
        let token = self.started.remove(&key)?.token;
        self.deliver_cancel(processor_type, invoke_id, token)
            .then_some(token)
    }

    /// End the start `(processor_type, invoke_id, token)` because its
    /// deadline passed: take it out of the set and tell the host to stop.
    ///
    /// Through the same door a completion takes, so exactly one of the two
    /// happens: a completion that arrives afterwards finds nothing, and a
    /// deadline that fires after a completion finds nothing either.
    pub(crate) fn expire_invoke(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
    ) -> bool {
        self.take_started(processor_type, invoke_id, token)
            && self.deliver_cancel(processor_type, invoke_id, token)
    }

    fn deliver_cancel(&mut self, processor_type: &str, invoke_id: &str, token: u64) -> bool {
        self.call_invoker(
            processor_type,
            HostInvokeEvent::Cancel(HostInvokeCancel {
                processor_type: processor_type.to_string(),
                invoke_id: invoke_id.to_string(),
                token,
            }),
            None,
        )
        .is_some()
    }
}

/// The type one field of a typed host-run request declares (`sce:request`,
/// SCE Accepted Subset §2.12), as the generated start site names it.
///
/// A request crosses to the host as text, like every `<param>`. What makes it
/// typed is that each value is held to its field's type where the invocation
/// starts — see [`request_field_wire`] — so the text a host reads back is
/// always one its field's type parses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestFieldType {
    /// `uint8`.
    Uint8,
    /// `uint16`.
    Uint16,
    /// `uint32`.
    Uint32,
    /// `uint64`.
    Uint64,
    /// `int8`.
    Int8,
    /// `int16`.
    Int16,
    /// `int32`.
    Int32,
    /// `int64`.
    Int64,
    /// `float32`.
    Float32,
    /// `float64`.
    Float64,
    /// `bool`.
    Bool,
    /// `string`.
    String,
    /// `bytes`, of at most this many bytes (`sce:max-size`).
    Bytes(usize),
}

/// Hold one evaluated `<param>` to the field it supplies, and spell it for
/// the request.
///
/// §scxml-6.4.1: an argument that cannot be evaluated starts nothing, and a
/// value the record's field cannot hold is such an argument — the host was
/// promised that record. The refusal is the sentence the `error.execution`
/// event carries, in the words [`crate::event_payload::PayloadFields`] uses
/// for a completion that does not fit its record, because the two are the
/// same judgement made on the two halves of one invocation.
///
/// The text returned is the value at the field's type — a whole number's
/// digits, a fraction as every untyped `<param>` spells one — which is what
/// [`request_field`] parses back, so the adapter reading a checked request
/// cannot fail. A byte string rides as its byte-exact Latin-1 text,
/// the spelling a completion's byte field uses.
pub fn request_field_wire(
    value: &crate::ScriptValue,
    name: &str,
    ty: RequestFieldType,
) -> Result<String, crate::event_payload::PayloadRefusal> {
    use crate::event_payload::{pointer_below, PayloadRefusal, RefusalCode};
    use crate::ScriptValue;
    // The refusal of the field `name`, in the classes a reader of a completion
    // gives the same judgement (docs/adr/0087, section 2.3).
    fn refuse(code: RefusalCode, name: &str, what: &str) -> PayloadRefusal {
        PayloadRefusal::new(code, pointer_below("", name), format!("'{name}' {what}"))
    }
    fn whole<T: TryFrom<i128> + ToString>(
        value: &ScriptValue,
        name: &str,
    ) -> Result<String, PayloadRefusal> {
        let n: i128 = match value {
            ScriptValue::Int(i) => i128::from(*i),
            // 2^127: every finite double below it converts exactly.
            ScriptValue::Double(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1.7e38 => {
                *f as i128
            }
            ScriptValue::Double(_) => {
                return Err(refuse(
                    RefusalCode::BadNumber,
                    name,
                    "is not a whole number",
                ))
            }
            _ => return Err(refuse(RefusalCode::WrongKind, name, "is not a number")),
        };
        T::try_from(n).map(|v| v.to_string()).map_err(|_| {
            // Below zero is no value of an unsigned type at any width; any
            // other whole number this one refuses is past its width.
            let unsigned = T::try_from(-1_i128).is_err();
            let code = if unsigned && n < 0 {
                RefusalCode::BadNumber
            } else {
                RefusalCode::OutOfRange
            };
            refuse(
                code,
                name,
                &format!("does not fit the width its schema declares ({n})"),
            )
        })
    }
    fn fractional(value: &ScriptValue, name: &str) -> Result<f64, PayloadRefusal> {
        let f = match value {
            ScriptValue::Int(i) => *i as f64,
            ScriptValue::Double(f) => *f,
            _ => return Err(refuse(RefusalCode::WrongKind, name, "is not a number")),
        };
        // JSON, which a completion's record crosses as, has no spelling for
        // these, so a request may not carry one either.
        if !f.is_finite() {
            return Err(refuse(
                RefusalCode::BadNumber,
                name,
                "is not a finite number",
            ));
        }
        Ok(f)
    }
    // Spelled as every untyped `<param>` is (ECMAScript's `String()`), of the
    // value at its declared width — so a host reading the request without the
    // adapter sees what an untyped one would, in every runtime alike.
    fn fractional_wire(f: f64) -> String {
        crate::helpers::event_data::script_value_to_wire_string(&ScriptValue::Double(f))
    }
    match ty {
        RequestFieldType::Uint8 => whole::<u8>(value, name),
        RequestFieldType::Uint16 => whole::<u16>(value, name),
        RequestFieldType::Uint32 => whole::<u32>(value, name),
        RequestFieldType::Uint64 => whole::<u64>(value, name),
        RequestFieldType::Int8 => whole::<i8>(value, name),
        RequestFieldType::Int16 => whole::<i16>(value, name),
        RequestFieldType::Int32 => whole::<i32>(value, name),
        RequestFieldType::Int64 => whole::<i64>(value, name),
        RequestFieldType::Float32 => {
            let narrowed = fractional(value, name)? as f32;
            if !narrowed.is_finite() {
                return Err(refuse(
                    RefusalCode::OutOfRange,
                    name,
                    "does not fit the width its schema declares",
                ));
            }
            Ok(fractional_wire(f64::from(narrowed)))
        }
        RequestFieldType::Float64 => fractional(value, name).map(fractional_wire),
        RequestFieldType::Bool => match value {
            ScriptValue::Bool(b) => Ok(b.to_string()),
            _ => Err(refuse(RefusalCode::WrongKind, name, "is not a truth value")),
        },
        RequestFieldType::String => match value {
            ScriptValue::String(s) => Ok(s.clone()),
            _ => Err(refuse(RefusalCode::WrongKind, name, "is not a text")),
        },
        RequestFieldType::Bytes(cap) => {
            let ScriptValue::String(s) = value else {
                return Err(refuse(RefusalCode::WrongKind, name, "is not a byte string"));
            };
            if s.chars().any(|c| (c as u32) > 0xFF) {
                return Err(refuse(
                    RefusalCode::NotByteText,
                    name,
                    "carries a character above U+00FF, which no single byte spells",
                ));
            }
            let len = s.chars().count();
            if len > cap {
                return Err(refuse(
                    RefusalCode::TooLong,
                    name,
                    &format!("is {len} bytes, past the {cap} its schema declares"),
                )
                .with_bound(cap));
            }
            Ok(s.clone())
        }
    }
}

/// One field of a typed request, read back at its declared type by the
/// generated adapter.
///
/// # Panics
///
/// When the request does not carry the field as text its type parses. A
/// request that reached a typed adapter was checked field by field where it
/// started ([`request_field_wire`]), so this is a broken promise between two
/// halves of generated code, not a value a host or document can supply —
/// and one that would otherwise hand the host a record the document never
/// sent.
pub fn request_field<T: core::str::FromStr>(request: &HostInvokeRequest, name: &str) -> T {
    let text = request_field_text(request, name);
    text.parse().unwrap_or_else(|_| {
        panic!(
            "typed request '{}' carries '{name}' as '{text}', which its type does not \
             parse, though the start site checked it",
            request.invoke_id
        )
    })
}

/// A byte-string field of a typed request, read back from the Latin-1 text
/// [`request_field_wire`] spelled it as.
///
/// # Panics
///
/// As [`request_field`], for the same reason.
pub fn request_bytes_field<const CAP: usize, S: crate::ListStorage>(
    request: &HostInvokeRequest,
    name: &str,
) -> crate::SceBytes<CAP, S> {
    let text = request_field_text(request, name);
    let bytes: Vec<u8> = text.chars().map(|c| c as u32 as u8).collect();
    crate::SceBytes::<CAP, S>::from_slice(&bytes).unwrap_or_else(|_| {
        panic!(
            "typed request '{}' carries '{name}' past its {CAP} bytes, though the start \
             site checked it",
            request.invoke_id
        )
    })
}

/// A field of a typed request that is a reference to a blob, read back from the JSON of
/// its record: in transit, where the host opened a door
/// ([`HostInvokeRequest::blobs`]). One the document gives no `<param>` names nothing.
///
/// # Panics
///
/// As [`request_field`], for the same reason.
pub fn request_blob_field(request: &HostInvokeRequest, name: &str) -> crate::BlobRef {
    if !request.params.contains_key(name) {
        return crate::BlobRef::default();
    }
    let text = request_field_text(request, name);
    crate::BlobRef::read(text).unwrap_or_else(|| {
        panic!(
            "typed request '{}' carries '{name}' as '{text}', which is no reference to a blob, \
             though the start site wrote it",
            request.invoke_id
        )
    })
}

/// A text field of a typed request, read into the bounded text of `CAP` bytes
/// a call of a seam passes it in (docs/adr/0170, the amendment for a call that
/// carries a byte string and a text).
///
/// # Panics
///
/// As [`request_field`], for the same reason: the start site held the field
/// to the parameter's bound.
pub fn request_text_field<const CAP: usize, S: crate::ListStorage>(
    request: &HostInvokeRequest,
    name: &str,
) -> crate::portable::SceString<CAP, S> {
    let text = request_field_text(request, name);
    crate::portable::SceString::<CAP, S>::from_text(text).unwrap_or_else(|_| {
        panic!(
            "typed request '{}' carries '{name}' past its {CAP} bytes, though the start \
             site checked it",
            request.invoke_id
        )
    })
}

fn request_field_text<'a>(request: &'a HostInvokeRequest, name: &str) -> &'a str {
    match request.params.get(name).map(Vec::as_slice) {
        Some([text]) => text,
        _ => panic!(
            "typed request '{}' does not carry '{name}' exactly once, though its record \
             declares it",
            request.invoke_id
        ),
    }
}

/// Say that a posted `ending` was refused by the token check (§scxml-6.4):
/// its poster was answered when the inbox took it, so the log is where the
/// refusal is told. Of no machine's types, so it is compiled once.
pub(crate) fn note_refused_posted_ending(ending: &HostInvokeEnding<'_>) {
    crate::log_seam::log_event!(
        HOST_POSTED_ENDING_REFUSED,
        U64(ending.token),
        Str(ending.processor_type),
        Str(ending.invoke_id)
    );
}

/// Whether an event named `event_name` carrying `_event.invokeid` =
/// `invoke_id` is the completion of a host-run invocation: a
/// `done.invoke.<id>` whose `<id>` is one of `host_invoke_ids`, or the generic
/// `done.invoke` a document that names no specific completion receives,
/// whose invokeid is one of them.
///
/// Such an event is accepted only through `EngineState::complete_host_invoke`,
/// which is the one path that knows the invocation is still running. Raised
/// any other way it could be a cancelled run's late reply, so the engine
/// refuses it at dequeue.
pub(crate) fn is_host_invoke_completion(
    event_name: &str,
    invoke_id: &str,
    host_invoke_ids: &[&str],
) -> bool {
    match event_name.strip_prefix(crate::invoke::DONE_INVOKE_PREFIX) {
        Some(id) => host_invoke_ids.contains(&id),
        None => {
            event_name == crate::invoke::DONE_INVOKE_EVENT && host_invoke_ids.contains(&invoke_id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HostProcessorRegistry;

    /// docs/adr/0238, step 8: a revocation names one issuer and one subject, and a
    /// request that lacks one, or gives one twice, names no person. Red if a half is
    /// taken as a person whose other name is empty.
    #[test]
    fn a_person_is_named_by_one_issuer_and_one_subject() {
        let request = |params: &[(&str, &[&str])]| super::HostSendRequest {
            params: params
                .iter()
                .map(|(name, given)| {
                    let given = given.iter().map(ToString::to_string).collect();
                    (name.to_string(), given)
                })
                .collect(),
            ..super::HostSendRequest::default()
        };
        let named = |params: &[(&str, &[&str])]| super::RevokedPerson::named_by(&request(params));
        let issuer = ("issuer", &["https://id.example"][..]);
        let alice = ("subject", &["alice"][..]);
        assert_eq!(
            named(&[issuer, alice]),
            Some(super::RevokedPerson {
                issuer: "https://id.example".to_string(),
                subject: "alice".to_string(),
            })
        );
        assert_eq!(named(&[issuer]), None);
        assert_eq!(named(&[alice]), None);
        assert_eq!(named(&[issuer, ("subject", &["alice", "bob"][..])]), None);
    }

    /// The start counts a restore hands the registry come back sorted by the
    /// id's bytes, each id once with the count given last: the order and the
    /// answer an ordered map gave, which a saved state relies on.
    #[test]
    fn the_start_counts_read_back_by_id_bytes_each_once() {
        let mut registry = HostProcessorRegistry::default();
        registry.set_starts([
            ("watch".to_string(), 2),
            ("Fetch".to_string(), 1),
            ("fetch".to_string(), 4),
            ("watch".to_string(), 5),
        ]);
        let read: Vec<(&str, u64)> = registry.starts().collect();
        assert_eq!(read, [("Fetch", 1), ("fetch", 4), ("watch", 5)]);
    }

    /// docs/adr/0170, the amendment of order step 6, item 5: a breach of a
    /// seam's contract at a call raises the event of its kind, and its data
    /// names the seam, the operation and the clause, or the time the call was
    /// due in and took. Red if a key is renamed or the two events are swapped.
    #[test]
    fn a_seam_breach_names_its_event_and_what_broke() {
        let broken = super::SeamBreach::Contract {
            seam: "stock",
            operation: "reserve",
            clause: "requires open",
        };
        assert_eq!(broken.event_name(), "error.seam.contract");
        assert_eq!(
            broken.data(),
            r#"{"seam":"stock","operation":"reserve","clause":"requires open"}"#
        );
        let late = super::SeamBreach::Timeout {
            seam: "stock",
            operation: "reserve",
            within_us: 500,
            took_us: 812,
        };
        assert_eq!(late.event_name(), "error.seam.timeout");
        assert_eq!(
            late.data(),
            r#"{"seam":"stock","operation":"reserve","within_us":500,"took_us":812}"#
        );
    }

    /// docs/adr/0243, D1: a call of a seam that waits ends as a host-run
    /// invocation does, `done.invoke.<id>` when it answered, and a failure of
    /// it is the breach of its contract, `error.seam.contract`, never
    /// `error.invoke.<id>`; a host type's failure is still `error.invoke.<id>`.
    /// Red if `end_started` names the failure of a call of a seam by the
    /// invocation.
    #[test]
    fn a_failed_call_of_a_seam_that_waits_is_the_breach_of_its_contract() {
        let mut registry = HostProcessorRegistry::default();
        for processor_type in [super::SEAM_INVOKE_TYPE, "x-sce-host"] {
            registry.register_invoker(processor_type, Box::new(|_, _| None));
        }
        let mut ended = |processor_type: &str, invoke_id: &str, done: bool| {
            let (token, _) = registry
                .start_invoke(
                    super::HostInvokeRequest {
                        processor_type: processor_type.to_string(),
                        invoke_id: invoke_id.to_string(),
                        ..Default::default()
                    },
                    None,
                )
                .expect("an invoker serves the type");
            registry
                .end_started(super::HostInvokeEnding {
                    processor_type,
                    invoke_id,
                    token,
                    done,
                    data: "{}",
                    origin: None,
                })
                .map(|(name, _)| name)
        };
        assert_eq!(
            ended(super::SEAM_INVOKE_TYPE, "fetch", false).as_deref(),
            Some(super::SEAM_CONTRACT_EVENT)
        );
        assert_eq!(
            ended(super::SEAM_INVOKE_TYPE, "fetch", true).as_deref(),
            Some("done.invoke.fetch")
        );
        assert_eq!(
            ended("x-sce-host", "job", false).as_deref(),
            Some("error.invoke.job")
        );
    }

    /// A breach an action raises is the processor's own error and carries what
    /// broke. Red if `fill` leaves the event's type or its data as they were.
    #[test]
    fn a_breach_fills_the_event_it_raises() {
        let breach = super::SeamBreach::Contract {
            seam: "stock",
            operation: "release",
            clause: "requires held > 0",
        };
        let mut raised: crate::EventWithMetadata<&str> = crate::EventWithMetadata::new("error");
        breach.fill(&mut raised);
        assert_eq!(raised.metadata.event_type, crate::EventType::Platform);
        assert_eq!(
            raised.metadata.data.as_str(),
            r#"{"seam":"stock","operation":"release","clause":"requires held > 0"}"#
        );
    }

    /// docs/adr/0170, the amendment for a call that carries a byte string and a
    /// text: a call of a seam reads a text field of its request into the
    /// bounded text of the parameter's bound, whole, and a byte string from the
    /// Latin-1 text the start site spelled it as. Red if `request_text_field`
    /// reads another field, or cuts the text.
    #[test]
    fn a_call_of_a_seam_reads_a_text_and_a_byte_string_of_its_request() {
        let request = super::HostInvokeRequest {
            invoke_id: "name".to_string(),
            params: std::collections::HashMap::from([
                ("title".to_string(), vec!["caf\u{e9}".to_string()]),
                ("object".to_string(), vec!["\u{1}\u{ff}".to_string()]),
            ]),
            ..Default::default()
        };
        let title: crate::portable::SceString<5, crate::portable::Inline> =
            super::request_text_field(&request, "title");
        assert_eq!(title.as_str(), "caf\u{e9}");
        let object: crate::SceBytes<2, crate::portable::Inline> =
            super::request_bytes_field(&request, "object");
        assert_eq!(object.as_slice(), &[1u8, 0xff]);
    }

    /// ... and a text past the bound the start site held it to breaks the
    /// promise between the two halves of generated code, which stops the
    /// program rather than cut the text.
    #[test]
    #[should_panic(expected = "past its 4 bytes")]
    fn a_text_past_its_parameters_bound_stops_the_call() {
        let request = super::HostInvokeRequest {
            invoke_id: "name".to_string(),
            params: std::collections::HashMap::from([(
                "title".to_string(),
                vec!["caf\u{e9}".to_string()],
            )]),
            ..Default::default()
        };
        let _: crate::portable::SceString<4, crate::portable::Inline> =
            super::request_text_field(&request, "title");
    }

    /// A token the registry issues is one no start has had: the next start
    /// takes the one after it. Red if issuing a token does not advance the
    /// count a start takes its token from.
    #[test]
    fn the_next_start_takes_the_token_after_an_issued_one() {
        let mut registry = HostProcessorRegistry::default();
        let issued = registry.issue_token();
        assert_eq!(registry.next_token(), issued + 1);
    }
}
