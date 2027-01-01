// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which Event I/O Processor and `<invoke>` types this build has a
//! lowering path for — and the sites that name one it does not.
//!
//! Two things live here because they are one fact read two ways.
//!
//! **The accepted set.** [`is_supported_send_type`] is the single place
//! the set is spelled. It used to be spelled five more times, as a
//! literal list inside the Rust, Go, Python, Kotlin and C11 send
//! templates, so adding a processor meant editing six files and a
//! backend that was missed diverged silently — the generated code is
//! the only place the difference shows, and no test reads six templates
//! against each other. The templates now read
//! [`crate::model::Action::send_type_unsupported`], which this module
//! decides.
//!
//! **The sites.** A document may legitimately name a type no build
//! implements: the specification defines that case rather than leaving
//! it undefined, so such a document is valid SCXML with defined meaning
//! (see [`crate::model::UnsupportedInvokeInfo`] for the same argument on
//! the invoke side). The generated code is therefore correct to accept
//! it and raise at runtime — but until this module existed, that
//! decision was reached at build time and then discarded. A consumer
//! compiled green, passed every test that did not enter the state, and
//! met the refusal hours later in production.
//!
//! So the answer is published rather than enforced. [`analyze`] returns
//! the sites, `sce-codegen` projects them onto the stdout manifest as
//! `needs_host_processor` + `host_processor_causes`, and a build that
//! wants to fail on them can — while a build deliberately relying on the
//! runtime refusal keeps working unchanged. Rejecting here instead would
//! refuse a document the specification permits.
//!
//! Scope, stated because the check is narrower than the sentence a
//! reader would infer: only a **literal** `type` is judged. A `typeexpr`
//! resolves at runtime and no build-time walk can name its value, so
//! such a site is absent from the cause list and is refused by the
//! generated code's own dynamic check.

use std::borrow::Cow;

use crate::forge::error::SourceLocation;
use crate::language::Language;
use crate::model::{Action, Invoke, SCXMLModel, State};

/// SCXML Event I/O Processor URI (§scxml-C-1) — the default when
/// `<send>` carries no `type`.
pub const SCXML_EVENT_PROCESSOR_TYPE: &str = "http://www.w3.org/TR/scxml/#SCXMLEventProcessor";

/// BasicHTTP Event I/O Processor URI (§scxml-C-2).
pub const BASIC_HTTP_EVENT_PROCESSOR_TYPE: &str =
    "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor";

/// Every `<send type="...">` value this build lowers to a delivery path.
///
/// Ordered as the specification introduces them. Exposed as a slice
/// rather than kept private so a test can assert the runtime-side
/// spelling in `sce/include/common/SendHelper.h` still names the same
/// set — the build decides at codegen time and the Interpreter decides
/// at evaluation time, and the two answering differently for one URI is
/// exactly the divergence this constant exists to make visible.
pub const SUPPORTED_SEND_TYPES: &[&str] =
    &[SCXML_EVENT_PROCESSOR_TYPE, BASIC_HTTP_EVENT_PROCESSOR_TYPE];

/// The short name `_ioprocessors` files the SCXML Event I/O Processor under
/// beside its type URI.
pub const SCXML_EVENT_PROCESSOR_ALIAS: &str = "scxml";

/// The short name `_ioprocessors` files the BasicHTTP Event I/O Processor
/// under beside its type URI.
pub const BASIC_HTTP_EVENT_PROCESSOR_ALIAS: &str = "basichttp";

/// What the location a session publishes begins with, its id percent-encoded
/// after it (docs/adr/0090): the address a written or computed target names a
/// session by beside `#_scxml_<id>` (docs/adr/0214).
pub const SESSION_LOCATION_PREFIX: &str = "sce://scxml/";

/// The type URI a written `<send type="...">` names.
///
/// A document may write a processor's short name as well as its URI, since
/// `_ioprocessors` publishes both. The processor an event is delivered by is
/// named by its URI alone, so the alias is read as the URI where the type is
/// resolved, and `_event.origintype` never carries the author's spelling
/// (docs/adr/0090, section 4). Every other value is returned as written, so
/// an unsupported type is still reported verbatim. The C++ runtime's spelling
/// of the same reading is `IOProcessorHelper::canonicalProcessorType`.
pub fn canonical_send_type(send_type: &str) -> String {
    match send_type {
        SCXML_EVENT_PROCESSOR_ALIAS => SCXML_EVENT_PROCESSOR_TYPE.to_string(),
        BASIC_HTTP_EVENT_PROCESSOR_ALIAS => BASIC_HTTP_EVENT_PROCESSOR_TYPE.to_string(),
        written => written.to_string(),
    }
}

/// Whether `send_type` names an Event I/O Processor this build can
/// deliver through.
///
/// An empty string is the absent attribute, which §scxml-6.2 defines as
/// the SCXML Event I/O Processor, so it is supported. Every other value
/// outside [`SUPPORTED_SEND_TYPES`] is one the generated code refuses at
/// runtime.
pub fn is_supported_send_type(send_type: &str) -> bool {
    // §scxml-6.2: "If the SCXML Processor does not support the type that
    // is specified, it MUST place the event error.execution on the
    // internal event queue." Deciding membership is what makes that
    // refusal reachable; deciding it HERE is what lets the decision also
    // be reported instead of only performed.
    send_type.is_empty() || SUPPORTED_SEND_TYPES.contains(&send_type)
}

/// Whether a target written for the SCXML Event I/O Processor is a value it
/// cannot address.
///
/// §scxml-6.2.4: "If the value of the 'target' or 'targetexpr' attribute is
/// not supported or invalid, the Processor MUST place the error
/// error.execution on the internal event queue." The shapes it addresses are
/// the ones every runtime's target table routes — `#_internal`, `#_parent`,
/// `#_scxml_<id>`, `#_<invokeid>`, a Mesh `#<name>` and a published
/// `sce://scxml/<id>` location; the C++ spelling of the same table is
/// `SendHelper::classifyTarget`. Anything else — `bogus`, `!invalid`, or a URI
/// of another scheme, an http(s) URL included, which only a BasicHTTP send
/// reaches and a generated machine registers no other processor for (the
/// Interpreter's target factory is where schemes are registered) — is the
/// error. An empty target is the absent attribute and is not judged here. A
/// location is the processor's own address whatever it holds: one whose id is
/// empty, or is not UTF-8, names no session, which every lane reads as a
/// target it cannot dispatch to (error.communication, §scxml-C-1), not as one
/// it does not support (docs/adr/0214, the amendment of 2026-12-09).
pub fn is_unsupported_scxml_target(target: &str) -> bool {
    if target.is_empty() {
        return false;
    }
    if target.starts_with('!') {
        return true;
    }
    // The origin of an instance of an open machine (docs/adr/0113, D2) is a
    // Mesh target as `#peer` is: routed by the core that serves an open machine,
    // and refused by name on every other backend when the document is generated.
    let addressed = target.starts_with("#_")
        || (target.len() >= 2 && target.starts_with('#'))
        || target.starts_with(SESSION_LOCATION_PREFIX)
        || instance_origin(target).is_some();
    !addressed
}

/// One site naming a processor type this build has no path for.
///
/// Separate from the wire record for the reason
/// [`crate::script_engine_analyzer::ScriptEngineCauseKind`] is: the
/// variant is the reviewable enumeration, and `kind` on the wire is a
/// stable kebab-case token that does not move when the variant is
/// renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostProcessorCauseKind {
    /// `<send type="...">` whose literal names no Event I/O Processor
    /// this build implements.
    SendType {
        /// Owning state, so the report names where the send lives.
        state_id: String,
        /// The `type` attribute verbatim.
        processor_type: String,
    },
    /// `<invoke type="...">` whose literal names no invoker this build
    /// implements.
    InvokeType {
        /// Owning state.
        state_id: String,
        /// `<invoke id="...">` — present for every invoke, auto-derived
        /// when the author wrote none.
        invoke_id: String,
        /// The `type` attribute verbatim.
        processor_type: String,
    },
}

/// A [`HostProcessorCauseKind`] together with where it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostProcessorCause {
    pub kind: HostProcessorCauseKind,
    pub location: Option<SourceLocation>,
}

impl HostProcessorCause {
    fn new(kind: HostProcessorCauseKind, location: Option<&SourceLocation>) -> Self {
        Self {
            kind,
            location: location.cloned(),
        }
    }

    /// Project onto the manifest wire shape. Exhaustive by construction —
    /// adding a variant without choosing its wire `kind` does not compile.
    pub fn to_wire(&self) -> HostProcessorCauseRecord {
        use HostProcessorCauseKind as K;
        let base = match &self.kind {
            K::SendType {
                state_id,
                processor_type,
            } => HostProcessorCauseRecord {
                kind: "send-type",
                processor_type: processor_type.clone(),
                state: Some(state_id.clone()),
                invoke: None,
                location: None,
            },
            K::InvokeType {
                state_id,
                invoke_id,
                processor_type,
            } => HostProcessorCauseRecord {
                kind: "invoke-type",
                processor_type: processor_type.clone(),
                state: Some(state_id.clone()),
                invoke: Some(invoke_id.clone()),
                location: None,
            },
        };
        HostProcessorCauseRecord {
            location: self.location.clone(),
            ..base
        }
    }
}

/// Wire projection of one [`HostProcessorCause`] — the shape the
/// `sce-codegen` stdout manifest carries in `host_processor_causes`.
///
/// `needs_host_processor` on its own tells a consumer that some site in
/// the document will refuse at runtime, but not which one. A build
/// gating on the flag would then fail with nothing to act on; these
/// records name the element and the URI, so the gate can point at a line
/// of SCXML.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HostProcessorCauseRecord {
    /// Stable kebab-case discriminator: `send-type` or `invoke-type`.
    /// Consumers dispatch on this and must tolerate unknown values.
    pub kind: &'static str,
    /// The `type` attribute verbatim, so the report names the URI that
    /// was refused rather than only the element that carried it.
    pub processor_type: String,
    /// Owning state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// `<invoke id="…">`, for the invoke-anchored cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invoke: Option<String>,
    /// Where in the source. Same `{file, line, col}` shape a diagnostic
    /// carries, so tooling anchors this exactly as it anchors a
    /// rejection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<SourceLocation>,
}

/// Walk `model` and return every site naming a processor type this build
/// has no lowering path for.
///
/// Empty iff [`needs_host_processor`] would return `false`.
pub fn analyze(model: &SCXMLModel) -> Vec<HostProcessorCause> {
    let mut causes = Vec::new();
    // Every block of content, a `<history>`'s default transition's at the
    // history's parent ([`SCXMLModel::content_blocks`]).
    for block in model.content_blocks() {
        for action in block.actions() {
            collect_action_causes(block.state, action, &mut causes);
        }
    }
    for (state_id, state) in &model.states {
        collect_state_causes(state_id, state, &mut causes);
    }
    // `model.states` is keyed by state id, so the walk above visits
    // states alphabetically — a document whose `<send>` is written above
    // its `<invoke>` would be reported the other way round. This list is
    // read by a person looking for the line to open, so it is ordered by
    // that line. Sites with no location sort last rather than first:
    // absent position is not position zero.
    causes.sort_by_key(|c| {
        let (line, col) = c
            .location
            .as_ref()
            .map(|l| (l.line.unwrap_or(0), l.col.unwrap_or(0)))
            .unwrap_or((u32::MAX, u32::MAX));
        (line, col)
    });
    causes
}

/// `true` iff `analyze(model)` would return any cause.
///
/// Thin wrapper for callers that only need the answer — `analyze` is the
/// single traversal, and spelling `.is_empty()` at each call site is how
/// a second, subtly different predicate gets written.
pub fn needs_host_processor(model: &SCXMLModel) -> bool {
    !analyze(model).is_empty()
}

