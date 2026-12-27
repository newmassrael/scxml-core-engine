// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §scxml-G-7 — `<sce:action>` Custom Action Element: native host-trait
//! dispatch.
//!
//! A `<sce:action name="op" effect="notice"><sce:arg expr="_event.data.field"/></sce:action>`
//! names a host operation that lowers to a direct call on a generated
//! `<Machine>Actions` trait method — **no runtime script engine**. This is
//! the engine-free symmetric counterpart, for *effects*, of the typed
//! `_event.data` guard lowering (see
//! [`crate::forge::event_schema_check::lower_typed_guard`]): the SCXML keeps
//! the operation symbolic (language-neutral SSOT), each argument flows
//! through the EventSchema typed-payload channel, and the host supplies the
//! behaviour by implementing the generated trait.
//!
//! v1 contract (enforced by [`validate`]):
//!
//! - **Placement.** A native action is a *direct child* of a `<transition>`,
//!   an `<onentry>`/`<onexit>` block, or initial executable content (an
//!   `<initial>` transition or a history state's default transition). The
//!   §scxml-G-7 example itself places a Custom Action Element directly in
//!   `<onentry>`. Under `datamodel="sce-static"` it stands wherever
//!   executable content stands, inside `<if>` and `<foreach>` at any depth,
//!   its arguments typed over the scope it stands in, a loop's variables
//!   included (docs/adr/0167, D3). Under any other data model nesting inside
//!   `<if>`/`<foreach>` is rejected: an argument there names a field of the
//!   triggering event's payload, and a loop of a script data model is its
//!   engine's.
//! - **Arguments.** Reading a typed argument needs the *triggering event's*
//!   payload in scope, which happens only on a `<transition>`. There, every
//!   `<sce:arg>` is a bare `_event.data.<field>` reference resolving to a
//!   declared, payload-eligible field on that event's imported EventSchema.
//!   `<onentry>`/`<onexit>`/initial content runs with no triggering event, so
//!   only a *no-argument* action is admissible there; it lowers to a bare
//!   host-trait call.
//! - **Consistency.** A `name` reused across call sites must carry the same
//!   argument types every time, so a single generated trait method serves
//!   them all.
//!
//! Anything outside this contract — a literal/derived argument, an unknown
//! field, an enum-typed schema, an arg-bearing action off a transition, or a
//! nested placement — is rejected at the validation stage rather than silently
//! routed through a script engine. The construct is engine-free *by
//! definition*, so it never degrades to a runtime fallback.

use crate::forge::payload_fields::host_param_type;
use crate::{letter_case, literal_escape, member_spelling};

use crate::forge::codegen_matrix::no_swift_emitter;
use crate::forge::error::{
    ForgeError, Located, RelatedRole, RelatedSite, SourceLocation, ValidationError,
};
use crate::forge::event_schema_check::schema_is_native_payload_eligible;

use crate::forge::model::{EntrySchema, EntryType, ForgeKind, SceType};
use crate::language::Language;
use crate::model::{Action, BlockContentMut, ContentSite, Param, SCXMLModel};
use std::collections::{BTreeMap, BTreeSet};

const ACTION_TYPE: &str = "native_action";
const EVENT_DATA_PREFIX: &str = "_event.data.";

/// The symbolic name of the host operation that answers the host a child is
/// built with (docs/adr/0005, decision 6). A child's machine takes the host that
/// performs its acts when it is built (§scxml-6.4.1), its first `<onentry>` may
/// already perform one, so its parent obtains it each time the invocation
/// starts: `actions_for_<invoke>` for an
/// `<invoke type="scxml">`, and `actions_for_<invoke>_0j_<stem>` for one
/// candidate of a hybrid `<invoke>`, each candidate being a different document
/// with its own acts. `field_suffix` is
/// [`crate::model::InvokeBase::field_suffix`], the invoke's identifier, and a
/// candidate's is [`crate::model::invoke_candidate_identifier`], so no two
/// operations of one interface share a name. Spelled per language by
/// [`method_name`], as an act's name is, so one interface holds both.
fn host_operation(field_suffix: &str, candidate_stem: Option<&str>) -> String {
    match candidate_stem {
        None => format!("actions_for_{field_suffix}"),
        Some(stem) => format!(
            "actions_for_{}",
            crate::model::invoke_candidate_identifier(field_suffix, stem)
        ),
    }
}

/// One child the parent obtains a host for: what [`host_operation`] names and
/// the `<invoke>` it belongs to.
struct ChildHostSite {
    operation: String,
    invoke_id: String,
}

/// Every child of `model` that declares `<sce:action>`s: each
/// `<invoke type="scxml">` whose child does, and each candidate of a hybrid
/// `<invoke>` that does, in the order of the sorted states.
fn child_host_sites(model: &SCXMLModel) -> Vec<ChildHostSite> {
    let mut sites = Vec::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            match invoke {
                crate::model::Invoke::Scxml(info) if info.common.child_declares_host_acts => {
                    sites.push(ChildHostSite {
                        operation: host_operation(&info.common.base.field_suffix, None),
                        invoke_id: info.common.base.invoke_id.clone(),
                    });
                }
                crate::model::Invoke::Hybrid(info) => {
                    for candidate in info
                        .candidates
                        .iter()
                        .filter(|c| c.child_declares_host_acts)
                    {
                        sites.push(ChildHostSite {
                            operation: host_operation(
                                &info.common.base.field_suffix,
                                Some(&candidate.stem),
                            ),
                            invoke_id: info.common.base.invoke_id.clone(),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    sites
}

/// If `expr` is exactly a `_event.data.<field>` reference, return `<field>`.
/// Any other shape (literal, arithmetic, datamodel id, nested path) returns
/// `None` — those are rejected by [`validate`].
fn arg_field(expr: &str) -> Option<&str> {
    let field = expr.trim().strip_prefix(EVENT_DATA_PREFIX)?;
    if !field.is_empty() && field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Some(field)
    } else {
        None
    }
}

fn is_native(action: &Action) -> bool {
    action.action_type == ACTION_TYPE
}

/// The events whose typed payload an `<sce:action>` with arguments reads, under
/// a data model other than `sce-static`: the event of each transition whose
/// content calls one, which [`validate`] binds to that event's schema. They are
/// the events [`render`] adds to every generated lane's typed channel, and the
/// ones the Interpreter's door reads beside the typed guards' (docs/adr/0086,
/// section 4.4).
pub fn argument_payload_events(model: &SCXMLModel) -> BTreeSet<String> {
    model
        .states
        .values()
        .flat_map(|state| state.transitions.iter())
        .filter(|transition| {
            transition
                .actions
                .iter()
                .any(|action| is_native(action) && !action.params.is_empty())
        })
        .map(|transition| transition.event.clone())
        .collect()
}

/// `true` iff `model` declares any `<sce:action>` anywhere (transitions,
/// entry/exit, or nested executable content). The non-Rust backends call
/// this to refuse the construct with a clear `generate/unsupported-feature`
/// diagnostic instead of failing on a missing per-language action template.
pub fn document_has_native_actions(model: &SCXMLModel) -> bool {
    written_actions(model).any(|a| first_native(a).is_some())
}

/// The first `<sce:action>` of `model` that stands inside an `<if>` or a
/// `<foreach>` rather than directly in its block, in the order of the sorted
/// states (docs/adr/0167, D3): what a backend that lowers no call there yet
/// refuses by name (D5).
pub(crate) fn first_nested_native(model: &SCXMLModel) -> Option<&Action> {
    written_actions(model)
        .filter(|a| !is_native(a))
        .find_map(first_native)
}

/// The actions written directly in every block of `model`'s executable
/// content ([`SCXMLModel::content_blocks`]): each transition's, each
/// `<onentry>`'s and `<onexit>`'s, each `<initial>`'s and each
/// `<history>`'s default transition's. What each nests is reached through
/// them.
fn written_actions(model: &SCXMLModel) -> impl Iterator<Item = &Action> {
    model
        .content_blocks()
        .into_iter()
        .flat_map(|block| block.actions())
}

/// Find the first native `<sce:action>` at or below `action` (covering the
/// nested `<if>`/`<foreach>` executable-content trees).
fn first_native(action: &Action) -> Option<&Action> {
    if is_native(action) {
        return Some(action);
    }
    action
        .nested_blocks()
        .into_iter()
        .flat_map(|block| block.actions.iter())
        .find_map(first_native)
}

/// The first `<sce:action>` at or below `action` one of whose arguments reads
/// `_event.data`, as it is written: what the one decision of what each
/// lowering lowers of a composed value asks of a transition whose event's
/// schema holds a composition
/// ([`crate::forge::event_schema_check::ComposedLowering::host_arguments`]).
pub(crate) fn first_reading_event_data(action: &Action) -> Option<&Action> {
    if is_native(action) {
        return action
            .params
            .iter()
            .any(|arg| crate::forge::expr::references_event_data_lexically(&arg.expr))
            .then_some(action);
    }
    action
        .nested_blocks()
        .into_iter()
        .flat_map(|block| block.actions.iter())
        .find_map(first_reading_event_data)
}

fn located_on_action(
    action: &Action,
    diag_label: &str,
    err: ValidationError,
) -> Located<ForgeError> {
    located_at(action.source_location.as_ref(), diag_label, err)
}

/// Where `action`'s `name` is written, which a site that reports the name as
/// its `actual` stands at (SCE_ERROR_CONTRACT.md §2.2).
fn name_written_at(action: &Action) -> Option<SourceLocation> {
    written_at(action, "name")
}

/// Where `action`'s attribute `attribute` is written, which a site that
/// reports its value as `actual` stands at (SCE_ERROR_CONTRACT.md §2.2): the
/// value's start when its spelling places it, the element's start otherwise.
fn written_at(action: &Action, attribute: &str) -> Option<SourceLocation> {
    let element = action.source_location.clone()?;
    Some(
        match action
            .spellings
            .get(attribute)
            .and_then(|value| value.value())
        {
            Some(written) => SourceLocation {
                line: Some(written.row),
                col: Some(written.col),
                ..element
            },
            None => element,
        },
    )
}

/// A refusal at a recorded position, or file-scoped when none was
/// recorded.
fn located_at(
    at: Option<&SourceLocation>,
    diag_label: &str,
    err: ValidationError,
) -> Located<ForgeError> {
    let (line, col) = at.map_or((None, None), |l| (l.line, l.col));
    Located::new(ForgeError::Validation(Box::new(err)), diag_label, line, col)
}

fn placement_err(action: &Action, diag_label: &str, detail: &str) -> Located<ForgeError> {
    located_on_action(
        action,
        diag_label,
        ValidationError::NativeActionPlacement {
            name: action.native_action_name.clone(),
            detail: detail.to_string(),
        },
    )
}

/// A refusal of the action's arguments as a whole, on the action's row,
/// where its name is.
fn argument_err(action: &Action, diag_label: &str, detail: String) -> Located<ForgeError> {
    located_on_action(
        action,
        diag_label,
        ValidationError::NativeActionArgument {
            name: action.native_action_name.clone(),
            detail,
            observed: action.native_action_name.clone(),
        },
    )
}

/// A refusal of one argument, on its `<sce:arg>` row, where its `expr`
/// is — not on the action's, which does not hold it.
fn one_argument_err(
    action: &Action,
    arg: &Param,
    diag_label: &str,
    detail: String,
) -> Located<ForgeError> {
    located_at(
        arg.source_location
            .as_ref()
            .or(action.source_location.as_ref()),
        diag_label,
        ValidationError::NativeActionArgument {
            name: action.native_action_name.clone(),
            detail,
            observed: arg.expr.clone(),
        },
    )
}

/// Backend-neutral canonical name for a payload field type, used as the
/// signature-comparison key and in the conflict diagnostic. Enum is included
/// for exhaustiveness but never reached — enum-typed payloads are rejected by
/// the eligibility check before signatures are collected.
pub(crate) fn canonical_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "uint8",
        SceType::Uint16 => "uint16",
        SceType::Uint32 => "uint32",
        SceType::Uint64 => "uint64",
        SceType::Int8 => "int8",
        SceType::Int16 => "int16",
        SceType::Int32 => "int32",
        SceType::Int64 => "int64",
        SceType::Float32 => "float32",
        SceType::Float64 => "float64",
        SceType::Bool => "bool",
        SceType::String => "string",
        SceType::Bytes => "bytes",
        SceType::Enum(_) => "enum",
    }
}

/// [`canonical_type`] of an argument's declared type, which tells a value from
/// the same value that may be absent: `int64` from `optional<int64>`
/// (docs/adr/0055, step 10). The host method one name declares has one
/// parameter type for each position, so two calls that disagree on it — one
/// passing `x`, an optional, and another a plain `int64` — are a signature
/// conflict like any other, and nothing is coerced to make them agree.
fn canonical_argument_type(ty: &EntryType) -> String {
    match ty {
        EntryType::Scalar(scalar) => canonical_type(scalar).to_string(),
        EntryType::Optional { elem } => format!("{OPTIONAL_PREFIX}{}>", canonical_type(elem)),
    }
}

/// The payload scope available to a `<sce:action>` at its host position.
///
/// A native action lowers to a host-trait call whose arguments, if any, are
/// read from the *triggering event's* typed payload. That payload is in scope
/// only on a `<transition>`; an `<onentry>`/`<onexit>` block or initial
/// executable content runs with no triggering event, so only a no-argument
/// action is admissible there.
enum PayloadScope<'a> {
    /// Direct `<transition>` child: the triggering event and its imported
    /// EventSchema (if any) are in scope, so arguments are permitted.
    Transition {
        event: &'a str,
        schema: Option<&'a EntrySchema>,
        /// The fields of the payload proven present where the action stands
        /// (docs/adr/0055): those the transition's `cond` tests, less each
        /// one an action before it writes.
        proven: crate::forge::narrowing::Facts,
    },
    /// `<onentry>`/`<onexit>`/initial executable content: no triggering event,
    /// hence no typed payload. Only a no-argument action is admissible.
    Eventless,
}

/// Validate every `<sce:action>` in `scxml` against the v1 contract.
///
/// `imported_schemas` is the per-statechart `event → EntrySchema` view
/// (the same map [`crate::forge::event_schema_check::check`] consumes), which
/// an argument is a field of under a data model other than `sce-static`. Under
/// `sce-static` an argument is typed in the document's scope, where
/// `_event.data` is what every reader of the transition reads it as
/// ([`crate::forge::type_ctx::StaticScope::event_data`]): the record of the
/// event's schema whole, of entries or holding a composition alike.
/// Returns the first failing diagnostic; `Ok(())` when there are no native
/// actions or all satisfy the contract.
pub fn validate(
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let signatures = collect_signatures(scxml, imported_schemas, diag_label)?;
    check_releases(scxml, diag_label)?;
    check_host_operations(scxml, &signatures, diag_label)
}

/// For each host operation `scxml` declares, the type of each of its arguments,
/// in the document's order, as [`canonical_argument_type`] writes it (`bytes`,
/// `optional<int64>`): what a scenario that records the calls its machine made of
/// its host reads to know where an absent argument is written as `null`
/// (docs/adr/0055, step 10) and where a byte string is. Empty for a document
/// [`validate`] refuses, and for one that declares no action.
pub fn argument_types(scxml: &SCXMLModel) -> BTreeMap<String, Vec<String>> {
    match collect_signatures(scxml, &scxml.entry_event_schemas(), "") {
        Ok(signatures) => signatures
            .into_iter()
            .map(|(name, (types, _, _))| (name, types))
            .collect(),
        Err(_) => BTreeMap::new(),
    }
}

/// For each host operation `scxml` declares, whether each of its arguments may
/// be absent, in the document's order (docs/adr/0055, step 10): each type of
/// [`argument_types`] that is `optional<T>`.
pub fn arguments_that_may_be_absent(scxml: &SCXMLModel) -> BTreeMap<String, Vec<bool>> {
    argument_types(scxml)
        .into_iter()
        .map(|(name, types)| {
            let absent = types
                .iter()
                .map(|ty| ty.starts_with(OPTIONAL_PREFIX))
                .collect();
            (name, absent)
        })
        .collect()
}

/// How [`canonical_argument_type`] begins the name of a type that may be absent.
const OPTIONAL_PREFIX: &str = "optional<";

/// The type of an argument that lends (`<sce:arg lent="true">`, docs/adr/0111,
/// D7), as a signature writes it: the view that holds the slot a byte string
/// lies in, which a host reads as the bytes and may keep the slot of.
pub const LENT_BYTES: &str = "lent bytes";

/// The document-wide signature table of `scxml`'s host operations, each name
/// registered at its first call site and every later call held to it.
fn collect_signatures(
    scxml: &SCXMLModel,
    imported_schemas: &BTreeMap<String, EntrySchema>,
    diag_label: &str,
) -> Result<SignatureTable, Located<ForgeError>> {
    // Document-wide signature table: a `name` that recurs — on any transition
    // or in any entry/exit/initial block — must carry the same argument types
    // every time, so a single generated `Actions` trait method serves every
    // call site. Detecting a conflict here is fail-fast at SCE's own validation
    // stage rather than deferring it to a type error in the downstream compiler.
    let mut signatures = SignatureTable::new();
    // Under `datamodel="sce-static"` an argument is any typed expression over
    // the document's scope, not only a payload field (SCE Accepted Subset
    // §2.15), so the arguments are judged against that scope.
    let static_scope = crate::forge::type_ctx::StaticScope::of(scxml);
    let records = scxml.entry_records();
    let static_host = static_scope.as_ref().map(|scope| StaticHostScope {
        scope,
        records: &records,
        seams: &scxml.imported_seams,
        slot_index: scxml.host_handle_record(crate::model::SLOT_INDEX_SRC),
    });
    let received = scxml.received_events();

    for block in scxml.content_blocks() {
        let Some(transition) = block.transition() else {
            // Eventless positions: <onentry>/<onexit> blocks, an <initial>
            // transition's executable content, and a <history>'s default
            // transition content, wherever the history is entered from. No
            // triggering event is in scope, so only a no-argument native
            // action is admissible.
            for action in block.actions() {
                check_placement(
                    action,
                    &PayloadScope::Eventless,
                    static_host.as_ref(),
                    &mut signatures,
                    diag_label,
                )?;
            }
            continue;
        };
        // The event whose payload the content reads: the one the
        // transition names, or the message a receive branch takes.
        let trigger = transition.payload_event(&received);
        let mut proven = facts_of_condition(transition);
        for action in &transition.actions {
            let scope = PayloadScope::Transition {
                event: trigger,
                schema: imported_schemas.get(trigger),
                proven: proven.clone(),
            };
            check_placement(
                action,
                &scope,
                static_host.as_ref(),
                &mut signatures,
                diag_label,
            )?;
            proven = proven.after(&crate::forge::narrowing::Writes::of(action));
        }
    }
    Ok(signatures)
}

/// The fields of the payload proven present where the content of `transition`
/// begins: a test of a payload field in the `cond` proves it in the content, as
/// the statechart's judge reads it
/// ([`crate::forge::narrowing::Facts::of_payload`]). Read by validation and by
/// the lowering of each call, so an argument is judged under the same facts in
/// both and a `.value` the first admitted is not refused by the second.
fn facts_of_condition(transition: &crate::model::Transition) -> crate::forge::narrowing::Facts {
    if transition.is_cpp_condition || transition.is_kt_condition {
        crate::forge::narrowing::Facts::none()
    } else {
        crate::forge::narrowing::proves_written(&transition.cond, true).of_payload()
    }
}

/// One site where a machine states a duty — an action whose effect is `duty`
/// (docs/adr/0038, decision 5) — as the stdout manifest's `host_duties` carries
/// it. A consumer that wires a host reads it to see what the machine depends on
/// the host performing, and may gate on it; the build only publishes it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HostDutyRecord {
    /// The machine, by its document's stem: a document-set run reports every
    /// member's duties, and a state id alone does not say whose.
    pub machine: String,
    /// The action's name, as the document spells it.
    pub action: String,
    /// The state the action sits in.
    pub state: String,
    /// Where in the state it sits: `entry`, `exit`, `transition`, `initial`
    /// or `history-default`.
    pub on: &'static str,
    /// The action that gives the duty back, when the document names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub released_by: Option<String>,
}

/// Every duty `model` states, in the order of its sorted states and, within a
/// state, `entry`, `exit`, `initial`, `history-default`, then its transitions.
/// A duty inside an `<if>` or a `<foreach>` is a duty per call
/// (docs/adr/0167, D4), stated where the block that holds it sits.
pub fn host_duty_records(model: &SCXMLModel) -> Vec<HostDutyRecord> {
    let mut records = Vec::new();
    for block in model.content_blocks() {
        let on = match block.site {
            ContentSite::Entry(_) => "entry",
            ContentSite::Exit(_) => "exit",
            ContentSite::Initial => "initial",
            ContentSite::HistoryDefault(_) => "history-default",
            ContentSite::Transition(_) => "transition",
        };
        for written in block.actions() {
            written.walk(&mut |action| {
                if is_native(action) && action.native_action_effect == "duty" {
                    records.push(HostDutyRecord {
                        machine: model.name.clone(),
                        action: action.native_action_name.clone(),
                        state: block.state.to_string(),
                        on,
                        released_by: (!action.native_action_released_by.is_empty())
                            .then(|| action.native_action_released_by.clone()),
                    });
                }
            });
        }
    }
    records
}

/// Whether `model` states any duty. Drives the host seam each backend opens for
/// a duty: the realization member of the interface and the refusal of a host
/// that only simulates.
pub fn document_has_duties(model: &SCXMLModel) -> bool {
    natives(model)
        .into_iter()
        .any(|a| a.native_action_effect == "duty")
}

/// Every `<sce:action>` of `model`, wherever it sits, inside an `<if>` or a
/// `<foreach>` included (docs/adr/0167, D3).
fn natives(model: &SCXMLModel) -> Vec<&Action> {
    let mut natives = Vec::new();
    for written in written_actions(model) {
        written.walk(&mut |action| {
            if is_native(action) {
                natives.push(action);
            }
        });
    }
    natives
}

/// A refusal of a `released-by`, on the action that states it, where the
/// release it names is written: the record's `actual` is that name.
fn release_err(action: &Action, diag_label: &str, detail: String) -> Located<ForgeError> {
    located_at(
        written_at(action, "released-by").as_ref(),
        diag_label,
        ValidationError::NativeActionRelease {
            name: action.native_action_name.clone(),
            released_by: action.native_action_released_by.clone(),
            detail,
        },
    )
}

