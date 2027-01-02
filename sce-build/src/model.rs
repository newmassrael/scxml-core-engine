// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! Data structures for SCXML model representation.
//! Ports Python scxml_parser.py dataclasses to Rust structs with serde Serialize
//! for minijinja template rendering.
//!
//! # `Option<T>` template-field convention
//!
//! Template-consumed `Option<T>` fields take one of two shapes, keyed on how
//! the consuming jinja2 template guards the field:
//!
//! - Guarded by `is not none` / `is none` — the field **must not** carry
//!   `#[serde(skip_serializing_if = "Option::is_none")]`. The field serializes
//!   to JSON `null` when absent. `is not none` correctly fails on `null` but
//!   spuriously succeeds on `undefined` (minijinja's lax semantics), so
//!   skipping serialization would emit the guarded block unconditionally.
//!   Canonical examples: [`DoneDataParam::expr`] / [`DoneDataParam::location`],
//!   `mesh::topology::MeshRpcInvokeSite::deadline_ms`, and
//!   [`MeshRpcInvokeInfo::deadline_ms`].
//!
//! - Guarded by truthy (`{% if x %}`), subfield access
//!   (`{% if x and x.foo %}`), or `| default(y)` — the field **must** carry
//!   `#[serde(skip_serializing_if = "Option::is_none")]`. These guards depend
//!   on `undefined` semantics; serializing a literal `null` would evaluate
//!   truthy, bypass `default()`, or feed through to downstream rendering.
//!
//! The convention is enforced by `sce-repository-tests/tests/option_serde_convention.rs`,
//! which walks every jinja2 template for `.x is [not] none` probes and fails
//! when a Rust `Option<x>` field in a non-wire-format file carries
//! `skip_serializing_if = "Option::is_none"`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::SourceLocation;
use crate::forge::model::InlineKind;
use crate::provenance::{RequirementId, SpecProvenance, UnresolvedMarker};

/// W3C SCXML default namespace URI (§scxml-3.5). Mirrors
/// [`crate::forge::model::SCE_NAMESPACE`] for the sce: extension axis —
/// used by the parser's element-dispatch helpers to filter children
/// by namespace as well as local name, closing the foreign-NS local-name
/// collision footgun previously documented in `SCE_FORGE.md` §3.1.
pub const SCXML_NAMESPACE: &str = "http://www.w3.org/2005/07/scxml";

/// The `skip_serializing_if` of a field the templates read and the IR contract
/// leaves out (`#[cfg_attr(test, schemars(skip))]`). Such a field is written
/// only while the model is serialized for a template
/// ([`minijinja::Value::from_serialize`], which
/// [`minijinja::value::serializing_for_value`] reports), so every other
/// serialization of the model, the forge-AST export among them, writes the
/// fields the schema names and no other. Each helper also skips the value the
/// field writes nothing for, as the field's own predicate did.
///
/// A field outside the contract that no template reads takes `#[serde(skip)]`
/// instead. The `forge_ast_export` suite holds every `schemars(skip)` to one
/// of the two, and holds every use of these to a `schemars(skip)`.
mod for_templates {
    /// Whether the model is being serialized for a template.
    fn rendering() -> bool {
        minijinja::value::serializing_for_value()
    }

    /// A text: written for a template, and only when it is not empty.
    pub(super) fn skip_text(value: &str) -> bool {
        value.is_empty() || !rendering()
    }

    /// A flag: written for a template, and only when it is set.
    pub(super) fn skip_flag(value: &bool) -> bool {
        !*value || !rendering()
    }

    /// An optional value: written for a template, and only when present.
    pub(super) fn skip_absent<T>(value: &Option<T>) -> bool {
        value.is_none() || !rendering()
    }

    /// A list: written for a template, and only when it holds something.
    pub(super) fn skip_empty<T>(value: &[T]) -> bool {
        value.is_empty() || !rendering()
    }
}

/// §scxml-3.3: Transition element
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Transition {
    pub event: String,
    /// The condition under which this transition is present (ADR 0057 §7);
    /// see [`State::presence`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this transition carries itself; see [`State::requires`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
    /// What makes this transition a branch of a `test-component`
    /// (docs/SCE_TEST_PROFILE.md §4.2, §11.5): its `sce:receive`,
    /// `sce:timeout`, `sce:test-template` and `sce:template-args`, as
    /// written. `None` on a transition that carries none of them, and on
    /// every transition of a document that is not a `test-component`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_branch: Option<crate::test_component::TestBranch>,
    /// The `target` attribute as the analyzer leaves it: as written, except
    /// that a value naming exactly one `<history>` is rewritten by
    /// `parser::resolve_history_targets` to that history's default target
    /// (the id moving to [`history_target`](Self::history_target)).
    ///
    /// ⚠ A value naming several states is not one state. Read
    /// [`targets`](Self::targets) for the target SET.
    pub target: String,
    /// §scxml-3.13 / §scxml-D-computeEntrySet: the transition's target set —
    /// Appendix D's `t.target` — one state id per whitespace-separated token of the
    /// attribute, as written. A token naming a `<history>` stays that id:
    /// dereferencing it to a recorded or default configuration is
    /// `addDescendantStatesToEnter`'s work, at run time. Empty for a
    /// targetless transition.
    ///
    /// Filled where the element is parsed and nowhere else, so it cannot
    /// disagree with the attribute it came from; the tokens are a legal state
    /// specification (§scxml-3.11, `scxml_references`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
    /// The `target` attribute as written and where, for the reason
    /// [`Self::cond_spelling`] gives: a refusal of the target set, or of one
    /// id in it, names the value on the column it is written at, not where
    /// the `<transition>` begins. `None` for a transition no document
    /// produced or one written without a target. Not part of the IR.
    #[serde(skip)]
    pub target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    pub cond: String,
    /// The attribute `cond` was read from, as written and where — so a
    /// refusal of a piece of the guard names it as the author spelled it,
    /// on the row it sits on, rather than on the `<transition>` row a
    /// continued guard does not share. `None` for a transition no document
    /// produced. Not part of the IR: skipped from serialization, as
    /// [`crate::forge::model::ForgeField::expr_spelling`] is.
    #[serde(skip)]
    pub cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    pub cond_cpp: String,
    pub cond_cpp_transformed: String,
    pub is_pure_in_predicate: bool,
    pub is_cpp_condition: bool,
    pub cond_kt: String,
    pub is_kt_condition: bool,
    /// The boolean [`cond`](Self::cond) has at build time, when the
    /// frontend can decide it without the data model.
    ///
    /// `Some` is what makes a guard emittable with no script engine, so
    /// it and [`crate::parser::check_expression_needs`] answer one
    /// question and must not drift: a backend prints its own `true` /
    /// `false` from this, and printing the author's text instead is the
    /// defect the field exists to end — `cond="1"` reached Rust as
    /// `if 1 {`.
    pub cond_constant: Option<bool>,
    /// Whether this transition's content reads its event's typed payload.
    ///
    /// Set by the `sce-static` Kotlin lowering
    /// ([`crate::forge::static_lowering::lower_kotlin`]) on the clone it
    /// renders, never by the parser. A delivery that did not carry the
    /// payload cannot run that content, so the backend opens it with a check
    /// that runs none of it — one check for the block rather than one per
    /// statement, because an error stops the block. The error is the engine's
    /// to report, once, where it failed to read the payload from the delivery.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub content_reads_payload: bool,
    #[serde(rename = "type")]
    pub transition_type: String,
    pub actions: Vec<Action>,
    pub needs_string_matching: bool,
    pub matching_enum_values: Vec<String>,
    /// §scxml-3.12.1: whether this transition's descriptor set matches
    /// every event — the bare `*`, and `.*` whose token prefix is empty.
    ///
    /// Stamped by [`crate::analyzer`] from [`crate::event_descriptor`],
    /// the one definition of what a descriptor matches. It rides on the
    /// transition because a template cannot call into this crate, and a
    /// question a template cannot ask is a question it answers itself:
    /// the C11 and Kotlin templates each string-compared `event` against
    /// their own list of wildcard spellings, which is a second definition
    /// by construction. C11's list had grown `_*` — a spelling
    /// `event_descriptor` reduces to the literal token it is written as —
    /// so one backend took the transition on every event where the other
    /// six took it on none.
    pub matches_any_event: bool,
    /// Original index within parent state's transition list. This index is
    /// unique only WITHIN the parent state, never machine-wide — see
    /// [`native_guard`](Self::native_guard) for why that
    /// distinction matters.
    pub transition_index: usize,
    /// This transition's guard lowered to the rendering backend's own code at
    /// generate time from `cond`: a typed `_event.data` comparison against an
    /// imported EventSchema (see `forge::generator::build_*_event_payload`), or
    /// a `sce-static` document's condition (`forge::static_lowering`). Empty
    /// when the guard stays on the script-engine / In() path. Every backend's
    /// guard macro reads it before falling back to the script engine.
    ///
    /// The guard is per-transition derived data, so its home is the
    /// transition that owns it — exactly like [`cond_cpp`](Self::cond_cpp).
    /// It is deliberately NOT a machine-global side table keyed by
    /// `transition_index`: that index is per-state, so two transitions in
    /// different states share a key and the last writer wins, silently
    /// miscompiling every colliding guard. Storing it here makes that
    /// collision unrepresentable.
    ///
    /// Transient by design: the language-agnostic parse model leaves it empty
    /// (skipped in serialized AST exports — the persistent IR stays neutral,
    /// per `build_rust_event_payload`'s render-context principle). Each
    /// single-language generate pass clones the model and populates it for
    /// that one language.
    ///
    /// Excluded from the stable AST export contract (`schemars(skip)`): it is
    /// a transient codegen artifact, never present on the parsed model that
    /// `--emit-ast` serializes, so it is not part of the language-agnostic IR
    /// schema.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_guard: String,
    /// Codegen-internal: whether [`Self::native_guard`] can fail — a checked
    /// integer operation in a `sce-static` guard overflowed. A guard that
    /// cannot be evaluated is false and raises `error.execution`
    /// (§scxml-5.9.1). A backend with no expression that runs statements (C)
    /// then holds in `native_guard` the head of the `if` rather than the
    /// condition: the statements that evaluate it, and `if (<verdict>)`.
    /// Outside the AST contract, as [`Self::native_guard`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_guard_fails: bool,
    /// The branch of a test component this transition is, once the document
    /// is lowered for generation ([`crate::test_component::snapshot::lower`]):
    /// its `event` is then the round's snapshot event, and this says what its
    /// guard matches on the snapshot and what taking it removes
    /// (docs/SCE_TEST_PROFILE.md §12.3). `None` on every transition before
    /// that lowering and on every transition of any other document. Not part
    /// of the IR.
    #[serde(skip)]
    pub snapshot_branch: Option<crate::test_component::snapshot::SnapshotBranch>,
    /// Codegen-internal: the statement taking a branch of a test component,
    /// which the policy's take of a transition runs before the microstep exits
    /// any state (P4 step 1, docs/SCE_TEST_PROFILE.md §4.4, §12.3): it removes
    /// what the branch matched from the round's snapshot, writes its record in
    /// the test log, and holds a message the branch's content reads in the
    /// payload channel. In the rendering backend's own code, written by
    /// `forge::static_lowering` from [`Self::snapshot_branch`] on the cloned
    /// single-language model. Empty on every other transition. Outside the AST
    /// contract, as [`Self::native_guard`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_take: String,
    /// Codegen-internal: the statement that opens the content of a branch of a
    /// test component whose content reads the message [`Self::native_take`]
    /// held, binding it where the content reads `_event.data`, for a backend
    /// whose content reads it through a binding of its own
    /// (`StaticTarget::taken_binding`). Empty on every other transition.
    /// Outside the AST contract, as [`Self::native_guard`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_prelude: String,
    /// The canonical path of the
    /// state that OWNS this transition, paired with
    /// [`symbol_artifact`](Self::symbol_artifact) to form the identity
    /// half of the transition's mangled symbol.
    ///
    /// Stamped by `forge::symbol_mangling::stamp_symbol_attribution`
    /// from the same walk that builds the sourcemap, so the SCE-MAP
    /// marker a template emits and the sidecar row a consumer resolves
    /// it against cannot disagree. It rides on the transition rather
    /// than being recomputed at the render site because the Kotlin
    /// backend renders ancestor transitions under a descendant's arm —
    /// the arm is not the owner.
    ///
    /// Transient by design, exactly like
    /// [`native_guard`](Self::native_guard): the parse
    /// model leaves it empty and each generate pass stamps its own
    /// clone, so the `--emit-ast` export stays the language-agnostic IR.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub symbol_state_path: String,
    /// This transition's artifact
    /// label (`_transition_<idx>`, indexed within the owning state's
    /// transition list). See
    /// [`symbol_state_path`](Self::symbol_state_path).
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub symbol_artifact: String,
    /// §scxml-3.11: History target if transition targets a history state
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_target: Option<String>,
    /// §scxml-3.11: Resolved leaf target for history default (Kotlin backend)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_leaf_target: Option<String>,
    /// Prefix matching events for Kotlin templates
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefix_matching_events: Vec<String>,
    /// §scxml-3.13: True internal transition (target is descendant of source)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_true_internal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_source: Option<String>,
    /// SCE Protocol-Synthesis RFC §synth-5-O source traceability: post-preprocessor source
    /// position of the `<transition>` element, populated by
    /// [`crate::parser::SCXMLParser::parse_transition`] from
    /// [`crate::rows::Placed::place_at`]. Templates emit
    /// per-backend SCE-MAP markers above the transition's emitted
    /// handler function (Rust `// SCE-MAP:` + `#[doc]`, C/C++
    /// `#line`, Go `//line`, Kotlin `// SCE-MAP:`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// `sce:req` requirement IDs attached to this transition. Sorted
    /// in document order (whitespace-tokenised from the attribute).
    /// Empty when the attribute is absent — preserves byte-identical
    /// output for inputs without traceability metadata.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub req: Vec<RequirementId>,
    /// `sce:provenance` spec-document anchors attached to this
    /// transition. Multiple allowed; element form lets one node
    /// anchor at multiple documents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance: Vec<SpecProvenance>,
    /// `sce:unresolved` placeholder markers attached to this
    /// transition. Detected by the parser, propagated as a comment
    /// by codegen, rejected by `--strict`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<UnresolvedMarker>,
}

impl Transition {
    /// The event whose payload this transition's `_event.data` is: the event it
    /// names, or, for a receive branch of a test component, the event of the
    /// message it takes, the record its template is of
    /// (docs/SCE_TEST_PROFILE.md §11.5). `received` is the document's
    /// [`SCXMLModel::received_events`]; a receive branch whose template is not
    /// there names no event, which no schema is of.
    pub fn payload_event<'a>(
        &'a self,
        received: &'a std::collections::BTreeMap<String, String>,
    ) -> &'a str {
        let message = self
            .test_branch
            .as_ref()
            .filter(|branch| branch.receive.is_some())
            .and_then(|branch| branch.template.template.as_ref())
            .and_then(|template| received.get(template));
        message.unwrap_or(&self.event)
    }

    /// Whether this transition's guard is emitted as backend code rather than
    /// folded to a constant or read by a script engine: written with a
    /// `cpp:`/`kt:` prefix, or lowered at generate time into
    /// [`native_guard`](Self::native_guard) (a `sce-static` guard, a typed
    /// payload guard). Every guard macro reads that slot before its other arms,
    /// so a guard it holds never reaches the constant fold.
    ///
    /// ⭐ The one definition. Asking the prefix flags alone missed the lowered
    /// slot, and a check built on them read every `sce-static` guard as one
    /// that would be folded to `false` (2026-09-27).
    pub fn guard_is_native(&self) -> bool {
        self.is_cpp_condition || self.is_kt_condition || !self.native_guard.is_empty()
    }
}

/// W3C SCXML executable content action
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Action {
    #[serde(rename = "type")]
    pub action_type: String,

    /// The condition under which this action is present (ADR 0057 §7); see
    /// [`State::presence`]. An action in a gated `<onentry>` or `<onexit>`
    /// takes the block's condition here: a block is no node of the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this action carries itself; see [`State::requires`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,

    pub event: String,

    pub location: String,

    pub expr: String,

    pub content: String,

    pub target: String,

    pub targetexpr: String,

    /// `sce:targets` (docs/adr/0005, decision 3): the values a `<send
    /// targetexpr>` of a `datamodel="sce-static"` document can take, each a
    /// target as a written `target` is — the same set the machine sends by,
    /// compared with the value the expression computes when the send runs. A
    /// value in none of them is `error.communication` and nothing is sent.
    /// Empty for a send that declares none. Read under every data model, but held
    /// to only under `sce-static`: under another one the script engine evaluates
    /// the expression and routes whatever it computes, as it does a hybrid
    /// `<invoke>`'s `sce:candidates`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,

    pub send_type: String,

    pub delay: String,

    pub delayexpr: String,
    /// The delay a written `delay` is, in microseconds: held at the precision
    /// its text states, a digit past the microsecond that is not zero rounding
    /// it up to the next one (ARCHITECTURE.md, "Durations"). 0 where the send
    /// writes no delay, or one that is no time ([`Self::delay_invalid`]).
    pub delay_us: i64,

    /// `true` when the document wrote a `delay` that is not the CSS2 time
    /// §scxml-6.2 names (ARCHITECTURE.md, "Durations"). [`Self::delay_us`] is
    /// then 0 and means nothing: every backend's send raises the argument
    /// error instead of scheduling, as the Interpreter does at run time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delay_invalid: bool,

    pub id: String,

    pub auto_send_id: String,

    pub idlocation: String,

    pub namelist: String,

    pub contentexpr: String,

    pub eventexpr: String,

    pub typeexpr: String,

    /// `sce:types` (docs/adr/0005, decision 3): the Event I/O Processor types a
    /// `<send typeexpr>` of a `datamodel="sce-static"` document can take, each a
    /// type as a written `type` is. The send goes by the processor the value the
    /// expression computes names when it runs, and a value in none of them is
    /// `error.execution` with nothing sent. Empty for a send that declares none.
    /// Read under every data model and held to only under `sce-static`, as
    /// [`Self::targets`] is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<String>,

    /// `sce:answers` (docs/adr/0240, D1): the request a reply answers, as a
    /// text expression of a `datamodel="sce-static"` document that computes the
    /// request's `_event.invokeid` the document kept, the Correlation Identifier
    /// the reply carries back (SCE_MESH.md section 10.7). Written only on a send
    /// of an event its target's peer table lists as a reply; empty for every
    /// other send, which carries the invokeid of the event being processed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answers: String,

    /// `sce:origin` (docs/adr/0238, step 8): the thing an observation is of, as
    /// a text expression of a `datamodel="sce-static"` document that computes
    /// the id the thing has where it is kept. Written only on a
    /// `<send type="sce:journal">`, which with it says an observation of the
    /// observed stream the deployment names the machine the `inbound` of and
    /// raises nothing; empty for every other send, a fact of the machine's own
    /// journal among them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub observed_origin: String,

    /// `sce:version` (docs/adr/0238, step 8): the version of that thing the
    /// observation says, as a text expression. Written with `sce:origin` and
    /// never alone: the two name the entry, so one said again is a repeat of it
    /// and is kept once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub observed_version: String,

    /// `true` when [`Self::send_type`] is a literal naming an Event I/O
    /// Processor this build has no delivery path for, so the emitted
    /// code raises `error.execution` at this site instead of sending
    /// (§scxml-6.2).
    ///
    /// Decided once, by
    /// [`crate::host_processor_analyzer::is_supported_send_type`], and
    /// read by every backend's send template. The templates used to
    /// re-derive it from a literal list of accepted URIs spelled inline
    /// — five copies of one set, which is five chances for a backend to
    /// disagree with the others about the same document. It is also the
    /// point a host-supplied processor has to flip, and a decision
    /// spelled five times has no such point.
    ///
    /// Says nothing about `typeexpr`. A runtime-resolved type has no
    /// build-time value, and each backend already decides for itself how
    /// a literal `type` beside a `typeexpr` is treated; this flag
    /// replaces the duplicated accepted-set literal without moving that
    /// boundary.
    #[serde(default)]
    pub send_type_unsupported: bool,
    /// The template a `<send>` of a `test-component` sends and the variables
    /// bound to its parameters (`sce:test-template`, `sce:template-args`;
    /// docs/SCE_TEST_PROFILE.md §11.5). `None` on every other action, and on
    /// every action of a document that is not a `test-component`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_template: Option<crate::test_component::TemplateUse>,
    /// The statement of a `test-component` this action is
    /// (`<sce:setverdict>`, `<sce:start-timer>`, `<sce:stop-timer>`;
    /// docs/SCE_TEST_PROFILE.md §4.7, §5.1, §11.5), whose
    /// [`crate::test_component::TestStatement::action_type`] is
    /// [`Self::action_type`]. `None` on every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_statement: Option<crate::test_component::TestStatement>,
    /// The statement over a graph this action is (`<sce:reach>`,
    /// `<sce:breadth-first>`, `<sce:shortest-paths>`,
    /// `<sce:topological-order>`, `<sce:prune>`; docs/adr/0165, D3): the
    /// graph it reads, its roots and each result it names. Which of the five
    /// it is, is [`Self::action_type`]
    /// ([`crate::forge::graph::Search::action_type`]). `None` on every other
    /// action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_statement: Option<GraphStatement>,

    /// `true` when a written `target` is a value the SCXML Event I/O
    /// Processor cannot address (§scxml-6.2.4) — decided by
    /// [`crate::host_processor_analyzer::is_unsupported_scxml_target`] and
    /// read by every backend's send template, which refuses the send with
    /// error.execution as it refuses an unsupported `type`.
    #[serde(default)]
    pub target_unsupported: bool,

    /// `true` when [`Self::send_type`] names a processor the *host* has
    /// declared it serves (§scxml-6.2.5 makes the identifier extensible,
    /// so the set is open to the platform).
    ///
    /// Mutually exclusive with [`Self::send_type_unsupported`]: a
    /// declaration moves a site from one to the other, and a template
    /// branching on both cannot emit a refusal and a dispatch for one
    /// `<send>`. Set by
    /// [`crate::host_processor_analyzer::declare_host_processors`] after
    /// the parse, so every backend renders from one decision.
    #[serde(default)]
    pub send_type_host_served: bool,

    /// The ids of the open questions (`sce:unresolved`) this `<send>`'s
    /// `typeexpr` rests on: those marked on the send itself and on the data the
    /// `typeexpr` names (§scxml-6.2.4). Empty for a send with no `typeexpr` and
    /// for one whose `typeexpr` rests on no question.
    ///
    /// ⚠ Kept apart from [`Self::target_decisions`], not merged into one list:
    /// the type and the target fail independently, and a failure of the type
    /// that no answer about the target would mend is not the target's question
    /// (measured 2026-10-02: a send whose target was open and whose type named a
    /// variable nobody declared was reported as waiting on the caller).
    ///
    /// Set once, by [`crate::computed_route_analyzer::annotate`], from the same
    /// reading the manifest's `computed_routes` publishes, so the generated
    /// machine and the manifest cannot name different questions. A backend that
    /// lets a host tell a failure of such a send from a fault of the document
    /// reads it; the others ignore it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub type_decisions: Vec<String>,

    /// The ids of the open questions this `<send>`'s `targetexpr` rests on, as
    /// [`Self::type_decisions`] is for the `typeexpr`: those marked on the send
    /// itself and on the data the `targetexpr` names. The delivery to the
    /// address it produces rests on them too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub target_decisions: Vec<String>,

    pub label: String,
    // if/elseif/else
    pub cond: String,

    pub cond_cpp: String,

    pub cond_kt: String,
    /// The `cpp:` body with named contexts resolved — the same field
    /// [`Transition::cond_cpp_transformed`] carries, for the `<if>` a
    /// backend emits through the same arms.
    #[serde(default)]
    pub cond_cpp_transformed: String,
    #[serde(default)]
    pub is_pure_in_predicate: bool,
    /// Whether [`cond`](Self::cond) is a native guard — the same pair of
    /// flags [`Transition::is_cpp_condition`] /
    /// [`Transition::is_kt_condition`] carry.
    ///
    /// ⚠ These are here because they were NOT, and the absence was
    /// silent: a `<transition cond="cpp:…">` lowered to the expression
    /// while an `<if cond="cpp:…">` on the same text fell through to the
    /// constant-fold arm and emitted `if (false)`. The row's body became
    /// dead code and an `<else>` beside it ran unconditionally, with no
    /// diagnostic (measured 2026-09-16 at `ec146c9f3f1e`). A guard
    /// admitted at one door and not the other is what
    /// [`crate::parser::resolve_cond`] now prevents by deciding both.
    #[serde(default)]
    pub is_cpp_condition: bool,
    #[serde(default)]
    pub is_kt_condition: bool,
    /// The boolean [`cond`](Self::cond) has at build time — the same
    /// field [`Transition::cond_constant`] carries, for the `<if>` a
    /// backend emits through the same arms.
    #[serde(default)]
    pub cond_constant: Option<bool>,
    /// An `<if>`'s place among the document's `<if>`s, from 1 in the order
    /// the parser meets them; 0 on every other action. A backend names the
    /// local that records a failed `cond` (§scxml-5.9.1 + 4.9) after it,
    /// so an `<if>` nested in another's branch, or two in one block, never
    /// declare the same name in a language that refuses shadowing.
    #[serde(default)]
    pub if_ordinal: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then_actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elseif_branches: Vec<ElseIfBranch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub else_actions: Vec<Action>,
    /// The `<else>` element's position, where a refusal of what
    /// [`else_actions`](Self::else_actions) hold is placed, as
    /// [`ElseIfBranch::source_location`] is a branch's. Not part of the IR.
    #[serde(skip)]
    pub else_location: Option<SourceLocation>,
    // foreach
    pub array: String,

    pub item: String,

    pub index: String,
    /// foreach body / transition actions
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    // send params
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
    // cancel
    pub sendid: String,

    pub sendidexpr: String,
    // send param static optimization
    #[serde(default)]
    pub is_static_literal: bool,

    pub static_value: String,
    // Named Context: native code actions
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content_transformed: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content_kt: String,
    #[serde(default)]
    pub is_cpp_function: bool,
    #[serde(default)]
    pub is_kt_function: bool,
    /// §scxml-G-7 — Custom Action Element `<sce:action name="...">`.
    /// The symbolic host-operation name this action dispatches to. When
    /// non-empty, [`action_type`](Self::action_type) is `"native_action"`
    /// and [`params`](Self::params) carries the positional `<sce:arg
    /// expr="...">` argument expressions. The codegen lowers each argument
    /// through the typed-expression pipeline (the same path guards use) and
    /// emits a direct call into a generated host-`Actions` trait method —
    /// no script engine. Empty for every standard W3C executable-content
    /// action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub native_action_name: String,
    /// `<sce:action effect="duty|notice">` (docs/adr/0038): whether the
    /// machine's correctness depends on the host performing the operation.
    /// `"duty"` is a dependence, `"notice"` is not (the host may observe,
    /// record or drop it). Required of every `<sce:action>`: the parser refuses
    /// an element that states none, so the field is empty only on an action
    /// that is not a `native_action`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub native_action_effect: String,
    /// `<sce:action released-by="op">` (docs/adr/0038): the `<sce:action>` of
    /// the same machine that gives back what this `duty` took, performed on the
    /// `<onexit>` of the state whose `<onentry>` took it. Empty for a duty that
    /// lasts the machine's life and for a `notice`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub native_action_released_by: String,
    /// Codegen-internal: the fully-rendered backend call site for this
    /// `<sce:action>` (e.g. the Rust `self.actions.op(ev.field);` wrapped
    /// in its payload-variant binding). Computed by the per-backend native
    /// lowering pass on the cloned codegen model and read by the
    /// `actions/native_action` template. Never set on the parsed model, so
    /// it is absent from the AST export and the serialized wire form.
    /// Excluded from the AST JSON Schema (`schemars(skip)`): a backend
    /// codegen scratch field, not part of the public AST contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_action_rendered: String,
    /// Codegen-internal: whether [`Self::native_action_rendered`] can refuse its
    /// call — an argument whose computation failed, or a typed payload the
    /// call reads that the delivery did not carry. Either raises
    /// `error.execution` and ends the block the call stands in (§scxml-4.9,
    /// docs/adr/0167, D4), wherever it stands.
    ///
    /// When set, `native_action_rendered` is not a statement but an expression
    /// that makes the call, or refuses it and raises, and is `true` when it
    /// refused; the dispatcher emits the exit of the block it renders the
    /// action in after a `true`, as it does for [`Self::native_fails`].
    /// `false` for a call that cannot refuse, which is a statement, and on a
    /// backend whose refusal is a statement with the exit written in it (C,
    /// Python: `forge::native_action::refusal_is_expression`).
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_action_fails: bool,
    /// Codegen-internal: the whole statement this action lowered to in the
    /// rendering backend's own code — an `<assign>`, a `<log>`, an
    /// `<sce:append>` or `<sce:clear>` of a `sce-static` document, written by
    /// `forge::static_lowering` on the cloned single-language model. When set,
    /// every backend's action dispatcher emits it verbatim. Transient and
    /// outside the AST contract, as [`Self::native_action_rendered`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_code: String,
    /// Codegen-internal: whether [`Self::native_code`] can fail — a checked
    /// integer operation in it overflowed, a list it appends to is full.
    ///
    /// When set, `native_code` is not a statement but an expression that runs
    /// the statement where its failure is received and is `true` when it
    /// failed, `error.execution` already raised. §scxml-4.9 ends the block
    /// the element sits in on an error, and which block that is — and what
    /// leaves it — is the backend's to say from where it renders the action,
    /// so the dispatcher emits the exit after a `true`.
    ///
    /// A backend with no expression that runs statements (C) holds the
    /// statement itself instead, with the exit written in it
    /// ([`crate::forge::static_lowering::StaticTarget::receiving_statement`]),
    /// and its dispatcher does not read this.
    ///
    /// `false` exactly where the build proved the statement cannot fail
    /// (docs/adr/0133), and then `native_code` holds no error path at all.
    /// Read through [`Self::statement_can_fail`] by every reader that counts
    /// what a statement raises.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_fails: bool,
    /// Codegen-internal: an `<if>`'s condition lowered to the rendering
    /// backend's own code, the action twin of [`Transition::native_guard`].
    /// `cond_kt` / `cond_cpp` stay what the author wrote behind `kt:` /
    /// `cpp:`.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_cond: String,
    /// Codegen-internal: whether [`Self::native_cond`] can fail. A condition
    /// that cannot be evaluated is false and raises `error.execution`
    /// (§scxml-5.9.1), so the selection goes on, and once the `<if>` has
    /// run §scxml-4.9 ends its block as it does for any element that
    /// raised. The condition itself sets the `<if>`'s failure flag; when this
    /// is set the dispatcher declares the flag and ends the block after the
    /// chain — of this condition and of each `<elseif>`'s
    /// ([`ElseIfBranch::native_cond_fails`]).
    ///
    /// A backend with no expression that runs statements (C) then holds in
    /// [`Self::native_cond`] the head of the `if` rather than the condition,
    /// as [`Transition::native_guard_fails`] says.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_cond_fails: bool,
    /// Codegen-internal: the head of the loop a `<foreach>` of a `sce-static`
    /// document lowered to in the rendering backend's own code — the `for`
    /// that walks a list variable's elements as typed values, with no script
    /// engine. When set, the backend's `<foreach>` template emits it, then
    /// [`Self::native_loop_prologue`], then the body, in place of its engine
    /// spelling. Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_loop: String,
    /// Codegen-internal: the statements that open each iteration of
    /// [`Self::native_loop`] — binding the typed index, keeping an unread loop
    /// variable from being a warning.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_loop_prologue: String,
    /// Codegen-internal: the head that runs the body of [`Self::native_loop`]
    /// for the list's first element only, binding the same loop variables
    /// (and opened by the same [`Self::native_loop_prologue`]). A body that
    /// ends its block on every path never reaches a second element, so the
    /// backend's `<foreach>` template emits this head for it in place of a
    /// loop that would never loop. Empty for a target whose templates keep the
    /// loop. Transient and outside the AST contract, as [`Self::native_loop`]
    /// is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_loop_first: String,
    /// Codegen-internal: the event data of a `<send>` carrying a literal
    /// `<content>` in a `sce-static` document, as the wire text
    /// ([`crate::inline_content::static_content_wire`]) — the JSON string the text
    /// spells, or the XML as written. When set, the backend's `<send>` template
    /// hands it to the event as it stands, with no script engine to evaluate
    /// the text. Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content: String,
    /// Codegen-internal: the `delayexpr` of a `<send>` in a `sce-static`
    /// document, as an owned string expression in the backend's own language,
    /// read from the machine's fields when the send runs — the text the delay is
    /// written in, which the backend reads as the CSS2 time it is (as it reads
    /// a `delay` written out). Empty for a `<send>` with no `delayexpr`, for
    /// one of a document under another data model, which a script engine
    /// evaluates, and on a target that computes the microseconds itself
    /// ([`Self::native_delay_us`]). Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_delay: String,
    /// Codegen-internal: whether [`Self::native_delay`] can fail — a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: the message is not sent and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_delay_fails: bool,
    /// Codegen-internal: the `delayexpr` of a `<send>` in a `sce-static`
    /// document, on a target whose machine computes the delay in microseconds
    /// where the send runs (docs/adr/0134): an expression in the backend's own
    /// language of its optional count of microseconds, absent where the delay is
    /// no time, the argument error. An integer joined to the unit it counts is
    /// computed from the integer, and any other delay is its text read by the
    /// one duration reader. Set in place of [`Self::native_delay`], never beside
    /// it; empty on every other target. Transient and outside the AST contract,
    /// as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_delay_us: String,
    /// Codegen-internal: whether [`Self::native_delay_us`] can fail — a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: the message is not sent and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_delay_us_fails: bool,
    /// Codegen-internal: whether [`Self::native_delay_us`] is proven a time
    /// wherever the send runs: an integer joined to the unit it counts, computed
    /// with no operation that can fail, whose every value the interval analysis
    /// proves not negative and within the largest delay
    /// ([`crate::forge::delay_count::DelayCount::always_a_time`]). Such a delay
    /// is no argument that cannot be evaluated, so the send raises nothing for
    /// it (docs/adr/0168, stage 2). `false` for every other delay. Transient and
    /// outside the AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_delay_us_total: bool,
    /// Codegen-internal: the `eventexpr` of a `<send>` in a `sce-static`
    /// document, as an owned string expression in the backend's own language,
    /// read from the machine's fields when the send runs — the name of the event
    /// the send delivers. Empty for a `<send>` with no `eventexpr`, and for one
    /// of a document under another data model, which a script engine evaluates.
    /// Transient and outside the AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_event: String,
    /// Codegen-internal: whether [`Self::native_event`] can fail — a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: the message is not sent and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_event_fails: bool,
    /// Codegen-internal: the `targetexpr` of a `<send>` in a `sce-static`
    /// document, as an owned string expression in the backend's own language,
    /// read from the machine's fields when the send runs — the target the send
    /// is routed to, once [`Self::targets`] has accepted it. Empty for a `<send>`
    /// with no `targetexpr`, for one of a document under another data model,
    /// which a script engine evaluates, and for a backend that runs the
    /// document's own attribute. Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_target: String,
    /// Codegen-internal: whether [`Self::native_target`] can fail — a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: the message is not sent and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_target_fails: bool,
    /// Codegen-internal: the `sce:answers` of a `<send>` in a `sce-static`
    /// document, as an owned string expression in the backend's own language,
    /// read from the machine's fields when the send runs: the invokeid of the
    /// request the reply answers (docs/adr/0240, D3). Empty for a send that
    /// writes none, and on a backend that refuses one. Transient and outside the
    /// AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_answers: String,
    /// Codegen-internal: whether [`Self::native_answers`] can fail, a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: the message is not sent and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_answers_fails: bool,
    /// Codegen-internal: the `sce:origin` of a `<send type="sce:journal">` in a
    /// `sce-static` document, as an owned string expression in the backend's own
    /// language, read from the machine's fields when the send runs
    /// (docs/adr/0238, step 8). Empty for a send that writes none. Transient and
    /// outside the AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_observed_origin: String,
    /// Codegen-internal: whether [`Self::native_observed_origin`] can fail, a
    /// checked integer operation in the expression. A failure is an argument
    /// that cannot be evaluated: nothing is said and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_observed_origin_fails: bool,
    /// Codegen-internal: the `sce:version` of that send, as
    /// [`Self::native_observed_origin`] is its `sce:origin`.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_observed_version: String,
    /// Codegen-internal: whether [`Self::native_observed_version`] can fail, as
    /// [`Self::native_observed_origin_fails`] is said of the origin.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_observed_version_fails: bool,
    /// Codegen-internal: an id of a `sce-static` document that is computed, as an
    /// owned string expression in the backend's own language, read from the
    /// machine's fields when the action runs — the id of the send a `<cancel>`
    /// with a `sendidexpr` cancels, or the id a `<send>` with an `idlocation` is
    /// known by (the variable [`Self::native_idlocation`] has just written it
    /// to). Empty for any other, and for an element of a document under another
    /// data model, which a script engine evaluates. Transient and outside the
    /// AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_sendid: String,
    /// Codegen-internal: whether [`Self::native_sendid`] can fail — a checked
    /// integer operation in the expression. A failure is an argument that cannot
    /// be evaluated: `error.execution` is raised and the block ends.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_sendid_fails: bool,
    /// Codegen-internal: the whole statement a `<send>` with an `idlocation` in
    /// a `sce-static` document runs before it reads any other argument, in the
    /// backend's own code — the id the machine generates for it
    /// ([`crate::forge::static_lowering::StaticTarget::fresh_send_id`]) written
    /// to the variable the attribute names. It cannot fail: the judge holds the
    /// variable's bound to one the id fits. Empty for a `<send>` with no
    /// `idlocation`. Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_idlocation: String,
    /// Codegen-internal: for a `<send type="sce:journal">` (docs/adr/0114, D1),
    /// the description of the type of the record its event's schema declares,
    /// which the runtime's record codec writes the entry's data by
    /// ([`crate::forge::payload_record::describe`]); empty for every other
    /// action. Written where the document's imports are resolved
    /// ([`crate::forge::journal::resolve`]). Transient and outside the AST
    /// contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub journal_record: String,
    /// Codegen-internal: the revision of that schema, which writes the entry's
    /// data; `None` for every other action.
    #[serde(default, skip_serializing_if = "for_templates::skip_absent")]
    #[cfg_attr(test, schemars(skip))]
    pub journal_revision: Option<u32>,
    /// Codegen-internal: the field that schema marks `sce:valid-time="from"`
    /// (docs/adr/0114, D5), which the entry's valid time is read from; empty
    /// for a schema that marks none, and for every other action.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub journal_valid_time: String,
    /// Codegen-internal: the `<content expr>` of a `<send>` in a `sce-static`
    /// document that names a single value — a bool, a string, an integer of at
    /// most 32 bits, a real or an enum value — as the typed value the backend's
    /// wire helpers take ([`crate::forge::static_lowering::StaticTarget::wire_value`]),
    /// read from the machine's fields when the send runs. It is the event's whole
    /// data, as JSON, and what a host that serves the send is handed as the
    /// request's `content`, as text. Empty for a `<send>` with no such content
    /// (a record named by one crosses as the pairs of its fields instead).
    /// Transient and outside the AST contract, as [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content_value: String,
    /// Codegen-internal: whether [`Self::native_content_value`] can fail — a
    /// checked integer operation in the expression. A failure is an argument
    /// that cannot be evaluated: the message still goes, with the empty string
    /// as its content, `error.execution` is raised and the block ends after it.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content_value_fails: bool,
    /// The message a `<send>` of a test component sends, once the document is
    /// lowered for generation ([`crate::test_component::snapshot::lower`]): its
    /// template as the machine names it, the event name of the template's
    /// record, which the lowering also writes into [`Self::event`], and the
    /// variables bound to the template's parameters (docs/SCE_TEST_PROFILE.md
    /// §11.5, §12.3). `None` before that lowering and on every other action. Not
    /// part of the IR.
    #[serde(skip)]
    pub test_message: Option<crate::test_component::snapshot::TemplateRef>,
    /// Codegen-internal: the value of [`Self::test_message`] in the rendering
    /// backend's own code, which the send hands its processor as the request's
    /// value (docs/SCE_TEST_PROFILE.md §12.3): what the backend's
    /// `StaticTarget::test_message` in `forge::static_lowering` spells, the
    /// specific template's value given the variables bound to its parameters,
    /// with whatever the backend's runtime carries beside it, such as the name
    /// of the record type and the writer of its canonical form in the test log
    /// (§12.5). Transient and outside the AST contract, as
    /// [`Self::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_message: String,

    /// `<sce:lift text>` (docs/adr/0087, section 2.1): the name of the text the
    /// statement reads, a value of `string[N]`. The variable the statement
    /// writes the record to is [`Self::location`]. Empty on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lift_text: String,
    /// `<sce:lift schema>`: the alias of the imported event schema whose record
    /// the text is read as. Empty on a lift by a text codec
    /// ([`Self::lift_codec`]) and on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lift_schema: String,
    /// `<sce:lift codec>` (docs/adr/0163, D12): the alias of the imported text
    /// codec (`sce:encoding="grammar"`) whose grammar reads the text, in place of
    /// [`Self::lift_schema`]. Empty on a lift by schema and on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lift_codec: String,
    /// `<sce:lift refusal>`: the variable of `optional<record:L>`, `L` the
    /// document `sce:std/lift/refusal.scxml`, that holds why the text was
    /// refused, and is absent after a text that was read. Empty on every other
    /// action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lift_refusal: String,
    /// `<sce:print schema>` (docs/adr/0185, D1): the alias of the imported
    /// event schema or union whose JSON text the value [`Self::expr`] names is
    /// printed as, into the text place [`Self::location`]. Empty on every
    /// other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub print_schema: String,
    /// `<sce:print refusal>`: the variable of `optional<record:L>`, `L` the
    /// document `sce:std/lift/refusal.scxml`, that holds why the value was not
    /// printed, and is absent after a value that was. Empty where the print is
    /// total and names none (docs/adr/0185, D4), and on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub print_refusal: String,
    /// `<sce:render template>` (docs/adr/0087, section 3.1, item 6): the alias
    /// of the imported text template the statement renders. The string
    /// variable the rendering replaces whole is [`Self::location`]. Empty on
    /// every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub render_template: String,
    /// The `<sce:set name expr>` children of a `<sce:render>`, in document
    /// order: the value each hole of its template is given. Empty on every
    /// other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub render_sets: Vec<RenderSet>,
    /// `<sce:put key>` and `<sce:remove key>` (docs/adr/0108, D3): the key of
    /// the entry the statement writes, an expression for a key of a number, a
    /// bool, an enum, a text or a byte string, and the name of a record for a
    /// record key. On a `<foreach>` over a map, its `sce:key`: the name each
    /// entry's key is bound to (D5). The map the statement writes is
    /// [`Self::location`]. Empty on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
    /// `<sce:put outcome>` and `<sce:remove outcome>` (docs/adr/0108, D4): the
    /// variable of the standard outcome enum the statement writes what it did
    /// to, a full map among it; and `<sce:append outcome>` (docs/adr/0157, D4),
    /// the variable of `sce:std/collection/append_outcome.scxml` an append
    /// writes what it did to, a full, dropped or evicted append among it. Empty
    /// where the statement names none, and on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub outcome: String,
    /// `<sce:append on-full>` (docs/adr/0157, D4): what an append to a full
    /// list does, `refuse`, `drop-newest` or `evict-oldest`, as written.
    /// Empty where the append names none, which is `refuse`, and on every
    /// other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on_full: String,
    /// `<sce:append limit>` (docs/adr/0157, D4): the integer expression an
    /// append's list is full at for this statement, evaluated once before it.
    /// Empty where the append names none, and the list is full at its bound,
    /// and on every other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub limit: String,
    /// `<sce:link-close armed>` (docs/adr/0111, D3, as amended 2026-12-14):
    /// `discard` where the close asks the instance closed at once, what it
    /// armed returned unsent, as written. Empty where the close names none,
    /// and the instance is closed once what it armed is taken, and on every
    /// other action.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub armed: String,
    /// `<sce:call>` (docs/adr/0108, D6 items 2 and 3): the arguments the call
    /// hands its algorithm to write in place, read from the callee where the
    /// document's imports are resolved
    /// ([`crate::forge::type_ctx::StaticCallee::in_place_arguments`]): what the
    /// statement writes beside its location, and what a `<foreach>` around it
    /// copies a map for. SCE's reading of the callee, never authored, and so
    /// not serialized; empty on every other action.
    #[serde(skip)]
    pub in_place_arguments: Vec<String>,

    // SCE_MESH.md §13 — mesh metadata is not carried on individual
    // <send> actions. Communication pattern is inferred from event name
    // conventions (mesh::pattern), RPC reply pairing is inferred from
    // topology structure (mesh::topology::detect_rpc_pairs), and QoS is
    // a transport binding concern (deploy.yaml).
    /// SCE Protocol-Synthesis RFC §synth-5-O source traceability: post-preprocessor source
    /// position of the executable-content element this action
    /// represents (`<raise>` / `<send>` / `<assign>` / `<log>` /
    /// `<script>` / `<if>` / `<foreach>` / `<cancel>`). Populated by
    /// [`crate::parser::SCXMLParser::parse_executable_content_single`].
    /// Carries per-action attribution detail beyond the function-level
    /// SCE-MAP markers the templates emit; today this field is read by
    /// the pre-emit `validate_emission_provenance` walker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// The element's attributes as written and where, for the reason
    /// [`Transition::cond_spelling`] gives — so a refusal of a piece of
    /// `eventexpr` or `cond` names it as the author spelled it, on the row it
    /// sits on. One map rather than a field per attribute because this
    /// struct stands for every kind of executable content. Empty for an
    /// action no document produced. Not part of the IR.
    #[serde(skip)]
    pub spellings: crate::attribute_spelling::AttributeSpellings,
    /// The link a send over a link hands its value to (docs/adr/0111, D3), by
    /// its position in [`SCXMLModel::link_kinds`]: the link the handle its
    /// `targetexpr` names is a handle of, written where the document's imports
    /// are resolved (`crate::forge::link_send::resolve`). `None` for every
    /// other action. Not part of the IR.
    #[serde(skip)]
    pub link_send: Option<usize>,
    /// The link a close of one asks an instance of closed (docs/adr/0111, D3,
    /// as amended 2026-12-14), by its position in [`SCXMLModel::link_kinds`]:
    /// the link the handle its `link` names is a handle of, or the link its
    /// `every` names, written where the document's imports are resolved
    /// (`crate::forge::link_close::resolve`). `None` for every other action.
    /// Not part of the IR.
    #[serde(skip)]
    pub link_close: Option<usize>,
    /// The `expr` of a `<send>`'s `<content>` child, as written and where —
    /// the attribute [`Self::contentexpr`] was read from, which is not on
    /// this element and so not in [`Self::spellings`].
    #[serde(skip)]
    pub contentexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The `sce:answers` of a `<send>`, as written and where: the attribute
    /// [`Self::answers`] was read from, which carries a namespace and so is not
    /// in [`Self::spellings`].
    #[serde(skip)]
    pub answers_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The `sce:origin` of a `<send>`, as written and where, for the reason
    /// [`Self::answers_spelling`] gives.
    #[serde(skip)]
    pub observed_origin_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The `sce:version` of a `<send>`, as written and where, for the same
    /// reason.
    #[serde(skip)]
    pub observed_version_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// A `<script>` body as written and where — the element text
    /// [`Self::content`] was read from, so a refusal of a statement in it is
    /// placed on the row that statement sits on rather than at the
    /// `<script>` tag. `None` for any other action, for a body read from a
    /// `src`, and for one whose written text does not decode to exactly the
    /// body ([`crate::attribute_spelling::AttributeSpelling::of_character_data`]).
    #[serde(skip)]
    pub content_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The character data of a `<send>`'s inline `<content>` as written and
    /// where, for the reason [`DoneData::content_text_spelling`] gives: the place
    /// a lowering that finishes the text to another spelling rewrites it at.
    /// `None` for any other action, without inline text, and for a `<content>`
    /// holding an element.
    #[serde(skip)]
    pub content_text_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `sce:req` requirement IDs attached to this executable-content
    /// element. See [`Transition::req`] for the wire-format contract.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub req: Vec<RequirementId>,
    /// `sce:provenance` spec-document anchors attached to this
    /// executable-content element.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance: Vec<SpecProvenance>,
    /// `sce:unresolved` placeholder markers attached to this
    /// executable-content element.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<UnresolvedMarker>,
}

/// A statement over a graph (docs/adr/0165, D3): the graph it reads, the roots
/// its search starts from, and each result it names with the variable that
/// result is written to whole. A `<sce:prune>` writes the graph's two tables
/// besides.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GraphStatement {
    /// `graph`: the id of the graph the statement reads.
    pub graph: String,
    /// `roots`: an expression of the key type of the graph's `nodes`, or the
    /// name of a set of it. Empty where a `<sce:topological-order>` names
    /// none, and orders every vertex.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub roots: String,
    /// Each result the statement names, in the order its statement lists
    /// them ([`crate::forge::graph::Search::results`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<GraphResult>,
    /// The tables a `<sce:prune>` removes entries from, the `nodes` and the
    /// `edges` of its graph as the document declares it: what the statement
    /// writes beside its results, and what a `<foreach>` around it copies a
    /// map for. Read from the declaration where the statement is parsed,
    /// never authored on the statement, and so not serialized; empty for
    /// every other statement, and for a prune that names no graph of the
    /// document.
    #[serde(skip)]
    pub pruned: Vec<String>,
}

/// One result a statement over a graph names (docs/adr/0165, D3).
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GraphResult {
    /// The attribute that names it: `reached`, `hops`, `distance`,
    /// `parent`, `first`, `via`, `rank`, `cycle`, `outcome` or `removed`.
    pub name: String,
    /// The variable the result is written to.
    pub variable: String,
}

/// A graph, `<sce:graph id nodes edges tail head [weight] [symmetric]>` on the
/// root of a `datamodel="sce-static"` statechart (docs/adr/0165, D1): a name
/// for the relation the build reads off two of the document's map or set
/// variables. It holds no value: each statement that names it reads its two
/// tables where the statement runs.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GraphDecl {
    /// `id`: the name the statements name the graph by.
    pub id: String,
    /// `nodes`: the map or set variable whose keys are the vertices.
    pub nodes: String,
    /// `edges`: the map or set variable each of whose entries is one arc.
    pub edges: String,
    /// `tail`: the vertex an entry's arc leaves, an expression over the entry
    /// (`key`, and `row` for a map's value).
    pub tail: String,
    /// `head`: the vertex an entry's arc enters, as [`Self::tail`] is written.
    pub head: String,
    /// `weight`: the weight of an entry's arc, an expression over the entry
    /// of an unsigned integer type. Empty for a graph that declares none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weight: String,
    /// `symmetric="true"`: each entry is two arcs, one each way.
    pub symmetric: bool,
    /// The `<sce:graph>` element's position, where a refusal of the graph is
    /// placed. Not part of the IR.
    #[serde(skip)]
    pub source_location: Option<SourceLocation>,
    /// The element's attributes as written and where, for a refusal placed on
    /// one of them. Not part of the IR.
    #[serde(skip)]
    pub spellings: crate::attribute_spelling::AttributeSpellings,
}

/// One `<sce:set name expr>` of a `<sce:render>` (docs/adr/0087, section 3.1,
/// item 6): the hole `name` of the template is given the value of `expr`.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RenderSet {
    pub name: String,
    pub expr: String,
    /// Where `expr` is written, for a refusal placed on it. Not part of the
    /// IR, as [`ElseIfBranch::cond_spelling`] is not.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// W3C SCXML if/elseif branch
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ElseIfBranch {
    pub cond: String,
    /// The `<elseif>`'s `cond` as written and where, for the reason
    /// [`Transition::cond_spelling`] gives: the branch is its own element,
    /// often on a row its `<if>` does not share. `None` for a branch no
    /// document produced.
    #[serde(skip)]
    pub cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The `<elseif>` element's position, where a refusal of what the branch
    /// holds is placed. Not part of the IR.
    #[serde(skip)]
    pub source_location: Option<SourceLocation>,
    pub cond_cpp: String,
    pub cond_kt: String,
    /// See [`Action::native_cond`].
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_cond: String,
    /// See [`Action::native_cond_fails`].
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_cond_fails: bool,
    /// See [`Action::cond_cpp_transformed`].
    #[serde(default)]
    pub cond_cpp_transformed: String,
    pub is_pure_in_predicate: bool,
    /// See [`Action::is_cpp_condition`]. An `<elseif>` reaches the same
    /// arms its `<if>` does, so it needs the same answers — it lowered to
    /// `else if (false)` for the same reason and was fixed in the same
    /// pass.
    #[serde(default)]
    pub is_cpp_condition: bool,
    #[serde(default)]
    pub is_kt_condition: bool,
    /// The boolean [`cond`](Self::cond) has at build time — see
    /// [`Transition::cond_constant`]. An `<elseif>` reaches the same
    /// arms its `<if>` does, so it needs the same answer.
    pub cond_constant: Option<bool>,
    pub actions: Vec<Action>,
}

/// One block of executable content nested directly inside an action,
/// with everything a reader needs to handle it without naming the field
/// it came from.
///
/// ⭐ `cond` is here because leaving it out is what kept readers on the
/// raw fields. [`Action::nested_blocks`] used to yield the block alone,
/// so anything that also needed the `<elseif>` condition selecting that
/// block — the transition table's `elseif(...)` cell, the script-engine
/// analyzer deciding whether a branch condition needs an engine — had to
/// reach past the one definition and walk `elseif_branches` itself. A
/// definition that answers only half the question is a definition its
/// readers are forced to bypass.
/// What part an action's nested block plays, as a type rather than a
/// spelling.
///
/// ⭐ The fourth thing this definition owes its readers, and it was found
/// the way the other three were — by a reader bypassing it. A renderer
/// has to know each block's SYNTAX, so it matched on
/// [`NestedBlock::path`] strings (`"then_actions"`, `"else_actions"`),
/// which is naming the fields again with extra steps: the guard that
/// keeps those names inside this file caught it, and rightly.
///
/// ⚠ The point of an enum here rather than a documented string is that a
/// fifth block kind becomes a compile error at every reader instead of
/// falling into somebody's catch-all arm. A renderer that silently drew
/// a new kind as an `elif` is exactly the failure the single definition
/// exists to prevent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockRole {
    /// `<foreach>`'s body.
    Body,
    /// An `<if>`'s `then`, selected by the action's own `cond`.
    Then,
    /// One `<elseif>` branch, selected by [`NestedBlock::cond`].
    ElseIf,
    /// An `<if>`'s `else`, selected by nothing.
    Else,
}

#[derive(Debug, Clone)]
pub struct NestedBlock<'a> {
    /// The field path a `node_path` names this block by.
    pub path: String,
    /// What this block is FOR. See [`BlockRole`].
    pub role: BlockRole,
    /// The condition that selects THIS block, when the block declares
    /// one of its own — only `<elseif>` branches do. `then_actions` is
    /// selected by the action's own `cond`, `else_actions` by nothing,
    /// and `actions` is `<foreach>`'s body, so all three are `None`.
    pub cond: Option<&'a str>,
    /// How [`cond`](Self::cond) lowers — the same three answers an
    /// [`Action`] carries for its own condition.
    ///
    /// ⭐ Here for the reason [`cond`](Self::cond) itself is: a reader
    /// that has the text but not the decision has to reach past this
    /// definition to `elseif_branches` and read the fields, which is the
    /// second definition the type exists to prevent. The generator's
    /// check for a guard that reaches no lowering arm was written that
    /// way first and re-opened row S1 of `docs/SCE_NL_IR_CLOSURE.md`
    /// (2026-09-16) — the ledger caught it before the commit.
    pub cond_constant: Option<bool>,
    pub cond_is_native: bool,
    pub cond_is_pure_in: bool,
    /// Whether evaluating [`cond`](Self::cond) can fail and raise
    /// `error.execution` — the branch's own
    /// [`ElseIfBranch::native_cond_fails`], here for the reason `cond` is:
    /// the internal-queue bound counts each such condition (docs/adr/0076).
    pub cond_fails: bool,
    /// Where [`cond`](Self::cond) was written — the branch's own
    /// [`ElseIfBranch::cond_spelling`], here for the reason `cond` is.
    pub cond_spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
    /// Where the element that holds [`actions`](Self::actions) stands, when it
    /// is one within the action's own: an `<elseif>` or an `<else>`.
    pub source_location: Option<&'a SourceLocation>,
    pub actions: &'a [Action],
}

impl<'a> NestedBlock<'a> {
    fn unguarded(path: &str, role: BlockRole, actions: &'a [Action]) -> Self {
        NestedBlock {
            path: path.to_string(),
            role,
            cond: None,
            cond_constant: None,
            cond_is_native: false,
            cond_is_pure_in: false,
            cond_fails: false,
            cond_spelling: None,
            source_location: None,
            actions,
        }
    }
}

impl Action {
    /// Whether the statement the static lowering wrote for this action can fail
    /// and raise `error.execution` (docs/adr/0133): the one classification the
    /// lowering made of it, which [`Self::native_fails`] holds beside the
    /// statement it describes, so the internal queue bound
    /// ([`crate::internal_queue_bound`]) counts exactly the error paths each
    /// backend's dispatcher prints. `false` for an action no lowering wrote.
    pub fn statement_can_fail(&self) -> bool {
        !self.native_code.is_empty() && self.native_fails
    }

    /// Whether this `<if>`'s condition is emitted as backend code — the
    /// [`Transition::guard_is_native`] question for the `<if>` door, where the
    /// lowered slot is [`native_cond`](Self::native_cond).
    pub fn cond_is_native(&self) -> bool {
        self.is_cpp_condition || self.is_kt_condition || !self.native_cond.is_empty()
    }

    /// Whether this `<send>`'s delay is computed from the machine's fields when
    /// the send runs, under `datamodel="sce-static"`: the text
    /// [`native_delay`](Self::native_delay) holds, or the microseconds
    /// [`native_delay_us`](Self::native_delay_us) computes (docs/adr/0134). Either
    /// can be no time, which is the argument error.
    pub fn delay_is_native(&self) -> bool {
        !self.native_delay.is_empty() || !self.native_delay_us.is_empty()
    }

    /// §scxml-6.2.4: the pairs a `<send>` carries, the one list every reader of
    /// a send reads (the schema check, the judge of the static data model and
    /// the lowering of each backend): the `<param>`s the element writes, each
    /// name of its `namelist` as the `<param name="x" expr="x"/>` it
    /// abbreviates, and, where its `<content expr>` names a record whose
    /// `content_fields` the reader typed, each field as the
    /// `<param name="f" expr="holder.f"/>` that carries it: a record is the
    /// object of its fields, which is what the event's data is made of for the
    /// same pairs written as params (docs/adr/0086, section 5.2, amended
    /// 2026-12-03). `None` for a send whose content names no record, which
    /// carries the one value it computes, or has none.
    ///
    /// Each pair carries where it was written ([`Param::origin`]), which every
    /// reader of it after this one keeps: a name's `name_spelling` is its word of
    /// the `namelist` attribute, or the attribute where the word cannot be
    /// placed, and a field of the content's record is the `<content expr>` as
    /// written and where, the only place the model records of it.
    pub fn payload_pairs(
        &self,
        content_fields: Option<&[String]>,
    ) -> Vec<std::borrow::Cow<'_, Param>> {
        let written = self.params.iter().map(std::borrow::Cow::Borrowed);
        // Each name is placed at the word of the attribute it is, so a refusal
        // of it (a field the event's schema does not declare) names that word.
        let names = self.namelist.trim();
        let attribute = self.spellings.get("namelist");
        let mut searched = 0;
        let named = names.split_whitespace().map(move |name| {
            let start = names[searched..]
                .find(name)
                .map_or(searched, |at| searched + at);
            searched = start + name.len();
            std::borrow::Cow::Owned(Param {
                name: name.to_string(),
                name_spelling: attribute
                    .and_then(|spelling| spelling.piece_trimmed(start..searched))
                    .or_else(|| attribute.cloned()),
                expr: name.to_string(),
                origin: PairOrigin::Namelist,
                ..Param::default()
            })
        });
        let holder = self.contentexpr.trim();
        let content = PairOrigin::Content {
            expr: holder.to_string(),
            spelling: self.contentexpr_spelling.clone(),
        };
        let fields = content_fields.unwrap_or_default().iter().map(move |field| {
            std::borrow::Cow::Owned(Param {
                name: field.clone(),
                expr: format!("{holder}.{field}"),
                origin: content.clone(),
                ..Param::default()
            })
        });
        written.chain(named).chain(fields).collect()
    }

    /// [`Self::payload_pairs`] made the send's own `params`, and the
    /// `namelist` and a `<content expr>` that names a record cleared, so a
    /// backend that reads one list of pairs reads them all, as it does for an
    /// `<invoke>`'s ([`ScxmlInvokeInfo::arguments`]). A content that names no
    /// record (`content_fields` `None`) is left as it is: it is the one value the
    /// event carries.
    ///
    /// Each pair keeps where it was written ([`Param::origin`]), so a reader
    /// after the fold names the `namelist` or the `<content expr>` the author
    /// wrote, and never a `<param>` the document does not hold.
    pub fn fold_payload_into_params(&mut self, content_fields: Option<&[String]>) {
        let pairs: Vec<Param> = self
            .payload_pairs(content_fields)
            .into_iter()
            .map(std::borrow::Cow::into_owned)
            .collect();
        self.params = pairs;
        self.namelist.clear();
        if content_fields.is_some() {
            self.contentexpr.clear();
        }
    }

    /// Which of this struct's fields each `action_type` actually uses.
    ///
    /// ⭐ Why this table exists. [`Action`] carries nine kinds of
    /// executable content in ONE flat struct with a `String` tag, and
    /// until this table there was nowhere that said which fields belong
    /// to which tag: the per-backend template branches were the de facto
    /// definition, nine copies of an answer nobody had written down. A
    /// reader asking "what can a `<send>` carry" had to read six
    /// template trees and intersect them.
    ///
    /// # How it was derived, and why not by reading the templates
    ///
    /// Measured 2026-09-20 over 587 documents (the forge, integration
    /// and example fixtures plus the generated W3C corpus): every
    /// `Action` in the emitted IR was grouped by tag and its fields
    /// counted — **by non-default value, not by key presence**, because
    /// most fields here are plain `String` / `bool` / `i64` and
    /// serialize whether or not the author wrote anything. Counting keys
    /// reports 38 fields for every tag and says nothing.
    ///
    /// Reading the templates instead was rejected: a source scan is
    /// only as precise as its pattern, and the same session had already
    /// produced a false positive that way.
    ///
    /// # The split, and what it is for
    ///
    /// [`Self::authored_fields`] is what an author writes.
    /// [`Self::derived_fields`] is what the parser and analyzer compute
    /// onto the same struct — `delay_us` from `delay`, `auto_send_id`
    /// for a `<send>` with no id, the per-backend `cond_cpp` /
    /// `cond_kt` lowerings. A surface that shows a reviewer the derived
    /// half is showing them SCE's arithmetic, not their document.
    ///
    /// ⚠ `native_action` has NO instance in either corpus, so its row is
    /// the one not derived from data. It is taken from the field's own
    /// name and marked here rather than left out, because an absent row
    /// and an empty row read the same. `sce-build/tests/` holds the
    /// check that keeps the rest true.
    pub fn authored_fields(action_type: &str) -> &'static [&'static str] {
        match action_type {
            "assign" => &["location", "expr", "content"],
            "cancel" => &["sendid", "sendidexpr"],
            "foreach" => &["array", "item", "index", "key", "actions"],
            "if" => &["cond", "then_actions", "else_actions", "elseif_branches"],
            "log" => &["label", "expr"],
            "native_action" => &[
                "native_action_name",
                "native_action_effect",
                "native_action_released_by",
                "params",
            ],
            "raise" => &["event"],
            "sce_append" => &["location", "expr", "on_full", "limit", "outcome"],
            "sce_reach"
            | "sce_breadth_first"
            | "sce_shortest_paths"
            | "sce_topological_order"
            | "sce_prune" => &["graph_statement"],
            "sce_call" => &["expr", "location"],
            "sce_clear" => &["location"],
            "sce_handle_end" => &["location"],
            // A close of a link (docs/adr/0111, D3, as amended 2026-12-14): the
            // handle of the one instance it asks closed, or the alias of the
            // link every instance of which it asks, and how.
            "sce_link_close" => &["location", "target", "armed"],
            // A send over a link (docs/adr/0111, D3): the row it encodes, the
            // handle of the instance, the id its failure carries and the
            // fields of the value, under the type that makes it one.
            "sce_link_send" => &["event", "targetexpr", "send_type", "id", "params"],
            "sce_put" => &["location", "key", "expr", "outcome"],
            "sce_remove" => &["location", "key", "expr", "outcome"],
            "sce_lift" => &[
                "lift_text",
                "lift_schema",
                "lift_codec",
                "location",
                "lift_refusal",
            ],
            "sce_print" => &["expr", "print_schema", "location", "print_refusal"],
            "sce_render" => &["render_template", "location", "render_sets"],
            "sce_dynamic_error" | "sce_setverdict" | "sce_start_timer" | "sce_stop_timer" => {
                &["test_statement"]
            }
            "script" => &["content"],
            "send" => &[
                "event",
                "eventexpr",
                "target",
                "targetexpr",
                "targets",
                "send_type",
                "typeexpr",
                "types",
                "delay",
                "delayexpr",
                "id",
                "idlocation",
                "namelist",
                "params",
                "content",
                "contentexpr",
                // A `test-component`'s send names its template
                // (docs/SCE_TEST_PROFILE.md §11.5).
                "test_template",
                // The request a reply answers (docs/adr/0240, D1).
                "answers",
                // What an observation is of, and the version it says of it
                // (docs/adr/0238, step 8).
                "observed_origin",
                "observed_version",
            ],
            _ => &[],
        }
    }

    /// Fields SCE computes onto an action of this tag. Never authored,
    /// and never part of what a reviewer is asked to approve.
    pub fn derived_fields(action_type: &str) -> &'static [&'static str] {
        match action_type {
            "if" => &[
                "cond_cpp",
                "cond_cpp_transformed",
                "cond_kt",
                "cond_constant",
                "is_cpp_condition",
                "is_kt_condition",
                "is_pure_in_predicate",
                "if_ordinal",
            ],
            "script" => &[
                "content_transformed",
                "content_kt",
                "is_cpp_function",
                "is_kt_function",
            ],
            // The statement the `sce-static` Kotlin lowering writes.
            "sce_append" | "sce_clear" => &["content_kt"],
            "send" => &[
                "auto_send_id",
                "delay_us",
                "delay_invalid",
                "send_type_host_served",
                "send_type_unsupported",
                "target_unsupported",
                "is_static_literal",
                "static_value",
            ],
            _ => &[],
        }
    }

    /// The twenty-nine tags an `action_type` can hold, in the order the parser
    /// and the template branches list them. `sce_append` / `sce_clear` are a
    /// `sce-static` list's statements (`<sce:append>` / `<sce:clear>`), the
    /// second a map's too, `sce_put` / `sce_remove` a map's or a set's
    /// (`<sce:put>` / `<sce:remove>`, docs/adr/0108, which the Interpreter and
    /// Rust lower), `sce_call` the statement that calls an algorithm that
    /// writes a map in place (`<sce:call>`, docs/adr/0108, D6 item 2, which no
    /// lane lowers yet),
    /// `sce_lift` the statement that reads a text into a record or keeps why
    /// it could not (`<sce:lift>`, docs/adr/0087), `sce_print` the statement
    /// that prints a value as the JSON text of its schema or keeps why it could
    /// not (`<sce:print>`, docs/adr/0185), `sce_render` the
    /// statement that renders a text template into a string variable
    /// (`<sce:render>`, docs/adr/0087), `sce_handle_end` the statement that
    /// ends the host handle a variable names from the machine's side
    /// (`<sce:handle-end>`, docs/adr/0111, D3), `sce_link_send` the statement
    /// that sends one value over an instance of a link as one frame
    /// (`<send type="sce:link">`, docs/adr/0111, D3), which is no send of an
    /// Event I/O Processor and so no `send`, `sce_link_close` the statement
    /// that asks the host to close an instance of a link, or each
    /// (`<sce:link-close>`, docs/adr/0111, D3, as amended 2026-12-14), `sce_reach`,
    /// `sce_breadth_first`, `sce_shortest_paths`, `sce_topological_order` and
    /// `sce_prune` the statements over a graph (docs/adr/0165, D3,
    /// [`crate::forge::graph::Search`]), and `sce_setverdict`,
    /// `sce_start_timer`, `sce_stop_timer` and `sce_dynamic_error` a test
    /// component's statements
    /// ([`crate::test_component::TestStatement::ACTION_TYPES`]), each prefixed
    /// so no reader mistakes it for an SCXML element's name.
    pub const TAGS: &'static [&'static str] = &[
        "assign",
        "cancel",
        "foreach",
        "if",
        "log",
        "native_action",
        "raise",
        "sce_append",
        "sce_breadth_first",
        "sce_call",
        "sce_clear",
        "sce_dynamic_error",
        "sce_handle_end",
        "sce_lift",
        "sce_link_close",
        "sce_link_send",
        "sce_print",
        "sce_prune",
        "sce_put",
        "sce_reach",
        "sce_remove",
        "sce_render",
        "sce_setverdict",
        "sce_shortest_paths",
        "sce_start_timer",
        "sce_stop_timer",
        "sce_topological_order",
        "script",
        "send",
    ];

    /// Every block of executable content nested DIRECTLY inside this
    /// action, in document order, each with the field path a `node_path`
    /// names it by.
    ///
    /// ⭐ The one definition of what "inside an action" means. Before it
    /// existed every reader of the action tree wrote its own recursion
    /// and chose its own depth, and the readers of annotations chose
    /// none: the requirements walk, the unresolved report, the
    /// `--strict-unresolved` gate and block inheritance all stopped at
    /// the top level, so an `sce:req` or `sce:unresolved` on an action
    /// inside `<if>` / `<foreach>` was stored by the parser and read by
    /// nobody. `an_annotation_the_model_holds_is_one_every_reader_reaches.rs`
    /// holds the readers to the model itself rather than to this list.
    ///
    /// The shapes are exclusive by `action_type` — `<foreach>` fills
    /// `actions`, `<if>` fills the branches — but all are listed
    /// unconditionally, because an empty block costs nothing and a
    /// list keyed on the type would be a second place to forget one.
    ///
    /// ⚠ [`Self::nested_blocks_mut`] lists the same blocks in the same
    /// order. Rust cannot share one body between the two borrows; the
    /// test above pins both against the serialised model, so a block
    /// added to one and not the other goes red.
    pub fn nested_blocks(&self) -> Vec<NestedBlock<'_>> {
        let mut blocks: Vec<NestedBlock<'_>> = vec![
            NestedBlock::unguarded("actions", BlockRole::Body, self.actions.as_slice()),
            NestedBlock::unguarded(
                "then_actions",
                BlockRole::Then,
                self.then_actions.as_slice(),
            ),
        ];
        for (k, branch) in self.elseif_branches.iter().enumerate() {
            blocks.push(NestedBlock {
                path: format!("elseif_branches[{k}].actions"),
                role: BlockRole::ElseIf,
                cond: Some(branch.cond.as_str()),
                cond_constant: branch.cond_constant,
                cond_is_native: branch.is_cpp_condition
                    || branch.is_kt_condition
                    || !branch.native_cond.is_empty(),
                cond_is_pure_in: branch.is_pure_in_predicate,
                cond_fails: branch.native_cond_fails,
                cond_spelling: branch.cond_spelling.as_ref(),
                source_location: branch.source_location.as_ref(),
                actions: branch.actions.as_slice(),
            });
        }
        blocks.push(NestedBlock {
            source_location: self.else_location.as_ref(),
            ..NestedBlock::unguarded(
                "else_actions",
                BlockRole::Else,
                self.else_actions.as_slice(),
            )
        });
        blocks
    }

    /// The arms of an `<if>` as they are lowered: each condition's lowered
    /// text with its block, the `<if>` first and each `<elseif>` after it in
    /// document order, and the block of the `<else>`, empty where none is
    /// written.
    pub fn lowered_if_arms(&self) -> (Vec<(&str, &[Action])>, &[Action]) {
        let first = (self.native_cond.as_str(), self.then_actions.as_slice());
        let arms = std::iter::once(first)
            .chain(
                self.elseif_branches
                    .iter()
                    .map(|branch| (branch.native_cond.as_str(), branch.actions.as_slice())),
            )
            .collect();
        (arms, self.else_actions.as_slice())
    }

    /// Where the `<elseif>` stands that is the `nth` of this action, from one.
    fn elseif_location(&self, nth: usize) -> Option<&SourceLocation> {
        let branch = self.elseif_branches.get(nth.checked_sub(1)?)?;
        branch.source_location.as_ref()
    }

    /// [`SCXMLModel::too_deep_at`] where the action at `at` is this one, which the
    /// element at `within` holds, or one within it.
    fn too_deep_at<'a>(
        &'a self,
        at: &SourceLocation,
        elseif: usize,
        within: Option<&'a SourceLocation>,
    ) -> Option<&'a SourceLocation> {
        let own = self.source_location.as_ref();
        let blocks = self.nested_blocks();
        if own == Some(at) {
            let holds_content = blocks.iter().any(|block| !block.actions.is_empty());
            let element = if holds_content { own } else { within.or(own) };
            return self.elseif_location(elseif).or(element);
        }
        blocks.into_iter().find_map(|block| {
            let within = block.source_location.or(own);
            let mut actions = block.actions.iter();
            actions.find_map(|action| action.too_deep_at(at, elseif, within))
        })
    }

    /// Visit this action and every action nested inside it, depth first
    /// in document order, through [`Self::nested_blocks`] — so a reader
    /// that walks with this cannot stop at a depth of its own choosing.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Action)) {
        visit(self);
        for block in self.nested_blocks() {
            for action in block.actions {
                action.walk(visit);
            }
        }
    }

    /// Whether this `<send>` waits before it is delivered (docs/adr/0132): it
    /// writes a `delay` other than none, or a `delayexpr`, as written or as
    /// the static lowering left it. A delay of a `delayexpr` is known only when
    /// the send runs and may be none, and a written one may be refused
    /// ([`Self::delay_invalid`]), so this says the send may wait, which is
    /// what a reader that bounds what waits must count.
    pub fn delays(&self) -> bool {
        self.delay_is_native()
            || !self.delayexpr.is_empty()
            || self.delay_us > 0
            || (!self.delay.is_empty() && self.delay != "0s" && self.delay != "0ms")
    }

    /// An `<if>` carrying one `then` block.
    ///
    /// ⭐ The third thing a definition of "inside an action" owes its
    /// readers. [`Self::nested_blocks`] lets them READ the blocks and
    /// [`Self::nested_blocks_mut`] lets them REWRITE what is already
    /// there, but nothing let them BUILD one — so every builder spelled
    /// `then_actions` itself, which is the same second definition the
    /// other two exist to prevent. Further shapes (`else`, `<elseif>`,
    /// `<foreach>`) belong here beside this one rather than at their
    /// call sites.
    pub fn if_then(cond: impl Into<String>, then_actions: Vec<Action>) -> Self {
        Action {
            action_type: "if".to_string(),
            cond: cond.into(),
            then_actions,
            ..Default::default()
        }
    }

    /// Add an `<elseif>` branch to an `<if>` already built.
    ///
    /// ⭐ The shape [`Self::if_then`]'s own note said belonged here rather
    /// than at a call site. A builder that reads its input a line at a
    /// time cannot know the branches when it makes the `<if>`: it meets
    /// `elif` afterwards and has to reach back. With nothing to reach
    /// with it wrote `elseif_branches` itself — the second definition the
    /// other three exist to prevent — and the property that only the
    /// model and the parser name those fields stopped holding.
    pub fn push_elseif(&mut self, cond: impl Into<String>, actions: Vec<Action>) {
        self.elseif_branches.push(ElseIfBranch {
            cond: cond.into(),
            actions,
            ..Default::default()
        });
    }

    /// Give an `<if>` already built its `else` block.
    ///
    /// ⚠ Replaces rather than appends, because §scxml-4.3 gives an `<if>`
    /// one `<else>`: a second one is the document saying something it
    /// cannot mean, and appending would make the two silently both true.
    pub fn set_else(&mut self, actions: Vec<Action>) {
        self.else_actions = actions;
    }

    /// [`Self::nested_blocks`], mutably, for a pass that rewrites what
    /// it finds — block annotation inheritance is one.
    pub fn nested_blocks_mut(&mut self) -> Vec<&mut Vec<Action>> {
        let mut blocks = vec![&mut self.actions, &mut self.then_actions];
        for branch in &mut self.elseif_branches {
            blocks.push(&mut branch.actions);
        }
        blocks.push(&mut self.else_actions);
        blocks
    }

    /// Each `<elseif>` branch of this `<if>`, for a pass that rewrites how a
    /// branch's CONDITION lowers — a backend's native lowering of a typed
    /// data model (docs/SCE_ACCEPTED_SUBSET.md §2.15).
    ///
    /// Here beside [`Self::nested_blocks_mut`] for the reason that one is: a
    /// branch's condition is not a block, so the block accessors cannot hand
    /// it out, and a caller reaching for the field itself would be the second
    /// definition of what lies inside an action those accessors exist to
    /// prevent.
    pub fn branch_conditions_mut(&mut self) -> impl Iterator<Item = &mut ElseIfBranch> {
        self.elseif_branches.iter_mut()
    }

    /// Each `<elseif>` branch of this `<if>`, for a pass that reads how a
    /// branch's CONDITION lowers (a native condition the generated code
    /// hands to the engine), for the reason [`Self::branch_conditions_mut`]
    /// is here: a condition is not a block, and a reader naming the field
    /// would be a second definition of what lies inside an action.
    pub fn branch_conditions(&self) -> impl Iterator<Item = &ElseIfBranch> {
        self.elseif_branches.iter()
    }
}

/// Where a pair of the data a `<send>` or a `<donedata>` carries was written
/// ([`Action::payload_pairs`], [`DoneData::payload_pairs`]), which a refusal of
/// it names and is placed at: its own `<param>`, the `namelist` attribute its
/// name is in, or the `<content expr>` whose record holds it as a field. Kept on
/// the pair ([`Param::origin`], [`DoneDataParam::origin`]) when the pairs are
/// folded into the element's params, so what the author wrote is named by every
/// reader, before the fold and after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PairOrigin {
    /// A `<param>` the element writes.
    #[default]
    Param,
    /// A name of the element's `namelist`.
    Namelist,
    /// A field of the record the element's `<content expr>` names: the
    /// expression as written, and the attribute it is written in.
    Content {
        expr: String,
        spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
}

/// §scxml-6.2.4: Send parameter
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Param {
    pub name: String,
    /// The `name` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives: a refusal of the name (a field
    /// the event's schema does not declare) names it on the column it is
    /// written at, not where the `<param>` begins.
    #[serde(skip)]
    pub name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    pub expr: String,
    /// The `expr` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    /// The `location` attribute as written and where — it is read through
    /// the same value seam `expr` is, so it is refused the same way.
    #[serde(skip)]
    pub location_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Where the pair was written ([`PairOrigin`]): a `<param>` of its own, a
    /// name of the `namelist`, or a field of the record a `<content expr>`
    /// names, which [`Action::fold_payload_into_params`] made a param and which
    /// a refusal names as the `<content expr>` it is.
    #[serde(skip)]
    pub origin: PairOrigin,
    pub is_static_literal: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub static_value: String,
    /// `true` when this pair is envelope metadata the build put on a lowered
    /// request rather than a value the author sent — SCE_MESH.md §mesh-9.5's
    /// `_mesh_event` and `_mesh_deadline_ms` on a host-served
    /// `<invoke type="sce:mesh-rpc">`. The host still receives it among the
    /// params; it is left out of the request's payload, which §mesh-9.5 says
    /// excludes the reserved names. Decided here, at build time, so no engine
    /// has to know which names are reserved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub envelope_metadata: bool,
    /// `lent="true"` on an `<sce:arg>` (docs/adr/0111, D7): the argument hands
    /// the host the view that holds the slot a lent byte string lies in, in place
    /// of the bytes for the call. Its `expr` is a whole `_event.data.<f>` that
    /// holds a slot (`crate::forge::lent`). `false` for every other param.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lent: bool,
    /// The `<param>` element's own position.
    ///
    /// Distinct from `location` above, which is the W3C
    /// `<param location="X"/>` attribute (a data-model expression).
    /// This is the coordinate a rejection of *this* param reports:
    /// SCE_ERROR_CONTRACT.md §2.2 has the consumer open `location.file`
    /// and edit at `location.line`, so a diagnostic naming a param's
    /// value has to point at the param, not at the enclosing `<send>`
    /// — that line does not contain the value being rejected.
    /// `Variable::source_location` exists for the same reason on the
    /// `<data>` side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// Codegen-internal: under `datamodel="sce-static"`, this `<param>`'s
    /// value as an expression in the backend's own language, read from the
    /// machine's fields, of the type the backend's wire helpers take for it
    /// (Kotlin: a `Boolean`, a `Long`, a `Double` or a `String`; Rust: a
    /// `ScriptValue`). Empty for a param that is a static literal, and for
    /// every param of a document under another data model, which a script
    /// engine evaluates. Set by [`crate::forge::static_lowering`], never by the
    /// parser, so it is outside the IR contract — but the templates read it
    /// through the serialized model, as they read [`Action::native_code`].
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_value: String,
    /// Codegen-internal: whether [`Self::native_value`] is not a value but the
    /// statements that write a composed value where the pair of this param
    /// stands (docs/adr/0086, section 5.3), for a backend that has no value a
    /// composed param could be held in until it is written (C11,
    /// [`crate::forge::static_lowering::StaticTarget::composed_param_writes`]).
    /// The template names the pair, and the statements write its value.
    /// `false` for every other param. Set by [`crate::forge::static_lowering`],
    /// outside the IR contract, for the reason [`Self::native_value`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_writes: bool,
    /// Codegen-internal: under `datamodel="sce-static"`, the value an
    /// `<invoke type="scxml">` hands the child's variable named
    /// [`Self::name`] (§scxml-6.4.1), as an expression in the backend's own
    /// language of that variable's own type, read from the invoking machine's
    /// fields. A `namelist` name is lowered to the same shape, as the `<param>`
    /// it abbreviates. Empty for every other param. Set by
    /// [`crate::forge::static_lowering`], outside the IR contract, for the
    /// reason [`Self::native_value`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_seed: String,
    /// Codegen-internal: the backend's spelling of the type of the child
    /// variable [`Self::native_seed`] lands in, for a backend that must name
    /// the type of a value it holds while it learns whether it could be
    /// computed — C11, which cannot ask an expression for its type, and Go,
    /// which makes a literal declared by `:=` an `int` or a `float64`
    /// whatever the variable's type. Empty wherever [`Self::native_seed`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_seed_type: String,
    /// Codegen-internal: whether [`Self::native_seed`] is the whole optional
    /// value of a child variable declared `optional<T>` (docs/adr/0055, step
    /// 10), of the backend's one optional type, and not a value of the type the
    /// child's `InvokeParams` slot wraps in an optional of its own. The slot of
    /// such a variable is the optional type itself, so a seed that is absent is
    /// a value not handed. `false` for every other param.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_seed_optional: bool,
    /// Codegen-internal: whether [`Self::native_value`] or
    /// [`Self::native_seed`] can fail — a checked integer operation. Then it
    /// is not an expression but one that must run where its failure is
    /// received. A failure raises `error.execution`: a `<send>`'s refuses its
    /// message whole, nothing delivered and the block ended (§scxml-6.2,
    /// §scxml-4.9; docs/adr/0167, D1), and an `<invoke>`'s leaves the pair out
    /// (§scxml-5.7.1), as one a script engine could not evaluate does.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_fails: bool,
    /// Codegen-internal: the lower count of the field a `<send>` writes this
    /// param's list into that the list's own type does not prove, which the
    /// send holds it to when it runs (docs/adr/0086, section 15.6); `None` for
    /// every other param. A list short of it is a value the event cannot
    /// carry, named as such: the event is refused whole, as a value that cannot
    /// be computed refuses it (docs/adr/0167, D1), one
    /// `error.execution` and nothing delivered, and the error ends the block
    /// (§scxml-4.9). Sent without the pair instead, the event is refused again
    /// where it is read, a second error for the one short list. A template
    /// whose `<send>` reads the count's failure through [`Self::native_fails`]
    /// reads this to end the send there. Set by
    /// [`crate::forge::static_lowering`], outside the IR contract, for the
    /// reason [`Self::native_value`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_absent")]
    #[cfg_attr(test, schemars(skip))]
    pub native_send_least: Option<u32>,
    /// Codegen-internal: the place that holds the list
    /// [`Self::native_send_least`] holds to its count, as the target reads it;
    /// `None` wherever that is. A target that leaves the send to an engine of
    /// its own (the Interpreter) cannot end a send from inside a param, whose
    /// failure §scxml-5.7.1 has the message survive, so it holds the count as
    /// one of the send's own arguments instead, read from this place. No
    /// template reads it. Set by [`crate::forge::static_lowering`], outside
    /// the IR contract, for the reason [`Self::native_value`] gives.
    #[serde(skip)]
    pub native_send_held: Option<String>,
}

/// The one source a `<data sce:from>` names under `datamodel="sce-static"`
/// (docs/adr/0109, D12): the machine's deployment ([`Variable::from_deployment`]).
pub const DEPLOYMENT_SOURCE: &str = "deployment";

/// The other source a `<data sce:from>` names under `datamodel="sce-static"`
/// (docs/adr/0114, D1): the facts of the session's journal, of which the
/// variable is a fold ([`Variable::from_journal`]).
pub const JOURNAL_SOURCE: &str = "journal";

/// The third source a `<data sce:from>` names under `datamodel="sce-static"`
/// (docs/adr/0206, D1): whoever opens the machine, which gives the value once,
/// before any variable is declared, for the machine's life
/// ([`Variable::from_open`]).
pub const OPEN_SOURCE: &str = "open";

/// The range an input declares with `sce:range-min` and `sce:range-max`
/// (docs/adr/0172, D1a), each end at the bound written or, where none is, at its
/// type's own: the values its host can hand, which the analyses read the input
/// over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InputRange {
    /// The least value the input holds.
    pub min: i128,
    /// The most value the input holds.
    pub max: i128,
}

/// §scxml-5.2: Datamodel variable
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Variable {
    pub id: String,
    /// The condition under which this variable is present (ADR 0057 §7); see
    /// [`State::presence`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this variable's `<data>` carries itself; see
    /// [`State::requires`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
    pub expr: String,
    /// The `expr` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives. `None` for a variable no
    /// document produced. Not part of the IR.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    pub src: String,
    pub content: String,
    /// The `<data>` element's position, so a build that must stay
    /// pure-static can anchor a `datamodel-variable-init` script-engine
    /// cause on the line that costs it (SCE_ERROR_CONTRACT.md §10.4).
    pub source_location: Option<SourceLocation>,
    /// Classified type: int, string, bool, runtime
    #[serde(rename = "type")]
    pub var_type: String,
    /// The type `sce:type` declares, in the Forge value-type grammar.
    /// Present exactly when the document declares
    /// [`Datamodel::SceStatic`], which requires it on every `<data>`
    /// (docs/SCE_ACCEPTED_SUBSET.md §2.15). Under any other data model an
    /// `sce:type` is the authoring tool's typed I/O declaration and is not
    /// carried here.
    ///
    /// A list, text or byte string variable states its bound in the type
    /// (docs/adr/0086, section 1.2), the legacy `sce:capacity` read as that
    /// bracket: [`Self::capacity`] and [`Self::limit`] read it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_type: Option<crate::forge::model::AlgorithmValueType>,
    /// The `sce:type` attribute as written and where, so a rule that
    /// judges the declared type can place its refusal on it. Not part
    /// of the IR.
    #[serde(skip)]
    pub value_type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// A `record:<alias>` variable's initial value: one `<sce:set name
    /// expr>` per field of the schema, built whole the way an algorithm's
    /// record local is (SCE_FORGE.md §4.12). Empty for any other variable.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub record_fields: Vec<crate::forge::model::RecordFieldInit>,
    /// `sce:direction` under `datamodel="sce-static"`: `out` publishes the
    /// variable — the host reads it and the snapshot carries it — and
    /// `internal`, the default, keeps it the machine's own. `in` declares an
    /// input (docs/adr/0172, D1): a value the host holds and the machine reads,
    /// sampled once when each turn opens (D2), with no value of the document's,
    /// written by no statement and held by no saved state ([`Self::is_input`]).
    /// `None` under any other data model, where the attribute is the authoring
    /// tool's input/output declaration and the model does not carry it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<crate::forge::model::Direction>,
    /// The range an input declares (docs/adr/0172, D1a): the values its host's
    /// method answers, which the analyses read the input over. `None` for an
    /// input that declares none, read over its whole type, and for every other
    /// variable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_range: Option<InputRange>,
    /// `sce:from="deployment"` under `datamodel="sce-static"`
    /// (docs/adr/0109, D12): the deployment supplies the value, which the
    /// machine reads when it starts and never writes. It has no initial value
    /// of the document's, holds a value of its type from the start on, and is
    /// not part of a saved state, so a restore takes the deployment's current
    /// value. `false` for every other variable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_deployment: bool,
    /// `sce:settled="<name>"` beside `sce:from="deployment"` (docs/adr/0116, the
    /// amendment of 2026-12-27): what the machine keeps is of this value, so
    /// the store of a server holds every later start to the one its first
    /// start brought, under the name. The value is a text or a variant of an
    /// enum, which a store compares and a refusal says. `None` for every other
    /// variable. Not part of the IR: a machine is built from the value as from
    /// any other, and the program of a server is what reads the name
    /// (`crate::mesh::server_program`).
    #[serde(skip)]
    pub settled: Option<String>,
    /// `sce:from="journal"` under `datamodel="sce-static"` (docs/adr/0114,
    /// D1): the variable is held to the facts of the session's journal, written
    /// only by its initial value and by a transition whose event is an entry's,
    /// so its value is a fold of the entries the session said or took in, in
    /// their order. `false` for every other variable. Judged where the document
    /// is read ([`crate::forge::journal::refuse_journal_values_written_elsewhere`]);
    /// not part of the IR.
    #[serde(skip)]
    pub from_journal: bool,
    /// `sce:from="open"` under `datamodel="sce-static"` (docs/adr/0206, D1):
    /// an open value, given by whoever opens the machine and held unchanged
    /// for its life; a bound of a variable's type may name it (`[@room]`,
    /// D2). It is an unsigned integer of at most 32 bits, declared in the
    /// document's own datamodel, takes no value of the document's, and no
    /// statement writes it. `false` for every other variable. Not part of the
    /// IR: no lane renders a machine that declares one yet
    /// ([`crate::forge::codegen_matrix::OPEN_VALUE_BACKENDS`]).
    #[serde(skip)]
    pub from_open: bool,
    /// The range an open value declares with `sce:range-min` and
    /// `sce:range-max` (docs/adr/0206, D1), each end at the bound written or at
    /// its type's own: its most is the build maximum every open bound naming
    /// it is sized at, and its least the value at which the build proves what
    /// a place of that bound holds. `None` for every other variable. Not part
    /// of the IR, as [`Self::from_open`] is not.
    #[serde(skip)]
    pub open_range: Option<InputRange>,
    /// `sce:type="handle:<kind>"` under `datamodel="sce-static"`
    /// (docs/adr/0111, D3): the kind of host handle whose index the variable
    /// holds. Its [`Self::value_type`] is the record
    /// `sce:std/collection/slot_index.scxml` under the alias the document
    /// imports it by ([`SCXMLModel::host_handle_record`]), and it starts as
    /// an index that names no entry ([`HOST_HANDLE_NO_ENTRY`]). Only a
    /// handle of this kind is stored in it, and only `<sce:handle-end>` ends
    /// the handle it names. `None` for every other variable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_handle: Option<String>,
    /// `sce:type="link:<alias>"` under `datamodel="sce-static"`
    /// (docs/adr/0111, D1): the alias of the imported link whose instance's
    /// handle the variable holds. Its [`Self::value_type`] is the record
    /// `sce:std/collection/slot_index.scxml`, and it starts as a handle that
    /// names no instance ([`HOST_HANDLE_NO_ENTRY`]). Only a handle of an
    /// instance of that link is stored in it. `None` for every other variable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// The most bytes the blobs of the references the variable's own type names
    /// may hold (docs/adr/0153, D7), `sce:max-size` with its name; one a field
    /// of a record it holds names is bounded by that field. `None` for every
    /// other variable. Not part of the IR, as the limit of any bound is not.
    #[serde(skip)]
    pub blob: Option<crate::forge::value_type::BlobBound>,
    /// §scxml-5.3: each backend's name for this variable's typed reader.
    /// Set only on the entries of [`SCXMLModel::readable_variables`], by
    /// [`crate::reader_names::assign`]; templates spell the reader from
    /// this and from nothing else.
    #[serde(default)]
    pub reader: Option<crate::reader_names::ReaderNames>,
    /// `sce:req` requirement IDs attached to this `<data>` — a value the
    /// document decides, which a requirement can be the reason for as
    /// much as a transition can. See [`Transition::req`] for the
    /// wire-format contract.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub req: Vec<RequirementId>,
    /// `sce:provenance` spec-document anchors attached to this `<data>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance: Vec<SpecProvenance>,
    /// `sce:unresolved` / `sce:assumed` markers attached to this `<data>`.
    ///
    /// ⚠ The place an author most often records a guess: a threshold the
    /// specification names without a number is a variable's initial
    /// value. Until this field existed the marker was accepted by the
    /// grammar and dropped by the parser, so `sce-codegen unresolved`
    /// listed every other guess in the document and not this one
    /// (measured 2026-09-28: two of seven markers one document wrote).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<UnresolvedMarker>,
}

/// A variable that holds the value of a view, `<data id sce:view="Alias">` under
/// `datamodel="sce-static"` (docs/adr/0151, D9): the view the document imports
/// under `Alias`, over the tables each `<sce:bind>` child names, kept by the
/// machine as each statement that writes a table changes it. Its variable is in
/// `SCXMLModel::variables`, of the record the build derives for the view's
/// value; this is what the variable is held to.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct HeldView {
    /// The id of the variable.
    pub id: String,
    /// The alias the document imports the view under.
    pub view: String,
    /// Each `<sce:bind>` child, in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<ViewBinding>,
    /// The position of the `<data>` element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// The view as the build resolved it against the imports, where the
    /// document is read with them; not part of the IR.
    #[serde(skip)]
    pub resolved: Option<crate::forge::view::held::ResolvedView>,
}

/// One `<sce:bind table expr [view] [follows]>` of a variable that holds a view
/// (docs/adr/0151, D9): the table of the view, or of a view it reads, that the
/// machine's variable `expr` is.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewBinding {
    /// The name of the table, as the view that declares it names it.
    pub table: String,
    /// The path of aliases from the view held to the view that declares the
    /// table, each a view the one before it reads, dotted; none for a table
    /// of the view held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// The variable of the machine that is the table.
    pub expr: String,
    /// The stream the relations of the table are folded from, a name in the
    /// machine's `follows:`, which a filter over them reads the position of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// The position of the `<sce:bind>` element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl Variable {
    /// Whether this is an input of a `sce-static` statechart
    /// (`sce:direction="in"`, docs/adr/0172, D1): a value the host provides,
    /// which the machine reads as the turn opened it and never writes. It is
    /// part of the machine's interface and not of its state, as a value the
    /// deployment supplies is ([`Self::from_deployment`]).
    pub fn is_input(&self) -> bool {
        self.direction == Some(crate::forge::model::Direction::In)
    }

    /// Whether a `sce-static` statechart publishes this variable
    /// (`sce:direction="out"`): a value its host reads, which is what the
    /// machine's user sees of its state.
    pub fn is_published(&self) -> bool {
        self.direction == Some(crate::forge::model::Direction::Out)
    }

    /// Whether this is a table of a `sce-static` statechart (docs/adr/0249, D1): a `map` or a
    /// `set` variable of the machine's own state, which a store may keep by its rows. A value the
    /// machine is given, by its host, its deployment or the event that opens it, is no part of
    /// that state, and a map whose bound is an open value is held over the runs its opener lends.
    pub fn is_table(&self) -> bool {
        !self.is_input()
            && !self.from_deployment
            && !self.from_open
            && self
                .value_type
                .as_ref()
                .is_some_and(|ty| ty.map_key().is_some() && ty.open_values_named().is_empty())
    }

    /// A list, text or byte string variable's bound: the most elements, or
    /// UTF-8 bytes, it ever holds, on every backend, at the number the build
    /// gave its limit name. An append or an assignment past it is an execution
    /// error, not growth. `None` for a variable of no length.
    pub fn capacity(&self) -> Option<u32> {
        self.bound().map(|bound| bound.max)
    }

    /// The name a build gives the variable's bound another number by
    /// (`[name=N]`, [`crate::limits`]), if it names one.
    pub fn limit(&self) -> Option<&str> {
        self.bound()?.limit.as_deref()
    }

    /// The open value the variable's outermost bound names (`[@room]`,
    /// docs/adr/0206, D2), if it names one: its [`Self::capacity`] is then the
    /// open value's build maximum, the most any open gives it.
    pub fn open_bound(&self) -> Option<&crate::forge::value_type::OpenBound> {
        self.bound()?.open.as_ref()
    }

    /// The most the build proves the variable holds on every machine
    /// (docs/adr/0206, D5): its [`Self::capacity`], or, where its bound is an
    /// open value, the least that open value admits, which an open may give.
    pub fn proved_capacity(&self) -> Option<u32> {
        let bound = self.bound()?;
        Some(bound.open.as_ref().map_or(bound.max, |open| open.least))
    }

    fn bound(&self) -> Option<&crate::forge::value_type::Bound> {
        self.value_type.as_ref()?.stated_outer_bound()
    }
}

/// §scxml-3.11: History state information
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct HistoryInfo {
    pub parent: String,
    /// The condition under which this history is present (ADR 0057 §7): that
    /// of the state it is declared in, since a history takes none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    #[serde(rename = "type")]
    pub history_type: String,
    /// The default transition's `target` attribute text, as written — what
    /// a diagnostic quotes back. Its tokens are
    /// [`default_targets`](Self::default_targets).
    pub default_target: String,
    /// §scxml-3.10.2: the default transition's target set — the history's
    /// default stored state configuration — one id per token of its
    /// `target`, as written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_targets: Vec<String>,
    pub leaf_target: String,
    pub default_actions: Vec<Action>,
    /// The `<history>` element's position.
    ///
    /// ⚠ Not a document-order rank, and deliberately so: a history is not
    /// a state, and [`State::document_order`] is emitted into generated
    /// code as each state's document-order index, so ranking histories
    /// there would renumber every state after one. A reader that must
    /// place a history among its parent's children in the order the
    /// author wrote them — the GUI structure, the C++ engine's own —
    /// orders by this position instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<crate::forge::error::SourceLocation>,
}

/// §scxml-5.7: Done data for final states.
///
/// `content` is a [`DoneDataContent`] sum so that the parser decision —
/// `<content expr="...">` vs `<content>literal</content>` vs omitted — is
/// encoded in the type and survives into templates as a `{kind, text}`
/// object. Templates dispatch on `donedata.content.kind` rather than the
/// legacy truthy-check on two parallel strings.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DoneData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<DoneDataParam>,
    pub content: DoneDataContent,
    /// The `<content>` element's own position, for the reason
    /// [`DoneDataParam::source_location`] gives. `None` when there is no
    /// `<content>` child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_location: Option<SourceLocation>,
    /// The `<content>`'s `expr` as written and where, for the reason
    /// [`Transition::cond_spelling`] gives. `None` without one.
    #[serde(skip)]
    pub content_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The character data of an inline `<content>` as written and where, for
    /// the reason [`Transition::cond_spelling`] gives: the place a lowering that
    /// finishes the text to another spelling rewrites it at. `None` without
    /// inline text, and for a `<content>` holding an element, whose text around
    /// the element is not followed.
    #[serde(skip)]
    pub content_text_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Codegen-internal: the `<content expr>` of a `sce-static` document's
    /// `<donedata>` that names a single value — a bool, a string, an integer of
    /// at most 32 bits, a real or an enum value — as the typed value the
    /// backend's wire helpers take
    /// ([`crate::forge::static_lowering::StaticTarget::wire_value`]), read from
    /// the machine's fields when the state is entered. It is the done event's
    /// whole data, as JSON. Empty for a `<donedata>` with no such content (a
    /// record named by one crosses as the pairs of its fields instead).
    /// Transient and outside the AST contract, as [`Action::native_content_value`]
    /// is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content_value: String,
    /// Codegen-internal: whether [`Self::native_content_value`] can fail — a
    /// checked integer operation in the expression. A failure is the evaluation
    /// that failed (§scxml-5.5): `error.execution` is raised and the empty string
    /// is the content's value.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content_value_fails: bool,
}

impl DoneData {
    /// §scxml-5.5: the pairs a `<donedata>` hands the done event, as
    /// [`Action::payload_pairs`] reads a `<send>`'s: its `<param>`s and, where
    /// its `<content expr>` names a record whose `content_fields` the reader
    /// typed, each field as the `<param name="f" expr="holder.f"/>` that
    /// carries it. A field carries no position of its own.
    pub fn payload_pairs(
        &self,
        content_fields: Option<&[String]>,
    ) -> Vec<std::borrow::Cow<'_, DoneDataParam>> {
        let written = self.params.iter().map(std::borrow::Cow::Borrowed);
        let holder = match &self.content {
            DoneDataContent::Expression(expr) => expr.trim(),
            DoneDataContent::None | DoneDataContent::InlineText(_) => "",
        };
        let content = PairOrigin::Content {
            expr: holder.to_string(),
            spelling: self.content_spelling.clone(),
        };
        let fields = content_fields.unwrap_or_default().iter().map(move |field| {
            std::borrow::Cow::Owned(DoneDataParam {
                name: field.clone(),
                expr: Some(format!("{holder}.{field}")),
                origin: content.clone(),
                ..DoneDataParam::default()
            })
        });
        written.chain(fields).collect()
    }

    /// [`Self::payload_pairs`] made the element's own `params`, and a
    /// `<content expr>` that names a record cleared, as
    /// [`Action::fold_payload_into_params`] does for a `<send>`. A content that
    /// names no record (`content_fields` `None`) is left as it is: it is the one
    /// value the done event carries.
    pub fn fold_payload_into_params(&mut self, content_fields: Option<&[String]>) {
        if content_fields.is_none() {
            return;
        }
        let pairs: Vec<DoneDataParam> = self
            .payload_pairs(content_fields)
            .into_iter()
            .map(std::borrow::Cow::into_owned)
            .collect();
        self.params = pairs;
        self.content = DoneDataContent::None;
    }
}

/// §scxml-5.5: `<content>` body semantics.
///
/// - [`DoneDataContent::None`] — no `<content>` child (`{"kind":"none"}`).
/// - [`DoneDataContent::Expression`] — `<content expr="X"/>`, MUST be
///   evaluated against the active datamodel (`{"kind":"expression","text":"X"}`).
/// - [`DoneDataContent::InlineText`] — `<content>text</content>`
///   (`{"kind":"inline_text","text":"..."}`), read by the one reading inline
///   content has under its document's data model
///   (`inline_content::inline_content_reading`). Under the Null data model, which has
///   no expressions, that is the XML as written or the space-normalized
///   string, and no script engine is asked for it.
///
/// # Why inline text is not the `expr` attribute
///
/// Both used to be [`DoneDataContent::Expression`], and the rule that
/// belongs to only one of them was applied to both. `<content expr="X"/>`
/// says *evaluate this*, so text that cannot be evaluated is an error the
/// runtime reports rather than one the build refuses, and W3C test 344 is
/// in the suite to check it. Inline text says *this is the value*, and the
/// ECMAScript data model appendix gives it a second reading when the first
/// does not apply: content that is neither XML nor JSON **is a string**.
/// Collapsing the two made
/// `<content>inline payload</content>` generate an expression that could
/// only ever raise, so a document whose payload was ordinary prose reached
/// `error.execution` instead of carrying its prose.
///
/// [`Variable`] has taken the two readings apart since the inline-`<data>`
/// path moved its decision to generation time; this variant is what lets
/// `<donedata>` reach the same answer through the same filter.
///
/// Serialized via adjacent tagging (`tag = "kind", content = "text"`) so
/// minijinja consumers match on `donedata.content.kind` and read the payload
/// from `.text` when present.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind", content = "text", rename_all = "snake_case")]
pub enum DoneDataContent {
    #[default]
    None,
    Expression(String),
    InlineText(String),
}

/// §scxml-5.7: Done data parameter.
///
/// `expr` and `location` are `Option<String>` because §scxml-6.2.4 mandates
/// exactly one of them on each `<param>`. They are serialized as JSON `null`
/// when absent (no `skip_serializing_if`) so that minijinja templates can
/// distinguish "attribute omitted" (none) from "attribute present but empty"
/// (Some("")) via the canonical `is none` test — undefined-vs-null ambiguity
/// would otherwise mis-route the empty-location structural-error branch.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DoneDataParam {
    pub name: String,
    pub expr: Option<String>,
    pub location: Option<String>,
    /// The `<param>` element's own position, as [`Param::source_location`]
    /// records it for `<send>`: a refusal of this param's `expr` or
    /// `location` has to name the param's row, and the enclosing
    /// `<final>`'s row does not contain the rejected value (W3C test 343
    /// is the fixture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// The `expr` and `location` attributes as written and where, for the
    /// reason [`Transition::cond_spelling`] gives: the row above names the
    /// element, and these name the token within it.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    #[serde(skip)]
    pub location_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Where the pair was written, as [`Param::origin`] says for a `<send>`: a
    /// `<param>` of its own, or a field of the record the `<content expr>`
    /// names ([`DoneData::fold_payload_into_params`]).
    #[serde(skip)]
    pub origin: PairOrigin,
    /// Codegen-internal: under `datamodel="sce-static"`, this `<param>`'s value
    /// as an expression in the backend's own language, read from the machine's
    /// fields when the `<final>` is entered, of the type the backend's wire
    /// helpers take for it — what [`Param::native_value`] is for a `<send>`.
    /// Empty for a param of a document under another data model, which a
    /// script engine evaluates, and for one whose `expr` or `location` is
    /// empty. Set by [`crate::forge::static_lowering`], outside the IR
    /// contract, for the reason [`Param::native_value`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_value: String,
    /// Codegen-internal: whether [`Self::native_value`] can fail — a checked
    /// integer operation. A failure leaves the pair out and raises
    /// `error.execution` (§scxml-5.7.1), as [`Param::native_fails`] says.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_fails: bool,
}

/// Named Context object declaration
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ContextObject {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cpp_type: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cpp_include: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kt_type: String,
}

/// An invoke declared on a state, keyed by kind.
///
/// §scxml-6.4 leaves `<invoke type="...">` open for implementation-defined
/// values; SCE treats the three supported kinds as distinct lifecycles:
///
/// - [`Invoke::Scxml`] — static child SCXML session (`src` or inline `<content>`).
/// - [`Invoke::Hybrid`] — SCXML session whose target is resolved at runtime
///   (`srcexpr` / `contentexpr`).
/// - [`Invoke::MeshRpc`] — single request / single reply RPC over Mesh
///   (§9.5 `<invoke type="sce:mesh-rpc">`), no child session.
///
/// Each variant wraps a dedicated struct that holds only the fields its kind
/// actually needs — `finalize_content`/`src`/`namelist` never appear on a
/// hybrid invoke, `srcexpr`/`contentexpr` never appear on a static invoke.
/// The type system enforces these invariants; nothing at the call site has
/// to remember which fields apply to which variant.
///
/// Serialised with an internal `kind` tag so minijinja templates can dispatch
/// on `{% if invoke.kind == "Scxml" %}` without needing tuple-style access.
/// The inner structs use `#[serde(flatten)]` for `common`, so templates keep
/// reading `invoke.invoke_id` / `invoke.autoforward` at the top level.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind")]
pub enum Invoke {
    Scxml(ScxmlInvokeInfo),
    Hybrid(HybridInvokeInfo),
    MeshRpc(MeshRpcInvokeInfo),
    Unsupported(UnsupportedInvokeInfo),
}

impl Invoke {
    /// The [`InvokeBase`] every variant carries, whichever it is.
    ///
    /// The variants differ in what an `<invoke>` *does*; they do not
    /// differ in it being an element someone wrote at a position. A
    /// caller that wants only the shared half should not have to
    /// re-state the four-way match to get it — and one that does is a
    /// place a fifth variant can be forgotten.
    pub fn base(&self) -> &InvokeBase {
        match self {
            Invoke::Scxml(info) => &info.common.base,
            Invoke::Hybrid(info) => &info.common.base,
            Invoke::MeshRpc(info) => &info.base,
            Invoke::Unsupported(info) => &info.base,
        }
    }

    /// [`Self::base`], for a pass that rewrites what every variant shares.
    pub fn base_mut(&mut self) -> &mut InvokeBase {
        match self {
            Invoke::Scxml(info) => &mut info.common.base,
            Invoke::Hybrid(info) => &mut info.common.base,
            Invoke::MeshRpc(info) => &mut info.base,
            Invoke::Unsupported(info) => &mut info.base,
        }
    }

    /// Whether the invoking session forwards every external event it takes
    /// to this child (`autoforward="true"`). Only a child session can be
    /// forwarded to: a Mesh request has none, and an unsupported type starts
    /// nothing.
    pub fn autoforward(&self) -> bool {
        match self {
            Invoke::Scxml(info) => info.common.autoforward,
            Invoke::Hybrid(info) => info.common.autoforward,
            Invoke::MeshRpc(_) | Invoke::Unsupported(_) => false,
        }
    }
}

/// Visit the positions an `<invoke>` carries, for
/// [`SCXMLModel::for_each_source_location_mut`].
fn visit_invoke_locations(base: &mut InvokeBase, visit: &mut dyn FnMut(&mut SourceLocation)) {
    visit_optional(&mut base.source_location, visit);
    visit_marker_locations(&mut base.unresolved, visit);
    visit_param_locations(&mut base.params, visit);
}

/// Visit the positions a block of executable content carries, nested
/// blocks included, for [`SCXMLModel::for_each_source_location_mut`].
fn visit_action_locations(actions: &mut [Action], visit: &mut dyn FnMut(&mut SourceLocation)) {
    for action in actions {
        visit_optional(&mut action.source_location, visit);
        visit_marker_locations(&mut action.unresolved, visit);
        visit_param_locations(&mut action.params, visit);
        for branch in action.branch_conditions_mut() {
            visit_optional(&mut branch.source_location, visit);
        }
        visit_optional(&mut action.else_location, visit);
        for block in action.nested_blocks_mut() {
            visit_action_locations(block, visit);
        }
    }
}

fn visit_param_locations(params: &mut [Param], visit: &mut dyn FnMut(&mut SourceLocation)) {
    for param in params {
        visit_optional(&mut param.source_location, visit);
    }
}

fn visit_optional(
    location: &mut Option<SourceLocation>,
    visit: &mut dyn FnMut(&mut SourceLocation),
) {
    if let Some(location) = location {
        visit(location);
    }
}

/// Visit the positions `sce:unresolved` markers carry.
fn visit_marker_locations(
    markers: &mut [crate::provenance::UnresolvedMarker],
    visit: &mut dyn FnMut(&mut SourceLocation),
) {
    for marker in markers {
        visit_optional(&mut marker.location, visit);
    }
}

/// §scxml-6.4.1: an `<invoke>` whose `type` names no processor this
/// platform implements.
///
/// The spec defines this case rather than leaving it undefined — the
/// processor "MUST place error.execution on the internal event queue" —
/// so a document carrying one is *valid SCXML with defined meaning*, not
/// an author error the compiler may reject. That single raise at invoke
/// time is the whole observable: no child session starts, no
/// `done.invoke.<id>` ever fires, and there is nothing to cancel on state
/// exit. The struct therefore carries only the W3C identity and the
/// refused type string.
///
/// The variant exists so the case cannot be dropped silently. Before it,
/// `parse_invoke` returned `Ok(None)` for an unsupported type and the
/// `<invoke>` vanished from the model, leaving AOT with no observable at
/// all where the Interpreter raised one.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UnsupportedInvokeInfo {
    #[serde(flatten)]
    pub base: InvokeBase,
    /// The `type` attribute verbatim. Reported in the raised
    /// `error.execution` payload so the author sees which URI was refused
    /// rather than a generic failure.
    pub invoke_type: String,
    /// `<invoke src="...">` verbatim, empty when the document named none.
    ///
    /// Inert for a refused invoke — nothing resolves it — but a host that
    /// RUNS the type needs it: `src` is how §scxml-6.4.1 lets the document
    /// say *what* to invoke, and dropping it would leave a host invoker
    /// able to receive the request and not the thing it names.
    #[serde(default)]
    pub src: String,
    /// `<invoke srcexpr>` verbatim, evaluated when the invocation starts
    /// (§scxml-6.4.1: "evaluate it when the invocation is started and use
    /// the result as if it had been entered as the value of 'src'"). Empty
    /// when the document wrote none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub srcexpr: String,
    /// `<invoke namelist>` verbatim: the datamodel locations whose values
    /// a host that RUNS the type receives beside the `<param>`s
    /// (§scxml-6.4.1). Empty when the document wrote none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub namelist: String,
    /// An inline `<content>` body, as the send parser reads one: the child
    /// markup serialized, or the element's text. Empty when there is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content: String,
    /// `<content expr>` verbatim, evaluated when the invocation starts.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub contentexpr: String,
    /// The `srcexpr` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives.
    #[serde(skip)]
    pub srcexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Codegen-internal: the `srcexpr` of an `<invoke>` a host runs in a
    /// `sce-static` document, as an owned string expression in the backend's
    /// own language, read from the machine's fields when the invocation starts
    /// — the `src` the host is handed. Empty for an invoke with no `srcexpr`,
    /// and for one of a document under another data model, which a script
    /// engine evaluates. [`Self::srcexpr`] is cleared once it is set, so no
    /// template evaluates the attribute a second time. Transient and outside
    /// the AST contract, as [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src: String,
    /// Codegen-internal: whether [`Self::native_src`] can fail — a checked
    /// integer operation in the expression. A failure is an attribute that
    /// cannot be evaluated: `error.execution` is raised and nothing starts.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src_fails: bool,
    /// The `expr` of the `<content>` child [`Self::contentexpr`] was read from,
    /// as written and where, for the reason [`Transition::cond_spelling`] gives.
    #[serde(skip)]
    pub contentexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Codegen-internal: the `<content expr>` of an `<invoke>` a host runs in a
    /// `sce-static` document, as an owned string expression in the backend's own
    /// language, read from the machine's fields when the invocation starts — the
    /// `content` the host is handed, the body the service runs. Empty for an
    /// invoke with no `<content expr>`, and for one of a document under another
    /// data model, which a script engine evaluates. [`Self::contentexpr`] is
    /// cleared once it is set, so no template evaluates the attribute a second
    /// time. Transient and outside the AST contract, as
    /// [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content: String,
    /// Codegen-internal: whether [`Self::native_content`] can fail — a checked
    /// integer operation in the expression. A failure is an attribute that
    /// cannot be evaluated: `error.execution` is raised and nothing starts.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_content_fails: bool,
    /// `true` when the host has declared it serves
    /// [`Self::invoke_type`] (§scxml-6.4.1 leaves the set of invokable
    /// types to the platform, exactly as §scxml-6.2.5 does for `<send>`).
    ///
    /// The variant stays `Unsupported` rather than becoming a third kind:
    /// what a declaration changes is not the classification but the
    /// lowering. Both shapes ride the same deferred-invoke queue and the
    /// same entry chain; only the execute step differs — a raise for one,
    /// a dispatch into the host's invoker for the other. Set by
    /// [`crate::host_processor_analyzer::declare_host_processors`].
    #[serde(default)]
    pub host_served: bool,
    /// `sce:request` — the alias of the imported event schema that types
    /// this invoke's request (SCE Accepted Subset §2.12): its `<param>`s
    /// are that record's fields, one each, so the host receives exactly
    /// one value per field and no other parameter. Empty when untyped.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub request_schema: String,
    /// `sce:result` — the alias of the imported event schema that types
    /// this invoke's completion: `done.invoke.<id>` carries that record as
    /// its `_event.data`, bound by the invoke rather than by an event name.
    /// Empty when untyped.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub result_schema: String,
    /// Where `sce:request`'s value is spelled — the row a refusal of the
    /// alias reports (SCE_ERROR_CONTRACT.md §3.1.1: `actual` must occur on
    /// the reported line, and an attribute is not always on its element's).
    #[serde(skip)]
    pub request_schema_at: Option<SourceLocation>,
    /// Where `sce:result`'s value is spelled, for the same reason.
    #[serde(skip)]
    pub result_schema_at: Option<SourceLocation>,
    /// `sce:answer` — the alias of the imported event schema an invoke of
    /// `sce-host-model-generate` asks its answer in (docs/adr/0087, section
    /// 4.1): the build writes the request's `answer_schema` from it, and the
    /// machine's table of answer schemas holds its payload schema. Empty when
    /// the invoke names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answer_schema: String,
    /// Where `sce:answer`'s value is spelled, for the reason
    /// [`Self::request_schema_at`] gives.
    #[serde(skip)]
    pub answer_schema_at: Option<SourceLocation>,
    /// `sce:entry` — the alias of the imported event schema an invoke of
    /// `sce-host-audit-append` appends a record of (docs/adr/0109, D14): the
    /// request's `entry` is a value of that record, and the build writes its
    /// `sensitivity` from the marks the schema declares. Empty when the invoke
    /// names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub entry_schema: String,
    /// Where `sce:entry`'s value is spelled, for the reason
    /// [`Self::request_schema_at`] gives.
    #[serde(skip)]
    pub entry_schema_at: Option<SourceLocation>,
    /// `sce:form` — the alias of the imported event schema whose fields are the
    /// parts of the multipart form an invoke of `sce-host-http-exchange` sends
    /// (docs/adr/0150, D4): the request's `form` is a value of that record, and
    /// the build writes its `form_parts` from the schema. Empty when the invoke
    /// names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub form_schema: String,
    /// Where `sce:form`'s value is spelled, for the reason
    /// [`Self::request_schema_at`] gives.
    #[serde(skip)]
    pub form_schema_at: Option<SourceLocation>,
    /// `sce:payload` — the alias of the imported event schema whose record a
    /// COSE operation of the standard host signs or seals, or reads back from
    /// what it verified or opened (docs/adr/0107, Open question 1; docs/adr/0109,
    /// D9; [`crate::forge::payload_record`]). Empty when the invoke names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub payload_schema: String,
    /// Where `sce:payload`'s value is spelled, for the reason
    /// [`Self::request_schema_at`] gives.
    #[serde(skip)]
    pub payload_schema_at: Option<SourceLocation>,
    /// The alias of the record the build derives for the completion of a
    /// verification or an opening that names [`Self::payload_schema`]: the
    /// library's result with the bytes it verified or opened read as an
    /// `optional<record:...>` of that schema, which `done.invoke.<id>` is bound
    /// to ([`crate::forge::payload_record::derive_completions`]). Empty for
    /// every other invoke.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub payload_result: String,
    /// What an invoke of `sce-host-journal-read` says of the journal it reads
    /// (`sce:journal` or `sce:stream`, and `sce:entries`), and what the build
    /// derives of it (docs/adr/0114, D5; [`crate::forge::journal::JournalReadInvoke`]).
    /// `None` when the invoke writes none of the three. Boxed, so that an invoke
    /// that reads no journal carries one pointer for it.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub journal: Option<Box<crate::forge::journal::JournalReadInvoke>>,
    /// What a call of a seam names, `<invoke type="sce:seam" sce:operation>`, and
    /// what the build derives of it (docs/adr/0170, the amendment of order step
    /// 6; [`crate::forge::seam_call::SeamCallInvoke`]). `None` for every other
    /// invoke. Boxed, so that an invoke that calls no seam carries one pointer
    /// for it.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub seam_call: Option<Box<crate::forge::seam_call::SeamCallInvoke>>,
    /// What a dial names, `<invoke type="sce:link-dial" sce:link>`: the link it
    /// dials an instance of (docs/adr/0111, D1;
    /// [`crate::forge::link_dial::LinkDialInvoke`]). `None` for every other
    /// invoke. Boxed, so that an invoke that dials nothing carries one pointer
    /// for it.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub link_dial: Option<Box<crate::forge::link_dial::LinkDialInvoke>>,
    /// Codegen-internal: the field of the request whose bytes are the record
    /// [`Self::payload_schema`] names, in its deterministic CBOR (`payload` of
    /// a signing, `plaintext` of a seal); empty for every other invoke. Set
    /// with [`Self::payload_cbor`] where the build decides which invokes a host
    /// serves ([`crate::forge::payload_record::write_descriptors`]).
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub payload_param: String,
    /// Codegen-internal: the description of the type of the record
    /// [`Self::payload_schema`] names that the runtime's record codec reads
    /// (`sce_rust_runtime::record_cbor`, `common/RecordCbor.h`), as JSON text
    /// ([`crate::forge::payload_record::describe`]); empty for an invoke that
    /// names no record.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub payload_cbor: String,
}

/// What an escaped [`invoke_identifier`] begins with: a digit, which no
/// written id (an XML name) and no generated one begins with.
pub const ESCAPED_INVOKE_IDENTIFIER_PREFIX: &str = "0z";

/// The identifier every name generated for the `<invoke>` whose id is
/// `invoke_id` is built from ([`InvokeBase::field_suffix`]). The one
/// derivation: a template, a host interface and a child's machine name read
/// it and do not derive their own from the id.
///
/// - A generated id (`_invoke_<n>`, `id_generated`) gives `invoke_<n>`, the
///   spelling it always had.
/// - A written id in lower snake case — words of lowercase ASCII letters
///   followed by any digits (`kid`, `inv_param`, `child2`), joined by single
///   underscores — gives itself, so the ids documents use keep their names.
/// - Any other written id (`_x`, `x_`, `a__b`, `invokedChild`, `a-b`, `a_0`,
///   `a0b`, one that leaves ASCII) gives [`ESCAPED_INVOKE_IDENTIFIER_PREFIX`]
///   followed by its characters: a lowercase letter but `j` and `z`, or a
///   digit, as itself; `z` as `zz`; an uppercase letter as `zu` and the letter
///   in lower case; any other character, `j` among them, as `z`, its code
///   point in lowercase hexadecimal, and `z` (`_x` gives `0zz5fzx`).
///
/// Distinct ids give distinct identifiers, and stay distinct in every case a
/// backend writes them in (snake, upper snake, Pascal, camel): a word of the
/// second kind begins with a lowercase letter, so where Pascal case joins the
/// words an uppercase letter marks each boundary; the third kind is all
/// lowercase letters and digits and begins with a digit, which neither of the
/// others does; and a generated `invoke_<n>`, whose last word is a number, is
/// no written id of the second kind, while the one written id that would
/// share its Pascal spelling (`invoke<n>`) is never given to a generated one
/// (the parser numbers past it). No identifier, in any of those cases, holds a
/// digit followed by `j`: that is the mark [`invoke_candidate_identifier`]
/// joins an identifier to a candidate's with. An identifier never begins or ends with an
/// underscore and never holds two together, so the names built from it are
/// legal in C and C++ wherever they are, and it is always written after a
/// fixed prefix (`child_`, `actions_for_`, `start_`, …), so it is never a
/// keyword of any of the six languages on its own.
pub fn invoke_identifier(invoke_id: &str, id_generated: bool) -> String {
    if id_generated {
        return invoke_id.trim_start_matches('_').to_string();
    }
    if !invoke_id.is_empty() && invoke_id.split('_').all(is_lower_word) {
        return invoke_id.to_string();
    }
    escaped_identifier(ESCAPED_INVOKE_IDENTIFIER_PREFIX, invoke_id)
}

/// Whether `word` is a word of an identifier written in lower snake or
/// kebab case: lowercase ASCII letters followed by any digits.
fn is_lower_word(word: &str) -> bool {
    let digits = word.trim_start_matches(|c: char| c.is_ascii_lowercase());
    digits.len() < word.len() && digits.chars().all(|c| c.is_ascii_digit())
}

/// `text` behind `prefix`, each character written as [`invoke_identifier`]
/// says: a lowercase letter but `j` and `z`, or a digit, as itself; `z` as
/// `zz`; an uppercase letter as `zu` and the letter in lower case; any other
/// character as `z`, its code point in lowercase hexadecimal, and `z`. The
/// characters are read back one by one (a `z` is followed by `z`, `u` or a
/// hexadecimal digit, never two of them), so distinct texts are distinct here.
fn escaped_identifier(prefix: &str, text: &str) -> String {
    let mut escaped = String::from(prefix);
    for c in text.chars() {
        match c {
            'z' => escaped.push_str("zz"),
            'a'..='i' | 'k'..='y' | '0'..='9' => escaped.push(c),
            'A'..='Z' => {
                escaped.push_str("zu");
                escaped.push(c.to_ascii_lowercase());
            }
            other => escaped.push_str(&format!("z{:x}z", u32::from(other))),
        }
    }
    escaped
}

/// What an escaped [`invoke_type_identifier`] begins with: a letter, a digit
/// and a letter. No word of a type in lower kebab case holds a digit followed
/// by a letter (its words end in their digits), so an escaped identifier is
/// never a plain one, and it begins with a letter, as a lane that writes the
/// type first needs (`<Type>Invoker`).
pub const ESCAPED_INVOKE_TYPE_PREFIX: &str = "z0z";

/// The identifier every name built from an `<invoke>`'s `type` is spelled
/// from: the invoker a host implements, its registration, and on C11 the
/// table and the adapter (docs/adr/0213, step 8c).
///
/// - A type in lower kebab case, words of lowercase ASCII letters followed by
///   any digits joined by single hyphens (`x-app-host`, `sce-host-clock-now`),
///   gives its words joined by underscores, the spelling it always had.
/// - Any other type (`camera_v1`, `camera.v1`, `cameraV1`) gives
///   [`ESCAPED_INVOKE_TYPE_PREFIX`] followed by its characters, escaped as
///   [`invoke_identifier`] escapes an id's.
///
/// Distinct types give distinct identifiers, and stay distinct in every case a
/// backend writes them in: before, `camera.v1`, `camera_v1` and `camera-v1`
/// were one snake_case name, and two types of one document gave two invokers
/// and two registrations of one name. A plain word ends in its digits, so in
/// snake case no plain identifier holds a digit followed by a letter and in
/// Pascal case no plain one holds a digit followed by a lowercase letter; the
/// escaped one holds both. The host registers the type as written, which the
/// identifier is never in place of.
pub fn invoke_type_identifier(invoke_type: &str) -> String {
    if !invoke_type.is_empty() && invoke_type.split('-').all(is_lower_word) {
        return invoke_type.replace('-', "_");
    }
    escaped_identifier(ESCAPED_INVOKE_TYPE_PREFIX, invoke_type)
}

/// The word [`invoke_candidate_identifier`] puts between an invoke's
/// identifier and its candidate's: a digit then `j`, which no identifier holds
/// in any case a backend writes it in.
pub const INVOKE_CANDIDATE_JOINT: &str = "0j";

/// The identifier every name generated for one candidate of a hybrid
/// `<invoke>` is built from — the child's field, wrapper and flags, and the
/// host operation that answers the candidate's host (`actions_for_<this>`):
/// the invoke's identifier (`invoke_suffix`, [`InvokeBase::field_suffix`]),
/// [`INVOKE_CANDIDATE_JOINT`], and the identifier of the candidate's stem
/// ([`invoke_identifier`], as a written id), joined by single underscores
/// (`work_0j_static_hosted_first`).
///
/// Joined by `_` alone, an invoke `a` with a candidate `b` and an invoke
/// `a_b` were one name. With the joint, a composite is never an invoke's
/// identifier and two composites are one only when both parts are, in every
/// case a backend writes it in: in snake and upper snake case the joint is
/// the first word that is `0j`, and no identifier has such a word; in Pascal
/// and camel case, where the underscores go, it is the first digit followed by
/// `j`, which no identifier holds — a lower snake word ends in its digits, an
/// escaped one writes `j` escaped, and a generated one ends in a number.
pub fn invoke_candidate_identifier(invoke_suffix: &str, candidate_stem: &str) -> String {
    format!(
        "{invoke_suffix}_{INVOKE_CANDIDATE_JOINT}_{}",
        invoke_identifier(candidate_stem, false)
    )
}

/// Fields every invoke carries regardless of kind: the W3C identity
/// (`invoke_id`, `state_name`), the declared `<param>` payload, and the
/// optional `idlocation` attribute. Sits at the base of the invoke type
/// hierarchy and is flattened into each wrapping struct's serialisation.
///
/// `invoke_id` is preserved verbatim — including the leading underscore on
/// auto-generated ids — because §scxml-6.4.1 surfaces it in event names
/// (`done.invoke._invoke_0`) and `_event.invokeid`. Codegen sites that need
/// an *identifier-safe* suffix for generated field/variable names must use
/// [`InvokeBase::field_suffix`] instead, otherwise concatenations like
/// `child_` + `_invoke_0` produce the double-underscore artifact
/// `child__invoke_0`.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InvokeBase {
    pub invoke_id: String,
    /// The condition under which this invoke is present (ADR 0057 §7); see
    /// [`State::presence`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this `<invoke>` carries itself; see [`State::requires`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
    /// Whether [`Self::invoke_id`] was generated because the document wrote
    /// no `id` (§scxml-6.4.1), rather than written by the author.
    ///
    /// A generated id is real at runtime — `done.invoke._invoke_0` names it
    /// and a transition may handle that event — so readers still show it,
    /// but never as the author's: the page marks it generated and reads the
    /// mark back, and the GUI structure omits it, as the C++ engine does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub id_generated: bool,
    /// The identifier every name generated for this invoke is built from —
    /// [`invoke_identifier`] of [`Self::invoke_id`], and nothing else: the
    /// fields, wrappers and counters of each backend (`child_{field_suffix}`,
    /// `childEngineWrapper…_{Pascal}`), the host operations a child's acts
    /// take (`actions_for_{field_suffix}`), the typed host-invoke interface,
    /// and the name of a child the invoke carries
    /// (`<parent>__sce_synth_invoke__{field_suffix}`). Distinct ids of one
    /// document have distinct identifiers, in every case each backend writes
    /// them in.
    pub field_suffix: String,
    pub state_name: String,
    pub params: Vec<Param>,
    pub idlocation: String,
    /// `sce:req` requirement IDs attached to this `<invoke>`. See
    /// [`Transition::req`] for the wire-format contract.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub req: Vec<RequirementId>,
    /// `sce:provenance` spec-document anchors attached to this
    /// `<invoke>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance: Vec<SpecProvenance>,
    /// `sce:unresolved` placeholder markers attached to this
    /// `<invoke>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<UnresolvedMarker>,
    /// The `<invoke>` element's position, so an invoke-anchored
    /// script-engine cause can name the line (SCE_ERROR_CONTRACT.md §10.4).
    pub source_location: Option<SourceLocation>,
}

/// Fields shared by W3C SCXML-session invokes (Scxml + Hybrid): child
/// session naming, autoforward, finalize metadata, child datamodel hints.
/// MeshRpc has no child session and therefore no `InvokeSessionCommon`.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InvokeSessionCommon {
    #[serde(flatten)]
    pub base: InvokeBase,
    pub child_name: String,
    pub autoforward: bool,
    /// Codegen-internal: under `datamodel="sce-static"`, the statement that
    /// writes the id a start of this invoke generates (`<state>.<start>.<id>`,
    /// docs/adr/0045) to the string variable `idlocation` names, in the target
    /// language, reading the id from the local the start site holds it in.
    /// Empty for an invoke with no `idlocation`, and for a document under
    /// another data model, whose script engine takes the write. Transient and
    /// outside the AST contract, as [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_idlocation: String,
    pub child_needs_script_engine: bool,
    /// §scxml-6.4: Use specific done.invoke.{id} event instead of generic done.invoke
    #[serde(default)]
    pub use_specific_event: bool,
    /// §scxml-6.4.1: the child's own top-level `<data>`, as declared, when the
    /// child is a `datamodel="sce-static"` document this build could read;
    /// `None` for a child under another data model or one that could not be
    /// read. A static parent holds each `<param>` and `namelist` name it hands
    /// the child to one of these, so a value is typed against the variable it
    /// lands in rather than accepted and dropped (the typed `InvokeParams` of
    /// docs/adr/0098). A child under a script-engine data model is handed every
    /// name and decides itself which it takes, so no parent reads its
    /// declarations. Derived from the child model; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_static_variables: Option<Vec<Variable>>,
    /// §scxml-6.4 (test226/240/241/243/244/245/276): the child SCXML
    /// may address its parent — the child model's
    /// [`SCXMLModel::may_address_parent`], a literal `#_parent` or a
    /// `targetexpr`. Codegen uses this to gate parent_sm / parent_dispatch
    /// wiring at child spawn time so parent-routed events reach the
    /// parent's external queue. Populated by
    /// `collect_child_to_parent_events` during invoke metadata resolution.
    #[serde(default)]
    pub child_has_send_to_parent: bool,
    /// §scxml-6.2 (test207): the child SCXML carries a non-empty
    /// `<send delay="...">` so its codegen emitted a scheduler queue +
    /// a `_tick` entry point. Parents that drive active children
    /// from `_drive_active_children` need to call the child's `_tick`
    /// (not just `_step`) so scheduled child events promote onto the
    /// child's internal queue and drive its macrostep on the same
    /// outer-step iteration. Top-level fixtures know about this
    /// derived from the child SCXML at parse time, mirroring how
    /// `child_needs_script_engine` is populated.
    #[serde(default)]
    pub child_needs_event_scheduler: bool,
    /// Codegen-internal: the child is a `datamodel="sce-static"` document this
    /// build read. A backend whose child is a value the parent holds, with no
    /// constructor to give it the parent's `<param>`s, starts such a child in
    /// two steps and hands the values over between them (§scxml-6.4.1) — C11.
    /// Derived beside [`Self::child_static_variables`], from the same child
    /// model, and outside the IR contract for the reason
    /// [`Param::native_seed`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_is_static: bool,
    /// Codegen-internal: a top-level `<final>` of the child carries a
    /// `<donedata>` ([`SCXMLModel::ends_with_done_data`]), so the parent lifts
    /// the child's done data onto `done.invoke` (§scxml-6.4) by asking the child
    /// for it — C11, whose child answers through one accessor wherever it holds
    /// it. Derived beside [`Self::child_needs_script_engine`], from the same
    /// child model, and outside the IR contract for the reason
    /// [`Param::native_seed`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_ends_with_done_data: bool,
    /// Codegen-internal: the child declares `<sce:action>`s, which only a host
    /// that supplies them can start. The parent obtains that host from its own
    /// ([`Self::child_host_call`]); a target that does not yet do so refuses the
    /// invoke instead. Derived beside [`Self::child_is_static`], and outside the
    /// IR contract for the reason [`Param::native_seed`] gives.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_declares_host_acts: bool,
    /// Codegen-internal: the child states a duty (docs/adr/0038), so its host
    /// declares what it does with duties and the child refuses a host that only
    /// simulates them unless it is built for one on purpose. The parent passes the
    /// opt-in its own caller gave it on to such a child, and only to such a child:
    /// a child with no duty has no seam to pass it to. Derived beside
    /// [`Self::child_declares_host_acts`], of which it is a subset, and outside the
    /// IR contract for the reason [`Param::native_seed`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_declares_host_duties: bool,
    /// Codegen-internal: a machine of the child takes, at its start, the seed its
    /// maps hash their keys under, on a lane that draws none itself (C11,
    /// docs/adr/0108, D8): it holds a map or a set, imports an algorithm that
    /// takes its caller's seed, or starts a child that takes one
    /// ([`crate::forge::static_lowering::takes_map_seed`]). The parent hands
    /// it a seed derived from its own. Derived beside
    /// [`Self::child_declares_host_acts`], and outside the IR contract for the
    /// reason [`Param::native_seed`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_takes_map_seed: bool,
    /// Codegen-internal: a judge of a saved state of the child puts a map's
    /// entries somewhere to find a key held twice (C11, docs/adr/0108, D8): the
    /// child holds a map or a set, or starts a child that does
    /// ([`crate::forge::static_lowering::judges_saved_maps`]). A child that
    /// takes a seed only for an algorithm it calls judges none. Outside the IR
    /// contract, as [`Self::child_takes_map_seed`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_judges_saved_maps: bool,
    /// Codegen-internal: the state of a machine of the child may hold a reference
    /// to a blob, its own children's included (docs/adr/0153, D4;
    /// [`crate::forge::static_lowering::blob_places`]), so the parent's places name
    /// the child's. Derived beside [`Self::child_saves`], and outside the IR
    /// contract for the reason [`Param::native_seed`] gives.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_keeps_blobs: bool,
    /// Codegen-internal: the call, in the target language, that answers the
    /// host the child is built with — the factory operation the parent's own host
    /// declares for this invoke. Empty for a child that declares no act. Set by
    /// [`crate::forge::native_action::render`] and read by the invoke templates
    /// through the serialized model, as [`Action::native_action_rendered`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub child_host_call: String,
    /// Codegen-internal: the type, in the target language, of what
    /// [`Self::child_host_call`] answers, for a target whose child machine is
    /// generic over its host and so has to be named with it — Rust's
    /// `<A as ParentActions>::ActionsForWorker`. Empty for every other target and
    /// for a child that declares no act. Set beside the call, and read by the
    /// templates that spell the child's type.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub child_host_type: String,
    /// Codegen-internal: what the child asks of Mesh, read from the child's
    /// document when this build read it (SCE_MESH.md, "Child Sessions in
    /// Mesh"): whether it sends to a peer or requests one, and what its own
    /// invokes start. A deploy refuses a talking child under a deployed machine
    /// that names no machine for it, and the manifest reports the sites whose
    /// child a host must give a router. Not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_mesh: ChildMesh,
    /// Codegen-internal: the child is a document whose whole state a saved
    /// state can hold, its own children included (docs/adr/0045, "Which
    /// documents save"): a `datamodel="sce-static"` document this build read
    /// that waits on no session outside its tree and starts only children that
    /// are such documents themselves. A parent saves only when every child it
    /// can start does, so a restore never resumes a parent without the state
    /// of a child it was running. `false` for a child the build could not read.
    /// Derived beside [`Self::child_mesh`], from the same child model; not part
    /// of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_saves: bool,
    /// Codegen-internal: the child is a document whose whole state the Swift
    /// runtime saves, its own children included: one [`Self::child_saves`] says
    /// a saved state can hold, of no product line, whose every `<invoke>` is a
    /// static child session of such a document too. Derived from the same
    /// child model as [`Self::child_saves`]; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_swift_saves: bool,
    /// Codegen-internal: the event of the first fact the child says into an
    /// event journal (`<send type="sce:journal">`, docs/adr/0114, D1), its own
    /// children's included; `None` for a child that says none, and for one the
    /// build could not read. The entries a child makes are its own engine's,
    /// which no host core takes, so its parent is refused
    /// ([`crate::forge::journal::refuse_facts_of_children`]). Derived beside
    /// [`Self::child_saves`], from the same child model; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_says_facts: Option<String>,
    /// Codegen-internal: whether the child reads `_x.position`, its own
    /// children's reads included (docs/adr/0116, "Amendment of 2026-12-25");
    /// `false` for one the build could not read. The entries a session takes in
    /// are its root's, so a machine a deployment names is refused with such a
    /// child (`mesh::topology::check_position`). Derived beside
    /// [`Self::child_says_facts`]; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_reads_position: bool,
    /// Codegen-internal: whether the child says that a person stands no more
    /// (`<send type="sce:revocation">`, docs/adr/0238, step 8), its own children
    /// included; `false` for one the build could not read. The processor such a
    /// send reaches is the one a keyed pool serves its session, which no child
    /// is, so its parent is refused
    /// ([`crate::forge::revocation::refuse_unserved`]). Derived beside
    /// [`Self::child_says_facts`]; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_revokes: bool,
    /// Codegen-internal: what the child reads of each event it is sent, when it
    /// is a `datamodel="sce-static"` document this build read ([`ChildReceives`]).
    /// A static parent holds a `<param>` of a `<send>` to the child to the field
    /// the child's schema declares for it (docs/SCE_ACCEPTED_SUBSET.md §2.15,
    /// "Child sessions"). `None` for a child under another data model or one the
    /// build could not read. Derived beside [`Self::child_static_variables`],
    /// from the same child model; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_receives: Option<ChildReceives>,
    /// Codegen-internal: what the child holds on a stack, which is its parent's: a
    /// C++ parent runs the child it starts from its own step, so what the child
    /// holds stands in the parent's sum (docs/adr/0086, section 16.12, item 4).
    /// `None` for a child the build could not read. Derived beside
    /// [`Self::child_receives`]; not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_stands: Option<Box<crate::forge::stack_sum::Stands>>,
}

/// What a `datamodel="sce-static"` child reads of the events it is sent: the
/// schema it declares for each event whose payload it reads, and the enum each
/// enum field of that schema holds. A delivery that does not fit the schema is
/// refused when it arrives, so a value a parent sends of a kind the field cannot
/// hold — a value of an enum, which crosses as its variant's declared name, where
/// the field is a number — is a send that fails every time it runs, and the
/// parent's build refuses it instead.
#[derive(Debug, Clone, Default)]
pub struct ChildReceives {
    /// The schema the child declares for each event, by event name.
    ///
    /// Each read one entry per field ([`SCXMLModel::entry_event_schemas`]): a
    /// child reads no payload of a schema that holds a composition, since a
    /// read of one is refused where the child is parsed, so whatever a parent
    /// sends with that event is read by nothing.
    pub schemas: std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    /// For each of those events, the enum each enum field of its schema holds,
    /// by field id.
    pub enums: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
    >,
}

impl ChildReceives {
    /// What the `sce-static` document `child` reads of the events it is sent.
    pub fn of(child: &SCXMLModel) -> Self {
        Self {
            schemas: child.entry_event_schemas(),
            enums: child
                .enum_documents
                .by_field
                .iter()
                .map(|(event, fields)| {
                    let held = fields
                        .iter()
                        .map(|(field, document)| (field.clone(), document.model.clone()))
                        .collect();
                    (event.clone(), held)
                })
                .collect(),
        }
    }
}

/// What a child session asks of Mesh, as the build reads it from the child's
/// document (SCE_MESH.md, "Child Sessions in Mesh"; docs/adr/0043).
///
/// A child that sends to a peer, or requests one, needs a router of its own,
/// which its parent asks for when it starts it. So does a child that sends
/// nothing but starts one that does: the router a grandchild is given is
/// answered by its parent's router, so every session between the deployed
/// machine and the talking one needs one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChildMesh {
    /// The child's own document sends to a Mesh peer the build can see, or
    /// requests one (`<invoke type="sce:mesh-rpc">`).
    pub talks: bool,
    /// The `<invoke type="scxml">` sites of the child's own document, in
    /// document order, each with what it starts.
    pub sites: Vec<ChildMeshSite>,
}

impl ChildMesh {
    /// Whether the child needs a router: it talks, or a session it starts does.
    pub fn needs_router(&self) -> bool {
        self.talks || self.sites.iter().any(|site| site.child.needs_router())
    }

    /// The child of a site with several candidate documents, as one: it talks
    /// when any candidate does, and holds the sites of every candidate, since
    /// the build cannot know which the value will name.
    pub fn merge(&mut self, other: &ChildMesh) {
        self.talks |= other.talks;
        for site in &other.sites {
            match self
                .sites
                .iter_mut()
                .find(|mine| mine.invoke_id == site.invoke_id)
            {
                Some(mine) => {
                    mine.literal_id &= site.literal_id;
                    for document in &site.documents {
                        if !mine.documents.contains(document) {
                            mine.documents.push(document.clone());
                        }
                    }
                    mine.child.merge(&site.child);
                }
                None => self.sites.push(site.clone()),
            }
        }
    }
}

/// One `<invoke type="scxml">` of a document, as Mesh sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChildMeshSite {
    /// The invoke's id, as written, or as generated when none was written.
    pub invoke_id: String,
    /// The id was written as a literal `id`: it was not generated, and the
    /// invoke has no `idlocation`. Only such an id names one site on every
    /// start, which is what a deploy names a child machine by.
    pub literal_id: bool,
    /// The stem of each document the site may start, in the order the
    /// document gives them: the `src`'s for a static child, empty for a child
    /// written inline, each candidate's for a hybrid `<invoke>`.
    pub documents: Vec<String>,
    /// What the child asks of Mesh, over every document the site may start.
    pub child: ChildMesh,
}

impl std::ops::Deref for InvokeSessionCommon {
    type Target = InvokeBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for InvokeSessionCommon {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

/// SCE Mesh §9.5: target selector for a `<invoke type="sce:mesh-rpc">`.
///
/// §scxml-6.4 requires exactly one of `src` / `srcexpr`; this sum type
/// makes "both empty" and "both set" structurally impossible so parser
/// consumers no longer carry that invariant as runtime discipline.
///
/// `#[serde(untagged)]` with struct-named variants serialises to a flat
/// key — either `{"src": "#motor"}` or `{"srcexpr": "'#motor_' + id"}` —
/// not a nested `{"target": {"Src": ...}}` shape. This keeps minijinja
/// templates' flat attribute access (`{{ invoke_info.src }}`) working for
/// the literal case and lets them branch on `{% if invoke_info.srcexpr %}`
/// for runtime evaluation, mirroring every other SCXML dual-attribute
/// pair (`content` / `contentexpr`, `type` / `typeexpr`). Variants are
/// distinguished by field name, so untagged deserialisation has no
/// string-shape ambiguity to resolve.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum MeshRpcTarget {
    /// Static `src="#<machine_name>"`. Topology resolves it to a
    /// deploy.yaml binding at build time.
    Src { src: String },
    /// Runtime `srcexpr="<datamodel expression>"`. Evaluated at
    /// `<invoke>` entry; result must be a `#<machine_name>` string
    /// matching a static binding (no peer discovery implied — §3.3).
    SrcExpr { srcexpr: String },
}

impl Default for MeshRpcTarget {
    fn default() -> Self {
        Self::Src { src: String::new() }
    }
}

impl MeshRpcTarget {
    /// The static `#<machine_name>` literal, if this is the [`Self::Src`]
    /// variant. `None` for [`Self::SrcExpr`] because the resolution of a
    /// runtime expression cannot be surfaced at build time — topology
    /// enumeration must skip such invokes.
    pub fn src_literal(&self) -> Option<&str> {
        match self {
            Self::Src { src } => Some(src.as_str()),
            Self::SrcExpr { .. } => None,
        }
    }
}

/// SCE Mesh §9.5: short-lived RPC invoke (`<invoke type="sce:mesh-rpc">`).
///
/// Distinct from the SCXML-session kinds because mesh-rpc is a single
/// request / single reply RPC layered over W3C invoke lifecycle events — no
/// child session, no `<finalize>` stream, no autoforward. Only the truly
/// universal invoke fields ([`InvokeBase`]) are shared; `child_name` /
/// `autoforward` do not apply here and the type rejects setting them.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct MeshRpcInvokeInfo {
    #[serde(flatten)]
    pub base: InvokeBase,
    /// Target selector (§9.5). [`MeshRpcTarget`] enforces exactly-one
    /// between `src` and `srcexpr` at the type level; the `#[serde(flatten)]`
    /// on an untagged sum produces a flat `src`/`srcexpr` key in the
    /// rendered template context, preserving pre-existing byte goldens
    /// for every fixture that uses `src`.
    #[serde(flatten)]
    pub target: MeshRpcTarget,
    /// Value of the required `<param name="_mesh_event">`. This populates the
    /// envelope `type` field — never taken from any author-named `<param>`.
    pub mesh_event: String,
    /// Value of the optional `<param name="_mesh_deadline_ms">`, if present.
    /// `<param>` deadline overrides any deploy.yaml binding-level deadline
    /// (§9.5 precedence rule).
    ///
    /// Serializes to JSON `null` when absent (no `skip_serializing_if`),
    /// aligning with [`crate::model::DoneDataParam`] so minijinja
    /// templates can use the canonical `is not none` test without
    /// tripping over `undefined` vs `null` ambiguity.
    pub deadline_ms: Option<u64>,
    /// The `srcexpr` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives: the place a lowering for an engine
    /// that evaluates the document's own `<invoke>` rewrites. `None` for a `src`.
    #[serde(skip)]
    pub srcexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Codegen-internal: the native expression of the string [`MeshRpcTarget::SrcExpr`]
    /// computes, which a machine of a data model with no script engine reads
    /// when the invocation starts to name the peer it asks. Empty for a `src`,
    /// and for a document under another data model, whose `srcexpr` a script
    /// engine evaluates. Unlike a hybrid `<invoke>`'s, the attribute is left
    /// standing: the templates read it as "this request resolves its peer when
    /// it starts", and only the one site that evaluates it prefers this.
    /// Transient and outside the AST contract, as [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src: String,
    /// Codegen-internal: whether [`Self::native_src`] can fail — a checked
    /// integer operation in the expression. A failure is an attribute that
    /// cannot be evaluated: `error.execution` is raised and nothing is sent.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src_fails: bool,
}

impl std::ops::Deref for MeshRpcInvokeInfo {
    type Target = InvokeBase;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl std::ops::DerefMut for MeshRpcInvokeInfo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

/// SCE_MESH.md §9.6.2 wire-14/20 peer entry — a machine name paired with
/// the author-selected deploy.yaml transport for the scxml-remote invoke
/// channel. `transport` is `None` for same-device cross-partition peers
/// that take the implicit shm fallback (today's only wired codegen path);
/// `Some(<name>)` carries a cross-device declaration resolved from
/// `machines.<parent>.bindings["#<peer>"].transport`. Session 1 of the
/// cross-device roll-out records the field on the model; Session 2 adds
/// `connect_endpoint` so custom_tcp codegen has the peer's listen address
/// available for the per-peer `CustomTcp::Client` ctor args.
///
/// `connect_endpoint` mirrors `transport`: it is `Some` only when the peer
/// actually needs an endpoint (currently custom_tcp only) AND the peer's
/// device has `transports.custom_tcp.listen` declared in deploy.yaml; all
/// other paths (shm, local, missing device config) keep it `None`. Stored
/// unquoted — the template emits the quoted C++ string literal.
#[derive(Debug, Clone, Serialize, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ScxmlRemotePeerBinding {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_endpoint: Option<String>,
}

impl ScxmlRemotePeerBinding {
    /// Construct a peer entry with no author-declared transport — the
    /// same-device shm implicit-fallback shape. Keeps call sites tidy
    /// where the transport is always absent (today's classifier callers
    /// that operate on same-device data).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            transport: None,
            connect_endpoint: None,
        }
    }
}

/// §scxml-6.4: Static invoke (`<invoke src="..."` or inline `<content>`).
///
/// Holds only the fields the static lifecycle actually uses. Hybrid-only
/// fields (`srcexpr`, `contentexpr`) do not appear here — the type system
/// guarantees `Invoke::Scxml` never carries them. Common metadata lives on
/// [`InvokeSessionCommon`] and is accessible via `Deref` so
/// `scxml_info.invoke_id` still reads naturally.
///
/// Inline `<content><scxml>` is resolved during parse (see
/// `SCXMLParser::parse_invoke`); the parser pre-parses the inline child
/// into [`Self::inline_child`] and rewrites `src` to the canonical
/// `#<synth_name>` Mesh peer reference (SCE_MESH.md §9.6.6 rules 1-2).
/// No disk side-effect: synth-invoke children no longer materialise as
/// sibling `.scxml` files in the parent's source directory; the §9.6.6
/// naming convention is enforced by codegen emit when applicable, not by
/// a parser write. External `src="file.scxml"` invokes keep
/// `inline_child = None` and resolve through disk at codegen time.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ScxmlInvokeInfo {
    #[serde(flatten)]
    pub common: InvokeSessionCommon,
    // No doc comment: it would become this field's description in the
    // published schema (apis/forge-ast.v1.schema.json). What it holds is said
    // on `finalize_actions` below.
    pub finalize_content: String,
    /// The `<finalize>` body as executable content, read as every other block
    /// of executable content is and kept whole, whatever its script form says:
    /// what the element holds and, where it holds none, the `<assign>` of each
    /// name of `namelist` and each `<param>`'s `location` the automatic update
    /// stands for, each read as always run. Empty where there is no
    /// `<finalize>`, and in a model not built from the text of a document, which
    /// holds the script text alone. Read by the bound of the internal queue,
    /// which counts what the body raises as it counts any other block
    /// ([`crate::internal_queue_bound`]), and by each generated backend, which
    /// refuses a body its script cannot say. `finalize_content` is the script a
    /// generated machine runs in its script engine, with `_event` bound to the
    /// event the child sent (`crate::parser::finalize_script`); for an empty
    /// `<finalize>`, the update it stands for. That script is empty when the
    /// element is absent, and when the body holds an element the script has no
    /// statement for: a backend that runs the script refuses such a body by the
    /// element, rather than run the rest. `#[serde(skip)]` keeps it out of the
    /// Forge AST wire format and the JSON schema, as [`Self::inline_child`] is.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub finalize_actions: Vec<Action>,
    pub src: String,
    pub namelist: String,
    /// Pre-parsed inline-`<content>` child model. `Some(model)` when the
    /// invoke carried `<content><scxml>…</scxml></content>` and the
    /// parser captured the child as a structured submodel; `None` for
    /// external `src="…"` invokes (codegen reads those from disk via
    /// [`InvokeSessionCommon::child_name`]). `#[serde(skip)]` keeps this
    /// field out of the Forge AST wire format and the JSON schema — it
    /// is parser↔codegen internal state, not part of the published IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub inline_child: Option<Box<SCXMLModel>>,
    /// Raw SCXML text the parser wrapped for [`Self::inline_child`]
    /// (`<?xml version="1.0"?>` prologue + the `<scxml>…</scxml>` body as
    /// its author wrote it, with the namespace bindings it inherits from
    /// the parent declared on its root). Co-populated with
    /// `inline_child` (both `Some` or both `None` — a child that does not
    /// parse refuses its parent rather than leaving `inline_child` empty) so
    /// codegen can
    /// re-materialise the synth SCXML next to the parent's `_sm.*`
    /// in `-o` when a downstream consumer needs it on disk:
    /// `--deploy` topology iteration (`inject_partition_context_for`
    /// parses every declared machine by name), and a build that generates
    /// the child as a machine of a deployment of its own (the mesh rule-3
    /// override in `tests/CMakeLists.txt`). The child's local machine is
    /// written by the run that writes the parent, from [`Self::inline_child`].
    /// Re-emit lands in the caller-controlled `-o`, never in the
    /// parent's source directory — the bug-report pollution case stays
    /// closed.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub inline_child_xml: Option<String>,
    /// Where the inline child's root element stands in the document the parser
    /// read, as byte offsets into it: what a lowering that rewrites the child's
    /// text puts the rewritten child back at. Co-populated with
    /// [`Self::inline_child`], and `None` for a model built from anything but
    /// the text of a document.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub inline_child_range: Option<std::ops::Range<usize>>,
    /// Where each position [`Self::inline_child`] records stands in the
    /// document the parser read. The child is parsed from its own text under
    /// its own label (`<synth>.scxml`), so a refusal raised against it after
    /// the parse is in the child's coordinates; this is what moves it to the
    /// rows its author wrote, as the parse's own refusals are moved.
    /// Co-populated with [`Self::inline_child`].
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub inline_child_positions: Option<AuthoredPositions>,
    /// The `src` attribute as written and where, for a child named by it — a
    /// file, or a statechart of the standard library (`sce:std/...`) — and
    /// `None` for a child written in `<content>`. [`Self::src`] is the name the
    /// child is started by, which the parser rewrites for a standard child
    /// (`#<synth>`); this is what the author wrote, which a lowering that writes
    /// the child beside its parent as a file of its own reads the child's name
    /// from, and rewrites to the name that file is written under
    /// (`crate::forge::static_js`).
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub src_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// SCE_MESH.md §9.6 remote `<invoke type="scxml">`. When `src` is of the
    /// form `#<name>` and `<name>` matches a distinct mesh machine declared
    /// in `deploy.yaml`, this carries that machine name (without the leading
    /// `#`). C++ codegen branches on this field to emit the §9.6.2 wire-14
    /// `InvokeStart` dispatch, falling back to the §10.7.1
    /// `SESSION_F_TRANSPORT_UNAVAILABLE` raise when the deployment attaches
    /// no transport binding to that peer. `None` for local W3C invokes (inline
    /// `<content>` or file-relative `src`) and for non-mesh builds — those
    /// flow through the existing local-invoke path unchanged. Populated
    /// by `inject_partition_context_for` from the deploy topology.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_mesh_target: Option<String>,
    /// SCE_MESH.md §9.6 cross-device transport — the author-declared
    /// transport on `machines.<parent>.bindings["#<peer>"]` when the peer
    /// is cross-device. `None` when `remote_mesh_target` is also `None`
    /// (not a remote invoke) OR the invoke is cross-partition same-device
    /// (implicit shm fallback, today's only wired codegen path). The
    /// Session 1 cross-device validator rejects cross-device declarations
    /// whose transport is not yet wired by Session 2 C++ dispatch, so
    /// this field is only a diagnostic payload until Session 2 lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_mesh_transport: Option<String>,
}

/// §scxml-6.4.1: what an `<invoke>` hands its child — each `<param>` of `base`,
/// then each name of its `namelist` as the `<param name="x" expr="x"/>` it
/// abbreviates. One list, so the judge and the lowering of a static invoke read
/// the same arguments in the same order, whichever way the child is named. A
/// `namelist` name carries the `<invoke>`'s own position, which is the only one
/// the model records for it.
fn invoke_arguments(base: &InvokeBase, namelist: &str) -> Vec<Param> {
    base.params
        .iter()
        .cloned()
        .chain(namelist_params(namelist, base.source_location.as_ref()))
        .collect()
}

/// The `<param name="x" expr="x"/>` each name of `namelist` abbreviates
/// (§scxml-6.4.1), placed at `at`, the `<invoke>`'s own position.
fn namelist_params<'a>(
    namelist: &'a str,
    at: Option<&'a SourceLocation>,
) -> impl Iterator<Item = Param> + 'a {
    namelist.split_whitespace().map(move |name| Param {
        name: name.to_string(),
        expr: name.to_string(),
        source_location: at.cloned(),
        ..Param::default()
    })
}

/// The machine name of the statechart whose document's file stem is `stem`
/// (SCE_ACCEPTED_SUBSET.md §2.1): the stem written as an identifier by the
/// spelling every forge document's artifacts take
/// ([`crate::letter_case::to_snake_case`]), so `job-tester.scxml` is the machine
/// `job_tester` as `bounded-collection.scxml` is the unit `bounded_collection`.
///
/// Every name a backend writes for the machine derives from this one: its
/// files, its module, package or namespace, its types and its symbols, and the
/// name a parent starts it by. So each reader that names a statechart by its
/// file asks it here (the parser, an `<invoke src>` naming its child, a run
/// naming the files it writes), and none spells the stem a second way. The
/// file keeps the stem as its author wrote it: a child is read from
/// [`ScxmlInvokeInfo::child_file_name`], and a diagnostic names the path the
/// caller gave.
pub fn statechart_machine_name(stem: &str) -> String {
    crate::letter_case::to_snake_case(stem.to_string())
}

/// The stem of the document an `<invoke src>` names as a file, as written: the
/// last component of the path, a `file:` scheme dropped, without its
/// extension. `None` for a path with none.
fn src_file_stem(src: &str) -> Option<String> {
    let stripped = src.replace("file:", "");
    std::path::Path::new(&stripped)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_string)
}

/// Whether a `<finalize>` of `actions`, whose script is `content`, does
/// anything: its body holds executable content, or it is empty and stands for an
/// update ([`ScxmlInvokeInfo::finalize_content`]).
fn finalize_does_anything(actions: &[Action], content: &str) -> bool {
    !actions.is_empty() || !content.trim().is_empty()
}

impl ScxmlInvokeInfo {
    /// Whether the invocation has a `<finalize>` that does anything for its
    /// child's events: one whose body holds executable content, or an empty one
    /// that stands for an update ([`Self::finalize_content`]). An empty one with
    /// nothing to update does nothing, as an absent one does.
    pub fn finalizes(&self) -> bool {
        finalize_does_anything(&self.finalize_actions, &self.finalize_content)
    }

    /// What this invoke hands its child ([`invoke_arguments`]).
    pub fn arguments(&self) -> Vec<Param> {
        invoke_arguments(&self.common.base, &self.namelist)
    }

    /// The machine name of the child an `<invoke src>` names as a file: the stem
    /// of the path, a `file:` scheme dropped, written as the child's own parse
    /// names it ([`statechart_machine_name`]), and empty for a path with none.
    /// Its document is the file of that stem as written, beside the invoking
    /// one ([`Self::child_file_name`]), whatever directory the path names.
    pub fn file_child_name(src: &str) -> String {
        src_file_stem(src)
            .map(|stem| statechart_machine_name(&stem))
            .unwrap_or_default()
    }

    /// The file name of the child this invoke reads from disk: `<stem>.scxml`,
    /// the stem as `src` writes it, in the directory of the document that
    /// invokes it, the document the parse types the invoke's arguments against
    /// and the generated backends start. Not `<child_name>.scxml`: the machine
    /// name is the stem written as an identifier, and `child-x.scxml` is not
    /// `child_x.scxml`. `None` for a child whose document the invoke carries
    /// (written in `<content>`, or a standard statechart), and for one with no
    /// name.
    pub fn child_file_name(&self) -> Option<String> {
        if self.inline_child.is_some() || self.common.child_name.is_empty() {
            return None;
        }
        src_file_stem(&self.src).map(|stem| format!("{stem}.scxml"))
    }

    /// The child's document as `src` names it from the document that holds
    /// this invoke (§scxml-6.4): the directory `src` names, past a `file:`
    /// scheme, holding [`Self::child_file_name`]. Relative to that document's
    /// directory, where [`crate::parser::locate_child_document`] looks for it.
    /// `None` where [`Self::child_file_name`] is.
    pub fn child_document_path(&self) -> Option<std::path::PathBuf> {
        let file_name = self.child_file_name()?;
        let written = self.src.replace("file:", "");
        let directory = std::path::Path::new(&written)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""));
        Some(directory.join(file_name))
    }

    /// Whether a run that generates the document holding this invoke writes
    /// the machine of the child it carries ([`Self::inline_child`]). Not when
    /// a deploy placed the child on another partition
    /// ([`Self::remote_mesh_target`], SCE_MESH.md §9.6.6 rule 3): its machine
    /// is that partition's, generated with the deploy by the run of that
    /// partition from the document this run writes, and the machine starting
    /// it reaches it through the transport and names no file of it. A machine
    /// written by both runs is a file with two producers, of which the first
    /// is the wrong one: a child shaped for a parent in its own process.
    pub fn carries_a_child_written_with_its_parent(&self) -> bool {
        self.inline_child.is_some() && self.remote_mesh_target.is_none()
    }
}

impl HybridInvokeInfo {
    /// What this invoke hands the child its value names ([`invoke_arguments`]):
    /// how the child was named does not change what its arguments are.
    pub fn arguments(&self) -> Vec<Param> {
        invoke_arguments(&self.common.base, &self.namelist)
    }
}

impl UnsupportedInvokeInfo {
    /// The alias, in [`SCXMLModel::imported_records`], of the record this
    /// invocation's request is: the one the build derives for a call of a seam
    /// (docs/adr/0170, the amendment of order step 6, item 4), or the one
    /// `sce:request` names (SCE Accepted Subset §2.12). Empty for a request that
    /// is no record.
    pub fn request_record(&self) -> &str {
        match self.seam_call.as_deref() {
            Some(call) => &call.request,
            None => &self.request_schema,
        }
    }

    /// The alias of the record this invocation completes with, as
    /// [`Self::request_record`] names its request's: the call's derived
    /// completion, or the one `sce:result` names. Empty for a completion that is
    /// no record.
    pub fn result_record(&self) -> &str {
        match self.seam_call.as_deref() {
            Some(call) => &call.result,
            None => &self.result_schema,
        }
    }

    /// §scxml-6.4.1: the `namelist` of an `<invoke>` a host runs is its
    /// `<param name="x" expr="x"/>`s written short — the host receives the pairs
    /// beside the `<param>`s — so each name is appended to the params, in the
    /// order [`ScxmlInvokeInfo::arguments`] gives a child session, and the
    /// `namelist` itself is cleared.
    pub fn fold_namelist_into_params(&mut self) {
        let names = std::mem::take(&mut self.namelist);
        let at = self.base.source_location.clone();
        self.base
            .params
            .extend(namelist_params(&names, at.as_ref()));
    }
}

/// §scxml-6.4: Hybrid invoke (runtime `srcexpr`/`contentexpr`).
///
/// Scxml-only fields (`src`) do not appear here; hybrid invokes resolve
/// their target at runtime, so the legacy flat struct's mixed fields are now
/// variant-scoped. A generated machine runs no `<finalize>` for one: the
/// `<finalize>` is kept only so that a backend refuses it by name.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct HybridInvokeInfo {
    #[serde(flatten)]
    pub common: InvokeSessionCommon,
    /// Runtime expression that resolves to a child SCXML path.
    /// Empty if `contentexpr` is used instead.
    pub srcexpr: String,
    /// The `srcexpr` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives.
    #[serde(skip)]
    pub srcexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Runtime expression that produces inline SCXML content.
    /// Empty if `srcexpr` is used instead.
    pub contentexpr: String,
    /// The `expr` of the `<content>` child `contentexpr` was read from, as
    /// written and where.
    #[serde(skip)]
    pub contentexpr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The documents `sce:candidates` declares this invoke may start, in
    /// the order written. Empty when the author declared none, which is
    /// the state every hybrid invoke was in before the attribute existed.
    ///
    /// ⚠ This is what lets an AOT target honour the VALUE a `srcexpr`
    /// computes rather than only the fact that it computed
    /// (docs/SCE_ACCEPTED_SUBSET.md §2.13). The build generates one child
    /// per candidate and the runtime picks by the evaluated value; a value
    /// naming none of them is `error.execution`, which is what the
    /// Interpreter does when the document will not load.
    ///
    /// ⚠⚠ Matching is by document STEM, not by the spelling the author
    /// wrote. An expression is free to compute `file:…`, an absolute path
    /// or a relative one for the same document, so a comparison against
    /// the declared text would answer differently for three ways of saying
    /// one thing. The stem is also the name codegen already gives a child,
    /// so the match and the generated symbol cannot disagree.
    pub candidates: Vec<InvokeCandidate>,
    /// §scxml-6.4.1: the `namelist` attribute as written — the same field
    /// [`ScxmlInvokeInfo::namelist`] carries, for the same clause. How the
    /// child was named does not change what its arguments are, so a hybrid
    /// invoke validates and passes it exactly as a static one does.
    pub namelist: String,
    /// Codegen-internal: the `srcexpr` of a hybrid invoke in a `sce-static`
    /// document, as an owned string expression in the backend's own language,
    /// read from the machine's fields when the invocation starts — the value
    /// whose document stem names the candidate to start. Empty for an invoke of
    /// a document under another data model, which a script engine evaluates.
    /// [`Self::srcexpr`] is cleared once it is set, so no template evaluates the
    /// attribute a second time. Transient and outside the AST contract, as
    /// [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src: String,
    /// Codegen-internal: whether [`Self::native_src`] can fail — a checked
    /// integer operation in the expression. A failure is an attribute that
    /// cannot be evaluated: `error.execution` is raised and nothing starts.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub native_src_fails: bool,
    /// The `<finalize>` this invoke carries, as [`ScxmlInvokeInfo::finalize_content`]
    /// holds one: the script of its body, or the update an empty one stands for.
    /// Kept so that a backend that starts the computed child with no `<finalize>`
    /// refuses one by name rather than drop it. Not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub finalize_content: String,
    /// The executable content the `<finalize>` holds, as
    /// [`ScxmlInvokeInfo::finalize_actions`] holds it. Not part of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub finalize_actions: Vec<Action>,
}

impl HybridInvokeInfo {
    /// Whether the invocation has a `<finalize>` that does anything, as
    /// [`ScxmlInvokeInfo::finalizes`] answers it.
    pub fn finalizes(&self) -> bool {
        finalize_does_anything(&self.finalize_actions, &self.finalize_content)
    }

    /// §scxml-6.4: the document an AOT backend instantiates in place of the
    /// one the expression names at runtime — an immediate `<final>` named
    /// `child_name` — or `None` when there is nothing to stand in for.
    ///
    /// The AOT backends evaluate `srcexpr` / `contentexpr` only to classify
    /// errors, then start a pre-generated child; that child's compiled shape
    /// is the stub's only runtime-observable contribution, so an immediate
    /// `<final>` yields the W3C-correct `done.invoke` whatever the expression
    /// would have named. Its `name` is the synthesized `child_name`, so the
    /// parser emits matching symbols without a rename.
    ///
    /// `None` for an invoke that declared `sce:candidates` — its real
    /// children are the documents it may start, and a stub would be a
    /// machine nothing can reach — and for one with no `child_name`.
    ///
    /// One owner for the text: code generation writes it, and the tracked
    /// W3C copies are held to it, so the two cannot drift apart.
    pub fn stub_document(&self) -> Option<String> {
        let child_name = &self.common.child_name;
        if !self.candidates.is_empty() || child_name.is_empty() {
            return None;
        }
        Some(Self::stub_document_named(child_name))
    }

    /// The text of the stub child named `child_name`, as code generation
    /// writes it ([`Self::stub_document`]): what a reader that asks whether a
    /// file is one the generator wrote compares the file against.
    pub fn stub_document_named(child_name: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?>\n\
             <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
             name=\"{child_name}\" initial=\"final\" version=\"1.0\">\n\
             \x20 <final id=\"final\"/>\n\
             </scxml>\n"
        )
    }
}

/// One document a hybrid `<invoke>` may start, as `sce:candidates` named it.
///
/// `stem` is the identity: it is what the runtime compares the evaluated
/// value against, and what codegen names the generated child by. `path` is
/// kept because the build has to find the document, and because a refusal
/// that says which entry was wrong needs the author's own spelling.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InvokeCandidate {
    /// The path exactly as the author wrote it in `sce:candidates`.
    pub path: String,
    /// File stem of that path — the identity the runtime matches on.
    pub stem: String,
    /// §scxml-6.4: the candidate's own [`InvokeSessionCommon::child_needs_script_engine`].
    ///
    /// ⚠ Per candidate, not per invoke: each is a different document, and
    /// only the one the value names is started. The invoke-level field is
    /// never populated for a hybrid invoke, so a candidate that runs a
    /// script engine was started without one before this existed.
    ///
    /// Named as the invoke-level fields are, so a template that seeds a
    /// child reads the same names whichever it was handed.
    pub child_needs_script_engine: bool,
    /// §scxml-6.4.1: the candidate's own top-level `<data>`, as declared, when
    /// it is a `datamodel="sce-static"` document this build could read; `None`
    /// for one under another data model or one that could not be read. A static
    /// parent holds each argument it hands the candidate to one of these, so a
    /// value is typed against the variable it lands in
    /// ([`InvokeSessionCommon::child_static_variables`], per candidate). Not part
    /// of the IR.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_static_variables: Option<Vec<Variable>>,
    /// Codegen-internal: the candidate is a `datamodel="sce-static"` document
    /// this build read — [`InvokeSessionCommon::child_is_static`], per
    /// candidate. A backend whose child is a value the parent holds, with no
    /// constructor to give it the invoke's arguments, starts such a child in two
    /// steps and hands the values over between them (C11). Outside the IR
    /// contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_is_static: bool,
    /// Codegen-internal: the candidate may address its parent —
    /// [`InvokeSessionCommon::child_has_send_to_parent`], per candidate. Gates
    /// the parent routing a backend stamps on a child it starts. Outside the IR
    /// contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_has_send_to_parent: bool,
    /// Codegen-internal: a top-level `<final>` of the candidate carries a
    /// `<donedata>` — [`InvokeSessionCommon::child_ends_with_done_data`], per
    /// candidate, since each is a different document with its own finals.
    /// Outside the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_ends_with_done_data: bool,
    /// Codegen-internal: the candidate arms delayed sends, so it has a scheduler
    /// and a `_tick` entry point —
    /// [`InvokeSessionCommon::child_needs_event_scheduler`], per candidate.
    /// Outside the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_needs_event_scheduler: bool,
    /// Codegen-internal: the candidate declares `<sce:action>`s —
    /// [`InvokeSessionCommon::child_declares_host_acts`], per candidate. Each
    /// candidate is a different document with its own acts, so the host the
    /// invoke builds it with is its own too. Outside the IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_declares_host_acts: bool,
    /// Codegen-internal: the candidate states a duty —
    /// [`InvokeSessionCommon::child_declares_host_duties`], per candidate.
    /// Outside the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_declares_host_duties: bool,
    /// Codegen-internal: the candidate takes a map seed at its start —
    /// [`InvokeSessionCommon::child_takes_map_seed`], per candidate. Outside
    /// the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_takes_map_seed: bool,
    /// Codegen-internal: a judge of the candidate's saved state puts its maps'
    /// entries somewhere —
    /// [`InvokeSessionCommon::child_judges_saved_maps`], per candidate.
    /// Outside the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_judges_saved_maps: bool,
    /// Codegen-internal: the candidate's state may hold a reference to a blob —
    /// [`InvokeSessionCommon::child_keeps_blobs`], per candidate. Outside the IR
    /// contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub child_keeps_blobs: bool,
    /// Codegen-internal: the call that answers the host THIS candidate is built
    /// with — [`InvokeSessionCommon::child_host_call`], per candidate. Empty for a
    /// candidate that declares no act. Outside the IR contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub child_host_call: String,
    /// Codegen-internal: the type of what [`Self::child_host_call`] answers, per
    /// candidate — [`InvokeSessionCommon::child_host_type`]. Outside the IR
    /// contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_text")]
    #[cfg_attr(test, schemars(skip))]
    pub child_host_type: String,
    /// Codegen-internal: the arguments the invoke hands THIS candidate, each
    /// lowered to a value of the type of the candidate's variable of the same
    /// name ([`Param::native_seed`]) — those the candidate declares, which is
    /// all it keeps (§scxml-6.4.3). Set by [`crate::forge::static_lowering`],
    /// outside the AST contract, but read by the templates through the
    /// serialized model as [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_empty")]
    #[cfg_attr(test, schemars(skip))]
    pub seeds: Vec<Param>,
    /// Codegen-internal: the arguments this candidate declares no variable for,
    /// lowered to a value ([`Param::native_value`]) that is evaluated and left
    /// out: an argument is evaluated whatever the child keeps, and one that
    /// cannot be is reported (§scxml-6.4.3, §scxml-5.7.1). Set by
    /// [`crate::forge::static_lowering`] and read by the templates through the
    /// serialized model, as [`Self::seeds`] is; outside the AST contract.
    #[serde(default, skip_serializing_if = "for_templates::skip_empty")]
    #[cfg_attr(test, schemars(skip))]
    pub unkept: Vec<Param>,
    /// Codegen-internal: what the candidate asks of Mesh —
    /// [`InvokeSessionCommon::child_mesh`], per candidate. Outside the IR
    /// contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_mesh: ChildMesh,
    /// Codegen-internal: whether a saved state can hold this candidate's whole
    /// state — [`InvokeSessionCommon::child_saves`], per candidate. Outside the
    /// IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_saves: bool,
    /// Codegen-internal: whether the Swift runtime saves this candidate's whole
    /// state — [`InvokeSessionCommon::child_swift_saves`], per candidate. Outside
    /// the IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_swift_saves: bool,
    /// Codegen-internal: the event of the first fact this candidate says into an
    /// event journal — [`InvokeSessionCommon::child_says_facts`], per candidate.
    /// Outside the IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_says_facts: Option<String>,
    /// Codegen-internal: whether this candidate reads `_x.position` —
    /// [`InvokeSessionCommon::child_reads_position`], per candidate. Outside the
    /// IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_reads_position: bool,
    /// Codegen-internal: whether this candidate says that a person stands no
    /// more — [`InvokeSessionCommon::child_revokes`], per candidate. Outside the
    /// IR contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_revokes: bool,
    /// Codegen-internal: what the candidate reads of each event it is sent —
    /// [`InvokeSessionCommon::child_receives`], per candidate. Outside the IR
    /// contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_receives: Option<ChildReceives>,
    /// Codegen-internal: what the candidate holds on a stack —
    /// [`InvokeSessionCommon::child_stands`], per candidate. Outside the IR
    /// contract.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub child_stands: Option<Box<crate::forge::stack_sum::Stands>>,
}

/// §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the stem of the document a path
/// or a computed value names — what a hybrid `<invoke>`'s evaluated `srcexpr`
/// is matched against the declared `sce:candidates` by.
///
/// An expression is free to compute `file:x.scxml`, `./x.scxml`, an absolute
/// path or a Windows one for the same document, so the text is reduced to what
/// the build names the generated child by: after the last `/` or `\`, without
/// a `file:` scheme, without the extension that follows its last `.`. A `.`
/// that opens the name is a name, not an extension.
///
/// ⚠ One rule, in eight places: this function, the `DocumentStem` of each of
/// the six generated runtimes and the `candidate` of the library a document
/// lowered for the Interpreter installs (`sce_static.js`), are held to the one
/// table `tests/document_stem/document_stem.json`. The build reads each declared
/// candidate by it ([`InvokeCandidate::from_path`]) and a runtime reads the
/// value by it, so the two cannot disagree about the stem of one document — as
/// they could when this was `Path::file_stem`, which does not split on `\` on
/// a Unix build and keeps a `file:` scheme in the stem.
pub fn document_stem(value: &str) -> &str {
    let name = value
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(value)
        .trim_start_matches("file:");
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

impl InvokeCandidate {
    /// Derive a candidate from one entry of `sce:candidates`.
    ///
    /// `None` when the entry names no document (`""`, `"."`, `".."`, a bare
    /// separator, a path ending in one). The caller words the refusal, because
    /// what it can say about a bad entry differs by where the entry came from.
    ///
    /// ⚠ Every producer of a candidate comes through here. The stem is an
    /// identity two readers have to agree on — the parser reading
    /// `sce:candidates`, and the pseudo-code reader rebuilding this model
    /// from rendered text — and a second derivation is exactly how they
    /// would come to disagree about which document a value names.
    pub fn from_path(path: &str) -> Option<Self> {
        let stem = document_stem(path).to_string();
        if stem.is_empty() || stem.chars().all(|c| c == '.') {
            return None;
        }
        Some(Self {
            path: path.to_string(),
            stem,
            ..Default::default()
        })
    }
}

impl std::ops::Deref for ScxmlInvokeInfo {
    type Target = InvokeSessionCommon;
    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for ScxmlInvokeInfo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

impl std::ops::Deref for HybridInvokeInfo {
    type Target = InvokeSessionCommon;
    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for HybridInvokeInfo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

/// Top-level `<sce:driver href="..."/>` declaration on the SCXML
/// root. References an externally-authored driver header that the C11
/// backend `#include`s into the emitted `*_sm.c`. Author-time
/// reference only; SCE does not parse the driver header itself —
/// cross-TU signature verification is delegated to the C compiler.
///
/// Resolution happens at compile-model time: each `href` is joined
/// against `deploy.yaml`'s `platform.driver_root` (or the SCXML file's
/// parent directory as fallback), and an unresolved path surfaces
/// `mcu/driver-header-not-found`. Only the C11 backend consumes this
/// field for codegen emission.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DriverRef {
    /// `href="..."` — author-written path to the driver header. May be
    /// absolute or relative to the resolved root directory. Stored
    /// verbatim (no canonicalisation) so the original string can appear
    /// in `actual` payloads of `mcu/driver-header-not-found`.
    pub href: String,
    /// Post-resolution absolute path of the driver header, populated by
    /// the compile-model-time resolver (`crate::lib`-level entry points).
    /// `None` immediately after parser exit; `Some(...)` once the
    /// resolver has confirmed the file exists. Codegen consumes this
    /// field — not `href` — when emitting `#include` lines so the
    /// emitted path matches what was actually resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_path: Option<String>,
    /// 0-based document order within the SCXML root's `<sce:driver>`
    /// declarations. Lets diagnostics quote a stable index when the
    /// source file lacks reliable line numbers.
    pub document_order: u32,
    /// Source location of the `<sce:driver>` element (post-preprocessor
    /// row/col). `None` when the parser cannot reconstruct the position
    /// — diagnostics fall back to file-level anchoring in that case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One kind of handle the host holds of what the machine keeps for it, a
/// top-level `<sce:host-handle>` on the document root (docs/adr/0111, D3).
///
/// The machine's door keeps a table of `capacity` entries for the kind. The
/// host takes an entry before it tells the machine of the object and passes
/// its index in the event that declares it; the index's type in the datamodel
/// is `handle:<kind>`. The host ends it by its release, which posts
/// `released`, and, where the kind names one, by the end of its delivery,
/// which posts `delivery_ended`; both carry the record
/// `sce:std/host/handle_end.scxml`.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct HostHandleKind {
    /// `kind`: the kind's name, an identifier, which the datamodel type
    /// `handle:<kind>` and the door's operations on the kind's table are
    /// spelled with.
    pub kind: String,
    /// `capacity`: how many handles of the kind may be held at once, the
    /// number of entries of its table (a positive `u32`).
    pub capacity: u32,
    /// `scope`: the kind each handle of this kind is taken in, if any. The
    /// end of a handle of the scope's kind ends every handle taken in it, in
    /// the same step, by its own `released` event alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// `released`: the event a handle's release posts, once, whichever way
    /// the release was made.
    pub released: String,
    /// `delivery-ended`: the event the end of a handle's delivery posts,
    /// once, for a kind whose host may stop taking the machine's outputs for
    /// a handle it still holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_ended: Option<String>,
    /// The `<sce:host-handle>` element's position, where a refusal of the
    /// kind is placed. Not part of the IR.
    #[serde(skip)]
    pub source_location: Option<SourceLocation>,
}

/// The prefix of the datamodel type `handle:<kind>` (docs/adr/0111, D3): the
/// index of a handle of the kind the rest names.
pub const HOST_HANDLE_TYPE_PREFIX: &str = "handle:";

/// The record a host handle's `released` and `delivery-ended` events carry
/// (docs/adr/0111, D3), which a document that declares a kind imports by this
/// name whether its text does or not.
pub const HOST_HANDLE_END_SRC: &str = "sce:std/host/handle_end.scxml";

/// The record of a host handle's index, the type of a `handle:<kind>`
/// variable and of the `handle` field of [`HOST_HANDLE_END_SRC`].
pub const SLOT_INDEX_SRC: &str = "sce:std/collection/slot_index.scxml";

/// The fields a `handle:<kind>` variable starts as, `slot` and then
/// `generation`: the index whose generation is the one no entry is ever
/// taken at (`SlotIndex::RETIRED` in Rust, `SCE_SLOT_GENERATION_RETIRED` in
/// C11), so an end the machine makes of a variable it was never told a handle
/// in ends nothing.
pub const HOST_HANDLE_NO_ENTRY: [(&str, &str); 2] =
    [("slot", "0"), ("generation", "18446744073709551615")];

impl HostHandleKind {
    /// The events a handle of this kind ends by: `released`, then
    /// `delivery-ended` where the kind names one.
    pub fn end_events(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.released.as_str()).chain(self.delivery_ended.as_deref())
    }
}

/// One kind of link a statechart imports, an `<sce:import kind="link">`
/// (docs/adr/0111, D1, as amended 2026-12-06), read where the imports are read.
///
/// The machine keeps a table of `capacity` entries of the kind's instances,
/// each named by a handle of the datamodel type `link:<alias>`. An instance
/// enters it by a dial the machine asks for (`<invoke type="sce:link-dial">`),
/// whose completion carries the record `sce:std/link/opened.scxml`, or by the
/// host's own open, which posts `opened` with the same record, and with the
/// listener the instance came in on where the link names its listeners; it
/// leaves it by its close, which posts `closed` with the record
/// `sce:std/link/closed.scxml`.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkKind {
    /// The alias the import gives the link, which the type `link:<alias>` and a
    /// dial's `sce:link` name.
    pub alias: String,
    /// The name the link document gives itself.
    pub link: String,
    /// How many instances of the kind the machine holds at once, the number of
    /// entries of its table (the link's `<sce:instances capacity>`).
    pub capacity: u32,
    /// The event the host's own open of an instance posts (the link's
    /// `<sce:opened event>`), if it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// The event an instance's close posts (the link's `<sce:closed event>`), if
    /// it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// The names the link gives the endpoints its host accepts instances on
    /// (the link's `<sce:listeners>`, docs/adr/0111, D1, as amended
    /// 2026-12-08), in the order it declares them. Where it names any,
    /// `opened` carries the one an instance came in on as `listener`, a value
    /// of the enum of these names
    /// (`crate::forge::link_rows::listener_enum`), and the host's open names
    /// it. Empty for a link that names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listeners: Vec<String>,
    /// The event each frame, or value of one, an instance refuses is posted as
    /// (the link's `<sce:refused event>`, docs/adr/0111, D2), if it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// The codecs a refusal of the link names, each by the alias the link
    /// imports it under: the framer, then each codec a row decodes by, in the
    /// order the rows first name them
    /// (`crate::forge::link_rows::RefusalCodecs`). Empty for a link that
    /// declares no `<sce:refused>`. Read where the imports resolve, so not part
    /// of the IR.
    #[serde(skip)]
    pub refusal_codecs: Vec<String>,
    /// The event that tells the machine how many events of an instance's rows
    /// its inbox had no room for (the link's `<sce:backpressure event>`, under
    /// the policy `signal-event`, docs/adr/0111, D2), if it declares one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backpressure_event: Option<String>,
    /// The link's `<sce:backpressure>` is `block` (docs/adr/0111, D2): an event
    /// of a row the machine's inbox has no room for is one the link's pump
    /// keeps and hands on again, so the post that offered it counts no refusal.
    /// Read where the imports resolve, so not part of the IR.
    #[serde(skip)]
    pub blocks: bool,
    /// A refusal of the link says whether the instance closes for it
    /// (`crate::forge::link_rows::refusal_closes`): the link frames a stream
    /// by its framer's header and a header can be refused. The refusal of any
    /// other link has no such member, and the record the machine makes of one
    /// says the instance stays open. Read where the imports resolve, so not
    /// part of the IR.
    #[serde(skip)]
    pub refusal_closes: bool,
    /// The events the link's `<sce:inbound>` rows raise, in the order the rows
    /// first name them, each bound to the record its data is
    /// (`crate::forge::link_rows::type_rows`). Read where the imports resolve,
    /// so not part of the IR.
    #[serde(skip)]
    pub rows: Vec<String>,
    /// The events of `rows` whose value a C11 link hands on as the value that
    /// borrows its byte string (`crate::forge::link_rows::c11_value_is_lent`,
    /// docs/adr/0111, amendment of 2026-12-08), so a C11 coupling reads that
    /// byte string as the view it is. Read where the imports resolve, so not
    /// part of the IR.
    #[serde(skip)]
    pub lent_rows: Vec<String>,
    /// The name the document of the buffer pool the link's instances gather
    /// their frames in gives itself, where the link is pumped over one
    /// (`crate::forge::link_rows::gathers_in`, docs/adr/0111, amendment of
    /// 2026-12-08): the pool a host registers with a machine whose posted
    /// events hold their frame's slot. None for a link that receives into no
    /// pool. Read where the imports resolve, so not part of the IR.
    #[serde(skip)]
    pub frames_pool: Option<String>,
    /// Whether that pool's `<sce:sharing>` is `shared`: a context other than
    /// the holder of the drive moves its slots too, so a value that names the
    /// pool may cross to another thread, which the event a Rust coupling posts
    /// does where it holds its frame's slot (docs/adr/0111, amendment of
    /// 2026-12-09). False for an `owner`'s pool, and for a link that receives
    /// into no pool. Read where the imports resolve, so not part of the IR.
    #[serde(skip)]
    pub frames_shared: bool,
    /// The name the document of the link's framer gives itself, whose value
    /// the link's pump hands on beside each event a row raises; empty for a
    /// link that declares no rows. Read where the imports resolve, so not part
    /// of the IR.
    #[serde(skip)]
    pub framer: String,
    /// What a send over the link reads of its transmit side
    /// (`<send type="sce:link">`, docs/adr/0111, D3): whether it batches,
    /// whether it lends from a transmit pool, and its `<sce:outbound>` rows
    /// (`crate::forge::link_rows::send_side`). Read where the imports resolve,
    /// so not part of the IR.
    #[serde(skip)]
    pub transmit: LinkSendSide,
    /// The line of the `<sce:import>` that imports it, where a refusal of the
    /// kind is placed. Not part of the IR.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// What a machine reads of the transmit side of a link it imports, to send
/// over it (`<send type="sce:link">`, docs/adr/0111, D3;
/// `crate::forge::link_send`).
#[derive(Debug, Clone, Default)]
pub struct LinkSendSide {
    /// The link batches (`<sce:stages>`): an instance of it builds each frame
    /// on a stage, of the messages appended to it, and holds no operation that
    /// sends one message as one frame.
    pub staged: bool,
    /// The link names a transmit pool (`<sce:tx-pool>`), which a send of it
    /// can find with no free slot.
    pub pooled: bool,
    /// The link's `<sce:outbound>` rows, in the order it declares them.
    pub rows: Vec<LinkSendRow>,
}

impl LinkSendSide {
    /// The row that encodes `event`, where the link declares one.
    pub fn row(&self, event: &str) -> Option<&LinkSendRow> {
        self.rows.iter().find(|row| row.event == event)
    }
}

/// One `<sce:outbound>` row of a link, as a machine that sends over the link
/// reads it.
#[derive(Debug, Clone)]
pub struct LinkSendRow {
    /// The event the row encodes, which a send names it by.
    pub event: String,
    /// The value the row's codec encodes, as a statechart says one, or why it
    /// says none: the clause a reader places after the row it names.
    pub value: Result<LinkSendValue, String>,
}

/// The value a row of a link encodes, as a statechart says it: field by field,
/// each from a `<param>` of the send.
#[derive(Debug, Clone)]
pub struct LinkSendValue {
    /// The name the document of the row's codec gives itself, which generated
    /// code names the type of the value by.
    pub codec: String,
    /// The fields of the value, in the order the codec declares them, each a
    /// number or a truth value.
    pub fields: Vec<(String, crate::forge::model::SceType)>,
}

impl LinkKind {
    /// The events the kind's table posts of an instance: `opened`, then
    /// `closed`, each where the link declares it.
    pub fn table_events(&self) -> impl Iterator<Item = &str> {
        self.opened
            .as_deref()
            .into_iter()
            .chain(self.closed.as_deref())
    }

    /// The events the machine's coupling to the kind makes the record of
    /// (docs/adr/0111, D2): each row's, in the order the rows first name them,
    /// then the one its refusals are posted as and the one it signals its
    /// backpressure by, each where the link declares it. Each carries the
    /// handle of the instance it came from as `link`.
    pub fn raised_events(&self) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .map(String::as_str)
            .chain(self.refused.as_deref())
            .chain(self.backpressure_event.as_deref())
    }
}

/// The prefix of the datamodel type `link:<alias>` (docs/adr/0111, D1): the
/// handle of an instance of the link the document imports under the rest.
pub const LINK_TYPE_PREFIX: &str = "link:";

/// The record a dial's completion and a host's own open carry
/// (docs/adr/0111, D1), which a document that imports a link imports by this
/// name whether its text does or not.
pub const LINK_OPENED_SRC: &str = "sce:std/link/opened.scxml";

/// The record a dial fails with, its deadline's failure included
/// (docs/adr/0111, D1).
pub const LINK_DIAL_FAILED_SRC: &str = "sce:std/link/dial_failed.scxml";

/// The record an instance's close carries (docs/adr/0111, D3).
pub const LINK_CLOSED_SRC: &str = "sce:std/link/closed.scxml";

/// The record a refusal of an instance carries (docs/adr/0111, D2), which a
/// document imports by this name, whether its text does or not, where a link it
/// imports declares `<sce:refused>`. The record of a link's own refusal event
/// holds its fields, and beside them the link's `path` and its framer's view
/// as `header` (`crate::forge::link_rows::type_rows`).
pub const LINK_REFUSAL_SRC: &str = "sce:std/link/link_refusal.scxml";

/// The record the event a link signals its backpressure by carries
/// (docs/adr/0111, D2), which a document imports by this name, whether its text
/// does or not, where a link it imports declares `<sce:backpressure event>`.
/// The record of a link's own event holds its fields, and beside them the
/// handle of the instance (`crate::forge::link_rows::type_rows`).
pub const LINK_BACKPRESSURE_SRC: &str = "sce:std/link/backpressure.scxml";

/// Closed-set vocabulary for the cross-document session-FSM role
/// that a SCXML document declares via the top-level
/// `<sce:session-role kind="..."/>` extension.
///
/// v1 ships a single variant ([`AcceptSide`]) covering the
/// canonical session-FSM accept-side state machine (`docs/session-fsm.md`
/// §2.6 — `Accepting`, `Accepting.AwaitingInitSyn`,
/// `Accepting.SentInitAck`, etc.). Future variants (initiator-side,
/// broker-side, …) extend this enum in lockstep with their codegen-
/// side semantics; declaring any unknown `kind` value at parse time
/// fires [`crate::forge::error::ValidationError::ScxmlUnknownSessionRoleKind`]
/// with the current vocabulary list embedded in the message.
///
/// The orchestrator (`crate::resolve_listener_links`) joins by named
/// role only: a deploy.yaml link with `role: listener` pairs with the
/// machine's source SCXML iff that SCXML declares
/// `<sce:session-role kind="accept-side"/>`. Partial-claim cases
/// (either side declares the role but not the other) fire typed
/// cross-doc diagnostics.
///
/// `kind` values use the canonical session-FSM vocabulary
/// (`accept-side`), NOT the wire-side deploy vocabulary
/// (`listener`). The asymmetric pairing is hardcoded in the
/// orchestrator — each domain uses its native
/// term; the orchestrator knows the pairing table.
///
/// [`AcceptSide`]: SessionRoleKind::AcceptSide
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum SessionRoleKind {
    /// Implements the canonical session-FSM accept-side state machine
    /// (`docs/session-fsm.md` §2.6). Pairs 1:1 with a deploy.yaml link
    /// configured as `role: listener` + `trust_class: session_arming`.
    AcceptSide,
}

impl SessionRoleKind {
    /// Wire-canonical kind string used in `<sce:session-role kind="...">`
    /// XML and in diagnostic `actual` / `expected` payloads. Stable
    /// across Rust edition / `Debug`-impl changes.
    pub fn as_str(self) -> &'static str {
        match self {
            SessionRoleKind::AcceptSide => "accept-side",
        }
    }

    /// Parse a `kind` attribute value into a [`SessionRoleKind`]. Returns
    /// `None` for any value outside the v1 closed set; the parser uses
    /// this to materialize the
    /// [`crate::forge::error::ValidationError::ScxmlUnknownSessionRoleKind`]
    /// diagnostic with the v1 vocabulary list.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "accept-side" => Some(SessionRoleKind::AcceptSide),
            _ => None,
        }
    }

    /// Canonical sorted list of every variant's wire-string form, used
    /// by [`Self::parse`] failure paths to populate the diagnostic
    /// vocabulary list. Kept as a `'static` slice so the diagnostic's
    /// `expected` payload can borrow without allocation.
    pub fn all_wire_names() -> &'static [&'static str] {
        &["accept-side"]
    }
}

/// `<sce:on-sample>` SCXML extension (SCE Protocol-Synthesis RFC §synth-5-E). Wraps
/// the RFC's subscriber callback contract ("the subscriber callback
/// receives `&Sample<'_>`; the slot returns to the pool when the
/// callback returns") into a state-level declaration that the codegen
/// template lowers to a per-state callback registration on the link's
/// RX path. Valid only inside `<state>` and `<parallel>`. `link`
/// (forge link kind artifact name) + `event` (SCXML event name
/// dispatched on Sample arrival) are both required; `callback` is an
/// optional `rust:` prefix-typed reference into the user's symbol
/// space.
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct OnSampleNode {
    /// `link="X"` — forge link kind artifact name. Cross-reference
    /// resolution happens post-parse: the build pipeline looks each
    /// `link=` value up in the
    /// [`crate::forge::cross_doc_registry::SceCrossDocRegistry`]
    /// (see `validate_on_sample_links` in `parser.rs`).
    pub link: String,
    /// `event="X"` — SCXML event name raised when a Sample arrives.
    /// State-level `<transition event="X">` blocks dispatch normally
    /// per §scxml-5.10, with `_event.data` carrying the borrowed
    /// `&Sample<'_>` reference.
    pub event: String,
    /// `callback="rust:crate::path::fn"` — optional extern reference
    /// into the user's symbol space. When
    /// present, codegen emits `path(&sample)` at the dispatch site,
    /// forcing borrow-mode at the call boundary; rustc enforces the
    /// user's signature shape against the borrow contract. The
    /// language prefix today is `rust:` only; future axes (`c:`,
    /// `kotlin:`, …) reuse the same attribute via the same
    /// language-prefixed parsing. Absence (`None`) means codegen
    /// synthesizes a default dispatch shim — the bare
    /// `<sce:on-sample link/event>` shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback: Option<String>,
    /// 0-based document order within this state's `<sce:on-sample>`
    /// blocks. Lets diagnostics quote a stable per-state index even
    /// when the source file lacks reliable line numbers.
    pub document_order: u32,
}

/// §scxml-3.3: State element
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct State {
    pub id: String,
    /// The condition under which this state is present (ADR 0057 §7): its own
    /// `sce:requires` and those of the elements around it, in canonical form.
    /// `None` where it is present in every variant: in every variant, and in a
    /// document that carries no condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this state's element carries itself (ADR 0057 §7), its
    /// `sce:requires` in canonical form; `None` for one that writes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
    /// The `initial` value as the parser leaves it — which several passes
    /// rewrite: a multi-target initial elsewhere in the document can
    /// override it, and a value naming a `<history>` is replaced by that
    /// history's default target.
    ///
    /// ⚠ Not this state's initial transition. Read
    /// [`initial_targets`](Self::initial_targets) for that.
    pub initial: String,
    /// §scxml-3.3: the target set of this compound state's initial
    /// transition — one id per token of the `initial` attribute or of the
    /// `<initial>` element's transition, as written, or the first child
    /// state in document order when the document names none. A token
    /// naming a `<history>` stays that id. Empty for an atomic state, a
    /// `<final>` and a `<parallel>`, none of which has an initial
    /// transition.
    ///
    /// Captured where the element is parsed, before any pass rewrites
    /// [`initial`](Self::initial).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub initial_targets: Vec<String>,
    pub initial_children: Vec<String>,
    pub is_final: bool,
    pub is_parallel: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// §scxml-D-getChildStates: this state's `<state>`, `<parallel>` and
    /// `<final>` children, in document order — for a `<parallel>`, its
    /// regions. Empty for an atomic state and a `<final>`. Derived by the
    /// parser from [`parent`](Self::parent), so it cannot disagree with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<String>,
    pub transitions: Vec<Transition>,
    pub on_entry_blocks: Vec<Vec<Action>>,
    pub on_exit_blocks: Vec<Vec<Action>>,
    pub datamodel: Vec<Variable>,
    /// Every `<invoke>` on this state in document order, typed by kind
    /// ([`Invoke::Scxml`] / [`Invoke::Hybrid`] / [`Invoke::MeshRpc`]).
    /// Templates dispatch on `invoke.kind`; Rust consumers pattern-match.
    pub invokes: Vec<Invoke>,
    /// `<sce:on-sample>` declarations on this state, in document order.
    /// Empty for states without sample subscriptions. Multiple blocks
    /// (one per link) are allowed per state, with a
    /// uniqueness validator on the `link` attribute.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub on_sample_blocks: Vec<OnSampleNode>,
    /// `sce:takes` (docs/adr/0243, D5): the journals, a machine's or an observed
    /// stream's, whose entries a follower is handed while its configuration holds
    /// this state, each once, as written. Empty for a state that names none. A
    /// journal no state names is taken in every configuration.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub takes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub donedata: Option<DoneData>,
    pub document_order: u32,
    pub initial_transition_actions: Vec<Action>,
    pub initial_history_id: String,
    pub initial_history_default_target: String,
    /// SCE Protocol-Synthesis RFC §synth-5-O source traceability: post-preprocessor source
    /// position of the `<state>` / `<final>` / `<parallel>` element.
    /// Populated by [`crate::parser::SCXMLParser::parse_states`].
    /// Drives the per-state SCE-MAP marker that codegen templates
    /// emit above the on-entry / on-exit / transition-handler
    /// functions this state lowers to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// `sce:req` requirement IDs attached to this state. See
    /// [`Transition::req`] for the wire-format contract.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub req: Vec<RequirementId>,
    /// `sce:provenance` spec-document anchors attached to this state.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance: Vec<SpecProvenance>,
    /// `sce:unresolved` placeholder markers attached to this state.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<UnresolvedMarker>,
    /// `sce:unhandled` — the events this state deliberately does not
    /// handle, declared on the state the absence is true of.
    ///
    /// The declaration is what exempts a state from the
    /// NonExhaustiveEventHandling validator. It is deliberately not a
    /// property of the compound parent: the fact being asserted is
    /// "*this* state does not handle *this* event", so a sibling added
    /// later inherits no exemption and is judged on its own, and
    /// deleting the state deletes its exemptions with it.
    ///
    /// Both directions are checked, so the declaration cannot rot into
    /// prose: a state that declares an event it actually handles
    /// rejects via `scxml/contradictory-unhandled-declaration`, and one
    /// that declares an event which is not a gap under its parent
    /// rejects via `scxml/stale-unhandled-declaration`.
    ///
    /// Tokens are literal event names in declaration order. Wildcards
    /// are rejected at parse time — the gap set the declaration is
    /// checked against is always literal, and a second matching
    /// semantics here would let one attribute mean two things.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unhandled: Vec<String>,
}

impl SCXMLModel {
    /// Anchor a rejection on a node position this model recorded.
    ///
    /// The counterpart of [`Self::with_enclosing_anchor`] one step
    /// earlier: this decides *where* the record says it is, that one
    /// decides which specification governs there. Both live here
    /// because both need the model — this one for its
    /// [`AuthoredPositions`], that one for its anchor index — and
    /// splitting them across modules is what let the second be wired
    /// at a gate whose rejections had never been given a position for
    /// it to read.
    ///
    /// The recorded position indexes into the *expanded* document, so
    /// it is resolved through the model's own mapping first. Two
    /// things can come back:
    ///
    /// * Nothing to resolve (no preprocessor ran) — the row is already
    ///   an authored row of `diag_label`, and only the file half is
    ///   taken from there. The recorded [`SourceLocation`] cannot
    ///   supply it: it carries the artifact spelling (a basename, so
    ///   an SCE-MAP marker does not bake one checkout into the
    ///   generated tree) and a diagnostic must name the document the
    ///   way the caller named it (§2.2).
    /// * An authored origin — which after `<sce:use>` / `<xi:include>`
    ///   expansion is often a *different file* than the one parsed.
    ///   The record then names that file, because that is where the
    ///   consumer edits.
    ///
    /// `at` is `None` for a rejection whose subject is the document
    /// rather than a node; the record then carries a file and no row,
    /// which is what §2.2 allows and what §2.1.2 answers with an empty
    /// anchor list.
    pub fn locate<E>(
        &self,
        err: E,
        at: Option<&crate::forge::error::SourceLocation>,
        diag_label: &str,
    ) -> crate::forge::error::Located<E> {
        use crate::forge::error::Located;
        let (line, col) = match at {
            Some(loc) => (loc.line, loc.col),
            None => (None, None),
        };
        let positions = self.authored_positions.as_ref();
        let located = match positions.and_then(|p| p.resolve(line, col)) {
            Some((file, row, col)) => Located::new(err, file, Some(row), Some(col)),
            None => Located::new(err, diag_label, line, col),
        };
        match positions.and_then(|p| p.call_site_on(line)) {
            Some((file, row, col)) => located.expanded_from(file, row, col),
            None => located,
        }
    }

    /// Give a rejection the `spec_provenance` of the innermost
    /// anchored node enclosing its location, per
    /// `SCE_ERROR_CONTRACT.md` §2.1.2.
    ///
    /// This is what a stage holding the model calls, once, where its
    /// rejections leave it — see
    /// [`crate::anchor_index::AnchorIndex::enrich`] for why a boundary
    /// rather than each raise site.
    ///
    /// ⚠ It can only answer about a location the record carries, so a
    /// gate wiring this must first give its rejections one — see
    /// [`Self::locate`]. `lint_statechart` raised all seven of its
    /// codes with a file and no row until Item 8 Atomic 3, and this
    /// call at that boundary would have returned every one of them
    /// unchanged while looking wired.
    ///
    /// # The precondition this method exists to hold
    ///
    /// The index is in *expanded* coordinates, and a rejection on its
    /// way out is often not: [`Self::locate`] resolves through
    /// [`AuthoredPositions`] first, so after `<xi:include>` or
    /// `<sce:use>` expansion the record names an authored file and an
    /// authored row. Those rows are a different numbering from the
    /// index's, and the outer document keeps its own basename across
    /// the remap — so the document check in
    /// [`crate::anchor_index::AnchorIndex::enclosing`] would *pass*
    /// and the rows would be read against the wrong scale. That is the
    /// one failure mode worse than answering nothing: a confident
    /// wrong anchor sends a reviewer to a paragraph that does not
    /// govern the defect.
    ///
    /// So enrichment is refused unless the two spaces provably
    /// coincide — no preprocessor ran, or it ran and changed nothing.
    /// An expanded document therefore keeps the empty field, which
    /// still means exactly what §2.1.2 says it means. Widening this to
    /// expanded documents means giving the index authored coordinates,
    /// which is a separate change with its own question (containment
    /// can cross files once regions are mapped back), and it is not
    /// answered by loosening the check here.
    ///
    /// The check lives here rather than at the call site because a
    /// call site cannot be relied on to remember it: the two spaces
    /// are identical for every document without a preprocessor
    /// directive, which is nearly all of them and all of the obvious
    /// fixtures, so a forgotten check is invisible until it is wrong.
    pub fn with_enclosing_anchor<E>(
        &self,
        err: crate::forge::error::Located<E>,
    ) -> crate::forge::error::Located<E> {
        if !self.anchor_space_is_answerable() {
            return err;
        }
        self.anchor_index.enrich(err)
    }

    /// The anchors enclosing `at`, for a rejection that is **not** a
    /// [`crate::forge::error::Located`].
    ///
    /// [`Self::with_enclosing_anchor`] is the shape for the crate's
    /// usual error channel; this is the same question asked by a
    /// producer whose record is its own type. The ECMAScript frontend's
    /// `RefusedExpression` is the case that needed it: it carries a
    /// location and reaches the wire through its own `SingleDiagnostic`
    /// impl, never through `Located`, so the boundary call had no
    /// shape to take.
    ///
    /// ⚠ Both go through [`Self::anchor_space_is_answerable`] rather
    /// than each testing the precondition, because a second copy of
    /// that test is a second thing that can be forgotten — and a
    /// forgotten one is invisible on every document without a
    /// preprocessor directive, which is nearly all of them.
    pub fn enclosing_anchors(
        &self,
        at: &crate::forge::error::SourceLocation,
    ) -> &[crate::provenance::SpecProvenance] {
        if !self.anchor_space_is_answerable() {
            return &[];
        }
        self.anchor_index.enclosing(at)
    }

    /// Whether this model's recorded positions and its anchor index are
    /// in the same coordinate space.
    ///
    /// The index is built in *expanded* coordinates. A document that a
    /// preprocessor rewrote has authored coordinates too, and the two
    /// are different numberings of files that may not even be the same
    /// file — so a lookup across them would not fail, it would answer
    /// confidently about the wrong paragraph. Refusing is the correct
    /// answer, and the empty result still means exactly what
    /// `SCE_ERROR_CONTRACT.md` §2.1.2 says it means.
    fn anchor_space_is_answerable(&self) -> bool {
        match self.authored_positions.as_ref() {
            None => true,
            Some(positions) => positions.map.is_identity(),
        }
    }
}

/// What a model needs to translate its own recorded positions back
/// into the files an author wrote.
///
/// Held on the model rather than applied at parse time because the two
/// consumers of a position want different things and neither is wrong:
/// an SCE-MAP marker wants the artifact spelling (a basename, so a
/// generated tree does not bake in one machine's checkout), while a
/// diagnostic wants a path its reader can open, in the authored file —
/// which after expansion may not even be the document that was parsed.
/// Keeping the mapping lets each ask at the point of use.
#[derive(Debug, Clone, Default)]
pub struct AuthoredPositions {
    /// The label the expanded document was parsed under — what every
    /// rejection raised against it carries as `location.file`, and so what
    /// tells [`Self::authored`] which locations are its to move.
    pub document: String,
    /// The expanded document the recorded rows index into.
    pub expanded: String,
    /// Expanded byte range → authored origin.
    pub map: crate::position_map::PositionMap,
    /// The positions of the document this one's text was cut from, when it
    /// was: a child written in-line is parsed from its own text, whose map
    /// leads into the text of the document that holds it, and that text may
    /// itself be an expansion (an `<xi:include>`) or a child written in-line
    /// in turn. A position this map leads into the enclosing document's text
    /// is moved on through the enclosing map, so a resolution ends where the
    /// author wrote the position, however deep the child stands.
    pub enclosing: Option<Box<AuthoredPositions>>,
    /// Where, in [`Self::expanded`], the document's root element starts, for
    /// a document cut from another's text ([`Self::cut_at`]): the row and
    /// column a refusal of the whole document, which names no row of it,
    /// stands on, so it is placed where the document stands in the one that
    /// holds it ([`Self::authored`]). `None` for a document of its own, whose
    /// refusal names the file and no row (SCE_ERROR_CONTRACT.md §2.2).
    pub root: Option<(u32, u32)>,
}

impl AuthoredPositions {
    /// The positions of `expanded`, parsed under the label `document`.
    pub fn new(
        document: impl Into<String>,
        expanded: impl Into<String>,
        map: crate::position_map::PositionMap,
    ) -> Self {
        Self {
            document: document.into(),
            expanded: expanded.into(),
            map,
            enclosing: None,
            root: None,
        }
    }

    /// These positions, read as a document cut from another's text whose
    /// root element starts at `row`, `col` of [`Self::expanded`]
    /// ([`Self::root`]).
    #[must_use]
    pub fn cut_at(mut self, row: u32, col: u32) -> Self {
        self.root = Some((row, col));
        self
    }

    /// These positions, read as a document cut from the text `enclosing`
    /// describes: every resolution that leads into that text continues
    /// through it ([`Self::enclosing`]). `None` keeps them as they are, the
    /// positions of a document that stands in no other's text.
    #[must_use]
    pub fn within(mut self, enclosing: Option<AuthoredPositions>) -> Self {
        self.enclosing = enclosing.map(Box::new);
        self
    }

    /// Move a rejection raised against the expanded document back to where
    /// its author wrote it.
    ///
    /// Every validator and emitter reports in expanded coordinates, and this
    /// one function rewrites them on the way out — for a statechart at the
    /// parse boundary, for a forge document wherever its errors leave the
    /// build. Three places a record carries a position, all moved:
    ///
    /// * its own `location` — the row always, the column when it had one. A
    ///   row with no column is a row all the same: raised after parsing from
    ///   a line the model recorded, it names the same expanded text and is
    ///   exactly as wrong unmoved. This used to require both, so such a
    ///   refusal kept its expanded row under the authored file's name. A
    ///   location with no row, in a document cut from another's text, is the
    ///   document's root element ([`Self::root`]): what is said of the whole
    ///   of an in-line child is said where the child stands.
    /// * each `related` site — the other rows the same rejection names, once
    ///   left in expanded coordinates beside a moved `location`.
    /// * each schema-validation record, one per violation, which may land in
    ///   a spliced fragment and then names that fragment's file.
    ///
    /// Only positions in THIS document are moved. A record naming another
    /// file — an imported document, a sibling of a build set — was raised
    /// against that file's own text, and moving it through this map would
    /// place it in a document it does not describe.
    ///
    /// The call site that supplied substituted bytes on the row travels
    /// with the record, since a value assembled from a template parameter
    /// is repaired at the `<sce:use>`, not at the template row it is read
    /// from (`SCE_ERROR_CONTRACT.md` §2.3).
    pub fn authored(
        &self,
        mut err: crate::forge::error::Located<crate::forge::error::ForgeError>,
    ) -> crate::forge::error::Located<crate::forge::error::ForgeError> {
        use crate::forge::error::{ForgeError, XmlError};
        if self.map.is_identity() {
            return err;
        }

        if err.location.file == self.document {
            // A refusal of the whole of a document cut from another's text
            // stands on its root element, where the document stands in the
            // one that holds it.
            if let (None, Some((row, col))) = (err.location.line, self.root) {
                err.location.line = Some(row);
                err.location.col = Some(col);
            }
            let expanded_line = err.location.line;
            let had_col = err.location.col.is_some();
            if let Some((file, row, col)) = self.resolve(err.location.line, err.location.col) {
                err.location.file = file;
                err.location.line = Some(row);
                err.location.col = had_col.then_some(col);
            }
            if let Some((file, row, col)) = self.call_site_on(expanded_line) {
                err = err.expanded_from(file, row, col);
            }
        }

        for site in err.related_mut() {
            if site.location.file != self.document {
                continue;
            }
            let had_col = site.location.col.is_some();
            if let Some((file, row, col)) = self.resolve(site.location.line, site.location.col) {
                site.location.file = file;
                site.location.line = Some(row);
                site.location.col = had_col.then_some(col);
            }
        }

        if let ForgeError::Xml(XmlError::SchemaValidation(ref mut xsd)) = err.error {
            if xsd.source_label == self.document {
                for record in &mut xsd.diagnostics {
                    // A record already naming its own file was placed
                    // before this map saw it.
                    if record.file.is_some() {
                        continue;
                    }
                    let had_col = record.col.is_some();
                    if let Some((file, row, col)) = self.resolve(record.line, record.col) {
                        record.line = Some(row);
                        record.col = had_col.then_some(col);
                        if file != self.document {
                            record.file = Some(file);
                        }
                    }
                }
            }
        }

        err
    }

    /// Resolve an expanded (row, col) to the authored file and
    /// position. Returns `None` when the mapping is the identity, so
    /// callers keep whatever spelling they already had rather than
    /// swapping in an equivalent one.
    ///
    /// A position this map leads into the text of the document this one was
    /// cut from ([`Self::enclosing`]) is moved on through that document's
    /// positions, which keep it where they leave it when they are the
    /// identity.
    pub fn resolve(&self, line: Option<u32>, col: Option<u32>) -> Option<(String, u32, u32)> {
        let here = resolve_authored(&self.expanded, &self.map, line, col)?;
        match self.enclosing.as_deref() {
            Some(outer) if here.0 == outer.document => {
                Some(outer.resolve(Some(here.1), Some(here.2)).unwrap_or(here))
            }
            _ => Some(here),
        }
    }

    /// The file and the row the author wrote the element on whose start tag
    /// stands at `line`, `col` of [`Self::expanded`], for what names an
    /// element by where it is written and is wrong if it names another row.
    ///
    /// `None` where that cannot be said: a row and no column in a text
    /// something was spliced into, whose one row may hold text of two files,
    /// or a position no tag starts at, which was not recorded against this
    /// text. [`Self::resolve`] clamps both to a neighbouring position, which
    /// is what a diagnostic wants and this does not.
    pub fn written_at(&self, line: u32, col: Option<u32>) -> Option<(String, u32)> {
        if self.map.is_identity() {
            return Some((self.document.clone(), line));
        }
        let row = self
            .expanded
            .split('\n')
            .nth(usize::try_from(line.checked_sub(1)?).ok()?)?;
        let at = usize::try_from(col?.checked_sub(1)?).ok()?;
        if row.chars().nth(at) != Some('<') {
            return None;
        }
        self.resolve(Some(line), col)
            .map(|(file, row, _)| (file, row))
    }

    /// Where the author wrote `location`, a position recorded against
    /// [`Self::expanded`] that is not a refusal — a marker, a manifest cause
    /// — spelled as a diagnostic spells it: in the fragment it was spliced
    /// from, or in [`Self::document`], the label the caller named.
    ///
    /// Unlike [`Self::authored`] it does not ask whether the location's file
    /// is this document. A record built from the expanded text carries
    /// whatever label its reader gave it — often the basename — and matching
    /// on that label silently left such a record unmoved.
    pub fn authored_location(
        &self,
        location: &crate::forge::error::SourceLocation,
    ) -> crate::forge::error::SourceLocation {
        match self.resolve(location.line, location.col) {
            Some((file, line, col)) => crate::forge::error::SourceLocation {
                file,
                line: Some(line),
                col: location.col.map(|_| col),
            },
            None => crate::forge::error::SourceLocation {
                file: self.document.clone(),
                ..location.clone()
            },
        }
    }

    /// Where the author wrote `location`, spelled as an ARTIFACT spells a
    /// file — its basename (`SCE_ERROR_CONTRACT.md` §2.2).
    ///
    /// Moved only where an expansion spliced text: an identity mapping keeps
    /// the location byte for byte, so no artifact built from a document
    /// nothing expanded moves.
    pub fn artifact_location(
        &self,
        location: &crate::forge::error::SourceLocation,
    ) -> crate::forge::error::SourceLocation {
        match self.resolve(location.line, location.col) {
            Some((file, line, col)) => crate::forge::error::SourceLocation {
                file: crate::parser::artifact_label(&file),
                line: Some(line),
                col: location.col.map(|_| col),
            },
            None => location.clone(),
        }
    }

    /// The `<sce:use>` that supplied substituted bytes on the expanded
    /// row `line`, if any.
    ///
    /// A rejection whose value was assembled by parameter substitution
    /// cannot be repaired where it is read: the authored row holds the
    /// template's `target="tick_{$n}"`, and rewriting that rewrites
    /// every expansion of the template, not the one that failed. The
    /// call site is the coordinate that distinguishes them, so it
    /// travels with the record.
    ///
    /// Row granularity rather than the exact value span: the recorded
    /// position is an element's, and an element occupying one row is
    /// the case the substitution rule (`{$name}` inside an attribute
    /// value) produces. A multi-row element would widen this to its
    /// first row, which under-reports rather than mis-reports.
    ///
    /// A row of a document cut from another's text ([`Self::enclosing`])
    /// whose own map holds no call site is asked of the enclosing document,
    /// at the row it stands on there: a child written in-line inside a
    /// template's expansion was supplied by the `<sce:use>` that expanded it.
    pub fn call_site_on(&self, line: Option<u32>) -> Option<(String, u32, u32)> {
        if let Some(site) = call_site_on_row(&self.expanded, &self.map, line) {
            return Some(site);
        }
        let outer = self.enclosing.as_deref()?;
        let (file, row, _) = resolve_authored(&self.expanded, &self.map, line, None)?;
        if file != outer.document {
            return None;
        }
        outer.call_site_on(Some(row))
    }
}

/// Where a machine a document carries was written
/// ([`SCXMLModel::carried_origins`]): the document whose text holds it, the
/// `<invoke>`s inside that document that lead to it, and the positions that
/// take a row of the machine's own text to the row its author wrote.
///
/// The one mechanism that places what is said about a carried child: a
/// record raised against it under its label ([`Self::label`]) is moved
/// through its positions, which lead on through the text of every machine
/// above it and every expansion of the document (an `<xi:include>`, an
/// `<sce:use>`), to the file and row its author wrote ([`Self::place`]); its
/// generated files name the same place (`// From:`, [`Self::provenance`]),
/// and its sourcemap rows are read through the same positions. A standard
/// statechart is a document of its own, read from the library, and keeps its
/// library coordinates under its library name.
#[derive(Debug, Clone)]
pub struct CarriedOrigin {
    /// The provenance of the document whose text holds the machine: the
    /// document's recorded one, or a standard statechart's library name.
    /// Empty for a document with none.
    document: String,
    /// The ids of the `<invoke>`s from that document down to the machine,
    /// outermost first; empty for a machine whose document is that document.
    invoke_path: Vec<String>,
    /// The machine's positions, each leading on through the text of the
    /// machine that holds it; `None` for a document parsed with none.
    positions: Option<AuthoredPositions>,
}

impl CarriedOrigin {
    /// The origin of `document` itself: its recorded provenance and its own
    /// positions.
    pub fn of_document(document: &SCXMLModel) -> Self {
        Self {
            document: document.scxml_source_path.clone(),
            invoke_path: Vec::new(),
            positions: document.authored_positions.clone(),
        }
    }

    /// The origin of the child `invoke` carries, started by the machine this
    /// is the origin of; `None` for an invoke that carries no child. A child
    /// written in-line stands in that machine's text, one invoke further
    /// down; a standard statechart is a document of its own, read from the
    /// library under the name its parse carries.
    pub fn of_child(&self, invoke: &ScxmlInvokeInfo) -> Option<Self> {
        let child = invoke.inline_child.as_deref()?;
        Some(match invoke.inline_child_positions.as_ref() {
            Some(positions) => Self {
                document: self.document.clone(),
                invoke_path: self
                    .invoke_path
                    .iter()
                    .cloned()
                    .chain(std::iter::once(invoke.invoke_id.clone()))
                    .collect(),
                positions: Some(positions.clone().within(self.positions.clone())),
            },
            None => Self {
                document: child
                    .authored_positions
                    .as_ref()
                    .map(|positions| positions.document.clone())
                    .unwrap_or_default(),
                invoke_path: Vec::new(),
                positions: child.authored_positions.clone(),
            },
        })
    }

    /// The label the machine was parsed under, which every record raised
    /// against it names until it is placed ([`Self::place`]): for a machine
    /// written in-line, the document that holds its text as the caller named
    /// it and its invoke path (`crate::inline_child_label`); for a standard
    /// statechart, its library name. A machine parsed with no positions is
    /// named by its provenance.
    pub fn label(&self) -> String {
        self.positions
            .as_ref()
            .map_or_else(|| self.provenance(), |positions| positions.document.clone())
    }

    /// The machine's positions, each leading on through the text of the
    /// machine that holds it: what the model a run renders is given, so its
    /// markers and sourcemap rows are read through them.
    pub fn positions(&self) -> Option<&AuthoredPositions> {
        self.positions.as_ref()
    }

    /// The invoke path, spelled as [`SCXMLModel::inline_invoke_path`] holds
    /// it; `None` for a machine whose document is a file of its own.
    pub fn invoke_path(&self) -> Option<String> {
        (!self.invoke_path.is_empty()).then(|| {
            self.invoke_path
                .join(crate::inline_child::INLINE_INVOKE_PATH_SEPARATOR)
        })
    }

    /// The provenance the machine's generated files carry (`// From:`): the
    /// document's, and for a child written in-line, its invoke path after it
    /// (`crate::inline_child_provenance`).
    pub fn provenance(&self) -> String {
        match self.invoke_path() {
            Some(path) => crate::inline_child::inline_child_provenance(&self.document, &path),
            None => self.document.clone(),
        }
    }

    /// `refused`, raised against the machine under its label
    /// ([`Self::label`]), placed where its author wrote what it names: in the
    /// file of the document that holds the machine, on the row of what it
    /// names, through every machine above it and every expansion of that
    /// document ([`AuthoredPositions::authored`], the placement a child's
    /// parse refusal is given too). A refusal of the whole machine written
    /// in-line, which names no row of it (it holds no state, a top-level
    /// script cannot be loaded, the host's declaration does not serve it, a
    /// backend cannot render it), stands on its root element
    /// ([`AuthoredPositions::root`]), which is where the machine stands in
    /// that document. A record already placed, or naming another file, is
    /// left as it is.
    pub fn place(
        &self,
        refused: crate::forge::error::Located<crate::forge::error::ForgeError>,
    ) -> crate::forge::error::Located<crate::forge::error::ForgeError> {
        match self.positions.as_ref() {
            Some(positions) => positions.authored(refused),
            None => refused,
        }
    }
}

/// [`AuthoredPositions::resolve`] over borrowed parts — the one reading
/// both a model and the parse-time remap use, so an error raised while
/// parsing and one raised over the model are placed alike.
pub(crate) fn resolve_authored(
    expanded: &str,
    map: &crate::position_map::PositionMap,
    line: Option<u32>,
    col: Option<u32>,
) -> Option<(String, u32, u32)> {
    if map.is_identity() {
        return None;
    }
    let (line, col) = (line?, col.unwrap_or(1));
    let pos = map.lookup(map.offset_of(expanded, line, col));
    Some((pos.file.display().to_string(), pos.row, pos.col))
}

/// [`AuthoredPositions::call_site_on`] over borrowed parts, for the same
/// reason as [`resolve_authored`].
pub(crate) fn call_site_on_row(
    expanded: &str,
    map: &crate::position_map::PositionMap,
    line: Option<u32>,
) -> Option<(String, u32, u32)> {
    if map.is_identity() {
        return None;
    }
    let line = line?;
    let start = map.offset_of(expanded, line, 1);
    let end = map.offset_of(expanded, line + 1, 1);
    let end = if end <= start { expanded.len() } else { end };
    let pos = map.call_site_within(start, end)?;
    Some((pos.file.display().to_string(), pos.row, pos.col))
}

/// The data model a document declares, restricted to what SCE supports.
///
/// §scxml-3.2 lists the attribute's valid values as `"null"`,
/// `"ecmascript"`, `"xpath"` "or other platform-defined values", and its
/// default as platform-specific. Appendix B adds the obligation: a conformant
/// processor MUST support the null data model and MAY support the others.
///
/// This enum is the set SCE supports, not the set the spec names. `"xpath"`
/// is a legal value SCE does not implement, and a platform-defined value
/// other than [`Datamodel::SceStatic`] is one SCE does not define, so both
/// are rejected where the attribute is read rather than being
/// carried into the model — an unsupported data model that reaches code
/// generation is a document silently evaluated in a language nobody
/// declared, which is the defect this type exists to make unrepresentable.
/// The two rejections stay distinct because their repairs differ: one is
/// "SCE has not implemented this yet", the other is "no processor defines
/// this at all".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum Datamodel {
    /// §scxml-B-1. An absent or empty data model: `In()` is the whole
    /// boolean expression language, and there is no location expression
    /// language, no value expression language, and no scripting language.
    Null,

    /// §scxml-B-2. Declaring this obliges the processor to support the
    /// third edition of ECMAScript.
    ///
    /// The platform-specific default §scxml-3.2 leaves to implementations.
    /// SCE picks ECMAScript because a document that omits the attribute
    /// and then writes `cond="x > 1"` is asking for a value expression
    /// language, and the Null data model has none — defaulting to Null
    /// would reject the common case on a technicality. The choice is made
    /// here, once, so the two engines cannot answer it differently.
    #[default]
    EcmaScript,

    /// A platform-defined value (§scxml-3.2): SCE's statically typed data
    /// model. Every `<data>` declares its type with `sce:type`, and every
    /// expression is written in the Forge expression language, so the
    /// generated machine holds its variables as native fields and needs
    /// no script engine (docs/SCE_ACCEPTED_SUBSET.md §2.15).
    #[serde(rename = "sce-static")]
    SceStatic,
}

impl Datamodel {
    /// Every value SCE accepts, in the order a diagnostic lists them.
    pub const ALL: [Datamodel; 3] = [Datamodel::Null, Datamodel::EcmaScript, Datamodel::SceStatic];

    /// The attribute spelling, for diagnostics and the manifest.
    pub fn as_str(self) -> &'static str {
        match self {
            Datamodel::Null => "null",
            Datamodel::EcmaScript => "ecmascript",
            Datamodel::SceStatic => "sce-static",
        }
    }

    /// The value an attribute spelling names, if SCE accepts it.
    pub fn from_attr(spelling: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.as_str() == spelling)
    }
}

/// One transition as a backend renders it into the generated machine.
///
/// The record of [`crate::transition_records::TransitionRecord`] narrowed to
/// what a compiled table can hold without the generator interpreting anything:
/// the ids are the machine's own, and where a transition has no single id in a
/// name table the field is absent rather than a made-up one. `targets` and
/// `events` are the complete answer where `to` and `event` are not: the whole
/// target set and every descriptor, as the `transition-table` export states
/// them under the same `index`.
///
/// Defined here, beside the model the templates read it through, so the gate
/// that holds every attribute a template reads to a declared one sees these
/// names; it builds its list from this file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EmittedTransition {
    /// [`crate::transition_records::TransitionRecord::index`].
    pub index: usize,
    /// The owning state's id, which is always one of the machine's states.
    pub from: String,
    /// The first target, when it names one of the machine's states. Absent
    /// for a targetless transition, and for a first target that is a
    /// `<history>`, which is named in a target list and is not a state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The event name, when the transition names exactly one literal event
    /// the machine's event table holds. Absent for an eventless transition, a
    /// wildcard or prefix descriptor, and a transition naming several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// [`crate::transition_records::TransitionRecord::targets`] joined by
    /// single spaces, as the export's `to` column writes a target set: a state
    /// id holds no whitespace, so the join loses nothing. Empty for a
    /// targetless transition. A `<history>` id stays the id as written.
    pub targets: String,
    /// [`crate::transition_records::TransitionRecord::events`] joined by single
    /// spaces: the descriptors as written (`*`, a prefix such as `error.*`, a
    /// literal name), none resolved. Empty for an eventless transition.
    pub events: String,
    /// [`crate::transition_records::TransitionRecord::annotation`] joined by
    /// single spaces: the tokens hold no whitespace, so the join loses nothing.
    /// Empty when none.
    pub annotation: String,
}

/// The table a generated machine carries when its document declares it
/// ([`SCXMLModel::transition_table_declared`]): the transitions of the document
/// and the digest of the source set it was generated from.
///
/// It rides on the model so that every backend reads one table, and an unset one
/// leaves every generated file byte-identical to what it was. Built by
/// [`EmittedTransitionTable::of`], which lives with the list of transitions it
/// narrows (`crate::transition_records`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EmittedTransitionTable {
    /// The §synth-6.2.6 digest the generated files of the same invocation
    /// embed, as 64 lowercase hex characters.
    pub source_hash: String,
    pub transitions: Vec<EmittedTransition>,
}

/// A statechart as a pure function of (leaf state, event), for a document
/// that declares it ([`SCXMLModel::transition_function_declared`]): every
/// state the machine can be in, every event it names, and where each event
/// takes each state.
///
/// The whole table is computed once, at build time, by
/// [`TransitionFunction::of`], which lives with the rule that computes it
/// (`crate::transition_function`). Every backend renders this value and
/// nothing else, so a generated function cannot disagree with the table, and
/// two backends cannot disagree with each other. A program that reads the
/// function as data gets the same value from
/// `transition_function_from_string`.
///
/// A fact of the document alone. The digest a generated file carries beside
/// it belongs to the run that wrote the file, so it is
/// [`EmittedTransitionFunction`]'s.
///
/// The fields are read by programs outside SCE, so a field is added rather
/// than changed (`#[non_exhaustive]` keeps an addition from breaking them);
/// `docs/SCE_TRANSITION_FUNCTION.md` states the policy.
///
/// Defined here, beside the model the templates read it through, for the
/// reason [`EmittedTransitionTable`] is: the gate that holds every attribute a
/// template reads to a declared one builds its list from this file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct TransitionFunction {
    /// The states the machine can be in, in document order: every atomic
    /// `<state>` and every top-level `<final>`. A compound state is never the
    /// current state, so it is not one of these.
    pub states: Vec<TransitionFunctionState>,
    /// Every event the document names literally, in the order the
    /// transitions first name them (states in document order, each state's
    /// transitions by position). A descriptor such as `error.*` or `*` names
    /// no event: it matches the ones listed here.
    pub events: Vec<String>,
    /// The state the machine starts in: the default entry of the document.
    pub initial: String,
    /// Whether every event takes every state somewhere, so that no pair is
    /// refused. A backend that writes the table as one match needs to know
    /// whether a refusing arm is reachable.
    pub every_pair_taken: bool,
}

/// A [`TransitionFunction`] as the generated files of one run carry it: the
/// function, and the §synth-6.2.6 digest of the source set the run read.
///
/// The digest is the run's, not the document's: a program that reads the
/// function as data from the library runs no generation and has none. So it
/// is added here, where a run that knows it builds the value
/// (`bind_run_digest`). Flattened, so a template reads
/// `tf.source_hash` and `tf.states` from the one value it is handed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EmittedTransitionFunction {
    /// The §synth-6.2.6 digest the generated files of the same invocation
    /// embed, as 64 lowercase hex characters.
    pub source_hash: String,
    /// The function the files render.
    #[serde(flatten)]
    pub function: TransitionFunction,
}

/// One state of a [`TransitionFunction`].
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct TransitionFunctionState {
    /// The state's id, as written.
    pub id: String,
    /// A top-level `<final>`: reaching it ends the machine, and it takes no
    /// event.
    pub is_final: bool,
    /// The ids of every state active while this one is the current state,
    /// outermost first and this one last.
    pub configuration: Vec<String>,
    /// Where each event takes this state: one cell per member of
    /// [`TransitionFunction::events`], in that order.
    pub next: Vec<TransitionFunctionCell>,
}

/// One (state, event) pair of a [`TransitionFunction`].
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[non_exhaustive]
pub struct TransitionFunctionCell {
    /// The event, as [`TransitionFunction::events`] spells it.
    pub event: String,
    /// The state the event leaves the machine in, which is the state it was
    /// in when the transition taken has no target. `None` when no transition
    /// takes the event, which the machine then discards.
    pub to: Option<String>,
}

/// Where the nodes of a variant stand in the document it was derived from
/// (ADR 0057 §2): for each, its position among its siblings of its kind in the
/// document as written. A variant keeps the document's order, so the positions
/// of one list rise; where a variant leaves out a sibling, they skip it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentPositions {
    /// For each state by id, the position of each of its transitions among
    /// the `<transition>` children of the state's element.
    pub transitions: BTreeMap<String, Vec<usize>>,
    /// For each state by id, each `<onentry>` block's position and its actions'.
    pub on_entry: BTreeMap<String, Vec<BlockPositions>>,
    /// For each state by id, each `<onexit>` block's position and its actions'.
    pub on_exit: BTreeMap<String, Vec<BlockPositions>>,
}

/// The document position of one `<onentry>` or `<onexit>` block of a variant,
/// among its state's blocks of that kind, and of each of its actions, among the
/// block's actions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockPositions {
    pub block: usize,
    pub actions: Vec<usize>,
}

/// The places of a machine its deployment lets grow (docs/adr/0086, section
/// 16.12, item 2): what each holds is allocated as it is filled, up to its bound,
/// and every other place holds what it holds in the machine itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrownPlaces {
    /// The variables, by the `id` of their `<data>`: those a deployment's
    /// `variables.<id>.storage` names `grown`.
    pub variables: BTreeSet<String>,
    /// The events whose payload grows, by the name of the event: those a
    /// deployment's `events.<event>.storage` names `grown`.
    pub events: BTreeSet<String>,
    /// Each place whose storage the deployment names, whichever it names: what a
    /// backend that reads none refuses by the key, so that no deployment believes a
    /// choice nothing follows.
    pub named: Vec<NamedPlace>,
}

/// A place of a machine whose storage its deployment names ([`GrownPlaces::named`]),
/// written as the key that names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedPlace {
    /// A variable, by the `id` of its `<data>`.
    Variable(String),
    /// The payload of an event, by the event's name.
    Event(String),
}

impl std::fmt::Display for NamedPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Variable(id) => write!(f, "variables.{id}.storage"),
            Self::Event(event) => write!(f, "events.{event}.storage"),
        }
    }
}

impl GrownPlaces {
    /// Whether no place of the machine grows.
    pub fn is_empty(&self) -> bool {
        self.variables.is_empty() && self.events.is_empty()
    }
}

/// W3C SCXML: Complete state machine model
#[derive(Debug, Clone, Serialize, Default)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SCXMLModel {
    pub name: String,
    /// The `name` attribute from `<scxml name="...">`. Distinct from
    /// `name` (which is the file stem). Used by server-side codegen to
    /// derive the self-target for injected response sends (e.g., the
    /// motor SCXML declares `name="motor"` and `#motor` is the
    /// conventional self-target for server response routing).
    /// Empty if the SCXML element has no name attribute.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scxml_name: String,
    /// `<sce:import>` declarations on the statechart's `<scxml>` root.
    /// Each entry names a cross-doc dependency by `kind`, `src`, and
    /// `alias` so per-doc validators can compute per-statechart import
    /// visibility (rather than the legacy single global registry that
    /// merged every kind document in the build into one shared map).
    /// Today's primary consumer: per-machine EventSchema visibility
    /// for mesh cross-machine validation and receive/send-side
    /// schema selection on the per-statechart check passes. Empty for
    /// statecharts that declare no `<sce:import>` children — the
    /// schemaless-fallback path stays a no-op walk.
    ///
    /// Serialized into the manifest so downstream tooling (mesh
    /// codegen, AST export) can read the import graph without
    /// re-parsing the SCXML.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forge_imports: Vec<crate::forge::model::ForgeImport>,
    /// The document as a product line (ADR 0057): the feature model it is
    /// written against and the conditions on its elements. `None` for a
    /// document that imports no feature model. The model is the variant with
    /// every feature on, which holds every element. Not serialized: the
    /// conditions reach a template, the AST and the sourcemap through the
    /// fields each of those surfaces declares for them.
    #[serde(skip)]
    pub product_line: Option<crate::product_line::ProductLine>,
    /// The configuration this model is the variant of (ADR 0057 §7): the
    /// features a selection turns on, sorted, when the document was read for
    /// one (`--features`, or each variant a backend that keeps the variability
    /// derives). `None` for any other parse. A saved state of the machine
    /// records it, and a restore into a machine of another configuration is
    /// refused. Not serialized, as [`Self::product_line`] is not.
    #[serde(skip)]
    pub configuration: Option<Vec<String>>,
    /// Where this variant's transitions, `<onentry>` and `<onexit>` blocks and
    /// their actions stand in the document as written (ADR 0057 §2): a node
    /// is named by its position in the document in every variant, so a symbol
    /// of a variant's sourcemap and of its markers is the document's symbol of
    /// the same node. `None` for a parse of the document itself, whose
    /// positions are its own. Not serialized: it is how a variant names its
    /// nodes, not part of any.
    #[serde(skip)]
    pub document_positions: Option<DocumentPositions>,
    /// `<sce:kind-basis>` on the root — why the document is a statechart
    /// ([`crate::forge::kind_basis`]). `None` when it states none. Moved
    /// to [`crate::forge::model::ParsedForge::kind_basis`] on the AST
    /// export, where every kind carries it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind_basis: Option<crate::forge::kind_basis::KindBasis>,
    /// The test profile's declarations when the document is a
    /// `sce:kind="test-component"` (docs/SCE_TEST_PROFILE.md §11.5): its
    /// ports, timers and module parameters, the statements the profile adds
    /// and the PTCs it invokes. `None` for every other statechart, which
    /// reads none of the profile's attributes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_component: Option<crate::test_component::TestComponentProfile>,
    /// For each `test-template` a receive branch of a test component matches
    /// with, the alias the component imports the template's record under
    /// (docs/SCE_TEST_PROFILE.md §11.5): the message such a branch takes is an
    /// event of that record's name, read through that record
    /// ([`Self::received_events`]). Read where the document is parsed
    /// ([`crate::test_component::rules::read_imports`]); empty for every other
    /// statechart and without sibling files, and not serialized.
    #[serde(skip)]
    pub received_records: std::collections::BTreeMap<String, String>,
    /// For each `test-template` a test component imports, by its alias, the
    /// unit a machine generated from the component names it by and the event
    /// its record's messages travel under (docs/SCE_TEST_PROFILE.md §11.5,
    /// §12.3), which the lowering for generation reads
    /// ([`crate::test_component::snapshot::lower`]). Read where
    /// [`Self::received_records`] is; empty for every other statechart and
    /// without sibling files, and not serialized.
    #[serde(skip)]
    pub test_templates: std::collections::BTreeMap<String, crate::test_component::TestTemplateUnit>,
    /// EventSchema MCU native lowering —
    /// the statechart's `<sce:import kind="event-schema">` declarations
    /// resolved to their `EventSchemaModel`, keyed by SCXML event name
    /// (e.g. `"job.completed"`). Populated by [`crate::parser`] during
    /// the file-based parse (when a `base_dir` is available to follow
    /// each import's `src=` to the sibling schema document), *before*
    /// [`crate::script_engine_analyzer`] runs — so the engine-need
    /// analysis sees a transition guard's typed `_event.data.<field>`
    /// surface and can lower it natively instead of routing through the
    /// runtime script engine (which no_std MCU targets lack).
    ///
    /// Empty for statecharts that import no EventSchema, and for the
    /// in-memory `parse_string` path (WASM), which has no sibling files
    /// to resolve — those keep the dynamic `_event.data` String
    /// baseline. Purely an in-memory analysis/codegen aid recomputable
    /// from [`Self::forge_imports`] + the sibling documents, so it is not
    /// serialized into the manifest.
    ///
    /// Each schema is held whole, every field in the one value type
    /// (docs/adr/0086, section 6): a list, a record or an optional over either
    /// included. A reader that holds one entry per field takes
    /// [`Self::entry_event_schemas`].
    #[serde(skip)]
    pub imported_event_schemas:
        std::collections::BTreeMap<String, crate::forge::model::EventSchemaModel>,
    /// The same imported event-schemas keyed by import alias — what a
    /// `record:<alias>` variable of a `sce-static` document names (SCE
    /// Accepted Subset §2.15). Resolved with [`Self::imported_event_schemas`]
    /// and, like it, held whole, empty without sibling files and not
    /// serialized. A reader that holds one entry per field takes
    /// [`Self::entry_records`].
    #[serde(skip)]
    pub imported_records: std::collections::BTreeMap<String, crate::forge::model::EventSchemaModel>,
    /// Each record and enum the document's imports name, by alias, every
    /// record with the scope its own document names types in, at every depth:
    /// what a place of a composed value is typed through
    /// ([`crate::forge::value_path::statechart_scope`], docs/adr/0086 section
    /// 6.2), since a record's fields name records by the aliases of the
    /// document that declares it. Read where the document is parsed; empty
    /// without sibling files and not serialized.
    #[serde(skip)]
    pub imported_type_scope: crate::forge::value_type::TypeScope,
    /// The marks (`sce:sensitivity`, docs/adr/0109, D14) of every record
    /// [`Self::imported_type_scope`] reaches, by the record's identity: what a
    /// `<log>` of a value read from a marked field writes the marker of, and
    /// what refuses a statechart that cannot follow a mark
    /// ([`crate::forge::sensitivity`]). Read with the scope, in the same walk;
    /// empty without sibling files and not serialized.
    #[serde(skip)]
    pub imported_marks: crate::forge::sensitivity::Marks,
    /// The table of the answer schemas this machine's invokes of
    /// `sce-host-model-generate` name with `sce:answer` (docs/adr/0087, section
    /// 4.1, item 2): each schema's id, its JSON Schema and its GBNF grammar,
    /// once each, in the order the document first names them. Written where the
    /// document is parsed ([`crate::forge::model_answer::resolve`]), the one
    /// place a GBNF grammar is written into a machine; empty without sibling
    /// files and not serialized, since a backend declares it from the render
    /// context.
    #[serde(skip)]
    pub answer_schemas: Vec<crate::forge::payload_schema::PayloadSchema>,
    /// The enums a `sce-static` document imports, keyed by import alias — what
    /// an `enum:<alias>` variable names and an `<alias>.<variant>` expression
    /// refers to (SCE Accepted Subset §2.15). Resolved where the document is
    /// parsed; empty without sibling files and not serialized.
    #[serde(skip)]
    pub imported_enums: std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
    /// The text templates a `sce-static` document imports, keyed by import
    /// alias — what a `<sce:render template>` names (docs/adr/0087, section
    /// 3.1, item 6), each with the enums its holes hold and its `MAX_LEN`.
    /// Resolved where the document is parsed
    /// ([`crate::forge::text_template::resolve`]); empty without sibling files
    /// and not serialized.
    #[serde(skip)]
    pub imported_text_templates:
        std::collections::BTreeMap<String, crate::forge::text_template::ImportedTextTemplate>,
    /// The text codecs (`sce:encoding="grammar"`) the document's
    /// `<sce:lift codec>`s read a text by, by alias, each with the plan of its
    /// grammar and the scope its document names its types in (docs/adr/0163,
    /// D12). Resolved where the document is parsed
    /// ([`crate::forge::text_lift::resolve`]); empty without sibling files and
    /// not serialized.
    #[serde(skip)]
    pub imported_text_codecs:
        std::collections::BTreeMap<String, crate::forge::text_lift::ImportedTextCodec>,
    /// The enums a field of an imported schema holds that the document does not
    /// import itself, each under the name the document holds it by, which its
    /// text cannot write (docs/adr/0054). A schema's enum field names the enum
    /// document its own import resolves to; where the reading document imports
    /// that document too, the field is renamed to the alias of that import, and
    /// where it does not, to a name made from the enum document's own, kept
    /// here. Resolved where the document is parsed
    /// ([`crate::forge::event_schema_check::name_schema_enums`]); empty without
    /// sibling files and not serialized.
    #[serde(skip)]
    pub schema_enums: std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
    /// The records a schema the document imports holds, at any depth, whose
    /// documents the document does not import itself, each under the name the
    /// document holds it by, which its text cannot write (docs/adr/0086, section
    /// 1.8, amended 2026-12-03). A type is resolved in the scope of the document
    /// that declares it, so a value of such a record reaches the machine whole
    /// through the schema that names it; the document imports a record only to
    /// write its name. Resolved where the document is parsed
    /// ([`crate::forge::event_schema_check::name_schema_records`]); empty without
    /// sibling files and not serialized.
    #[serde(skip)]
    pub schema_records:
        std::collections::BTreeMap<String, crate::forge::event_schema_check::ReachedRecord>,
    /// The enum documents the document holds values of — its own enum imports
    /// by alias, and each imported schema's enum fields by the document the
    /// schema names — each by the document it is, as a saved state and the
    /// Mesh check name an enum (docs/adr/0044). Resolved where the document is
    /// parsed; empty without sibling files and not serialized.
    #[serde(skip)]
    pub enum_documents: crate::forge::schema_revision::EnumDocuments,
    /// Every event schema and union the document's imports reach, at any depth,
    /// each as the document that declares it declares it, by that document's
    /// identity: each schema whole with the enums its fields hold, and each
    /// union's tag enum. What the Mesh check reads a record or a union a field
    /// of an imported schema holds by, in the scope of the schema's own document
    /// ([`Self::imported_type_scope`]), whatever this document imports
    /// (docs/adr/0086, section 10.3). The record counterpart of
    /// [`Self::enum_documents`], read in the walk that reads the scope; empty
    /// without sibling files and not serialized.
    #[serde(skip)]
    pub record_documents: crate::forge::schema_revision::RecordDocuments,
    /// The callees a `sce-static` document imports — its algorithms, and its
    /// transforms, conditions, lookups, interpolations and validators
    /// (docs/adr/0048) — each with the signature its import resolved to: what an
    /// expression calls as `Alias(args)` (SCE Accepted Subset §2.15). Resolved
    /// from sibling files where the document is parsed
    /// ([`crate::forge::static_imports`]); empty without them, and not serialized.
    #[serde(skip)]
    pub imported_callees: Vec<crate::forge::type_ctx::StaticCallee>,
    /// The seams a `sce-static` statechart imports, by alias, each read and
    /// checked where the document is parsed (docs/adr/0170, the amendment of
    /// order step 6; [`crate::forge::seam_call::resolve`]). Empty without sibling
    /// files, and not serialized.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub imported_seams: std::collections::BTreeMap<String, crate::forge::seam_call::ImportedSeam>,
    /// The document's initial state, as the parser leaves it: resolved to
    /// a leaf, and for a multi-token value collapsed to its first token.
    ///
    /// ⚠ Not the document's initial transition. Read
    /// [`initial_targets`](Self::initial_targets) for that.
    pub initial: String,
    /// The root's `initial` attribute as written and where, for the reason
    /// [`Transition::cond_spelling`] gives: a refusal of a state it names
    /// stands on the column the value is written at, not where `<scxml>`
    /// begins. `None` when the root writes no `initial`. Not part of the IR.
    #[serde(skip)]
    pub initial_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// §scxml-3.2: the target set of the document's initial transition —
    /// one id per token of `<scxml initial>`, as written, or the first
    /// child state in document order when the attribute is absent. What
    /// the Appendix D entry procedures enter from the `<scxml>` element.
    ///
    /// Captured before any pass rewrites [`initial`](Self::initial), so it
    /// cannot disagree with the document it came from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub initial_targets: Vec<String>,
    pub initial_leaf: String,
    pub binding: String,
    /// The data model this document declares (§scxml-3.2 `datamodel`).
    ///
    /// Typed rather than the raw attribute string so a value SCE cannot
    /// honor has no representation that reaches code generation. See
    /// [`Datamodel`] for what the vocabulary is and why it has exactly
    /// these two members.
    pub datamodel: Datamodel,

    /// SCE Protocol-Synthesis RFC §synth-5-J-2 + §synth-5-L: per-document event-queue
    /// capacity declared via
    /// `<scxml sce:capacity="N">` on the root element. Drives the
    /// generated `EVENT_QUEUE_CAPACITY` bound that the heapless
    /// event-queue uses in `--no-std` emission. Unit: events (not
    /// bytes).
    ///
    /// Resolution rule: per-instance attribute
    /// wins; fallback to deploy.yaml
    /// `machines.<m>.scheduler.default_event_queue_capacity` when
    /// the attribute is absent. Both being absent is permitted
    /// (the emitted machine falls back to the runtime's default
    /// queue bound).
    ///
    /// Schema invariant enforced by the parser: present-but-malformed
    /// (non-numeric, zero, or u32-overflow) surfaces
    /// `validation/attribute-rule-violated` — no silent coercion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_queue_capacity: Option<u32>,

    /// Whether [`Self::event_queue_capacity`] is the deployment's
    /// `machines.<m>.scheduler.default_event_queue_capacity`, the document
    /// declaring no `sce:capacity`, so a text that names the capacity says
    /// whose it is. Set by `crate::populate_event_queue_capacity_from_deploy`,
    /// never by parsing, and `false` with no deployment. Not serialized, as
    /// [`Self::principal_proved`] is not.
    #[serde(skip)]
    pub event_queue_capacity_deployed: bool,

    /// `<scxml sce:scheduler-capacity="N">`: the most delayed events the
    /// machine's delayed-send queue holds at once, declared by the document for
    /// a bare-metal build of a document whose capacity the generator proves no
    /// bound for (docs/adr/0132). A proven capacity is used in its place, so the
    /// declaration is read only where the proof cannot bound the delayed sends.
    /// Unit: delayed events.
    ///
    /// Schema invariant enforced by the parser: present-but-malformed
    /// (non-numeric, zero, or u32-overflow) surfaces
    /// `validation/attribute-rule-violated`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheduler_capacity: Option<u32>,

    /// `<sce:budget ticks="N"/>`, a child of `<scxml>`: the most ticks one
    /// macrostep of the machine may cost (docs/adr/0169, D2 item 5), a number
    /// or a term of named limits, in place of the default of a macrostep, 2^26.
    /// `None` where the document declares none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<crate::forge::budget::DeclaredBudget>,

    /// `<sce:exempt obligation reason>`, each a child of `<scxml>`: the
    /// obligations of the machine its document waives, each with its reason,
    /// in document order (docs/adr/0169, D4). A `cost` exemption waives the
    /// budget a macrostep is held to, the one its root declares or the default
    /// of a macrostep, where its cost passes it, and is refused where it does
    /// not; a deployment's budget of a reaction is the deployment's and holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exemptions: Vec<crate::forge::exemption::Exemption>,

    /// The budget of a reaction the deployment this model is generated for
    /// declares (`reaction_budget_ticks`), which a macrostep of the machine
    /// must hold beside its own (docs/adr/0169, D2 item 5). Set by
    /// `crate::apply_deploy_model_mutations`, never by parsing, and `None`
    /// with no deployment or none declared. Not serialized, as
    /// [`Self::platform_class`] is not.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub reaction_budget: Option<u64>,

    /// `<scxml sce:interface="closed">`: every event this statechart takes
    /// from outside or sends outside is one an imported event-schema
    /// declares (SCE Accepted Subset §2.16, `crate::scxml_interface`).
    /// Absent, the interface is open — the W3C default, and the dynamic
    /// `_event.data` baseline for events no schema names.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interface_closed: bool,

    /// `<scxml sce:principal="Person">`: the alias of the imported event schema the
    /// document reads the person an instance acts for as, `_x.principal` and
    /// `_x.quoted` (docs/adr/0116, D3). Absent, the document reads no person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal: Option<String>,

    /// The deployment this machine is generated under proves to it the person an
    /// instance of an open machine acts for (docs/adr/0116, D10: under the `key`
    /// authenticator, with `sign:` and `verify:`, receiving durably;
    /// `crate::mesh::principal::proves_person`). Its events and runs then hold the
    /// person they are said for, so that who did what is recorded by the platform
    /// (D7) whether or not the document reads a person; what the document reads stays
    /// [`Self::principal`]'s (D3). Set by `crate::apply_deploy_model_mutations`, never
    /// by parsing, and `false` with no deployment. Not serialized: a fact of the
    /// deployment, not of the document the AST export describes.
    #[serde(skip)]
    pub principal_proved: bool,

    /// docs/adr/0243, D5: the event of each entry of each journal the machine
    /// follows (`follows:`), a machine's or an observed stream's, by the
    /// journal, as the deployment that places the machine says them
    /// (`crate::mesh::topology::followed_journal_entries`): which events a
    /// state that takes a journal (`State::takes`) holds from the machine
    /// while no such state is active. Set where a model of the machine is read
    /// under its deployment (`sce_gen_formal::formal::document_model::read_document`)
    /// where a state takes a journal, never by parsing, and `None` with no
    /// deployment. Not serialized, as [`Self::principal_proved`] is not.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub followed_journals: Option<BTreeMap<String, BTreeSet<String>>>,

    /// docs/adr/0086, section 16.3: the `platform.class` of the machine this
    /// model is generated for, which chooses where it keeps every collection it
    /// holds: `Inline` on an `mcu` machine and on one generated with no
    /// deployment, `Heap` on an `ap` machine. Set by
    /// `crate::apply_deploy_model_mutations`, never by parsing, and `None`
    /// with no deployment. Not serialized, as [`Self::principal_proved`] is not.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub platform_class: Option<crate::platform_class::PlatformClass>,

    /// The key the deployment this model is generated for places the machine
    /// under (`DeployConfig::machine_key_for`), which a refusal that asks for a
    /// key of its entry names it by. Set beside [`Self::platform_class`], and
    /// `None` with no deployment.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub deployed_as: Option<String>,

    /// docs/adr/0086, section 16.11: the `platform.stack_budget` of the
    /// machine this model is generated for, in bytes: the stack the threads
    /// that run it are given, which no value a Rust machine holds whole in a
    /// frame may pass, nor what a C++ machine holds on one stack at once
    /// (section 16.12). Set beside [`Self::platform_class`], and `None` where
    /// the deployment states none or there is no deployment, where the budget
    /// is [`crate::forge::inline_size::DEFAULT_STACK_BUDGET`], and
    /// [`crate::forge::stack_sum::DEFAULT_STACK_BUDGET`] for C++.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub stack_budget: Option<u64>,

    /// docs/adr/0086, section 16.12, item 4: whether this model is generated as a
    /// child its parent starts in its own process (`generate --as-child`, a child
    /// a document carries), which runs on its parent's stack. What its parent holds
    /// at once counts what it holds, so no stack is asked of it alone. Set by the
    /// run that generates it, never by parsing. Not serialized, as
    /// [`Self::principal_proved`] is not.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub runs_on_its_parents_stack: bool,

    /// docs/adr/0086, section 16.12: the variables and the event payloads the
    /// deployment that places this machine lets grow, which a C++ machine holds
    /// in storage that is allocated as they are filled and not in the machine
    /// itself. Set beside [`Self::platform_class`], never by parsing, and empty
    /// with no deployment. Not serialized, as [`Self::principal_proved`] is not.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub grown: GrownPlaces,

    /// docs/adr/0249, D1: whether the deployment keeps the tables of the
    /// machine this model is generated for by their rows
    /// (`sessions.tables: rows`), so that the machine holds each table in the
    /// storage that records what moved in it and saves it apart from the rest
    /// of its state. Set beside
    /// [`Self::platform_class`], and `false` with no deployment.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub tables_by_rows: bool,

    /// docs/adr/0194, D7: the views of this model the deployment lets clients
    /// read by pages (`readable:`), each with the request its host answers and
    /// the records of the request and of the page, so that the machine is
    /// generated to answer one. Set beside [`Self::platform_class`], and empty
    /// with no deployment.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub readable: Vec<crate::forge::view::readable::ReadableView>,

    /// `<scxml sce:transition-table="emit">`: the generated machine carries
    /// its own transitions as constant data (`docs/SCE_TRANSITION_TABLE.md`,
    /// [`EmittedTransitionTable`]). A fact of the document and not of the
    /// build, so the request is inside the source set the machine's
    /// `source-hash` covers. Absent, nothing is emitted, and the generated
    /// files are byte-identical to what they were before the declaration
    /// existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transition_table_declared: bool,

    /// `<scxml sce:transition-function="emit">`: the document is also
    /// generated as a pure function of (leaf state, event), in a file beside
    /// the machine that depends on no SCE runtime
    /// (`docs/SCE_TRANSITION_FUNCTION.md`, `TransitionFunction`). The
    /// declaration holds the document to the subset such a function can
    /// represent (SCE Accepted Subset §2.21). A fact of the document and not
    /// of the build, so it is inside the source set the machine's
    /// `source-hash` covers. Absent, nothing is emitted and nothing is
    /// refused, and the generated files are byte-identical to what they were
    /// before the declaration existed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub transition_function_declared: bool,

    pub states: BTreeMap<String, State>,
    pub events: BTreeSet<String>,
    /// Derived external-ingress event set: the event descriptors that
    /// appear as `<transition event="...">` triggers, with engine-
    /// reserved families excluded (`error.*`, `done.invoke*`,
    /// `done.state*`, the wildcard sentinels `*`/`.*`/`_*`, and the
    /// eventless empty token).
    ///
    /// This is the contract a transport switchboard (e.g. a pub/sub
    /// key -> domain-event router) validates its injection targets
    /// against: an event raised via `Engine::raise_external_by_name`
    /// is accepted by this machine iff it matches a member per W3C
    /// SCXML 3.12.1 event-descriptor matching. Distinct from the
    /// kitchen-sink `events` set above, which also carries egress
    /// (`<send>`/`<raise>`) and engine-synthesized events. The
    /// reserved-family filter is SCE-owned (mirrors
    /// `crate::analyzer::add_system_events`) so downstream tooling
    /// validates against one published set instead of re-deriving the
    /// platform-event taxonomy. Populated in
    /// `crate::analyzer::compute_external_ingress_events`.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub external_ingress_events: BTreeSet<String>,
    /// Derived per-event typed-inject seam set: the event descriptors for
    /// which a `<Machine>Inject::raise_<event>(payload)` method is
    /// generated — i.e. events whose transition guard lowers to a native
    /// typed `_event.data.<field>` comparison (no script engine; the
    /// no_std MCU value path). A *subset* of
    /// [`Self::external_ingress_events`]: every member is an
    /// external-ingress event, but ingress events whose guards stay on the
    /// dynamic `_event.data` baseline are absent — an enum-typed schema
    /// field, a mixed datamodel/`In()`/function cond, or an event whose
    /// payload is read only by an `<assign>`/action rather than a
    /// transition guard.
    ///
    /// This is the contract a transport switchboard keys off to decide,
    /// per value binding, whether an event has a typed value path (call
    /// the generated `raise_<event>` inject seam) or only the schemaless
    /// signal path (`Engine::raise_external_by_name`) — so the switchboard
    /// never re-derives the native-lowering eligibility rule. Deliberately
    /// language-neutral: the Rust codegen identifiers
    /// (`raise_<event>` / `<Machine><Variant>Payload` / `<Machine>Inject`)
    /// are resolved from the published `to_snake_case` / `to_event_variant`
    /// filters, NOT carried in this IR, so backend naming never leaks into
    /// the cross-language contract. Populated in
    /// `crate::analyzer::compute_typed_inject_events` from the same
    /// [`crate::forge::event_schema_check::select_native_typed_guards`]
    /// selection the codegen payload builders consume.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub typed_inject_events: BTreeSet<String>,
    /// Every event name the document puts on its OWN INTERNAL queue by a
    /// literal name: each `<raise event="X">` and each `<send event="X"
    /// target="#_internal">` (§scxml-6.2.4 — see
    /// [`crate::scxml_self_send::sends_to_internal_queue`]), anywhere in the
    /// document, captured at parse time ([`crate::parser`] — the single site
    /// every executable-content element flows through, including `<finalize>`,
    /// nested `<if>`/`<foreach>`, initial/history transition content). This
    /// is the authoritative internal-signal set: a downstream re-walk of the
    /// states' blocks ([`Self::content_blocks`]) would miss the events a
    /// `<finalize>` puts there, whose actions are on its invoke. A `<send>`
    /// with no `target` is NOT here: it reaches the EXTERNAL queue, the one an outside party
    /// delivers to. Build-time only (drives
    /// [`Self::externally_drivable_events`]); not part of any wire
    /// surface, hence `#[serde(skip)]`.
    #[serde(skip)]
    pub internal_queue_events: BTreeSet<String>,
    /// Derived external-forgeability surface: the event descriptors an
    /// untrusted external party can legitimately drive this machine with
    /// — [`Self::external_ingress_events`] (non-reserved
    /// `<transition event>` triggers) minus [`Self::internal_queue_events`]
    /// (what the machine puts on its internal queue), intersected with the
    /// concrete event-variant domain [`Self::events`] (so a prefix/wildcard
    /// descriptor like `foo.*`, which has no single variant, is not a
    /// member). This is the machine's trust boundary: an event on the
    /// internal queue is an owned internal signal, so forging it from
    /// outside is spoofing; a wildcard is a runtime-matching trigger,
    /// not a concrete forgeable event. An event the machine sends itself
    /// without a `target` (a delayed timer, say) travels the external queue
    /// like any outside event (§scxml-6.2.4), so it stays a member: the
    /// machine cannot tell its own delivery from another's. A strict
    /// subset of [`Self::external_ingress_events`]. Populated last in
    /// `crate::analyzer::compute_externally_drivable_events` (after
    /// prefix-matching, so `events` is final). Consumer-agnostic
    /// structural fact; the Rust backend surfaces it as the
    /// `{Machine}Event::EXTERNALLY_DRIVABLE_EVENTS` associated const.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub externally_drivable_events: BTreeSet<String>,
    pub history_default_targets: BTreeMap<String, String>,
    pub history_states: BTreeMap<String, HistoryInfo>,

    // Feature flags
    pub has_dynamic_expressions: bool,
    pub has_parallel_states: bool,
    pub has_history_states: bool,
    pub has_event_metadata: bool,
    pub has_parent_communication: bool,
    /// Whether a `<send>` of this document may address its parent session
    /// (§scxml-6.2.4, §scxml-C-1): a literal `target="#_parent"`, or a
    /// `targetexpr` whose processor may be the SCXML one — its value is only
    /// known when the send is performed, and may be `#_parent` as a literal
    /// may.
    ///
    /// Not [`Self::has_parent_communication`], which answers for the literal
    /// alone and which the C11 backend reads as "this machine is only ever
    /// invoked". A `targetexpr` says nothing about that, so a machine with
    /// one keeps its standalone entry points and gains the invoked one
    /// besides. The invoking parent reads this same answer off the child as
    /// [`InvokeSessionCommon::child_has_send_to_parent`], so both ends of the
    /// link are decided by one predicate.
    #[serde(default)]
    pub may_address_parent: bool,
    /// SCE Protocol-Synthesis RFC §synth-5-E sample-callback codegen wire-up —
    /// sorted set of every `link` name referenced by any state's
    /// `<sce:on-sample link="X" .../>` block. Derived in
    /// `crate::analyzer::analyze_model_features` as the union over
    /// `state.on_sample_blocks`. Empty when the machine has no sample
    /// subscriptions (the common case); non-empty drives the Rust
    /// state_machine template's `deliver_link_X_sample` method
    /// emission (host-driven delivery, generic over `M:
    /// SampleMeta` so the codegen does not need to know the link's
    /// concrete metadata type at template-render time).
    #[serde(skip_serializing_if = "BTreeSet::is_empty", default)]
    pub on_sample_links: BTreeSet<String>,
    /// Every top-level `<sce:driver
    /// href="..."/>` reference on the document root, in document order.
    /// Each entry is an externally-authored driver header that the C11
    /// backend `#include`s into the emitted `*_sm.c` so cross-TU symbol
    /// resolution is handled by the C compiler.
    ///
    /// Empty when the machine declares no driver dependencies (the
    /// common case for non-MCU / hosted backends). Non-empty: each
    /// `href` is resolved at compile-model time against
    /// `deploy.yaml`'s `platform.driver_root` (or the SCXML file's
    /// parent directory as fallback); unresolved paths surface
    /// `mcu/driver-header-not-found`. Only the C11 backend consumes
    /// this field; other backends emit the references unchanged into
    /// their codegen context (no `#include` semantics translate
    /// outside C).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub driver_refs: Vec<DriverRef>,
    /// Each `<sce:migration>` on the document root, in document order: the
    /// steps a state saved by an earlier version of the document is carried to
    /// this one by (docs/adr/0109, D11), each shape file it names read beside
    /// the document. Judged and planned where the machine is built
    /// ([`crate::forge::saved_migration::plan`]), against the shape the machine
    /// is bound to. Empty for a document that declares none.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub migrations: Vec<crate::forge::saved_migration::Migration>,
    /// Set of session-FSM roles this SCXML document explicitly
    /// declares via top-level `<sce:session-role kind="..."/>`
    /// elements. Each variant appears at most once (parse-time
    /// uniqueness is enforced by
    /// [`crate::forge::error::ValidationError::ScxmlDuplicateSessionRoleDeclaration`]).
    ///
    /// Empty when the document declares no roles (the common case
    /// for non-session-FSM SCXML). Non-empty: drives the orchestrator's
    /// cross-doc listener-pair join — `resolve_listener_links`
    /// reads this set to pair `role: listener` deploy links with
    /// machines declaring the matching session role.
    ///
    /// `BTreeSet` keeps iteration order deterministic so any diagnostic
    /// quoting the declared-roles list produces a stable string.
    #[serde(skip_serializing_if = "BTreeSet::is_empty", default)]
    pub declared_session_roles: BTreeSet<SessionRoleKind>,
    /// Every top-level `<sce:host-handle>` on the document root, in document
    /// order: the kinds of handle the host holds of what the machine keeps for
    /// it, each a table of its own in the machine's door (docs/adr/0111, D3).
    /// No two declare one kind, and their scopes form a tree (both refused at
    /// parse).
    ///
    /// Empty when the machine keeps nothing for its host (the common case).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub host_handles: Vec<HostHandleKind>,
    /// Every `<sce:import kind="link">` of the document, in document order, as
    /// read where the imports are read: the kinds of link whose instances the
    /// machine keeps a table of, each named by a handle of the type
    /// `link:<alias>` (docs/adr/0111, D1). No two post one event (refused
    /// where they are read).
    ///
    /// Empty when the machine imports no link (the common case), and when the
    /// document is read with no directory to read its imports from.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub link_kinds: Vec<LinkKind>,
    /// Each event an imported schema types with a field `link:<alias>`, with
    /// each such field and the position in [`Self::link_kinds`] of the link it
    /// holds a handle of: the link of this document's imports whose document is
    /// the one the schema's own import names (docs/adr/0111, amendment of
    /// 2026-12-14, `crate::forge::link_handle::bind_schema_links`). A field of
    /// it is a place a handle is read from, as `link` of an event of a link's
    /// table is. Empty for a document whose schemas hold no handle. Read where
    /// the imports resolve, so not part of the IR.
    #[serde(skip)]
    pub link_fields: std::collections::BTreeMap<String, Vec<(String, usize)>>,
    /// Section attribute payload
    /// for the C11 backend's `SCE_SM_FN` macro emission. Set by
    /// `compile_scxml_lang_typed_with_section` when
    /// `deploy.yaml`'s `platform.c11_section_attribute.class` is
    /// present; `None` everywhere else (the parser never touches this
    /// field, the SCXML document does not encode the section choice).
    ///
    /// When `Some("<name>")`, every C11 statechart function definition
    /// receives a `SCE_SM_FN` prefix that the emitted macro expands to
    /// `__attribute__((section("<name>")))`. When `None`, the macro
    /// expands to nothing — function definitions stay textually
    /// `SCE_SM_FN <ret> name(...)` so a downstream sce-rust-runtime
    /// linker change can later swap the macro definition without
    /// re-emitting the per-function source.
    ///
    /// Non-C11 backends ignore this field (the section-attribute
    /// reject `mcu/section-attribute-on-non-mcu-target` fires at the
    /// orchestrator pass before any non-C11 codegen runs).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub c11_section_attribute_class: Option<String>,
    /// §scxml-6.4 / test229: `true` iff any `<invoke>` in the document
    /// carries `autoforward="true"`. Drives codegen of the
    /// `forward_to_autoforward_children` helper + its call site in the
    /// external-dequeue branch of `process_event_queues`. Set in
    /// [`crate::parser::SCXMLParser::parse_invoke`] alongside the per-invoke
    /// `autoforward` field so the helper is only emitted when at least one
    /// invoke needs it (rest of the corpus stays byte-identical).
    pub has_autoforward_invoke: bool,
    /// SCE_MESH.md §9.6 — codegen-shape seam. `true` when the machine
    /// must emit the non-templated child shape (no `ParentStateMachine`
    /// template param, no `parent_` pointer field, `#_parent` routed
    /// through `performMeshSend`). Derived by `analyzer::analyze`
    /// as `has_parent_communication && !is_remote_invoke_target`. The
    /// two shapes converge once §9.6 adopts a mesh-callback shim for
    /// local invokes; until then this flag keeps W3C local-invoke tests
    /// (test233/338) on the existing template shape while the mesh
    /// worker emits the default-constructible shape required by
    /// `ChildSessionAdapter<Engine>` (see §9.6 child session lifecycle).
    pub needs_parent_template: bool,
    pub has_child_communication: bool,
    pub needs_http_send: bool,
    /// Where the first §scxml-C-2 BasicHTTP `<send>` was written — the
    /// *where* beside [`Self::needs_http_send`]'s *whether*.
    ///
    /// Same shape and same reason as [`Self::script_engine_causes`]
    /// beside `needs_script_engine`: written in the same statement as
    /// the flag, from the traversal that already has the `<send>` in
    /// hand, so a later stage never has to re-derive which action set
    /// it. Re-deriving would duplicate the send-type predicate that
    /// [`crate::analyzer`] and [`crate::parser`] already own, and a
    /// duplicated predicate is one that can disagree.
    ///
    /// Load-bearing for `SCE_ERROR_CONTRACT.md` §2.1.2: the no_std gate
    /// rejects on this send, and a rejection can only be given the
    /// anchor enclosing it if it knows where it is. `None` when the
    /// document has no such send, or when the send carried no recorded
    /// position.
    ///
    /// Not serialised, for the same reason [`Self::script_engine_causes`]
    /// is not: this is how one gate finds a node it already decided to
    /// reject, not something a consumer of the exported AST reads. The
    /// `<send>` it points at is already in the export on its own terms.
    /// Widening a published wire surface — `apis/forge-ast.v1.schema.json`
    /// — to carry an internal lookup would make every future consumer's
    /// contract depend on where SCE happens to keep a cursor.
    #[serde(skip)]
    pub http_send_location: Option<SourceLocation>,
    pub needs_script_engine: bool,
    /// Every construct that forced [`Self::needs_script_engine`] to `true`
    /// — the analyzer's full finding, not just its boolean projection.
    ///
    /// Written in the same statement as the flag, from one
    /// [`crate::script_engine_analyzer::analyze`] traversal, so the
    /// invariant `needs_script_engine == !script_engine_causes.is_empty()`
    /// holds by construction. Recomputing the list downstream would
    /// re-derive it from a model that later passes may have changed, and a
    /// flag that disagreed with its own explanation is worse than no
    /// explanation. Pinned by
    /// `script_engine_analyzer::tests::model_flag_agrees_with_stored_causes`.
    ///
    /// Projected onto the `sce-codegen generate` stdout manifest as
    /// `script_engine_causes` (SCE_ERROR_CONTRACT.md §10.4) so a build that
    /// gates on a pure-static lowering can name what cost it.
    #[serde(skip)]
    pub script_engine_causes: Vec<crate::script_engine_analyzer::NeedsScriptEngineCause>,
    /// Every `<send>` / `<invoke>` site naming a processor type this
    /// build has no lowering path for.
    ///
    /// Sibling of [`Self::script_engine_causes`] and stored for the same
    /// reason: the traversal happens once, at parse, so the report and
    /// the emitted code describe the same model. The generated code
    /// refuses these sites at runtime whether or not anyone reads this
    /// list — what the list adds is that the refusal becomes knowable
    /// before the state is entered.
    ///
    /// Projected onto the `sce-codegen` stdout manifest as
    /// `host_processor_causes`, beside the `needs_host_processor`
    /// boolean it explains.
    #[serde(skip)]
    pub host_processor_causes: Vec<crate::host_processor_analyzer::HostProcessorCause>,
    /// Event I/O Processor `type` values this build's host has declared
    /// it serves, beyond the two §scxml-C-1 / §scxml-C-2 names.
    ///
    /// A build input rather than a document fact — the same SCXML
    /// compiled for a host that serves `x-example-host` and for one that
    /// does not is two different lowerings, and this is what separates
    /// them. Carried on the model rather than in a per-backend options
    /// struct so every generator reads the same declaration; templates
    /// see the *decision* on each `<send>`
    /// ([`Action::send_type_host_served`]) rather than re-deriving it
    /// from this list.
    #[serde(default)]
    pub host_processor_types: Vec<String>,
    /// `<invoke type="...">` values this build's host has declared it can
    /// run (§scxml-6.4.1 leaves the invokable set to the platform).
    ///
    /// A separate list from [`Self::host_processor_types`] because they
    /// are separate contracts: delivering an event is not the same
    /// capability as running an invoked process with a lifecycle, and one
    /// list would make declaring either silently claim both.
    #[serde(default)]
    pub host_invoker_types: Vec<String>,
    /// The table of this document's transitions the generated machine carries,
    /// when the document declares it ([`Self::transition_table_declared`]).
    ///
    /// Built by the generator after the document was accepted, because the
    /// table holds the digest of the source set the run read, which the model
    /// does not know. Carried on the model so that every backend reads the one
    /// table. `None`, the default, emits nothing. Set by
    /// [`EmittedTransitionTable::of`] and read by the templates.
    ///
    /// Not part of the AST export's schema: the envelope is written before
    /// the build's inputs are applied, so it never carries this, and the wire
    /// surface does not describe a field it does not hold.
    #[serde(default, skip_serializing_if = "for_templates::skip_absent")]
    #[cfg_attr(test, schemars(skip))]
    pub emitted_transition_table: Option<EmittedTransitionTable>,
    /// This document's transition function, when it declares one
    /// ([`Self::transition_function_declared`]) and was accepted.
    ///
    /// Built by the generator after the document was accepted, for the
    /// reason [`Self::emitted_transition_table`] is: the function holds the
    /// digest of the source set the run read, which the model does not know.
    /// `None`, the default, emits nothing. Set by `bind_run_digest`
    /// and read by the template that writes the function beside the machine.
    ///
    /// Not part of the AST export's schema, for the table's reason: the
    /// envelope is written before it is set.
    #[serde(default, skip_serializing_if = "for_templates::skip_absent")]
    #[cfg_attr(test, schemars(skip))]
    pub emitted_transition_function: Option<EmittedTransitionFunction>,
    /// Whether any host-served `<send>` in this document carries a delay
    /// (§scxml-6.2.4 + §scxml-6.2.5).
    ///
    /// A delayed host-served send is performed from the scheduler drain
    /// rather than at the send site, so whatever holds the delayed-send
    /// queue must be able to hold the request itself. The backends with a
    /// heap say so in a variant and pay nothing when the document has
    /// none; the C11 backend's queue entry is a fixed-size struct, so it
    /// needs this answer at generation time to decide whether to emit the
    /// storage at all. Every backend can read it, so the decision is one
    /// fact rather than six re-derivations of it.
    ///
    /// Derived in [`crate::host_processor_analyzer::declare_host_surfaces`],
    /// from the same walk that marks each `<send>`
    /// ([`Action::send_type_host_served`]) — it cannot be known before the
    /// declaration is applied, because until then those sends are refusals.
    #[serde(default)]
    pub has_delayed_host_send: bool,
    /// Whether any `<send>` in this document carries a delay together with a
    /// payload — a `<param>`, a `namelist` or `<content>` (§scxml-6.2.4,
    /// §scxml-5.10).
    ///
    /// The payload is evaluated when the `<send>` runs and rides on the
    /// delayed entry until it comes due (§scxml-6.2 evaluates a `<param>` at
    /// SEND time, tests 176 and 186). The C11 backend's queue entry is a
    /// fixed-size struct, so it needs this answer at generation time to decide
    /// whether to emit the storage for the payload: a machine with a script
    /// engine always has it, and one without owes it only when a document sends
    /// a delayed payload, so a delay-free or payload-free machine pays nothing
    /// for it. The backends with a heap carry the payload in the entry's
    /// variant and need no flag.
    ///
    /// Derived in `crate::analyzer::analyze_action`, beside
    /// [`Self::needs_event_scheduler`], from the same `<send>`.
    #[serde(default)]
    pub has_delayed_send_payload: bool,
    /// The largest `<param>` count on any delayed host-served `<send>`.
    ///
    /// Zero when [`Self::has_delayed_host_send`] is false, and zero also
    /// for a document whose delayed host sends carry no parameters. Only
    /// the C11 backend reads it: its deferred entry owns the evaluated
    /// values (§scxml-6.2 evaluates a `<param>` at SEND time, not at fire
    /// time — tests 176 and 186), and a fixed-size struct has to be told
    /// how many to make room for.
    #[serde(default)]
    pub delayed_host_send_max_params: usize,
    /// Whether any host-run `<invoke>` in this document names a deadline
    /// (`_sce_deadline_ms`, §scxml-6.4.1's platform-defined arguments).
    ///
    /// A deadline is an entry on the delayed-send queue, and the C11
    /// backend's queue entry is a fixed-size struct: this is what tells it
    /// at generation time to make room for one. The heap backends hold it
    /// in a variant and need no flag. Set in
    /// [`crate::host_processor_analyzer::declare_host_surfaces`], beside
    /// the `error.invoke` event and scheduler a deadline needs.
    #[serde(default)]
    pub has_host_invoke_deadline: bool,
    /// Whether the document contains any `<cancel>` action (§scxml-6.3).
    ///
    /// Drives the Rust `StatePolicy::ScheduledSendId` selection: a cancel-free
    /// document emits the zero-size `ElidedSendId` (the no_std scheduler ring
    /// sheds its per-entry `send_id` string), a cancelling one emits the
    /// load-bearing `SceString`. Set in
    /// `crate::analyzer::analyze_action` from the same `<cancel>` walk that
    /// flags `needs_event_scheduler`.
    pub uses_cancel: bool,
    pub uses_in_predicate: bool,
    pub has_transition_actions: bool,
    pub has_entry_actions: bool,
    pub has_exit_actions: bool,
    pub has_hierarchy: bool,
    pub needs_event_matching_helper: bool,
    pub document_rejected: bool,

    // Event metadata flags
    pub needs_event_name: bool,
    pub needs_event_data: bool,
    pub needs_event_type: bool,
    pub needs_event_sendid: bool,
    pub needs_event_origin: bool,
    pub needs_event_origintype: bool,
    pub needs_event_invokeid: bool,

    // Variables
    pub variables: Vec<Variable>,
    /// Each variable that holds the value of a view (docs/adr/0151, D9), in
    /// document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<HeldView>,
    /// Each graph the document declares (docs/adr/0165, D1), in document
    /// order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphs: Vec<GraphDecl>,
    /// The `<data>` declarations that get a typed read accessor, one entry
    /// per name. The clause is cited where the rule lives, on
    /// `analyzer::readable_variables`, which computes this.
    ///
    /// Derived by [`crate::analyzer`] rather than filtered in each
    /// template, because the answer spans [`Self::variables`] and every
    /// state's own `<datamodel>` and has to reconcile them: the data model
    /// is one flat set of names, so a name declared at both depths is one
    /// variable and must yield one accessor. An emitter that walked the two
    /// lists in turn would define it twice, which is a compile failure in
    /// generated code — the kind that is loud but far from its cause. Six
    /// backends read this list; none of them repeats the reconciliation.
    pub readable_variables: Vec<Variable>,
    /// The typed `<data>` declarations that get no reader, and why — the
    /// other half of [`Self::readable_variables`], published in the
    /// manifest so a host can tell a refused reader from a missing one.
    /// Computed beside it; not read by templates.
    #[serde(skip)]
    pub unreadable_variables: Vec<crate::reader_names::UnreadableVariable>,
    pub global_scripts: Vec<Action>,
    /// True iff a `<script src="...">` element appeared in the source
    /// document but could not be loaded because the parser had no
    /// filesystem access (WASM-style `parse_string`). The script is not
    /// pushed to [`Self::global_scripts`] — its contents are unknown —
    /// so this is the only trace that the document carries executable
    /// script. [`crate::script_engine_analyzer`] reads it as the
    /// [`crate::script_engine_analyzer::ScriptEngineCauseKind::UnresolvedExternalScript`]
    /// cause. Not serialised: template consumers read `global_scripts`
    /// (which is empty in this case) and `needs_script_engine`.
    #[serde(skip)]
    pub has_unresolved_external_script: bool,

    // Every `<invoke>` declared in the document, in insertion order. The
    // typed sum makes "exactly one kind per invoke" a structural invariant —
    // templates dispatch on `invoke.kind`, Rust consumers pattern-match.
    pub invokes: Vec<Invoke>,

    // Parallel regions
    pub parallel_regions: BTreeMap<String, Vec<String>>,

    // Named Context
    pub context_objects: Vec<ContextObject>,
    #[serde(skip)]
    pub context_object_ids: BTreeSet<String>,
    pub needs_nonstatic_method: bool,

    /// True iff the generated `executeEntryActions` body uses `this`.
    ///
    /// Drives the static/non-static decision in
    /// `tools/codegen/templates/entry_exit_actions.jinja2`. Each feature
    /// that emits a `this`-referencing expression into the body contributes
    /// to this predicate — adding a new feature means updating only this
    /// one spot rather than extending the template's conditional. Kept
    /// separate from `needs_nonstatic_method` (which gates lambda captures
    /// in parallel-region blocks) because the two sets of features overlap
    /// but are not identical — notably, mesh-rpc invokes synthesize a
    /// `reinterpret_cast<uintptr_t>(&engine)`-bearing block directly inside
    /// `executeEntryActions` but add no lambda captures, and scheduler
    /// state reached via `engine.scheduleEvent(...)` likewise touches
    /// `engine` (not `this`) but still leaks through the switch body.
    #[serde(default)]
    pub execute_entry_actions_needs_this: bool,

    // SCE Forge: Inline kind declarations from <data sce:kind="..."> elements.
    //
    // `default` keeps the AST-export v1 schema consistent with the
    // wire form: schemars marks a field with `skip_serializing_if`
    // but no `default` as required, which contradicts the actual
    // emit behaviour (empty Vec is skipped). Adding `default` aligns
    // the schema with the wire — matches the convention every other
    // skip-when-empty field on `SCXMLModel` already follows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline_kinds: Vec<InlineKind>,

    // Path info — environment-specific paths populated by
    // `resolve_source_path` (lib.rs) and `compute_scxml_base_path`
    // (analyzer.rs). Marked `default` for the same schema-alignment
    // reason as `inline_kinds`: the AST-export path emits
    // post-analyzer + pre-deploy-mutation, so `scxml_source_path`
    // (set in the codegen-prep stage) is empty there and the schema
    // treats it as optional.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scxml_source_path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scxml_base_path: String,

    /// Where this machine's document stands inside the document its
    /// provenance names, when its author wrote it in-line there: the ids of
    /// the `<invoke>`s that lead to it, outermost first, joined by `/`
    /// (`crate::inline_child_provenance`). `None` for a document that is a
    /// file, or a library document, of its own.
    ///
    /// Set by `crate::carried_children` beside [`Self::scxml_source_path`],
    /// whose spelling it is the fragment of, and read by the sourcemap
    /// (`scxml_invoke_path`): the header and the sourcemap name an in-line
    /// child the same way because both read it from here. Outside the AST
    /// contract: a parse never sets it.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub inline_invoke_path: Option<String>,

    /// The coordinate system this model's recorded positions live in.
    ///
    /// Every `source_location` on this model names a row in the
    /// *expanded* document — the string `<xi:include>` and `<sce:use>`
    /// expansion produced, which exists only in memory. Validators
    /// that run after parsing (`analyzer::can_generate_static`,
    /// `scxml_references::validate`) report positions to consumers who
    /// open files, so they resolve through this before emitting: a row
    /// past the end of the authored file, or a row whose text does not
    /// contain the rejected value, is what an unresolved expanded
    /// coordinate looks like on the wire.
    ///
    /// `None` for models parsed from a string with no preprocessor
    /// pass, where expanded and authored coordinates coincide.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub authored_positions: Option<AuthoredPositions>,

    /// Where this document's `sce:provenance` anchors are, as regions
    /// of it — NL→IR Mapping Roadmap Item 8.
    ///
    /// Beside [`Self::authored_positions`] and for the same reason:
    /// both are knowledge only the parse holds, and both are read by
    /// stages that run long after the XML tree is gone. A diagnostic
    /// raised at any of those stages asks this which anchors enclose
    /// the location it is about, per `SCE_ERROR_CONTRACT.md` §2.1.2;
    /// see [`crate::anchor_index`] for why the lookup is keyed by
    /// position rather than by IR node.
    ///
    /// Positions here are the same expanded coordinates
    /// [`Self::authored_positions`] describes, so a caller resolves
    /// against this *before* remapping to authored ones, not after.
    ///
    /// Empty — answering "nothing encloses that" — on a model
    /// assembled in memory rather than parsed.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub anchor_index: crate::anchor_index::AnchorIndex,

    // Analysis helpers (set by analyzer)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_transition_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_assign_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_foreach: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_guard_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_send_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_event_data_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_donedata_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_namelist_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_event_type_helper: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_event_scheduler: Option<bool>,
    /// [`Self::needs_event_scheduler_driving`] as a field, so a template can
    /// read the union without re-spelling its three terms.
    ///
    /// Set by the analyzer beside the other derived gates
    /// (`needs_parent_template`, `needs_nonstatic_method`). It answers a
    /// different question from [`Self::needs_event_scheduler`], which is about
    /// this machine owning a scheduler queue: a parent that schedules nothing
    /// itself still needs `tick()` to reach an invoked child's queue, so the
    /// two must not be conflated into one flag.
    #[serde(default)]
    pub needs_tick_driving: bool,
    /// [`crate::parent_send_analyzer::needs_parent`] as a field: whether the
    /// document sends to its parent session (a literal `target="#_parent"`),
    /// so a template can emit it as the constant a host's root-start policy
    /// reads and the manifest's `needs_parent` and that constant are one fact.
    ///
    /// Set by the analyzer beside `needs_tick_driving`. Not
    /// [`Self::has_parent_communication`], which `--as-child` forces, and not
    /// [`Self::may_address_parent`], which a `targetexpr` sets on a guess.
    ///
    /// ⚠ Serialised, like `needs_tick_driving`: the templates receive the
    /// model through `minijinja::Value::from_serialize`, so a field skipped on
    /// the wire does not reach them at all and reads as false — which is what
    /// it did, in every generated machine, until the root-start tests ran.
    #[serde(default)]
    pub needs_parent: bool,
    /// §scxml-6.2.4 / §scxml-6.4.1: some `<send>` or `<invoke>` names an
    /// `idlocation`, so the machine writes a generated id through the
    /// `<assign>` path at run time. Gates the per-policy store helper the
    /// backends without a shared runtime function emit (Go, Python, Kotlin),
    /// so a machine that stores no id does not carry one.
    #[serde(default)]
    pub needs_idlocation_store: bool,
    /// Under `datamodel="sce-static"`, some `<send>` names an `idlocation`, so
    /// the machine generates ids and counts them. Gates the counter a backend
    /// that keeps it in the machine's own struct (C) declares, so a machine
    /// that generates none does not carry one. Transient and outside the AST
    /// contract, as [`Action::native_code`] is.
    #[serde(default, skip_serializing_if = "for_templates::skip_flag")]
    #[cfg_attr(test, schemars(skip))]
    pub needs_auto_send_id: bool,
    /// §scxml-B-2: any reachable `<data>` content / `<data src=...>`
    /// loaded payload / `<send><content>` literal whose first non-WS
    /// character is `<` triggers the host-side XML DOM helper (C11
    /// backend only — cpp / Rust / Go / Kotlin handle the same surface
    /// through their own pipelines). Gates `lua_dom_register_metatable`
    /// emission in scriptengine.jinja2 and the XML branches in the
    /// var.content / send.content / event-promotion sites.
    ///
    /// Also true for every machine that carries a script engine, regardless of
    /// what its own text says: §scxml-B-2-8-1 decides an arriving
    /// `_event.data`'s reading from the PAYLOAD at run time, and a host may
    /// hand any scripted machine an XML document. The build-time scans above
    /// cannot see that, so before 2026-08-19 a machine whose text never
    /// mentioned `<` shipped without the helper and read an XML payload as a
    /// space-normalized string while its six siblings built a DOM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_dom_helper: Option<bool>,

    /// SCE_MESH.md §14 rule 12: set to `true` when this machine is
    /// listed under any `partitions.<name>.machines:` entry in a
    /// `--deploy` deploy.yaml. Gates the delegation from
    /// `entry_exit_actions.jinja2`'s inline `<parallel>`-final branch
    /// to `mesh/cpp/parallel_final.jinja2`. The delegate's body now
    /// also inspects [`Self::partition_parallel_roles`] to select
    /// between single-partition fallback, root-branch, and non-root
    /// branch emission — so a partition-listed machine built without a
    /// `--partition` argument still produces P0-compatible code
    /// (role map empty ⇒ every parallel falls through to the
    /// single-partition branch).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub partition_context_present: bool,

    /// SCE_MESH.md §14 rule 12: per-`<parallel>` role assignment for
    /// the partition currently being codegen'd, keyed by `<parallel>`
    /// element id. Populated by
    /// `inject_partition_context_flag` **only** when a
    /// `--partition <name>` argument is supplied — a partitioned
    /// machine built without a partition argument keeps this map
    /// empty, and the `mesh/cpp/parallel_final.jinja2` template falls
    /// through to the single-partition branch (preserving P0 output
    /// for fixtures that exercise the scaffolding hook alone). A
    /// `<parallel>` id absent from the map renders as single-partition
    /// regardless of whether other parallels in the same machine are
    /// distributed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub partition_parallel_roles: std::collections::BTreeMap<String, PartitionRole>,

    /// SCE_MESH.md §16.5 wire-21 outbound routes for the partition
    /// currently being codegen'd. Maps each `<parallel>` whose role
    /// here is [`PartitionRole::NonRoot`] to the **destination
    /// partition name** — the partition that claims the parallel's
    /// root via `partitions.<root>.hosts_parallel_roots:`. Codegen
    /// uses this to pick the outbound shm channel inside
    /// `sendParallelRegionDone(parallel_id, ...)`. Empty when the
    /// partition is pure-Root, has no NonRoot parallels, or codegen
    /// runs without `--partition`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub partition_wire21_outbound_routes: std::collections::BTreeMap<String, String>,

    /// SCE_MESH.md §16.5 wire-21 inbound source partitions for the
    /// partition currently being codegen'd. Sorted, deduplicated list
    /// of NonRoot partitions whose region-final entries forward
    /// `ParallelRegionDone` envelopes here (this partition Roots one
    /// or more parallels they host). Codegen materializes one inbound
    /// shm channel per source for `inject_partition_context_for`
    /// to thread through. Empty when this partition Roots no
    /// distributed `<parallel>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partition_wire21_inbound_sources: Vec<String>,

    /// The current partition's name as supplied to `--partition`.
    /// `None` when codegen runs without `--partition`. Codegen reads
    /// this to disambiguate channel name constants for shared
    /// templates (e.g. the wire-21 channel name encodes both source
    /// and destination partition names).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_self_name: Option<String>,

    /// SCE_MESH.md §9.6.2 wire-14 outbound peers — deploy.yaml machine
    /// names referenced by any `<invoke type="scxml" src="#peer">` in
    /// this machine's SCXML that the classifier (`classify_remote_scxml_invokes`)
    /// marked with `remote_mesh_target`. Sorted by `.name`, deduplicated.
    /// Each entry also carries the author-declared `transport:` from the
    /// parent's `bindings["#<peer>"]` entry (cross-device case) or `None`
    /// (same-device implicit shm). Codegen materializes one outbound
    /// `ScxmlInvokeChannel` (shm) per entry for the §9.6.2 `InvokeStart`
    /// envelope, paired with an inbound `ScxmlInvokeChannel` for the
    /// peer's wire-20 `InvokeError` reply. Empty when the machine issues
    /// no remote SCXML invokes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scxml_remote_outbound_peers: Vec<ScxmlRemotePeerBinding>,

    /// SCE_MESH.md §9.6.2 wire-14 inbound peers — deploy.yaml machine
    /// names of other machines whose SCXML issues a remote `<invoke
    /// type="scxml" src="#<this>">`, with `<this>` equal to the machine
    /// currently being codegen'd. Sorted by `.name`, deduplicated.
    /// The `transport:` field mirrors the parent's `bindings["#<this>"]`
    /// entry (cross-device case) or `None` (same-device implicit shm);
    /// the symmetry is required so the worker-side codegen can emit the
    /// matching transport channel when Session 2 extends past shm.
    /// Codegen materializes one inbound `ScxmlInvokeChannel` per entry
    /// for receiving wire-14 `InvokeStart`, paired with an outbound
    /// `ScxmlInvokeChannel` for answering with wire-15 `InvokeStarted` on
    /// success or wire-20 `InvokeError` when the child cannot start.
    /// Empty when no peer invokes this machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scxml_remote_inbound_peers: Vec<ScxmlRemotePeerBinding>,

    /// SCE_MESH.md §9.6 — `true` when this machine serves as a remote
    /// `<invoke type="scxml" src="#<this>">` target for at least one
    /// sibling machine in the deploy.yaml topology (equivalently, when
    /// [`Self::scxml_remote_inbound_peers`] is non-empty). Derived in
    /// `collect_scxml_remote_peers` and consumed by
    /// `analyzer::analyze` to compute
    /// [`Self::needs_parent_template`] and by `actions/send.jinja2` to
    /// route `<send target="#_parent">` through
    /// `StaticExecutionEngine::performMeshSend` instead of the
    /// local `parent_` pointer path. `ChildSessionAdapter<Engine>`
    /// (§9.6 child session lifecycle) default-constructs the engine,
    /// which requires the non-templated shape whenever a machine is
    /// used as an `<invoke>` worker.
    pub is_remote_invoke_target: bool,

    /// SCE_MESH.md §16.5 barrier-timeout runtime. Maps each
    /// `<parallel>` id **Rooted by the current partition** to the
    /// deploy-declared `partitions.<root>.barrier_timeout_ms:` value.
    /// An entry absent from the map is the W3C normative infinity
    /// (no finite timer armed at first region completion); an entry
    /// present ⇒ the generated Root SM installs `TimerHooks` on the
    /// matching `ParallelCompletionTracker`.
    ///
    /// Populated by `inject_partition_context_for` whenever
    /// the selected partition declares `barrier_timeout_ms:` AND
    /// claims at least one root here. NonRoot partitions never see an
    /// entry (they hold no tracker). Empty in every non-partitioned
    /// build.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub partition_barrier_timeouts: std::collections::BTreeMap<String, u32>,

    /// SCE_MESH.md §16.4 / §16.7 liveness opt-in. `true` when the deploy
    /// declares a `liveliness:` block on the machine being codegen'd,
    /// regardless of whether this is a partition binary. Populated by
    /// `inject_partition_context_for` from `deploy.yaml`.
    ///
    /// The flag drives only the codegen-side observability gate
    /// `crate::generator::reject_liveliness_without_handler`
    /// (`feedback_silently_broken_hooks`): a machine declaring
    /// `liveliness:` without an `error.communication` handler in its
    /// SCXML is rejected at codegen because the row 8 `PEER_PARTITIONED`
    /// raise (on any machine with `liveliness:`) and the row 13
    /// `REGION_PARTITIONED` raise (on a partitioned machine) both flow
    /// through `error.communication` and would be silently discarded.
    /// Transport emission is a different signal: per-partition row-13
    /// token wiring is keyed on [`Self::partition_self_name`], and
    /// machine-level row-8 token wiring lives in the mesh transport
    /// codegen that reads `deploy.yaml`'s `liveliness:` directly.
    ///
    /// `false` when the machine declares no `liveliness:` section.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub machine_liveliness_opt_in: bool,

    /// SCE Protocol-Synthesis RFC §synth-5-O source traceability: post-preprocessor source
    /// position of the `<scxml>` root element. Populated by
    /// [`crate::parser::SCXMLParser::parse_impl`]. Drives the
    /// per-backend SCE-MAP marker above the generated state machine's
    /// top-level definition (`impl <SmName>` / `class <SmName>` /
    /// `struct <SmName>` / `fn main` for procedure-test wrappers).
    /// XInclude / sce:template expanded content gets the position in
    /// the *included* source via the preprocessor coordinate map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// SCE_MESH.md §14 rule 12 — partition's role for a specific
/// `<parallel>`. A machine's partitions each hold one of these per
/// `<parallel>` the machine declares. Only surfaced when codegen is
/// invoked with `--partition <name>`; absent (map-missing) implies
/// single-partition fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum PartitionRole {
    /// This partition claims the `<parallel>` root via
    /// `hosts_parallel_roots:`. Owns the §16.5
    /// `ParallelCompletionTracker` and raises `done.state.<parallel_id>`
    /// into the SM's local external queue on threshold.
    Root,
    /// This partition hosts one or more regions of the `<parallel>`
    /// but is not the root. Emits wire-21 `ParallelRegionDone`
    /// envelopes on local region-final entry; holds no tracker.
    NonRoot,
    /// All regions of this `<parallel>` live in this same partition —
    /// equivalent to a single-process parallel. The machine asks the
    /// engine's own isInFinalState of it.
    SinglePartition,
}

/// Where a block of executable content sits among the elements of its state:
/// what runs it, and so whether an event of its own is in scope when it runs.
///
/// A `<history>`'s default transition is content of the history's parent
/// (§scxml-3.10.2): it runs when the history is taken with nothing recorded,
/// after the parent's `<onentry>` and its `<initial>` content and before
/// any state below the parent is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentSite<'a> {
    /// An `<onentry>` of the state, by its place among the state's.
    Entry(usize),
    /// An `<onexit>` of the state, by its place among the state's.
    Exit(usize),
    /// The transition of the state's `<initial>` element.
    Initial,
    /// The default transition of the `<history>` of this id, a child of the
    /// state.
    HistoryDefault(&'a str),
    /// A `<transition>` of the state, by its index in [`State::transitions`].
    Transition(usize),
}

impl ContentSite<'_> {
    /// Whether the content runs with no event of its own: every site but a
    /// `<transition>`, whose content runs with the event that enabled it.
    pub fn is_eventless(self) -> bool {
        !matches!(self, ContentSite::Transition(_))
    }
}

/// What a [`ContentSite`] holds: the actions of a block, or a `<transition>`
/// whole, whose content is its `actions` and whose event and condition say
/// what that content runs under.
#[derive(Debug, Clone, Copy)]
pub enum BlockContent<'a> {
    Actions(&'a [Action]),
    Transition(&'a Transition),
}

/// A child session a document can start in its own process, and what was asked of
/// it ([`SCXMLModel::first_local_child`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalChild<T> {
    /// The child's name, a candidate's file stem for a hybrid `<invoke>`.
    pub child: String,
    /// What was answered of it.
    pub said: T,
    /// Where the `<invoke>` stands, `None` for one that records no place.
    pub at: Option<crate::forge::error::SourceLocation>,
}

/// One block of a document's executable content: the state it belongs to,
/// where in that state it sits, and what it holds
/// ([`SCXMLModel::content_blocks`]).
#[derive(Debug, Clone, Copy)]
pub struct ContentBlock<'a> {
    /// The id of the state the content belongs to: for a `<history>`'s
    /// default transition, the history's parent.
    pub state: &'a str,
    pub site: ContentSite<'a>,
    pub content: BlockContent<'a>,
}

impl<'a> ContentBlock<'a> {
    /// The actions written directly in the block, in document order; what
    /// each nests is reached through [`Action::walk`].
    pub fn actions(&self) -> &'a [Action] {
        match self.content {
            BlockContent::Actions(actions) => actions,
            BlockContent::Transition(transition) => transition.actions.as_slice(),
        }
    }

    /// The `<transition>` whose content this is; `None` at every other site.
    pub fn transition(&self) -> Option<&'a Transition> {
        match self.content {
            BlockContent::Actions(_) => None,
            BlockContent::Transition(transition) => Some(transition),
        }
    }
}

/// [`BlockContent`], for a pass that rewrites what it finds.
#[derive(Debug)]
pub enum BlockContentMut<'a> {
    Actions(&'a mut Vec<Action>),
    Transition(&'a mut Transition),
}

/// [`ContentBlock`], for a pass that rewrites what it finds
/// ([`SCXMLModel::content_blocks_mut`]).
#[derive(Debug)]
pub struct ContentBlockMut<'a> {
    /// The id of the state the content belongs to, as [`ContentBlock::state`].
    pub state: &'a str,
    pub site: ContentSite<'a>,
    pub content: BlockContentMut<'a>,
}

impl ContentBlockMut<'_> {
    /// The actions written directly in the block, to rewrite.
    pub fn actions(&mut self) -> &mut Vec<Action> {
        match &mut self.content {
            BlockContentMut::Actions(actions) => actions,
            BlockContentMut::Transition(transition) => &mut transition.actions,
        }
    }
}

/// Whether the text `written` reads the dotted `path`: the path, followed by no
/// character a name goes on with, so `_event.origintype` is no read of
/// `_event.origin`.
pub fn reads_path_in(written: &str, path: &str) -> bool {
    written.match_indices(path).any(|(at, _)| {
        !written[at + path.len()..]
            .chars()
            .next()
            .is_some_and(|next| next.is_alphanumeric() || next == '_')
    })
}

/// [`SCXMLModel::content_blocks`] over the two maps it reads, for a pass that
/// holds other fields of the model while it walks.
pub fn content_blocks<'a>(
    states: &'a BTreeMap<String, State>,
    histories: &'a BTreeMap<String, HistoryInfo>,
) -> Vec<ContentBlock<'a>> {
    let mut owed: BTreeMap<&'a str, Vec<ContentBlock<'a>>> = BTreeMap::new();
    for (id, history) in histories {
        let parent = history.parent.as_str();
        owed.entry(parent).or_default().push(ContentBlock {
            state: parent,
            site: ContentSite::HistoryDefault(id.as_str()),
            content: BlockContent::Actions(history.default_actions.as_slice()),
        });
    }
    let mut blocks = Vec::new();
    for (id, state) in states {
        let id = id.as_str();
        for (index, actions) in state.on_entry_blocks.iter().enumerate() {
            blocks.push(ContentBlock {
                state: id,
                site: ContentSite::Entry(index),
                content: BlockContent::Actions(actions.as_slice()),
            });
        }
        for (index, actions) in state.on_exit_blocks.iter().enumerate() {
            blocks.push(ContentBlock {
                state: id,
                site: ContentSite::Exit(index),
                content: BlockContent::Actions(actions.as_slice()),
            });
        }
        blocks.push(ContentBlock {
            state: id,
            site: ContentSite::Initial,
            content: BlockContent::Actions(state.initial_transition_actions.as_slice()),
        });
        blocks.extend(owed.remove(&id).unwrap_or_default());
        for (index, transition) in state.transitions.iter().enumerate() {
            blocks.push(ContentBlock {
                state: id,
                site: ContentSite::Transition(index),
                content: BlockContent::Transition(transition),
            });
        }
    }
    blocks.extend(owed.into_values().flatten());
    blocks
}

/// [`SCXMLModel::content_blocks_mut`] over the two maps it rewrites, for a
/// pass that holds other fields of the model while it walks. The same blocks
/// in the same order as [`content_blocks`], which sits beside it so that a
/// block added to one is added to both.
pub fn content_blocks_mut<'a>(
    states: &'a mut BTreeMap<String, State>,
    histories: &'a mut BTreeMap<String, HistoryInfo>,
) -> Vec<ContentBlockMut<'a>> {
    let mut owed: BTreeMap<&'a str, Vec<ContentBlockMut<'a>>> = BTreeMap::new();
    for (id, history) in histories {
        let HistoryInfo {
            parent,
            default_actions,
            ..
        } = history;
        let parent: &'a str = parent.as_str();
        owed.entry(parent)
            .or_default()
            .push(history_default_mut(parent, id, default_actions));
    }
    let mut blocks = Vec::new();
    for (id, state) in states {
        let id = id.as_str();
        let held = owed.remove(&id).unwrap_or_default();
        let (_, parts) = StateBlocksMut::of(state);
        blocks.extend(parts.blocks(id, held));
    }
    blocks.extend(owed.into_values().flatten());
    blocks
}

/// The blocks of one state, `state`, the default transition of each
/// `<history>` it holds among them, in the order
/// [`SCXMLModel::content_blocks`] gives them: for a pass that rewrites a
/// state's content beside the rest of the state.
pub fn state_content_blocks_mut<'a>(
    state: &'a mut State,
    histories: &'a mut BTreeMap<String, HistoryInfo>,
) -> Vec<ContentBlockMut<'a>> {
    let (id, parts) = StateBlocksMut::of(state);
    let held: Vec<ContentBlockMut<'a>> = histories
        .iter_mut()
        .filter(|(_, history)| history.parent == id)
        .map(|(history_id, history)| {
            history_default_mut(id, history_id, &mut history.default_actions)
        })
        .collect();
    parts.blocks(id, held)
}

/// The block of the default transition of the `<history>` `id`, whose
/// parent is `state`.
fn history_default_mut<'a>(
    state: &'a str,
    id: &'a str,
    default_actions: &'a mut Vec<Action>,
) -> ContentBlockMut<'a> {
    ContentBlockMut {
        state,
        site: ContentSite::HistoryDefault(id),
        content: BlockContentMut::Actions(default_actions),
    }
}

/// The fields of a state that hold its executable content, borrowed apart from
/// its id so that a block can name the state it belongs to.
struct StateBlocksMut<'a> {
    on_entry_blocks: &'a mut Vec<Vec<Action>>,
    on_exit_blocks: &'a mut Vec<Vec<Action>>,
    initial_transition_actions: &'a mut Vec<Action>,
    transitions: &'a mut Vec<Transition>,
}

impl<'a> StateBlocksMut<'a> {
    /// `state`'s id and the fields that hold its content.
    fn of(state: &'a mut State) -> (&'a str, Self) {
        let State {
            id,
            on_entry_blocks,
            on_exit_blocks,
            initial_transition_actions,
            transitions,
            ..
        } = state;
        let id: &'a str = id.as_str();
        (
            id,
            Self {
                on_entry_blocks,
                on_exit_blocks,
                initial_transition_actions,
                transitions,
            },
        )
    }

    /// The blocks of the state whose id is `id`, with `histories`, the
    /// blocks of the default transitions of the `<history>`s it holds, in
    /// their place.
    fn blocks(self, id: &'a str, histories: Vec<ContentBlockMut<'a>>) -> Vec<ContentBlockMut<'a>> {
        let Self {
            on_entry_blocks,
            on_exit_blocks,
            initial_transition_actions,
            transitions,
        } = self;
        let mut blocks = Vec::new();
        for (index, actions) in on_entry_blocks.iter_mut().enumerate() {
            blocks.push(ContentBlockMut {
                state: id,
                site: ContentSite::Entry(index),
                content: BlockContentMut::Actions(actions),
            });
        }
        for (index, actions) in on_exit_blocks.iter_mut().enumerate() {
            blocks.push(ContentBlockMut {
                state: id,
                site: ContentSite::Exit(index),
                content: BlockContentMut::Actions(actions),
            });
        }
        blocks.push(ContentBlockMut {
            state: id,
            site: ContentSite::Initial,
            content: BlockContentMut::Actions(initial_transition_actions),
        });
        blocks.extend(histories);
        for (index, transition) in transitions.iter_mut().enumerate() {
            blocks.push(ContentBlockMut {
                state: id,
                site: ContentSite::Transition(index),
                content: BlockContentMut::Transition(transition),
            });
        }
        blocks
    }
}

impl State {
    /// True iff the state declares any [`Invoke::Scxml`] (a W3C static
    /// SCXML-session invoke). Equivalent to iterating `invokes` and matching
    /// on the variant; kept as a method so call sites read at the intent
    /// level ("does this state spawn a child SCXML session?") rather than
    /// re-spelling the discriminator each time.
    pub fn has_scxml_invoke(&self) -> bool {
        self.invokes.iter().any(|i| matches!(i, Invoke::Scxml(_)))
    }
    /// True iff the state declares any [`Invoke::Hybrid`] (SCXML session
    /// whose target is resolved at runtime via `srcexpr`/`contentexpr`).
    pub fn has_hybrid_invoke(&self) -> bool {
        self.invokes.iter().any(|i| matches!(i, Invoke::Hybrid(_)))
    }
    /// True iff the state declares any [`Invoke::MeshRpc`] (SCE_MESH.md §9.5
    /// short-lived RPC invoke). Used by codegen to decide whether the state
    /// needs onentry / onexit hooks that fire into the generated transport
    /// router's `performMeshInvoke` / `performMeshCancel` callbacks.
    pub fn has_mesh_rpc_invoke(&self) -> bool {
        self.invokes.iter().any(|i| matches!(i, Invoke::MeshRpc(_)))
    }
    /// True iff the state declares any [`Invoke::Unsupported`]
    /// (§scxml-6.4.1 unsupported `type`). Used by codegen to decide
    /// whether the state's entry chain must defer a pending invoke whose
    /// only effect is the spec-mandated `error.execution` raise.
    pub fn has_unsupported_invoke(&self) -> bool {
        self.invokes
            .iter()
            .any(|i| matches!(i, Invoke::Unsupported(_)))
    }
    /// Iterate over the static-SCXML invoke payloads on this state.
    pub fn iter_scxml_invokes(&self) -> impl Iterator<Item = &ScxmlInvokeInfo> {
        self.invokes.iter().filter_map(|i| match i {
            Invoke::Scxml(info) => Some(info),
            _ => None,
        })
    }
    /// Iterate over the hybrid-SCXML invoke payloads on this state.
    pub fn iter_hybrid_invokes(&self) -> impl Iterator<Item = &HybridInvokeInfo> {
        self.invokes.iter().filter_map(|i| match i {
            Invoke::Hybrid(info) => Some(info),
            _ => None,
        })
    }
}

impl SCXMLModel {
    /// The tables of the document a store may keep by their rows
    /// ([`Self::is_row_table`]), in declaration order.
    pub fn row_tables(&self) -> impl Iterator<Item = &Variable> {
        self.variables.iter().filter(|var| self.is_row_table(var))
    }

    /// Whether a store may keep `var` by its rows (docs/adr/0249, D1): it is a table
    /// ([`Variable::is_table`]) none of whose rows holds a reference to a blob. The
    /// write that keeps a checkpoint names every blob the state reaches
    /// (docs/adr/0153, D4), and what moved in a table does not say which those are.
    pub fn is_row_table(&self, var: &Variable) -> bool {
        var.is_table()
            && !crate::forge::value_path::variable_place(var).is_some_and(|place| {
                crate::forge::blob_ref::reaches(&self.imported_type_scope, &place.ty)
            })
    }

    /// The kind of document this model was read from: a `test-component`
    /// when it carries the test profile's declarations
    /// (docs/SCE_TEST_PROFILE.md §11.5), a statechart otherwise.
    pub fn kind(&self) -> crate::forge::model::ForgeKind {
        if self.test_component.is_some() {
            crate::forge::model::ForgeKind::TestComponent
        } else {
            crate::forge::model::ForgeKind::Statechart
        }
    }

    /// The enum a value the document holds is of, by the name a variable, a
    /// record's field or the payload's field names it by: the document's own
    /// import under that alias, or an enum a schema's field holds that the
    /// document does not import ([`Self::schema_enums`], docs/adr/0054).
    pub fn held_enum(&self, name: &str) -> Option<&crate::forge::model::EnumModel> {
        self.imported_enums
            .get(name)
            .or_else(|| self.schema_enums.get(name))
    }

    /// The record the machine holds under `name`: one the document imports, or
    /// one a schema it imports holds and it does not import itself
    /// ([`Self::schema_records`], docs/adr/0086, section 1.8).
    pub fn held_record(&self, name: &str) -> Option<&crate::forge::model::EventSchemaModel> {
        self.imported_records
            .get(name)
            .or_else(|| self.schema_records.get(name).map(|record| &record.schema))
    }

    /// Every record [`Self::held_record`] answers, by the name it answers it
    /// for: the imported ones, then the ones held through a schema.
    pub fn held_records(
        &self,
    ) -> impl Iterator<Item = (&str, &crate::forge::model::EventSchemaModel)> {
        self.imported_records
            .iter()
            .map(|(name, schema)| (name.as_str(), schema))
            .chain(
                self.schema_records
                    .iter()
                    .map(|(name, record)| (name.as_str(), &record.schema)),
            )
    }

    /// The alias this document imports the standard record `src` by: one of
    /// [`HOST_HANDLE_END_SRC`] and [`SLOT_INDEX_SRC`], which a document that
    /// declares a kind of host handle imports whether its text does or not
    /// (docs/adr/0111, D3). `None` where it imports neither.
    pub fn host_handle_record(&self, src: &str) -> Option<&str> {
        self.forge_imports
            .iter()
            .find(|import| {
                import.kind == crate::forge::model::ForgeKind::EventSchema && import.src == src
            })
            .map(|import| import.alias.as_str())
    }

    /// The kind of host handle whose end `event` is, by its position in
    /// [`Self::host_handles`]: the kind whose `released` or `delivery-ended`
    /// it is (docs/adr/0111, D3). No two kinds name one event, which the parser
    /// refuses.
    pub fn host_handle_ended_by(&self, event: &str) -> Option<usize> {
        self.host_handles
            .iter()
            .position(|kind| kind.end_events().any(|end| end == event))
    }

    /// The position in [`Self::link_kinds`] of the link the document imports
    /// as `alias` (docs/adr/0111, D1).
    pub fn link_kind(&self, alias: &str) -> Option<usize> {
        self.link_kinds.iter().position(|kind| kind.alias == alias)
    }

    /// Every variable of a link's handle type, document-wide and in each
    /// state's datamodel, with the alias of the link it holds a handle of
    /// (docs/adr/0111, D1).
    pub fn link_variables(&self) -> impl Iterator<Item = (&Variable, &str)> {
        self.variables
            .iter()
            .chain(
                self.states
                    .values()
                    .flat_map(|state| state.datamodel.iter()),
            )
            .filter_map(|var| var.link.as_deref().map(|alias| (var, alias)))
    }

    /// The position in [`Self::link_kinds`] of the kind whose handle `event`
    /// carries in its data, the record `opened`: a dial's `done.invoke.<id>`,
    /// or a kind's `opened` (docs/adr/0111, D1).
    pub fn link_opened_by(&self, event: &str) -> Option<usize> {
        if let Some(kind) = self
            .link_kinds
            .iter()
            .position(|kind| kind.opened.as_deref() == Some(event))
        {
            return Some(kind);
        }
        let id = event.strip_prefix(crate::forge::link_dial::DONE_PREFIX)?;
        self.link_dials()
            .find(|(info, _)| info.base.invoke_id == id)
            .and_then(|(_, dial)| self.link_kind(&dial.link))
    }

    /// The position in [`Self::link_kinds`] of the kind that names its
    /// listeners and whose host's open of an instance is posted as `event`,
    /// with the listener the instance came in on beside the record `opened`
    /// (docs/adr/0111, D1, as amended 2026-12-08).
    pub fn link_accepted_by(&self, event: &str) -> Option<usize> {
        self.link_kinds
            .iter()
            .position(|kind| !kind.listeners.is_empty() && kind.opened.as_deref() == Some(event))
    }

    /// The position in [`Self::link_kinds`] of the kind whose handle `event`
    /// carries in its data as `link`: a kind whose handle event it is
    /// ([`Self::link_opened_by`]), or one whose coupling raises it, for a row,
    /// for a refusal or for its backpressure (docs/adr/0111, D1 and D2).
    pub fn link_carried_by(&self, event: &str) -> Option<usize> {
        self.link_opened_by(event)
            .or_else(|| self.link_raised_by(event))
    }

    /// The position in [`Self::link_kinds`] of the kind whose coupling raises
    /// `event` ([`LinkKind::raised_events`]): a row of the link raises it, the
    /// link posts its refusals as it, or the link signals its backpressure by
    /// it (docs/adr/0111, D2). The link's pump hands on what a row's event and
    /// a refusal are made of, the machine counts what a signal tells, and the
    /// machine's coupling makes the record of each.
    pub fn link_raised_by(&self, event: &str) -> Option<usize> {
        self.link_kinds
            .iter()
            .position(|kind| kind.raised_events().any(|raised| raised == event))
    }

    /// Whether a row of a link kind the document imports raises `event`
    /// (docs/adr/0111, D1): the link's pump hands on the value the row
    /// carries.
    pub fn is_link_row(&self, event: &str) -> bool {
        self.link_kinds
            .iter()
            .any(|kind| kind.rows.iter().any(|row| row == event))
    }

    /// The position in [`Self::link_kinds`] of the kind whose refusals are
    /// posted as `event` (docs/adr/0111, D2).
    pub fn link_refused_by(&self, event: &str) -> Option<usize> {
        self.link_kinds
            .iter()
            .position(|kind| kind.refused.as_deref() == Some(event))
    }

    /// The position in [`Self::link_kinds`] of the kind that signals its
    /// backpressure by `event` (docs/adr/0111, D2): the machine itself posts
    /// it, with how many events of an instance's rows its inbox had no room
    /// for.
    pub fn link_signalled_by(&self, event: &str) -> Option<usize> {
        self.link_kinds
            .iter()
            .position(|kind| kind.backpressure_event.as_deref() == Some(event))
    }

    /// Whether `event` is one the link table posts and no other producer may:
    /// a dial's completion or failure, a kind's `opened` or `closed`, or an
    /// event a kind's coupling raises, for a row, for a refusal or for its
    /// backpressure, which carries the handle of the instance it came from
    /// (docs/adr/0111, D1 and D2). None has a typed inject seam.
    pub fn is_link_table_event(&self, event: &str) -> bool {
        if self.link_raised_by(event).is_some()
            || self
                .link_kinds
                .iter()
                .any(|kind| kind.table_events().any(|posted| posted == event))
        {
            return true;
        }
        self.link_dials().any(|(info, _)| {
            let id = info.base.invoke_id.as_str();
            event
                .strip_prefix(crate::forge::link_dial::DONE_PREFIX)
                .or_else(|| event.strip_prefix(crate::forge::link_dial::ERROR_PREFIX))
                == Some(id)
        })
    }

    /// Every `<invoke type="sce:link-dial">` of the document, in document
    /// order, with what it dials (docs/adr/0111, D1).
    pub fn link_dials(
        &self,
    ) -> impl Iterator<
        Item = (
            &UnsupportedInvokeInfo,
            &crate::forge::link_dial::LinkDialInvoke,
        ),
    > {
        crate::forge::standard_host::host_invokes(self)
            .filter_map(|info| info.link_dial.as_deref().map(|dial| (info, dial)))
    }

    /// Every variable of a host handle's type, document-wide and in each
    /// state's datamodel, with the kind it holds (docs/adr/0111, D3).
    pub fn host_handle_variables(&self) -> impl Iterator<Item = (&Variable, &str)> {
        self.variables
            .iter()
            .chain(
                self.states
                    .values()
                    .flat_map(|state| state.datamodel.iter()),
            )
            .filter_map(|var| var.host_handle.as_deref().map(|kind| (var, kind)))
    }

    /// Every enum [`Self::held_enum`] answers, by the name it answers it for.
    pub fn held_enums(&self) -> std::collections::BTreeMap<String, crate::forge::model::EnumModel> {
        crate::forge::event_schema_check::held_enums(&self.imported_enums, &self.schema_enums)
    }

    /// Whether the machine holds the done data of its `<final>`s outside a
    /// script engine (§scxml-5.5): it has a `<donedata>` and no engine to keep
    /// what it produces in.
    ///
    /// Under every data model such a machine's done data was finished at
    /// build time or computed natively: inline text that is no expression of
    /// the document ([`crate::inline_content::inline_content_reading`], which costs no
    /// engine, [`crate::script_engine_analyzer`]), or under `sce-static` the
    /// pairs and values the lowering wrote ([`DoneData::native_content_value`]). The
    /// C11 backend writes it into a buffer the machine holds, which a compound
    /// final's done event is built from and its `_done_data_wire` answers.
    pub fn holds_done_data_outside_engine(&self) -> bool {
        !self.needs_script_engine
            && self
                .states
                .values()
                .any(|state| state.is_final && state.donedata.is_some())
    }

    /// Whether a top-level `<final>` of the machine carries a `<donedata>`,
    /// whose data the done event that ends the session carries to the session
    /// that invoked it (§scxml-6.4, `done.invoke`). A parent asks a child for it
    /// through one accessor, wherever the child holds it
    /// ([`Self::holds_done_data_outside_engine`]).
    pub fn ends_with_done_data(&self) -> bool {
        self.states
            .values()
            .any(|state| state.is_final && state.parent.is_none() && state.donedata.is_some())
    }

    /// Each imported event schema, by event, as a reader that holds one entry
    /// per field reads it ([`crate::forge::model::EventSchemaModel::entry_schema`]).
    ///
    /// A schema with a field that is a list, a record or an optional over
    /// either is not among them: every use of such a schema that would read
    /// its fields one entry at a time (its data read, the event sent, a
    /// host-run invocation's request or result) is refused by name where the
    /// document is parsed
    /// ([`crate::forge::event_schema_check::check_composed_uses`]), so a
    /// reader of this view never meets the event of one as if it carried no
    /// schema.
    pub fn entry_event_schemas(
        &self,
    ) -> std::collections::BTreeMap<String, crate::forge::model::EntrySchema> {
        crate::forge::model::entry_views(&self.imported_event_schemas)
    }

    /// For each `test-template` a receive branch of a test component matches
    /// with, the event of the record the template is of, which is the event
    /// name a message of that record travels under (docs/SCE_TEST_PROFILE.md
    /// §11.5, a send): what [`Transition::payload_event`] reads. A template
    /// whose record the component does not import is not here, and a branch
    /// that matches with it reads no message
    /// ([`crate::test_component::rules::read_imports`]).
    pub fn received_events(&self) -> std::collections::BTreeMap<String, String> {
        self.received_records
            .iter()
            .filter_map(|(template, record)| {
                self.imported_records
                    .get(record)
                    .map(|schema| (template.clone(), schema.event_name.clone()))
            })
            .collect()
    }

    /// Each imported record, by alias, as a reader that holds one entry per
    /// field reads it, as [`Self::entry_event_schemas`] gives the schemas by
    /// event: a record whose schema holds a composition is not among them, and
    /// every variable that names one is refused by name where the document is
    /// parsed ([`crate::forge::event_schema_check::check_composed_uses`]).
    pub fn entry_records(
        &self,
    ) -> std::collections::BTreeMap<String, crate::forge::model::EntrySchema> {
        crate::forge::model::entry_views(&self.imported_records)
    }

    /// Each imported record, by alias, with the fields of one entry it holds
    /// ([`crate::forge::model::EventSchemaModel::given_fields`]), whatever else
    /// it holds: a record whose schema holds a composition is among them, with
    /// its fields of one entry. What a write of a field of a record variable is
    /// held to, a record variable being one whatever its schema's fields hold;
    /// a field that holds a composition is read through the record's type
    /// instead. For a record of entries this is [`Self::entry_records`]' view.
    pub fn given_records(
        &self,
    ) -> std::collections::BTreeMap<String, crate::forge::model::EntrySchema> {
        self.imported_records
            .iter()
            .map(|(alias, schema)| (alias.clone(), schema.given_fields()))
            .collect()
    }

    /// Every block of executable content the document holds, each once:
    /// state by state in id order, each state's `<onentry>`s, its
    /// `<onexit>`s, its `<initial>` content, the default transition of each
    /// `<history>` it holds by the history's id, then its transitions in
    /// document order. A history whose parent is no state comes after every
    /// state, so no content is left out of the walk.
    ///
    /// The one definition of where a document's executable content sits, as
    /// [`Action::nested_blocks`] is of what an action nests: a pass that asks
    /// which actions the document carries walks this and [`Action::walk`]
    /// rather than listing the fields itself, and a site added here reaches
    /// every pass. A history's default transition is held once, in
    /// [`Self::history_states`], whether the history is its parent's initial
    /// child or a transition's target.
    ///
    /// `<finalize>` is absent: it is content of an `<invoke>`, run with an
    /// event of the invoked child rather than at any of these sites, and its
    /// actions are on the invoke ([`ScxmlInvokeInfo::finalize_actions`]).
    pub fn content_blocks(&self) -> Vec<ContentBlock<'_>> {
        content_blocks(&self.states, &self.history_states)
    }

    /// [`Self::content_blocks`] in the order the states that hold them are
    /// written ([`State::document_order`]), each state's blocks in the order
    /// [`Self::content_blocks`] gives them: for a pass that reports the first
    /// block it refuses, which a reader looks for from the top of the document.
    pub fn content_blocks_in_document_order(&self) -> Vec<ContentBlock<'_>> {
        let mut blocks = self.content_blocks();
        blocks.sort_by_key(|block| {
            self.states
                .get(block.state)
                .map_or(u32::MAX, |state| state.document_order)
        });
        blocks
    }

    /// [`Self::content_blocks`], for a pass that rewrites what it finds.
    pub fn content_blocks_mut(&mut self) -> Vec<ContentBlockMut<'_>> {
        content_blocks_mut(&mut self.states, &mut self.history_states)
    }

    /// `change` of every child this document carries whose machine a run that
    /// generates it writes ([`ScxmlInvokeInfo::carries_a_child_written_with_its_parent`]),
    /// at any depth, a child before the children it starts, each with the name of its
    /// machine; up to the first refusal.
    pub fn change_written_children<E>(
        &mut self,
        change: &impl Fn(&str, &mut SCXMLModel) -> Result<(), E>,
    ) -> Result<(), E> {
        for invoke in self
            .states
            .values_mut()
            .flat_map(|state| &mut state.invokes)
        {
            let info = match invoke {
                Invoke::Scxml(info) if info.carries_a_child_written_with_its_parent() => info,
                Invoke::Scxml(_)
                | Invoke::Hybrid(_)
                | Invoke::MeshRpc(_)
                | Invoke::Unsupported(_) => continue,
            };
            if let Some(child) = info.inline_child.as_deref_mut() {
                change(&info.common.child_name, child)?;
                child.change_written_children(change)?;
            }
        }
        Ok(())
    }

    /// What each child a machine of this document can start holds on its stack
    /// ([`InvokeSessionCommon::child_stands`]), a candidate of a hybrid `<invoke>` among
    /// them, for a pass that tells a deployment's choices to it.
    pub fn children_stands_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::forge::stack_sum::Stands> {
        self.states
            .values_mut()
            .flat_map(|state| &mut state.invokes)
            .flat_map(|invoke| match invoke {
                Invoke::Scxml(info) => info.common.child_stands.iter_mut().collect(),
                Invoke::Hybrid(info) => info
                    .candidates
                    .iter_mut()
                    .filter_map(|candidate| candidate.child_stands.as_mut())
                    .collect(),
                Invoke::MeshRpc(_) | Invoke::Unsupported(_) => Vec::new(),
            })
            .map(Box::as_mut)
    }

    /// Whether an expression of this document reads the dotted `path`, such as
    /// `_event.origin` ([`reads_path_in`]): a condition of a transition, of an
    /// `<if>` or of an `<elseif>`, or an expression or a location of a
    /// statement, the `sce:answers`, `sce:origin` and `sce:version` of a `<send>`
    /// included. The one walk a pass asks which member of `_event` a document
    /// reads by, so a lane that holds none of it refuses exactly the document
    /// that reads it.
    pub fn reads_path(&self, path: &str) -> bool {
        let conditions = self
            .states
            .values()
            .flat_map(|state| &state.transitions)
            .any(|transition| reads_path_in(&transition.cond, path));
        if conditions {
            return true;
        }
        let mut found = false;
        for block in self.content_blocks() {
            for action in block.actions() {
                action.walk(&mut |a| {
                    let params = a
                        .params
                        .iter()
                        .flat_map(|param| [param.expr.as_str(), param.location.as_str()]);
                    let written = [
                        a.expr.as_str(),
                        a.location.as_str(),
                        a.target.as_str(),
                        a.targetexpr.as_str(),
                        a.cond.as_str(),
                        a.content.as_str(),
                        a.contentexpr.as_str(),
                        a.eventexpr.as_str(),
                        a.namelist.as_str(),
                        a.typeexpr.as_str(),
                        a.idlocation.as_str(),
                        a.answers.as_str(),
                        a.observed_origin.as_str(),
                        a.observed_version.as_str(),
                    ];
                    found |= written
                        .into_iter()
                        .chain(params)
                        .any(|text| reads_path_in(text, path))
                        || a.branch_conditions()
                            .any(|branch| reads_path_in(&branch.cond, path));
                });
            }
        }
        found
    }

    /// Every `<send>` written in the document, each with the state whose
    /// executable content carries it — wherever that content sits, nested in
    /// an `<if>` or a `<foreach>` included, and in a `<history>`'s default
    /// transition, which belongs to the history's parent
    /// ([`Self::content_blocks`]).
    ///
    /// One definition of "which sends does this document make", so the
    /// analyzers that ask it (a send to the parent, a delayed send a saved
    /// state cannot carry) read the same walk instead of each listing the
    /// places a send can be. Each written send comes back once.
    pub fn sends(&self) -> Vec<(&str, &Action)> {
        let mut sends = Vec::new();
        for block in self.content_blocks() {
            for action in block.actions() {
                action.walk(&mut |a| {
                    if a.action_type == "send" {
                        sends.push((block.state, a));
                    }
                });
            }
        }
        sends
    }

    /// The first child session the document can start in this process, by
    /// `<invoke type="scxml">` with its document or as a candidate of a hybrid
    /// one, that `of_child` or, for a candidate, `of_candidate` answers
    /// something of, in document order of its states: what it answered, the
    /// child's name and where the `<invoke>` stands.
    ///
    /// One definition of "the children a document starts itself", for the
    /// passes that ask what the parse recorded of each: the facts a child says
    /// ([`InvokeSessionCommon::child_says_facts`]), the position it reads, the
    /// persons it says stand no more.
    pub fn first_local_child<T>(
        &self,
        of_child: impl Fn(&InvokeSessionCommon) -> Option<T>,
        of_candidate: impl Fn(&InvokeCandidate) -> Option<T>,
    ) -> Option<LocalChild<T>> {
        let mut states: Vec<_> = self.states.values().collect();
        states.sort_by_key(|state| state.document_order);
        states
            .into_iter()
            .flat_map(|state| &state.invokes)
            .find_map(|invoke| {
                let (common, candidates): (_, &[InvokeCandidate]) = match invoke {
                    Invoke::Scxml(info) => (&info.common, &[]),
                    Invoke::Hybrid(info) => (&info.common, &info.candidates),
                    Invoke::MeshRpc(_) | Invoke::Unsupported(_) => return None,
                };
                let (child, said) = match of_child(common) {
                    Some(said) => (common.child_name.clone(), said),
                    None => candidates.iter().find_map(|candidate| {
                        Some((candidate.stem.clone(), of_candidate(candidate)?))
                    })?,
                };
                Some(LocalChild {
                    child,
                    said,
                    at: common.base.source_location.clone(),
                })
            })
    }

    /// True iff any state declares a static [`Invoke::Scxml`]. The
    /// True iff any state in the model declares any `<invoke>` of any kind
    /// ([`Invoke::Scxml`], [`Invoke::Hybrid`], or [`Invoke::MeshRpc`]).
    /// Replaces the legacy `has_invoke: bool` field.
    pub fn has_invoke(&self) -> bool {
        self.states.values().any(|s| !s.invokes.is_empty())
    }
    /// True iff any state in the model declares a static [`Invoke::Scxml`].
    /// Computed from states — no cached flag duplicates the truth.
    pub fn has_scxml_invoke(&self) -> bool {
        self.states.values().any(|s| s.has_scxml_invoke())
    }
    /// True iff any `<invoke type="scxml">` in the model carries a
    /// `namelist` attribute.
    ///
    /// §scxml-6.4.1 gives `namelist` on `<invoke>` the same reading it has
    /// on `<send>` — a list of data-model locations read in the invoking
    /// session — so a document carrying one needs the namelist helper
    /// declared whether or not it also sends anything. A mesh-rpc invoke
    /// carries no namelist field; every other variant does.
    pub fn has_invoke_namelist(&self) -> bool {
        self.states.values().any(|s| {
            s.invokes.iter().any(|i| match i {
                Invoke::Scxml(si) => !si.namelist.is_empty(),
                Invoke::Hybrid(hi) => !hi.namelist.is_empty(),
                // Read when a host that runs the type starts it; asked before
                // the host's declaration is applied, so every one counts.
                Invoke::Unsupported(ui) => !ui.namelist.is_empty(),
                _ => false,
            })
        })
    }
    /// True iff any state in the model declares a hybrid [`Invoke::Hybrid`].
    /// Replaces the legacy `has_hybrid_invoke: bool` field.
    pub fn has_hybrid_invoke(&self) -> bool {
        self.states.values().any(|s| s.has_hybrid_invoke())
    }
    /// True iff any state in the model declares a mesh-rpc [`Invoke::MeshRpc`].
    /// Computed from states — see [`State::has_mesh_rpc_invoke`].
    pub fn has_mesh_rpc_invoke(&self) -> bool {
        self.states.values().any(|s| s.has_mesh_rpc_invoke())
    }
    /// True iff any child this machine builds with a host states a duty
    /// (docs/adr/0038): an `<invoke type="scxml">` whose child does, or a
    /// candidate of a hybrid `<invoke>` that does. Such a machine holds the
    /// caller's statement that a simulated host is meant, to pass it to the
    /// child it builds, even when it states no duty itself.
    pub fn any_child_states_duties(&self) -> bool {
        self.states.values().any(|s| {
            s.iter_scxml_invokes()
                .any(|i| i.common.child_declares_host_duties)
                || s.iter_hybrid_invokes()
                    .any(|h| h.candidates.iter().any(|c| c.child_declares_host_duties))
        })
    }
    /// True iff a host must drive this machine with the runtime's
    /// `tick()` rather than `step()`.
    ///
    /// `tick()` carries two mechanisms `step()` does not: it drains the
    /// §scxml-6.2 delayed-send scheduler, and it ticks invoked child
    /// sessions. Either one alone makes it mandatory, which is why this
    /// is a union rather than the scheduler flag on its own — a parent
    /// that schedules nothing still reaches its child's queue only
    /// through `tick_children`.
    ///
    /// The two terms are the same conditions codegen already gates on:
    /// the analyzer sets [`Self::needs_event_scheduler`] from `<send
    /// delay>` / `<cancel>`, and the emitted policy declares
    /// `HAS_CHILD_TICK` for session-bearing invokes (`scxml` / `hybrid`
    /// — a mesh-rpc or unsupported-type invoke has no child engine to
    /// tick). Stated once here so the manifest's answer and the emitted
    /// code cannot disagree about which entry point the machine needs.
    pub fn needs_event_scheduler_driving(&self) -> bool {
        self.needs_event_scheduler.unwrap_or(false)
            || self.has_scxml_invoke()
            || self.has_hybrid_invoke()
    }

    /// Where the author wrote `location`, a position this model recorded
    /// against its expanded text, spelled as a diagnostic spells it: in the
    /// fragment it was spliced from, or in the document under the label its
    /// caller named. It is the move every refusal takes on its way out
    /// ([`AuthoredPositions::authored`]), made for records that are not
    /// refusals — the manifest's causes, which promise the anchor a
    /// diagnostic carries.
    ///
    /// ⚠ The causes carried the model's own label, the file's basename,
    /// and rows of the expanded text until 2026-09-24: a guard written in
    /// an XInclude fragment was placed at the including file's closing tag.
    pub fn authored_location(&self, location: &SourceLocation) -> SourceLocation {
        match &self.authored_positions {
            Some(positions) => positions.authored_location(location),
            None => location.clone(),
        }
    }

    /// The position of the `index`-th transition of `state` in the document
    /// as written ([`Self::document_positions`]): its own in a parse of the
    /// document, and in a variant of a state the document does not write.
    pub fn transition_position(&self, state: &str, index: usize) -> usize {
        match self
            .document_positions
            .as_ref()
            .and_then(|positions| positions.transitions.get(state))
        {
            Some(list) => *list
                .get(index)
                .expect("a variant's positions list every transition of a state it lists"),
            None => index,
        }
    }

    /// The position in the document as written of the `index`-th block of
    /// `state`'s `<onentry>` blocks (`<onexit>` when `exit`) and of its
    /// `action`-th action, as [`Self::transition_position`] answers for a
    /// transition.
    pub fn block_action_position(
        &self,
        exit: bool,
        state: &str,
        block: usize,
        action: usize,
    ) -> (usize, usize) {
        match self.document_positions.as_ref().and_then(|positions| {
            if exit {
                positions.on_exit.get(state)
            } else {
                positions.on_entry.get(state)
            }
        }) {
            Some(blocks) => {
                let at = blocks
                    .get(block)
                    .expect("a variant's positions list every block of a state it lists");
                let action = *at
                    .actions
                    .get(action)
                    .expect("a variant's positions list every action of a block");
                (at.block, action)
            }
            None => (block, action),
        }
    }

    /// Where the author wrote `location`, spelled as an ARTIFACT spells a
    /// file — its basename (`SCE_ERROR_CONTRACT.md` §2.2) — for a position
    /// this model recorded against its expanded text.
    ///
    /// Moved only where an expansion spliced text: a document nothing
    /// expanded keeps every location byte for byte, so no artifact built
    /// from one moves. [`Self::authored_location`] answers the same
    /// question for a diagnostic, which names the file as its caller did.
    ///
    /// ⚠ The sourcemap carried the expanded text's rows until 2026-09-24:
    /// a state an `<xi:include>` spliced in was recorded in the including
    /// file at the row the splice put it on, and a state after the include
    /// several rows past its own.
    pub fn artifact_location(&self, location: &SourceLocation) -> SourceLocation {
        match &self.authored_positions {
            Some(positions) => positions.artifact_location(location),
            None => location.clone(),
        }
    }

    /// The position this model records that an artifact spells as `artifact`
    /// ([`Self::artifact_location`]): the way back from what a backend rendered
    /// off its copy ([`Self::into_artifact_coordinates`]) to where a refusal is
    /// placed.
    pub fn recorded_location(&self, artifact: &SourceLocation) -> Option<SourceLocation> {
        let mut found = None;
        self.clone().for_each_source_location_mut(&mut |location| {
            if found.is_none() && self.artifact_location(location) == *artifact {
                found = Some(location.clone());
            }
        });
        found
    }

    /// Where a refusal of content that goes too deep is placed, in every
    /// language: at the element whose content no longer fits.
    ///
    /// `at` is where the action stands, by this model, whose code goes past what
    /// can be read, and `elseif` which `<elseif>` of it that code is of, from one.
    /// A chain goes too deep at an `<elseif>`, which is then the element. An
    /// action that holds content is it itself, and one that holds none, an
    /// `<assign>` say, is content of the element it stands in.
    pub fn too_deep_at(&self, at: &SourceLocation, elseif: usize) -> Option<SourceLocation> {
        let blocks = self.content_blocks();
        let mut outermost = blocks.iter().flat_map(|block| block.actions());
        let element = outermost.find_map(|action| action.too_deep_at(at, elseif, None));
        element.cloned()
    }

    /// Move every position this model carries to where it was written,
    /// spelled as an artifact spells it ([`Self::artifact_location`]), and
    /// drop [`Self::authored_positions`] — the coordinate system those
    /// positions no longer live in.
    ///
    /// For the copy a backend renders from: its templates stamp positions
    /// into the artifact (the SCE-MAP markers, `#line` directives) and read
    /// them off the model as they are. Dropping the map keeps the copy
    /// self-consistent, so a later reader of it cannot move a position a
    /// second time. The parsed model keeps its expanded coordinates, which
    /// every refusal is still placed through.
    ///
    /// ⚠ The markers carried the expanded text's rows until 2026-09-24: a
    /// state an `<xi:include>` spliced in was marked in the including file
    /// at the row the splice put it on.
    pub fn into_artifact_coordinates(&mut self) {
        let Some(positions) = self.authored_positions.take() else {
            return;
        };
        self.for_each_source_location_mut(&mut |location| {
            *location = positions.artifact_location(location);
        });
    }

    /// Visit every position this model carries, however deep — the set
    /// [`Self::into_artifact_coordinates`] moves. A field holding a
    /// position that is not reached here keeps the expanded text's row
    /// in every artifact rendered from the model.
    fn for_each_source_location_mut(&mut self, visit: &mut dyn FnMut(&mut SourceLocation)) {
        visit_optional(&mut self.source_location, visit);
        visit_optional(&mut self.http_send_location, visit);
        for variable in self
            .variables
            .iter_mut()
            .chain(self.readable_variables.iter_mut())
        {
            visit_optional(&mut variable.source_location, visit);
        }
        for driver in &mut self.driver_refs {
            visit_optional(&mut driver.source_location, visit);
        }
        visit_action_locations(&mut self.global_scripts, visit);
        for invoke in &mut self.invokes {
            visit_invoke_locations(invoke.base_mut(), visit);
        }
        for state in self.states.values_mut() {
            visit_optional(&mut state.source_location, visit);
            visit_marker_locations(&mut state.unresolved, visit);
            for transition in &mut state.transitions {
                visit_optional(&mut transition.source_location, visit);
                visit_marker_locations(&mut transition.unresolved, visit);
            }
            for variable in &mut state.datamodel {
                visit_optional(&mut variable.source_location, visit);
            }
            for invoke in &mut state.invokes {
                visit_invoke_locations(invoke.base_mut(), visit);
            }
            if let Some(donedata) = &mut state.donedata {
                visit_optional(&mut donedata.content_location, visit);
                for param in &mut donedata.params {
                    visit_optional(&mut param.source_location, visit);
                }
            }
        }
        for history in self.history_states.values_mut() {
            visit_optional(&mut history.source_location, visit);
        }
        for mut block in self.content_blocks_mut() {
            visit_action_locations(block.actions(), visit);
        }
    }

    /// The script-engine causes as a manifest carries them, each placed at
    /// [`Self::authored_location`].
    pub fn script_engine_cause_records(
        &self,
    ) -> Vec<crate::script_engine_analyzer::ScriptEngineCauseRecord> {
        self.script_engine_causes
            .iter()
            .map(|cause| {
                let mut record = cause.to_wire();
                record.location = record
                    .location
                    .as_ref()
                    .map(|at| self.authored_location(at));
                record
            })
            .collect()
    }

    /// The host-processor causes as a manifest carries them, each placed at
    /// [`Self::authored_location`].
    pub fn host_processor_cause_records(
        &self,
    ) -> Vec<crate::host_processor_analyzer::HostProcessorCauseRecord> {
        self.host_processor_causes
            .iter()
            .map(|cause| {
                let mut record = cause.to_wire();
                record.location = record
                    .location
                    .as_ref()
                    .map(|at| self.authored_location(at));
                record
            })
            .collect()
    }
    /// True iff any state in the model declares an [`Invoke::Unsupported`]
    /// (§scxml-6.4.1 unsupported `type`). Drives the analyzer's
    /// `error.execution` event registration so `Event::Error_execution`
    /// resolves in the generated enum whether or not the author wrote a
    /// handler for it.
    pub fn has_unsupported_invoke(&self) -> bool {
        self.states.values().any(|s| s.has_unsupported_invoke())
    }
    /// Iterate every static-SCXML invoke across all states in document order.
    /// Replaces the legacy flat `model.static_invokes` read by the codegen
    /// layer and sce_codegen binary.
    pub fn iter_scxml_invokes(&self) -> impl Iterator<Item = &ScxmlInvokeInfo> {
        let mut ordered: Vec<&State> = self.states.values().collect();
        ordered.sort_by_key(|s| s.document_order);
        ordered.into_iter().flat_map(|s| s.iter_scxml_invokes())
    }
    /// Every static-SCXML invoke whose child's document is carried on it
    /// ([`ScxmlInvokeInfo::inline_child`]: written in-line, or a standard
    /// statechart named by `src`), at any depth: this document's in document
    /// order, each followed by those below its child, so a child comes before
    /// the children it starts in turn.
    ///
    /// Each is a machine of the run that generates this document. Its name is
    /// the name of the machine that starts it joined to its invoke id
    /// (`<parent>__sce_synth_invoke__<id>`, SCE_MESH.md §9.6.6), so a child's
    /// child is `<parent>__sce_synth_invoke__<id>__sce_synth_invoke__<id>` and
    /// the names of one document's children differ at every depth.
    pub fn inline_child_invokes(&self) -> Vec<&ScxmlInvokeInfo> {
        self.carried_invokes_with(&(), |_, _| Some(()))
            .into_iter()
            .map(|(invoke, _)| invoke)
            .collect()
    }
    /// [`Self::inline_child_invokes`], each with the place its author wrote
    /// the child it carries ([`CarriedOrigin`]). The one answer every reader
    /// that places a record raised against a carried child asks, at any
    /// depth: the gate a document is asked
    /// (`analyzer::can_generate_carried_children`), the judgement of a
    /// declared transition function (`crate::transition_function_findings`),
    /// and the preparation every route writes a child through
    /// (`crate::carried_children`).
    pub fn carried_origins(&self) -> Vec<(&ScxmlInvokeInfo, CarriedOrigin)> {
        self.carried_invokes_with(&CarriedOrigin::of_document(self), |origin, invoke| {
            origin.of_child(invoke)
        })
    }
    /// [`Self::carried_origins`] of the children whose machines a run that
    /// generates this document writes: every one but a child a deploy placed
    /// on another partition, and the children below it
    /// ([`ScxmlInvokeInfo::carries_a_child_written_with_its_parent`]).
    pub fn written_carried_origins(&self) -> Vec<(&ScxmlInvokeInfo, CarriedOrigin)> {
        self.carried_invokes_with(&CarriedOrigin::of_document(self), |origin, invoke| {
            if invoke.carries_a_child_written_with_its_parent() {
                origin.of_child(invoke)
            } else {
                None
            }
        })
    }
    /// The invokes of the in-line children whose documents a run that
    /// generates this document writes: every child whose machine it writes
    /// ([`Self::written_carried_origins`]), and every child a deploy placed
    /// on another partition that this document, or one of those children,
    /// starts directly, whose document the run of that partition generates
    /// from. A child below one placed on another partition is not among them:
    /// its document is written, with its machine, by the run of that
    /// partition, and written by both it had two producers.
    pub fn carried_documents_written(&self) -> Vec<&ScxmlInvokeInfo> {
        self.carried_invokes_with(&true, |&written_here, invoke| {
            if written_here {
                Some(invoke.carries_a_child_written_with_its_parent())
            } else {
                None
            }
        })
        .into_iter()
        .map(|(invoke, _)| invoke)
        .collect()
    }
    /// The walk [`Self::inline_child_invokes`] and [`Self::carried_origins`]
    /// take, carrying a value down it: each invoke is given what `descend`
    /// makes of the value the machine holding it was given (`from` for this
    /// document), in the order [`Self::inline_child_invokes`] gives. An
    /// invoke `descend` gives nothing is left out, and every invoke below its
    /// child with it.
    pub fn carried_invokes_with<'m, S, F>(
        &'m self,
        from: &S,
        mut descend: F,
    ) -> Vec<(&'m ScxmlInvokeInfo, S)>
    where
        F: FnMut(&S, &'m ScxmlInvokeInfo) -> Option<S>,
    {
        let mut out = Vec::new();
        self.collect_carried_invokes(from, &mut descend, &mut out);
        out
    }
    /// [`Self::carried_invokes_with`], appending to `out`.
    fn collect_carried_invokes<'m, S, F>(
        &'m self,
        from: &S,
        descend: &mut F,
        out: &mut Vec<(&'m ScxmlInvokeInfo, S)>,
    ) where
        F: FnMut(&S, &'m ScxmlInvokeInfo) -> Option<S>,
    {
        for invoke in self.iter_scxml_invokes() {
            let Some(child) = invoke.inline_child.as_deref() else {
                continue;
            };
            let Some(given) = descend(from, invoke) else {
                continue;
            };
            let mut below = Vec::new();
            child.collect_carried_invokes(&given, descend, &mut below);
            out.push((invoke, given));
            out.append(&mut below);
        }
    }
    /// This document's model, followed by the model of each child
    /// [`Self::inline_child_invokes`] gives whose machine a run that generates
    /// this document writes
    /// ([`ScxmlInvokeInfo::carries_a_child_written_with_its_parent`]), in that
    /// order: every machine that run writes. A child each of them starts by a
    /// document it does not carry (`src`, a hybrid invoke's candidate or stub)
    /// is a child that run has to name and stage, whichever of them starts it.
    pub fn with_carried_descendants(&self) -> Vec<&SCXMLModel> {
        let written = self.carried_invokes_with(&(), |_, invoke| {
            invoke
                .carries_a_child_written_with_its_parent()
                .then_some(())
        });
        std::iter::once(self)
            .chain(
                written
                    .into_iter()
                    .filter_map(|(invoke, _)| invoke.inline_child.as_deref()),
            )
            .collect()
    }
    /// Iterate every hybrid-SCXML invoke across all states in document order.
    pub fn iter_hybrid_invokes(&self) -> impl Iterator<Item = &HybridInvokeInfo> {
        let mut ordered: Vec<&State> = self.states.values().collect();
        ordered.sort_by_key(|s| s.document_order);
        ordered.into_iter().flat_map(|s| s.iter_hybrid_invokes())
    }
    /// Rebuild the template-visible `invokes` field from the now-finalised
    /// per-state data. Called once at the end of parsing; subsequent
    /// mutations are not expected — state-level invokes are authoritative.
    pub fn refresh_invokes_view(&mut self) {
        let mut ordered: Vec<&State> = self.states.values().collect();
        ordered.sort_by_key(|s| s.document_order);
        self.invokes = ordered
            .into_iter()
            .flat_map(|s| s.invokes.iter().cloned())
            .collect();
    }

    /// §scxml-3.3 / §scxml-3.4: Resolve state ID to leaf by following initial attrs
    ///
    /// Each step goes to a descendant, so there are fewer of them than states.
    /// An `initial` that names no descendant is refused after the parse
    /// (`scxml_references`), and until then the count of the states
    /// is what ends the walk of one that leads back.
    pub fn resolve_to_leaf(&self, state_id: &str) -> String {
        let mut current = state_id.to_string();
        for _ in 0..self.states.len() {
            let state = match self.states.get(&current) {
                Some(s) => s,
                None => return current,
            };
            if !state.initial.is_empty() && self.states.contains_key(&state.initial) {
                current = state.initial.clone();
            } else if state.is_parallel {
                let first_child = self
                    .states
                    .iter()
                    .filter(|(_, s)| s.parent.as_deref() == Some(&current))
                    .min_by_key(|(_, s)| s.document_order);
                match first_child {
                    Some((child_id, _)) => current = child_id.clone(),
                    None => break,
                }
            } else {
                break;
            }
        }
        current
    }
}

/// Every `model.<name>` a template reads is a name `SCXMLModel` declares.
///
/// The generator's root context object is this struct, and minijinja is
/// configured `Chainable` — an attribute the struct does not declare becomes
/// undefined, which is FALSY in a conditional and EMPTY when printed. So a
/// misspelt field does not fail; it silently takes the else branch. Measured
/// once already: a Go template read `trans.transition_type` where the model
/// declares `type`, and `type="internal"` never reached that engine.
///
/// `UndefinedBehavior::Strict` is the obvious cure and it does not work here.
/// This struct omits 91 optional fields from serialization
/// (`skip_serializing_if = "Option::is_none"`), so under Strict every read of a
/// currently-`None` field is an error indistinguishable from a typo — measured
/// 2026-08-26: flipping it made all six backends fail rendering at
/// `state_machine.jinja2:18`, on `model.needs_event_scheduler`, a real field
/// that happened to be `None`.
///
/// What IS decidable is the name set. `model` is the root context and always
/// this type, so `model.X` must be a declared name — no loop-binding inference
/// needed. The schema is the authority rather than a list kept by hand, and
/// `schema_for!` reports optional fields too, which is exactly what the Strict
/// route could not separate.
///
/// ⚠ SCOPE, stated because a partial gate reads like a total one: this checks
/// the `model.` base only. Templates also read `action.`, `state.`, `trans.`,
/// `invoke_info.` and a dozen more whose types come from loop bindings this does
/// not resolve — 576 distinct attribute names in all, of which 414 belong to
/// types declared outside this file. The original defect was on `trans.`, so it
/// would NOT have been caught here. `model.` is the largest single base (2238
/// accesses) and the only one whose type needs no inference.
#[cfg(test)]
mod model_attribute_names {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// The one access the templates make that this struct does not declare.
    ///
    /// `model.scxml_author` has never existed in the Rust sources. Three license
    /// headers read it through `| default('[Author of input SCXML file]')`, so
    /// the placeholder is what ships: measured 2026-08-26, 388 generated files
    /// under version control carry that literal. It is listed rather than fixed
    /// because the repair is a choice — carry the input document's author
    /// through, or drop the access — and either one edits templates and
    /// rewrites every committed file that carries the placeholder. Named here
    /// so a NEW unknown access still fails.
    const KNOWN_MISSING: &[&str] = &["scxml_author"];

    fn templates_dir() -> PathBuf {
        Path::new(crate::PACKAGE_DIR).join("../tools/codegen/templates")
    }

    /// Every name a template may legitimately read off a model object.
    ///
    /// TWO derivations, unioned, because neither alone is the declared surface
    /// and finding that out cost a false accusation. `schema_for!` is
    /// authoritative for the schema but NOT for the struct: this file marks
    /// fields `#[cfg_attr(test, schemars(skip))]`, and five of them —
    /// `symbol_state_path`, `symbol_artifact`, `native_guard`,
    /// `native_action_rendered` and their kin — are real fields templates read
    /// every render. A gate built on the schema alone reported those as typos.
    ///
    /// So the schema supplies one set, the source text supplies another, and
    /// `the_two_derivations_agree` below asserts the schema is a SUBSET of the
    /// source scan. That is what keeps the text half honest: a scan that
    /// silently stopped matching would drop below the schema and be caught,
    /// rather than quietly widening the allow-set.
    fn declared() -> BTreeSet<String> {
        let mut names = schema_names();
        names.extend(source_names());
        names.extend(PYCOMPAT_METHODS.iter().map(|m| (*m).to_string()));
        names
    }

    /// Method names `minijinja_contrib::pycompat` makes callable on strings,
    /// dicts and sequences. A template calling `state.id.startswith(...)` is
    /// reading a method, not a field.
    ///
    /// ⚠ This does widen the accepted set, so a misspelling that happens to
    /// equal one of these names would pass. That is the cost of the pycompat
    /// shim being enabled at all; the alternative is a gate that fires on every
    /// string operation in the tree.
    const PYCOMPAT_METHODS: &[&str] = &[
        "startswith",
        "endswith",
        "strip",
        "lstrip",
        "rstrip",
        "split",
        "splitlines",
        "upper",
        "lower",
        "replace",
        "items",
        "keys",
        "values",
        "get",
        "join",
        "count",
        "find",
        "title",
        "capitalize",
        "isdigit",
        "isalpha",
        "format",
    ];

    fn schema_names() -> BTreeSet<String> {
        let schema = schemars::schema_for!(super::SCXMLModel);
        let json = serde_json::to_value(&schema).expect("the schema serializes");
        let mut names = BTreeSet::new();
        collect_properties(&json, &mut names);
        names
    }

    /// The WIRE names of this file's fields, plus its public methods.
    ///
    /// ⚠⚠⚠ A renamed field contributes its rename and NOT its Rust identifier,
    /// and getting that backwards is not a detail — it is the whole defect. G1's
    /// recorded instance is `Transition`:
    ///
    ///     #[serde(rename = "type")]
    ///     pub transition_type: String,
    ///
    /// The template must write `trans.type`; a Go template wrote
    /// `trans.transition_type` and `type="internal"` never reached that engine.
    /// A first draft of this scan added both names, so restoring the original
    /// defect PASSED — measured. An accepted set containing the Rust identifier
    /// is an accepted set that blesses exactly the mistake being hunted.
    ///
    /// Serde is what the render context goes through, so serde's name is the
    /// only one a template can read. This is also why `schema_for!` had it right
    /// on its own: schemars follows the same renames.
    fn source_names() -> BTreeSet<String> {
        let path = Path::new(crate::PACKAGE_DIR).join("src/model.rs");
        let src = std::fs::read_to_string(&path).expect("this file is readable");
        let mut names = BTreeSet::new();
        let mut pending_rename: Option<String> = None;
        for line in src.lines() {
            let t = line.trim();
            if let Some(at) = t.find("rename = \"") {
                let rest = &t[at + "rename = \"".len()..];
                if let Some(end) = rest.find('"') {
                    pending_rename = Some(rest[..end].to_string());
                }
                continue;
            }
            let Some(rest) = t.strip_prefix("pub ") else {
                // Attributes and doc comments sit between the rename and the
                // field, so only a non-attribute, non-`pub` line clears it.
                if !t.starts_with('#') && !t.starts_with("///") && !t.is_empty() {
                    pending_rename = None;
                }
                continue;
            };
            if let Some(name) = rest.strip_prefix("fn ") {
                let ident: String = name
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !ident.is_empty() {
                    names.insert(ident);
                }
                pending_rename = None;
            } else if let Some((ident, _)) = rest.split_once(':') {
                let ident = ident.trim();
                if !ident.is_empty() && ident.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    match pending_rename.take() {
                        Some(wire) => names.insert(wire),
                        None => names.insert(ident.to_string()),
                    };
                }
            }
        }
        names
    }

    fn collect_properties(node: &serde_json::Value, out: &mut BTreeSet<String>) {
        match node {
            serde_json::Value::Object(map) => {
                if let Some(serde_json::Value::Object(props)) = map.get("properties") {
                    for key in props.keys() {
                        out.insert(key.clone());
                    }
                }
                for value in map.values() {
                    collect_properties(value, out);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    collect_properties(item, out);
                }
            }
            _ => {}
        }
    }

    /// `model.<name>` occurrences inside Jinja delimiters, comments removed.
    ///
    /// Both halves matter. Outside `{{ }}` / `{% %}` a template is literal
    /// output, and the C++ it emits contains `->model.` sequences that are not
    /// template accesses at all; inside a `{# #}` comment the prose discusses
    /// field names it does not read. A scan skipping either would report names
    /// no render ever performs.
    fn accesses() -> BTreeSet<(String, String)> {
        let mut found = BTreeSet::new();
        let mut stack = vec![templates_dir()];
        while let Some(dir) = stack.pop() {
            let entries = std::fs::read_dir(&dir).expect("the template tree is readable");
            for entry in entries {
                let path = entry.expect("a directory entry").path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "jinja2") {
                    continue;
                }
                let body = std::fs::read_to_string(&path).expect("a template is readable");
                let name = path
                    .file_name()
                    .expect("a file name")
                    .to_string_lossy()
                    .into_owned();
                let exprs = delimited(&strip_jinja_comments(&body));
                let derived = model_derived_bases(&exprs);
                for expr in &exprs {
                    for (base, attr) in attribute_accesses(expr) {
                        if derived.contains(&base) {
                            // The BASE is kept, not flattened to "model". A
                            // finding that says `model.symbol_artifact` when the
                            // template wrote `trans.symbol_artifact` sends the
                            // reader to the wrong struct — which is how the
                            // first version of this gate accused five real
                            // fields of being typos.
                            found.insert((format!("{base}.{attr}"), name.clone()));
                        }
                    }
                }
            }
        }
        found
    }

    /// The variables in one template that hold model data.
    ///
    /// `model` itself, plus every `{% for X in EXPR %}` whose EXPR is rooted at a
    /// variable already known to be model data — so `state` from
    /// `model.states`, then `trans` from `state.transitions`, and so on. Iterated
    /// to a fixed point because a template may bind the outer loop after the
    /// inner one in source order (an `{% include %}`d fragment does exactly
    /// that).
    ///
    /// This is what lets the check reach past `model.`. It is also what keeps it
    /// from drowning: templates read `action.`, `f.`, `field.`, `rule.`,
    /// `variant.` and a dozen other bases that are forge kinds, macro arguments
    /// or filter output, none of which this struct describes — 414 of the 576
    /// distinct attribute names in the tree belong to those. Checking a name
    /// against a schema that never claimed to hold it is how a gate produces
    /// noise and then gets an exception list long enough to hide a real typo.
    fn model_derived_bases(exprs: &[String]) -> BTreeSet<String> {
        let mut derived: BTreeSet<String> = BTreeSet::new();
        derived.insert("model".to_string());
        loop {
            let before = derived.len();
            for expr in exprs {
                for (bound, from) in for_bindings(expr) {
                    if derived.contains(&from) {
                        derived.insert(bound);
                    }
                }
            }
            if derived.len() == before {
                break;
            }
        }
        derived
    }

    /// `(bound variable, root of the iterated expression)` for one `{% for %}`.
    ///
    /// Handles the tuple form too: `{% for id, state in model.states.items() %}`
    /// binds the VALUE to the second name, which is the one carrying model data.
    fn for_bindings(expr: &str) -> Vec<(String, String)> {
        let trimmed = expr.trim_start().trim_start_matches('-').trim_start();
        let Some(rest) = trimmed.strip_prefix("for ") else {
            return Vec::new();
        };
        let Some((names, iterated)) = rest.split_once(" in ") else {
            return Vec::new();
        };
        // The iterated expression's root identifier: `state.transitions | foo`
        // is rooted at `state`.
        let root: String = iterated
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if root.is_empty() {
            return Vec::new();
        }
        let bound: Vec<&str> = names.split(',').map(str::trim).collect();
        // One name binds the item; two bind key and value, and the value is the
        // one that carries the model object.
        let carrier = bound.last().copied().unwrap_or_default();
        if carrier.is_empty()
            || !carrier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Vec::new();
        }
        vec![(carrier.to_string(), root)]
    }

    /// Every `<base>.<attr>` in one delimited expression.
    fn attribute_accesses(expr: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let bytes = expr.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'.' {
                continue;
            }
            let base = expr[start..i].to_string();
            i += 1;
            let attr_start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i > attr_start {
                out.push((base, expr[attr_start..i].to_string()));
            }
        }
        out
    }

    fn strip_jinja_comments(body: &str) -> String {
        let mut out = String::with_capacity(body.len());
        let mut rest = body;
        while let Some(open) = rest.find("{#") {
            out.push_str(&rest[..open]);
            match rest[open..].find("#}") {
                Some(end) => {
                    out.push(' ');
                    rest = &rest[open + end + 2..];
                }
                None => return out,
            }
        }
        out.push_str(rest);
        out
    }

    /// The contents of every `{{ ... }}` and `{% ... %}` region.
    fn delimited(body: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = body;
        loop {
            let curly = rest.find("{{");
            let block = rest.find("{%");
            let open = match (curly, block) {
                (None, None) => break,
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (Some(a), Some(b)) => a.min(b),
            };
            let close = if rest[open..].starts_with("{{") {
                "}}"
            } else {
                "%}"
            };
            let after = &rest[open + 2..];
            match after.find(close) {
                Some(end) => {
                    out.push(after[..end].to_string());
                    rest = &after[end + close.len()..];
                }
                None => break,
            }
        }
        out
    }

    #[test]
    fn every_model_attribute_a_template_reads_is_declared() {
        let declared = declared();
        let accesses = accesses();

        // Floors, before any verdict. A scan of nothing violates nothing, and
        // both sides can go empty independently: the schema derive is behind
        // `cfg(test)` and the template tree is found by a relative path.
        assert!(
            declared.len() > 100,
            "the schema reported only {} property name(s); this gate has no \
             authority to check against",
            declared.len()
        );
        assert!(
            accesses.len() > 40,
            "only {} model attribute access(es) were found under {}; this gate \
             has no population and would pass on anything",
            accesses.len(),
            templates_dir().display()
        );

        let attr_of = |access: &str| -> String {
            access
                .rsplit_once('.')
                .map(|(_, a)| a.to_string())
                .unwrap_or_else(|| access.to_string())
        };

        let mut unknown: Vec<String> = accesses
            .iter()
            .filter(|(access, _)| !declared.contains(&attr_of(access)))
            .filter(|(access, _)| !KNOWN_MISSING.contains(&attr_of(access).as_str()))
            .map(|(access, file)| format!("{access} in {file}"))
            .collect();
        unknown.sort();
        unknown.dedup();

        let names: BTreeSet<String> = accesses.iter().map(|(a, _)| attr_of(a)).collect();
        let bases: BTreeSet<&str> = accesses
            .iter()
            .filter_map(|(a, _)| a.split_once('.').map(|(b, _)| b))
            .collect();
        // The bases are NAMED, not counted. A reader weighing this gate has to
        // know which objects it reaches, and a bare number invites reading the
        // whole template tree as covered.
        println!(
            "{} distinct attribute name(s) checked against {} declared name(s); \
             {} known-missing listed. Model-derived bases ({}): {}",
            names.len(),
            declared.len(),
            KNOWN_MISSING.len(),
            bases.len(),
            bases.iter().copied().collect::<Vec<_>>().join(" ")
        );

        assert!(
            unknown.is_empty(),
            "a template reads an attribute the model does not declare on a \
             model-derived object. minijinja is `Chainable`, so it renders as \
             nothing and a condition on it silently takes the else branch — the \
             same shape that kept `type=\"internal\"` from reaching the Go \
             engine:\n  {}",
            unknown.join("\n  ")
        );
    }

    /// The two derivations overlap heavily, which is what keeps the text half
    /// of `declared()` trustworthy.
    ///
    /// The scan reads `pub <name>:` out of one file; if it ever stopped matching
    /// — a formatting change, a macro-generated struct — the accepted set would
    /// shrink toward nothing and every real field would start reading as a typo.
    /// A large intersection is what says it is still reading fields.
    ///
    /// ⚠ NOT containment, and the first draft of this test asserted containment
    /// and failed: 64 of the schema's names — `bit_offset`, `endian`,
    /// `tlv_chain_body_alias` and the rest of the forge vocabulary — belong to
    /// types declared in OTHER files that `SCXMLModel` reaches by `$ref`. The
    /// schema is transitive; this file is not the whole context surface. Saying
    /// so here so the next reader does not "fix" the scan to chase them.
    #[test]
    fn the_two_derivations_overlap() {
        let schema = schema_names();
        let source = source_names();
        assert!(
            schema.len() > 100 && source.len() > 100,
            "schema {} name(s), source scan {} name(s) — one of the two \
             derivations has collapsed",
            schema.len(),
            source.len()
        );
        let shared = schema.intersection(&source).count();
        assert!(
            shared > 100,
            "the two derivations share only {shared} name(s) out of {} schema \
             and {} scanned; the source scan is no longer reading this file's \
             fields, and the accepted set it feeds is nearly all schema",
            schema.len(),
            source.len()
        );
    }

    /// The listed exception is still missing, and still only one.
    ///
    /// Without this the list could outlive its reason: someone adds the field,
    /// the entry goes dead, and the next unknown access is waved through by a
    /// name that no longer means anything.
    #[test]
    fn the_known_missing_list_names_only_absent_fields() {
        let declared = declared();
        for name in KNOWN_MISSING {
            assert!(
                !declared.contains(*name),
                "`{name}` is now a declared field, so it must come off \
                 KNOWN_MISSING — an exception list naming present fields \
                 silently exempts real typos"
            );
        }
    }
}

/// [`SCXMLModel::into_artifact_coordinates`] reaches every position a
/// template can read.
///
/// The fixture writes everything but the `<scxml>` root in an XInclude
/// fragment, so after the move every position the serialised model carries
/// — which is exactly what a template sees — names the fragment. The
/// positions are found by their shape in the JSON, not by a list of fields,
/// so a position-bearing field the walk forgets is caught here rather than
/// shipping the expanded text's row.
#[cfg(test)]
mod artifact_coordinates {
    use super::SCXMLModel;

    const FRAGMENT: &str = r#"<wrap xmlns="http://www.w3.org/2005/07/scxml">
  <state id="a">
    <datamodel><data id="x" expr="1"/></datamodel>
    <onentry>
      <if cond="x == 1">
        <assign location="x" expr="2"/>
      <elseif cond="x == 2"/>
        <log expr="x"/>
      <else/>
        <raise event="e"/>
      </if>
      <send event="go"><param name="p" expr="x"/></send>
    </onentry>
    <invoke type="scxml" src="child.scxml"><param name="q" expr="x"/></invoke>
    <transition event="go" target="f"><log expr="'t'"/></transition>
    <transition event="back" target="h"/>
  </state>
  <state id="b" initial="b1">
    <history id="h">
      <transition target="b1"><log expr="'h'"/></transition>
    </history>
    <state id="b1"/>
  </state>
  <final id="f"><donedata><param name="r" expr="x"/></donedata></final>
</wrap>
"#;

    const HOST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:xi="http://www.w3.org/2001/XInclude" version="1.0" initial="a" datamodel="ecmascript">
  <xi:include href="states.xml"/>
</scxml>
"#;

    const CHILD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c">
  <final id="c"/>
</scxml>
"#;

    fn parsed() -> (tempfile::TempDir, SCXMLModel) {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("states.xml"), FRAGMENT).expect("write fragment");
        std::fs::write(dir.path().join("child.scxml"), CHILD).expect("write child");
        let doc = dir.path().join("sc.scxml");
        std::fs::write(&doc, HOST).expect("write host");
        let model = crate::parser::SCXMLParser::new()
            .parse_file(doc.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the fixture parses: {e:?}"));
        (dir, model)
    }

    /// Every `(file, line)` the serialised model carries, found by shape.
    fn positions(model: &SCXMLModel) -> Vec<(String, u64)> {
        fn walk(value: &serde_json::Value, out: &mut Vec<(String, u64)>) {
            match value {
                serde_json::Value::Object(map) => {
                    if let (Some(file), Some(line)) = (
                        map.get("file").and_then(|f| f.as_str()),
                        map.get("line").and_then(|l| l.as_u64()),
                    ) {
                        out.push((file.to_string(), line));
                    }
                    map.values().for_each(|v| walk(v, out));
                }
                serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        walk(
            &serde_json::to_value(model).expect("the model serialises"),
            &mut out,
        );
        out
    }

    fn row_count(text: &str) -> u64 {
        text.lines().count() as u64
    }

    #[test]
    fn every_position_names_the_fragment_that_wrote_it() {
        let (_dir, mut model) = parsed();
        let root = model.source_location.clone().expect("the root is placed");

        // Before the move the spliced positions name the including file, so
        // the fixture does exercise the move.
        let before = positions(&model);
        assert!(
            before.iter().all(|(file, _)| file != "states.xml"),
            "a position already names the fragment before the move: {before:?}"
        );

        model.into_artifact_coordinates();
        assert!(
            model.authored_positions.is_none(),
            "the map is dropped with the move"
        );

        let after = positions(&model);
        // Floor: the fixture writes fourteen placed elements in the
        // fragment, and the model repeats some of them (its flat variable
        // and invoke lists). A walk that reached nothing passes nothing.
        assert!(
            after.len() > 14,
            "only {} position(s) were found: {after:?}",
            after.len()
        );

        let wrong: Vec<_> = after
            .iter()
            .filter(|(file, line)| {
                let is_root = *file == root.file && Some(*line as u32) == root.line;
                !is_root && (file != "states.xml" || *line > row_count(FRAGMENT))
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "position(s) left in the expanded text: {wrong:?}\nall: {after:?}"
        );
    }

    /// A document nothing expanded keeps every position byte for byte.
    #[test]
    fn a_document_nothing_expanded_does_not_move() {
        let dir = tempfile::tempdir().expect("tempdir");
        let doc = dir.path().join("plain.scxml");
        std::fs::write(&doc, CHILD).expect("write document");
        let mut model = crate::parser::SCXMLParser::new()
            .parse_file(doc.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the fixture parses: {e:?}"));
        let before = positions(&model);
        assert!(!before.is_empty(), "the fixture carries positions");
        model.into_artifact_coordinates();
        assert_eq!(positions(&model), before);
    }
}

/// docs/adr/0038, decision 3: a parent hands the caller's opt-in to the children
/// it builds with a host, and only to a child that states a duty (a child with
/// none has no such parameter to receive it), so the parse says which children do.
#[cfg(test)]
mod content_walk {
    use super::{state_content_blocks_mut, ContentSite, SCXMLModel};

    const DOCUMENT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
        datamodel="ecmascript" initial="idle">
  <state id="idle">
    <transition event="resume" target="memory"><log expr="'t'"/></transition>
  </state>
  <state id="work" initial="w1">
    <onentry><log expr="'entry'"/></onentry>
    <onexit><log expr="'exit'"/></onexit>
    <history id="memory">
      <transition target="w1"><log expr="'default'"/></transition>
    </history>
    <state id="w1"/>
  </state>
</scxml>"#;

    fn parsed() -> SCXMLModel {
        crate::parser::SCXMLParser::new()
            .parse_string(DOCUMENT, "walk")
            .expect("the statechart parses")
    }

    /// Turns red if the walk leaves out the content of a `<history>`'s
    /// default transition when no `initial` names the history, holds it
    /// twice, or places it elsewhere than at the history's parent, after the
    /// parent's `<onentry>`, `<onexit>` and `<initial>`.
    #[test]
    fn a_history_default_transition_is_its_parents_content_once() {
        let model = parsed();
        let blocks = model.content_blocks();
        let work: Vec<ContentSite<'_>> = blocks
            .iter()
            .filter(|block| block.state == "work")
            .map(|block| block.site)
            .collect();
        assert_eq!(
            work,
            [
                ContentSite::Entry(0),
                ContentSite::Exit(0),
                ContentSite::Initial,
                ContentSite::HistoryDefault("memory"),
            ]
        );
        let defaults: Vec<_> = blocks
            .iter()
            .filter(|block| matches!(block.site, ContentSite::HistoryDefault(_)))
            .collect();
        assert_eq!(defaults.len(), 1);
        assert_eq!(defaults[0].actions()[0].expr, "'default'");
        assert!(defaults[0].transition().is_none());
    }

    /// Turns red if the walk that rewrites gives other blocks, or another
    /// order, than the walk that reads, for the document or for one state.
    #[test]
    fn the_walk_that_rewrites_is_the_walk_that_reads() {
        let mut model = parsed();
        let read: Vec<(String, String)> = model
            .content_blocks()
            .iter()
            .map(|block| (block.state.to_string(), format!("{:?}", block.site)))
            .collect();
        let written: Vec<(String, String)> = model
            .content_blocks_mut()
            .iter()
            .map(|block| (block.state.to_string(), format!("{:?}", block.site)))
            .collect();
        assert_eq!(read, written);

        let of_work: Vec<String> = read
            .iter()
            .filter(|(state, _)| state == "work")
            .map(|(_, site)| site.clone())
            .collect();
        let SCXMLModel {
            states,
            history_states,
            ..
        } = &mut model;
        let work = states.get_mut("work").expect("the state is held");
        let one_state: Vec<String> = state_content_blocks_mut(work, history_states)
            .iter()
            .map(|block| format!("{:?}", block.site))
            .collect();
        assert_eq!(of_work, one_state);

        for mut block in model.content_blocks_mut() {
            if matches!(block.site, ContentSite::HistoryDefault(_)) {
                block.actions().clear();
            }
        }
        assert!(model.history_states["memory"].default_actions.is_empty());
    }

    /// Turns red if the walk in document order leaves the order the states
    /// are written in.
    #[test]
    fn the_walk_in_document_order_reads_the_states_as_written() {
        let model = parsed();
        let mut states: Vec<&str> = Vec::new();
        for block in model.content_blocks_in_document_order() {
            if states.last() != Some(&block.state) {
                states.push(block.state);
            }
        }
        assert_eq!(states, ["idle", "work", "w1"]);
    }

    /// Turns red if content that goes too deep is refused anywhere but at the
    /// element that holds it: what an element holds by itself at that element,
    /// and what an `<elseif>` or an `<else>` begins at that one.
    #[test]
    fn what_goes_too_deep_is_placed_at_the_element_that_holds_it() {
        let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript">
<state id="s"><onentry>
<if cond="true">
<raise event="held.by.the.if"/>
<elseif cond="false"/>
<raise event="held.by.the.elseif"/>
<foreach array="[1]" item="x">
<raise event="held.by.the.foreach"/>
</foreach>
<else/>
<raise event="held.by.the.else"/>
</if>
<raise event="held.by.none"/>
</onentry></state>
</scxml>"#;
        let model = crate::parser::SCXMLParser::new()
            .parse_string(document, "deep")
            .expect("the statechart parses");
        let row_of = |written: &str| {
            // A name to its end: `<else` begins `<elseif` too.
            let row = document.lines().position(|line| {
                let after = line.split_once(written).map(|(_, after)| after);
                after.is_some_and(|after| after.starts_with(['"', ' ', '/']))
            });
            row.expect("a row of the document") as u32 + 1
        };
        let mut actions = Vec::new();
        for block in model.content_blocks() {
            for action in block.actions() {
                action.walk(&mut |action| actions.push(action.source_location.clone()));
            }
        }
        let placed = |written: &str, elseif: usize| {
            let row = Some(row_of(written));
            let mut standing = actions.iter().flatten().filter(|at| at.line == row);
            let at = standing.next().expect("an action stands on the row");
            model.too_deep_at(at, elseif).and_then(|at| at.line)
        };
        for (written, elseif, element) in [
            ("held.by.the.if", 0, "<if"),
            ("held.by.the.elseif", 0, "<elseif"),
            ("held.by.the.foreach", 0, "<foreach"),
            ("held.by.the.else", 0, "<else"),
            ("held.by.none", 0, "held.by.none"),
            ("<foreach", 0, "<foreach"),
            ("<if", 0, "<if"),
            ("<if", 1, "<elseif"),
        ] {
            assert_eq!(
                placed(written, elseif),
                Some(row_of(element)),
                "{written}, {elseif}"
            );
        }
    }
}

#[cfg(test)]
mod child_duties {
    use super::{Invoke, SCXMLModel};
    use std::path::Path;

    /// A child that states a notice and no duty.
    const QUIET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="quiet">
  <state id="s">
    <onentry>
      <sce:action name="note" effect="notice"/>
    </onentry>
  </state>
</scxml>
"#;

    fn parent(invoke: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="parent">
  <datamodel>
    <data id="pick" sce:type="string" sce:capacity="48" expr="'quiet.scxml'"/>
  </datamodel>
  <state id="a">
    {invoke}
  </state>
</scxml>
"#
        )
    }

    /// Parse `invoke` as the only child of a parent that sits beside the two
    /// children: the shared duty fixture and [`QUIET`].
    fn parse(invoke: &str) -> SCXMLModel {
        let dir = tempfile::tempdir().expect("tempdir");
        let fixture = Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/static_datamodel/static_host_duty.scxml");
        std::fs::copy(&fixture, dir.path().join("static_host_duty.scxml"))
            .expect("copy the duty fixture");
        std::fs::write(dir.path().join("quiet.scxml"), QUIET).expect("write the quiet child");
        let doc = dir.path().join("parent.scxml");
        std::fs::write(&doc, parent(invoke)).expect("write the parent");
        crate::parser::SCXMLParser::new()
            .parse_file(doc.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the parent parses: {e:?}"))
    }

    fn scxml_invoke(model: &SCXMLModel) -> &super::ScxmlInvokeInfo {
        match &model.states["a"].invokes[0] {
            Invoke::Scxml(info) => info,
            other => panic!("expected an <invoke type=\"scxml\">, found {other:?}"),
        }
    }

    #[test]
    fn a_child_that_states_a_duty_is_marked() {
        let model = parse(r#"<invoke type="scxml" id="w" src="static_host_duty.scxml"/>"#);
        let invoke = scxml_invoke(&model);
        assert!(invoke.common.child_declares_host_acts);
        assert!(invoke.common.child_declares_host_duties);
        assert!(model.any_child_states_duties());
    }

    #[test]
    fn a_child_that_states_only_notices_is_not_marked() {
        let model = parse(r#"<invoke type="scxml" id="w" src="quiet.scxml"/>"#);
        let invoke = scxml_invoke(&model);
        assert!(invoke.common.child_declares_host_acts);
        assert!(!invoke.common.child_declares_host_duties);
        assert!(!model.any_child_states_duties());
    }

    #[test]
    fn each_candidate_is_marked_for_its_own_duties() {
        let model = parse(
            r#"<invoke type="scxml" id="w" srcexpr="pick"
            sce:candidates="static_host_duty.scxml quiet.scxml"/>"#,
        );
        let hybrid = model.states["a"]
            .iter_hybrid_invokes()
            .next()
            .expect("a hybrid invoke");
        let marked: Vec<(&str, bool)> = hybrid
            .candidates
            .iter()
            .map(|c| (c.stem.as_str(), c.child_declares_host_duties))
            .collect();
        assert_eq!(
            marked,
            vec![("static_host_duty", true), ("quiet", false)],
            "the duty candidate is marked and the quiet one is not"
        );
        assert!(model.any_child_states_duties());
    }

    #[test]
    fn a_machine_with_no_invoke_has_no_duty_child() {
        assert!(!SCXMLModel::default().any_child_states_duties());
    }

    /// A child whose file stem holds a hyphen is started as the machine its
    /// stem spells as an identifier ([`super::statechart_machine_name`]), and
    /// read from the file `src` names, as written: the duty the file states
    /// reaches the invoke only when that file was read.
    #[test]
    fn a_child_whose_stem_holds_a_hyphen_is_read_from_the_file_src_names() {
        let dir = tempfile::tempdir().expect("tempdir");
        let fixture = Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/static_datamodel/static_host_duty.scxml");
        std::fs::copy(&fixture, dir.path().join("host-duty.scxml"))
            .expect("copy the duty fixture under a hyphenated stem");
        let doc = dir.path().join("parent.scxml");
        std::fs::write(
            &doc,
            parent(r#"<invoke type="scxml" id="w" src="host-duty.scxml"/>"#),
        )
        .expect("write the parent");
        let model = crate::parser::SCXMLParser::new()
            .parse_file(doc.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the parent parses: {e:?}"));
        let invoke = scxml_invoke(&model);
        assert_eq!(invoke.common.child_name, "host_duty");
        assert_eq!(invoke.child_file_name().as_deref(), Some("host-duty.scxml"));
        assert!(
            invoke.common.child_declares_host_duties,
            "the child's own file was read"
        );
    }
}

/// [`invoke_identifier`]: distinct ids, distinct identifiers, in every case a
/// backend writes one in.
#[cfg(test)]
mod invoke_identifiers {
    use super::{invoke_candidate_identifier, invoke_identifier, invoke_type_identifier};
    use crate::{letter_case, member_spelling};

    /// Ids that the trimming, the case filters or both used to make one:
    /// `_x`/`x`/`x_`/`X`, `a_b`/`aB`/`a-b`/`a.b`/`a__b`, `a_0`/`a0`, the
    /// generated `_invoke_0` beside the written `invoke_0`, and ids that leave
    /// ASCII or hold the escape letter.
    const WRITTEN: &[&str] = &[
        "x",
        "_x",
        "__x",
        "x_",
        "X",
        "a_b",
        "aB",
        "ab",
        "a-b",
        "a.b",
        "a__b",
        "a_0",
        "a0",
        "invoke_0",
        "_invoke_0",
        "z",
        "zz",
        "zu",
        "z5fz",
        "\u{e9}t\u{e9}",
        "kid",
        "a0b",
        "job",
        "a_b_c",
        "a_0j_b",
    ];

    /// Invokes with a candidate each, as (id, candidate stem): `a` with `b`
    /// beside the invoke `a_b`, and the splits a joint that was only `_` could
    /// not tell apart.
    const COMPOSED: &[(&str, &str)] = &[
        ("a", "b"),
        ("a", "b_c"),
        ("a_b", "c"),
        ("a0", "b"),
        ("a", "0b"),
        ("x", "x"),
        ("_x", "x"),
        ("a", "j"),
        ("job", "a"),
        ("a", "0j_b"),
    ];

    /// Every identifier and candidate identifier the tests ask about, each
    /// with what it was derived from.
    fn every_identifier() -> Vec<(String, String)> {
        let written = WRITTEN
            .iter()
            .map(|id| (format!("id `{id}`"), invoke_identifier(id, false)));
        let generated = ["_invoke_0", "_invoke_1"]
            .into_iter()
            .map(|id| (format!("generated `{id}`"), invoke_identifier(id, true)));
        let composed = COMPOSED.iter().map(|(id, stem)| {
            (
                format!("`{id}` with candidate `{stem}`"),
                invoke_candidate_identifier(&invoke_identifier(id, false), stem),
            )
        });
        written.chain(generated).chain(composed).collect()
    }

    #[test]
    fn the_ids_that_keep_their_spelling() {
        assert_eq!(invoke_identifier("_invoke_0", true), "invoke_0");
        assert_eq!(invoke_identifier("kid", false), "kid");
        assert_eq!(invoke_identifier("inv_param", false), "inv_param");
        assert_eq!(invoke_identifier("_x", false), "0zz5fzx");
        assert_eq!(invoke_identifier("invokedChild", false), "0zinvokedzuchild");
        assert_eq!(invoke_identifier("child2", false), "child2");
        assert_eq!(
            invoke_candidate_identifier("work", "static_hosted_first"),
            "work_0j_static_hosted_first"
        );
    }

    /// A case a backend writes a name in: what it is called, and the filter
    /// that writes it.
    type Spelling = (&'static str, fn(String) -> String);

    /// Every case a backend writes a name built from an identifier in.
    const SPELLINGS: [Spelling; 6] = [
        ("as derived", as_derived),
        ("snake", letter_case::to_snake_case),
        ("upper snake", letter_case::to_upper_snake_case),
        ("Pascal", letter_case::to_pascal_case),
        ("camel", letter_case::to_camel_case),
        ("Python constant", member_spelling::to_python_const),
    ];

    fn as_derived(name: String) -> String {
        name
    }

    /// No two of the identifiers and candidate identifiers share a spelling in
    /// any case a backend writes them in, behind either prefix they are written
    /// after: a candidate's is never an invoke's, nor another candidate's.
    #[test]
    fn distinct_ids_have_distinct_identifiers_in_every_case() {
        let identifiers = every_identifier();
        for prefix in ["child_", "actions_for_"] {
            for (case, spell) in SPELLINGS {
                let mut seen = std::collections::BTreeMap::new();
                for (source, identifier) in &identifiers {
                    let spelled = spell(format!("{prefix}{identifier}"));
                    if let Some(other) = seen.insert(spelled.clone(), source) {
                        panic!("{case}: {other} and {source} are both spelled `{spelled}`");
                    }
                }
            }
        }
    }

    /// The types the tests of [`invoke_type_identifier`] ask about: the kebab
    /// spelling every type of the tree has, and the spellings a fold made one
    /// with it or with each other.
    const WRITTEN_TYPES: &[&str] = &[
        "x-app-host",
        "sce-host-clock-now",
        "camera-v1",
        "camera_v1",
        "camera.v1",
        "cameraV1",
        "CameraV1",
        "camera--v1",
        "-camera",
        "z0zcamera",
        "camera-1v",
        "x-0",
        "",
    ];

    #[test]
    fn a_type_in_kebab_case_keeps_its_spelling() {
        assert_eq!(invoke_type_identifier("x-app-host"), "x_app_host");
        assert_eq!(
            invoke_type_identifier("sce-host-clock-now"),
            "sce_host_clock_now"
        );
        assert_eq!(invoke_type_identifier("camera-v1"), "camera_v1");
        assert_eq!(invoke_type_identifier("camera_v1"), "z0zcameraz5fzv1");
        assert_eq!(invoke_type_identifier("camera.v1"), "z0zcameraz2ezv1");
        assert_eq!(invoke_type_identifier("cameraV1"), "z0zcamerazuv1");
    }

    /// docs/adr/0213, step 8c: no two types share a spelling in any case a
    /// backend writes a name built from one in, written first (`<Type>Invoker`)
    /// or behind a half (`register_invoker_of_<type>`). Turns red where the
    /// identifier is a fold of the type, as `to_snake_case` was: `camera.v1`,
    /// `camera_v1` and `camera-v1` were one name.
    #[test]
    fn distinct_types_have_distinct_identifiers_in_every_case() {
        for prefix in ["", "register_invoker_of_"] {
            for (case, spell) in SPELLINGS {
                let mut seen = std::collections::BTreeMap::new();
                for invoke_type in WRITTEN_TYPES {
                    let spelled = spell(format!("{prefix}{}", invoke_type_identifier(invoke_type)));
                    if let Some(other) = seen.insert(spelled.clone(), invoke_type) {
                        panic!(
                            "{case}: `{other}` and `{invoke_type}` are both spelled `{spelled}`"
                        );
                    }
                }
            }
        }
        for invoke_type in WRITTEN_TYPES {
            let identifier = invoke_type_identifier(invoke_type);
            assert!(
                identifier.starts_with(|c: char| c.is_ascii_lowercase())
                    && identifier
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !identifier.ends_with('_')
                    && !identifier.contains("__"),
                "`{identifier}` (from `{invoke_type}`) is no name a lane may write first"
            );
        }
    }

    #[test]
    fn an_identifier_is_legal_where_it_is_written() {
        for (_, identifier) in every_identifier() {
            assert!(
                identifier
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_'),
                "`{identifier}` leaves the identifier alphabet"
            );
            assert!(
                !identifier.starts_with('_')
                    && !identifier.ends_with('_')
                    && !identifier.contains("__"),
                "`{identifier}` puts an underscore where C reserves the name"
            );
        }
    }
}

#[cfg(test)]
mod template_only_fields {
    //! A field the templates read and the IR contract leaves out is written for
    //! a template and for nothing else ([`super::for_templates`]).

    use super::{
        Action, HybridInvokeInfo, Invoke, InvokeCandidate, InvokeSessionCommon, SCXMLModel,
        ScxmlInvokeInfo, State,
    };
    use serde_json::Value;

    /// Every object of `value`, depth first, that holds `key`.
    fn objects_with<'v>(value: &'v Value, key: &str, found: &mut Vec<&'v Value>) {
        match value {
            Value::Object(map) => {
                if map.contains_key(key) {
                    found.push(value);
                }
                for inner in map.values() {
                    objects_with(inner, key, found);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    objects_with(inner, key, found);
                }
            }
            _ => {}
        }
    }

    /// A model that holds one field of each kind of helper, in the places the
    /// parse, the analyzer and a generator write them.
    fn holding_template_fields() -> SCXMLModel {
        let candidate = InvokeCandidate {
            path: "candidate.scxml".to_string(),
            stem: "candidate".to_string(),
            child_is_static: true,
            seeds: vec![super::Param {
                name: "start".to_string(),
                native_seed: "self.start".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let send = Action {
            action_type: "send".to_string(),
            native_code: "send();".to_string(),
            journal_revision: Some(1),
            ..Default::default()
        };
        let state = State {
            id: "s".to_string(),
            invokes: vec![
                Invoke::Scxml(ScxmlInvokeInfo {
                    common: InvokeSessionCommon {
                        child_ends_with_done_data: true,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                Invoke::Hybrid(HybridInvokeInfo {
                    candidates: vec![candidate],
                    ..Default::default()
                }),
            ],
            on_entry_blocks: vec![vec![send]],
            ..Default::default()
        };
        let mut model = SCXMLModel {
            needs_auto_send_id: true,
            ..Default::default()
        };
        model.states.insert("s".to_string(), state);
        model
    }

    /// One field per helper: a text, a flag, an optional value and a list, at
    /// the model's root, on an invoke, on a candidate and on an action.
    const TEMPLATE_ONLY: &[&str] = &[
        "needs_auto_send_id",
        "child_ends_with_done_data",
        "child_is_static",
        "seeds",
        "native_seed",
        "native_code",
        "journal_revision",
    ];

    /// The template reads each field, and a JSON serialization of the same
    /// model carries none of them. Turns red if a helper of `for_templates`
    /// stops asking whether the model is serialized for a template, or if one
    /// of these fields goes back to a predicate that does not.
    #[test]
    fn a_template_reads_what_no_other_serialization_writes() {
        let model = holding_template_fields();
        let rendered = serde_json::to_value(minijinja::Value::from_serialize(&model))
            .expect("the template's value serializes");
        let written = serde_json::to_value(&model).expect("the model serializes");
        for key in TEMPLATE_ONLY {
            let (mut for_template, mut elsewhere) = (Vec::new(), Vec::new());
            objects_with(&rendered, key, &mut for_template);
            objects_with(&written, key, &mut elsewhere);
            assert!(
                !for_template.is_empty(),
                "a template reads {key}: {rendered}"
            );
            assert!(
                elsewhere.is_empty(),
                "the model writes {key} for no template: {written}"
            );
        }
    }

    /// A field the contract leaves out and no template reads is written for
    /// none. Turns red if `payload_result` or `child_declares_host_acts`
    /// goes back to being serialized.
    #[test]
    fn a_field_no_template_reads_is_written_for_none() {
        let state = State {
            id: "s".to_string(),
            invokes: vec![
                Invoke::Scxml(ScxmlInvokeInfo {
                    common: InvokeSessionCommon {
                        child_declares_host_acts: true,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                Invoke::Unsupported(super::UnsupportedInvokeInfo {
                    payload_result: "Result".to_string(),
                    ..Default::default()
                }),
            ],
            ..Default::default()
        };
        let mut model = SCXMLModel::default();
        model.states.insert("s".to_string(), state);
        let rendered = serde_json::to_value(minijinja::Value::from_serialize(&model))
            .expect("the template's value serializes");
        for key in ["child_declares_host_acts", "payload_result"] {
            let mut found = Vec::new();
            objects_with(&rendered, key, &mut found);
            assert!(found.is_empty(), "{key}: {rendered}");
        }
    }
}