/// Record that this build's host serves `types`, and re-decide every
/// site the declaration reaches.
///
/// §scxml-6.2.5 makes the `type` an extensible identifier, so the set of
/// Event I/O Processors is open by design — but only the platform can
/// widen it, and until this function existed nothing in SCE let a
/// platform say so. A consumer could name a processor and get
/// `error.execution`; it could not name one and get delivery.
///
/// Called once, after the parse and before any backend renders, so the
/// three things that must agree cannot drift: what the emitted code
/// does, what [`analyze`] reports, and what the manifest publishes. A
/// declaration applied per-backend instead would let one language
/// deliver a send that another refuses.
///
/// A type outside [`SUPPORTED_SEND_TYPES`] and outside `types` is
/// untouched — still refused, still reported. Declaring one of the two
/// standard processors is a no-op rather than an error: it names
/// something already true.
///
/// A type under [`RESERVED_TYPE_PREFIX`] is refused — see
/// [`ReservedHostType`].
pub fn declare_host_processors(
    model: &mut SCXMLModel,
    types: &[String],
) -> Result<(), ReservedHostType> {
    declare_host_surfaces(model, types, &[])
}

/// The prefix SCE keeps for the Event I/O Processors and invoke types it
/// defines itself: [`MESH_PROCESSOR_TYPE`], `sce:mesh-rpc` and
/// [`crate::forge::revocation::SEND_TYPE`] among them.
///
/// §scxml-6.2.5 leaves the processor set open to the platform, and a
/// platform that shares a namespace with its host has to say which half
/// is whose. SCE's half is `sce:`. A host declaring a type there would
/// not be adding a processor but taking over one of SCE's — a
/// `--host-processor sce:mesh` would make every Mesh send the host's to
/// deliver, with nothing on the wire saying the router had been replaced.
pub const RESERVED_TYPE_PREFIX: &str = "sce:";

/// Whether a host may not declare or register `processor_type`: it starts
/// with [`RESERVED_TYPE_PREFIX`], spelled exactly.
///
/// The build's copy of the rule every runtime's registration applies. Every
/// copy reads `sce-build/tests/fixtures/host_processor/reserved_type_cases.json`,
/// so a type one of them refuses is one they all refuse.
pub fn is_reserved_type(processor_type: &str) -> bool {
    processor_type.starts_with(RESERVED_TYPE_PREFIX)
}

/// Which host declaration a [`ReservedHostType`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSurface {
    /// `<send type>` — `--host-processor`, `host_processor_types`.
    Send,
    /// `<invoke type>` — `--host-invoker`, `host_invoker_types`.
    Invoke,
}

impl HostSurface {
    /// The command-line flag that declares this surface, which is how the
    /// refusal names it: the CLI and the `build.rs` facade take the same
    /// lists, and the flag is the spelling both readers know.
    pub fn flag(self) -> &'static str {
        match self {
            HostSurface::Send => "--host-processor",
            HostSurface::Invoke => "--host-invoker",
        }
    }
}

/// A host declared a type under [`RESERVED_TYPE_PREFIX`].
///
/// Refused rather than ignored: ignoring it would leave the host believing
/// its handler serves the type while SCE's processor does, and the first
/// sign would be an event arriving from the wrong place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "{} {type_name}: the `{RESERVED_TYPE_PREFIX}` prefix is reserved for the \
     processors SCE defines itself; a host type needs another prefix, such as `x-`",
    surface.flag()
)]
pub struct ReservedHostType {
    pub surface: HostSurface,
    pub type_name: String,
}

/// The first declared type under [`RESERVED_TYPE_PREFIX`], `<send>` half
/// first.
pub fn check_host_declarations(
    send_types: &[String],
    invoke_types: &[String],
) -> Result<(), ReservedHostType> {
    let surfaces = [
        (HostSurface::Send, send_types),
        (HostSurface::Invoke, invoke_types),
    ];
    for (surface, types) in surfaces {
        if let Some(type_name) = types.iter().find(|t| is_reserved_type(t)) {
            return Err(ReservedHostType {
                surface,
                type_name: type_name.clone(),
            });
        }
    }
    Ok(())
}

/// The reserved `<param>` a host-run `<invoke>` names its deadline with, in
/// milliseconds — read by each runtime, never handed to the host. One name
/// for both invoke types that have a deadline; `sce:mesh-rpc` accepts it
/// beside its own `_mesh_deadline_ms`.
pub const HOST_INVOKE_DEADLINE_PARAM: &str = "_sce_deadline_ms";

/// Whether `invoke` is a host-run invocation that has a deadline: one that
/// names it ([`HOST_INVOKE_DEADLINE_PARAM`]), or a call of a seam operation
/// that waits and declares `<sce:returns within>`, whose bound is the
/// invocation's deadline (docs/adr/0243, D1). Each start of it arms one entry
/// on the machine's delayed-send queue, which the engine drops when the start
/// ends.
pub fn arms_host_invoke_deadline(invoke: &Invoke) -> bool {
    matches!(invoke, Invoke::Unsupported(info) if info.host_served
        && (info.base.params.iter().any(|p| p.name == HOST_INVOKE_DEADLINE_PARAM)
            || info
                .seam_call
                .as_deref()
                .is_some_and(|call| call.waits && call.within_us.is_some())))
}

/// Read the text of a deadline value as milliseconds: one or more ASCII
/// digits, optionally followed by `.` and one or more `0`, within a signed
/// 64-bit count; anything else is `None`.
///
/// The build's copy of the grammar each runtime applies at run time
/// (`parse_host_invoke_deadline_ms` and its siblings), for the deadlines
/// this crate reads itself — a `sce:mesh-rpc` invoke's, under either name.
/// Every copy is held to one table,
/// `sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`,
/// so a deadline the build accepts is one every runtime accepts.
pub fn parse_deadline_ms(written: &str) -> Option<u64> {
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

/// [`declare_host_processors`] together with the `<invoke>` half.
///
/// The two are separate lists because they are separate contracts. A host
/// that can deliver an event is not thereby able to run an invoked
/// process with a lifecycle — start, cancel, and a `done.invoke` when it
/// finishes — and a single list would make declaring one silently claim
/// the other. §scxml-6.4.1 leaves the invokable set to the platform in
/// the same words §scxml-6.2.5 uses for `<send>`, and SCE keeps the two
/// answers separable for the same reason the specification states them
/// separately.
///
/// Every route a declaration takes into a build passes through here, so
/// this is where [`check_host_declarations`] runs; the model is left
/// untouched when it refuses.
///
/// The standard host features' invoke types
/// ([`crate::forge::standard_host`]) are served by the host of every lane the
/// table lists for them, so a document that runs one needs no declaration:
/// they join the declared list here, after it, in the order the document first
/// names them. A build for a lane the table does not list refuses the machine
/// where it is written ([`crate::forge::standard_host::refuse_unserved`]).
///
/// So is the processor a revocation is sent to
/// ([`crate::forge::revocation::SEND_TYPE`]), which a keyed pool serves: a document
/// that says one needs no declaration, and none can name the type, so
/// [`SCXMLModel::host_processor_types`], what the host declared, holds none of it.
pub fn declare_host_surfaces(
    model: &mut SCXMLModel,
    send_types: &[String],
    invoke_types: &[String],
) -> Result<(), ReservedHostType> {
    check_host_declarations(send_types, invoke_types)?;
    let mut served_send_types = send_types.to_vec();
    if crate::forge::revocation::first(model).is_some() {
        served_send_types.push(crate::forge::revocation::SEND_TYPE.to_string());
    }
    let mut served_invoke_types = invoke_types.to_vec();
    for standard in crate::forge::standard_host::types_used_by(model) {
        if !served_invoke_types.contains(&standard) {
            served_invoke_types.push(standard);
        }
    }
    // docs/adr/0170, the amendment of order step 6, item 2: a call of a seam is
    // a host-run invocation of a type SCE serves, so a document that makes one
    // needs no declaration, and none can name the type (its prefix is SCE's).
    if crate::forge::seam_call::calls_a_seam(model)
        && !served_invoke_types
            .iter()
            .any(|served| served == crate::forge::seam_call::SEAM_INVOKE_TYPE)
    {
        served_invoke_types.push(crate::forge::seam_call::SEAM_INVOKE_TYPE.to_string());
    }
    // docs/adr/0111, D1: a dial is a host-run invocation of a type SCE reserves
    // and the host serves through a registration of its own per link kind, so a
    // document that asks for one needs no declaration, and none can name the
    // type.
    if model.link_dials().next().is_some()
        && !served_invoke_types
            .iter()
            .any(|served| served == crate::forge::link_dial::LINK_DIAL_TYPE)
    {
        served_invoke_types.push(crate::forge::link_dial::LINK_DIAL_TYPE.to_string());
    }
    let invoke_types = served_invoke_types.as_slice();
    // docs/adr/0170, the amendment of order step 6, items 5, 6 and 8: a call of
    // a seam whose result breaks a clause the call checks, or comes later than
    // the operation allows, raises the breach: an invocation completes with it
    // in its place, and an action raises it where it stands. A statechart that
    // imports a seam calls it by one or the other, so it has both events.
    if crate::forge::seam_call::calls_a_seam(model) || !model.imported_seams.is_empty() {
        model
            .events
            .insert(crate::forge::seam_call::CONTRACT_EVENT.to_string());
        model
            .events
            .insert(crate::forge::seam_call::TIMEOUT_EVENT.to_string());
    }
    model.host_processor_types = send_types.to_vec();
    model.host_invoker_types = invoke_types.to_vec();
    if !invoke_types.is_empty() {
        for state in model.states.values_mut() {
            for invoke in &mut state.invokes {
                if let Invoke::Unsupported(info) = invoke {
                    if invoke_types.iter().any(|t| t == &info.invoke_type) {
                        info.host_served = true;
                    }
                }
            }
        }
        // A model's generation carries the id of the answer schema it names,
        // which the build writes and the document does not (docs/adr/0087,
        // section 4.1, item 2); it is a field of the request from here on.
        crate::forge::model_answer::write_requests(model);
        // An audit append carries the marks of its entry's schema, which the
        // build writes and the document does not (docs/adr/0109, D14).
        crate::forge::audit_entry::write_requests(model);
        // An exchange carries the parts of the form it sends, which the build
        // writes and the document does not (docs/adr/0150, D4).
        crate::forge::http_form::write_requests(model);
        // A signing or a seal that names a record crosses it as its
        // deterministic CBOR, and a verification or an opening reads it back:
        // the build writes the description of the record's type each reads it
        // by (docs/adr/0109, D9).
        crate::forge::payload_record::write_descriptors(model);
        // A read of the event journal carries the stream its `sce:journal` or
        // `sce:stream` names, which the build writes (docs/adr/0114, D5).
        crate::forge::journal::write_read_requests(model);
        model.refresh_invokes_view();
        // §scxml-3.12.1: a host completion falls back to the generic
        // `done.invoke` when the document names no specific one, as an SCXML
        // child's does, so the generic event has to exist for it to land on.
        // Analysis registers it for SCXML and mesh invokes; a host-served one
        // is only known to be served from here.
        if model
            .invokes
            .iter()
            .any(|i| matches!(i, Invoke::Unsupported(info) if info.host_served))
        {
            model.events.insert("done.invoke".to_string());
        }
        // A deadline (`_sce_deadline_ms`) is armed on the engine's scheduler
        // and, if it passes, raises `error.invoke.<id>` — or the generic
        // `error.invoke` — so the machine must be driven with `tick()` and the
        // generic event must exist. `needs_tick_driving` was settled by
        // analysis before this declaration, so it is settled again here.
        if model.invokes.iter().any(arms_host_invoke_deadline) {
            model.events.insert("error.invoke".to_string());
            model.needs_event_scheduler = Some(true);
            model.needs_tick_driving = model.needs_event_scheduler_driving();
            model.has_host_invoke_deadline = true;
        }
        // A host-served invoke evaluates its request when it starts, which
        // analysis — run before this declaration — could not know it would.
        crate::script_engine_analyzer::record_host_invoke_causes(model);
    }
    if served_send_types.is_empty() && invoke_types.is_empty() {
        return Ok(());
    }
    claim_sends(model, &served_send_types);
    // No Mesh branch yet: that is the per-language lowering's, which
    // re-derives this answer with it.
    record_delayed_host_sends(model, false);
    record_host_sends_read_invokeid(model);
    Ok(())
}

/// The types a host declares it serves, held to [`check_host_declarations`]
/// where they were taken: a reader that is handed one declares it to each
/// statechart it reads and has no refusal of its own to answer for it. The
/// default declares none, which is what a build given neither flag declares.
#[derive(Debug, Clone, Copy, Default)]
pub struct HostDeclaration<'a> {
    send_types: &'a [String],
    invoke_types: &'a [String],
}