/// docs/adr/0038, decision 2: a duty an `<onentry>` takes names the action that
/// gives it back, and that action runs on the `<onexit>` of the same state, so
/// every way out of the state releases what the entry took.
///
/// A `released-by` is judged on four counts: it sits on an action that is a
/// direct child of an `<onentry>` (nowhere else is there an entry to pair an
/// exit with, and a release performed once on the exit could not name which
/// of a loop's or a branch's calls it gives back, docs/adr/0167, D4), that
/// action is a duty (a notice takes nothing), the release it names is an action
/// the document declares, and the release is a duty on this state's `<onexit>`
/// (a release the host may drop leaves the entry's duty held).
fn check_releases(scxml: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    // What each name states, for judging a release by what it is. The one
    // effect per name is already held by `register_signature`.
    let effects: BTreeMap<&str, &str> = natives(scxml)
        .into_iter()
        .map(|a| {
            (
                a.native_action_name.as_str(),
                a.native_action_effect.as_str(),
            )
        })
        .collect();

    for block in scxml.content_blocks() {
        let state_id = block.state;
        let mut released = Vec::new();
        for written in block.actions() {
            written.walk(&mut |action| {
                if is_native(action) && !action.native_action_released_by.is_empty() {
                    released.push(action);
                }
            });
        }
        for action in released {
            let on_entry = matches!(block.site, ContentSite::Entry(_))
                && block.actions().iter().any(|a| std::ptr::eq(a, action));
            if !on_entry {
                return Err(release_err(
                    action,
                    diag_label,
                    "released-by is stated only on an action that is a direct child of an \
                     <onentry>: it names the action of the same state's <onexit> that gives \
                     back what the entry took"
                        .to_string(),
                ));
            }
            if action.native_action_effect != "duty" {
                return Err(release_err(
                    action,
                    diag_label,
                    format!(
                        "a {} takes nothing to release; released-by belongs to an action \
                         whose effect is duty",
                        action.native_action_effect
                    ),
                ));
            }
            let release = &action.native_action_released_by;
            let Some(release_effect) = effects.get(release.as_str()) else {
                return Err(release_err(
                    action,
                    diag_label,
                    "names no <sce:action> of this document".to_string(),
                ));
            };
            let on_exit = scxml.states.get(state_id).is_some_and(|state| {
                state
                    .on_exit_blocks
                    .iter()
                    .flatten()
                    .any(|a| is_native(a) && a.native_action_name == *release)
            });
            if !on_exit {
                return Err(release_err(
                    action,
                    diag_label,
                    format!(
                        "'{release}' is not performed on the <onexit> of state '{state_id}', \
                         whose <onentry> takes this duty: a way out of the state would not \
                         release it"
                    ),
                ));
            }
            if *release_effect != "duty" {
                return Err(release_err(
                    action,
                    diag_label,
                    format!(
                        "'{release}' is a {release_effect}, which the host may drop, so the \
                         duty it is to release would stay held; make it a duty"
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Every spelling `name` has as a method of some backend's host interface
/// ([`method_name`] for each language that emits a statechart, the only ones
/// that write a host interface), each with its language.
fn method_spellings(name: &str) -> impl Iterator<Item = MethodSpelling> + '_ {
    crate::forge::codegen_matrix::emitting(ForgeKind::Statechart)
        .map(move |lang| (lang.canonical_name(), method_name(lang, name)))
}

/// A method's name as one backend writes it: the backend's canonical name, and
/// the spelling.
type MethodSpelling = (&'static str, String);

/// Each act of the document, by every spelling of its name.
type ActsBySpelling<'a> = BTreeMap<MethodSpelling, (&'a String, &'a Option<SourceLocation>)>;

/// The host interface carries two kinds of operation in one namespace: the acts
/// the document names and, for each child that declares acts of its own, the
/// operation that answers the child's host ([`host_operation`]). A name both
/// kinds spell the same, in the case any one backend writes it in, would be one
/// method serving two meanings there, so it is refused at the construct that
/// came second, as a conflict of signatures is.
///
/// Two children's operations are never one method, so they are not compared:
/// each is built from its invoke's identifier, or its candidate's
/// ([`crate::model::invoke_identifier`],
/// [`crate::model::invoke_candidate_identifier`]), and no two of those share a
/// spelling in any case. An act is any name its author chose, so it is held
/// to every spelling of every operation.
fn check_host_operations(
    scxml: &SCXMLModel,
    signatures: &SignatureTable,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let acts: ActsBySpelling<'_> = signatures
        .iter()
        .flat_map(|(name, (_, at, _))| {
            method_spellings(name).map(move |spelled| (spelled, (name, at)))
        })
        .collect();
    for site in child_host_sites(scxml) {
        for spelled in method_spellings(&site.operation) {
            if let Some((name, at)) = acts.get(&spelled) {
                return Err(located_at(
                    at.as_ref(),
                    diag_label,
                    ValidationError::NativeActionSignatureConflict {
                        name: (*name).clone(),
                        detail: format!(
                            "is also the host operation that answers the host of the child \
                             <invoke id=\"{}\"> starts, as {} spells it; rename the act or \
                             the invoke",
                            site.invoke_id, spelled.0
                        ),
                    },
                ));
            }
        }
    }
    Ok(())
}

/// What a host action's arguments are typed in under `datamodel="sce-static"`:
/// the document's scope, and its records by alias, which a loop over records
/// binds its item as ([`crate::forge::static_datamodel::foreach_variables`]).
struct StaticHostScope<'s> {
    scope: &'s crate::forge::type_ctx::StaticScope,
    records: &'s BTreeMap<String, EntrySchema>,
    /// The seams the document imports, by alias: when it imports one, every
    /// `<sce:action>` is a call of an operation of one (docs/adr/0170, the
    /// amendment of order step 6, item 8).
    seams: &'s BTreeMap<String, crate::forge::seam_call::ImportedSeam>,
    /// The alias the document holds the record of a generational index under
    /// (`sce:std/collection/slot_index.scxml`, docs/adr/0111, D4), which a
    /// handle of a link's instance or of a host's entry is held in; `None` for
    /// a document that holds none.
    slot_index: Option<&'s str>,
}

/// Validate one executable-content `action` against the payload scope of its
/// host position, registering the signature of each `<sce:action>` it is or
/// holds in the document-wide table.
///
/// Under `datamodel="sce-static"` a host action stands wherever executable
/// content stands (docs/adr/0167, D3), and each is typed in the scope where it
/// stands ([`check_static_placement`]). Under any other data model one nested
/// inside `<if>`/`<foreach>` is rejected: its argument names a field of the
/// triggering event's payload, and a loop of a script data model is its
/// engine's.
fn check_placement(
    action: &Action,
    scope: &PayloadScope,
    static_host: Option<&StaticHostScope<'_>>,
    signatures: &mut SignatureTable,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if let Some(host) = static_host {
        // Nothing is typed where no host action stands.
        if first_native(action).is_none() {
            return Ok(());
        }
        let (trigger, proven) = match scope {
            PayloadScope::Transition { event, proven, .. } => (Some(*event), proven.clone()),
            PayloadScope::Eventless => (None, crate::forge::narrowing::Facts::none()),
        };
        // `_event.data` is what the judge of the transition's `cond` and of
        // its `<assign>`s reads it as: one answer, asked of the scope.
        let paths = host.scope.event_data(trigger);
        let ctx = host.scope.ctx(&paths, &[]).proving(proven);
        return check_static_placement(action, &ctx, host, signatures, diag_label);
    }
    if is_native(action) {
        let sig = signature_of(action, scope, diag_label)?;
        register_signature(action, sig, signatures, diag_label)
    } else if let Some(na) = first_native(action) {
        Err(placement_err(
            na,
            diag_label,
            "supported only as a direct child of <transition>/<onentry>/<onexit>/\
             initial executable content under a data model other than sce-static \
             (found nested inside <if>/<foreach>)",
        ))
    } else {
        Ok(())
    }
}

/// `action` under `datamodel="sce-static"`, read in `ctx`, the scope where it
/// stands: a `<sce:action>` registers its signature, each argument typed in
/// `ctx` ([`static_signature`]), as a direct one does; the body of a
/// `<foreach>` is read with the loop's variables bound and the blocks of an
/// `<if>` under the facts each runs under, as the judge of the document's
/// expressions reads them ([`crate::forge::static_datamodel`]), so a call is
/// typed over the names it reads at any depth (docs/adr/0167, D3).
fn check_static_placement(
    action: &Action,
    ctx: &crate::forge::types::TypeCtx<'_>,
    host: &StaticHostScope<'_>,
    signatures: &mut SignatureTable,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if is_native(action) {
        // docs/adr/0170, the amendment of order step 6, item 8: a statechart that
        // imports a seam calls every act through one, and such a call is no
        // operation of the machine's host, so it registers no signature.
        if !host.seams.is_empty() {
            return check_seam_action(action, ctx, host.scope, host.seams, diag_label);
        }
        let sig = static_signature(action, host, ctx, diag_label)?;
        return register_signature(action, sig, signatures, diag_label);
    }
    if first_native(action).is_none() {
        return Ok(());
    }
    if action.action_type == "foreach" {
        let walk = crate::forge::static_datamodel::loop_walk(host.scope, ctx, &action.array);
        // A loop whose list this data model does not walk, or that names no
        // item, binds nothing its body could be typed over: the judge of the
        // document's expressions, which runs after this check, refuses it
        // (`crate::forge::static_datamodel::check`).
        let Some(element) = walk
            .element
            .as_ref()
            .filter(|_| !action.item.trim().is_empty())
        else {
            return Ok(());
        };
        let variables = crate::forge::static_datamodel::foreach_variables(
            host.scope,
            host.records,
            action,
            element,
            walk.key.as_ref(),
        );
        let mut inner = variables.bind(ctx);
        // A fact proven before the loop holds in its body only if nothing in
        // the body ends it (docs/adr/0055, section 3).
        inner.proven = crate::forge::narrowing::loop_entry(&ctx.proven, &action.actions);
        return check_static_block(&action.actions, &inner, host, signatures, diag_label);
    }
    for (block, _, facts) in
        crate::forge::static_datamodel::nested_blocks_proving(&ctx.proven, action)
    {
        check_static_block(
            block.actions,
            &crate::forge::static_datamodel::proving(ctx, &facts),
            host,
            signatures,
            diag_label,
        )?;
    }
    Ok(())
}

/// Each action of `actions`, a block read in `ctx`, by
/// [`check_static_placement`]: each under the facts `ctx` holds where the
/// block is entered, less each one an action before it may write.
fn check_static_block(
    actions: &[Action],
    ctx: &crate::forge::types::TypeCtx<'_>,
    host: &StaticHostScope<'_>,
    signatures: &mut SignatureTable,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let mut proven = ctx.proven.clone();
    for action in actions {
        check_static_placement(
            action,
            &crate::forge::static_datamodel::proving(ctx, &proven),
            host,
            signatures,
            diag_label,
        )?;
        proven = proven.after(&crate::forge::narrowing::Writes::of(action));
    }
    Ok(())
}

/// Judge `action`, read in `ctx`, as a call of an operation of one of `seams`
/// (docs/adr/0170, the amendment of order step 6, item 8): its name is
/// `<alias>.<operation>`, an operation of no result of a seam the document
/// imports, whose every parameter one `<sce:arg name>` gives, held to the
/// parameter's type where it is written, and whose evaluation cannot fail (one
/// that can is assigned to a variable first). A parameter that is a list of a
/// count is given the name of a list variable of `scope` whose type fits it
/// ([`crate::forge::seam_call::named_argument`]). Each refusal is
/// `validation/seam-call`.
fn check_seam_action(
    action: &Action,
    ctx: &crate::forge::types::TypeCtx<'_>,
    scope: &crate::forge::type_ctx::StaticScope,
    seams: &BTreeMap<String, crate::forge::seam_call::ImportedSeam>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let written = action.native_action_name.as_str();
    let construct = format!("<sce:action name=\"{written}\">");
    let refuse = |at: Option<&SourceLocation>, observed: &str, detail: String| {
        located_at(
            at,
            diag_label,
            ValidationError::SeamCall {
                construct: construct.clone(),
                observed: observed.to_string(),
                detail,
            },
        )
    };
    let at_name = name_written_at(action);
    let Some((alias, operation)) = crate::forge::seam_call::split_operation(written) else {
        return Err(refuse(
            at_name.as_ref(),
            written,
            "a statechart that imports a seam calls every <sce:action> through one: name it \
             <alias>.<operation>, the alias of a seam the document imports, then an operation \
             the seam declares"
                .to_string(),
        ));
    };
    let found = crate::forge::seam_call::called(seams, alias, operation)
        .map_err(|why| refuse(at_name.as_ref(), &why.observed, why.detail))?;
    // An action runs within the step that takes it, and a call of an
    // operation that waits ends off the engine's thread, its completion an
    // event of an invocation (docs/adr/0243, D1).
    if found.operation.waits {
        return Err(refuse(
            at_name.as_ref(),
            written,
            format!(
                "the operation '{operation}' waits (waits=\"true\"): its call ends off the \
                 engine's thread and completes as an invocation does, and an action ends where \
                 it starts: call it by <invoke type=\"{}\" sce:operation=\"{written}\">",
                crate::forge::seam_call::SEAM_INVOKE_TYPE
            ),
        ));
    }
    if found.operation.result.is_some() {
        return Err(refuse(
            at_name.as_ref(),
            written,
            format!(
                "the operation '{operation}' answers a value, and an action answers nothing: \
                 call it by <invoke type=\"{}\" sce:operation=\"{written}\">, whose completion \
                 carries the result",
                crate::forge::seam_call::SEAM_INVOKE_TYPE
            ),
        ));
    }
    let at_arg = |arg: &Param| {
        arg.source_location
            .clone()
            .or_else(|| action.source_location.clone())
    };
    if let Some(unnamed) = action.params.iter().find(|arg| arg.name.is_empty()) {
        return Err(refuse(
            at_arg(unnamed).as_ref(),
            &unnamed.expr,
            format!(
                "an argument of a call of a seam names the parameter it gives: write \
                 <sce:arg name=\"...\" expr=\"{}\"/>",
                unnamed.expr
            ),
        ));
    }
    crate::forge::seam_call::hold_arguments(
        &found.params,
        action.params.iter().map(|arg| arg.name.as_str()),
        written,
        "sce:arg",
    )
    .map_err(|(given, why)| {
        let at = match given {
            Some(i) => at_arg(&action.params[i]),
            None => at_name.clone(),
        };
        refuse(at.as_ref(), &why.observed, why.detail)
    })?;
    for arg in &action.params {
        let ty = found
            .params
            .iter()
            .find(|(name, _)| *name == arg.name)
            .map(|(_, ty)| ty)
            .expect("held: every argument names a parameter");
        // A list is no value an expression reads, and a byte string that may
        // be absent none an expression of C11 makes: its argument names the
        // variable that holds it, which is judged as that name and no
        // expression.
        if crate::forge::seam_call::given_by_name(ty) {
            crate::forge::seam_call::named_argument(scope, &arg.expr, &arg.name, ty)
                .map_err(|why| refuse(at_arg(arg).as_ref(), &arg.expr, why))?;
            continue;
        }
        let place = |refusal: crate::forge::expr::Refusal| {
            crate::forge::error::Located::in_file(
                crate::forge::expression_site::ExpressionSite::new(
                    &arg.expr,
                    arg.expr_spelling.as_ref(),
                )
                .place(refusal),
                diag_label,
            )
        };
        let lowered = crate::forge::expr::transpile_into_receiving(
            &arg.expr,
            crate::forge::expr::ExprTarget::Rust,
            ctx,
            &std::collections::HashMap::new(),
            crate::forge::types::InferredType::of_value(ty),
        )
        .map_err(&place)?;
        if lowered.can_fail {
            return Err(refuse(
                at_arg(arg).as_ref(),
                &arg.expr,
                format!(
                    "the argument '{}' can fail as it is evaluated, and a call of a seam is made \
                     whole or not at all: assign it to a variable first, and pass the variable",
                    arg.expr
                ),
            ));
        }
        // A byte string or a text is lent to the seam in the type its parameter
        // declares, made from the argument under the bound the build proves of
        // it (the amendment for a call that carries a byte string and a text).
        let Some((max, bound)) =
            crate::forge::seam_call::sequence_argument_bound(&arg.expr, ty, ctx)
        else {
            continue;
        };
        let given = crate::forge::expr::judge_into(
            &arg.expr,
            ctx,
            crate::forge::expr::Expected::Hint(crate::forge::types::InferredType::Unknown),
        )
        .map_err(&place)?;
        if matches!(ty, crate::forge::value_type::ValueType::Bytes { .. })
            && given == crate::forge::types::InferredType::Str
            && !crate::forge::seam_call::is_quoted_literal(&arg.expr)
        {
            return Err(refuse(
                at_arg(arg).as_ref(),
                &arg.expr,
                format!(
                    "the parameter '{}' is `{ty}`, a byte string, and the argument '{}' is a \
                     text: a call of a seam converts nothing between a text and a byte string, \
                     so pass a byte string, or declare the parameter a text",
                    arg.name, arg.expr
                ),
            ));
        }
        match bound.map_err(&place)? {
            crate::forge::text_bound::TextBound::Unbounded(why) => {
                return Err(refuse(
                    at_arg(arg).as_ref(),
                    &arg.expr,
                    format!(
                        "the argument '{}' is lent to the seam as its parameter's `{ty}`, made \
                         where the call is built under a bound the build proves, and {}: \
                         assign it to a variable of that type first, and pass the variable",
                        arg.expr,
                        why.describe(arg.expr.trim())
                    ),
                ));
            }
            crate::forge::text_bound::TextBound::Bounded(bytes) if bytes > u64::from(max) => {
                return Err(refuse(
                    at_arg(arg).as_ref(),
                    &arg.expr,
                    format!(
                        "the argument '{}' holds up to {bytes} bytes, past the {max} of the \
                         parameter '{}' (`{ty}`): assign it to a variable of that type first, \
                         whose store is checked, and pass the variable",
                        arg.expr, arg.name
                    ),
                ));
            }
            crate::forge::text_bound::TextBound::Bounded(_) => {}
        }
    }
    Ok(())
}

/// Resolve a direct `<sce:action>`'s signature against its payload scope.
/// On a transition the triggering event's payload is in scope, so arguments
/// are validated against its EventSchema; in an eventless position only a
/// no-argument action is admissible.
fn signature_of(
    action: &Action,
    scope: &PayloadScope,
    diag_label: &str,
) -> Result<Vec<String>, Located<ForgeError>> {
    match scope {
        PayloadScope::Transition { event, schema, .. } => {
            validate_args(action, *schema, event, diag_label)
        }
        PayloadScope::Eventless if action.params.is_empty() => Ok(Vec::new()),
        PayloadScope::Eventless => Err(argument_err(
            action,
            diag_label,
            format!(
                "native action '{}' in <onentry>/<onexit>/initial executable content must \
                 take no arguments: no triggering event (hence no typed `_event.data` \
                 payload) is in scope there. Only a direct <transition> child reads payload.",
                action.native_action_name
            ),
        )),
    }
}

/// A `<sce:action>`'s signature under `datamodel="sce-static"`: each argument
/// judged against `ctx`, the typed scope where the action stands — the
/// document's variables, the triggering event's typed payload when the action
/// is on a transition whose event carries a schema, and the variables of each
/// loop it is inside — and typed as the value it is ([`static_argument_type`]).
///
/// The payload is the record of the event's schema whole
/// ([`crate::forge::type_ctx::StaticScope::event_data`]): a field of an
/// EventSchema, and a field of the record a row of a link carries, of the
/// framer's value it holds as `header` or of the handle it holds as `link`
/// (docs/adr/0111, D1), are each a value an argument reads. The record itself
/// is none, and neither is a record it holds: a host method takes the values
/// of a record's fields.
///
/// An argument may read the datamodel in an eventless position: a variable
/// has a type with no event in sight. Reading `_event.data` there is refused,
/// because no payload is in scope to type it.
fn static_signature(
    action: &Action,
    host: &StaticHostScope<'_>,
    ctx: &crate::forge::types::TypeCtx<'_>,
    diag_label: &str,
) -> Result<Vec<String>, Located<ForgeError>> {
    let static_scope = host.scope;
    let mut sig = Vec::with_capacity(action.params.len());
    for arg in &action.params {
        // A list is not a value a host method takes; refused as it is in
        // every other expression of the document, before its type is asked.
        if let Some(list) = static_scope.list_read_as_value(&arg.expr) {
            return Err(crate::forge::error::Located::in_file(
                crate::forge::expression_site::ExpressionSite::new(
                    &arg.expr,
                    arg.expr_spelling.as_ref(),
                )
                .place(crate::forge::static_datamodel::list_read_refusal(&list)),
                diag_label,
            ));
        }
        // ... nor a map or a set (docs/adr/0108, D2).
        if let Some(map) = static_scope.map_read_as_value(&arg.expr) {
            return Err(crate::forge::error::Located::in_file(
                crate::forge::expression_site::ExpressionSite::new(
                    &arg.expr,
                    arg.expr_spelling.as_ref(),
                )
                .place(crate::forge::static_datamodel::map_read_refusal(&map)),
                diag_label,
            ));
        }
        // ... and neither is the list an imported algorithm returns, which only
        // an <assign> to a list variable takes.
        if let Some(callee) = static_scope
            .whole_list_call(&arg.expr)
            .map(|c| c.alias.clone())
            .or_else(|| static_scope.list_returning_call_used_as_value(&arg.expr))
        {
            return Err(crate::forge::error::Located::in_file(
                crate::forge::expression_site::ExpressionSite::new(
                    &arg.expr,
                    arg.expr_spelling.as_ref(),
                )
                .place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct: format!(
                            "the list `{callee}` returns, as a host action's argument (it is \
                             taken whole by an <assign> to a list variable)"
                        ),
                        observed: Some(callee),
                    }
                    .at(None),
                ),
                diag_label,
            ));
        }
        // ... nor is a whole union, present or absent (docs/adr/0092, section
        // 7): refused by its type, not as a value of no type.
        if let Some(held) = crate::forge::expr::written_place(&arg.expr)
            .and_then(|path| ctx.value_of(&path))
            .filter(|place| crate::forge::static_datamodel::holds_whole_union(&place.ty))
        {
            return Err(one_argument_err(
                action,
                arg,
                diag_label,
                format!(
                    "argument '{}' holds `{}`, and a host method takes no union, present or \
                     absent (docs/adr/0092, section 7): pass its tag or a field its tests prove",
                    arg.expr, held.ty
                ),
            ));
        }
        // ... nor is a record, a variable's or a loop's item: a host method
        // takes the values of its fields (docs/adr/0167, D3).
        if let Some(held) = crate::forge::expr::written_place(&arg.expr)
            .and_then(|path| ctx.value_of(&path))
            .filter(|place| matches!(place.ty, crate::forge::value_type::ValueType::Record { .. }))
        {
            // A handle is the record of a generational index (docs/adr/0111,
            // D4), which a host names an instance by: it crosses as the two
            // values the host's own index is made of.
            let index = matches!(
                &held.ty,
                crate::forge::value_type::ValueType::Record { alias }
                    if host.slot_index == Some(alias.as_str())
            );
            let detail = if index {
                format!(
                    "argument '{}' holds `{}`, the index of a slot and its generation \
                     (docs/adr/0111, D4), and a host method takes no record: pass `{expr}.slot` \
                     and `{expr}.generation`, the two values the host's own index is made of",
                    arg.expr,
                    held.ty,
                    expr = arg.expr.trim()
                )
            } else {
                format!(
                    "argument '{}' holds `{}`, and a host method takes no record: pass each \
                     field it needs, `{}.<field>`",
                    arg.expr,
                    held.ty,
                    arg.expr.trim()
                )
            };
            return Err(one_argument_err(action, arg, diag_label, detail));
        }
        let ty = static_argument_type(ctx, arg).map_err(|refusal| match refusal {
            ArgumentRefusal::Expression(refusal) => crate::forge::error::Located::in_file(
                crate::forge::expression_site::ExpressionSite::new(
                    &arg.expr,
                    arg.expr_spelling.as_ref(),
                )
                .place(refusal),
                diag_label,
            ),
            ArgumentRefusal::Untyped(crate::forge::types::InferredType::Null) => one_argument_err(
                action,
                arg,
                diag_label,
                format!(
                    "argument '{}' has no type a host method could declare: `null` is the \
                         absent value of the optional place it stands in, and an argument stands \
                         in none, so the method's parameter would have no type; pass an optional \
                         value that is absent, a variable declared `optional<T>`",
                    arg.expr
                ),
            ),
            ArgumentRefusal::Untyped(crate::forge::types::InferredType::JsonObject)
            | ArgumentRefusal::Optional(crate::forge::types::InferredType::Optional(
                crate::forge::types::OptionalElem::JsonObject,
            )) => one_argument_err(
                action,
                arg,
                diag_label,
                format!(
                    "argument '{}' is a JSON object of no schema, and a host method takes none, \
                     present or absent ({}): pass the text of a member it needs, \
                     `member(<object>, '<name>')`, or send the object in an event",
                    arg.expr,
                    crate::forge::value_type::JSON_OBJECT_LANDING
                ),
            ),
            ArgumentRefusal::Untyped(ty) => one_argument_err(
                action,
                arg,
                diag_label,
                untyped_argument_reason(ctx, arg, ty),
            ),
            ArgumentRefusal::Optional(ty) => one_argument_err(
                action,
                arg,
                diag_label,
                format!(
                    "argument '{}' is {}, which may be absent, and a host method takes no value \
                     of an enum or of a record, present or absent: pass the number or the text \
                     it stands for, with a default where it may be absent (`?? <value>`)",
                    arg.expr,
                    ty.describe()
                ),
            ),
        })?;
        // An argument that lends hands the host the view that holds a slot in
        // place of the bytes (docs/adr/0111, D7), a parameter of its own type:
        // a call that lends and one that copies are two signatures.
        sig.push(if arg.lent {
            LENT_BYTES.to_string()
        } else {
            canonical_argument_type(&ty)
        });
    }
    Ok(sig)
}

/// Why `arg`, which the expression layer accepted as `ty`, has no type a
/// host method could declare, by what the author wrote: the two branches of a
/// conditional that are of no one type, each with its type
/// ([`crate::forge::expr::branches_of_no_one_type`]); a read of `_event.data`
/// where the event carries a schema, by the type the value read is, which is
/// no value a host method takes; a read of `_event.data` where no event's
/// schema types it; or else a value whose type the static data model tells
/// nowhere.
fn untyped_argument_reason(
    ctx: &crate::forge::types::TypeCtx<'_>,
    arg: &Param,
    ty: crate::forge::types::InferredType,
) -> String {
    if let Some([(consequent, one), (alternate, other)]) =
        crate::forge::expr::branches_of_no_one_type(&arg.expr, ctx)
    {
        return format!(
            "argument '{}' has no type a host method could declare: its branches \
             `{consequent}` and `{alternate}` are {} and {}, and a conditional is of \
             one type only where its branches are; make the two branches one type",
            arg.expr,
            one.describe(),
            other.describe()
        );
    }
    if arg.expr.contains("_event.data") {
        // Typed here: the event carries a schema, and what the argument reads
        // of its record is a value no host method takes.
        if ctx
            .value_of(crate::forge::event_schema_check::EVENT_DATA_PATH)
            .is_some()
        {
            let what = match ty {
                crate::forge::types::InferredType::Unknown => String::new(),
                other => format!(", but {}", other.describe()),
            };
            return format!(
                "argument '{}' has no type a host method could declare: the event's schema \
                 types `_event.data`, and what the argument reads of it is no number, `bool`, \
                 text or byte string{what}",
                arg.expr
            );
        }
        return format!(
            "argument '{}' has no type a host method could declare — \
             `_event.data` is typed only on a transition whose event \
             carries a schema: an EventSchema the document imports, or the \
             record of a row of a link it imports",
            arg.expr
        );
    }
    format!(
        "argument '{}' has no type a host method could declare: the static data \
         model tells no type of its value, so the method's parameter would have none",
        arg.expr
    )
}

/// Why a static argument could not be typed.
pub(crate) enum ArgumentRefusal {
    /// The expression itself was refused by the expression layer.
    Expression(crate::forge::expr::Refusal),
    /// It was accepted, but its type is not one a host method can declare: the
    /// type it has (a list, a record, `null`, a name nothing typed).
    Untyped(crate::forge::types::InferredType),
    /// It is an optional value of an element no host method takes (a value of an
    /// enum or a record, docs/adr/0055): the scalar an optional value is over is
    /// a host method's parameter, [`EntryType::Optional`].
    Optional(crate::forge::types::InferredType),
}

/// The declared type a `<sce:action>` argument is passed as under the static
/// data model: the argument judged against `ctx` and carried as the value it
/// is ([`crate::forge::types::InferredType::to_sce_type`]), or as the optional
/// value it is when the expression may be absent (docs/adr/0055, step 10) — the
/// declared type of a field of an event schema, a scalar or an optional scalar,
/// so no second type stands beside it for a host method to declare. The one
/// reading, shared by validation and by each backend's lowering, so the method a
/// host implements and the call a machine makes cannot disagree.
///
/// A value is not coerced to the type of another call of the same name: an
/// argument that is `optional<int64>` at one call site and `int64` at another is
/// two signatures ([`register_signature`]), as two different widths are.
pub(crate) fn static_argument_type(
    ctx: &crate::forge::types::TypeCtx<'_>,
    arg: &Param,
) -> Result<EntryType, ArgumentRefusal> {
    let ty = crate::forge::expr::judge_into(
        &arg.expr,
        ctx,
        crate::forge::expr::Expected::Hint(crate::forge::types::InferredType::Unknown),
    )
    .map_err(ArgumentRefusal::Expression)?;
    if let crate::forge::types::InferredType::Optional(elem) = ty {
        // A value of an enum or a record is no scalar a host method declares,
        // present or absent.
        return elem
            .scalar()
            .map(|elem| EntryType::Optional { elem })
            .ok_or(ArgumentRefusal::Optional(ty));
    }
    ty.to_sce_type()
        .map(EntryType::Scalar)
        .ok_or(ArgumentRefusal::Untyped(ty))
}

/// The first call of each native action name: the signature every later
/// call must match, where that call is so a conflict can name it, and the
/// effect it states, which every later call must state too (docs/adr/0038).
type SignatureTable = BTreeMap<String, (Vec<String>, Option<SourceLocation>, String)>;

/// Record `sig` for `action.native_action_name` in the document-wide table,
/// rejecting a divergence from a prior occurrence — one generated trait method
/// must serve every call site of a given name, regardless of position. The
/// effect is part of that method's contract: the host that implements it
/// either owes the machine the operation or does not, so a name that is a duty
/// at one site and a notice at another has no one answer to give.
fn register_signature(
    action: &Action,
    sig: Vec<String>,
    signatures: &mut SignatureTable,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    match signatures.get(&action.native_action_name) {
        Some((_, first_at, prev_effect)) if *prev_effect != action.native_action_effect => {
            let refusal = located_at(
                name_written_at(action).as_ref(),
                diag_label,
                ValidationError::NativeActionSignatureConflict {
                    name: action.native_action_name.clone(),
                    detail: format!(
                        "effect '{}' here disagrees with '{prev_effect}' at another call site: \
                         one host operation is either a duty or a notice",
                        action.native_action_effect
                    ),
                },
            );
            Err(match first_at {
                Some(at) => refusal.related_to(RelatedSite {
                    role: RelatedRole::ConflictingUse,
                    location: SourceLocation {
                        file: diag_label.to_string(),
                        line: at.line,
                        col: at.col,
                    },
                    actual: Some(action.native_action_name.clone()),
                }),
                None => refusal,
            })
        }
        Some((prev, first_at, _)) if *prev != sig => {
            let refusal = located_at(
                name_written_at(action).as_ref(),
                diag_label,
                ValidationError::NativeActionSignatureConflict {
                    name: action.native_action_name.clone(),
                    detail: format!(
                        "argument types ({}) here disagree with ({}) at another call site",
                        sig.join(", "),
                        prev.join(", "),
                    ),
                },
            );
            // The call that fixed the signature first, which this one
            // contradicts: the consumer reads it to decide which to change.
            Err(match first_at {
                Some(at) => refusal.related_to(RelatedSite {
                    role: RelatedRole::ConflictingUse,
                    location: SourceLocation {
                        file: diag_label.to_string(),
                        line: at.line,
                        col: at.col,
                    },
                    actual: Some(action.native_action_name.clone()),
                }),
                None => refusal,
            })
        }
        Some(_) => Ok(()),
        None => {
            signatures.insert(
                action.native_action_name.clone(),
                (
                    sig,
                    name_written_at(action),
                    action.native_action_effect.clone(),
                ),
            );
            Ok(())
        }
    }
}

/// Validate one native action's arguments and return its signature — the
/// ordered list of canonical argument type names — for the document-wide
/// consistency check. A no-argument action returns an empty signature.
fn validate_args(
    action: &Action,
    schema: Option<&EntrySchema>,
    event: &str,
    diag_label: &str,
) -> Result<Vec<String>, Located<ForgeError>> {
    // A no-argument native action (e.g. `reset_slot()`) needs no payload and
    // imposes no schema requirement — it lowers to a bare trait call.
    if action.params.is_empty() {
        return Ok(Vec::new());
    }

    let Some(schema) = schema else {
        return Err(argument_err(
            action,
            diag_label,
            format!(
                "has arguments but its triggering event '{event}' imports no EventSchema, \
                 so the argument types cannot be resolved"
            ),
        ));
    };

    // The generated payload struct emits every schema field; an enum-typed
    // field would name an out-of-scope alias. This is the same eligibility
    // rule the typed-guard channel enforces — keep them in lockstep.
    if !schema_is_native_payload_eligible(schema) {
        return Err(argument_err(
            action,
            diag_label,
            format!(
                "event '{event}' carries an enum-typed or optional EventSchema field; native \
                 action arguments require an all-primitive payload schema"
            ),
        ));
    }

    let mut sig = Vec::with_capacity(action.params.len());
    for arg in &action.params {
        let Some(field_name) = arg_field(&arg.expr) else {
            return Err(one_argument_err(
                action,
                arg,
                diag_label,
                format!(
                    "argument '{}' must be a bare `_event.data.<field>` reference \
                     (literal and derived arguments are not supported)",
                    arg.expr
                ),
            ));
        };
        let Some(field) = schema.fields.iter().find(|f| f.id == field_name) else {
            let mut candidates: Vec<String> = schema.fields.iter().map(|f| f.id.clone()).collect();
            candidates.sort();
            candidates.dedup();
            // On the `<sce:arg>` that names the field, not on the action.
            return Err(located_at(
                arg.source_location
                    .as_ref()
                    .or(action.source_location.as_ref()),
                diag_label,
                ValidationError::CrossKindFieldNotFound {
                    importing_kind: ForgeKind::Statechart,
                    importing_name: action.native_action_name.clone(),
                    alias: "_event.data".to_string(),
                    field: field_name.to_string(),
                    imported_kind: ForgeKind::EventSchema,
                    imported_name: schema.name.clone(),
                    candidates,
                },
            ));
        };
        // An eligible schema holds no optional field (docs/adr/0055), so each
        // field is the scalar a present value is.
        sig.push(canonical_type(field.sce_type.present_type()).to_string());
    }
    Ok(sig)
}

/// Per-backend artifacts produced by [`render`].
pub struct NativeActions {
    /// The full host-interface definition — a Rust `trait`, a Go or Kotlin
    /// `interface`, a C++ abstract struct, a Python `Protocol`, or a C11
    /// function-pointer vtable — or empty when the document declares no
    /// native actions.
    pub interface_def: String,
    /// The interface's name (`<Machine>Actions`, or `<machine>_actions_t` in
    /// C11), or empty when there are no native actions.
    pub interface_name: String,
    /// Events whose payload variant must exist because a native action reads
    /// one of their typed fields. Unioned into the payload-channel event set
    /// by every `build_*_event_payload` in `forge::generator`.
    pub payload_events: BTreeSet<String>,
    /// Whether any native action exists. Drives the host seam each backend
    /// opens for it: Rust's generic `Policy<A>`, the constructor parameter the
    /// other hosted backends take, the C11 `_init_with_actions` entry.
    pub any: bool,
    /// Every operation the interface declares, in the target language's
    /// spelling: the acts, then the operations that answer a child's host, each
    /// group in the order of its symbolic names.
    ///
    /// The five hosted backends get their "the host supplied it" guarantee
    /// from the type system — an unimplemented interface method does not
    /// compile. C has no such check, so `_init_with_actions` walks this list
    /// and refuses a vtable with a NULL member, which is the same guarantee
    /// moved to the one call a C host has to make. Emitted rather than
    /// re-derived in the template so the names cannot drift from the ones
    /// [`build_interface`] declared.
    pub operation_names: Vec<String>,
    /// Rust's `Recording<Interface>` ([`rust_recording_host`]), or empty for
    /// every other backend and for a document with no native action. Kept
    /// out of [`Self::interface_def`] because it holds its calls in a `Vec`:
    /// the template emits it only for a profile with `alloc`.
    pub recording_def: String,
    /// Rust's empty host ([`rust_empty_host`]): the interface implemented for
    /// a type with no value, which the policy a compiled machine's run is
    /// spelled in holds when the machine is lent its host by each call
    /// (docs/adr/0235). Empty for every other backend, for a document with no
    /// native action, and for a host that answers a child's host, a seam or a
    /// duty, whose machine is not printed in the lent form.
    pub empty_host_def: String,
    /// What a machine with its trace port on calls in place of its host's own,
    /// so it tells the step that makes each call of the host (docs/adr/0156,
    /// D17): the table of a C11 machine ([`c11_trace_calls`]) and the host of a
    /// Go one ([`go_trace_calls`]); empty for a machine that performs no act,
    /// and for a backend whose recording host tells them (Rust).
    pub trace_calls_def: String,
    /// Whether the document states any duty (docs/adr/0038): an action whose
    /// effect is `duty`. Drives the realization member of the interface and the
    /// refusal, at the machine's construction, of a host that only simulates.
    /// A document with no duty is built exactly as before.
    pub has_duty: bool,
    /// The bytes of the buffer the calls' arguments write their joins of
    /// strings into, the most any one call takes (docs/adr/0175, D11): a C11
    /// machine holds it in its one buffer for joins, beside its statements'
    /// ([`crate::forge::static_lowering::StaticLowering::joined`]). 0 for every
    /// other backend and for a call that joins nothing.
    pub joined: usize,
}

/// The line the host interface declares for its realization when the machine
/// states a duty (docs/adr/0038, decision 3): what the host does with the
/// machine's duties, `performs` or `simulates`. One member, with no default, so
/// a host cannot omit it. Its type lives in each backend's runtime library, and
/// the spelling is that backend's own.
fn realization_member(lang: Language) -> &'static str {
    match lang {
        Language::Rust => "    const REALIZATION: ::sce_rust_runtime::ActionRealization;\n",
        Language::Go => "\tRealization() sce.ActionRealization\n",
        Language::Kotlin => "    val realization: ActionRealization\n",
        Language::Python => "    realization: \"ActionRealization\"\n\n",
        Language::Cpp => "    virtual SCE::ActionRealization realization() const = 0;\n",
        Language::C11 => "    sce_action_realization_t realization;\n",
        Language::Swift => "    var realization: ActionRealization { get }\n",
    }
}

/// One host operation's signature: the ordered `(parameter name, declared
/// type)` pairs its generated interface method takes.
///
/// The declared [`EntryType`] — a scalar, or an optional scalar for an argument
/// that may be absent (docs/adr/0055, step 10) — is kept rather than a rendered
/// per-language type string, because one `SceType` does not always map to one
/// parameter — C11 lowers `bytes` to a `const uint8_t *` plus its `size_t`
/// length sibling, a pair no single type string can express. The per-language
/// expansion happens once, at emit, in [`params_for`] and [`args_for`], which
/// is also the one place their arities are kept equal.
type Signature = Vec<HostParam>;

/// One parameter of a host operation as every lane spells it: the name the
/// document gives it, the type it is declared with, and whether the argument
/// is lent on (docs/adr/0111, D7), a view that holds the slot a pool lent its
/// bytes in, which the parameter takes in place of the bytes.
#[derive(Debug, Clone, PartialEq)]
struct HostParam {
    name: String,
    ty: EntryType,
    lent: bool,
}

impl HostParam {
    /// The parameter `name` of the type `ty`, of an argument handed as its value.
    fn of(name: impl Into<String>, ty: EntryType) -> Self {
        Self {
            name: name.into(),
            ty,
            lent: false,
        }
    }

    /// The parameter `name` of a byte string lent on (docs/adr/0111, D7).
    fn lent(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: EntryType::Scalar(SceType::Bytes),
            lent: true,
        }
    }
}

/// Per-transition payload context for lowering an arg-bearing `<sce:action>`.
struct PayloadBinding<'a> {
    /// Triggering event name. Added to the payload-event union when the action
    /// reads a typed field, and spelled per backend at emit — the payload
    /// channel calls the same event `FragmentReceived` in Rust, Go, C++ and
    /// Kotlin and `fragment_received` in C11 and Python.
    event: &'a str,
    /// The triggering event's schema as one entry per field, where it has
    /// that view: present for an arg-bearing action under a data model other
    /// than `sce-static` ([`validate`]), and under `sce-static` what a
    /// target reads a field it reads by a read of its own through; absent for
    /// an event whose schema holds a composition, whose record a `sce-static`
    /// argument reads as every expression of the transition does
    /// ([`crate::forge::type_ctx::StaticScope::event_data`]).
    schema: Option<&'a EntrySchema>,
}

/// The host-facing spelling of an operation name, in the target language's own
/// convention.
///
/// `<sce:action name="…">` keeps the operation SYMBOLIC and language-neutral —
/// that is the whole point of the construct — so each backend spells the same
/// symbol the way a host author writing in that language would. Go's arm is
/// not a style preference: a method the consumer package implements has to be
/// EXPORTED, so the identifier must be upper-camel there or the interface
/// cannot be implemented from outside the generated package at all.
fn method_name(lang: Language, name: &str) -> String {
    match lang {
        Language::Rust | Language::Python | Language::C11 => {
            letter_case::to_snake_case(name.to_string())
        }
        Language::Go => letter_case::to_pascal_case(name.to_string()),
        Language::Cpp | Language::Kotlin => letter_case::to_camel_case(name.to_string()),
        Language::Swift => swift_identifier(letter_case::to_camel_case(name.to_string())),
    }
}

/// A parameter's identifier, in the target language's convention.
fn param_ident(lang: Language, name: &str) -> String {
    match lang {
        Language::Rust | Language::Python | Language::C11 => {
            letter_case::to_snake_case(name.to_string())
        }
        Language::Go | Language::Kotlin | Language::Cpp => {
            letter_case::to_camel_case(name.to_string())
        }
        Language::Swift => swift_identifier(letter_case::to_camel_case(name.to_string())),
    }
}

/// The word that opens every name the generator gives in a scope a parameter of
/// a host operation is in ([`in_the_generators_space`]).
const GENERATOR_WORD: &str = "sce";

/// Whether `spelled`, a parameter's identifier, is in the space of the names
/// the generator gives beside the parameters of a host operation: `sce`, or a
/// name whose first word is `sce` (`sce_user_data`, `_sce_tell`,
/// `sceArguments`). Every name the generator gives in such a scope is one: a
/// C11 table's `sce_user_data` and a traced thunk's `sce_sm`, the
/// `sceTraced` receiver and `sceArguments` of a traced Go host, the
/// `sceArguments` of a traced Kotlin or C++ host, the `sceHost` and `sceTell`
/// of a traced Kotlin or Swift host, the `_sce_` names of a traced Python
/// host, the Kotlin recorder's `sceRecorded`, the Rust recorder's `sce_tell`
/// and `sce_arguments`, and the runtime package `sce` a Go machine reads.
fn in_the_generators_space(spelled: &str) -> bool {
    spelled
        .trim_start_matches('_')
        .strip_prefix(GENERATOR_WORD)
        .is_some_and(|rest| {
            rest.is_empty()
                || rest.starts_with('_')
                || rest.starts_with(|c: char| c.is_ascii_uppercase())
        })
}

/// The names of its runtime a body the generator writes in `lang` reads,
/// unqualified, in the scope of a host operation's parameters: what a traced
/// host writes an argument with (Go's `optional` package, Kotlin's and Swift's
/// `SavedValues`, Kotlin's `Json` and `LinkedHashMap`, Swift's `writeJSON`),
/// and the type of a call the Kotlin recorder records, `Call`, which a test
/// names. They are the runtime's and the test's names, and no name of the
/// generator's own space can stand for them; a qualified name reads a first
/// word a parameter could be named too. C11 and C++ read their runtime by a
/// qualified or a `sce_` name, Rust by an absolute path, and Python under
/// `_sce_` aliases, so none of them reads one.
fn runtime_names_beside_parameters(lang: Language) -> &'static [&'static str] {
    match lang {
        Language::Go => &["optional"],
        Language::Kotlin => &["Call", "Json", "LinkedHashMap", "SavedValues"],
        Language::Swift => &["SavedValues", "writeJSON"],
        Language::Rust | Language::Cpp | Language::Python | Language::C11 => &[],
    }
}

/// The first backend, in [`Language::ALL`] order, whose host operation could not
/// take a parameter the document names `name`, with the parameter's identifier
/// there; `None` for a name every backend takes.
///
/// A parameter of a host operation shares its scope with names the generator
/// gives: the first parameter of a C11 act (the `user_data` the table hands
/// back), the locals of a traced host's body, the members a recorder writes.
/// Those are held in the generator's own space ([`in_the_generators_space`]),
/// so a document's name meets none of them unless it is in that space too,
/// and such a name is refused here. A name of the runtime a body reads
/// ([`runtime_names_beside_parameters`]) cannot be moved into that space, and
/// is refused as it is. Either is refused for every backend at once, as a
/// reserved word is (`validation/reserved-code-identifier`): the parameter
/// is named alike in the interface, in its traced host and in its recorder.
pub(crate) fn host_parameter_taken(name: &str) -> Option<(Language, String)> {
    Language::ALL.iter().copied().find_map(|lang| {
        let spelled = param_ident(lang, name);
        let bare = spelled.trim_matches('`');
        (in_the_generators_space(bare) || runtime_names_beside_parameters(lang).contains(&bare))
            .then(|| (lang, bare.to_string()))
    })
}

/// `ident` as a Swift declaration and a use of it spell it: itself, or in backticks
/// where Swift reserves the word. An act is named by its author, so one called
/// `default` or `in` is a method of the host interface, a case of its recording and a
/// call the machine makes, and each of the three writes the same spelling.
fn swift_identifier(ident: String) -> String {
    if crate::reader_names::is_reserved_word(Language::Swift, &ident) {
        format!("`{ident}`")
    } else {
        ident
    }
}

/// How a Rust policy's content reaches its host: the policy's own field. A
/// machine lent its host by each call reaches it through that field and what
/// the call lends (docs/adr/0235, `filters::lent_host`).
pub const RUST_HOST_RECEIVER: &str = "self.actions.";

/// How a Rust policy whose document calls an operation that waits reaches its
/// host: through the lock the bodies of its calls share with it
/// (`SharedHost::held`; docs/adr/0243, D1), for the time of one statement.
pub(crate) const RUST_HELD_HOST_RECEIVER: &str = "self.actions.held().";

/// How the Rust policy of `model` reaches its host: through the lock it shares
/// with the bodies of its calls that wait, if it makes any
/// ([`RUST_HELD_HOST_RECEIVER`]), and through its field otherwise.
pub fn rust_host_receiver(model: &SCXMLModel) -> &'static str {
    receiver(
        Language::Rust,
        crate::forge::seam_call::makes_waiting_calls(model),
    )
}

/// How the emitted code reaches the host object carrying the operations.
///
/// Every backend already runs its executable content from ONE scope — a policy
/// method in five of them, an `sm`-taking function in C11 — so this is that
/// scope's spelling of the interface member rather than a new concept. The C11
/// form is the struct member; its `user_data` companion is threaded separately
/// by [`call`], because a function pointer has no receiver to bind it to.
/// `shared`: the Rust policy holds its host shared with the bodies of its calls
/// that wait ([`rust_host_receiver`]); no other backend makes such a call.
fn receiver(lang: Language, shared: bool) -> &'static str {
    match lang {
        Language::Rust if shared => RUST_HELD_HOST_RECEIVER,
        Language::Rust => RUST_HOST_RECEIVER,
        Language::Go => "p.actions.",
        Language::Cpp => "actions_->",
        Language::Kotlin => "actions.",
        Language::Python => "self._actions.",
        Language::C11 => "sm->actions.",
        Language::Swift => "self.actions.",
    }
}

/// The statement calling host operation `name` with `args`, terminated the way
/// the target language terminates a statement.
///
/// C11 passes `user_data` first: a function pointer carries no receiver, so the
/// vtable hands the host its own state back on every call — C's answer to the
/// `&mut self` the other five bind for free. `recv` is how the scope reaches
/// the host ([`receiver`]).
fn call(lang: Language, recv: &str, name: &str, args: &[String]) -> String {
    let expression = call_expression(lang, recv, name, args);
    match lang {
        Language::Rust | Language::Cpp | Language::C11 => format!("{expression};"),
        Language::Go | Language::Kotlin | Language::Python | Language::Swift => expression,
    }
}

/// [`call`] without its terminator: the value a call answers, where a call
/// that answers one (a child's host) is an operand and not a statement.
fn call_expression(lang: Language, recv: &str, name: &str, args: &[String]) -> String {
    let method = method_name(lang, name);
    let mut all: Vec<String> = Vec::new();
    if matches!(lang, Language::C11) {
        all.push("sm->actions.user_data".to_string());
    }
    all.extend(args.iter().cloned());
    format!("{recv}{method}({})", all.join(", "))
}

/// The parameter declarations one schema field contributes to a generated
/// interface method.
///
/// Usually one; C11's `bytes` contributes TWO — the pointer and the length that
/// make a byte run readable at all in C. Keeping that expansion here (and its
/// mirror in [`args_for`]) is what lets the signature table stay in declared
/// `SceType`s while each backend spells them its own way.
fn params_for(lang: Language, param: &HostParam) -> Vec<String> {
    let ident = param_ident(lang, &param.name);
    let ty = &param.ty;
    // docs/adr/0111, D7: an argument lent on is the view that holds its slot,
    // lent for the call; a host that keeps the slot takes a hold of its own.
    if param.lent {
        return match lang {
            Language::Rust => vec![format!(
                "{ident}: &{}",
                crate::forge::type_spelling::RUST_FRAME_BYTES
            )],
            Language::C11 => vec![crate::forge::type_spelling::c_declaration(
                &format!(
                    "const {} *",
                    crate::forge::type_spelling::C11_LENT_BYTES_VIEW
                ),
                &ident,
            )],
            // docs/adr/0233, D9 step 2: the view the machine's data holds,
            // by reference.
            Language::Cpp => vec![format!(
                "const {} &{ident}",
                crate::forge::type_spelling::C11_LENT_BYTES_VIEW
            )],
            Language::Kotlin | Language::Go | Language::Python | Language::Swift => panic!(
                "the {} host operation was lent a slot: a lane that holds no view of one \
                 refuses the document before it is rendered (docs/adr/0111, D7)",
                lang.canonical_name()
            ),
        };
    }
    match (lang, ty) {
        (Language::C11, EntryType::Scalar(SceType::Bytes)) => vec![
            crate::forge::type_spelling::c_declaration("const uint8_t *", &ident),
            crate::forge::type_spelling::c_declaration("size_t", &format!("{ident}_len")),
        ],
        (Language::C11, _) => vec![crate::forge::type_spelling::c_declaration(
            &host_param_type(lang, ty),
            &ident,
        )],
        (Language::Rust | Language::Kotlin | Language::Python, _) => {
            vec![format!("{ident}: {}", host_param_type(lang, ty))]
        }
        (Language::Go, _) => vec![format!("{ident} {}", host_param_type(lang, ty))],
        (Language::Cpp, _) => vec![format!("{} {ident}", host_param_type(lang, ty))],
        // Unlabeled, as the call sites of the other backends are positional: the host
        // names each argument as it likes, and the order is the document's.
        (Language::Swift, _) => vec![format!("_ {ident}: {}", host_param_type(lang, ty))],
    }
}

/// The call arguments one schema field contributes, read off `accessor` — the
/// backend's spelling of the bound typed payload. Mirrors [`params_for`]: the
/// two must expand each `SceType` to the same arity, or the emitted call does
/// not compile.
fn args_for(lang: Language, accessor: &str, field: &str, ty: &SceType) -> Vec<String> {
    match (lang, ty) {
        (Language::C11, SceType::Bytes) => vec![
            format!("{accessor}.{field}"),
            format!("{accessor}.{field}_len"),
        ],
        // Rust reads the payload through its parts (docs/adr/0124), whose text
        // and byte string are the `&str` / `&[u8]` the parameter takes already.
        (
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11,
            _,
        ) => vec![format!("{accessor}.{field}")],
        (Language::Swift, _) => no_swift_emitter("args_for"),
    }
}

/// The name of the method of the host interface that answers the input `id`
/// (docs/adr/0172, D4): the input's name, in `lang`'s spelling of a method, the
/// spelling an act of the same name takes.
pub(crate) fn input_method_name(lang: Language, id: &str) -> String {
    method_name(lang, id)
}

/// One input a statechart's host answers (`<data sce:direction="in">`,
/// docs/adr/0172, D4): its id, the method that answers it and the type the
/// method answers.
struct HostInput {
    id: String,
    method: String,
    ty: String,
    /// The declaration of [`Self::ty`] the interface carries before itself, for a
    /// lane whose ranged input is a type of its own (C11, Go, Python, Kotlin and Swift,
    /// docs/adr/0172, D1a); `None` for every other input.
    ty_def: Option<String>,
}

/// The inputs `model` declares, as `lang`'s host interface answers each (docs/adr/0172,
/// D4): every lane's machine samples its inputs as a turn opens
/// ([`crate::forge::static_lowering::StaticTarget::turn_sample`]). `symbol` is what
/// C's symbols of the machine begin with, its suite prefix and its name, which a ranged
/// input's type of its own is named from in C; Go, Python, Kotlin and Swift name it
/// from `machine_name`, as every other type of the machine.
fn host_inputs(
    model: &SCXMLModel,
    machine_name: &str,
    lang: Language,
    symbol: &str,
) -> Vec<HostInput> {
    let Some(target) = crate::forge::static_lowering::target_for(lang) else {
        return Vec::new();
    };
    crate::forge::turn_sample::inputs(model)
        .filter_map(|input| {
            let held = input.value_type.as_ref()?.scalar()?;
            // docs/adr/0172, D1a: an input that declares a range is answered in the
            // lane's ranged integer, so the host cannot hand a value past it: the
            // runtime's, parameterised by the range, or, on a lane whose types take no
            // value as a parameter, a type of its own the interface declares.
            let own = |ranged: Option<crate::forge::turn_sample::RangedInputType>| {
                ranged.map(|ranged| (ranged.ty, ranged.def)).unzip()
            };
            let (ranged, ty_def) = match lang {
                Language::Rust => (crate::forge::turn_sample::rust_ranged_type(input), None),
                Language::Cpp => (crate::forge::turn_sample::cpp_ranged_type(input), None),
                Language::C11 => own(crate::forge::turn_sample::c11_ranged(input, symbol)),
                Language::Go => own(crate::forge::turn_sample::go_ranged(input, machine_name)),
                Language::Python => own(crate::forge::turn_sample::python_ranged(
                    input,
                    machine_name,
                )),
                Language::Kotlin => own(crate::forge::turn_sample::kotlin_ranged(
                    input,
                    machine_name,
                )),
                Language::Swift => {
                    own(crate::forge::turn_sample::swift_ranged(input, machine_name))
                }
            };
            let ty = match ranged {
                Some(ranged) => ranged,
                None => match held {
                    SceType::Enum(reference) => target.enum_type(machine_name, &reference.alias)?,
                    other => target.scalar_type(other),
                },
            };
            Some(HostInput {
                id: input.id.clone(),
                method: method_name(lang, &input.id),
                ty,
                ty_def,
            })
        })
        .collect()
}

/// The generated host interface's name: `<Machine>Actions` wherever a type is
/// PascalCase, the `_t`-suffixed snake form C uses for a typedef.
pub fn interface_name(lang: Language, machine_name: &str) -> String {
    match lang {
        Language::C11 => format!("{machine_name}_actions_t"),
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::Swift => format!("{machine_name}Actions"),
    }
}

/// Lower every `<sce:action>` on `model` to its `lang` call site, storing the
/// rendered code on `Action::native_action_rendered`, and return the host
/// interface definition + payload-event union.
///
/// Visits both `<transition>` actions and eventless executable content
/// (`<onentry>`/`<onexit>`/initial). Assumes [`validate`] already passed, so an
/// arg-bearing action is always a transition child with a resolved,
/// payload-eligible `_event.data.<field>` schema (the `expect`s in
/// [`CallRendering::lower`] are therefore total). `model` is the per-backend
/// codegen clone, never the parsed model.
///
/// `machine_name` is the caller's per-language machine token: the PascalCase
/// stem for the five hosted backends (matching what their
/// `build_*_event_payload` twins already use), the raw snake stem for C11.
pub fn render(model: &mut SCXMLModel, machine_name: &str, lang: Language) -> NativeActions {
    render_with_symbol_prefix(model, machine_name, lang, "")
}

/// [`render`] for a backend whose machine symbols carry a suite prefix that its
/// payload channel's types do not — C11's `--c-symbol-prefix`, which nests
/// `<prefix>_<machine>_raise_platform_error` and the `<PREFIX>_<MACHINE>_EVENT_*`
/// constants, while the channel's tag constants stay `<MACHINE>_PAYLOAD_*`. A
/// call site that raises `error.execution` names the first; `machine_name`
/// names the second. `""` for a backend with no such prefix.
pub fn render_with_symbol_prefix(
    model: &mut SCXMLModel,
    machine_name: &str,
    lang: Language,
    symbol_prefix: &str,
) -> NativeActions {
    render_with_options(model, machine_name, lang, symbol_prefix, "")
}

/// [`render`] for a backend that nests each machine's namespace under a suite
/// prefix — C++'s `SCE::Generated::<prefix>::<name>`. A parent's host interface
/// names the interface of a child's host, which lives in the child's namespace,
/// so the prefix is what spells that name (`namespace_prefix` is the
/// ready-to-prepend `<prefix>::` segment, `""` when unset).
pub fn render_in_namespace(
    model: &mut SCXMLModel,
    machine_name: &str,
    lang: Language,
    namespace_prefix: &str,
) -> NativeActions {
    render_with_options(model, machine_name, lang, "", namespace_prefix)
}

fn render_with_options(
    model: &mut SCXMLModel,
    machine_name: &str,
    lang: Language,
    symbol_prefix: &str,
    namespace_prefix: &str,
) -> NativeActions {
    // Under a data model other than `sce-static` a host action reads a
    // payload one entry per field, and one of a schema that holds a
    // composition is refused where the document is parsed. Under `sce-static`
    // the view is what a target reads a field by a read of its own through,
    // and the payload is typed by the document's scope, whatever it holds.
    let schemas = model.entry_event_schemas();
    // The event whose payload a transition's content reads is the one
    // validation and the walk of the transition read it by.
    let received = model.received_events();
    // Under `datamodel="sce-static"` an argument is a typed expression over the
    // document's scope, lowered by the static lowering (SCE Accepted
    // Subset §2.15). Only a backend that lowers the model reaches here with
    // such a document; the others refused it before rendering.
    let static_scope = crate::forge::type_ctx::StaticScope::of(model);
    // Read once, before the walk borrows `model` mutably. Every other raise
    // site in this generator is written under the same condition — a document
    // that declares no `error.execution` has no enum variant to name, and an
    // event nothing can match would be discarded on arrival anyway.
    let raises_error = model.events.contains("error.execution");
    // The host's interface is a symbol of the machine like any other, so C11's
    // suite prefix nests it as it nests the machine's struct, enums and
    // functions: two machines of one name under two prefixes are two tables,
    // and a program can hold both. A child's table is nested the same way, as
    // C++ qualifies it with the namespace a prefix nests the child in.
    let interface = interface_name(lang, &format!("{symbol_prefix}{machine_name}"));
    let nesting = match lang {
        Language::C11 => symbol_prefix,
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::Swift => namespace_prefix,
    };

    // A child that declares acts is built with a host its parent's own host
    // answers (docs/adr/0005, decision 6), so the parent has a host to take one
    // from even when it declares no act itself. Read before the walk below
    // borrows `model` for the actions, and written on each invoke so the
    // template that starts the child reads the call and not a name.
    // docs/adr/0243, D1: a Rust machine that calls an operation that waits
    // reaches its host through the lock it shares with the bodies of its calls.
    let host = receiver(
        lang,
        lang == Language::Rust && crate::forge::seam_call::makes_waiting_calls(model),
    );
    let child_hosts = lower_child_hosts(model, lang, host, nesting, &interface);
    // docs/adr/0172, D4: an input is answered by the host as an act is performed by
    // it, so a machine with an input has a host interface even with no act.
    let inputs = host_inputs(
        model,
        machine_name,
        lang,
        &format!("{symbol_prefix}{machine_name}"),
    );
    // docs/adr/0170, the amendment of order step 6, item 8: an act of a machine
    // that imports a seam is a call of an operation of one, which Rust, C11 and
    // C++ make (item 11); a lane that makes none has no site.
    let seam_acts = crate::forge::seam_call::act_sites(model, machine_name, lang);
    let mut calls = CallRendering {
        lang,
        machine_name,
        symbol_prefix,
        raises_error,
        static_scope: static_scope.as_ref(),
        receiver: host,
        seam_acts,
        sigs: BTreeMap::new(),
        payload_events: BTreeSet::new(),
        held_enums: model.held_enums(),
        lent_fields: crate::forge::lent::lent_fields(model),
    };
    let mut any = !child_hosts.is_empty() || !inputs.is_empty();
    // docs/adr/0170, the amendment of order step 6, item 9: a machine that
    // imports a seam calls it through its host. A Rust host's interface extends
    // the trait of the checked callers of the seams it imports; a C11 host's
    // table holds a member that answers each (the amendment for a C11 machine
    // that calls a seam), and a C++ host's interface a method that does (the
    // amendment for a C++ machine that calls a seam). Every other lane refused
    // the machine before rendering (item 11).
    let seams_name =
        crate::forge::seam_call::rust_seams_trait_name(&format!("{symbol_prefix}{machine_name}"));
    let seams = if lang == Language::Rust {
        crate::forge::seam_call::rust_seams_trait(model, &seams_name)
    } else {
        String::new()
    };
    let seam_members = match lang {
        Language::C11 => crate::forge::seam_call::c11_host_members(model),
        Language::Cpp => crate::forge::seam_call::cpp_host_members(model),
        Language::Rust | Language::Kotlin | Language::Go | Language::Python | Language::Swift => {
            Vec::new()
        }
    };
    // The host a traced C++ machine calls in place of its own is a host of the
    // machine too, so it answers each seam as the host it stands for does.
    let seam_forwards = if lang == Language::Cpp {
        crate::forge::seam_call::cpp_host_forwards(model, "host_")
    } else {
        String::new()
    };
    any |= !seams.is_empty() || !seam_members.is_empty();

    for block in model.content_blocks_mut() {
        let transition = match block.content {
            // Eventless positions, a `<history>`'s default transition among
            // them: every native action here is no-argument outside
            // `sce-static` (enforced by `validate`), so it lowers to a bare
            // host call.
            BlockContentMut::Actions(actions) => {
                for action in actions.iter_mut() {
                    if !is_native(action) {
                        continue;
                    }
                    calls.lower(action, None, &crate::forge::narrowing::Facts::none());
                    any = true;
                }
                continue;
            }
            BlockContentMut::Transition(transition) => transition,
        };
        let event = transition.payload_event(&received).to_string();
        let binding = PayloadBinding {
            event: &event,
            schema: schemas.get(&event),
        };
        // The facts each call is judged under are the ones validation judged
        // it under: those the `cond` proves, less what an action before it
        // writes.
        let mut proven = facts_of_condition(transition);
        for action in &mut transition.actions {
            let writes = crate::forge::narrowing::Writes::of(&*action);
            if is_native(action) {
                calls.lower(action, Some(&binding), &proven);
                any = true;
            }
            proven = proven.after(&writes);
        }
    }

    let CallRendering {
        sigs,
        payload_events,
        ..
    } = calls;
    let name = interface;
    let operation_names: Vec<String> = sigs
        .keys()
        .map(|n| method_name(lang, n))
        .chain(child_hosts.iter().map(|h| method_name(lang, &h.operation)))
        .chain(seam_members.iter().map(|(member, _)| member.clone()))
        .chain(inputs.iter().map(|input| input.method.clone()))
        .collect();
    let has_duty = document_has_duties(model);
    let seam_member_decls: String = seam_members
        .iter()
        .map(|(_, declared)| declared.as_str())
        .collect();
    let seam_hosts = if !seams.is_empty() {
        Some(SeamHosts::Supertrait(seams_name.as_str()))
    } else if !seam_member_decls.is_empty() {
        Some(SeamHosts::Members(seam_member_decls.as_str()))
    } else {
        None
    };
    let (interface_def, interface_name) = if any {
        (
            seams.clone()
                + &build_interface(
                    lang,
                    &name,
                    seam_hosts,
                    &sigs,
                    &child_hosts,
                    has_duty,
                    &inputs,
                ),
            name,
        )
    } else {
        (String::new(), String::new())
    };
    // Kotlin's recording host rides inside its interface definition; Rust's is
    // apart, because it holds its calls in a `Vec` and the template emits it
    // only where `alloc` is. A machine that imports a seam has none: a recorder
    // holds no checked caller to answer a seam's accessor with
    // (docs/adr/0170, the amendment of order step 6, item 9).
    let recording_def = if any && lang == Language::Rust && seams.is_empty() {
        rust_recording_host(&interface_name, &sigs, &child_hosts, has_duty, &inputs)
    } else {
        String::new()
    };
    // docs/adr/0235: the host with no value the run of a machine lent its host
    // is spelled in. A child's host is a type the parent's host chooses, a seam
    // is answered by a caller the host holds, and a duty is the host's to
    // perform, so a host that answers any of them has none and its machine
    // owns its host.
    let empty_host_def = if any
        && lang == Language::Rust
        && seams.is_empty()
        && seam_member_decls.is_empty()
        && child_hosts.is_empty()
        && !has_duty
    {
        rust_empty_host(&interface_name, &sigs, &inputs)
    } else {
        String::new()
    };
    // docs/adr/0156, D17: with its trace port on, a machine tells the calls of
    // its host itself, through a host it calls in place of its own (a table on
    // C11), whichever host it was given, so the trace says every call the
    // machine made.
    let trace_calls_def = if !any {
        String::new()
    } else {
        match lang {
            Language::C11 => c11_trace_calls(
                &format!("{symbol_prefix}{machine_name}"),
                &sigs,
                &child_hosts,
                &inputs,
            ),
            Language::Go => go_trace_calls(
                machine_name,
                &interface_name,
                &sigs,
                &child_hosts,
                has_duty,
                &inputs,
            ),
            Language::Python => {
                python_trace_calls(&interface_name, &sigs, &child_hosts, has_duty, &inputs)
            }
            Language::Kotlin => {
                kotlin_trace_calls(&interface_name, &sigs, &child_hosts, has_duty, &inputs)
            }
            Language::Swift => {
                swift_trace_calls(&interface_name, &sigs, &child_hosts, has_duty, &inputs)
            }
            Language::Cpp => cpp_trace_calls(
                &interface_name,
                &sigs,
                &child_hosts,
                has_duty,
                &inputs,
                &seam_forwards,
            ),
            Language::Rust => String::new(),
        }
    };

    NativeActions {
        interface_def,
        interface_name,
        payload_events,
        any,
        operation_names,
        recording_def,
        empty_host_def,
        trace_calls_def,
        has_duty,
        joined: static_scope.as_ref().map_or(0, |scope| scope.joins.held()),
    }
}

/// docs/adr/0156, D17: the table a C11 machine whose trace port is on calls in
/// place of its host's own, so the step that makes a call of the host is told
/// it, whichever host the machine was given (a Go machine's host does the same,
/// [`go_trace_calls`]). One
/// function per operation of the host's table: an act's tells the open step the
/// act by its name and each argument by its parameter, and hands the call on to
/// the host; a child's host and an input, which are no acts, are handed on
/// untold. `trace_port_tell_calls` keeps the host's table in `trace_host` and
/// puts these in its place, with the machine as what each is handed back, so the
/// call sites the machine makes are the ones it makes with its port off. Empty
/// for a machine that performs no act, whose table is left as the host gave it.
/// `symbol` is the machine's C name, its suite prefix and its name.
fn c11_trace_calls(
    symbol: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    inputs: &[HostInput],
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::C11;
    let machine = format!("{symbol}_t");
    let mut out = String::new();
    let mut install = String::new();
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let thunk = format!("trace_port_act_{method}");
        let mut params = vec![format!("void *{C11_USER_DATA}")];
        params.extend(sig.iter().flat_map(|p| params_for(lang, p)));
        let mut args = vec![format!("{C11_THUNK_MACHINE}->trace_host.user_data")];
        let mut told = String::new();
        for HostParam {
            name: n,
            ty: t,
            lent,
        } in sig
        {
            let id = param_ident(lang, n);
            args.push(id.clone());
            // docs/adr/0111, D7: a byte string lent on is handed on as the view,
            // and told as the bytes it names, read through its pool.
            if *lent {
                told.push_str(&format!(
                    "    {}\n",
                    c11_told_lent(&literal_escape::escape_c(n.clone()), &id)
                ));
                continue;
            }
            if matches!(t, EntryType::Scalar(SceType::Bytes)) {
                args.push(format!("{id}_len"));
            }
            told.push_str(&format!(
                "    {}\n",
                c11_told_argument(&literal_escape::escape_c(n.clone()), &id, t)
            ));
        }
        out.push_str(&format!(
            "/* The act `{name}`, told to the open step and handed on to the host. */\n\
             SCE_SM_FN static void {thunk}({}) {{\n    \
             {machine} *{C11_THUNK_MACHINE} = ({machine} *){C11_USER_DATA};\n    \
             sce_trace_called(&{C11_THUNK_MACHINE}->trace, \"{}\", {});\n\
             {told}    {C11_THUNK_MACHINE}->trace_host.{method}({});\n}}\n\n",
            params.join(", "),
            literal_escape::escape_c(name.clone()),
            !sig.is_empty(),
            args.join(", ")
        ));
        install.push_str(&format!("    sm->actions.{method} = {thunk};\n"));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        let thunk = format!("trace_port_child_{method}");
        out.push_str(&format!(
            "/* The host of a child, which is no act: handed on untold. */\n\
             SCE_SM_FN static const {} *{thunk}(void *{C11_USER_DATA}) {{\n    \
             {machine} *{C11_THUNK_MACHINE} = ({machine} *){C11_USER_DATA};\n    \
             return {C11_THUNK_MACHINE}->trace_host.{method}({C11_THUNK_MACHINE}->trace_host.user_data);\n}}\n\n",
            child.child_interface
        ));
        install.push_str(&format!("    sm->actions.{method} = {thunk};\n"));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        let thunk = format!("trace_port_input_{method}");
        out.push_str(&format!(
            "/* An input, which is no act: handed on untold. */\n\
             SCE_SM_FN static {ty} {thunk}(void *{C11_USER_DATA}) {{\n    \
             {machine} *{C11_THUNK_MACHINE} = ({machine} *){C11_USER_DATA};\n    \
             return {C11_THUNK_MACHINE}->trace_host.{method}({C11_THUNK_MACHINE}->trace_host.user_data);\n}}\n\n"
        ));
        install.push_str(&format!("    sm->actions.{method} = {thunk};\n"));
    }
    out.push_str(&format!(
        "/* Keep the host's table and call the one above in its place, which hands\n   \
         each operation the machine back. */\n\
         SCE_SM_FN static void trace_port_tell_calls({machine} *sm) {{\n    \
         sm->trace_host = sm->actions;\n{install}    sm->actions.user_data = sm;\n}}\n"
    ));
    out
}

/// The statement that tells the open step of the machine `sm` the argument
/// `key` (a C string's text) of the call told last, `id` of the type `ty`, in
/// the form a saved state writes it (`sce/trace_port.h`). An argument that may
/// be absent is null where it is.
fn c11_told_argument(key: &str, id: &str, ty: &EntryType) -> String {
    match ty {
        EntryType::Scalar(scalar) => c11_told_value(key, id, scalar),
        EntryType::Optional { elem } => format!(
            "if ({id}.present) {{ {} }} else {{ sce_trace_argument_null(&{C11_THUNK_MACHINE}->trace, \"{key}\"); }}",
            c11_told_value(key, &format!("{id}.value"), elem)
        ),
    }
}

/// [`c11_told_argument`] of a byte string lent on (docs/adr/0111, D7), the view
/// `id` points to: told as the bytes it names, which the step reads through the
/// view's pool while the call it was lent for runs, and as no byte where the
/// view names none.
fn c11_told_lent(key: &str, id: &str) -> String {
    format!(
        "{{ const uint8_t *const {id}_data = sce_lent_bytes_data({id}); \
         sce_trace_argument_bytes(&{C11_THUNK_MACHINE}->trace, \"{key}\", {id}_data, \
         {id}_data != NULL ? sce_lent_bytes_len({id}) : 0u); }}"
    )
}

/// [`c11_told_argument`] of a value that is there, `expr` of the scalar type
/// `ty`: a byte string is told with its length, which the host is handed as
/// `<id>_len`.
fn c11_told_value(key: &str, expr: &str, ty: &SceType) -> String {
    let told = |kind: &str, value: String| {
        format!("sce_trace_argument_{kind}(&{C11_THUNK_MACHINE}->trace, \"{key}\", {value});")
    };
    match ty {
        SceType::Bool => told("bool", expr.to_string()),
        SceType::Int8 | SceType::Int16 | SceType::Int32 => told("int", format!("(int64_t){expr}")),
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 => {
            told("uint", format!("(uint64_t){expr}"))
        }
        SceType::Int64 => told("int64", expr.to_string()),
        SceType::Uint64 => told("uint64", expr.to_string()),
        SceType::Float32 | SceType::Float64 => told("real", format!("(double){expr}")),
        SceType::String => told("text", expr.to_string()),
        SceType::Bytes => told("bytes", format!("{expr}, {expr}_len")),
        SceType::Enum(reference) => panic!(
            "a host argument of the enum {} was told: `static_argument_type` refuses an \
             enum where a host is called",
            reference.alias
        ),
    }
}

/// The name a C11 traced thunk's first parameter and a host's act in the table
/// of acts are given for the `user_data` they are handed back: in the space of
/// the generator's own names ([`host_parameter_taken`]), as a parameter the
/// document names sits beside it in one parameter list.
const C11_USER_DATA: &str = "sce_user_data";

/// The machine a C11 traced thunk reads its `user_data` as, a local beside the
/// act's parameters, in the space of the generator's own names.
const C11_THUNK_MACHINE: &str = "sce_sm";