impl<'a> HostDeclaration<'a> {
    /// The declaration of `send_types` and `invoke_types`, refused where
    /// either names a type under [`RESERVED_TYPE_PREFIX`].
    pub fn checked(
        send_types: &'a [String],
        invoke_types: &'a [String],
    ) -> Result<Self, ReservedHostType> {
        check_host_declarations(send_types, invoke_types)?;
        Ok(Self {
            send_types,
            invoke_types,
        })
    }

    /// Declare the surfaces to `model` as [`declare_host_surfaces`] does,
    /// with the Event I/O Processor types `also` beside the declaration's
    /// own: those a document that names the build says its host serves (the
    /// `host-processors` of an exploration's `<sce:machine>`;
    /// docs/adr/0214, D2). The two are of one build and reach the model as
    /// one declaration, so a `<send>` of a type either names is the host's:
    /// one the generated machine hands its host is one a model tells as an
    /// output, and one the build refuses is one the model refuses.
    ///
    /// Its one refusal is of a reserved type, which [`Self::checked`]
    /// refused when the declaration was taken and whoever read `also` held
    /// them to, so none is left to answer.
    pub fn declare(self, model: &mut SCXMLModel, also: &[String]) {
        let declared = if also.is_empty() {
            declare_host_surfaces(model, self.send_types, self.invoke_types)
        } else {
            let mut send_types = self.send_types.to_vec();
            for served in also {
                if !send_types.contains(served) {
                    send_types.push(served.clone());
                }
            }
            declare_host_surfaces(model, &send_types, self.invoke_types)
        };
        debug_assert!(
            declared.is_ok(),
            "a declaration held to the rule is refused: {declared:?}"
        );
    }
}

/// How a `<send>` whose `type` no processor of the build serves is named by
/// a reader that refuses it where the document is read: the C lane, which has
/// no engine to raise the failure the other lanes compile the site to, and
/// the formal model, which tells no output for it. One spelling, so the two
/// refusals of one site are one answer; the manifest's `send-type` cause
/// ([`analyze`]) names the same site for the lanes that compile it.
pub fn unserved_send(send_type: &str) -> String {
    format!("a <send> of type `{send_type}`")
}

/// Every `<send>` of `model` that names one of `types` is the host's to
/// deliver from here on, and the sites left with no path are derived again.
fn claim_sends(model: &mut SCXMLModel, types: &[String]) {
    visit_actions_mut(model, &mut |action| claim_action(action, types));
    // Re-derived rather than filtered: the causes are the projection of
    // the flags, and recomputing them from the flags just changed is what
    // keeps `needs_host_processor` and the emitted code the same answer.
    model.host_processor_causes = analyze(model);
}

/// A host-served `<send>` carries the `_event.invokeid` current when it
/// executes (`HostSendRequest.invoke_id`, SCE_MESH.md §mesh-10.7), so a
/// machine with one reads that field of every event it processes — the fact
/// the backends that keep it only on demand (`needs_event_invokeid`) are
/// told, as they are told by a document that names `_event.invokeid`.
///
/// Runs after the declaration is applied and after Mesh sends are lowered,
/// the two points at which a send becomes host-served.
fn record_host_sends_read_invokeid(model: &mut SCXMLModel) {
    if any_action(model, &mut |action| action.send_type_host_served) {
        model.needs_event_invokeid = true;
    }
}

/// The most host-run invocations this machine can have in flight at once.
///
/// §scxml-6.4: an `<invoke>` runs while its state is active and is cancelled
/// when the state exits, and a state is in the configuration at most once, so
/// one element is at most one invocation. The count that can be live together
/// is therefore the configuration's: a state's own host-served invokes plus,
/// below it, the SUM over a `<parallel>`'s regions (all active together) or
/// the MAX over a compound state's children (one at a time). The document's
/// top level is exclusive like a compound state.
///
/// A backend holding the started set in fixed storage sizes it against this,
/// so a ceiling too small for the document is a build error instead of a
/// cancel that silently never reaches the host. Counting every site instead
/// would refuse documents whose invocations can never overlap.
pub fn host_invocation_peak(model: &SCXMLModel) -> usize {
    fn peak(model: &SCXMLModel, state_id: &str) -> usize {
        let Some(state) = model.states.get(state_id) else {
            return 0;
        };
        let own = state
            .invokes
            .iter()
            .filter(|i| matches!(i, Invoke::Unsupported(info) if info.host_served))
            .count();
        let children = state.children.iter().map(|c| peak(model, c));
        own + if state.is_parallel {
            children.sum()
        } else {
            children.max().unwrap_or(0)
        }
    }
    model
        .states
        .iter()
        .filter(|(_, s)| s.parent.is_none())
        .map(|(id, _)| peak(model, id))
        .max()
        .unwrap_or(0)
}

/// Whether `action` is a `<send>` over the BasicHTTP Event I/O Processor that
/// names a target to post to (§scxml-C-2): the one built-in processor whose
/// act a backend performs itself rather than hands to the host.
///
/// A send with neither `target` nor `targetexpr` is the error
/// `error.communication` (test 577) and posts nothing; one whose `typeexpr`
/// chooses the processor at run time is not decided here.
fn is_basic_http_send(action: &Action) -> bool {
    action.action_type == "send"
        && action.typeexpr.is_empty()
        && action.send_type == BASIC_HTTP_EVENT_PROCESSOR_TYPE
        && (!action.target.is_empty() || !action.targetexpr.is_empty())
}

/// Whether `action` is a host-served `<send>` the engine must WAIT before
/// performing (§scxml-6.2.4).
///
/// The delay forms are read the way the templates read them: a literal
/// `delay`, its parsed `delay_us`, or a `delayexpr` whose value is not
/// known until the send runs. A `delayexpr` counts even though it may
/// evaluate to zero — the storage has to exist before the answer does.
///
/// With `dynamic_mesh`, a `<send targetexpr>` that may name a Mesh peer
/// counts too: the send templates' dynamic Mesh branch hands it to the same
/// host arm, which waits on the same queue.
///
/// So does a BasicHTTP send (§scxml-C-2): a delay is a property of the send
/// and not of the processor it named (§scxml-6.2.4), and a backend whose
/// queue entry is a fixed-size struct holds the request the deadline will
/// POST in the same slot a host-served one uses.
fn is_delayed_host_send(action: &Action, dynamic_mesh: bool) -> bool {
    (action.send_type_host_served
        || is_basic_http_send(action)
        || (dynamic_mesh && may_name_a_mesh_peer(action)))
        && (!action.delayexpr.is_empty()
            || action.delay_us > 0
            || (!action.delay.is_empty() && action.delay != "0s" && action.delay != "0ms"))
}

/// Set [`SCXMLModel::has_delayed_host_send`] and
/// [`SCXMLModel::delayed_host_send_max_params`] from the claimed sends.
///
/// Runs after [`claim_action`] rather than beside it, because until the
/// declaration is applied every one of these sends is a refusal and a
/// refusal has no delay to honour.
pub(crate) fn record_delayed_host_sends(model: &mut SCXMLModel, dynamic_mesh: bool) {
    let mut found = false;
    let mut max_params = 0usize;
    let mut visit = |action: &Action| {
        if is_delayed_host_send(action, dynamic_mesh) {
            found = true;
            // §scxml-5.10: the host receives the namelist pairs as well as
            // the `<param>` ones, so both count toward the slot's width.
            let pairs = action.params.len() + action.namelist.split_whitespace().count();
            max_params = max_params.max(pairs);
        }
    };
    walk_model_actions(model, &mut |_state, action| visit(action));
    model.has_delayed_host_send = found;
    model.delayed_host_send_max_params = max_params;
}

/// Apply `visit` to every action in `actions` and to everything nested
/// inside them.
///
/// The same recursion [`claim_action`] makes, for the same reason: a
/// `<send>` inside `<if>` / `<foreach>` is as real as a top-level one, and
/// a walk that missed it would leave the C11 entry without the storage
/// that send needs.
fn walk_actions(actions: &[Action], visit: &mut impl FnMut(&Action)) {
    for action in actions {
        visit(action);
        for block in action.nested_blocks() {
            walk_actions(block.actions, visit);
        }
    }
}

/// Apply `visit` to every action every state of `model` runs — its
/// transitions', its `<onentry>` / `<onexit>` blocks', its initial
/// transition's and each of its histories' default transition's
/// ([`SCXMLModel::content_blocks`]) — with the id of the state it is written
/// in, nesting included ([`walk_actions`]).
pub fn walk_model_actions(model: &SCXMLModel, visit: &mut impl FnMut(&str, &Action)) {
    for block in model.content_blocks() {
        walk_actions(block.actions(), &mut |action| visit(block.state, action));
    }
}

/// The `<send type>` a Mesh send is lowered to on every backend whose Mesh
/// router is a host processor (SCE_MESH.md §mesh-18.4) — every backend but
/// C++, whose generated `TransportRouter` takes the send through its own
/// mesh-send hook.
pub const MESH_PROCESSOR_TYPE: &str = "sce:mesh";

/// The `<invoke type>` a Mesh request is served under on the same backends
/// (SCE_MESH.md §9.5, §mesh-19): the type the author wrote, run by the
/// host's router instead of a generated one.
pub const MESH_RPC_INVOKE_TYPE: &str = "sce:mesh-rpc";

/// The `<param>` a lowered Mesh request carries its envelope `type` in —
/// the name the author wrote it under, which the parser took out of the
/// payload and the lowering puts back for the router.
pub const MESH_EVENT_PARAM: &str = "_mesh_event";

/// The `<param>` a lowered Mesh request carries its deadline in. Not
/// [`HOST_INVOKE_DEADLINE_PARAM`]: that one the engine arms itself, and a
/// Mesh request's deadline belongs to the router, which alone can tell a
/// peer that has not answered from one that cannot be reached (§10.7).
pub const MESH_DEADLINE_PARAM: &str = "_mesh_deadline_ms";

/// The peer a `<send target>` names, when it names one: `#` followed by at
/// least one character, where `#_` stays reserved for the targets
/// §scxml-6.2.4 defines (`#_internal`, `#_parent`, `#_<invokeid>`, ...).
///
/// The build's copy of the predicate the C++ core's `SendHelper::isMeshTarget`
/// and the Rust and Kotlin cores' `mesh_peer` apply at run time. Every copy
/// reads `tests/mesh/mesh_target_cases.json`, so a target one of them routes
/// over Mesh is one they all do.
pub fn mesh_peer(target: &str) -> Option<&str> {
    target
        .strip_prefix('#')
        .filter(|peer| !peer.is_empty() && !peer.starts_with('_'))
}

/// For whom an address of an instance says it was given (docs/adr/0116, the
/// amendment of 2026-12-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GivenFor<'a> {
    /// It does not say.
    Unsaid,
    /// `;for=nobody`: whoever stands there for nobody.
    Nobody,
    /// `;for=<tag>`: one person, by the 22 characters of their tag.
    Person(&'a str),
}

/// The instance an address `mesh://<machine>/<instance>` names (docs/adr/0113,
/// D2), as the name `<machine>/<instance>` a router binds it under, and for
/// whom it says it was given: a machine name that is a path segment as it
/// stands (RFC 3986's unreserved characters), an instance id (1 to 64 of
/// `A-Z a-z 0-9 . _ -`), and after them nothing, `;for=nobody`, or `;for=` and
/// a tag, which is base64url of 16 bytes in its one spelling.
///
/// The build's copy of the Rust core's `instance_address`, held to the same
/// table's `instance` and `for` columns (`tests/mesh/mesh_target_cases.json`).
/// Only the Rust host core routes it ([`serves_instance_origins`]); every other
/// backend refuses a document that writes one.
pub fn instance_address(target: &str) -> Option<(&str, GivenFor<'_>)> {
    let named = target.strip_prefix("mesh://")?;
    let (name, given_for) = match named.split_once(";for=") {
        None => (named, GivenFor::Unsaid),
        Some((name, "nobody")) => (name, GivenFor::Nobody),
        Some((name, tag)) => {
            let spelled = tag.len() == 22
                && tag
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                && tag.ends_with(['A', 'Q', 'g', 'w']);
            if !spelled {
                return None;
            }
            (name, GivenFor::Person(tag))
        }
    };
    instance_name(name).map(|name| (name, given_for))
}