/// docs/adr/0156, D17: the host a Go machine whose trace port is on calls in
/// place of its own, so the step that makes a call of the host is told it, as a
/// C11 machine's table tells it ([`c11_trace_calls`]): each act tells the open
/// step the act by its name with the JSON object of its arguments in the saved
/// form, and hands the call on to the host; the realization, a child's host and
/// an input, which are no acts, are handed on untold. The policy's
/// `TellTraceCalls`, which the engine's `SetTracePort` asks, puts it in place of
/// the host and takes the host back when the port is cleared, so the call sites
/// the machine makes are the ones it makes with its port off. Empty for a machine
/// that performs no act. `machine_name` is the machine's PascalCase name.
fn go_trace_calls(
    machine_name: &str,
    interface: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::Go;
    let traced = format!("traced{interface}");
    let mut methods = String::new();
    if has_duty {
        methods.push_str(&format!(
            "func (sceTraced *{traced}) Realization() sce.ActionRealization {{\n\treturn sceTraced.host.Realization()\n}}\n\n"
        ));
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let args: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let mut body = String::new();
        let told = if sig.is_empty() {
            "\"\"".to_string()
        } else {
            body.push_str("\tsceArguments := sce.NewJSONObject()\n");
            for HostParam { name: n, ty: t, .. } in sig {
                body.push_str(&format!(
                    "\tsceArguments.Set(\"{}\", {})\n",
                    literal_escape::escape_go(n.clone()),
                    go_told_argument(&param_ident(lang, n), t)
                ));
            }
            "sce.WriteJSON(sceArguments)".to_string()
        };
        methods.push_str(&format!(
            "func (sceTraced *{traced}) {method}({}) {{\n{body}\tsceTraced.tell(\"{}\", {told})\n\
             \tsceTraced.host.{method}({})\n}}\n\n",
            params.join(", "),
            literal_escape::escape_go(name.clone()),
            args.join(", ")
        ));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        methods.push_str(&format!(
            "func (sceTraced *{traced}) {method}() {} {{\n\treturn sceTraced.host.{method}()\n}}\n\n",
            child.child_interface
        ));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        methods.push_str(&format!(
            "func (sceTraced *{traced}) {method}() {ty} {{\n\treturn sceTraced.host.{method}()\n}}\n\n"
        ));
    }
    format!(
        "// {traced} is the host a machine whose trace port is on calls in place of its\n\
         // own (docs/adr/0156, D17): each act is told to the step that makes it, by its\n\
         // name with its arguments in the saved form, and handed on to the host; a\n\
         // child's host and an input, which are no acts, are handed on untold.\n\
         type {traced} struct {{\n\thost {interface}\n\ttell func(name, arguments string)\n}}\n\n\
         {methods}\
         // TellTraceCalls has the machine tell tell each act it hands its host from now\n\
         // on, by the act's name with the JSON object of its arguments in the saved\n\
         // form, empty for an act of none; nil tells none, and the host is called as\n\
         // it was (docs/adr/0156, D17). The engine's SetTracePort asks it.\n\
         func (p *{machine_name}Policy) TellTraceCalls(tell func(name, arguments string)) {{\n\
         \ttraced, wrapped := p.actions.(*{traced})\n\
         \tswitch {{\n\
         \tcase tell == nil && wrapped:\n\t\tp.actions = traced.host\n\
         \tcase tell == nil:\n\
         \tcase wrapped:\n\t\ttraced.tell = tell\n\
         \tdefault:\n\t\tp.actions = &{traced}{{host: p.actions, tell: tell}}\n\
         \t}}\n}}\n"
    )
}

/// The value of the argument `id` of the declared type `ty` in the saved form,
/// as a Go machine writes it into a JSON object ([`go_trace_calls`]): the
/// runtime's writer of the scalar, wrapped by the optional value's own where it
/// may be absent, which writes an absent one as null.
fn go_told_argument(id: &str, ty: &EntryType) -> String {
    let writer = |scalar: &SceType| match scalar {
        SceType::Enum(reference) => panic!(
            "a host argument of the enum {} was told: `static_argument_type` refuses an \
             enum where a host is called",
            reference.alias
        ),
        other => format!(
            "sce.SavedWrite{}",
            letter_case::to_pascal_case(canonical_type(other).to_string())
        ),
    };
    match ty {
        EntryType::Scalar(scalar) => format!("{}({id})", writer(scalar)),
        EntryType::Optional { elem } => format!("optional.Wire({id}, {})", writer(elem)),
    }
}

/// docs/adr/0156, D17: the host a Python machine whose trace port is on calls in
/// place of its own ([`go_trace_calls`] is the Go twin): each act tells the open
/// step the act by its name with the JSON object of its arguments in the saved
/// form and hands the call on to the host; the realization, a child's host and
/// an input are handed on untold. `_sce_tell_trace_calls`, which the policy's
/// `tell_trace_calls` asks, answers the host the machine calls from then on.
/// The module's saved writers are imported here under names of their own, so a
/// machine of any data model has them. Empty for a machine that performs no act.
fn python_trace_calls(
    interface: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::Python;
    let traced = format!("_Traced{interface}");
    let mut methods = String::new();
    if has_duty {
        methods.push_str(
            "\n    @property\n    def realization(self) -> \"ActionRealization\":\n        \
             return self._sce_host.realization\n",
        );
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let sep = if params.is_empty() { "" } else { ", " };
        let args: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let told = if sig.is_empty() {
            "None".to_string()
        } else {
            let members: Vec<String> = sig
                .iter()
                .map(|HostParam { name: n, ty: t, .. }| {
                    format!(
                        "                {}: {},\n",
                        literal_escape::py_string_literal(n.clone()),
                        python_told_argument(&param_ident(lang, n), t)
                    )
                })
                .collect();
            format!(
                "_sce_traced_json(\n            {{\n{}            }}\n        )",
                members.concat()
            )
        };
        methods.push_str(&format!(
            "\n    def {method}(self{sep}{}) -> None:\n        \
             self._sce_tell({}, {told})\n        \
             self._sce_host.{method}({})\n",
            params.join(", "),
            literal_escape::py_string_literal(name.clone()),
            args.join(", ")
        ));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        methods.push_str(&format!(
            "\n    def {method}(self) -> \"{}\":\n        return self._sce_host.{method}()\n",
            child.child_interface
        ));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        methods.push_str(&format!(
            "\n    def {method}(self) -> {ty}:\n        return self._sce_host.{method}()\n"
        ));
    }
    format!(
        "import sce_runtime.saved_values as _sce_traced_saved\n\
         from sce_runtime.saved_json import write_json as _sce_traced_json\n\n\n\
         class {traced}:\n    \
         \"\"\"The host a machine whose trace port is on calls in place of its own\n    \
         (docs/adr/0156, D17): each act is told to the step that makes it, by its\n    \
         name with its arguments in the saved form, and handed on to the host; a\n    \
         child's host and an input, which are no acts, are handed on untold.\"\"\"\n\n    \
         def __init__(self, host: {interface}, tell) -> None:\n        \
         self._sce_host = host\n        self._sce_tell = tell\n\
         {methods}\n\n\
         def _sce_tell_trace_calls(actions, tell):\n    \
         \"\"\"The host a machine calls from now on: one that tells `tell` each act and\n    \
         hands it on to `actions`, or, for `tell` None, the host `actions` stands in\n    \
         for (docs/adr/0156, D17).\"\"\"\n    \
         if isinstance(actions, {traced}):\n        \
         if tell is None:\n            return actions._sce_host\n        \
         actions._sce_tell = tell\n        return actions\n    \
         if tell is None:\n        return actions\n    \
         return {traced}(actions, tell)\n"
    )
}

/// The value of the argument `id` of the declared type `ty` in the saved form,
/// as a Python machine writes it ([`python_trace_calls`]): the runtime's writer
/// of the scalar, wrapped by the optional value's own where it may be absent.
fn python_told_argument(id: &str, ty: &EntryType) -> String {
    let writer = |scalar: &SceType| match scalar {
        SceType::Enum(reference) => panic!(
            "a host argument of the enum {} was told: `static_argument_type` refuses an \
             enum where a host is called",
            reference.alias
        ),
        other => format!("_sce_traced_saved.saved_write_{}", canonical_type(other)),
    };
    match ty {
        EntryType::Scalar(scalar) => format!("{}({id})", writer(scalar)),
        EntryType::Optional { elem } => {
            format!(
                "_sce_traced_saved.saved_write_optional({id}, {})",
                writer(elem)
            )
        }
    }
}

/// docs/adr/0156, D17: the host a Kotlin machine whose trace port is on calls in
/// place of its own ([`go_trace_calls`] is the Go twin): each act tells the open
/// step the act by its name with the JSON object of its arguments in the saved
/// form and hands the call on to the host; the realization, a child's host and
/// an input are handed on untold. Its companion's `told`, which the machine's
/// `tellTraceCalls` asks, answers the host the machine calls from then on. A
/// class of the file alone, named by the interface it stands in for. Empty for a
/// machine that performs no act.
fn kotlin_trace_calls(
    interface: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::Kotlin;
    let traced = format!("Traced{interface}");
    let mut methods = String::new();
    if has_duty {
        methods.push_str(
            "\n    override val realization: ActionRealization\n        get() = sceHost.realization\n",
        );
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let args: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let mut body = String::new();
        let told = if sig.is_empty() {
            "null".to_string()
        } else {
            body.push_str("        val sceArguments = LinkedHashMap<String, Any?>()\n");
            for HostParam { name: n, ty: t, .. } in sig {
                body.push_str(&format!(
                    "        sceArguments[\"{}\"] = {}\n",
                    literal_escape::escape_kotlin(n.clone()),
                    kotlin_told_argument(&param_ident(lang, n), t)
                ));
            }
            "Json.write(sceArguments)".to_string()
        };
        methods.push_str(&format!(
            "\n    override fun {method}({}) {{\n{body}        sceTell(\"{}\", {told})\n        \
             sceHost.{method}({})\n    }}\n",
            params.join(", "),
            literal_escape::escape_kotlin(name.clone()),
            args.join(", ")
        ));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        methods.push_str(&format!(
            "\n    override fun {method}(): {} = sceHost.{method}()\n",
            child.child_interface
        ));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        methods.push_str(&format!(
            "\n    override fun {method}(): {ty} = sceHost.{method}()\n"
        ));
    }
    format!(
        "/**\n \
         * The host a machine whose trace port is on calls in place of its own\n \
         * (docs/adr/0156, D17): each act is told to the step that makes it, by its\n \
         * name with its arguments in the saved form, and handed on to the host; a\n \
         * child's host and an input, which are no acts, are handed on untold.\n \
         */\n\
         private class {traced}(\n    \
         val sceHost: {interface},\n    \
         private val sceTell: (String, String?) -> Unit,\n\
         ) : {interface} {{\n\
         {methods}\n    \
         companion object {{\n        \
         /**\n         \
         * The host a machine calls from now on: one that tells [tell] each act\n         \
         * and hands it on to [actions], or, for [tell] `null`, the host\n         \
         * [actions] stands in for (docs/adr/0156, D17).\n         \
         */\n        \
         fun told(actions: {interface}, tell: ((String, String?) -> Unit)?): {interface} {{\n            \
         val host = if (actions is {traced}) actions.sceHost else actions\n            \
         return if (tell == null) host else {traced}(host, tell)\n        \
         }}\n    \
         }}\n\
         }}\n"
    )
}

/// The value of the argument `id` of the declared type `ty` in the saved form,
/// as a Kotlin machine writes it ([`kotlin_trace_calls`]): the runtime's writer,
/// one overload per scalar, wrapped by the optional value's own where it may be
/// absent, which writes an absent one as null.
fn kotlin_told_argument(id: &str, ty: &EntryType) -> String {
    let scalar = |scalar: &SceType| {
        if let SceType::Enum(reference) = scalar {
            panic!(
                "a host argument of the enum {} was told: `static_argument_type` refuses an \
                 enum where a host is called",
                reference.alias
            );
        }
    };
    match ty {
        EntryType::Scalar(elem) => {
            scalar(elem);
            format!("SavedValues.of({id})")
        }
        EntryType::Optional { elem } => {
            scalar(elem);
            format!("SavedValues.optional({id}) {{ SavedValues.of(it) }}")
        }
    }
}

/// docs/adr/0156, D17: the host a Swift machine whose trace port is on calls in
/// place of its own ([`go_trace_calls`] is the Go twin): each act tells the open
/// step the act by its name with the JSON object of its arguments in the saved
/// form and hands the call on to the host; the realization, a child's host and
/// an input are handed on untold. Its `told`, which the policy's
/// `tellTraceCalls` asks, answers the host the machine calls from then on. A
/// class of the file alone, named by the interface it stands in for. Empty for a
/// machine that performs no act.
fn swift_trace_calls(
    interface: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::Swift;
    let traced = format!("Traced{interface}");
    let mut methods = String::new();
    if has_duty {
        methods.push_str(
            "\n    var realization: ActionRealization {\n        sceHost.realization\n    }\n",
        );
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let args: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let act = literal_escape::escape_swift(name.clone());
        let tell = if sig.is_empty() {
            format!("        sceTell(\"{act}\", nil)\n")
        } else {
            let members: Vec<String> = sig
                .iter()
                .map(|HostParam { name: n, ty: t, .. }| {
                    format!(
                        "                (key: \"{}\", value: {}),\n",
                        literal_escape::escape_swift(n.clone()),
                        swift_told_argument(&param_ident(lang, n), t)
                    )
                })
                .collect();
            format!(
                "        sceTell(\n            \"{act}\",\n            writeJSON(.object([\n{}            ]))\n        )\n",
                members.concat()
            )
        };
        methods.push_str(&format!(
            "\n    func {method}({}) {{\n{tell}        sceHost.{method}({})\n    }}\n",
            params.join(", "),
            args.join(", ")
        ));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        methods.push_str(&format!(
            "\n    func {method}() -> any {} {{\n        sceHost.{method}()\n    }}\n",
            child.child_interface
        ));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        methods.push_str(&format!(
            "\n    func {method}() -> {ty} {{\n        sceHost.{method}()\n    }}\n"
        ));
    }
    format!(
        "/// The host a machine whose trace port is on calls in place of its own\n\
         /// (docs/adr/0156, D17): each act is told to the step that makes it, by its name\n\
         /// with its arguments in the saved form, and handed on to the host; a child's\n\
         /// host and an input, which are no acts, are handed on untold.\n\
         private final class {traced}: {interface} {{\n    \
         let sceHost: any {interface}\n    \
         private let sceTell: (String, String?) -> Void\n\n    \
         init(_ host: any {interface}, _ tell: @escaping (String, String?) -> Void) {{\n        \
         sceHost = host\n        sceTell = tell\n    }}\n\
         {methods}\n    \
         /// The host a machine calls from now on: one that tells `tell` each act and\n    \
         /// hands it on to `actions`, or, for `tell` nil, the host `actions` stands in\n    \
         /// for (docs/adr/0156, D17).\n    \
         static func told(\n        \
         _ actions: any {interface},\n        \
         _ tell: ((String, String?) -> Void)?\n    \
         ) -> any {interface} {{\n        \
         let host = (actions as? {traced})?.sceHost ?? actions\n        \
         guard let tell else {{\n            return host\n        }}\n        \
         return {traced}(host, tell)\n    \
         }}\n\
         }}\n"
    )
}

/// The value of the argument `id` of the declared type `ty` in the saved form,
/// as a Swift machine writes it ([`swift_trace_calls`]): the runtime's writer,
/// one overload per scalar, wrapped by the optional value's own where it may be
/// absent, which writes an absent one as null.
fn swift_told_argument(id: &str, ty: &EntryType) -> String {
    let scalar = |scalar: &SceType| {
        if let SceType::Enum(reference) = scalar {
            panic!(
                "a host argument of the enum {} was told: `static_argument_type` refuses an \
                 enum where a host is called",
                reference.alias
            );
        }
    };
    match ty {
        EntryType::Scalar(elem) => {
            scalar(elem);
            format!("SavedValues.of({id})")
        }
        EntryType::Optional { elem } => {
            scalar(elem);
            format!("SavedValues.optional({id}) {{ SavedValues.of($0) }}")
        }
    }
}

/// docs/adr/0156, D17: the host a C++ machine whose trace port is on calls in
/// place of its own ([`go_trace_calls`] is the Go twin): each act tells the open
/// step the act by its name with the JSON object of its arguments in the saved
/// form and hands the call on to the host; the realization, a child's host and
/// an input are handed on untold, as is the checked caller of a seam the
/// machine imports, `seam_forwards`
/// ([`crate::forge::seam_call::cpp_host_forwards`]): a call of a seam is no act
/// of the host. Its `told`, which the policy's
/// `tellTraceCalls` asks, answers the host the machine calls from then on, and
/// keeps the one it builds in the slot the policy gives it. Empty for a machine
/// that performs no act.
fn cpp_trace_calls(
    interface: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
    seam_forwards: &str,
) -> String {
    if sigs.is_empty() {
        return String::new();
    }
    let lang = Language::Cpp;
    let traced = format!("Traced{interface}");
    let mut methods = String::new();
    if has_duty {
        methods.push_str(
            "\n    SCE::ActionRealization realization() const override {\n        \
             return host_.realization();\n    }\n",
        );
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let args: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let act = literal_escape::escape_cpp(name.clone());
        let tell = if sig.is_empty() {
            format!("        tell_(\"{act}\", std::nullopt);\n")
        } else {
            let mut body = "        ::SCE::Saved::JsonObject sceArguments;\n".to_string();
            for HostParam {
                name: n,
                ty: t,
                lent,
            } in sig
            {
                let id = param_ident(lang, n);
                // docs/adr/0111, D7: a byte string lent on is told as the bytes
                // it names, read through its pool.
                let told = if *lent {
                    cpp_told_lent(&id)
                } else {
                    cpp_told_argument(&id, t)
                };
                body.push_str(&format!(
                    "        sceArguments.set(\"{}\", {told});\n",
                    literal_escape::escape_cpp(n.clone()),
                ));
            }
            body.push_str(&format!(
                "        tell_(\"{act}\", ::SCE::Saved::writeJson(::SCE::Saved::JsonValue(std::move(sceArguments))));\n"
            ));
            body
        };
        methods.push_str(&format!(
            "\n    void {method}({}) override {{\n{tell}        host_.{method}({});\n    }}\n",
            params.join(", "),
            args.join(", ")
        ));
    }
    for child in children {
        let method = method_name(lang, &child.operation);
        methods.push_str(&format!(
            "\n    {}& {method}() override {{\n        return host_.{method}();\n    }}\n",
            child.child_interface
        ));
    }
    for input in inputs {
        let HostInput { method, ty, .. } = input;
        methods.push_str(&format!(
            "\n    {ty} {method}() const override {{\n        return host_.{method}();\n    }}\n"
        ));
    }
    methods.push_str(seam_forwards);
    format!(
        "// The host a machine whose trace port is on calls in place of its own\n\
         // (docs/adr/0156, D17): each act is told to the step that makes it, by its\n\
         // name with its arguments in the saved form, and handed on to the host; a\n\
         // child's host and an input, which are no acts, are handed on untold.\n\
         struct {traced} final : {interface} {{\n    \
         {traced}({interface} &host, ::SCE::Core::TraceCallTeller tell) : host_(host), tell_(std::move(tell)) {{}}\n\
         {methods}\n    \
         // The host a machine calls from now on: one that tells `tell` each act and\n    \
         // hands it on to `actions`, kept in `slot`, or, for an empty `tell`, the\n    \
         // host `actions` stands in for (docs/adr/0156, D17).\n    \
         static {interface} *told(std::shared_ptr<{traced}> &slot, {interface} *actions,\n                          \
         ::SCE::Core::TraceCallTeller tell) {{\n        \
         {interface} *host = slot && actions == slot.get() ? &slot->host_ : actions;\n        \
         if (!tell) {{\n            slot.reset();\n            return host;\n        }}\n        \
         slot = std::make_shared<{traced}>(*host, std::move(tell));\n        \
         return slot.get();\n    \
         }}\n\n    \
         {interface} &host_;\n    \
         ::SCE::Core::TraceCallTeller tell_;\n\
         }};\n"
    )
}

/// The value of the argument `id` of the declared type `ty` in the saved form,
/// as a C++ machine writes it ([`cpp_trace_calls`]): the runtime's writer of the
/// scalar, wrapped by the optional value's own where it may be absent, which
/// writes an absent one as null.
fn cpp_told_argument(id: &str, ty: &EntryType) -> String {
    let writer = |scalar: &SceType| match scalar {
        SceType::Enum(reference) => panic!(
            "a host argument of the enum {} was told: `static_argument_type` refuses an \
             enum where a host is called",
            reference.alias
        ),
        other => format!(
            "::SCE::Saved::savedWrite{}",
            letter_case::to_pascal_case(canonical_type(other).to_string())
        ),
    };
    match ty {
        EntryType::Scalar(scalar) => format!("{}({id})", writer(scalar)),
        EntryType::Optional { elem } => {
            format!("::SCE::Saved::savedWriteOptional({id}, {})", writer(elem))
        }
    }
}

/// [`cpp_told_argument`] of a byte string lent on (docs/adr/0111, D7), the view
/// `id` refers to: told as the bytes it names, which the step reads through the
/// view's pool while the call it was lent for runs, and as no byte where the
/// view names none.
fn cpp_told_lent(id: &str) -> String {
    format!(
        "[&]() {{ const std::uint8_t *const sceData = sce_lent_bytes_data(&{id}); \
         return ::SCE::Saved::savedWriteBytes(sceData != nullptr ? \
         std::vector<std::uint8_t>(sceData, sceData + sce_lent_bytes_len(&{id})) : \
         std::vector<std::uint8_t>()); }}()"
    )
}

/// One operation of a parent's host interface that answers the host of a child:
/// its symbolic name ([`host_operation`]) and the interface of the child it
/// answers one for.
struct ChildHost {
    operation: String,
    child_interface: String,
}

impl ChildHost {
    /// The associated type a Rust trait declares for the host this operation
    /// answers (`ActionsForWorker`), which is also the name of the operation in
    /// the casing a type has.
    fn associated_type(&self) -> String {
        letter_case::to_pascal_case(self.operation.clone())
    }
}

/// The machine token a generated child's symbols carry in `lang` — the one
/// [`interface_name`] is built from, as [`render`] is handed it for the child's
/// own document: PascalCase for the five hosted backends, the raw name for C11.
fn machine_token(lang: Language, child_name: &str) -> String {
    match lang {
        Language::C11 => child_name.to_string(),
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::Swift => letter_case::to_pascal_case(child_name.to_string()),
    }
}

/// The name of the interface of the host a child is built with, as the parent's
/// interface spells it: the child's own interface name, and — where a machine
/// lives in a namespace of its own, as C++'s does — qualified by that namespace,
/// which a parent in another one cannot reach by the bare name. `nesting` is
/// what nests the child's names: C++'s namespace segment, or C11's symbol
/// prefix, which the child's own symbols carry as the parent's do.
fn child_interface_type(lang: Language, child_name: &str, nesting: &str) -> String {
    let bare = interface_name(lang, &machine_token(lang, child_name));
    match lang {
        Language::Cpp => format!("::SCE::Generated::{nesting}{child_name}::{bare}"),
        // A sibling module of the parent's, as the machine names the child it
        // starts (`super::<child>_sm::<Child>Policy`).
        Language::Rust => format!("super::{child_name}_sm::{bare}"),
        Language::C11 => interface_name(lang, &format!("{nesting}{child_name}")),
        // The child's machine is a file of the one module the parent is in.
        Language::Kotlin | Language::Go | Language::Python | Language::Swift => bare,
    }
}

/// Write on every invoke of `model` whose child declares acts the call that
/// answers the child's host ([`InvokeSessionCommon::child_host_call`]), and
/// return the operations the parent's interface declares for them, sorted and
/// one per name (a name collision is refused earlier, by [`validate`]).
///
/// [`InvokeSessionCommon::child_host_call`]: crate::model::InvokeSessionCommon::child_host_call
fn lower_child_hosts(
    model: &mut SCXMLModel,
    lang: Language,
    recv: &str,
    nesting: &str,
    parent_interface: &str,
) -> Vec<ChildHost> {
    let mut hosts: BTreeMap<String, ChildHost> = BTreeMap::new();
    // The call, and the type it answers where the child is generic over its host.
    let mut declare = |operation: String, child_name: &str| -> (String, String) {
        let call = call_expression(lang, recv, &operation, &[]);
        let host = ChildHost {
            child_interface: child_interface_type(lang, child_name, nesting),
            operation: operation.clone(),
        };
        let host_type = match lang {
            Language::Rust => format!("<A as {parent_interface}>::{}", host.associated_type()),
            Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11
            | Language::Swift => String::new(),
        };
        hosts.entry(operation).or_insert(host);
        (call, host_type)
    };
    for state in model.states.values_mut() {
        for invoke in &mut state.invokes {
            match invoke {
                crate::model::Invoke::Scxml(info) if info.common.child_declares_host_acts => {
                    let operation = host_operation(&info.common.base.field_suffix, None);
                    (info.common.child_host_call, info.common.child_host_type) =
                        declare(operation, &info.common.child_name);
                }
                crate::model::Invoke::Hybrid(info) => {
                    let suffix = info.common.base.field_suffix.clone();
                    for candidate in info
                        .candidates
                        .iter_mut()
                        .filter(|c| c.child_declares_host_acts)
                    {
                        let operation = host_operation(&suffix, Some(&candidate.stem));
                        (candidate.child_host_call, candidate.child_host_type) =
                            declare(operation, &candidate.stem);
                    }
                }
                _ => {}
            }
        }
    }
    // Templates read an invoke from two places: the state that holds it, which was
    // written above, and the document's own list of them ([`SCXMLModel::invokes`]),
    // which the field declarations of a machine walk. The second is a view rebuilt
    // from the first, so it is rebuilt.
    model.refresh_invokes_view();
    hosts.into_values().collect()
}

/// One [`render`] pass over a document's native actions: what every call site
/// reads — the backend, its machine token, whether the document can raise
/// `error.execution`, and the `sce-static` scope when there is one — and the
/// two tables every call site adds to.
struct CallRendering<'r> {
    lang: Language,
    machine_name: &'r str,
    /// The prefix the machine's own symbols carry beyond [`Self::machine_name`]
    /// ([`render_with_symbol_prefix`]); empty for every backend but C11's.
    symbol_prefix: &'r str,
    /// Reaches [`guard_payload`] unchanged — it decides whether the arm an
    /// untyped delivery takes says so with `error.execution` or stays empty.
    raises_error: bool,
    /// The document's scope under `datamodel="sce-static"`; `None` under
    /// any other data model.
    static_scope: Option<&'r crate::forge::type_ctx::StaticScope>,
    /// How the scope every call site runs in reaches the host ([`receiver`]).
    receiver: &'static str,
    /// The operations of the seams the document imports an action calls, by
    /// the name it calls one by ([`crate::forge::seam_call::act_sites`]);
    /// empty for a document that imports none, and for a backend whose machine
    /// calls no seam.
    seam_acts: BTreeMap<String, crate::forge::seam_call::SeamAct>,
    /// Signatures keyed by action name; the first occurrence defines the
    /// signature and `validate` has already proven every later occurrence
    /// agrees, so a single interface method serves every call site. A
    /// no-argument action (the only kind admissible in an eventless position
    /// outside `sce-static`) registers an empty signature, which still emits
    /// its method.
    sigs: BTreeMap<String, Signature>,
    /// The events whose typed payload some call site reads.
    payload_events: BTreeSet<String>,
    /// The enums the document holds ([`SCXMLModel::held_enums`]), by which a
    /// `sce-static` argument reads a field of the payload where its target
    /// reads one by a read of its own.
    held_enums: BTreeMap<String, crate::forge::model::EnumModel>,
    /// The lent fields of each event's data ([`crate::forge::lent::lent_fields`]):
    /// a C11 argument lends one on as the view the event holds, and any other
    /// byte string it lends, of a row of a link, as the view the coupling makes
    /// of the slot the row's frame is in (docs/adr/0111, D7).
    lent_fields: BTreeMap<String, Vec<String>>,
}

impl CallRendering<'_> {
    /// The argument that lends the byte string `field` of the data of `event`
    /// on (docs/adr/0111, D7), as the host's parameter takes it: the view that
    /// holds its slot. A Rust machine's data holds the view for either field. A
    /// C11 machine's data holds it for a lent field, whose address is lent; a
    /// row's byte string is a view of the frame's bytes there, and the view of
    /// the slot they lie in is made by the coupling's function for it. A C++
    /// machine's data holds either as the value that holds the slot, whose
    /// view is lent (docs/adr/0233, D9 step 2).
    fn lent_argument(&self, event: &str, field: &str) -> String {
        let lent_field = self
            .lent_fields
            .get(event)
            .is_some_and(|fields| fields.iter().any(|lent| lent == field));
        match self.lang {
            Language::C11 if lent_field => {
                format!("&{}.{field}", payload_accessor(self.lang, event))
            }
            Language::C11 => format!(
                "{}(sm)",
                crate::forge::link_coupling::c11_lent_on_fn(
                    &format!("{}{}", self.symbol_prefix, self.machine_name),
                    event,
                    field
                )
            ),
            Language::Cpp => format!("{}.{field}.view()", payload_accessor(self.lang, event)),
            Language::Rust => format!("{}.{field}", payload_accessor(self.lang, event)),
            Language::Kotlin | Language::Go | Language::Python | Language::Swift => panic!(
                "the {} machine lends the slot of '{field}' of '{event}' on: a lane that holds \
                 no view of one refuses the document before it is rendered (docs/adr/0111, D7)",
                self.lang.canonical_name()
            ),
        }
    }

    /// Lower one `<sce:action>` to its call site (stored on
    /// `action.native_action_rendered`) and fold its signature into
    /// [`Self::sigs`].
    ///
    /// `binding` is `Some` only for a `<transition>` child, where the
    /// triggering event's typed payload is in scope; `None` for an eventless
    /// position (`<onentry>`/`<onexit>`/initial), where the action is
    /// necessarily no-argument outside `sce-static`. A no-argument action
    /// lowers to a bare host call in either case; an arg-bearing one reads its
    /// values from the event's typed payload and is wrapped in that backend's
    /// tag check.
    fn lower(
        &mut self,
        action: &mut Action,
        binding: Option<&PayloadBinding>,
        proven: &crate::forge::narrowing::Facts,
    ) {
        let lang = self.lang;
        let name = action.native_action_name.clone();
        // A call is a statement of its own: its arguments read their joins
        // before any other statement runs (docs/adr/0175, D11).
        if let Some(scope) = self.static_scope {
            scope.joins.open_statement();
        }

        if let Some(act) = self.seam_acts.get(&name).cloned() {
            match &act {
                crate::forge::seam_call::SeamAct::Rust(act) => {
                    self.lower_seam_act(action, act, binding, proven)
                }
                crate::forge::seam_call::SeamAct::C11(act) => {
                    self.lower_c11_seam_act(action, act, binding, proven)
                }
                crate::forge::seam_call::SeamAct::Cpp(act) => {
                    self.lower_cpp_seam_act(action, act, binding, proven)
                }
            }
            return;
        }

        if action.params.is_empty() {
            self.sigs.entry(name.clone()).or_default();
            action.native_action_rendered = call(lang, self.receiver, &name, &[]);
            return;
        }

        // `datamodel="sce-static"`: each argument is a typed expression,
        // lowered by the static lowering and typed by the value it is. Only
        // the backends that lower the model reach here; every other one
        // refused the document before rendering.
        if let Some(static_scope) = self.static_scope {
            let event = binding.map(|b| (b.event, b.schema));
            let mut call_args = Vec::new();
            let mut params: Signature = Vec::new();
            let mut reads_payload = false;
            let mut can_fail = false;
            for (i, arg) in action.params.iter().enumerate() {
                let pname = if arg.name.is_empty() {
                    format!("arg{}", i + 1)
                } else {
                    arg.name.clone()
                };
                // docs/adr/0111, D7: an argument that lends hands the host the
                // view the event's data holds, which holds the slot, and reads
                // nothing of its bytes. Validation held it to a whole field of
                // the data of the event the transition takes.
                if arg.lent {
                    let (Some(binding), Some(field)) =
                        (binding, crate::forge::link_handle::carried_field(&arg.expr))
                    else {
                        panic!(
                            "validated: the argument '{pname}' of '{name}' lends a whole field of \
                             the data of its transition's event"
                        );
                    };
                    reads_payload = true;
                    call_args.push(self.lent_argument(binding.event, field));
                    params.push(HostParam::lent(pname));
                    continue;
                }
                let lowered = crate::forge::static_lowering::lower_static_argument(
                    static_scope,
                    event,
                    arg,
                    lang,
                    proven,
                    &self.held_enums,
                )
                .expect("validated: a sce-static argument is typed against this scope");
                reads_payload |= lowered.reads_payload;
                can_fail |= lowered.can_fail;
                call_args.push(lowered.text);
                params.push(HostParam::of(pname, lowered.ty));
            }
            // The signature keeps the first call site's; the types the arguments
            // are held in while a failing one is received are this site's own,
            // and so is whether each lends a byte string on (docs/adr/0111, D7).
            let typed_args: Vec<crate::forge::static_lowering::HostArgument> = call_args
                .iter()
                .zip(&params)
                .map(
                    |(text, param)| crate::forge::static_lowering::HostArgument {
                        text: text.clone(),
                        ty: param.ty.clone(),
                        lent: param.lent,
                    },
                )
                .collect();
            self.sigs.entry(name.clone()).or_insert(params);
            let callee = format!("{}{}", self.receiver, method_name(lang, &name));
            // Each argument is one parameter of the method on every target but
            // C11, which hands a byte string as its pointer and its length, and
            // a byte string lent on as the view of its slot, one parameter.
            let stmt = crate::forge::static_lowering::host_call_statement(
                lang,
                &call(lang, self.receiver, &name, &call_args),
                &callee,
                &typed_args,
            )
            .expect("the backend lowers sce-static: it lowered the arguments");
            // docs/adr/0167, D4: an argument that can fail stops the call before
            // it is made, `error.execution` names it, and the block the call
            // stands in ends (E12 D5).
            let received = can_fail.then(|| {
                crate::forge::static_lowering::receive_static_statement(
                    lang,
                    &stmt,
                    &callee,
                    &typed_args,
                    &format!("{}{}", self.symbol_prefix, self.machine_name),
                    self.raises_error,
                    &format!("<sce:action name='{name}'>"),
                )
                .expect("the backend lowers sce-static: it lowered the arguments")
            });
            match (reads_payload, binding) {
                (true, Some(binding)) => {
                    let guarded = match &received {
                        Some(refusable) => Guarded::Refusable(refusable),
                        None => Guarded::Call(&stmt),
                    };
                    self.payload_events.insert(binding.event.to_string());
                    action.native_action_rendered = guard_payload(
                        lang,
                        self.machine_name,
                        self.symbol_prefix,
                        binding.event,
                        &name,
                        guarded,
                        self.raises_error,
                    );
                    action.native_action_fails = refusal_is_expression(lang);
                }
                _ => {
                    action.native_action_fails = received.is_some() && refusal_is_expression(lang);
                    action.native_action_rendered = received.unwrap_or(stmt);
                }
            }
            return;
        }

        // Arg-bearing: `validate` guarantees a transition binding with a
        // resolved, payload-eligible schema, so the lookups below are total.
        let binding =
            binding.expect("validated: arg-bearing native action is a <transition> child");
        let schema = binding
            .schema
            .expect("validated: arg-bearing native action has a schema");

        let accessor = payload_accessor(lang, binding.event);
        let mut call_args: Vec<String> = Vec::new();
        let mut params: Signature = Vec::new();
        for arg in &action.params {
            let field = arg_field(&arg.expr).expect("validated: bare _event.data field");
            let f = schema
                .fields
                .iter()
                .find(|f| f.id == field)
                .expect("validated: field exists on schema");
            let pname = if arg.name.is_empty() {
                field.to_string()
            } else {
                arg.name.clone()
            };
            // An eligible schema holds no optional field (docs/adr/0055).
            let ty = f.sce_type.present_type();
            call_args.extend(args_for(lang, &accessor, field, ty));
            params.push(HostParam::of(pname, EntryType::Scalar(ty.clone())));
        }

        self.payload_events.insert(binding.event.to_string());
        self.sigs.entry(name.clone()).or_insert(params);

        let stmt = call(lang, self.receiver, &name, &call_args);
        action.native_action_rendered = guard_payload(
            lang,
            self.machine_name,
            self.symbol_prefix,
            binding.event,
            &name,
            Guarded::Call(&stmt),
            self.raises_error,
        );
        action.native_action_fails = refusal_is_expression(lang);
    }
}