/// The most bytes an address of an instance of `machine` has that says for whom
/// it was given: `mesh://`, the machine's name, `/`, an id of 64 bytes, which the
/// instance chooses, `;for=` and a tag of 22 ([`instance_address`]).
pub fn longest_instance_address(machine: &str) -> usize {
    machine.len() + "mesh://".len() + "/".len() + 64 + ";for=".len() + 22
}

/// The instance an address names, whoever it was given for
/// ([`instance_address`]).
pub fn instance_origin(target: &str) -> Option<&str> {
    instance_address(target).map(|(name, _)| name)
}

/// `name` where it is `<machine>/<instance>` ([`instance_address`]).
fn instance_name(name: &str) -> Option<&str> {
    let (machine, instance) = name.split_once('/')?;
    let segment = |text: &str, also: &[u8]| {
        text.bytes()
            .all(|b| b.is_ascii_alphanumeric() || also.contains(&b))
    };
    let machine_ok = !machine.is_empty() && segment(machine, b"-._~");
    let instance_ok = (1..=64).contains(&instance.len()) && segment(instance, b"._-");
    (machine_ok && instance_ok).then_some(name)
}

/// The machine whose instances the `sce:targets` entry `mesh://<machine>/{instance}` admits
/// (docs/adr/0113, D2, amended): a route over every origin of an instance of the open machine
/// `<machine>`, written as an RFC 6570 URI template of one variable, `{instance}`, that expands
/// to an instance id. A computed target is held to it when it is that machine's name and an
/// instance id ([`instance_origin`]); an instance is no value a document can list, since the set
/// is open. `None` for an entry of any other form.
pub fn instance_route(entry: &str) -> Option<&str> {
    let machine = entry
        .strip_prefix("mesh://")?
        .strip_suffix(INSTANCE_ROUTE_VARIABLE)?
        .strip_suffix('/')?;
    let segment = !machine.is_empty()
        && machine
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b));
    segment.then_some(machine)
}

/// The one variable of an `sce:targets` route over the instances of an open machine
/// ([`instance_route`]).
pub const INSTANCE_ROUTE_VARIABLE: &str = "{instance}";

/// Whether `language`'s Mesh core routes the origin of an instance of an open
/// machine (docs/adr/0113, D2 and D7): the Rust host core, the one core that
/// serves an open machine.
pub fn serves_instance_origins(language: Language) -> bool {
    matches!(language, Language::Rust)
}

/// Whether `action` is a `<send>` to the origin of an instance of an open
/// machine the build can see as one: a literal `target="mesh://<machine>/<instance>"`
/// ([`instance_origin`]) through the SCXML Event I/O Processor, with no
/// `typeexpr` or `targetexpr` that could make it something else.
pub fn is_static_instance_send(action: &Action) -> bool {
    action.action_type == "send"
        && action.targetexpr.is_empty()
        && action.typeexpr.is_empty()
        && (action.send_type.is_empty() || action.send_type == SCXML_EVENT_PROCESSOR_TYPE)
        && instance_origin(&action.target).is_some()
}

/// Whether `action` is a `<send>` whose `targetexpr` may name a Mesh peer once
/// evaluated: the send templates' dynamic Mesh branch (SCE_MESH.md §mesh-19)
/// asks the evaluated target, and the machine needs the host-send surface
/// for the branch to call.
///
/// Also the C++ generated router's question (`mesh::topology`), which spreads
/// such a send over the declared bindings: one predicate, so the host routers
/// and the generated router agree on which sends may name a peer.
pub fn may_name_a_mesh_peer(action: &Action) -> bool {
    action.action_type == "send"
        && !action.targetexpr.is_empty()
        && action.typeexpr.is_empty()
        && !action.send_type_host_served
        && !action.send_type_unsupported
        && (action.send_type.is_empty() || action.send_type == SCXML_EVENT_PROCESSOR_TYPE)
}

/// Whether `language`'s send templates carry the dynamic Mesh branch: every
/// backend §mesh-19 lowers for, which is every one but C++ (whose generated
/// `TransportRouter` takes a Mesh send through its own hook).
///
/// C11 included. Its host registry is emitted only for a machine that serves
/// a host type, so this puts one in every C11 machine with a `targetexpr` that
/// could name a peer — and that is the price of the document meaning the
/// same thing on C11 as elsewhere: without the branch, a `targetexpr` naming a
/// peer reaches no router on C11 and the router on every other engine.
fn routes_dynamic_mesh(language: Language) -> bool {
    routes_mesh_through_host(language)
}

/// Whether `action` is a `<send>` to a Mesh peer that the build can see as
/// one: a literal `target` naming a peer, through the SCXML Event I/O
/// Processor (written or defaulted), with no `typeexpr` or `targetexpr` that
/// could make it something else at run time.
pub fn is_static_mesh_send(action: &Action) -> bool {
    action.action_type == "send"
        && action.targetexpr.is_empty()
        && action.typeexpr.is_empty()
        && (action.send_type.is_empty() || action.send_type == SCXML_EVENT_PROCESSOR_TYPE)
        && mesh_peer(&action.target).is_some()
}

/// Whether `language` delivers Mesh traffic through a host-registered router
/// rather than a generated one: exactly when its embedded tree carries no
/// `templates/mesh/<lang>/` to generate one from.
///
/// Derived from the tree rather than naming C++, so a backend has one route
/// by construction — a generated router appearing for it is what moves it
/// off the host's, and SCE_MESH.md §9.5's table is held to the same answer.
pub fn routes_mesh_through_host(language: Language) -> bool {
    !crate::mesh_route::mesh_templates_exist_for(language)
}

/// Whether a machine generated for `language` needs its host to register a
/// Mesh router: it sends to a peer or requests one, and the peer is reached
/// through the host.
///
/// Published on the manifest beside `needs_host_processor`, so a host learns
/// from the build — not from a first `error.execution` — that this machine
/// talks to other machines.
pub fn needs_mesh_router(model: &SCXMLModel, language: Language) -> bool {
    routes_mesh_through_host(language) && talks_to_a_mesh_peer(model)
}

/// Whether `model` sends to a Mesh peer the build can see or requests one
/// (`<invoke type="sce:mesh-rpc">`) — the document fact
/// [`needs_mesh_router`] qualifies by language. One router serves both.
pub fn talks_to_a_mesh_peer(model: &SCXMLModel) -> bool {
    sends_to_a_mesh_peer(model) || model.has_mesh_rpc_invoke()
}

/// Whether any `<send>` in `model` names a Mesh peer the build can see, a
/// `#peer` or the origin of an instance (docs/adr/0113, D2) — the document fact
/// [`needs_mesh_router`] qualifies by language.
pub fn sends_to_a_mesh_peer(model: &SCXMLModel) -> bool {
    any_action(model, &mut |action| {
        is_static_mesh_send(action) || is_static_instance_send(action)
    })
}

/// What a session running `model` asks of Mesh: whether the document talks
/// to a peer itself, and what each of its `<invoke type="scxml">` sites starts
/// (SCE_MESH.md, "Child Sessions in Mesh").
pub fn child_mesh(model: &SCXMLModel) -> crate::model::ChildMesh {
    crate::model::ChildMesh {
        talks: talks_to_a_mesh_peer(model),
        sites: child_mesh_sites(model),
    }
}

/// Every `<invoke type="scxml">` of `model`, static or hybrid, in document
/// order, with what its child asks of Mesh as the parse read it from the
/// child's document: over every candidate for a hybrid `<invoke>`, since the
/// build cannot know which the value will name.
///
/// A site whose child the build could not read asks nothing: the build has
/// no document to read a peer from, and the child is held by its own run.
pub fn child_mesh_sites(model: &SCXMLModel) -> Vec<crate::model::ChildMeshSite> {
    let mut states: Vec<&State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    let mut sites = Vec::new();
    for state in states {
        for invoke in &state.invokes {
            let (common, documents, child) = match invoke {
                Invoke::Scxml(info) => {
                    // A child written inline is named by no document: its
                    // `src` is the `#<synth>` reference the parse rewrote it
                    // to, and its document stem is empty.
                    let document = if info.inline_child.is_some() {
                        String::new()
                    } else {
                        info.common.child_name.clone()
                    };
                    (&info.common, vec![document], info.common.child_mesh.clone())
                }
                Invoke::Hybrid(info) => {
                    let mut child = info.common.child_mesh.clone();
                    for candidate in &info.candidates {
                        child.merge(&candidate.child_mesh);
                    }
                    let documents = info
                        .candidates
                        .iter()
                        .map(|candidate| candidate.stem.clone())
                        .collect();
                    (&info.common, documents, child)
                }
                Invoke::MeshRpc(_) | Invoke::Unsupported(_) => continue,
            };
            sites.push(crate::model::ChildMeshSite {
                invoke_id: common.base.invoke_id.clone(),
                literal_id: !common.base.id_generated && common.base.idlocation.is_empty(),
                documents,
                child,
            });
        }
    }
    sites
}

/// `model` as `language` renders it: on a backend whose Mesh router is a host
/// processor, the Mesh constructs become the host-served forms every backend
/// already carries — [`lower_mesh_sends`] for `<send target="#peer">` and
/// [`lower_mesh_invokes`] for `<invoke type="sce:mesh-rpc">`.
///
/// Lowered per language rather than once after the parse because C++ keeps
/// its own route; the model is borrowed untouched when there is nothing to
/// lower.
pub fn lower_mesh(model: &SCXMLModel, language: Language) -> Cow<'_, SCXMLModel> {
    let sends = carry_child_mesh_routers(lower_mesh_sends(model, language), language);
    if !routes_mesh_through_host(language) || !model.has_mesh_rpc_invoke() {
        return sends;
    }
    let mut lowered = sends.into_owned();
    lower_mesh_invokes(&mut lowered);
    Cow::Owned(lowered)
}

/// On C11, a machine one of whose `<invoke>` sites starts a child that needs a
/// Mesh router (SCE_MESH.md, Child Sessions in Mesh) carries the host registry
/// even when it sends to no peer itself: the factory of its children's routers
/// is held in that registry, which the host hands the machine when it starts
/// it, so the children of the initial configuration, started inside `_init`,
/// are asked too. The registry is emitted only for a machine whose host types
/// name one, so the type its children's routers stand for is recorded on the
/// lowered copy, as a lowered send records it.
fn carry_child_mesh_routers(model: Cow<'_, SCXMLModel>, language: Language) -> Cow<'_, SCXMLModel> {
    let carries = model
        .host_processor_types
        .iter()
        .any(|t| t == MESH_PROCESSOR_TYPE);
    if !matches!(language, Language::C11)
        || carries
        || !child_mesh_sites(&model)
            .iter()
            .any(|site| site.child.needs_router())
    {
        return model;
    }
    let mut lowered = model.into_owned();
    lowered
        .host_processor_types
        .push(MESH_PROCESSOR_TYPE.to_string());
    Cow::Owned(lowered)
}

/// Every `<send target="#peer">` in `model` as a host-served `sce:mesh` send.
///
/// The send templates already carry a host-served send the whole way — its
/// arguments evaluated once, its `_event.data` as a local delivery would have
/// had it, its delay honoured and its `<cancel>` reached — so a Mesh send
/// is one more of them rather than a second path.
fn lower_mesh_sends(model: &SCXMLModel, language: Language) -> Cow<'_, SCXMLModel> {
    let dynamic = routes_dynamic_mesh(language) && any_action(model, &mut may_name_a_mesh_peer);
    let lowers = routes_mesh_through_host(language) && sends_to_a_mesh_peer(model);
    if !lowers && !dynamic {
        return Cow::Borrowed(model);
    }
    let mut lowered = model.clone();
    visit_actions_mut(&mut lowered, &mut |action| {
        // docs/adr/0113, D2: the origin of an instance is a Mesh target on a
        // core that serves an open machine; every other backend refuses the
        // document before it renders (`generator`).
        if is_static_mesh_send(action) || is_static_instance_send(action) {
            action.send_type = MESH_PROCESSOR_TYPE.to_string();
            action.send_type_unsupported = false;
            action.send_type_host_served = true;
        }
    });
    // The host serves this type for this machine, so it is one of the host's
    // types exactly as a declared one is: every template that emits the
    // host-send surface — the C11 registry, its `perform_host_send` and its
    // registration entry points — is gated on this list, and a lowered send
    // with no surface behind it does not compile. Recorded on the lowered
    // copy only, so the manifest still echoes what the host declared.
    if !lowered
        .host_processor_types
        .iter()
        .any(|t| t == MESH_PROCESSOR_TYPE)
    {
        lowered
            .host_processor_types
            .push(MESH_PROCESSOR_TYPE.to_string());
    }
    // A delayed Mesh send waits on the delayed-send queue as any delayed
    // host-served send does, so the queue's storage is sized with it — a
    // delayed `targetexpr` the dynamic branch may hand the host included.
    record_delayed_host_sends(&mut lowered, dynamic);
    record_host_sends_read_invokeid(&mut lowered);
    // A `targetexpr` that names a Mesh peer at run time reaches the same host
    // arm, which reads the same invokeid.
    if dynamic {
        lowered.needs_event_invokeid = true;
    }
    Cow::Owned(lowered)
}

/// Every `<invoke type="sce:mesh-rpc">` in `model` as a host-served invoke of
/// the same type, run by the router the host registers through the
/// runtime's mesh-rpc door (SCE_MESH.md §mesh-19).
///
/// The host-invoke templates already carry an invocation the whole way —
/// started at the end of the macrostep that entered its state, its request
/// evaluated once, cancelled when the state exits, and ended by exactly one
/// `done.invoke.<id>` or `error.invoke.<id>` — so a Mesh request is one more
/// of them. The two envelope fields the parser took out of the payload go
/// back in as the reserved literal `<param>`s the router reads, ahead of the
/// author's own; the target travels as `src`, or as `srcexpr` evaluated
/// when the invocation starts.
///
/// What this costs the machine is already on the model: analysis registers
/// the events a Mesh request raises and counts what its request evaluates
/// (`MeshRpcRequestExpr`, `MeshRpcSrcExpr`), so none of it is re-derived.
fn lower_mesh_invokes(model: &mut SCXMLModel) {
    for state in model.states.values_mut() {
        for invoke in &mut state.invokes {
            if let Invoke::MeshRpc(info) = invoke {
                *invoke = Invoke::Unsupported(host_served_mesh_request(info));
            }
        }
    }
    model.refresh_invokes_view();
    // Recorded on the lowered copy only, as `lower_mesh_sends` records
    // `sce:mesh`: the C11 invoker registry and its entry points are gated on
    // this list, and the manifest still echoes what the host declared.
    if !model
        .host_invoker_types
        .iter()
        .any(|t| t == MESH_RPC_INVOKE_TYPE)
    {
        model
            .host_invoker_types
            .push(MESH_RPC_INVOKE_TYPE.to_string());
    }
}

/// One Mesh request as the host-served invoke [`lower_mesh_invokes`] makes it.
fn host_served_mesh_request(
    info: &crate::model::MeshRpcInvokeInfo,
) -> crate::model::UnsupportedInvokeInfo {
    use crate::model::{MeshRpcTarget, Param, UnsupportedInvokeInfo};
    let literal = |name: &str, value: String| Param {
        name: name.to_string(),
        expr: quote_literal(&value),
        is_static_literal: true,
        static_value: value,
        envelope_metadata: true,
        source_location: info.base.source_location.clone(),
        ..Param::default()
    };
    let mut base = info.base.clone();
    let mut params = vec![literal(MESH_EVENT_PARAM, info.mesh_event.clone())];
    if let Some(deadline_ms) = info.deadline_ms {
        params.push(literal(MESH_DEADLINE_PARAM, deadline_ms.to_string()));
    }
    params.append(&mut base.params);
    base.params = params;
    let (src, srcexpr) = match &info.target {
        MeshRpcTarget::Src { src } => (src.clone(), String::new()),
        MeshRpcTarget::SrcExpr { srcexpr } => (String::new(), srcexpr.clone()),
    };
    UnsupportedInvokeInfo {
        base,
        invoke_type: MESH_RPC_INVOKE_TYPE.to_string(),
        src,
        srcexpr,
        host_served: true,
        ..UnsupportedInvokeInfo::default()
    }
}

/// `value` as a string literal of the data model, written by the one
/// ECMAScript quoter, so the parser's literal reader decodes it back to
/// `value` whatever quotes and backslashes it holds (the quoter this replaced
/// chose the quote `value` did not contain, which held only while it did not
/// contain both, or a backslash).
fn quote_literal(value: &str) -> String {
    crate::literal_escape::ecmascript_string_literal(value)
}

/// Whether `pred` holds for any action in `model`, nested ones included.
fn any_action(model: &SCXMLModel, pred: &mut impl FnMut(&Action) -> bool) -> bool {
    let mut found = false;
    walk_model_actions(model, &mut |_, action| found |= pred(action));
    found
}

/// Apply `visit` to every action in `model` and everything nested inside it.
pub(crate) fn visit_actions_mut(model: &mut SCXMLModel, visit: &mut impl FnMut(&mut Action)) {
    fn walk(actions: &mut [Action], visit: &mut impl FnMut(&mut Action)) {
        for action in actions {
            visit(action);
            for block in action.nested_blocks_mut() {
                walk(block, visit);
            }
        }
    }
    for mut block in model.content_blocks_mut() {
        walk(block.actions(), visit);
    }
}

/// Move one `<send>` from "refused" to "dispatched to the host", if the
/// declaration names its type.
///
/// Reached through [`visit_actions_mut`], which recurses for the reason
/// [`collect_action_causes`] does: a `<send>` nested in `<if>` /
/// `<foreach>` must be claimed by a declaration exactly as a top-level one
/// is, or the same document delivers in one position and refuses in the
/// other.
fn claim_action(action: &mut Action, types: &[String]) {
    if action.send_type_unsupported && types.iter().any(|t| t == &action.send_type) {
        action.send_type_unsupported = false;
        action.send_type_host_served = true;
    }
}

fn collect_state_causes(state_id: &str, state: &State, out: &mut Vec<HostProcessorCause>) {
    for invoke in &state.invokes {
        collect_invoke_causes(state_id, invoke, out);
    }
}

/// Recurse through the containers that hold executable content, so a
/// `<send>` nested in `<if>` / `<foreach>` is reported like a top-level
/// one. A walk that only read the block's own actions would report the
/// flat case and stay silent on the nested one — the same document,
/// two answers.
fn collect_action_causes(state_id: &str, action: &Action, out: &mut Vec<HostProcessorCause>) {
    if action.send_type_unsupported {
        out.push(HostProcessorCause::new(
            HostProcessorCauseKind::SendType {
                state_id: state_id.to_string(),
                processor_type: action.send_type.clone(),
            },
            action.source_location.as_ref(),
        ));
    }
    // Taken from `Action::nested_blocks` rather than matched on
    // `action_type`, so a container added to the model is walked by
    // default — the failure mode of the other spelling is silence. This
    // walk used to chain the four fields by hand, which got the default
    // right for the containers it knew and no others.
    for block in action.nested_blocks() {
        for nested in block.actions {
            collect_action_causes(state_id, nested, out);
        }
    }
}