impl CallRendering<'_> {
    /// The arguments of `action`, a call of an operation of a seam the document
    /// imports whose parameters are `params`, each lowered into its parameter's
    /// type for this pass's backend, in the operation's order, and whether one
    /// reads the payload of the event the action's transition takes: the one
    /// rule a seam's argument is lowered by, whichever lane writes the call
    /// ([`crate::forge::seam_call::lower_argument`]).
    fn seam_arguments(
        &self,
        action: &Action,
        params: &[(String, crate::forge::value_type::ValueType)],
        binding: Option<&PayloadBinding>,
        proven: &crate::forge::narrowing::Facts,
    ) -> (Vec<crate::forge::seam_call::SeamArgument>, bool) {
        let static_scope = self
            .static_scope
            .expect("validated: a seam is imported under sce-static alone");
        let event = binding.map(|b| (b.event, b.schema));
        let mut reads_payload = false;
        let lowered = params
            .iter()
            .map(|(param, ty)| {
                let arg = action
                    .params
                    .iter()
                    .find(|arg| arg.name == *param)
                    .expect("validated: an argument gives every parameter");
                let lowered = crate::forge::seam_call::lower_argument(
                    static_scope,
                    event,
                    arg,
                    self.lang,
                    proven,
                    &self.held_enums,
                    ty,
                )
                .expect("validated: the argument is held to its parameter's type");
                reads_payload |= lowered.reads_payload;
                lowered
            })
            .collect();
        (lowered, reads_payload)
    }

    /// What `rendered`, the call of a seam `action` makes, is rendered as where
    /// the action stands: within the check that the payload its arguments read
    /// is the one delivered when one reads it ([`guard_payload`]), as it is
    /// otherwise.
    fn seam_act_rendered(
        &mut self,
        action: &Action,
        rendered: String,
        reads_payload: bool,
        binding: Option<&PayloadBinding>,
    ) -> String {
        match (reads_payload, binding) {
            (true, Some(binding)) => {
                self.payload_events.insert(binding.event.to_string());
                guard_payload(
                    self.lang,
                    self.machine_name,
                    self.symbol_prefix,
                    binding.event,
                    &action.native_action_name,
                    Guarded::Refusable(&rendered),
                    self.raises_error,
                )
            }
            _ => rendered,
        }
    }

    /// Lower `action`, a call of the operation `act` of a seam the document
    /// imports, for a C11 machine (docs/adr/0170, the amendment for a C11
    /// machine that calls a seam), to a statement: each argument is held in the
    /// type the seam's header takes it in, in the operation's order, and a call
    /// that broke the operation's contract raises the breach on the internal
    /// queue and leaves the function the block is
    /// ([`refusal_is_expression`]). The call is no operation of the host's own,
    /// so it adds no signature.
    fn lower_c11_seam_act(
        &mut self,
        action: &mut Action,
        act: &crate::forge::seam_call::C11SeamAct,
        binding: Option<&PayloadBinding>,
        proven: &crate::forge::narrowing::Facts,
    ) {
        let (arguments, reads_payload) = self.seam_arguments(action, &act.params, binding, proven);
        // docs/adr/0167, D4: an argument that can fail stops the call before it
        // is made, `error.execution` names it, and the block the call stands in
        // ends, as it does for an act of the host.
        let failed = arguments.iter().any(|argument| argument.can_fail).then(|| {
            crate::forge::static_lowering::argument_failure(
                self.lang,
                &format!("{}{}", self.symbol_prefix, self.machine_name),
                self.raises_error,
                &format!("<sce:action name='{}'>", action.native_action_name),
            )
            .expect("the backend lowers sce-static: it lowered the arguments")
        });
        let texts: Vec<String> = arguments
            .into_iter()
            .map(|argument| argument.text)
            .collect();
        let rendered = act.statement(&texts, failed.as_deref());
        action.native_action_rendered =
            self.seam_act_rendered(action, rendered, reads_payload, binding);
    }

    /// Lower `action`, a call of the operation `act` of a seam the document
    /// imports, for a C++ machine (docs/adr/0170, the amendment for a C++
    /// machine that calls a seam), to an expression that is `true` when the
    /// call was not made or broke the operation's contract
    /// ([`refusal_is_expression`]): each argument is held in a local, in the
    /// operation's order, and handed to the entry of the seam's C11 header in
    /// the form the entry takes it. The call is no operation of the host's
    /// own, so it adds no signature.
    fn lower_cpp_seam_act(
        &mut self,
        action: &mut Action,
        act: &crate::forge::seam_call::CppSeamAct,
        binding: Option<&PayloadBinding>,
        proven: &crate::forge::narrowing::Facts,
    ) {
        let (arguments, reads_payload) = self.seam_arguments(action, &act.params, binding, proven);
        // docs/adr/0167, D4: an argument that can fail stops the call before it
        // is made, `error.execution` names it, and the block the call stands in
        // ends, as it does for an act of the host.
        let failed = arguments.iter().any(|argument| argument.can_fail).then(|| {
            crate::forge::static_lowering::argument_failure(
                self.lang,
                &format!("{}{}", self.symbol_prefix, self.machine_name),
                self.raises_error,
                &format!("<sce:action name='{}'>", action.native_action_name),
            )
            .expect("the backend lowers sce-static: it lowered the arguments")
        });
        let texts: Vec<String> = arguments
            .into_iter()
            .map(|argument| argument.text)
            .collect();
        let rendered = act.expression(&texts, failed.as_deref());
        action.native_action_fails = true;
        action.native_action_rendered =
            self.seam_act_rendered(action, rendered, reads_payload, binding);
    }

    /// Lower `action`, a call of the operation `act` of a seam the document
    /// imports (docs/adr/0170, the amendment of order step 6, item 8), to an
    /// expression that is `true` when the call broke the operation's contract:
    /// the breach is then raised on the internal queue as `error.seam.contract`
    /// or `error.seam.timeout`, and ends the block the action stands in, as an
    /// error does. The call is no operation of the host's own, so it adds no
    /// signature. Each argument is lowered into its parameter's type and held,
    /// in the operation's order, before the call borrows the host to make it.
    fn lower_seam_act(
        &mut self,
        action: &mut Action,
        act: &crate::forge::seam_call::RustSeamAct,
        binding: Option<&PayloadBinding>,
        proven: &crate::forge::narrowing::Facts,
    ) {
        let (arguments, reads_payload) = self.seam_arguments(action, &act.params, binding, proven);
        let mut held = String::new();
        let mut args = Vec::with_capacity(act.params.len());
        for (position, lowered) in arguments.into_iter().enumerate() {
            let local = format!("sce_arg_{position}");
            // A byte string or a text is made in the seam's own type of it from
            // the argument, under the bound validation proved of it, and lent
            // (the amendment for a call that carries a byte string and a text).
            if let Some(held_in) = &act.held_in[position] {
                let bound = lowered
                    .bound
                    .expect("validated: a byte string or a text lent to a seam is bounded");
                held.push_str(&format!(
                    "let {local}: {held_in} = {held_in}::within::<{bound}>(&{}); ",
                    lowered.text
                ));
                args.push(format!("&{local}"));
                continue;
            }
            // A list of a count is copied from the list variable the argument
            // names into the seam's own type of it, and lent (the amendment
            // for a value that may be absent).
            if let Some(list) = &act.listed[position] {
                held.push_str(&list.held(&local, &lowered.text));
                held.push(' ');
                args.push(format!("&{local}"));
                continue;
            }
            // A byte string that may be absent is made in the `Option` of the
            // seam's own type of it from the variable the argument names, and
            // lent (docs/adr/0212, the order of work, step 6).
            if let Some(absent) = &act.absent_bytes[position] {
                held.push_str(&absent.held(&local, &lowered.text));
                held.push(' ');
                args.push(format!("&{local}"));
                continue;
            }
            held.push_str(&format!("let {local} = {}; ", lowered.text));
            // A value of an enumeration crosses from the machine's own type into
            // the one the seam takes (docs/adr/0170, the amendment for the first
            // seam written above another, item 1).
            args.push(match &act.into_seam[position] {
                Some(into_seam) => format!("{into_seam}({local})"),
                None => local,
            });
        }
        let raised = |event: &str| {
            format!(
                "{}{}Event::{}",
                self.symbol_prefix,
                self.machine_name,
                member_spelling::to_event_variant(event.to_string())
            )
        };
        let call = format!(
            "match {}({}) {{ Ok(()) => false, Err(fault) => {{ \
             let sce_breach = {}; \
             engine.raise_with(match sce_breach {{ \
             ::sce_rust_runtime::SeamBreach::Contract {{ .. }} => {}, \
             ::sce_rust_runtime::SeamBreach::Timeout {{ .. }} => {} }}, \
             |raised| sce_breach.fill(raised)); true }} }}",
            act.call,
            args.join(", "),
            act.breach,
            raised(crate::forge::seam_call::CONTRACT_EVENT),
            raised(crate::forge::seam_call::TIMEOUT_EVENT)
        );
        // A block holds the arguments; a call of no argument is the match alone.
        let rendered = if held.is_empty() {
            call
        } else {
            format!("{{ {held}{call} }}")
        };
        action.native_action_fails = true;
        action.native_action_rendered =
            self.seam_act_rendered(action, rendered, reads_payload, binding);
    }
}

/// The backend's spelling of the bound typed payload a native action reads its
/// arguments from.
///
/// Each one is the SAME field the backend's `build_*_event_payload` twin
/// already fills on the populate seam and reads in a native transition guard.
/// The two channels read one payload, so a native action can never see a value
/// a guard on the same event could not.
fn payload_accessor(lang: Language, event: &str) -> String {
    let variant = member_spelling::to_event_variant(event.to_string());
    match lang {
        // Bound by the payload-sum `match` arm emitted around the call.
        Language::Rust => "ev".to_string(),
        Language::Go => format!("p.pending{variant}Payload"),
        Language::Cpp => format!("pending{variant}Payload_"),
        // Bound by the `?.let` / walrus binding emitted around the call.
        Language::Kotlin => "it".to_string(),
        Language::Python => "_p".to_string(),
        // docs/adr/0124, D1: the data of the event being processed, owned or
        // lent alike.
        Language::C11 => crate::forge::payload_names::c11_event_data_read(
            &event.replace(['.', '-'], "_").to_lowercase(),
        ),
        Language::Swift => no_swift_emitter("payload_accessor"),
    }
}

/// What the host of a machine that imports a seam answers of the seams, beside
/// its own operations (docs/adr/0170, the amendment of order step 6, item 9),
/// in the form its lane declares it.
#[derive(Clone, Copy)]
enum SeamHosts<'a> {
    /// A Rust host's interface extends the trait named, which declares the
    /// checked caller of each seam ([`crate::forge::seam_call::rust_seams_trait`]).
    Supertrait(&'a str),
    /// A C11 host's table holds the members given, one that answers the
    /// checked caller of each seam ([`crate::forge::seam_call::c11_host_members`]),
    /// and a C++ host's interface the methods given, one that answers each
    /// ([`crate::forge::seam_call::cpp_host_members`]).
    Members(&'a str),
}

/// What [`guard_payload`] holds: the call as a statement that cannot refuse
/// it, or one [`crate::forge::static_lowering::receive_static_statement`]
/// received, which refuses the call when an argument fails, in the form
/// [`refusal_is_expression`] names for the backend.
#[derive(Clone, Copy)]
enum Guarded<'a> {
    Call(&'a str),
    Refusable(&'a str),
}

/// Whether a call site that can refuse its call is rendered as an expression
/// that is `true` when it refused, which the backend's dispatcher follows with
/// the exit of the block it stands in (`Action::native_action_fails`). C and
/// Python render a statement with the exit written in it instead: a C block is
/// a function its `return` leaves, and a Python block is left by the
/// `_ActionAbort` every block catches. Each backend's
/// [`crate::forge::static_lowering::StaticTarget::receiving_host_call`] spells
/// the same form.
pub(crate) fn refusal_is_expression(lang: Language) -> bool {
    match lang {
        Language::Rust | Language::Cpp | Language::Kotlin | Language::Go | Language::Swift => true,
        Language::C11 | Language::Python => false,
    }
}

/// Wrap the call in the check that proves the bound typed payload is the one
/// this action reads from, and say so when it is not there.
///
/// An event that arrives without its typed payload cannot supply the
/// arguments. Two things can produce one, and only one of them is a host
/// mistake: a host reaching for `raise_<event>_by_name` instead of the
/// generated typed inject, and the DOCUMENT'S OWN `<raise event="…"/>` of a
/// payload-typed event — legal SCXML that this generator accepts. So the
/// answer cannot be "blame the caller". The spec already names one, cited in
/// the body below: the failure is signalled as `error.execution` on the
/// internal event queue, which the document can answer with a transition of
/// its own.
///
/// That is what every backend emits here, in its own convention — one
/// behaviour rather than six. It replaces two wrong answers measured on
/// 2026-08-24 against one document: five backends skipped in silence, and Rust
/// alone aborted the process through a `debug_assert!` that a release build
/// compiled away, so the same legal document either killed a development build
/// or did nothing at all depending on the profile.
///
/// An argument the delivery cannot supply is an argument that failed, so the
/// block the call stands in ends there, as it ends for an argument whose
/// computation failed (docs/adr/0167, D4): the guarded call is rendered as
/// [`refusal_is_expression`] says, `true` when the payload was absent or
/// `inner` refused, or, for C and Python, with the exit written in its arm.
///
/// `raises_error` is `false` for a document that declares no `error.execution`
/// event; there is then no enum variant to name and nothing could match the
/// event anyway, so the arm raises nothing and only ends the block. That is
/// the same `'error.execution' in model.events` condition every other raise
/// site in this generator is written under.
fn guard_payload(
    lang: Language,
    machine_name: &str,
    symbol_prefix: &str,
    event: &str,
    action_name: &str,
    inner: Guarded<'_>,
    raises_error: bool,
) -> String {
    let variant = member_spelling::to_event_variant(event.to_string());
    // §scxml-3.12.2: `error.execution` is the processor's own signal for errors
    // "internal to the execution of the document, such as those arising from
    // expression evaluation", and it MUST go on the internal event queue — where
    // a transition can answer it, or nothing can and it is discarded. An
    // argument the delivery cannot supply is exactly such an error, which is why
    // neither silence nor a process abort is available here. Cited in the body
    // rather than the doc comment because the ledger's Rust resolver binds a
    // citation to the symbol enclosing it, and a `///` line encloses nothing.
    //
    // One message for all six. A per-backend wording is how a single contract
    // turns back into six, which is the drift this lowering exists to prevent.
    // Its text is a row of the C11 machine's table of reasons, which measures
    // what a C11 machine raises for its slot (docs/adr/0086, section 8.6 (b)).
    let reason = crate::forge::c11_reasons::ACTION_PAYLOAD_ABSENT;
    let holes = [action_name, event];
    let msg = reason
        .fill(&holes)
        .expect("the reason takes the action's name and the event");
    match lang {
        Language::Rust => {
            // docs/adr/0124: the data the hook is handed, owned by a queue or
            // lent by a host alike.
            let enum_name = crate::forge::payload_names::rust_event_data_enum(machine_name);
            let otherwise = if raises_error {
                format!(
                    "engine.raise_platform_error(\
                     {machine_name}Event::ErrorExecution, \
                     ::sce_rust_runtime::ErrorReason::PayloadRefused, {msg:?}); "
                )
            } else {
                String::new()
            };
            let taken = match inner {
                Guarded::Call(stmt) => format!("{stmt} false"),
                Guarded::Refusable(refused) => refused.to_string(),
            };
            format!(
                "match sce_event_data {{\n            \
                 {enum_name}::{variant}(ev) => {{ {taken} }}\n            \
                 _ => {{ {otherwise}true }}\n        }}"
            )
        }
        Language::Go => {
            let otherwise = if raises_error {
                format!(
                    "\t\tengine.Raise(sce.NewPlatformError(\
                     {machine_name}EventErrorExecution, \
                     sceerrorreason.ErrorReasonPayloadRefused, \"{msg}\"))\n"
                )
            } else {
                String::new()
            };
            let taken = match inner {
                Guarded::Call(stmt) => format!("{stmt}\n\t\t\treturn false"),
                Guarded::Refusable(refused) => format!("return {refused}"),
            };
            format!(
                "func() bool {{\n\t\tif p.pendingPayloadTag == {machine_name}PayloadTag{variant} \
                 {{\n\t\t\t{taken}\n\t\t}}\n{otherwise}\t\treturn true\n\t}}()"
            )
        }
        Language::Cpp => {
            let otherwise = if raises_error {
                format!(
                    "engine.raise(Engine::EventWithMetadata::platformError(\
                     Event::Error_execution, ::SCE::Common::ErrorReason::PayloadRefused, \
                     \"{msg}\")); "
                )
            } else {
                String::new()
            };
            let taken = match inner {
                Guarded::Call(stmt) => format!("{stmt} return false;"),
                Guarded::Refusable(refused) => format!("return {refused};"),
            };
            format!(
                "([&]() -> bool {{\n    if (pendingPayloadTag_ == {machine_name}PayloadTag::{variant}) \
                 {{ {taken} }}\n    {otherwise}return true;\n}})()"
            )
        }
        Language::Kotlin => {
            let otherwise = if raises_error {
                format!(
                    "raisePlatformError({machine_name}Event.Error.Execution, \
                     ErrorReason.PAYLOAD_REFUSED, \"{msg}\"); "
                )
            } else {
                String::new()
            };
            let taken = match inner {
                Guarded::Call(stmt) => format!("{stmt}; false"),
                Guarded::Refusable(refused) => refused.to_string(),
            };
            format!("(pending{variant}Payload?.let {{ {taken} }} ?: run {{ {otherwise}true }})")
        }
        Language::Python => {
            let snake = letter_case::to_snake_case(event.to_string());
            // A block of its own, whose lines the dispatcher indents one by one
            // (`actions/native_action.py.jinja2`): the call, or the `try` block
            // that receives a failing argument of a `sce-static` machine's call,
            // under the check that binds the payload, and the arm that raises
            // and ends the block when it was not delivered.
            let (Guarded::Call(body) | Guarded::Refusable(body)) = inner;
            let body = body
                .lines()
                .map(|line| format!("    {line}"))
                .collect::<Vec<_>>()
                .join("\n");
            // `_raise_error_execution` is this backend's single raise site
            // (emitted unconditionally); calling it is what keeps
            // `_event.type` and `_event.data` filled the same way here as
            // everywhere else Python signals a platform error.
            let otherwise = if raises_error {
                format!(
                    "\n    self._raise_error_execution(\
                     engine, _ErrorReason.PAYLOAD_REFUSED, \"{msg}\")"
                )
            } else {
                String::new()
            };
            format!(
                "if (_p := self._pending_{snake}_payload) is not None:\n{body}\n\
                 else:{otherwise}\n    raise _ActionAbort"
            )
        }
        Language::C11 => {
            let upper = machine_name.to_uppercase();
            let token = event.replace(['.', '-'], "_").to_uppercase();
            let (Guarded::Call(body) | Guarded::Refusable(body)) = inner;
            // `_raise_platform_error` is emitted unconditionally by this
            // backend's header and its own comment calls itself "the single way
            // generated code raises a platform error" — hand-rolling the
            // carrier here is exactly the drift it exists to absorb, and would
            // leave `_event.type` and `_event.data` empty.
            //
            // The machine's own symbols carry the suite prefix (the function
            // and the event constant), the payload channel's tag does not.
            let otherwise = if raises_error {
                let symbol_upper = symbol_prefix.to_uppercase();
                let literal = reason
                    .literal(&holes)
                    .expect("an action emits its reason before the machine's slot is computed");
                format!(
                    "\n    {symbol_prefix}{machine_name}_raise_platform_error(\
                     sm, {symbol_upper}{upper}_EVENT_ERROR_EXECUTION, \
                     ERROR_REASON_PAYLOAD_REFUSED, {literal});"
                )
            } else {
                String::new()
            };
            format!(
                "if ({}.tag == {upper}_PAYLOAD_{token}) \
                 {{\n    {body}\n}} else {{{otherwise}\n    return;\n}}",
                crate::forge::payload_names::C11_EVENT_DATA
            )
        }
        Language::Swift => no_swift_emitter("guard_payload"),
    }
}

/// Emit the host interface every `<sce:action>` in the document dispatches
/// through, in the target language's own expression of "an interface".
///
/// The construct is engine-free BY DEFINITION, so each of these is a direct
/// call surface rather than a registry lookup: a Rust trait bound on the
/// policy, a Go or Kotlin interface, a C++ abstract base, a Python `Protocol`,
/// a C11 struct of function pointers. Rust's is the only one that makes "the
/// host supplied it" a compile-time fact for free; the other five take the
/// interface where the machine is constructed, which puts the same guarantee
/// at the one call every host has to make anyway.
///
/// After the acts come the operations that answer a child's host
/// ([`ChildHost`]), each returning the interface of the child it answers for.
/// They are declared beside the acts because the host a parent already has is
/// where it obtains the host of a child (docs/adr/0005, decision 6). `seams`
/// is what the host answers of the seams the machine imports ([`SeamHosts`]).
fn build_interface(
    lang: Language,
    interface_name: &str,
    seams: Option<SeamHosts<'_>>,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    const DOC: [&str; 3] = [
        "W3C SCXML G.7: host operations dispatched by `<sce:action>`.",
        "The host supplies the side effects while the statechart keeps each",
        "operation symbolic. No runtime script engine is involved.",
    ];
    let doc = |prefix: &str| -> String {
        DOC.iter()
            .map(|l| format!("{prefix}{l}\n"))
            .collect::<Vec<_>>()
            .join("")
    };
    let plist =
        |sig: &Signature| -> Vec<String> { sig.iter().flat_map(|p| params_for(lang, p)).collect() };

    // The realization leads the members, so a reader of the interface meets
    // what the host owes before the operations it owes it through.
    let mut methods = if has_duty {
        realization_member(lang).to_string()
    } else {
        String::new()
    };
    match lang {
        Language::Rust => {
            for (name, sig) in sigs {
                let params = plist(sig).join(", ");
                let sep = if params.is_empty() { "" } else { ", " };
                methods.push_str(&format!(
                    "    fn {}(&mut self{sep}{params});\n",
                    method_name(lang, name)
                ));
            }
            // The host of a child is a type the parent's host chooses, since the child's
            // machine is generic over it (`ChildPolicy<A>`): an associated type bounded
            // by the child's own trait, and an operation that answers a value of it.
            // The bound is `'static` because `Engine` stores the policy and erases its
            // lifetime.
            let mut associated = String::new();
            for child in children {
                associated.push_str(&format!(
                    "    type {}: {} + 'static;\n",
                    child.associated_type(),
                    child.child_interface
                ));
                methods.push_str(&format!(
                    "    fn {}(&mut self) -> Self::{};\n",
                    method_name(lang, &child.operation),
                    child.associated_type()
                ));
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's.
            for input in inputs {
                methods.push_str(&format!(
                    "    /// The input `{}` as the host holds it now (docs/adr/0172, D2).\n    \
                     fn {}(&self) -> {};\n",
                    input.id, input.method, input.ty
                ));
            }
            // docs/adr/0156, D17: the calls a run trace says a step made are the
            // acts the host tells it was asked. Its types are `core`'s, so a
            // `no_std` machine's interface declares it as well, and a host that
            // keeps no record of its acts tells none.
            methods.push_str(
                "    /// Tell `tell` each act this host was asked since it was last asked\n    \
                 /// this, oldest first, by the act's name with its arguments in the saved\n    \
                 /// form, the object of them, or none for an act of no argument: the calls\n    \
                 /// a run trace says a step made (docs/adr/0156, D17). A host that keeps\n    \
                 /// no record of its acts tells none.\n    \
                 fn told_calls(&mut self, _tell: &mut dyn FnMut(&'static str, Option<&str>)) {}\n",
            );
            // docs/adr/0170, the amendment of order step 6, item 9: the host of a
            // machine that imports a seam answers the seam's checked caller too.
            let bound = match seams {
                Some(SeamHosts::Supertrait(seams)) => format!(": {seams}"),
                Some(SeamHosts::Members(_)) | None => String::new(),
            };
            format!(
                "{}pub trait {interface_name}{bound} {{\n{associated}{methods}}}\n",
                doc("/// ")
            )
        }
        Language::Go => {
            for (name, sig) in sigs {
                methods.push_str(&format!(
                    "\t{}({})\n",
                    method_name(lang, name),
                    plist(sig).join(", ")
                ));
            }
            // The child's interface is declared beside its machine, in the one package
            // the parent and the children it invokes are generated into.
            for child in children {
                methods.push_str(&format!(
                    "\t{}() {}\n",
                    method_name(lang, &child.operation),
                    child.child_interface
                ));
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's. A ranged input's type of
            // its own is declared before the interface that answers it.
            let ranged_defs = input_members(inputs, &mut methods, |input| {
                format!(
                    "\t// {} answers the input `{}` as the host holds it now (docs/adr/0172, D2).\n\
                     \t{}() {}\n",
                    input.method, input.id, input.method, input.ty
                )
            });
            format!(
                "{ranged_defs}{}type {interface_name} interface {{\n{methods}}}\n",
                doc("// ")
            )
        }
        Language::Kotlin => {
            for (name, sig) in sigs {
                methods.push_str(&format!(
                    "    fun {}({})\n",
                    method_name(lang, name),
                    plist(sig).join(", ")
                ));
            }
            for child in children {
                methods.push_str(&format!(
                    "    fun {}(): {}\n",
                    method_name(lang, &child.operation),
                    child.child_interface
                ));
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's. A ranged input's type of
            // its own is declared before the interface that answers it.
            let ranged_defs = input_members(inputs, &mut methods, |input| {
                format!(
                    "    /** The input `{}` as the host holds it now (docs/adr/0172, D2). */\n    \
                     fun {}(): {}\n",
                    input.id, input.method, input.ty
                )
            });
            format!(
                "{ranged_defs}/**\n{} */\ninterface {interface_name} {{\n{methods}}}\n\n{}",
                doc(" * "),
                kotlin_recording_host(interface_name, sigs, children, has_duty, inputs)
            )
        }
        Language::Python => {
            for (name, sig) in sigs {
                let params = plist(sig).join(", ");
                let sep = if params.is_empty() { "" } else { ", " };
                methods.push_str(&format!(
                    "    def {}(self{sep}{params}) -> None:\n        ...\n\n",
                    method_name(lang, name)
                ));
            }
            // The child's interface is declared by the child's own module, which the
            // machine imports where it starts the child, so the annotation names it
            // as text and nothing here has to import a sibling at load.
            for child in children {
                methods.push_str(&format!(
                    "    def {}(self) -> \"{}\":\n        \"\"\"The host the child is built with, asked each time it starts.\"\"\"\n        ...\n\n",
                    method_name(lang, &child.operation),
                    child.child_interface
                ));
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's. A ranged input's class of
            // its own is declared before the protocol that answers it.
            let ranged_defs = input_members(inputs, &mut methods, |input| {
                format!(
                    "    def {}(self) -> {}:\n        \
                     \"\"\"The input `{}` as the host holds it now (docs/adr/0172, D2).\"\"\"\n        \
                     ...\n\n",
                    input.method, input.ty, input.id
                )
            });
            format!(
                "{ranged_defs}class {interface_name}(Protocol):\n    \"\"\"\n{}    \"\"\"\n\n{methods}",
                doc("    ")
            )
        }
        Language::Cpp => {
            for (name, sig) in sigs {
                methods.push_str(&format!(
                    "    virtual void {}({}) = 0;\n",
                    method_name(lang, name),
                    plist(sig).join(", ")
                ));
            }
            // A reference to a host the answering host owns, as the machine's own host
            // is: the machine does not own it and its owner outlives the child, which
            // is built with it and never keeps it past its own end.
            for child in children {
                methods.push_str(&format!(
                    "    virtual {}& {}() = 0;\n",
                    child.child_interface,
                    method_name(lang, &child.operation)
                ));
            }
            // docs/adr/0170, the amendment for a C++ machine that calls a seam:
            // the method that answers the checked caller of each seam the
            // machine imports.
            if let Some(SeamHosts::Members(members)) = seams {
                methods.push_str(members);
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's.
            for input in inputs {
                methods.push_str(&format!(
                    "    // The input `{}` as the host holds it now (docs/adr/0172, D2).\n    \
                     virtual {} {}() const = 0;\n",
                    input.id, input.ty, input.method
                ));
            }
            format!(
                "{}struct {interface_name} {{\n    virtual ~{interface_name}() = default;\n\
                 {methods}}};\n",
                doc("// ")
            )
        }
        Language::C11 => {
            // A struct of function pointers plus the `user_data` C needs to
            // hand a host its own state back — the same shape the runtime's
            // host-processor registry already uses, so a C host meets one
            // convention rather than two.
            for (name, sig) in sigs {
                let mut params = vec![format!("void *{C11_USER_DATA}")];
                params.extend(plist(sig));
                methods.push_str(&format!(
                    "    void (*{})({});\n",
                    method_name(lang, name),
                    params.join(", ")
                ));
            }
            // The table of the host a child is built with, which `_invoked_begin`
            // copies as `_init_with_actions` copies the machine's own: a pointer to
            // a table the answering host owns for the length of the call, NULL
            // for a host that has none to give (the start is then refused).
            for child in children {
                methods.push_str(&format!(
                    "    const {} *(*{})(void *user_data);\n",
                    child.child_interface,
                    method_name(lang, &child.operation)
                ));
            }
            // docs/adr/0170, the amendment for a C11 machine that calls a seam:
            // the member that answers the checked caller of each seam the
            // machine imports.
            if let Some(SeamHosts::Members(members)) = seams {
                methods.push_str(members);
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's. A ranged input's type of
            // its own is declared before the table that answers it.
            let ranged_defs = input_members(inputs, &mut methods, |input| {
                format!(
                    "    /* The input `{}` as the host holds it now (docs/adr/0172, D2). */\n    \
                     {} (*{})(void *user_data);\n",
                    input.id, input.ty, input.method
                )
            });
            let tag = interface_name.trim_end_matches("_t");
            format!(
                "{ranged_defs}/*\n{}\n   Every member must be non-NULL before the machine runs: an unset\n   \
                 operation is an act the document declared and nobody performs,\n   \
                 which `_init_with_actions` refuses rather than discovers at the\n   \
                 first entry action. */\ntypedef struct {tag} {{\n{methods}    \
                 /* Handed back unchanged on every call — C's answer to the\n       \
                 receiver the other backends bind. */\n    void *user_data;\n}} \
                 {interface_name};\n",
                doc("   ")
            )
        }
        Language::Swift => {
            // A host is an object the machine holds and does not own the identity of, so
            // the interface is a class-bound protocol and a recorder is a class.
            for (name, sig) in sigs {
                methods.push_str(&format!(
                    "    func {}({})\n",
                    method_name(lang, name),
                    plist(sig).join(", ")
                ));
            }
            // The host of a child is an object the parent's host gives, one for each start
            // of the invoke: an existential of the child's own interface.
            for child in children {
                methods.push_str(&format!(
                    "    func {}() -> any {}\n",
                    method_name(lang, &child.operation),
                    child.child_interface
                ));
            }
            // docs/adr/0172, D4: each input the host provides, asked once as each turn
            // opens; reading it changes nothing of the host's. A ranged input's type of
            // its own is declared before the protocol that answers it.
            let ranged_defs = input_members(inputs, &mut methods, |input| {
                format!(
                    "    /// The input `{}` as the host holds it now (docs/adr/0172, D2).\n    \
                     func {}() -> {}\n",
                    input.id, input.method, input.ty
                )
            });
            format!(
                "{ranged_defs}{}public protocol {interface_name}: AnyObject {{\n{methods}}}\n\n{}",
                doc("/// "),
                swift_recording_host(interface_name, sigs, children, has_duty, inputs)
            )
        }
    }
}

/// docs/adr/0172, D1a and D4: write into `methods` the member `member` spells for each
/// input of `inputs`, in declaration order, and answer the declarations of the inputs'
/// types of their own (C11, Go, Python, Kotlin and Swift), each followed by a blank
/// line, which the interface carries before itself; empty where no input declares a
/// range.
fn input_members(
    inputs: &[HostInput],
    methods: &mut String,
    member: impl Fn(&HostInput) -> String,
) -> String {
    let mut ranged_defs = String::new();
    for input in inputs {
        methods.push_str(&member(input));
        if let Some(def) = &input.ty_def {
            ranged_defs.push_str(def);
            ranged_defs.push('\n');
        }
    }
    ranged_defs
}

/// `Recording<Interface>`: the Swift host interface's implementation that performs
/// nothing and records every call, in order, as a value, so a test drives the machine
/// with no host at all: send an event, read what the machine asked the host to do.
///
/// Generated from the same signatures as the interface, so a new `<sce:action>` is a
/// new recorded call and a changed argument a changed payload. A call is a case of
/// `Call` and compares by value; a call with no argument is a case with none.
///
/// A host that answers a child's host cannot invent one, so the recorder of such a parent
/// takes one source per child, a function the test gives, and records each question beside
/// the acts. The test keeps what the source answers, which is where it reads what the child
/// was asked to do.
fn swift_recording_host(
    interface_name: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    let lang = Language::Swift;
    let mut cases = String::new();
    let mut methods = String::new();
    let mut sources = String::new();
    let mut source_params: Vec<String> = Vec::new();
    let mut source_inits = String::new();
    for child in children {
        let method = method_name(lang, &child.operation);
        // A backticked name is a source's name without them.
        let source = format!("{}Source", method.trim_matches('`'));
        sources.push_str(&format!(
            "    /// Answers the host `{method}` is asked for; the test keeps what it answers.\n    \
             private let {source}: () -> any {}\n",
            child.child_interface
        ));
        source_params.push(format!(
            "{source}: @escaping () -> any {}",
            child.child_interface
        ));
        source_inits.push_str(&format!("        self.{source} = {source}\n"));
        cases.push_str(&format!("        case {method}\n"));
        methods.push_str(&format!(
            "\n    public func {method}() -> any {} {{\n        self.calls.append(.{method})\n        \
             return {source}()\n    }}\n",
            child.child_interface
        ));
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let types: Vec<String> = sig.iter().map(|p| host_param_type(lang, &p.ty)).collect();
        let idents: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let (case, recorded) = if sig.is_empty() {
            (format!("        case {method}\n"), format!(".{method}"))
        } else {
            (
                format!("        case {method}({})\n", types.join(", ")),
                format!(".{method}({})", idents.join(", ")),
            )
        };
        cases.push_str(&case);
        methods.push_str(&format!(
            "\n    public func {method}({}) {{\n        self.calls.append({recorded})\n    }}\n",
            params.join(", ")
        ));
    }
    // A recorder performs nothing, so it says it simulates (docs/adr/0038,
    // decision 4): a machine with a duty refuses it unless the caller accepts a
    // simulated host by name.
    let realization = if has_duty {
        "    public let realization: ActionRealization = .simulates\n\n"
    } else {
        ""
    };
    let init = if children.is_empty() {
        "    public init() {}\n".to_string()
    } else {
        format!(
            "    public init({}) {{\n{source_inits}    }}\n",
            source_params.join(", ")
        )
    };
    let sources = if sources.is_empty() {
        String::new()
    } else {
        format!("{sources}\n")
    };
    // docs/adr/0172, D4: each input answers the value the test gave it last; a turn
    // that reads one the test gave none is a test that forgot it, and says so.
    let mut held = String::new();
    for input in inputs {
        let HostInput { id, method, ty, .. } = input;
        let pascal = letter_case::to_pascal_case(id.clone());
        let stored = format!("input{pascal}");
        held.push_str(&format!("    private var {stored}: {ty}?\n"));
        methods.push_str(&format!(
            "\n    /// The value the machine reads as the input `{id}` from the next turn on.\n    \
             public func set{pascal}(_ value: {ty}) {{\n        {stored} = value\n    }}\n\n    \
             public func {method}() -> {ty} {{\n        guard let value = {stored} else {{\n            \
             Swift.preconditionFailure(\"Recording{interface_name} was given no value of the input `{id}` \
             (set{pascal}) before a turn that reads it\")\n        }}\n        return value\n    }}\n"
        ));
    }
    let held = if held.is_empty() {
        String::new()
    } else {
        format!("{held}\n")
    };
    format!(
        "/// [`{interface_name}`] that performs nothing and records every call in order: the\n\
         /// host a test drives the machine with. Read `calls` after the machine has run; each\n\
         /// call is compared by value.\n\
         public final class Recording{interface_name}: {interface_name} {{\n    \
         /// One recorded host call.\n    public enum Call: Equatable {{\n{cases}    }}\n\n    \
         /// Every call so far, oldest first.\n    public private(set) var calls: [Call] = []\n\n\
         {held}{sources}{init}\n{realization}    \
         /// Forgets the calls recorded so far.\n    public func clear() {{\n        \
         calls.removeAll()\n    }}\n{methods}}}\n"
    )
}

/// `Recording<Interface>`: the Kotlin host interface's implementation that
/// performs nothing and records every call, in order, as a value — so a test
/// drives the machine with no host at all: send an event, read what the
/// machine asked the host to do, answer with an event, check the snapshot.
///
/// Generated from the same signatures as the interface, so it cannot fall out
/// of step with it: a new `<sce:action>` is a new recorded call, and a changed
/// argument a changed field. Each call is a `data class` (a `data object` for
/// a call with no argument), so a test compares whole calls by value.
///
/// A host that answers a child's host cannot invent one, so the recording host
/// of such a parent takes one source per child, a function the test gives, and
/// records each question beside the acts. The test keeps what the source
/// answers, which is where it reads what the child was asked to do.
fn kotlin_recording_host(
    interface_name: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    let lang = Language::Kotlin;
    let mut variants = String::new();
    // A recorder performs nothing, so it says it simulates (docs/adr/0038,
    // decision 4): a machine with a duty refuses it unless the caller accepts a
    // simulated host by name.
    let mut overrides = if has_duty {
        "    override val realization: ActionRealization = ActionRealization.SIMULATES\n\n"
            .to_string()
    } else {
        String::new()
    };
    let mut sources = String::new();
    for child in children {
        let method = method_name(lang, &child.operation);
        let variant = letter_case::to_pascal_case(method.clone());
        let source = format!("{method}Source");
        sources.push_str(&format!(
            "    /** Answers the host [{}] is asked for; the test keeps what it answers. */\n    \
             private val {source}: () -> {},\n",
            child.child_interface, child.child_interface
        ));
        variants.push_str(&format!("        data object {variant} : Call\n"));
        overrides.push_str(&format!(
            "    override fun {method}(): {} {{\n        sceRecorded += Call.{variant}\n        \
             return {source}()\n    }}\n",
            child.child_interface
        ));
    }
    let constructor = if sources.is_empty() {
        String::new()
    } else {
        format!("(\n{sources})")
    };
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let variant = letter_case::to_pascal_case(method.clone());
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        // A `bytes` argument arrives as a `ByteArray`, which a data class
        // compares by reference; it is recorded as a copy in a `List<Byte>`,
        // which compares by value, so the promise above holds for it too. One
        // that may be absent is a `ByteArray?`, recorded as a `List<Byte>?`.
        let fields: Vec<String> = sig
            .iter()
            .map(|HostParam { name: n, ty: t, .. }| match t {
                EntryType::Scalar(SceType::Bytes) => {
                    format!("val {}: List<Byte>", param_ident(lang, n))
                }
                EntryType::Optional {
                    elem: SceType::Bytes,
                } => format!("val {}: List<Byte>?", param_ident(lang, n)),
                _ => format!("val {}: {}", param_ident(lang, n), host_param_type(lang, t)),
            })
            .collect();
        let args: Vec<String> = sig
            .iter()
            .map(|HostParam { name: n, ty: t, .. }| match t {
                EntryType::Scalar(SceType::Bytes) => format!("{}.toList()", param_ident(lang, n)),
                EntryType::Optional {
                    elem: SceType::Bytes,
                } => format!("{}?.toList()", param_ident(lang, n)),
                _ => param_ident(lang, n),
            })
            .collect();
        if params.is_empty() {
            variants.push_str(&format!("        data object {variant} : Call\n"));
            overrides.push_str(&format!(
                "    override fun {method}() {{\n        sceRecorded += Call.{variant}\n    }}\n"
            ));
        } else {
            variants.push_str(&format!(
                "        data class {variant}({}) : Call\n",
                fields.join(", ")
            ));
            overrides.push_str(&format!(
                "    override fun {method}({}) {{\n        sceRecorded += Call.{variant}({})\n    }}\n",
                params.join(", "),
                args.join(", ")
            ));
        }
    }
    // docs/adr/0172, D4: each input answers the value the test gave it last; a turn
    // that reads one the test gave none is a test that forgot it, and says so.
    let mut held = String::new();
    for input in inputs {
        let HostInput { id, method, ty, .. } = input;
        let pascal = letter_case::to_pascal_case(id.clone());
        let stored = format!("input{pascal}");
        held.push_str(&format!(
            "    private var {stored}: {ty}? = null\n\n    \
             /** The value the machine reads as the input `{id}` from the next turn on. */\n    \
             fun set{pascal}(value: {ty}) {{\n        {stored} = value\n    }}\n\n"
        ));
        overrides.push_str(&format!(
            "    override fun {method}(): {ty} =\n        checkNotNull({stored}) {{\n            \
             \"Recording{interface_name} was given no value of the input `{id}` (set{pascal}) \
             before a turn that reads it\"\n        }}\n"
        ));
    }
    format!(
        "/**\n * [{interface_name}] that performs nothing and records every call in order —\n \
         * the host a test drives the machine with. Read [calls] after the machine\n \
         * has run; each call is compared by value.\n */\n\
         class Recording{interface_name}{constructor} : {interface_name} {{\n    \
         /** One recorded host call. */\n    sealed interface Call {{\n{variants}    }}\n\n    \
         private val sceRecorded = mutableListOf<Call>()\n\n    \
         /** Every call so far, oldest first. */\n    \
         val calls: List<Call>\n        get() = sceRecorded.toList()\n\n    \
         /** Forget the calls recorded so far. */\n    \
         fun clear() {{\n        sceRecorded.clear()\n    }}\n\n{held}{overrides}}}\n"
    )
}

/// Rust's empty host of a machine lent its host by each call (docs/adr/0235):
/// `interface_name`, whose acts are `sigs` and whose inputs are `inputs`,
/// implemented for `core::convert::Infallible`. The type has no value, so no
/// operation can be asked of it and each is a match on no case; no policy over
/// it is ever built. What it is for is its types: the run of such a machine
/// holds what a policy's associated types name, and those are the same for a
/// policy over any host, so the run names this one and no host of its caller.
fn rust_empty_host(
    interface_name: &str,
    sigs: &BTreeMap<String, Signature>,
    inputs: &[HostInput],
) -> String {
    let lang = Language::Rust;
    let mut methods = String::new();
    for (name, sig) in sigs {
        // Each parameter unbound: a body that matches on no value reads none.
        let params: Vec<String> = sig
            .iter()
            .flat_map(|p| params_for(lang, p))
            .map(|param| match param.split_once(": ") {
                Some((_, ty)) => format!("_: {ty}"),
                None => param,
            })
            .collect();
        let sep = if params.is_empty() { "" } else { ", " };
        methods.push_str(&format!(
            "    fn {}(&mut self{sep}{}) {{\n        match *self {{}}\n    }}\n",
            method_name(lang, name),
            params.join(", ")
        ));
    }
    for input in inputs {
        methods.push_str(&format!(
            "    fn {}(&self) -> {} {{\n        match *self {{}}\n    }}\n",
            input.method, input.ty
        ));
    }
    format!(
        "/// The host no value is (docs/adr/0235): the policy over it is never built,\n\
         /// and its types are the ones the policy over any host has, which the run\n\
         /// of a machine lent its host by each call is spelled in. No operation can\n\
         /// be asked of it, so each one matches on no value.\n\
         impl {interface_name} for ::core::convert::Infallible {{\n{methods}}}\n"
    )
}

/// `Recording<Interface>`: the Rust host trait's implementation that performs
/// nothing and records every call, in order, as a value — the twin of
/// [`kotlin_recording_host`], for the same reason: a test drives the machine
/// with no host at all, and reads back what the machine asked of it.
///
/// Generated from the same signatures as the trait, so it cannot fall out of
/// step with it. Each call is a variant of `<Interface>Call`, which derives
/// `PartialEq`, so a test compares whole calls by value; a borrowed argument
/// (`&str`, `&[u8]`) is recorded as its owned copy. The machine owns its host,
/// so a test reads the calls back through `Policy::actions()`.
///
/// A host that answers a child's host cannot invent one, so the recording host of
/// such a parent is generic over what each child answers and takes, for each, the
/// function that answers it, and records each question beside the acts — the twin
/// of what [`kotlin_recording_host`] does. It then has no `Default` and no `Debug`,
/// neither of which a function can give.
fn rust_recording_host(
    interface_name: &str,
    sigs: &BTreeMap<String, Signature>,
    children: &[ChildHost],
    has_duty: bool,
    inputs: &[HostInput],
) -> String {
    let lang = Language::Rust;
    // The type a recorded call holds an argument in: the owned copy of a borrowed
    // text or byte string, present or inside the `Option` an argument that may be
    // absent is taken in.
    let owned = |t: &EntryType| -> String {
        match t {
            EntryType::Scalar(SceType::String) => "String".to_string(),
            EntryType::Scalar(SceType::Bytes) => "Vec<u8>".to_string(),
            EntryType::Optional {
                elem: SceType::String,
            } => "Option<String>".to_string(),
            EntryType::Optional {
                elem: SceType::Bytes,
            } => "Option<Vec<u8>>".to_string(),
            _ => host_param_type(lang, t),
        }
    };
    let mut variants = String::new();
    // A recorder performs nothing, so it says it simulates (docs/adr/0038,
    // decision 4): a machine with a duty refuses it unless it is built with
    // `new_simulated`.
    let mut methods = if has_duty {
        "    const REALIZATION: ::sce_rust_runtime::ActionRealization =\n        \
         ::sce_rust_runtime::ActionRealization::Simulates;\n"
            .to_string()
    } else {
        String::new()
    };
    // What a parent with children adds: one type parameter and one source function
    // per child host, and the operation that records the question and answers.
    let mut type_params = Vec::new();
    let mut bounds = Vec::new();
    let mut fields = String::new();
    let mut ctor_params = Vec::new();
    let mut ctor_fields = Vec::new();
    let mut associated = String::new();
    // docs/adr/0156, D17: how each recorded call is told to a run trace's
    // port, an act by its name with its arguments in the saved form, and a
    // question of a child's host, which is no act, not at all.
    let mut told_arms = String::new();
    for child in children {
        let method = method_name(lang, &child.operation);
        let variant = letter_case::to_pascal_case(method.clone());
        let assoc = child.associated_type();
        let param = format!("{assoc}Host");
        type_params.push(param.clone());
        bounds.push(format!("{param}: {} + 'static", child.child_interface));
        fields.push_str(&format!("    {method}: Box<dyn FnMut() -> {param}>,\n"));
        ctor_params.push(format!("{method}: impl FnMut() -> {param} + 'static"));
        ctor_fields.push(format!("{method}: Box::new({method})"));
        associated.push_str(&format!("    type {assoc} = {param};\n"));
        variants.push_str(&format!("    {variant},\n"));
        told_arms.push_str(&format!(
            "                {interface_name}Call::{variant} => {{}}\n"
        ));
        methods.push_str(&format!(
            "    fn {method}(&mut self) -> {param} {{\n        self.calls.push({interface_name}Call::{variant});\n        (self.{method})()\n    }}\n"
        ));
    }
    for (name, sig) in sigs {
        let method = method_name(lang, name);
        let variant = letter_case::to_pascal_case(method.clone());
        let params: Vec<String> = sig.iter().flat_map(|p| params_for(lang, p)).collect();
        let sep = if params.is_empty() { "" } else { ", " };
        let told_name = literal_escape::escape_rust(name.clone());
        if sig.is_empty() {
            variants.push_str(&format!("    {variant},\n"));
            told_arms.push_str(&format!(
                "                {interface_name}Call::{variant} => sce_tell(\"{told_name}\", None),\n"
            ));
            methods.push_str(&format!(
                "    fn {method}(&mut self) {{\n        self.calls.push({interface_name}Call::{variant});\n    }}\n"
            ));
            continue;
        }
        let fields: Vec<String> = sig
            .iter()
            .map(|HostParam { name: n, ty: t, .. }| {
                format!("{}: {}", param_ident(lang, n), owned(t))
            })
            .collect();
        let values: Vec<String> = sig
            .iter()
            .map(|HostParam { name: n, ty: t, .. }| {
                let id = param_ident(lang, n);
                match t {
                    EntryType::Scalar(SceType::String) => format!("{id}: {id}.to_string()"),
                    EntryType::Scalar(SceType::Bytes) => format!("{id}: {id}.to_vec()"),
                    EntryType::Optional {
                        elem: SceType::String,
                    } => format!("{id}: {id}.map(str::to_string)"),
                    EntryType::Optional {
                        elem: SceType::Bytes,
                    } => format!("{id}: {id}.map(<[u8]>::to_vec)"),
                    _ => id,
                }
            })
            .collect();
        variants.push_str(&format!("    {variant} {{ {} }},\n", fields.join(", ")));
        // Each argument by its name in the saved form a run trace says it in:
        // a byte string as its Latin-1 text, and every other value as a saved
        // state writes it.
        let saved: Vec<String> = sig
            .iter()
            .map(|HostParam { name: n, ty: t, .. }| {
                let id = param_ident(lang, n);
                let value = match t {
                    EntryType::Scalar(SceType::Bytes) => {
                        format!("::sce_rust_runtime::saved_state::bytes_to_saved({id})")
                    }
                    EntryType::Optional {
                        elem: SceType::Bytes,
                    } => format!(
                        "::sce_rust_runtime::saved_state::optional_to_saved({id}.as_deref(), \
                         ::sce_rust_runtime::saved_state::bytes_to_saved)"
                    ),
                    _ => format!("::sce_rust_runtime::saved_state::SavedValue::to_saved({id})"),
                };
                format!(
                    "                        (\"{}\".to_string(), {value}),\n",
                    literal_escape::escape_rust(n.clone())
                )
            })
            .collect();
        let bound: Vec<String> = sig.iter().map(|p| param_ident(lang, &p.name)).collect();
        told_arms.push_str(&format!(
            "                {interface_name}Call::{variant} {{ {} }} => {{\n                    \
             let sce_arguments = ::sce_rust_runtime::json::write(&::sce_rust_runtime::json::Value::Object(vec![\n\
             {}                    ]));\n                    \
             sce_tell(\"{told_name}\", Some(&sce_arguments));\n                }}\n",
            bound.join(", "),
            saved.concat()
        ));
        methods.push_str(&format!(
            "    fn {method}(&mut self{sep}{}) {{\n        self.calls.push({interface_name}Call::{variant} {{ {} }});\n    }}\n",
            params.join(", "),
            values.join(", ")
        ));
    }
    // docs/adr/0156, D17: each call the trace port of a run has not been told
    // yet, told once, oldest first.
    if !sigs.is_empty() {
        methods.push_str(&format!(
            "    fn told_calls(&mut self, sce_tell: &mut dyn FnMut(&'static str, Option<&str>)) {{\n        \
             for call in self.calls.iter().skip(self.told) {{\n            \
             match call {{\n{told_arms}            }}\n        }}\n        \
             self.told = self.calls.len();\n    }}\n"
        ));
    }
    // docs/adr/0172, D4: each input answers the value the test gave it last; a turn
    // that reads one the test gave none is a test that forgot it, and says so. The
    // value is the host's own word, which it writes while the machine holds the host
    // and with no call into it, so it is set through a shared borrow
    // (`engine.policy().actions()`), as a host keeps its row in a cell.
    let mut setters = String::new();
    for input in inputs {
        let HostInput { id, method, ty, .. } = input;
        let field = format!("input_{method}");
        fields.push_str(&format!("    {field}: ::core::cell::Cell<Option<{ty}>>,\n"));
        ctor_fields.push(format!("{field}: ::core::cell::Cell::new(None)"));
        setters.push_str(&format!(
            "    /// The value the machine reads as the input `{id}` from the next turn on.\n    \
             pub fn set_{method}(&self, value: {ty}) {{\n        self.{field}.set(Some(value));\n    }}\n\n"
        ));
        methods.push_str(&format!(
            "    fn {method}(&self) -> {ty} {{\n        self.{field}.get().expect(\"Recording{interface_name} \
             was given no value of the input `{id}` (set_{method}) before a turn that reads it\")\n    }}\n"
        ));
    }
    let generics = if type_params.is_empty() {
        String::new()
    } else {
        format!("<{}>", type_params.join(", "))
    };
    let bounded = if bounds.is_empty() {
        String::new()
    } else {
        format!("<{}>", bounds.join(", "))
    };
    // A function is neither `Default` nor `Debug`, so a recorder that holds one is
    // built with `new` and derives neither.
    let derive = if children.is_empty() {
        "#[derive(Debug, Default)]\n"
    } else {
        ""
    };
    let constructor = if children.is_empty() {
        String::new()
    } else {
        format!(
            "    /// A recorder that answers each child's host with what its function\n    \
             /// returns, asked each time the machine starts the child.\n    \
             pub fn new({}) -> Self {{\n        Self {{\n            calls: Vec::new(),\n            told: 0,\n            {},\n        }}\n    }}\n\n",
            ctor_params.join(", "),
            ctor_fields.join(",\n            ")
        )
    };
    format!(
        "/// One call the machine made of its host, recorded by\n\
         /// [`Recording{interface_name}`].\n\
         #[derive(Debug, Clone, PartialEq)]\n\
         pub enum {interface_name}Call {{\n{variants}}}\n\n\
         /// [`{interface_name}`] that performs nothing and records every call in\n\
         /// order — the host a test drives the machine with. Read\n\
         /// [`calls`](Self::calls) after the machine has run.\n\
         {derive}\
         pub struct Recording{interface_name}{bounded} {{\n    calls: Vec<{interface_name}Call>,\n    \
         /// How many of `calls` a run trace's port has been told (docs/adr/0156, D17).\n    \
         told: usize,\n{host_fields}}}\n\n\
         impl{bounded} Recording{interface_name}{generics} {{\n\
         {constructor}{setters}    \
         /// Every call so far, oldest first.\n    \
         pub fn calls(&self) -> &[{interface_name}Call] {{\n        &self.calls\n    }}\n\n    \
         /// Forget the calls recorded so far.\n    \
         pub fn clear(&mut self) {{\n        self.calls.clear();\n        self.told = 0;\n    }}\n}}\n\n\
         impl{bounded} {interface_name} for Recording{interface_name}{generics} {{\n{associated}{methods}}}\n",
        host_fields = fields,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{Direction, EntryField, EntryType};
    use crate::parser::SCXMLParser;

    fn parse(scxml: &str) -> SCXMLModel {
        SCXMLParser::new().parse_string(scxml, "t").unwrap()
    }

    /// One schema with a bytes + uint32 payload, keyed by event name — the
    /// shape `validate` resolves arguments against.
    fn fragment_schema() -> BTreeMap<String, EntrySchema> {
        let schema = EntrySchema {
            name: "FragmentSchema".to_string(),
            event_name: "fragment.received".to_string(),
            fields: vec![
                EntryField {
                    id: "payload".to_string(),
                    sce_type: EntryType::Scalar(SceType::Bytes),
                    direction: Direction::In,
                    expr: None,
                    expr_spelling: None,
                    expr_splices: None,
                    quantity: None,
                    max_size: Some(64),
                    limit: None,
                    default_covers: Vec::new(),
                    retain: None,
                    initial: None,
                    initial_spelling: None,
                    since: None,
                    optional_since: None,
                    default: None,
                    default_spelling: None,
                    sensitivity: None,
                    valid_time: false,
                    link: None,
                    lent: false,
                    line: None,
                },
                EntryField {
                    id: "offset".to_string(),
                    sce_type: EntryType::Scalar(SceType::Uint32),
                    direction: Direction::In,
                    expr: None,
                    expr_spelling: None,
                    expr_splices: None,
                    quantity: None,
                    max_size: None,
                    limit: None,
                    default_covers: Vec::new(),
                    retain: None,
                    initial: None,
                    initial_spelling: None,
                    since: None,
                    optional_since: None,
                    default: None,
                    default_spelling: None,
                    sensitivity: None,
                    valid_time: false,
                    link: None,
                    lent: false,
                    line: None,
                },
            ],
            payload_none: false,
            datamodel_markers: Vec::new(),
            revision: None,
            source_location: None,
        };
        let mut m = BTreeMap::new();
        m.insert("fragment.received".to_string(), schema);
        m
    }

    #[test]
    fn sce_action_parses_onto_transition() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s">
                <state id="s"><transition event="e" target="s">
                    <sce:action name="do_effect" effect="notice"><sce:arg expr="_event.data.x"/></sce:action>
                </transition></state>
            </scxml>"#,
        );
        let tr = &model.states.get("s").unwrap().transitions[0];
        assert_eq!(tr.actions.len(), 1);
        assert_eq!(tr.actions[0].action_type, ACTION_TYPE);
        assert_eq!(tr.actions[0].native_action_name, "do_effect");
        assert_eq!(tr.actions[0].params.len(), 1);
        assert_eq!(tr.actions[0].params[0].expr, "_event.data.x");
    }

    #[test]
    fn valid_typed_and_noarg_actions_accepted() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><transition event="fragment.received" target="a">
                    <sce:action name="append" effect="notice"><sce:arg expr="_event.data.payload"/><sce:arg expr="_event.data.offset"/></sce:action>
                </transition></state>
                <state id="a"><transition event="reset" target="idle">
                    <sce:action name="reset_slot" effect="notice"/>
                </transition></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn unknown_field_rejected() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><transition event="fragment.received" target="idle">
                    <sce:action name="op" effect="notice"><sce:arg expr="_event.data.nope"/></sce:action>
                </transition></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn conflicting_signature_rejected() {
        // Same action name `f`, but `payload` is bytes on one transition and
        // `offset` is uint32 on another — one trait method cannot serve both.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle">
                    <transition event="fragment.received" target="idle">
                        <sce:action name="f" effect="notice"><sce:arg expr="_event.data.payload"/></sce:action>
                    </transition>
                    <transition event="fragment.received" target="idle">
                        <sce:action name="f" effect="notice"><sce:arg expr="_event.data.offset"/></sce:action>
                    </transition>
                </state>
            </scxml>"#,
        );
        let refusal = validate(&model, &fragment_schema(), "t").expect_err("the signatures differ");
        // The record names the call that contradicts; `related` names the
        // call that fixed the signature first, where the same name is.
        // Both stand where the name `f` begins: twenty-four columns of indent
        // and `<sce:action name="` before it.
        assert_eq!(
            (refusal.location.line, refusal.location.col),
            (Some(7), Some(43)),
            "{refusal:?}"
        );
        assert_eq!(
            refusal.related(),
            [RelatedSite {
                role: RelatedRole::ConflictingUse,
                location: SourceLocation {
                    file: "t".to_string(),
                    line: Some(4),
                    col: Some(43),
                },
                actual: Some("f".to_string()),
            }],
        );
    }

    /// A statechart with one state whose `<onentry>` and `<onexit>` hold
    /// `entry` and `exit` (docs/adr/0038).
    fn entry_exit_doc(entry: &str, exit: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="live">
                <state id="live">
                    <onentry>{entry}</onentry>
                    <onexit>{exit}</onexit>
                </state>
            </scxml>"#
        )
    }

    fn release_detail(scxml: &str) -> String {
        match validate(&parse(scxml), &BTreeMap::new(), "t")
            .expect_err("the release is refused")
            .error
        {
            ForgeError::Validation(err) => match *err {
                ValidationError::NativeActionRelease { detail, .. } => detail,
                other => panic!("expected NativeActionRelease, got {other:?}"),
            },
            other => panic!("expected a validation error, got {other:?}"),
        }
    }

    #[test]
    fn a_duty_released_on_the_exit_of_its_own_state_is_accepted() {
        let model = parse(&entry_exit_doc(
            r#"<sce:action name="start_x" effect="duty" released-by="stop_x"/>"#,
            r#"<sce:action name="stop_x" effect="duty"/>"#,
        ));
        assert!(validate(&model, &BTreeMap::new(), "t").is_ok());
    }

    #[test]
    fn a_duty_may_state_no_release_and_last_the_machines_life() {
        let model = parse(&entry_exit_doc(
            r#"<sce:action name="start_x" effect="duty"/>"#,
            "",
        ));
        assert!(validate(&model, &BTreeMap::new(), "t").is_ok());
    }

    #[test]
    fn an_action_that_states_no_effect_is_refused_at_the_element() {
        // The grammar (`schemas/sce-forge-ext.xsd`) declares `effect` required, and
        // a document is held to it before the parser reads an element, so the
        // refusal is the schema's, at the element, naming the attribute.
        let err = SCXMLParser::new()
            .parse_string(&entry_exit_doc(r#"<sce:action name="start_x"/>"#, ""), "t")
            .expect_err("an action must state its effect");
        let text = format!("{err:?}");
        assert!(
            text.contains("SchemaValidation") && text.contains("'effect' is required but missing"),
            "{text}"
        );
    }

    #[test]
    fn an_effect_that_is_neither_duty_nor_notice_is_refused_with_both_as_candidates() {
        let err = SCXMLParser::new()
            .parse_string(
                &entry_exit_doc(r#"<sce:action name="start_x" effect="must"/>"#, ""),
                "t",
            )
            .expect_err("only duty and notice are effects");
        let text = format!("{err:?}");
        assert!(
            text.contains("SchemaValidation")
                && text
                    .contains("The value 'must' is not an element of the set {'duty', 'notice'}"),
            "{text}"
        );
    }

    #[test]
    fn one_name_cannot_be_a_duty_at_one_site_and_a_notice_at_another() {
        let model = parse(&entry_exit_doc(
            r#"<sce:action name="f" effect="duty"/>"#,
            r#"<sce:action name="f" effect="notice"/>"#,
        ));
        let refusal = validate(&model, &BTreeMap::new(), "t").expect_err("the effects differ");
        let text = format!("{:?}", refusal.error);
        assert!(
            text.contains("NativeActionSignatureConflict") && text.contains("effect"),
            "{text}"
        );
    }

    #[test]
    fn a_release_on_a_notice_is_refused() {
        let detail = release_detail(&entry_exit_doc(
            r#"<sce:action name="note_x" effect="notice" released-by="stop_x"/>"#,
            r#"<sce:action name="stop_x" effect="duty"/>"#,
        ));
        assert!(detail.contains("takes nothing"), "{detail}");
    }

    #[test]
    fn a_release_off_an_entry_is_refused() {
        let detail = release_detail(&entry_exit_doc(
            "",
            r#"<sce:action name="stop_x" effect="duty" released-by="stop_x"/>"#,
        ));
        assert!(
            detail.contains("only on an action that is a direct child of an <onentry>"),
            "{detail}"
        );
    }

    #[test]
    fn a_release_that_names_no_action_is_refused() {
        let detail = release_detail(&entry_exit_doc(
            r#"<sce:action name="start_x" effect="duty" released-by="stop_missing"/>"#,
            "",
        ));
        assert!(detail.contains("names no <sce:action>"), "{detail}");
    }

    #[test]
    fn a_release_performed_on_another_states_exit_is_refused() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="a">
                <state id="a">
                    <onentry><sce:action name="start_x" effect="duty" released-by="stop_x"/></onentry>
                    <transition event="go" target="b"/>
                </state>
                <state id="b">
                    <onexit><sce:action name="stop_x" effect="duty"/></onexit>
                </state>
            </scxml>"#;
        let detail = release_detail(scxml);
        assert!(
            detail.contains("not performed on the <onexit> of state 'a'"),
            "{detail}"
        );
    }

    #[test]
    fn a_release_the_host_may_drop_is_refused() {
        let detail = release_detail(&entry_exit_doc(
            r#"<sce:action name="start_x" effect="duty" released-by="stop_x"/>"#,
            r#"<sce:action name="stop_x" effect="notice"/>"#,
        ));
        assert!(detail.contains("may drop"), "{detail}");
    }

    #[test]
    fn host_duties_name_each_duty_site_and_leave_notices_out() {
        let model = parse(&entry_exit_doc(
            r#"<sce:action name="start_x" effect="duty" released-by="stop_x"/>
               <sce:action name="show_x" effect="notice"/>"#,
            r#"<sce:action name="stop_x" effect="duty"/>"#,
        ));
        let records = host_duty_records(&model);
        let seen: Vec<(&str, &str, Option<&str>)> = records
            .iter()
            .map(|r| (r.action.as_str(), r.on, r.released_by.as_deref()))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("start_x", "entry", Some("stop_x")),
                ("stop_x", "exit", None)
            ]
        );
        assert!(document_has_duties(&model));
    }

    #[test]
    fn a_document_of_notices_has_no_duty() {
        let model = parse(&entry_exit_doc(
            r#"<sce:action name="show_x" effect="notice"/>"#,
            "",
        ));
        assert!(!document_has_duties(&model));
        assert!(host_duty_records(&model).is_empty());
    }

    #[test]
    fn the_realization_is_declared_only_where_the_machine_has_a_duty() {
        for lang in crate::forge::codegen_matrix::emitting(ForgeKind::Statechart) {
            let with = build_interface(lang, "MActions", None, &BTreeMap::new(), &[], true, &[]);
            let without =
                build_interface(lang, "MActions", None, &BTreeMap::new(), &[], false, &[]);
            let member = realization_member(lang);
            assert!(with.contains(member.trim_end()), "{lang:?}:\n{with}");
            assert!(!without.contains("ealization"), "{lang:?}:\n{without}");
        }
    }

    /// docs/adr/0172, D4: the recorder answers each input the value a test gave it last,
    /// written through a shared borrow, as a host writes its own row while the machine
    /// holds the host, and says so where a turn reads an input it was given none of.
    #[test]
    fn a_recorder_answers_an_input_a_test_writes_through_a_shared_borrow() {
        let inputs = [HostInput {
            id: "heard_ms".to_string(),
            method: "heard_ms".to_string(),
            ty: "u64".to_string(),
            ty_def: None,
        }];
        let out = rust_recording_host("MActions", &BTreeMap::new(), &[], false, &inputs);
        for needle in [
            "    input_heard_ms: ::core::cell::Cell<Option<u64>>,\n",
            "pub fn set_heard_ms(&self, value: u64) {\n        self.input_heard_ms.set(Some(value));",
            "fn heard_ms(&self) -> u64 {\n        self.input_heard_ms.get().expect(",
            "(set_heard_ms) before a turn that reads it",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
    }

    /// docs/adr/0172, D1a and D4: the C11 table and the C++ interface answer each input by
    /// a member of its own, which changes nothing of the host's; a C11 input's type of its
    /// own is declared before the table that names it.
    #[test]
    fn a_c11_table_and_a_cpp_interface_answer_each_input() {
        let input = |method: &str, ty: &str, ty_def: Option<&str>| HostInput {
            id: "heard_ms".to_string(),
            method: method.to_string(),
            ty: ty.to_string(),
            ty_def: ty_def.map(str::to_string),
        };
        let ranged =
            "typedef struct m_input_heard_ms {\n    uint64_t value;\n} m_input_heard_ms_t;\n";
        let c = build_interface(
            Language::C11,
            "m_actions_t",
            None,
            &BTreeMap::new(),
            &[],
            false,
            &[input("heard_ms", "m_input_heard_ms_t", Some(ranged))],
        );
        let declared = c.find(ranged).expect("the input's type is declared");
        let table = c.find("typedef struct m_actions {").expect("the table");
        assert!(declared < table, "{c}");
        assert!(
            c.contains("    m_input_heard_ms_t (*heard_ms)(void *user_data);\n"),
            "{c}"
        );
        let cpp = build_interface(
            Language::Cpp,
            "MActions",
            None,
            &BTreeMap::new(),
            &[],
            false,
            &[input("heardMs", "uint64_t", None)],
        );
        assert!(
            cpp.contains("    virtual uint64_t heardMs() const = 0;\n"),
            "{cpp}"
        );
    }

    /// docs/adr/0172, D1a and D4: the Go interface and the Python protocol answer each
    /// input by a method of its name, a ranged input in its type of its own, declared
    /// before the interface that names it, and any other in the type it is held in.
    #[test]
    fn a_go_interface_and_a_python_protocol_answer_each_input() {
        let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     version="1.0" datamodel="sce-static" initial="a">
                   <datamodel>
                     <data id="lease_ms" sce:type="uint64" sce:range-min="1000" sce:range-max="3600000" sce:direction="in"/>
                     <data id="heard_ms" sce:type="uint64" sce:direction="in"/>
                   </datamodel>
                   <state id="a"><transition event="go" cond="heard_ms &gt; lease_ms"/></state>
                 </scxml>"#;

        let go = render(&mut parse(document), "M", Language::Go);
        assert!(go.any, "a machine with an input has a host interface");
        let go = go.interface_def;
        let declared = go
            .find("type MInputLeaseMs = ranged.Of[uint64, MInputLeaseMsRange]\n")
            .expect("the ranged input's type is declared");
        let interface = go.find("type MActions interface {").expect("the interface");
        assert!(declared < interface, "{go}");
        for member in ["\tLeaseMs() MInputLeaseMs\n", "\tHeardMs() uint64\n"] {
            assert!(go[interface..].contains(member), "no `{member}` in:\n{go}");
        }

        let python = render(&mut parse(document), "M", Language::Python);
        assert!(python.any, "a machine with an input has a host interface");
        let python = python.interface_def;
        let declared = python
            .find("class MInputLeaseMs(sce_ranged.Ranged):\n")
            .expect("the ranged input's class is declared");
        let protocol = python
            .find("class MActions(Protocol):")
            .expect("the protocol");
        assert!(declared < protocol, "{python}");
        for member in [
            "    def lease_ms(self) -> MInputLeaseMs:\n",
            "    def heard_ms(self) -> int:\n",
        ] {
            assert!(
                python[protocol..].contains(member),
                "no `{member}` in:\n{python}"
            );
        }
    }

    /// docs/adr/0172, D1a and D4: the Kotlin and Swift interfaces answer each input by a
    /// method of its own, a ranged input's type of its own is declared before the
    /// interface that names it, and the recorder answers the value a test gave it last
    /// and says so where a turn reads an input it was given none of.
    #[test]
    fn a_kotlin_and_a_swift_interface_answer_each_input_and_their_recorders_hold_it() {
        let input = |ty: &str, ty_def: Option<&str>| HostInput {
            id: "heard_ms".to_string(),
            method: "heardMs".to_string(),
            ty: ty.to_string(),
            ty_def: ty_def.map(str::to_string),
        };
        let kotlin_ranged = "value class MInputHeardMs private constructor(val value: ULong)\n";
        let kotlin = build_interface(
            Language::Kotlin,
            "MActions",
            None,
            &BTreeMap::new(),
            &[],
            false,
            &[input("MInputHeardMs", Some(kotlin_ranged))],
        );
        let declared = kotlin
            .find(kotlin_ranged)
            .expect("the input's type is declared");
        let interface = kotlin.find("interface MActions").expect("the interface");
        assert!(declared < interface, "{kotlin}");
        for needle in [
            "    fun heardMs(): MInputHeardMs\n",
            "    private var inputHeardMs: MInputHeardMs? = null\n",
            "    fun setHeardMs(value: MInputHeardMs) {\n        inputHeardMs = value\n    }\n",
            "    override fun heardMs(): MInputHeardMs =\n        checkNotNull(inputHeardMs) {",
            "(setHeardMs) before a turn that reads it",
        ] {
            assert!(kotlin.contains(needle), "`{needle}` in:\n{kotlin}");
        }
        let swift_ranged = "public struct MInputHeardMs: Hashable, Sendable {}\n";
        let swift = build_interface(
            Language::Swift,
            "MActions",
            None,
            &BTreeMap::new(),
            &[],
            false,
            &[input("MInputHeardMs", Some(swift_ranged))],
        );
        let declared = swift
            .find(swift_ranged)
            .expect("the input's type is declared");
        let protocol = swift.find("protocol MActions").expect("the protocol");
        assert!(declared < protocol, "{swift}");
        for needle in [
            "    func heardMs() -> MInputHeardMs\n",
            "    private var inputHeardMs: MInputHeardMs?\n",
            "    public func setHeardMs(_ value: MInputHeardMs) {\n        inputHeardMs = value\n    }\n",
            "    public func heardMs() -> MInputHeardMs {\n        guard let value = inputHeardMs else {",
            "(setHeardMs) before a turn that reads it",
        ] {
            assert!(swift.contains(needle), "`{needle}` in:\n{swift}");
        }
    }

    #[test]
    fn a_recorder_of_a_machine_with_a_duty_says_it_simulates() {
        let rust = rust_recording_host("MActions", &BTreeMap::new(), &[], true, &[]);
        assert!(rust.contains("ActionRealization::Simulates"), "{rust}");
        let kotlin = build_interface(
            Language::Kotlin,
            "MActions",
            None,
            &BTreeMap::new(),
            &[],
            true,
            &[],
        );
        assert!(kotlin.contains("ActionRealization.SIMULATES"), "{kotlin}");
        let plain = rust_recording_host("MActions", &BTreeMap::new(), &[], false, &[]);
        assert!(!plain.contains("ealization"), "{plain}");
    }

    #[test]
    fn consistent_signature_across_transitions_accepted() {
        // Same action name `f` with the same field (hence same type) on two
        // transitions is fine — one trait method serves both.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle">
                    <transition event="fragment.received" target="idle">
                        <sce:action name="f" effect="notice"><sce:arg expr="_event.data.offset"/></sce:action>
                    </transition>
                    <transition event="fragment.received" target="idle">
                        <sce:action name="f" effect="notice"><sce:arg expr="_event.data.offset"/></sce:action>
                    </transition>
                </state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn literal_argument_rejected() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><transition event="fragment.received" target="idle">
                    <sce:action name="op" effect="notice"><sce:arg expr="42"/></sce:action>
                </transition></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn args_without_schema_rejected() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><transition event="unschemed" target="idle">
                    <sce:action name="op" effect="notice"><sce:arg expr="_event.data.payload"/></sce:action>
                </transition></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn noarg_action_in_onentry_accepted() {
        // The §scxml-G-7 example itself places a Custom Action Element in
        // <onentry>; a no-argument native action needs no payload, so it is
        // valid there and lowers to a bare host-trait call.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><onentry>
                    <sce:action name="on_idle_entry" effect="notice"/>
                </onentry></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn noarg_action_in_onexit_accepted() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><onexit>
                    <sce:action name="on_idle_exit" effect="notice"/>
                </onexit></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn noarg_action_in_initial_transition_accepted() {
        // Initial executable content also runs with no triggering event in
        // scope, so a no-argument native action is admissible there too — the
        // same rule, with no carve-out for entry/exit alone.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="root">
                <state id="root">
                    <initial><transition target="child"><sce:action name="on_init" effect="notice"/></transition></initial>
                    <state id="child"><transition event="e" target="child"/></state>
                </state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn argbearing_action_in_onentry_rejected() {
        // No triggering event is in scope in <onentry>, so an arg-bearing
        // native action (one that would read `_event.data`) is rejected.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><onentry>
                    <sce:action name="op" effect="notice"><sce:arg expr="_event.data.payload"/></sce:action>
                </onentry></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn argbearing_action_in_onexit_rejected() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><onexit>
                    <sce:action name="op" effect="notice"><sce:arg expr="_event.data.payload"/></sce:action>
                </onexit></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn native_action_nested_in_if_rejected() {
        // Under a data model other than sce-static a native action inside
        // <if>/<foreach> is rejected (docs/adr/0167, D3): on a transition just
        // as it is in entry/exit.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle"><transition event="e" target="idle">
                    <if cond="true"><sce:action name="op" effect="notice"/></if>
                </transition></state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn signature_conflict_across_positions_rejected() {
        // The document-wide signature table spans positions: a no-argument `f`
        // in <onentry> and an arg-bearing `f` on a transition cannot both be
        // served by one trait method.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle">
                    <onentry><sce:action name="f" effect="notice"/></onentry>
                    <transition event="fragment.received" target="idle">
                        <sce:action name="f" effect="notice"><sce:arg expr="_event.data.offset"/></sce:action>
                    </transition>
                </state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_err());
    }

    #[test]
    fn noarg_name_reused_across_positions_accepted() {
        // The same no-argument action name in <onentry>, <onexit>, and on a
        // transition is consistent (all empty signatures) — one trait method.
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
                <state id="idle">
                    <onentry><sce:action name="reset_slot" effect="notice"/></onentry>
                    <onexit><sce:action name="reset_slot" effect="notice"/></onexit>
                    <transition event="reset" target="idle"><sce:action name="reset_slot" effect="notice"/></transition>
                </state>
            </scxml>"#,
        );
        assert!(validate(&model, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn missing_name_rejected_at_parse() {
        let res = SCXMLParser::new().parse_string(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s">
                <state id="s"><transition event="e" target="s"><sce:action effect="notice"/></transition></state>
            </scxml>"#,
            "t",
        );
        assert!(res.is_err(), "<sce:action> without name must fail at parse");
    }

    #[test]
    fn the_kotlin_recording_host_records_every_call_by_value() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(Language::Kotlin, "MActions", None, &sigs, &[], false, &[]);
        assert!(
            out.contains("class RecordingMActions : MActions {"),
            "the recorder implements the interface it is generated from:\n{out}"
        );
        // A byte array compares by reference inside a data class, so a bytes
        // argument is recorded as a list that compares by value.
        assert!(
            out.contains(
                "data class AppendFragment(val payload: List<Byte>, val offset: UInt) : Call"
            ),
            "{out}"
        );
        assert!(
            out.contains("sceRecorded += Call.AppendFragment(payload.toList(), offset)"),
            "{out}"
        );
        assert!(out.contains("data object ResetSlot : Call"), "{out}");
        assert!(out.contains("override fun resetSlot() {"), "{out}");
    }

    /// A parent's host answers the host of each child that declares acts, so the
    /// interface declares one operation per child, returning the child's own
    /// interface, and the recording host asks its test for what to answer.
    #[test]
    fn the_kotlin_interface_of_a_parent_answers_the_host_of_each_child() {
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: "WorkerActions".to_string(),
        }];
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(
            Language::Kotlin,
            "MActions",
            None,
            &sigs,
            &children,
            false,
            &[],
        );
        assert!(
            out.contains("    fun resetSlot()\n    fun actionsForWorker(): WorkerActions\n}"),
            "the acts, then the operation that answers a child's host:\n{out}"
        );
        assert!(
            out.contains(
                "class RecordingMActions(\n    /** Answers the host [WorkerActions] is asked for; \
                 the test keeps what it answers. */\n    \
                 private val actionsForWorkerSource: () -> WorkerActions,\n) : MActions {"
            ),
            "the recorder takes what to answer from its test:\n{out}"
        );
        assert!(
            out.contains(
                "override fun actionsForWorker(): WorkerActions {\n        \
                 sceRecorded += Call.ActionsForWorker\n        return actionsForWorkerSource()\n    }"
            ),
            "the question is recorded, then answered:\n{out}"
        );
        // A parent with no child to answer for is as it was.
        let plain = build_interface(Language::Kotlin, "MActions", None, &sigs, &[], false, &[]);
        assert!(!plain.contains("Source"), "{plain}");
    }

    /// The Python interface answers a child's host as the Kotlin one does, after
    /// the acts, and names the child's interface as text: the child's module
    /// declares it, and the machine imports that module where it starts the child.
    #[test]
    fn the_python_interface_of_a_parent_answers_the_host_of_each_child() {
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: "WorkerActions".to_string(),
        }];
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(
            Language::Python,
            "MActions",
            None,
            &sigs,
            &children,
            false,
            &[],
        );
        let act = out.find("def reset_slot(self) -> None:").expect(&out);
        let factory = out
            .find("def actions_for_worker(self) -> \"WorkerActions\":")
            .expect(&out);
        assert!(
            act < factory,
            "the acts, then the operation that answers a child's host:\n{out}"
        );
        let plain = build_interface(Language::Python, "MActions", None, &sigs, &[], false, &[]);
        assert!(!plain.contains("actions_for"), "{plain}");
    }

    /// The C++ interface answers a child's host as a reference to the interface
    /// the child's own namespace declares, qualified by the suite prefix where
    /// there is one: a parent in another namespace cannot reach it by its bare
    /// name.
    #[test]
    fn the_cpp_interface_of_a_parent_answers_the_host_of_each_child() {
        assert_eq!(
            child_interface_type(Language::Cpp, "worker", ""),
            "::SCE::Generated::worker::WorkerActions"
        );
        assert_eq!(
            child_interface_type(Language::Cpp, "worker", "suite::"),
            "::SCE::Generated::suite::worker::WorkerActions"
        );
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: child_interface_type(Language::Cpp, "worker", ""),
        }];
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(
            Language::Cpp,
            "MActions",
            None,
            &sigs,
            &children,
            false,
            &[],
        );
        let act = out.find("virtual void resetSlot() = 0;").expect(&out);
        let factory = out
            .find("virtual ::SCE::Generated::worker::WorkerActions& actionsForWorker() = 0;")
            .expect(&out);
        assert!(
            act < factory,
            "the acts, then the operation that answers a child's host:\n{out}"
        );
        let plain = build_interface(Language::Cpp, "MActions", None, &sigs, &[], false, &[]);
        assert!(!plain.contains("actionsFor"), "{plain}");
    }

    /// The C11 table answers the child's host as a pointer to the child's own
    /// table, after the acts, and the operation is among the members `_init`
    /// refuses a table for lacking — it is one of [`NativeActions::operation_names`].
    #[test]
    fn the_c11_table_of_a_parent_answers_the_host_of_each_child() {
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: child_interface_type(Language::C11, "worker", ""),
        }];
        assert_eq!(children[0].child_interface, "worker_actions_t");
        // Under a suite prefix the child's table is nested as its other
        // symbols are (`--c-symbol-prefix`).
        assert_eq!(
            child_interface_type(Language::C11, "worker", "suite_"),
            "suite_worker_actions_t"
        );
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(
            Language::C11,
            "m_actions_t",
            None,
            &sigs,
            &children,
            false,
            &[],
        );
        let act = out
            .find("void (*reset_slot)(void *sce_user_data);")
            .expect(&out);
        let factory = out
            .find("const worker_actions_t *(*actions_for_worker)(void *user_data);")
            .expect(&out);
        assert!(
            act < factory,
            "the acts, then the operation that answers a child's host:\n{out}"
        );
        let plain = build_interface(Language::C11, "m_actions_t", None, &sigs, &[], false, &[]);
        assert!(!plain.contains("actions_for"), "{plain}");
    }

    /// A document in which an act and a child's host would be one method is
    /// refused where the second is written, and so is one in which two
    /// children's hosts would be.
    #[test]
    fn an_act_named_for_the_host_of_a_child_is_refused() {
        let child = |id: &str| {
            format!(
                r#"<invoke type="scxml" id="{id}"><content>
                     <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                            version="1.0" initial="b" datamodel="sce-static">
                       <state id="b"><onentry><sce:action name="hello" effect="notice"/></onentry></state>
                     </scxml>
                   </content></invoke>"#
            )
        };
        let document = |body: String| {
            parse(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                          version="1.0" initial="s" datamodel="sce-static">
                     <state id="s">{body}</state>
                   </scxml>"#
            ))
        };
        let clash = document(format!(
            r#"{} <onentry><sce:action name="actions_for_worker" effect="notice"/></onentry>"#,
            child("worker")
        ));
        let refusal =
            validate(&clash, &fragment_schema(), "t").expect_err("one method, two meanings");
        assert!(
            format!("{refusal:?}").contains("actions_for_worker")
                && format!("{refusal:?}").contains("host operation that answers the host"),
            "{refusal:?}"
        );
        // Spelled as another language spells it, it is the same method.
        let camel = document(format!(
            r#"{} <onentry><sce:action name="actionsForWorker" effect="notice"/></onentry>"#,
            child("worker")
        ));
        let refusal =
            validate(&camel, &fragment_schema(), "t").expect_err("one method, spelled two ways");
        assert!(
            format!("{refusal:?}").contains("actionsForWorker"),
            "{refusal:?}"
        );
        // Spelled as Go, Kotlin and C++ spell it (`ActionsForA1`,
        // `actionsForA1`), the act is the operation of the child `a1`, though
        // their snake spellings (`actions_for_a_1`, `actions_for_a1`) differ.
        let pascal = document(format!(
            r#"{} <onentry><sce:action name="actions_for_a_1" effect="notice"/></onentry>"#,
            child("a1")
        ));
        let refusal = validate(&pascal, &fragment_schema(), "t")
            .expect_err("one method in the backends that spell it so");
        assert!(
            format!("{refusal:?}").contains("actions_for_a_1"),
            "{refusal:?}"
        );
        // Two children whose ids differ only where a case filter would join
        // them have operations of their own: each is built from its invoke's
        // identifier, and `aB`'s is escaped.
        let twins = document(format!("{}{}", child("a_b"), child("aB")));
        assert!(validate(&twins, &fragment_schema(), "t").is_ok());
        let apart = document(format!("{}{}", child("one"), child("two")));
        assert!(validate(&apart, &fragment_schema(), "t").is_ok());
    }

    #[test]
    fn the_rust_recording_host_records_every_call_by_value() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = rust_recording_host("MActions", &sigs, &[], false, &[]);
        assert!(
            out.contains("impl MActions for RecordingMActions {"),
            "the recorder implements the trait it is generated from:\n{out}"
        );
        assert!(
            out.contains("#[derive(Debug, Default)]\npub struct RecordingMActions {"),
            "a parent with no child to answer for is as it was:\n{out}"
        );
        // A borrowed argument is recorded as its owned copy, so a recorded
        // call outlives the dispatch and compares by value.
        assert!(
            out.contains("AppendFragment { payload: Vec<u8>, offset: u32 },"),
            "{out}"
        );
        assert!(
            out.contains(
                "self.calls.push(MActionsCall::AppendFragment { payload: payload.to_vec(), offset });"
            ),
            "{out}"
        );
        assert!(out.contains("    ResetSlot,\n"), "{out}");
        assert!(out.contains("fn reset_slot(&mut self) {"), "{out}");
    }

    /// docs/adr/0156, D17: the recording host tells a run trace's port each
    /// call it recorded and has not told yet, oldest first, an act by its name
    /// with its arguments in the saved form (a byte string as its Latin-1
    /// text, a byte string that may be absent the same when present) or none
    /// for an act of no argument, and the question of a child's host not at
    /// all; the trait every host implements declares the telling with types of
    /// `core`, so a host that keeps no record tells nothing. Turns red if a
    /// call is told twice or never, an argument is written in another form, a
    /// child's host is told as an act, or a recorder of no act claims one.
    #[test]
    fn the_rust_recording_host_tells_each_call_once_in_the_saved_form() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "keep".to_string(),
            vec![HostParam::of(
                "blob",
                EntryType::Optional {
                    elem: SceType::Bytes,
                },
            )],
        );
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: child_interface_type(Language::Rust, "worker", ""),
        }];
        let out = rust_recording_host("MActions", &sigs, &children, false, &[]);
        for needle in [
            "fn told_calls(&mut self, sce_tell: &mut dyn FnMut(&'static str, Option<&str>)) {\n        \
             for call in self.calls.iter().skip(self.told) {",
            "MActionsCall::AppendFragment { payload, offset } => {",
            "(\"payload\".to_string(), ::sce_rust_runtime::saved_state::bytes_to_saved(payload)),",
            "(\"offset\".to_string(), ::sce_rust_runtime::saved_state::SavedValue::to_saved(offset)),",
            "sce_tell(\"append_fragment\", Some(&sce_arguments));",
            "(\"blob\".to_string(), ::sce_rust_runtime::saved_state::optional_to_saved(blob.as_deref(), \
             ::sce_rust_runtime::saved_state::bytes_to_saved)),",
            "MActionsCall::ResetSlot => sce_tell(\"reset_slot\", None),",
            "MActionsCall::ActionsForWorker => {}",
            "self.told = self.calls.len();",
            "self.calls.clear();\n        self.told = 0;",
            "calls: Vec::new(),\n            told: 0,",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        let interface = build_interface(Language::Rust, "MActions", None, &sigs, &[], false, &[]);
        assert!(
            interface.contains(
                "fn told_calls(&mut self, _tell: &mut dyn FnMut(&'static str, Option<&str>)) {}"
            ),
            "{interface}"
        );
        let idle = rust_recording_host("MActions", &BTreeMap::new(), &children, false, &[]);
        assert!(!idle.contains("fn told_calls"), "{idle}");
    }

    /// A C11 act takes the table's `user_data` back first, in the parameter list
    /// the document's arguments are declared in, so the generator names that
    /// parameter, and the machine its traced thunk reads it as, in its own space
    /// (`C11_USER_DATA`, `C11_THUNK_MACHINE`): an argument the document names
    /// `user_data`, or `sm`, is one more parameter of the act, in the table and
    /// in the thunk, and no list declares a name twice. Turns red if the act's
    /// first parameter, or the thunk's, is named `user_data` again, or the thunk
    /// reads the machine as `sm`.
    #[test]
    fn a_c11_act_takes_an_argument_named_as_the_user_data_its_table_hands_back() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "forward".to_string(),
            vec![
                HostParam::of("sm", EntryType::Scalar(SceType::Uint16)),
                HostParam::of("user_data", EntryType::Scalar(SceType::Bytes)),
            ],
        );
        let declared_once = |list: &str| {
            let names: Vec<&str> = list
                .split(", ")
                .map(|param| param.rsplit([' ', '*']).next().expect("a named parameter"))
                .collect();
            let distinct: BTreeSet<&str> = names.iter().copied().collect();
            assert_eq!(distinct.len(), names.len(), "each name once in ({list})");
        };
        let interface = build_interface(Language::C11, "m_actions_t", None, &sigs, &[], false, &[]);
        let member =
            "    void (*forward)(void *sce_user_data, uint16_t sm, const uint8_t *user_data, \
                      size_t user_data_len);\n";
        assert!(interface.contains(member), "{interface}");
        declared_once(&member["    void (*forward)(".len()..member.len() - ");\n".len()]);
        let traced = c11_trace_calls("m", &sigs, &[], &[]);
        let thunk =
            "SCE_SM_FN static void trace_port_act_forward(void *sce_user_data, uint16_t sm, \
                     const uint8_t *user_data, size_t user_data_len) {\n    \
                     m_t *sce_sm = (m_t *)sce_user_data;\n";
        assert!(traced.contains(thunk), "{traced}");
        declared_once(
            &thunk["SCE_SM_FN static void trace_port_act_forward(".len()
                ..thunk
                    .find(") {")
                    .expect("the thunk's parameter list closes")],
        );
        for needle in [
            "sce_trace_argument_uint(&sce_sm->trace, \"sm\", (uint64_t)sm);",
            "sce_trace_argument_bytes(&sce_sm->trace, \"user_data\", user_data, user_data_len);",
            "sce_sm->trace_host.forward(sce_sm->trace_host.user_data, sm, user_data, user_data_len);",
        ] {
            assert!(traced.contains(needle), "`{needle}` in:\n{traced}");
        }
    }

    /// The names the generator gives in the body of a traced host and of a
    /// recorder, beside an act's parameters, are in its own space, so an act may
    /// take a parameter named as each name those bodies used to give: the Go
    /// receiver `a`, the `arguments` a traced Go, Kotlin and C++ host builds, the
    /// Rust recorder's `tell`, the Kotlin recorder's `recorded` and the Swift
    /// recorder's `calls`. Each body reads the parameter as the argument and its
    /// own name as its own. Turns red if one of them is given its old name back.
    #[test]
    fn a_traced_host_and_a_recorder_hold_their_own_names_apart_from_an_acts_parameters() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "forward".to_string(),
            vec![
                HostParam::of("a", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("arguments", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("tell", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("recorded", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("calls", EntryType::Scalar(SceType::Uint32)),
            ],
        );
        let go = go_trace_calls("M", "MActions", &sigs, &[], false, &[]);
        for needle in [
            "func (sceTraced *tracedMActions) Forward(a uint32, arguments uint32, tell uint32, \
             recorded uint32, calls uint32) {\n\tsceArguments := sce.NewJSONObject()\n",
            "\tsceArguments.Set(\"a\", sce.SavedWriteUint32(a))\n",
            "\tsceArguments.Set(\"arguments\", sce.SavedWriteUint32(arguments))\n",
            "\tsceTraced.tell(\"forward\", sce.WriteJSON(sceArguments))\n\
             \tsceTraced.host.Forward(a, arguments, tell, recorded, calls)\n}",
        ] {
            assert!(go.contains(needle), "`{needle}` in:\n{go}");
        }
        let kotlin = kotlin_trace_calls("MActions", &sigs, &[], false, &[]);
        for needle in [
            "        val sceArguments = LinkedHashMap<String, Any?>()\n",
            "        sceArguments[\"arguments\"] = SavedValues.of(arguments)\n",
            "        sceTell(\"forward\", Json.write(sceArguments))\n",
        ] {
            assert!(kotlin.contains(needle), "`{needle}` in:\n{kotlin}");
        }
        let cpp = cpp_trace_calls("MActions", &sigs, &[], false, &[], "");
        for needle in [
            "        ::SCE::Saved::JsonObject sceArguments;\n",
            "        sceArguments.set(\"arguments\", ::SCE::Saved::savedWriteUint32(arguments));\n",
            "::SCE::Saved::writeJson(::SCE::Saved::JsonValue(std::move(sceArguments))));\n",
        ] {
            assert!(cpp.contains(needle), "`{needle}` in:\n{cpp}");
        }
        let rust = rust_recording_host("MActions", &sigs, &[], false, &[]);
        for needle in [
            "fn told_calls(&mut self, sce_tell: &mut dyn FnMut(&'static str, Option<&str>)) {",
            "MActionsCall::Forward { a, arguments, tell, recorded, calls } => {",
            "(\"tell\".to_string(), ::sce_rust_runtime::saved_state::SavedValue::to_saved(tell)),",
            "sce_tell(\"forward\", Some(&sce_arguments));",
        ] {
            assert!(rust.contains(needle), "`{needle}` in:\n{rust}");
        }
        let kotlin = kotlin_recording_host("MActions", &sigs, &[], false, &[]);
        assert!(
            kotlin.contains(
                "        sceRecorded += Call.Forward(a, arguments, tell, recorded, calls)\n"
            ),
            "{kotlin}"
        );
        let swift = swift_recording_host("MActions", &sigs, &[], false, &[]);
        assert!(
            swift.contains(
                "        self.calls.append(.forward(a, arguments, tell, recorded, calls))\n"
            ),
            "{swift}"
        );
    }

    /// A document's argument is refused where the generator could not hold it
    /// apart (`host_parameter_taken`): a name in the generator's own space, in
    /// any backend's spelling, and a name of the runtime a lane's body reads
    /// unqualified, in that lane's spelling; every other name, the ones the
    /// generator once gave beside the parameters among them, is taken. Turns red
    /// if the space or a lane's runtime names are dropped, or if a name outside
    /// them is refused.
    #[test]
    fn a_host_parameter_is_refused_only_where_the_generator_cannot_hold_it_apart() {
        for (name, language, spelled) in [
            ("sce", Language::Rust, "sce"),
            ("sce_host", Language::Rust, "sce_host"),
            ("_sce_tell", Language::Rust, "_sce_tell"),
            ("sceArguments", Language::Rust, "sce_arguments"),
            ("optional", Language::Go, "optional"),
            ("Json", Language::Kotlin, "Json"),
            ("LinkedHashMap", Language::Kotlin, "LinkedHashMap"),
            ("SavedValues", Language::Kotlin, "SavedValues"),
            ("Call", Language::Kotlin, "Call"),
            ("writeJSON", Language::Swift, "writeJSON"),
        ] {
            assert_eq!(
                host_parameter_taken(name),
                Some((language, spelled.to_string())),
                "a parameter `{name}`"
            );
        }
        for name in [
            "user_data",
            "sm",
            "a",
            "arguments",
            "tell",
            "recorded",
            "calls",
            "host",
            "scene",
            "sceptre",
            "json",
            "call",
            "saved_values",
        ] {
            assert_eq!(host_parameter_taken(name), None, "a parameter `{name}`");
        }
    }

    /// docs/adr/0156, D17: a C11 machine with its trace port on calls, in place
    /// of each operation of its host's table, a function that tells the open
    /// step an act by its name with each argument in the saved form (a byte
    /// string with its length, an argument that may be absent as null where it
    /// is) and hands the call on to the host's own table, and hands a child's
    /// host and an input on untold. Turns red if an act is not told, an
    /// argument is told in another form, the call is not handed on with the
    /// host's own `user_data`, a question that is no act is told, or a machine
    /// of no act gets a table in place of its host's.
    #[test]
    fn the_c11_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: child_interface_type(Language::C11, "worker", ""),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "level".to_string(),
            ty: "uint8_t".to_string(),
            ty_def: None,
        }];
        let out = c11_trace_calls("m", &sigs, &children, &inputs);
        for needle in [
            "SCE_SM_FN static void trace_port_act_append_fragment(void *sce_user_data, const uint8_t *payload, \
             size_t payload_len, uint32_t offset, int64_t total) {\n    m_t *sce_sm = (m_t *)sce_user_data;",
            "sce_trace_called(&sce_sm->trace, \"append_fragment\", true);",
            "sce_trace_argument_bytes(&sce_sm->trace, \"payload\", payload, payload_len);",
            "sce_trace_argument_uint(&sce_sm->trace, \"offset\", (uint64_t)offset);",
            "sce_trace_argument_int64(&sce_sm->trace, \"total\", total);",
            "sce_sm->trace_host.append_fragment(sce_sm->trace_host.user_data, payload, payload_len, offset, total);",
            "sce_trace_called(&sce_sm->trace, \"reset_slot\", false);\n    \
             sce_sm->trace_host.reset_slot(sce_sm->trace_host.user_data);",
            "if (day.present) { sce_trace_argument_int(&sce_sm->trace, \"day\", (int64_t)day.value); } \
             else { sce_trace_argument_null(&sce_sm->trace, \"day\"); }",
            "return sce_sm->trace_host.actions_for_worker(sce_sm->trace_host.user_data);",
            "SCE_SM_FN static uint8_t trace_port_input_level(void *sce_user_data) {",
            "return sce_sm->trace_host.level(sce_sm->trace_host.user_data);",
            "sm->trace_host = sm->actions;\n",
            "    sm->actions.append_fragment = trace_port_act_append_fragment;\n",
            "    sm->actions.actions_for_worker = trace_port_child_actions_for_worker;\n",
            "    sm->actions.level = trace_port_input_level;\n",
            "    sm->actions.user_data = sm;\n}",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            !out.contains("sce_trace_called(&sce_sm->trace, \"actions_for_worker")
                && !out.contains("sce_trace_called(&sce_sm->trace, \"level"),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            c11_trace_calls("m", &BTreeMap::new(), &children, &inputs),
            "",
            "a machine of no act calls its host's own table"
        );
    }

    /// docs/adr/0156, D17: a Go machine with its trace port on calls, in place
    /// of its host, a host that tells the open step each act by its name with
    /// the JSON object of its arguments in the saved form (a byte string as its
    /// Latin-1 text, a 64-bit integer as its digits, an argument that may be
    /// absent through the optional value's own writer, an act of no argument
    /// with none) and hands the call on to the host, and hands the realization,
    /// a child's host and an input on untold; the policy puts it in place of
    /// the host and takes the host back. Turns red if an act is not told or not
    /// handed on, an argument is written in another form, a question that is no
    /// act is told, the host is wrapped twice or kept wrapped once the port is
    /// cleared, or a machine of no act is given a host in place of its own.
    #[test]
    fn the_go_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let worker = child_interface_type(Language::Go, "worker", "");
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: worker.clone(),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "Level".to_string(),
            ty: "uint8".to_string(),
            ty_def: None,
        }];
        let out = go_trace_calls("M", "MActions", &sigs, &children, true, &inputs);
        for needle in [
            "type tracedMActions struct {\n\thost MActions\n\ttell func(name, arguments string)\n}",
            "func (sceTraced *tracedMActions) Realization() sce.ActionRealization {\n\treturn sceTraced.host.Realization()\n}",
            "func (sceTraced *tracedMActions) AppendFragment(payload []byte, offset uint32, total int64) {\n\
             \tsceArguments := sce.NewJSONObject()\n\
             \tsceArguments.Set(\"payload\", sce.SavedWriteBytes(payload))\n\
             \tsceArguments.Set(\"offset\", sce.SavedWriteUint32(offset))\n\
             \tsceArguments.Set(\"total\", sce.SavedWriteInt64(total))\n\
             \tsceTraced.tell(\"append_fragment\", sce.WriteJSON(sceArguments))\n\
             \tsceTraced.host.AppendFragment(payload, offset, total)\n}",
            "func (sceTraced *tracedMActions) ResetSlot() {\n\tsceTraced.tell(\"reset_slot\", \"\")\n\tsceTraced.host.ResetSlot()\n}",
            "\tsceArguments.Set(\"day\", optional.Wire(day, sce.SavedWriteInt32))\n",
            "func (sceTraced *tracedMActions) Level() uint8 {\n\treturn sceTraced.host.Level()\n}",
            "func (p *MPolicy) TellTraceCalls(tell func(name, arguments string)) {\n\
             \ttraced, wrapped := p.actions.(*tracedMActions)\n",
            "\tcase tell == nil && wrapped:\n\t\tp.actions = traced.host\n",
            "\tcase wrapped:\n\t\ttraced.tell = tell\n",
            "\tdefault:\n\t\tp.actions = &tracedMActions{host: p.actions, tell: tell}\n",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            out.contains(&format!(
                "func (sceTraced *tracedMActions) ActionsForWorker() {worker} {{\n\treturn sceTraced.host.ActionsForWorker()\n}}"
            )),
            "{out}"
        );
        assert!(
            !out.contains("sceTraced.tell(\"actions_for_worker")
                && !out.contains("sceTraced.tell(\"level"),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            go_trace_calls("M", "MActions", &BTreeMap::new(), &children, true, &inputs),
            "",
            "a machine of no act calls its host as it is"
        );
    }

    /// The Python host a machine whose trace port is on calls tells each act, by
    /// its name with its arguments in the saved form (an act of none with
    /// `None`), and hands it on to the host, and hands the realization, a child's
    /// host and an input on untold; `_sce_tell_trace_calls` wraps the host once,
    /// gives a cleared port the host back, and re-tells a wrapped one.
    #[test]
    fn the_python_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let worker = child_interface_type(Language::Python, "worker", "");
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: worker.clone(),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "level".to_string(),
            ty: "int".to_string(),
            ty_def: None,
        }];
        let out = python_trace_calls("MActions", &sigs, &children, true, &inputs);
        for needle in [
            "import sce_runtime.saved_values as _sce_traced_saved\n",
            "from sce_runtime.saved_json import write_json as _sce_traced_json\n",
            "class _TracedMActions:\n",
            "    def __init__(self, host: MActions, tell) -> None:\n        \
             self._sce_host = host\n        self._sce_tell = tell\n",
            "    @property\n    def realization(self) -> \"ActionRealization\":\n        \
             return self._sce_host.realization\n",
            "    def append_fragment(self, payload: ",
            "        self._sce_tell(\"append_fragment\", _sce_traced_json(\n            {\n                \
             \"payload\": _sce_traced_saved.saved_write_bytes(payload),\n                \
             \"offset\": _sce_traced_saved.saved_write_uint32(offset),\n                \
             \"total\": _sce_traced_saved.saved_write_int64(total),\n            \
             }\n        ))\n        self._sce_host.append_fragment(payload, offset, total)\n",
            "    def reset_slot(self) -> None:\n        self._sce_tell(\"reset_slot\", None)\n        \
             self._sce_host.reset_slot()\n",
            "\"day\": _sce_traced_saved.saved_write_optional(day, \
             _sce_traced_saved.saved_write_int32),\n",
            "    def level(self) -> int:\n        return self._sce_host.level()\n",
            "def _sce_tell_trace_calls(actions, tell):\n",
            "    if isinstance(actions, _TracedMActions):\n        \
             if tell is None:\n            return actions._sce_host\n        \
             actions._sce_tell = tell\n        return actions\n",
            "    if tell is None:\n        return actions\n    \
             return _TracedMActions(actions, tell)\n",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            out.contains(&format!(
                "    def actions_for_worker(self) -> \"{worker}\":\n        \
                 return self._sce_host.actions_for_worker()\n"
            )),
            "{out}"
        );
        assert!(
            !out.contains("self._sce_tell(\"actions_for_worker")
                && !out.contains("self._sce_tell(\"level"),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            python_trace_calls("MActions", &BTreeMap::new(), &children, true, &inputs),
            "",
            "a machine of no act calls its host as it is"
        );
    }

    /// The Kotlin host a machine whose trace port is on calls tells each act, by
    /// its name with its arguments in the saved form (an act of none with
    /// `null`), and hands it on to the host, and hands the realization, a child's
    /// host and an input on untold; its companion's `told` wraps the host the
    /// machine was built with, and gives a cleared port that host back.
    #[test]
    fn the_kotlin_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let worker = child_interface_type(Language::Kotlin, "worker", "");
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: worker.clone(),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "level".to_string(),
            ty: "UByte".to_string(),
            ty_def: None,
        }];
        let out = kotlin_trace_calls("MActions", &sigs, &children, true, &inputs);
        for needle in [
            "private class TracedMActions(\n    val sceHost: MActions,\n    \
             private val sceTell: (String, String?) -> Unit,\n) : MActions {\n",
            "    override val realization: ActionRealization\n        get() = sceHost.realization\n",
            "    override fun appendFragment(payload: ",
            "        val sceArguments = LinkedHashMap<String, Any?>()\n        \
             sceArguments[\"payload\"] = SavedValues.of(payload)\n        \
             sceArguments[\"offset\"] = SavedValues.of(offset)\n        \
             sceArguments[\"total\"] = SavedValues.of(total)\n        \
             sceTell(\"append_fragment\", Json.write(sceArguments))\n        \
             sceHost.appendFragment(payload, offset, total)\n    }\n",
            "    override fun resetSlot() {\n        sceTell(\"reset_slot\", null)\n        \
             sceHost.resetSlot()\n    }\n",
            "        sceArguments[\"day\"] = SavedValues.optional(day) { SavedValues.of(it) }\n",
            "    override fun level(): UByte = sceHost.level()\n",
            "        fun told(actions: MActions, tell: ((String, String?) -> Unit)?): MActions {\n            \
             val host = if (actions is TracedMActions) actions.sceHost else actions\n            \
             return if (tell == null) host else TracedMActions(host, tell)\n        }\n",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            out.contains(&format!(
                "    override fun actionsForWorker(): {worker} = sceHost.actionsForWorker()\n"
            )),
            "{out}"
        );
        assert!(
            !out.contains("sceTell(\"actions_for_worker") && !out.contains("sceTell(\"level"),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            kotlin_trace_calls("MActions", &BTreeMap::new(), &children, true, &inputs),
            "",
            "a machine of no act calls its host as it is"
        );
    }

    /// The Swift host a machine whose trace port is on calls tells each act, by
    /// its name with its arguments in the saved form (an act of none with `nil`),
    /// and hands it on to the host, and hands the realization, a child's host and
    /// an input on untold; its `told` wraps the host the machine was built with,
    /// and gives a cleared port that host back.
    #[test]
    fn the_swift_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let worker = child_interface_type(Language::Swift, "worker", "");
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: worker.clone(),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "level".to_string(),
            ty: "UInt8".to_string(),
            ty_def: None,
        }];
        let out = swift_trace_calls("MActions", &sigs, &children, true, &inputs);
        for needle in [
            "private final class TracedMActions: MActions {\n    let sceHost: any MActions\n    \
             private let sceTell: (String, String?) -> Void\n",
            "    var realization: ActionRealization {\n        sceHost.realization\n    }\n",
            "    func appendFragment(_ payload: ",
            "        sceTell(\n            \"append_fragment\",\n            writeJSON(.object([\n                \
             (key: \"payload\", value: SavedValues.of(payload)),\n                \
             (key: \"offset\", value: SavedValues.of(offset)),\n                \
             (key: \"total\", value: SavedValues.of(total)),\n            \
             ]))\n        )\n        sceHost.appendFragment(payload, offset, total)\n    }\n",
            "    func resetSlot() {\n        sceTell(\"reset_slot\", nil)\n        \
             sceHost.resetSlot()\n    }\n",
            "(key: \"day\", value: SavedValues.optional(day) { SavedValues.of($0) }),\n",
            "    func level() -> UInt8 {\n        sceHost.level()\n    }\n",
            "        let host = (actions as? TracedMActions)?.sceHost ?? actions\n        \
             guard let tell else {\n            return host\n        }\n        \
             return TracedMActions(host, tell)\n",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            out.contains(&format!(
                "    func actionsForWorker() -> any {worker} {{\n        \
                 sceHost.actionsForWorker()\n    }}\n"
            )),
            "{out}"
        );
        assert!(
            !out.contains("\"actions_for_worker\"") && !out.contains("\"level\""),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            swift_trace_calls("MActions", &BTreeMap::new(), &children, true, &inputs),
            "",
            "a machine of no act calls its host as it is"
        );
    }

    /// The C++ host a machine whose trace port is on calls tells each act, by
    /// its name with its arguments in the saved form (an act of none with no
    /// object), and hands it on to the host, and hands the realization, a
    /// child's host and an input on untold; its `told` wraps the host the
    /// machine was built with, kept in the policy's slot, and gives a cleared
    /// port that host back.
    #[test]
    fn the_cpp_trace_port_tells_each_act_and_hands_it_on() {
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "append_fragment".to_string(),
            vec![
                HostParam::of("payload", EntryType::Scalar(SceType::Bytes)),
                HostParam::of("offset", EntryType::Scalar(SceType::Uint32)),
                HostParam::of("total", EntryType::Scalar(SceType::Int64)),
            ],
        );
        sigs.insert("reset_slot".to_string(), Vec::new());
        sigs.insert(
            "show_due".to_string(),
            vec![HostParam::of(
                "day",
                EntryType::Optional {
                    elem: SceType::Int32,
                },
            )],
        );
        let worker = child_interface_type(Language::Cpp, "worker", "");
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: worker.clone(),
        }];
        let inputs = [HostInput {
            id: "level".to_string(),
            method: "level".to_string(),
            ty: "uint8_t".to_string(),
            ty_def: None,
        }];
        let out = cpp_trace_calls("MActions", &sigs, &children, true, &inputs, "");
        for needle in [
            "struct TracedMActions final : MActions {\n    \
             TracedMActions(MActions &host, ::SCE::Core::TraceCallTeller tell) : host_(host), \
             tell_(std::move(tell)) {}\n",
            "    SCE::ActionRealization realization() const override {\n        \
             return host_.realization();\n    }\n",
            "    void appendFragment(",
            ") override {\n        ::SCE::Saved::JsonObject sceArguments;\n        \
             sceArguments.set(\"payload\", ::SCE::Saved::savedWriteBytes(payload));\n        \
             sceArguments.set(\"offset\", ::SCE::Saved::savedWriteUint32(offset));\n        \
             sceArguments.set(\"total\", ::SCE::Saved::savedWriteInt64(total));\n        \
             tell_(\"append_fragment\", \
             ::SCE::Saved::writeJson(::SCE::Saved::JsonValue(std::move(sceArguments))));\n        \
             host_.appendFragment(payload, offset, total);\n    }\n",
            "    void resetSlot() override {\n        tell_(\"reset_slot\", std::nullopt);\n        \
             host_.resetSlot();\n    }\n",
            "        sceArguments.set(\"day\", \
             ::SCE::Saved::savedWriteOptional(day, ::SCE::Saved::savedWriteInt32));\n",
            "    uint8_t level() const override {\n        return host_.level();\n    }\n",
            "        MActions *host = slot && actions == slot.get() ? &slot->host_ : actions;\n        \
             if (!tell) {\n            slot.reset();\n            return host;\n        }\n        \
             slot = std::make_shared<TracedMActions>(*host, std::move(tell));\n        \
             return slot.get();\n",
        ] {
            assert!(out.contains(needle), "`{needle}` in:\n{out}");
        }
        assert!(
            out.contains(&format!(
                "    {worker}& actionsForWorker() override {{\n        \
                 return host_.actionsForWorker();\n    }}\n"
            )),
            "{out}"
        );
        assert!(
            !out.contains("tell_(\"actions_for_worker") && !out.contains("tell_(\"level"),
            "a question that is no act is not told:\n{out}"
        );
        assert_eq!(
            cpp_trace_calls("MActions", &BTreeMap::new(), &children, true, &inputs, ""),
            "",
            "a machine of no act calls its host as it is"
        );
    }

    /// The Rust trait of a parent declares, for each child, an associated type
    /// bounded by the child's own trait and an operation that answers one, and
    /// its recording host is generic over what each answers: it takes the function
    /// that answers, records the question beside the acts, and derives neither
    /// `Default` nor `Debug`, which a function cannot give.
    #[test]
    fn the_rust_trait_of_a_parent_answers_the_host_of_each_child() {
        let children = [ChildHost {
            operation: "actions_for_worker".to_string(),
            child_interface: child_interface_type(Language::Rust, "worker", ""),
        }];
        assert_eq!(
            children[0].child_interface,
            "super::worker_sm::WorkerActions"
        );
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert("reset_slot".to_string(), Vec::new());
        let out = build_interface(
            Language::Rust,
            "MActions",
            None,
            &sigs,
            &children,
            false,
            &[],
        );
        assert!(
            out.contains(
                "pub trait MActions {\n    type ActionsForWorker: super::worker_sm::WorkerActions + 'static;\n"
            ),
            "the associated type leads the trait:\n{out}"
        );
        let act = out.find("fn reset_slot(&mut self);").expect(&out);
        let factory = out
            .find("fn actions_for_worker(&mut self) -> Self::ActionsForWorker;")
            .expect(&out);
        assert!(
            act < factory,
            "the acts, then the operation that answers a child's host:\n{out}"
        );

        let recording = rust_recording_host("MActions", &sigs, &children, false, &[]);
        assert!(
            recording.contains(
                "pub struct RecordingMActions<ActionsForWorkerHost: super::worker_sm::WorkerActions + 'static> {"
            ),
            "{recording}"
        );
        assert!(!recording.contains("derive(Debug, Default)"), "{recording}");
        assert!(
            recording.contains(
                "pub fn new(actions_for_worker: impl FnMut() -> ActionsForWorkerHost + 'static) -> Self {"
            ),
            "{recording}"
        );
        assert!(
            recording.contains(
                "fn actions_for_worker(&mut self) -> ActionsForWorkerHost {\n        self.calls.push(MActionsCall::ActionsForWorker);\n        (self.actions_for_worker)()\n    }"
            ),
            "the question is recorded, then answered:\n{recording}"
        );
        let plain = build_interface(Language::Rust, "MActions", None, &sigs, &[], false, &[]);
        assert!(!plain.contains("type "), "{plain}");
    }

    /// docs/adr/0170, the amendment of order step 6, item 9: the host of a Rust
    /// machine that imports a seam extends the trait of the seams' checked
    /// callers, so a value of the one answers the other. Red if the bound is not
    /// written.
    #[test]
    fn a_rust_host_extends_the_seams_its_machine_imports() {
        let out = build_interface(
            Language::Rust,
            "MActions",
            Some(SeamHosts::Supertrait("MSeams")),
            &BTreeMap::new(),
            &[],
            false,
            &[],
        );
        assert!(out.contains("pub trait MActions: MSeams {\n"), "{out}");
    }

    /// `show(day, note, blob, urgent)`, each argument one that may be absent
    /// (docs/adr/0055, step 10).
    fn optional_signatures() -> BTreeMap<String, Signature> {
        let optional = |elem| EntryType::Optional { elem };
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "show".to_string(),
            vec![
                HostParam::of("day", optional(SceType::Int32)),
                HostParam::of("note", optional(SceType::String)),
                HostParam::of("blob", optional(SceType::Bytes)),
                HostParam::of("urgent", optional(SceType::Bool)),
            ],
        );
        sigs
    }

    /// The interface of every backend that lowers an argument that may be absent
    /// declares the method's parameter in the backend's own optional type over the
    /// type a present value is passed as: a Rust host borrows a present text and
    /// byte string inside the `Option`, and C++ views them inside the
    /// `std::optional`.
    #[test]
    fn an_argument_that_may_be_absent_is_the_backends_optional_type_in_the_interface() {
        let sigs = optional_signatures();
        for (lang, declared) in [
            (
                Language::Rust,
                "    fn show(&mut self, day: Option<i32>, note: Option<&str>, \
                 blob: Option<&[u8]>, urgent: Option<bool>);\n",
            ),
            (
                Language::Kotlin,
                "    fun show(day: Int?, note: String?, blob: ByteArray?, urgent: Boolean?)\n",
            ),
            (
                Language::Go,
                "\tShow(day optional.Of[int32], note optional.Of[string], \
                 blob optional.Of[[]byte], urgent optional.Of[bool])\n",
            ),
            (
                Language::Python,
                "    def show(self, day: Optional[int], note: Optional[str], \
                 blob: Optional[bytes], urgent: Optional[bool]) -> None:\n",
            ),
            (
                Language::Cpp,
                "    virtual void show(std::optional<int32_t> day, \
                 std::optional<std::string_view> note, \
                 std::optional<SCE::Forge::Span<const std::uint8_t>> blob, \
                 std::optional<bool> urgent) = 0;\n",
            ),
        ] {
            let out = build_interface(lang, "MActions", None, &sigs, &[], false, &[]);
            assert!(out.contains(declared), "{lang:?}:\n{out}");
        }
    }

    /// C11 declares its struct per element, which the runtime does for a number and a
    /// `bool`: the member takes the struct by value, after the `user_data` every member
    /// is handed.
    #[test]
    fn c11_takes_a_number_and_a_bool_that_may_be_absent_in_the_struct_of_its_element() {
        let optional = |elem| EntryType::Optional { elem };
        let mut sigs: BTreeMap<String, Signature> = BTreeMap::new();
        sigs.insert(
            "show".to_string(),
            vec![
                HostParam::of("day", optional(SceType::Int32)),
                HostParam::of("urgent", optional(SceType::Bool)),
                HostParam::of("ratio", optional(SceType::Float64)),
            ],
        );
        let out = build_interface(Language::C11, "m_actions_t", None, &sigs, &[], false, &[]);
        assert!(
            out.contains(
                "    void (*show)(void *sce_user_data, sce_optional_int32_t day, \
                 sce_optional_bool_t urgent, sce_optional_float64_t ratio);\n"
            ),
            "{out}"
        );
    }

    /// A recording host keeps a text and a byte string that may be absent as the owned
    /// copy of a present one, and keeps the absent one as it is, so a recorded call
    /// compares by value as every other does.
    #[test]
    fn the_recorders_keep_an_argument_that_may_be_absent_by_value() {
        let sigs = optional_signatures();
        let rust = rust_recording_host("MActions", &sigs, &[], false, &[]);
        for needle in [
            "    Show { day: Option<i32>, note: Option<String>, blob: Option<Vec<u8>>, \
             urgent: Option<bool> },\n",
            "fn show(&mut self, day: Option<i32>, note: Option<&str>, blob: Option<&[u8]>, \
             urgent: Option<bool>) {",
            "self.calls.push(MActionsCall::Show { day, note: note.map(str::to_string), \
             blob: blob.map(<[u8]>::to_vec), urgent });",
        ] {
            assert!(rust.contains(needle), "`{needle}` in:\n{rust}");
        }
        let kotlin = build_interface(Language::Kotlin, "MActions", None, &sigs, &[], false, &[]);
        for needle in [
            "data class Show(val day: Int?, val note: String?, val blob: List<Byte>?, \
             val urgent: Boolean?) : Call",
            "sceRecorded += Call.Show(day, note, blob?.toList(), urgent)",
        ] {
            assert!(kotlin.contains(needle), "`{needle}` in:\n{kotlin}");
        }
    }

    /// The signature tells a value from the same value that may be absent, so two
    /// calls of one action name that disagree on it are the conflict two types make.
    #[test]
    fn a_signature_tells_a_value_from_the_same_value_that_may_be_absent() {
        let present = EntryType::Scalar(SceType::Int64);
        let absent = EntryType::Optional {
            elem: SceType::Int64,
        };
        assert_eq!(canonical_argument_type(&present), "int64");
        assert_eq!(canonical_argument_type(&absent), "optional<int64>");
        assert_ne!(
            canonical_argument_type(&present),
            canonical_argument_type(&absent)
        );
    }

    /// An action whose arguments are written in `onentry` and `onexit` of one state.
    fn shown(entry: &str, exit: &str) -> SCXMLModel {
        parse(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                      version="1.0" initial="s" datamodel="sce-static">
                 <datamodel>
                   <data id="due" sce:type="optional&lt;int32&gt;" expr="null"/>
                   <data id="plain" sce:type="int32" expr="0"/>
                 </datamodel>
                 <state id="s">
                   <onentry><sce:action name="show" effect="notice">{entry}</sce:action></onentry>
                   <onexit><sce:action name="show" effect="notice">{exit}</sce:action></onexit>
                 </state>
               </scxml>"#
        ))
    }

    /// An argument of an expression that may be absent is accepted, and the document
    /// says which positions of the operation may be absent, in the document's order.
    #[test]
    fn an_argument_that_may_be_absent_is_accepted_and_reported_by_position() {
        let both = r#"<sce:arg name="day" expr="due"/><sce:arg name="n" expr="plain"/>"#;
        let model = shown(both, both);
        assert!(validate(&model, &BTreeMap::new(), "t").is_ok());
        assert_eq!(
            argument_types(&model),
            BTreeMap::from([(
                "show".to_string(),
                vec!["optional<int32>".to_string(), "int32".to_string()]
            )])
        );
        assert_eq!(
            arguments_that_may_be_absent(&model),
            BTreeMap::from([("show".to_string(), vec![true, false])])
        );
    }

    /// One method serves every call site of a name, so an argument that is
    /// `optional<int32>` at one call and `int32` at another is a conflict, and nothing
    /// is coerced to make the two agree.
    #[test]
    fn two_calls_that_disagree_on_whether_an_argument_may_be_absent_conflict() {
        let model = shown(
            r#"<sce:arg name="day" expr="due"/>"#,
            r#"<sce:arg name="day" expr="plain"/>"#,
        );
        let refusal = validate(&model, &BTreeMap::new(), "t").expect_err("the signatures differ");
        let text = format!("{:?}", refusal.error);
        assert!(
            text.contains("NativeActionSignatureConflict")
                && text.contains("(int32) here disagree with (optional<int32>)"),
            "{text}"
        );
    }
    /// A document whose two `<history>`s each hold an act in their default
    /// transition: `left_memory` is a transition's target, `right_memory` its
    /// parent's initial child. Both run as the history's parent is entered by
    /// the history's default, so each is an act of the host.
    const HISTORY_DEFAULTS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle">
        <state id="idle">
            <transition event="resume" target="left_memory"/>
            <transition event="enter" target="right"/>
        </state>
        <state id="left" initial="left_one">
            <history id="left_memory" type="shallow">
                <transition target="left_two">
                    <sce:action name="left_remembered_nothing" effect="notice"/>
                </transition>
            </history>
            <state id="left_one"/>
            <state id="left_two"/>
        </state>
        <state id="right">
            <initial><transition target="right_memory"/></initial>
            <history id="right_memory" type="deep">
                <transition target="right_one">
                    <sce:action name="right_started_fresh" effect="duty"/>
                </transition>
            </history>
            <state id="right_one"/>
        </state>
    </scxml>"#;

    /// The content of a `<history>`'s default transition is its parent's, and
    /// a host action in it is a method of every lane's host interface and a
    /// call rendered where the action stands, whether the history is a
    /// transition's target or its parent's initial child. Until the walk was one
    /// traversal of the document's content, only the second was seen, and a
    /// machine whose history a transition targets had no method to call.
    #[test]
    fn a_history_default_transitions_act_is_in_every_lanes_host_interface() {
        for &lang in Language::ALL {
            let mut model = parse(HISTORY_DEFAULTS);
            validate(&model, &BTreeMap::new(), "t")
                .expect("a host action with no argument in a default transition is valid");
            let rendered = render(&mut model, "HistoryDefaults", lang);
            for name in ["left_remembered_nothing", "right_started_fresh"] {
                let method = method_name(lang, name);
                assert!(
                    rendered.operation_names.contains(&method),
                    "{lang:?}: `{method}` among {:?}",
                    rendered.operation_names
                );
                assert!(
                    rendered.interface_def.contains(&method),
                    "{lang:?}: `{method}` in:\n{}",
                    rendered.interface_def
                );
            }
            for (id, history) in &model.history_states {
                let [action] = history.default_actions.as_slice() else {
                    panic!("{lang:?}: the default transition of `{id}` holds one action");
                };
                assert_eq!(
                    action.native_action_rendered,
                    call(lang, receiver(lang, false), &action.native_action_name, &[]),
                    "{lang:?}: the call the default transition of `{id}` makes"
                );
            }
        }
    }

    /// A duty in a `<history>`'s default transition is stated at the history's
    /// parent, on `history-default`, once.
    #[test]
    fn a_duty_in_a_history_default_transition_is_stated_at_its_parent() {
        let records = host_duty_records(&parse(HISTORY_DEFAULTS));
        let stated: Vec<(&str, &str, &str)> = records
            .iter()
            .map(|r| (r.action.as_str(), r.state.as_str(), r.on))
            .collect();
        assert_eq!(
            stated,
            [("right_started_fresh", "right", "history-default")]
        );
    }

    /// docs/adr/0213, D9: an act is a method of the host interface and an
    /// argument a parameter of it, each spelled by snake_case, camelCase or
    /// PascalCase as the backend's convention has it. The rule that two acts
    /// of a machine, and two arguments of an act, differ in all three is the
    /// document language's, so no backend declares one method or one parameter
    /// for two names the rule takes together. Turns red where a backend spells
    /// either another way.
    #[test]
    fn no_backend_spells_two_acts_or_two_arguments_the_folds_keep_apart_as_one() {
        for &lang in Language::ALL {
            crate::test_folds::assert_no_spelling_joins_what_the_folds_keep_apart(
                &format!("{lang:?}: the method of a host action"),
                |name| Some(method_name(lang, name)),
            );
            crate::test_folds::assert_no_spelling_joins_what_the_folds_keep_apart(
                &format!("{lang:?}: the parameter of an argument"),
                |name| Some(param_ident(lang, name)),
            );
        }
    }
}