fn collect_invoke_causes(state_id: &str, invoke: &Invoke, out: &mut Vec<HostProcessorCause>) {
    // §scxml-6.4.1: an `<invoke>` naming a type the platform does not
    // support raises `error.execution` and starts no child. The parser
    // already classified this site into `Invoke::Unsupported` so the
    // runtime observable exists; reading that classification here is what
    // gives the build one too.
    let Invoke::Unsupported(info) = invoke else {
        return;
    };
    // A declared invoker means the host runs this one, so there is no
    // longer a site with no path — which is what this list reports.
    if info.host_served {
        return;
    }
    out.push(HostProcessorCause::new(
        HostProcessorCauseKind::InvokeType {
            state_id: state_id.to_string(),
            invoke_id: info.base.invoke_id.clone(),
            processor_type: info.invoke_type.clone(),
        },
        info.base.source_location.as_ref(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    fn parse(scxml: &str) -> SCXMLModel {
        SCXMLParser::new().parse_string(scxml, "test").unwrap()
    }

    /// C11 keeps the factory of children's Mesh routers in the host registry,
    /// so a machine whose child talks to a peer carries one even when it sends
    /// to none itself (SCE_MESH.md, Child Sessions in Mesh); the other backends
    /// keep it on the engine and are left as they were, and a machine whose
    /// child talks to nobody carries nothing new.
    #[test]
    fn a_c11_machine_whose_child_talks_carries_the_registry_its_factory_is_kept_in() {
        let child = |body: &str| {
            parse(&doc(&format!(
                r#"<state id="s"><invoke type="scxml" id="list"><content>
                     <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c">
                       <state id="c">{body}</state>
                     </scxml></content></invoke></state>"#
            )))
        };
        let talking = child(r##"<onentry><send target="#server" event="hello"/></onentry>"##);
        assert_eq!(
            lower_mesh(&talking, Language::C11).host_processor_types,
            [MESH_PROCESSOR_TYPE]
        );
        assert!(lower_mesh(&talking, Language::Rust)
            .host_processor_types
            .is_empty());
        let quiet = child("");
        assert!(lower_mesh(&quiet, Language::C11)
            .host_processor_types
            .is_empty());
    }

    /// tests/mesh/mesh_target_cases.json: the table every copy of the
    /// mesh-target predicate reads.
    #[test]
    fn a_mesh_peer_is_read_by_the_shared_table() {
        let table: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/mesh/mesh_target_cases.json"))
                .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        assert!(cases.len() >= 10, "the table lost cases: {}", cases.len());
        for case in cases {
            let target = case["target"].as_str().expect("a target is a string");
            assert_eq!(mesh_peer(target), case["peer"].as_str(), "{target:?}");
        }
    }

    /// tests/mesh/mesh_target_cases.json, its `instance` and `for` columns: the
    /// address of an instance of an open machine is read as the Rust core reads it
    /// (docs/adr/0113, D2; docs/adr/0116), and no `#peer` is one. Red if the build's copy reads
    /// another form than the table's.
    #[test]
    fn an_instance_origin_is_read_by_the_shared_table() {
        let table: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/mesh/mesh_target_cases.json"))
                .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        let mut named = 0;
        for case in cases {
            let target = case["target"].as_str().expect("a target is a string");
            let expected = case.get("instance").and_then(serde_json::Value::as_str);
            named += usize::from(expected.is_some());
            assert_eq!(instance_origin(target), expected, "{target:?}");
            let given_for = match instance_address(target) {
                None | Some((_, GivenFor::Unsaid)) => None,
                Some((_, GivenFor::Nobody)) => Some("nobody"),
                Some((_, GivenFor::Person(tag))) => Some(tag),
            };
            assert_eq!(
                given_for,
                case.get("for").and_then(serde_json::Value::as_str),
                "{target:?}"
            );
        }
        assert!(named >= 2, "the table lost its instance cases: {named}");
    }

    /// docs/adr/0113, D2 (amended): `mesh://<machine>/{instance}` is one `sce:targets` route
    /// over every instance of `<machine>`, and an instance's origin is a target the SCXML Event
    /// I/O Processor addresses. Red if the template form, or the origin, is read otherwise.
    #[test]
    fn an_instance_route_names_its_machine_and_an_origin_is_addressed() {
        assert_eq!(instance_route("mesh://phone/{instance}"), Some("phone"));
        for entry in [
            "mesh://phone/a1",
            "mesh:///{instance}",
            "mesh://ph one/{instance}",
            "mesh://phone/{id}",
            "#phone",
        ] {
            assert_eq!(instance_route(entry), None, "{entry}");
        }
        assert!(!is_unsupported_scxml_target("mesh://phone/a1"));
        assert!(is_unsupported_scxml_target("mesh://phone"));
        assert!(is_unsupported_scxml_target("mesh://phone/{instance}"));
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a location is the SCXML
    /// processor's own address, so one that names no session, its id empty or
    /// not UTF-8, is a target the processor cannot dispatch to and not one it
    /// does not support. Red if the bare prefix is refused as unaddressable.
    #[test]
    fn a_location_naming_no_session_is_still_an_address() {
        for target in [
            "sce://scxml/",
            "sce://scxml/%FF",
            "sce://scxml/other",
            "#_scxml_",
            "#_scxml_x",
        ] {
            assert!(!is_unsupported_scxml_target(target), "{target}");
        }
        assert!(is_unsupported_scxml_target("sce://other/x"));
    }

    /// The longest address is one that is read as an address, and none is longer.
    /// Red if the count leaves out a part of it.
    #[test]
    fn the_longest_address_of_an_instance_is_one() {
        let longest = format!("mesh://phone/{};for={}A", "i".repeat(64), "t".repeat(21));
        assert!(matches!(
            instance_address(&longest),
            Some((_, GivenFor::Person(_)))
        ));
        assert_eq!(longest.len(), longest_instance_address("phone"));
        let longer = format!("mesh://phone/{};for={}A", "i".repeat(65), "t".repeat(21));
        assert_eq!(instance_address(&longer), None);
    }

    /// docs/adr/0113, D2: a literal `<send target="mesh://<machine>/<instance>">`
    /// is a Mesh send the build can see, lowered to the host's router as a
    /// `#peer` is. Red if the build reads only the `#peer` form.
    #[test]
    fn a_literal_instance_origin_is_lowered_as_a_mesh_send() {
        let model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s">
                   <onentry><send target="mesh://phone/a1" event="pong"/></onentry>
                 </state>
               </scxml>"##,
        );
        assert!(sends_to_a_mesh_peer(&model));
        assert!(needs_mesh_router(&model, Language::Rust));
        let lowered = lower_mesh(&model, Language::Rust);
        let mut types = Vec::new();
        walk_model_actions(&lowered, &mut |_, action| {
            if action.action_type == "send" {
                types.push(action.send_type.clone());
            }
        });
        assert_eq!(types, [MESH_PROCESSOR_TYPE]);
    }

    /// tests/fixtures/host_processor/reserved_type_cases.json: the table every copy
    /// of the reserved-type rule reads, at build time and at run time.
    #[test]
    fn a_reserved_type_is_read_by_the_shared_table() {
        let table: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/host_processor/reserved_type_cases.json"
        ))
        .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        assert!(cases.len() >= 10, "the table lost cases: {}", cases.len());
        for case in cases {
            let name = case["type"].as_str().expect("a type is a string");
            let reserved = case["reserved"].as_bool().expect("reserved is a bool");
            assert_eq!(is_reserved_type(name), reserved, "{name:?}");
        }
    }

    /// Every send the lowering must reach and every one it must leave.
    const MESH_SENDS: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
        datamodel="ecmascript" initial="s">
      <datamodel><data id="t" expr="'#hmi'"/></datamodel>
      <state id="s">
        <onentry>
          <send event="plain" target="#hmi"/>
          <send event="typed" target="#hmi" type="http://www.w3.org/TR/scxml/#SCXMLEventProcessor"/>
          <if cond="true"><send event="nested" target="#hmi"/></if>
          <send event="parent" target="#_parent"/>
          <send event="dynamic" targetexpr="t"/>
          <send event="typedexpr" target="#hmi" typeexpr="'x'"/>
          <send event="http" target="#hmi" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"/>
        </onentry>
      </state>
    </scxml>"##;

    fn sends(model: &SCXMLModel) -> Vec<(String, String, bool)> {
        let mut out = Vec::new();
        any_action(model, &mut |a: &Action| {
            if a.action_type == "send" {
                out.push((
                    a.event.clone(),
                    a.send_type.clone(),
                    a.send_type_host_served,
                ));
            }
            false
        });
        out.sort();
        out
    }

    #[test]
    fn a_static_peer_send_is_lowered_to_the_mesh_router_and_nothing_else_is() {
        let model = parse(MESH_SENDS);
        assert!(needs_mesh_router(&model, Language::Rust));
        let lowered = lower_mesh_sends(&model, Language::Rust);
        let mesh: Vec<_> = sends(&lowered)
            .into_iter()
            .filter(|(_, ty, served)| ty == MESH_PROCESSOR_TYPE && *served)
            .map(|(event, _, _)| event)
            .collect();
        assert_eq!(mesh, ["nested", "plain", "typed"]);
        // Every other send is exactly what the parse made of it.
        let untouched = |m: &SCXMLModel| {
            sends(m)
                .into_iter()
                .filter(|(event, _, _)| !["nested", "plain", "typed"].contains(&event.as_str()))
                .collect::<Vec<_>>()
        };
        assert_eq!(untouched(&lowered), untouched(&model));
        // The lowered copy lists the type among the host's, so every template
        // gated on that list emits the host-send surface a lowered send calls
        // (the C11 registry did not, and the machine did not compile); the
        // parsed model — what the manifest echoes — is left as declared.
        assert_eq!(lowered.host_processor_types, [MESH_PROCESSOR_TYPE]);
        assert!(model.host_processor_types.is_empty());
    }

    /// A `targetexpr` that may name a peer once evaluated needs the host-send
    /// surface behind the send templates' dynamic branch, so the host serves
    /// `sce:mesh` for the machine on every backend §mesh-19 covers — C11
    /// among them, so the document means the same on C11 as elsewhere — and
    /// not on C++, whose `TransportRouter` keeps its own route. The sends are
    /// left as they were: only the evaluated target can make one a Mesh send.
    #[test]
    fn a_targetexpr_that_may_name_a_peer_needs_the_host_send_surface() {
        let model = parse(&doc(r#"<datamodel><data id="t" expr="'#hmi'"/></datamodel>
               <state id="s"><onentry><send event="e" targetexpr="t"/></onentry></state>"#));
        assert!(!needs_mesh_router(&model, Language::Python));
        for language in Language::ALL
            .iter()
            .copied()
            // C++ is left out: its `TransportRouter` keeps its own route, which
            // the assertion after this loop pins.
            .filter(|language| *language != Language::Cpp)
        {
            let lowered = lower_mesh_sends(&model, language);
            assert_eq!(
                lowered.host_processor_types,
                [MESH_PROCESSOR_TYPE],
                "{language:?}"
            );
            assert_eq!(sends(&lowered), sends(&model), "{language:?}");
        }
        assert!(
            matches!(lower_mesh_sends(&model, Language::Cpp), Cow::Borrowed(_)),
            "C++ keeps its own route"
        );
        // Every backend is on one side of this rule above: C++ alone keeps its
        // own route, and every other, a backend with no emitter yet included,
        // is served by the host. A backend with a router of its own would have
        // to be taken out of the loop above and named beside C++.
        for language in Language::ALL {
            assert_eq!(
                matches!(lower_mesh_sends(&model, *language), Cow::Borrowed(_)),
                *language == Language::Cpp,
                "{language:?}"
            );
        }
    }

    #[test]
    fn cpp_keeps_its_own_route_and_is_left_unlowered() {
        let model = parse(MESH_SENDS);
        assert!(!needs_mesh_router(&model, Language::Cpp));
        assert!(matches!(
            lower_mesh_sends(&model, Language::Cpp),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn a_document_without_a_peer_send_is_borrowed_as_it_is() {
        let model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s"><onentry><send event="e" target="#_internal"/></onentry></state>
               </scxml>"##,
        );
        assert!(!needs_mesh_router(&model, Language::Kotlin));
        assert!(matches!(
            lower_mesh_sends(&model, Language::Kotlin),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn a_delayed_peer_send_waits_on_the_delayed_send_queue() {
        let model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s"><onentry>
                   <send event="later" target="#hmi" delay="1s" namelist="x"/>
                 </onentry></state>
               </scxml>"##,
        );
        assert!(!model.has_delayed_host_send);
        let lowered = lower_mesh_sends(&model, Language::C11);
        assert!(lowered.has_delayed_host_send);
        assert_eq!(lowered.delayed_host_send_max_params, 1);
    }

    /// §scxml-6.2.4 + §scxml-C-2: a delayed BasicHTTP send waits in the queue a
    /// delayed host-served send does, whether or not the build declared a host
    /// processor — the backend whose entry is a fixed-size struct sizes the
    /// request's storage from this answer, and an undelayed or target-less
    /// BasicHTTP send owes it nothing.
    #[test]
    fn a_delayed_basichttp_send_owes_the_delayed_send_storage_without_a_declaration() {
        let analyzed = |send: &str| {
            let mut model = parse(&format!(
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" initial="s">
                     <state id="s"><onentry>{send}</onentry></state>
                   </scxml>"##
            ));
            crate::analyzer::analyze(&mut model, "basichttp.scxml");
            model
        };
        let delayed = analyzed(
            r##"<send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
                      target="http://localhost/t" event="e" delay="10ms" namelist="a b">
                  <param name="k" expr="1"/></send>"##,
        );
        assert!(delayed.has_delayed_host_send);
        assert_eq!(delayed.delayed_host_send_max_params, 3);

        let undelayed = analyzed(
            r##"<send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
                      target="http://localhost/t" event="e"/>"##,
        );
        assert!(!undelayed.has_delayed_host_send);

        let no_target = analyzed(
            r##"<send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor" event="e" delay="10ms"/>"##,
        );
        assert!(
            !no_target.has_delayed_host_send,
            "a BasicHTTP send that names no target posts nothing (test 577)"
        );
    }

    /// §mesh-19 + §scxml-6.2.4: a delayed `targetexpr` may name a peer once
    /// evaluated, and the dynamic branch then waits on the same queue a
    /// literal peer send does, so the storage exists for it too.
    #[test]
    fn a_delayed_target_expression_waits_on_the_delayed_send_queue() {
        let model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s"><onentry>
                   <send event="later" targetexpr="where" delay="10ms" namelist="x y"/>
                 </onentry></state>
               </scxml>"##,
        );
        assert!(!model.has_delayed_host_send);
        let lowered = lower_mesh_sends(&model, Language::C11);
        assert!(lowered.has_delayed_host_send);
        assert_eq!(lowered.delayed_host_send_max_params, 2);
    }

    const MESH_REQUEST: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
         <state id="s">
           <invoke id="ask" type="sce:mesh-rpc" src="#motor">
             <param name="_mesh_event" expr="'service.request.force'"/>
             <param name="_mesh_deadline_ms" expr="50"/>
             <param name="speed" expr="'3'"/>
           </invoke>
         </state>
       </scxml>"##;

    /// SCE_MESH.md §mesh-19: a Mesh request becomes the host-served invoke
    /// the host's router runs, carrying the envelope fields the parser took
    /// out of the payload back in, ahead of the author's own.
    #[test]
    fn a_mesh_request_is_lowered_to_a_host_served_invoke() {
        let model = parse(MESH_REQUEST);
        assert!(needs_mesh_router(&model, Language::Go));
        let lowered = lower_mesh(&model, Language::Go);
        assert!(
            !lowered.has_mesh_rpc_invoke(),
            "a Mesh request survived the lowering"
        );
        assert!(lowered
            .host_invoker_types
            .iter()
            .any(|t| t == MESH_RPC_INVOKE_TYPE));
        // The manifest echoes the host's declaration, not the lowering's.
        assert!(model.host_invoker_types.is_empty());
        let [Invoke::Unsupported(info)] = lowered.invokes.as_slice() else {
            panic!("expected one host-served invoke, got {:?}", lowered.invokes);
        };
        assert!(info.host_served);
        assert_eq!(info.invoke_type, MESH_RPC_INVOKE_TYPE);
        assert_eq!(info.src, "#motor");
        let params: Vec<(&str, &str, bool)> = info
            .base
            .params
            .iter()
            .map(|p| {
                (
                    p.name.as_str(),
                    p.static_value.as_str(),
                    p.is_static_literal,
                )
            })
            .collect();
        assert_eq!(
            params,
            [
                (MESH_EVENT_PARAM, "service.request.force", true),
                (MESH_DEADLINE_PARAM, "50", true),
                ("speed", "3", true),
            ]
        );
        // The engine never arms a Mesh deadline; the router keeps it.
        assert!(!lowered.has_host_invoke_deadline);
    }

    /// C++ generates its own router, which takes the request itself.
    #[test]
    fn a_mesh_request_is_left_to_the_generated_router_on_cpp() {
        let model = parse(MESH_REQUEST);
        assert!(!needs_mesh_router(&model, Language::Cpp));
        assert!(matches!(
            lower_mesh(&model, Language::Cpp),
            Cow::Borrowed(_)
        ));
    }

    /// A run-time target travels as `srcexpr`, evaluated when the invocation
    /// starts, exactly as a host-served invoke's own would be.
    #[test]
    fn a_mesh_request_to_a_run_time_target_keeps_its_expression() {
        let model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s">
                   <invoke id="ask" type="sce:mesh-rpc" srcexpr="'#' + 'motor'">
                     <param name="_mesh_event" expr="'service.request.force'"/>
                   </invoke>
                 </state>
               </scxml>"##,
        );
        let lowered = lower_mesh(&model, Language::Rust);
        let [Invoke::Unsupported(info)] = lowered.invokes.as_slice() else {
            panic!("expected one host-served invoke, got {:?}", lowered.invokes);
        };
        assert!(info.src.is_empty());
        assert_eq!(info.srcexpr, "'#' + 'motor'");
    }

    /// The build reads a deadline by the grammar every runtime reads it by,
    /// held to the same table they are.
    #[test]
    fn a_deadline_is_read_by_the_shared_table() {
        let table: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/host_processor/host_invoke_deadline_values.json"
        ))
        .expect("the table is JSON");
        let accepted = table["accepted"].as_array().expect("`accepted` is a list");
        let refused = table["refused"].as_array().expect("`refused` is a list");
        // A floor: an empty table would pass every assertion below.
        assert!(
            !accepted.is_empty() && !refused.is_empty(),
            "the table is empty"
        );
        for pair in accepted {
            let written = pair[0].as_str().expect("written is a string");
            let ms: u64 = pair[1]
                .as_str()
                .expect("ms is a string")
                .parse()
                .expect("ms is a number");
            assert_eq!(parse_deadline_ms(written), Some(ms), "{written:?}");
        }
        for written in refused {
            let written = written.as_str().expect("a refused value is a string");
            assert_eq!(parse_deadline_ms(written), None, "{written:?} was accepted");
        }
    }

    /// docs/adr/0084, D6: the Mesh request the Interpreter hands a router is the
    /// one this lowering makes for the backends that route Mesh through the
    /// host. Both are held to the Mesh rows of one table, which the
    /// Interpreter's test reads too.
    #[test]
    fn a_mesh_request_is_lowered_as_the_shared_request_table_says() {
        let table: serde_json::Value = serde_json::from_str(include_str!(
            "../tests/fixtures/host_processor/host_request_cases.json"
        ))
        .expect("the table is JSON");
        let model = parse(include_str!(
            "../tests/fixtures/host_processor/statechart_host_mesh_request.scxml"
        ));
        let lowered = lower_mesh(&model, Language::Rust);
        let rows: Vec<&serde_json::Value> = table["cases"]
            .as_array()
            .expect("`cases` is a list")
            .iter()
            .filter(|row| row.get("lowered").is_some())
            .collect();
        // A floor: a table with no Mesh row would pass every assertion below.
        assert!(rows.len() >= 2, "the table names {} Mesh rows", rows.len());
        for row in rows {
            assert_eq!(row["document"], "statechart_host_mesh_request.scxml");
            let request = &row["request"];
            let lowering = &row["lowered"];
            let id = request["invokeId"]
                .as_str()
                .expect("`invokeId` is a string");
            let info = lowered
                .invokes
                .iter()
                .find_map(|invoke| match invoke {
                    Invoke::Unsupported(info) if info.base.invoke_id == id => Some(info),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("`{id}` is no host-served invoke after the lowering"));
            assert!(info.host_served, "{id}");
            assert_eq!(
                Some(info.invoke_type.as_str()),
                request["processorType"].as_str(),
                "{id}: type"
            );
            assert_eq!(
                Some(info.src.as_str()),
                lowering["src"].as_str(),
                "{id}: src"
            );
            assert_eq!(
                Some(info.srcexpr.as_str()),
                lowering["srcexpr"].as_str(),
                "{id}: srcexpr"
            );
            let names: Vec<&str> = info.base.params.iter().map(|p| p.name.as_str()).collect();
            let expected: Vec<&str> = lowering["params"]
                .as_array()
                .expect("`params` is a list")
                .iter()
                .filter_map(|name| name.as_str())
                .collect();
            assert_eq!(names, expected, "{id}: the params in order");
            let envelope: Vec<&str> = info
                .base
                .params
                .iter()
                .filter(|p| p.envelope_metadata)
                .map(|p| p.name.as_str())
                .collect();
            let expected: Vec<&str> = lowering["envelope"]
                .as_array()
                .expect("`envelope` is a list")
                .iter()
                .filter_map(|name| name.as_str())
                .collect();
            assert_eq!(envelope, expected, "{id}: the envelope fields");
            // An envelope field is a literal the build wrote, and it is the value
            // the router receives.
            for param in info.base.params.iter().filter(|p| p.envelope_metadata) {
                assert_eq!(
                    Some(param.static_value.as_str()),
                    request["params"][param.name.as_str()][0].as_str(),
                    "{id}: {}",
                    param.name
                );
            }
        }
    }

    /// Wrap `body` in the smallest document that parses, so each test
    /// reads as the one construct it is about.
    fn doc(body: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">{body}</scxml>"#
        )
    }

    /// The peak is the configuration's, not the document's: regions of a
    /// `<parallel>` add up, siblings of a compound state do not, and an
    /// invoke the host does not serve is not counted at all. Five host sites
    /// here, of which at most three are live together.
    #[test]
    fn the_host_invocation_peak_is_the_largest_configuration() {
        let mut model = parse(&doc(r#"<state id="s" initial="p">
                 <invoke id="top" type="x-host"/>
                 <parallel id="p">
                   <state id="a"><invoke id="a1" type="x-host"/></state>
                   <state id="b"><invoke id="b1" type="x-host"/></state>
                 </parallel>
                 <state id="q">
                   <invoke id="q1" type="x-host"/>
                   <invoke id="q2" type="x-other"/>
                 </state>
               </state>
               <state id="t"><invoke id="t1" type="x-host"/></state>"#));
        assert_eq!(
            host_invocation_peak(&model),
            0,
            "nothing is host-served yet"
        );
        declare_host_surfaces(&mut model, &[], &["x-host".to_string()])
            .expect("x- is not reserved");
        // `s` + both regions of `p` = 3; `s` + `q` = 2 (q2 is not served);
        // `t` = 1.
        assert_eq!(host_invocation_peak(&model), 3);
    }

    #[test]
    fn the_two_types_the_specification_names_are_supported() {
        assert!(is_supported_send_type(SCXML_EVENT_PROCESSOR_TYPE));
        assert!(is_supported_send_type(BASIC_HTTP_EVENT_PROCESSOR_TYPE));
    }

    /// §scxml-6.2 makes an absent `type` the SCXML Event I/O Processor,
    /// so the empty string is the default and not an unknown value. Read
    /// the other way this is the false-positive guard: every `<send>`
    /// without a `type` attribute reaches this predicate, so getting it
    /// wrong would report the whole corpus.
    #[test]
    fn an_absent_type_is_the_default_processor_not_an_unknown_one() {
        assert!(is_supported_send_type(""));
        let model = parse(&doc(
            r#"<state id="s"><onentry><send event="e"/></onentry></state>"#,
        ));
        assert!(analyze(&model).is_empty());
        assert!(!needs_host_processor(&model));
    }

    /// docs/adr/0090, section 4: a written alias is read as the URI of the
    /// processor it names, so the build delivers it and the event's
    /// origintype is the URI; any other spelling is kept as written.
    #[test]
    fn a_processor_alias_is_read_as_its_type_uri() {
        assert_eq!(canonical_send_type("scxml"), SCXML_EVENT_PROCESSOR_TYPE);
        assert_eq!(
            canonical_send_type("basichttp"),
            BASIC_HTTP_EVENT_PROCESSOR_TYPE
        );
        assert_eq!(canonical_send_type(""), "");
        assert_eq!(canonical_send_type("x-example-host"), "x-example-host");
        assert_eq!(canonical_send_type("SCXML"), "SCXML");
        let model = parse(&doc(
            r#"<state id="s"><onentry><send type="scxml" event="e"/></onentry></state>"#,
        ));
        let send = &model.states["s"].on_entry_blocks[0][0];
        assert_eq!(send.send_type, SCXML_EVENT_PROCESSOR_TYPE);
        assert!(!send.send_type_unsupported);
        assert!(analyze(&model).is_empty());
    }

    #[test]
    fn a_type_outside_the_set_is_not_supported() {
        assert!(!is_supported_send_type("x-example-host"));
        // Near-misses, because a substring or prefix comparison would
        // accept these and no fixture in the corpus would notice.
        assert!(!is_supported_send_type("http://www.w3.org/TR/scxml/#"));
        assert!(!is_supported_send_type(
            "http://www.w3.org/TR/scxml/#SCXMLEventProcessorX"
        ));
    }

    #[test]
    fn an_unsupported_send_type_is_reported_with_its_state_and_uri() {
        let model = parse(&doc(
            r#"<state id="s"><onentry><send type="x-example-host" event="e"/></onentry></state>"#,
        ));
        let causes = analyze(&model);
        assert_eq!(causes.len(), 1, "{causes:?}");
        assert_eq!(
            causes[0].kind,
            HostProcessorCauseKind::SendType {
                state_id: "s".to_string(),
                processor_type: "x-example-host".to_string(),
            }
        );
        assert!(needs_host_processor(&model));
    }

    #[test]
    fn an_unsupported_invoke_type_is_reported_with_its_invoke_id() {
        let model = parse(&doc(
            r#"<state id="s"><invoke id="probe" type="x-example-host"/></state>"#,
        ));
        let causes = analyze(&model);
        assert_eq!(causes.len(), 1, "{causes:?}");
        assert_eq!(
            causes[0].kind,
            HostProcessorCauseKind::InvokeType {
                state_id: "s".to_string(),
                invoke_id: "probe".to_string(),
                processor_type: "x-example-host".to_string(),
            }
        );
    }

    /// A `<send>` inside `<if>` / `<foreach>` refuses at runtime exactly
    /// as a top-level one does, so a walk that only read the block's own
    /// actions would give the same document two answers depending on
    /// where the author put it.
    #[test]
    fn a_send_nested_in_executable_content_is_still_reported() {
        let model = parse(&doc(r#"<state id="s"><onentry>
                 <if cond="true"><send type="x-in-then" event="a"/>
                 <else/><send type="x-in-else" event="b"/></if>
                 <foreach array="xs" item="x"><send type="x-in-foreach" event="c"/></foreach>
               </onentry></state>"#));
        let found: Vec<String> = analyze(&model)
            .iter()
            .map(|c| match &c.kind {
                HostProcessorCauseKind::SendType { processor_type, .. } => processor_type.clone(),
                other => panic!("expected a send cause, got {other:?}"),
            })
            .collect();
        assert_eq!(found, vec!["x-in-then", "x-in-else", "x-in-foreach"]);
    }

    /// The list is read by a person looking for the line to open, so it
    /// runs down the document. `model.states` is keyed by state id, so
    /// without the sort this document reports `later` before `earlier`.
    #[test]
    fn causes_are_ordered_by_source_position_not_by_state_id() {
        let model = parse(&doc(
            r#"<state id="zebra"><onentry><send type="x-first" event="a"/></onentry>
                 <transition event="go" target="alpha"/></state>
               <state id="alpha"><onentry><send type="x-second" event="b"/></onentry></state>"#,
        ));
        let causes = analyze(&model);
        let lines: Vec<u32> = causes
            .iter()
            .map(|c| c.location.as_ref().and_then(|l| l.line).unwrap_or(0))
            .collect();
        let types: Vec<&str> = causes
            .iter()
            .map(|c| match &c.kind {
                HostProcessorCauseKind::SendType { processor_type, .. } => processor_type.as_str(),
                other => panic!("expected send causes, got {other:?}"),
            })
            .collect();
        assert_eq!(types, vec!["x-first", "x-second"], "lines were {lines:?}");
        assert!(lines[0] <= lines[1], "not ordered by line: {lines:?}");
    }

    /// The model flag every backend's send template reads must agree
    /// with the predicate — they are one decision, and a template
    /// reading a flag the analyzer did not set would emit a send where
    /// the report promised a refusal.
    #[test]
    fn the_template_flag_agrees_with_the_predicate() {
        let model = parse(&doc(r#"<state id="s"><onentry>
                 <send event="default"/>
                 <send type="http://www.w3.org/TR/scxml/#SCXMLEventProcessor" event="named"/>
                 <send type="x-example-host" event="refused"/>
               </onentry></state>"#));
        let flags: Vec<bool> = model.states["s"].on_entry_blocks[0]
            .iter()
            .map(|a| a.send_type_unsupported)
            .collect();
        assert_eq!(flags, vec![false, false, true]);
        for action in &model.states["s"].on_entry_blocks[0] {
            assert_eq!(
                action.send_type_unsupported,
                !action.send_type.is_empty() && !is_supported_send_type(&action.send_type),
                "flag disagrees with the predicate for type {:?}",
                action.send_type,
            );
        }
    }

    /// The wire `kind` tokens are the consumer's dispatch key. Renaming
    /// a Rust variant must not move them, which only holds if something
    /// reads them.
    #[test]
    fn wire_kinds_are_the_documented_tokens() {
        let send = HostProcessorCause::new(
            HostProcessorCauseKind::SendType {
                state_id: "s".into(),
                processor_type: "x".into(),
            },
            None,
        );
        let invoke = HostProcessorCause::new(
            HostProcessorCauseKind::InvokeType {
                state_id: "s".into(),
                invoke_id: "i".into(),
                processor_type: "x".into(),
            },
            None,
        );
        assert_eq!(send.to_wire().kind, "send-type");
        assert_eq!(invoke.to_wire().kind, "invoke-type");
        // The URI is what a reader acts on; an empty one would make the
        // record name only the element.
        assert_eq!(send.to_wire().processor_type, "x");
        assert_eq!(invoke.to_wire().invoke.as_deref(), Some("i"));
    }

    /// The declaration is what the whole second half of this feature
    /// turns on: a `<send>` moves from refused to dispatched, and the
    /// report stops naming it because there is no longer anything to
    /// report.
    #[test]
    fn a_declaration_moves_a_send_from_refused_to_host_served() {
        let mut model = parse(&doc(
            r#"<state id="s"><onentry><send type="x-example-host" event="e"/></onentry></state>"#,
        ));
        assert!(needs_host_processor(&model));

        declare_host_processors(&mut model, &["x-example-host".to_string()])
            .expect("x- is not reserved");

        let action = &model.states["s"].on_entry_blocks[0][0];
        assert!(!action.send_type_unsupported, "still marked refused");
        assert!(action.send_type_host_served, "not marked host-served");
        assert!(
            model.host_processor_causes.is_empty(),
            "a served type is still reported: {:?}",
            model.host_processor_causes,
        );
    }

    /// The two flags are the two arms of one template branch. A site
    /// carrying both would emit a refusal and a dispatch for one
    /// `<send>`; a site carrying neither is an ordinary send.
    #[test]
    fn the_two_send_verdicts_are_mutually_exclusive() {
        let mut model = parse(&doc(r#"<state id="s"><onentry>
                 <send event="plain"/>
                 <send type="x-example-host" event="served"/>
                 <send type="x-other-host" event="refused"/>
               </onentry></state>"#));
        declare_host_processors(&mut model, &["x-example-host".to_string()])
            .expect("x- is not reserved");
        let verdicts: Vec<(bool, bool)> = model.states["s"].on_entry_blocks[0]
            .iter()
            .map(|a| (a.send_type_unsupported, a.send_type_host_served))
            .collect();
        assert_eq!(verdicts, vec![(false, false), (false, true), (true, false)]);
    }

    /// The false-positive direction: a declaration names one type and
    /// must not claim its neighbours. Without this the feature would
    /// silently deliver sends the host never agreed to serve.
    #[test]
    fn a_declaration_claims_only_the_type_it_names() {
        let mut model = parse(&doc(
            r#"<state id="s"><onentry><send type="x-example-host-2" event="e"/></onentry></state>"#,
        ));
        declare_host_processors(&mut model, &["x-example-host".to_string()])
            .expect("x- is not reserved");
        let action = &model.states["s"].on_entry_blocks[0][0];
        assert!(action.send_type_unsupported, "a neighbour type was claimed");
        assert!(!action.send_type_host_served);
        assert_eq!(model.host_processor_causes.len(), 1);
    }

    /// The invoke half of the same false-positive guard.
    ///
    /// Added after a mutation SURVIVED: widening the invoke claim to `true`
    /// — one declared invoker taking over EVERY unsupported `<invoke>` in
    /// the document — reddened nothing. The two tests that looked like they
    /// covered it could not: one declares only a send type, so the
    /// `invoke_types.is_empty()` guard short-circuits before the claim runs,
    /// and the other names the same type the document names, where "claims
    /// everything" and "claims exactly this" give identical answers. Only a
    /// declaration naming a type the document does NOT carry separates them.
    #[test]
    fn an_invoker_declaration_claims_only_the_type_it_names() {
        let mut model = parse(&doc(
            r#"<state id="s"><invoke id="probe" type="x-example-host-2"/></state>"#,
        ));
        declare_host_surfaces(&mut model, &[], &["x-example-host".to_string()])
            .expect("x- is not reserved");

        let Invoke::Unsupported(info) = &model.states["s"].invokes[0] else {
            panic!("the fixture's <invoke> stopped being classified Unsupported");
        };
        assert!(
            !info.host_served,
            "a neighbour invoke type was claimed by the declaration",
        );
        assert_eq!(
            model.host_processor_causes.len(),
            1,
            "an unclaimed <invoke> stopped being reported: {:?}",
            model.host_processor_causes,
        );
    }

    /// The positive direction of the same walk, so the guard above cannot
    /// be satisfied by an implementation that claims nothing at all.
    #[test]
    fn an_invoker_declaration_claims_the_type_it_does_name() {
        let mut model = parse(&doc(
            r#"<state id="s"><invoke id="probe" type="x-example-host"/></state>"#,
        ));
        declare_host_surfaces(&mut model, &[], &["x-example-host".to_string()])
            .expect("x- is not reserved");

        let Invoke::Unsupported(info) = &model.states["s"].invokes[0] else {
            panic!("the fixture's <invoke> stopped being classified Unsupported");
        };
        assert!(info.host_served, "the declared invoke type was not claimed");
        assert!(
            model.host_processor_causes.is_empty(),
            "a claimed <invoke> is still reported as having no path: {:?}",
            model.host_processor_causes,
        );
    }

    /// A declaration reaches a nested `<send>` too, or the same document
    /// dispatches at the top level and refuses inside an `<if>`.
    #[test]
    fn a_declaration_reaches_nested_executable_content() {
        let mut model = parse(&doc(r#"<state id="s"><onentry>
                 <if cond="true"><send type="x-example-host" event="a"/></if>
               </onentry></state>"#));
        declare_host_processors(&mut model, &["x-example-host".to_string()])
            .expect("x- is not reserved");
        assert!(
            model.host_processor_causes.is_empty(),
            "a nested send was left refused: {:?}",
            model.host_processor_causes,
        );
    }

    /// An `<invoke>` is a separate contract with a separate lifecycle,
    /// so a send-side declaration must not quietly claim it — the build
    /// would then promise a child nothing starts.
    #[test]
    fn a_send_declaration_does_not_claim_an_invoke() {
        let mut model = parse(&doc(
            r#"<state id="s"><invoke id="probe" type="x-example-host"/></state>"#,
        ));
        declare_host_processors(&mut model, &["x-example-host".to_string()])
            .expect("x- is not reserved");
        assert_eq!(
            model.host_processor_causes.len(),
            1,
            "the invoke stopped being reported: {:?}",
            model.host_processor_causes,
        );
    }

    /// Declaring nothing is the overwhelmingly common build, and it must
    /// leave every verdict exactly where the parse put it.
    #[test]
    fn an_empty_declaration_changes_nothing() {
        let mut model = parse(&doc(
            r#"<state id="s"><onentry><send type="x-example-host" event="e"/></onentry></state>"#,
        ));
        let before = analyze(&model);
        declare_host_processors(&mut model, &[]).expect("an empty declaration is not reserved");
        assert_eq!(analyze(&model), before);
        assert!(model.states["s"].on_entry_blocks[0][0].send_type_unsupported);
        assert!(model.host_processor_types.is_empty());
    }

    /// A host cannot take over one of SCE's own processors by declaring
    /// its type: each surface refuses the prefix and names the flag it came
    /// through, and the refused model is the parsed one, unchanged.
    #[test]
    fn a_declaration_under_the_reserved_prefix_is_refused() {
        let body = r#"<state id="s"><onentry><send type="sce:mesh" event="e"/></onentry></state>"#;
        for (send, invoke, surface) in [
            (
                vec![MESH_PROCESSOR_TYPE.to_string()],
                vec![],
                HostSurface::Send,
            ),
            (
                vec![],
                vec!["sce:mesh-rpc".to_string()],
                HostSurface::Invoke,
            ),
        ] {
            let mut model = parse(&doc(body));
            let before = analyze(&model);
            let refused = declare_host_surfaces(&mut model, &send, &invoke)
                .expect_err("a type under the reserved prefix must be refused");
            assert_eq!(refused.surface, surface);
            assert!(refused.to_string().starts_with(surface.flag()));
            assert!(model.host_processor_types.is_empty());
            assert!(model.host_invoker_types.is_empty());
            assert_eq!(analyze(&model), before);
        }
        // The prefix is the whole rule: a name that merely contains it is
        // a host's to use.
        let mut model = parse(&doc(body));
        declare_host_processors(&mut model, &["x-sce:mesh".to_string()])
            .expect("only a leading prefix is reserved");
    }

    /// The processor of a revocation is SCE's, so a send of its type is host-served
    /// though nothing declared it, and what the host declared is still what it wrote
    /// (docs/adr/0238, step 8). Red if the type is left unclaimed, where the send
    /// would be an unsupported one, or is written into the host's own list, which
    /// says what an integrator has to register.
    #[test]
    fn a_revocation_is_served_without_a_declaration() {
        let mut model = parse(&doc(
            r#"<state id="s"><onentry><send type="x-host" event="e"/></onentry></state>"#,
        ));
        visit_actions_mut(&mut model, &mut |action| {
            action.send_type = crate::forge::revocation::SEND_TYPE.to_string();
        });
        declare_host_surfaces(&mut model, &["x-other".to_string()], &[])
            .expect("x- is not reserved");
        assert_eq!(model.host_processor_types, ["x-other"]);
        assert!(any_action(&model, &mut |action| action.send_type_host_served));
        assert!(model.host_processor_causes.is_empty());
    }

    /// The set is decided here at build time and again by
    /// `SendHelper::isSupportedSendType` at Interpreter evaluation time
    /// — two engines answering one question. They are allowed to be two
    /// implementations; they are not allowed to be two answers, and
    /// nothing but this test reads them against each other.
    #[test]
    fn the_cpp_runtime_spelling_names_the_same_set() {
        let header = std::fs::read_to_string(format!(
            "{}/../sce/include/common/SendHelper.h",
            crate::PACKAGE_DIR
        ))
        .expect("the C++ send helper is part of this workspace");
        let body = header
            .split_once("static bool isSupportedSendType(")
            .expect("SendHelper still declares isSupportedSendType")
            .1;
        let body = &body[..body.find("\n    }").expect("the function is brace-closed")];
        for accepted in SUPPORTED_SEND_TYPES {
            // The SCXML processor URI reaches the C++ side through a
            // named constant rather than a literal, so accept either
            // spelling — what is being pinned is that the URI is
            // reachable from that function, not how it is written.
            let named_constant = accepted
                .rsplit_once('#')
                .map(|(_, frag)| body.contains(frag))
                .unwrap_or(false);
            assert!(
                body.contains(accepted) || named_constant,
                "the build accepts {accepted} but the C++ runtime check does not name it",
            );
        }
    }
}
