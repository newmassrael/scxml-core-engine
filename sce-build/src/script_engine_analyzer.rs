// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! Exhaustive determination of [`SCXMLModel::needs_script_engine`].
//!
//! Before this module existed the flag was set from 22 scattered write
//! sites across [`crate::parser`] and [`crate::analyzer`]. Adding a new
//! action variant that needed a script engine meant grepping for the
//! flag and copy-pasting another `= true;` line at the new parse point —
//! the knowledge of *why* a document requires a script engine was
//! dispersed.
//!
//! This module is the single source of truth. It walks a fully-parsed
//! [`SCXMLModel`] and enumerates every distinct [`NeedsScriptEngineCause`]
//! that triggers the flag. Callers invoke [`requires_script_engine`] for
//! a boolean or [`analyze`] to inspect the cause list.
//!
//! The analyzer runs inside [`crate::parser::SCXMLParser::parse_impl`] after
//! `parse_states` finishes and before the `needs_nonstatic_method`
//! derivation — so every caller (top-level compile, child-invoke metadata
//! extraction, tests) sees a correctly-set flag without any parse-time
//! side effects.

use crate::ecmascript::DocumentScope;
use crate::forge::error::SourceLocation;
use crate::forge::model::EntrySchema;
use crate::model::{
    Action, ContentBlock, Datamodel, DoneData, DoneDataContent, Invoke, InvokeSessionCommon,
    MeshRpcTarget, SCXMLModel, State, Variable,
};
use std::collections::BTreeMap;

/// One distinct reason a document needs a runtime script engine.
///
/// Every variant corresponds to a previously-scattered write site that
/// flipped [`SCXMLModel::needs_script_engine`] from `true`; collecting
/// them here makes the set reviewable and lets tests pin exactly which
/// clause fires for a given fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptEngineCauseKind {
    /// §scxml-5.3 — `<data>` variable with a non-empty `expr`/`src`/`content`
    /// init requires evaluating the initializer at runtime.
    DatamodelVariableInit { var_id: String },
    /// §scxml-5.8 — top-level `<script>` element, either inline text or
    /// loaded from a `src=` file. The script body is executed at document load.
    GlobalScript,
    /// `<script src="...">` appeared in the source but the parser had no
    /// filesystem access (WASM `parse_string`) so the body could not be
    /// loaded. The document still declares executable script; the flag
    /// stays honest even though `global_scripts` ends up empty.
    UnresolvedExternalScript,
    /// §scxml-3.13 — `<transition cond="...">` evaluates a non-native
    /// ECMAScript guard. Native `cpp:` / `kt:` conditions are emitted
    /// inline and do **not** trigger this cause.
    TransitionGuard { source_state: String },
    /// §scxml-6.2 — `<send namelist="...">` references datamodel
    /// identifiers that must be resolved at runtime.
    SendNamelist { state_id: String },
    /// §scxml-6.2.4 — `<send><param expr="..."/>` whose expression is
    /// not a static string literal, or `<send><param location="..."/>`
    /// naming a location to read. Static literals are folded at build time.
    SendParamExpr {
        state_id: String,
        param_name: String,
    },
    /// §scxml-6.2 — `<send>` with `eventexpr` / `targetexpr` /
    /// `delayexpr` / `typeexpr` / `contentexpr` / `idlocation` attributes:
    /// any of which forces runtime expression evaluation. `contentexpr`
    /// (W3C 5.10) and `idlocation` (W3C 6.2.4) entail datamodel reads/writes
    /// the script engine owns; without it the value has no carrier.
    SendDynamicAttr { state_id: String },
    /// §scxml-B-2-8-1 — `<send><content>text</content>` whose text reads as
    /// an expression that has to be evaluated when the send runs
    /// ([`crate::inline_content::inline_content_reading`]). A literal is the value it
    /// denotes and costs nothing, and under a data model with no value
    /// expressions the text is the value.
    SendContentExpr { state_id: String },
    /// §scxml-4.2 — `<if cond="...">` evaluates a non-native guard expression.
    IfCondition { state_id: String },
    /// §scxml-4.2 — `<elseif cond="...">` evaluates a non-native guard expression.
    ElseIfCondition { state_id: String },
    /// §scxml-5.4 — `<assign>` modifies the datamodel at runtime; the
    /// assignment itself requires the engine regardless of `expr` complexity.
    AssignAction { state_id: String },
    /// §scxml-4.2 — `<log expr="...">` with a non-empty expression needs
    /// the engine to evaluate the expression before logging.
    LogExpr { state_id: String },
    /// §scxml-5.8 — inline `<script>` action (body text, no native
    /// `<cpp>`/`<kt>` child). Native script blocks are emitted as code.
    InlineScriptAction { state_id: String },
    /// §scxml-6.2 — `<cancel sendidexpr="...">` needs the engine to
    /// evaluate the send id expression at runtime.
    CancelExpr { state_id: String },
    /// §scxml-4.6 — `<foreach>` iterates over a runtime-evaluated array.
    ForeachAction { state_id: String },
    /// §scxml-6.4 — hybrid `<invoke>` with `srcexpr` or `contentexpr`;
    /// the target is resolved at `<invoke>` entry by the script engine.
    HybridInvoke { invoke_id: String },
    /// §scxml-6.4.1 — static `<invoke namelist="...">` reads datamodel
    /// variables to form the child's initial state at entry.
    StaticInvokeNamelist { invoke_id: String },
    /// SCE Mesh §9.5 — `<invoke type="sce:mesh-rpc">` with `srcexpr`
    /// target; the generated entry block calls `evaluateExpression`.
    MeshRpcSrcExpr { invoke_id: String },
    /// SCE Mesh §9.5 — `<invoke type="sce:mesh-rpc">` whose request carries
    /// something evaluated when it starts: a `<param>` that is not a static
    /// literal, or an `idlocation` the invoke id is written to. The same
    /// reads `HostInvokeExpr` counts, named for the construct the author
    /// wrote, since every backend but C++ runs this invoke through the host.
    MeshRpcRequestExpr { invoke_id: String },
    /// §scxml-6.4.1 — an `<invoke>` the HOST runs whose request carries
    /// something evaluated when it starts: `srcexpr`, `namelist`,
    /// `<content expr>`, or a `<param>` that is not a static literal. Only a
    /// host-served invoke evaluates them; one nobody declared raises
    /// `error.execution` and reads nothing.
    HostInvokeExpr { invoke_id: String },
    /// §scxml-5.7 — `<donedata>` carries at least one `<param>` whose
    /// value must be evaluated when the final state is entered.
    DonedataParam { state_id: String },
    /// §scxml-5.7 — `<donedata>` has `<content expr="...">` whose
    /// expression must be evaluated before the `done.state` event is raised,
    /// or inline `<content>` text that reads as an expression of the document
    /// ([`crate::inline_content::inline_content_reading`]), as
    /// [`Self::SendContentExpr`] is for a `<send>`. Text that reads as a fixed
    /// value — XML, a literal, the string it spells — is finished at build
    /// time and costs nothing, which under the Null data model, with no
    /// expressions to read, every inline text is (§scxml-5.5).
    DonedataContent { state_id: String },
    /// §scxml-6.4 — a static `<invoke>` targets a child SCXML whose
    /// own analyzer output declared `needs_script_engine = true`; the
    /// parent must carry an engine so the child can run.
    ChildInvokeNeedsScriptEngine { invoke_id: String },
}

/// One cause, anchored on the source it came from.
///
/// The kind says *what* forced the script engine in; the location says
/// *where*. Both are needed: a build that must stay pure-static fails on
/// the flag, and the author then has to find the construct that cost it.
///
/// `location` is the owning element's own [`SourceLocation`] — the same
/// anchor a diagnostic on that element would carry — so the degradation
/// report and the rejection report point at source the same way. It is
/// `None` only for a cause with no single element to blame (a document
/// whose `<script src=…>` the parser could not read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsScriptEngineCause {
    pub kind: ScriptEngineCauseKind,
    pub location: Option<SourceLocation>,
}

impl ScriptEngineCauseKind {
    /// Whether this cause sits on an expression `datamodel="sce-static"`
    /// types (docs/SCE_ACCEPTED_SUBSET.md §2.15). Under that model such an
    /// expression is lowered as native code, so it costs no engine; every
    /// other cause either is refused by the model before this runs
    /// (`crate::forge::static_datamodel`) or needs an engine whatever the
    /// document declares.
    ///
    /// A host-run invoke's cause is its request's `<param>`s and the names of
    /// its `namelist`, which are `<param>`s written short
    /// ([`crate::model::UnsupportedInvokeInfo::fold_namelist_into_params`]): its
    /// `srcexpr`, `<content expr>` and `idlocation` are refused by the model, so
    /// none of them reaches the generator under this data model, and each pair
    /// is lowered like a `<send>`'s (`static_lowering::lower_wire_param`).
    ///
    /// Exhaustive, so a new cause is decided here rather than falling on
    /// either side by default.
    pub fn is_typed_under_static(&self) -> bool {
        use ScriptEngineCauseKind as C;
        match self {
            C::DatamodelVariableInit { .. }
            | C::TransitionGuard { .. }
            | C::SendParamExpr { .. }
            | C::IfCondition { .. }
            | C::ElseIfCondition { .. }
            | C::AssignAction { .. }
            | C::LogExpr { .. }
            | C::HostInvokeExpr { .. }
            | C::DonedataParam { .. }
            // A `<donedata>`'s `<content expr>` the model admits names a
            // record or one value, lowered to the pairs or the value read from
            // the machine's fields. Its inline `<content>` never reaches here:
            // under this model the text is the string it spells
            // (`inline_content_reading`), finished at build time.
            | C::DonedataContent { .. }
            // A hybrid `<invoke>` the model admits names its child by a string
            // over the machine's fields among the documents it declares, and
            // is lowered to the stem it computes matched against them, each
            // candidate handed the values it keeps
            // (`static_lowering::lower_hybrid_invoke`).
            | C::HybridInvoke { .. }
            // A `<foreach>` the model admits walks a list variable, and is
            // lowered to a native loop over its typed elements.
            | C::ForeachAction { .. }
            // A child session's `namelist` the model admits names variables
            // the child declares, and is lowered with its `<param>`s to values
            // read from the machine's fields (`static_lowering::lower_child_arguments`).
            | C::StaticInvokeNamelist { .. }
            // A `<send>`'s `namelist` names variables the machine holds, and
            // is lowered as the `<param>`s it abbreviates
            // (`Action::fold_payload_into_params`).
            | C::SendNamelist { .. }
            // A `<cancel>`'s `sendidexpr` the model admits is a string over the
            // machine's fields, lowered to the id the scheduler is handed
            // (`Action::native_sendid`).
            | C::CancelExpr { .. }
            // A `<send>`'s inline `<content>` is the text it spells under the
            // model, finished at build time (`Action::native_content`), so the
            // reading never asks for an evaluation there.
            | C::SendContentExpr { .. }
            // A Mesh request's `<param>`s the model admits are read from the
            // machine's fields when the invocation starts, as a host-run invoke's
            // are (`static_lowering::lower_wire_param`); it stores no id, since
            // the model refuses an `idlocation`, which is the rest of what this
            // cause stands for.
            | C::MeshRpcRequestExpr { .. }
            // A Mesh request's `srcexpr` the model admits is a string over the
            // machine's fields, lowered to the name of the peer it asks
            // (`MeshRpcInvokeInfo::native_src`).
            | C::MeshRpcSrcExpr { .. } => true,
            C::GlobalScript
            | C::UnresolvedExternalScript
            | C::SendDynamicAttr { .. }
            | C::InlineScriptAction { .. }
            | C::ChildInvokeNeedsScriptEngine { .. } => false,
        }
    }
}

impl NeedsScriptEngineCause {
    fn new(kind: ScriptEngineCauseKind, location: Option<&SourceLocation>) -> Self {
        Self {
            kind,
            location: location.cloned(),
        }
    }
}

/// Wire projection of one [`NeedsScriptEngineCause`] — the shape the
/// `sce-codegen generate` stdout manifest carries in
/// `script_engine_causes` (SCE_ERROR_CONTRACT.md §10.1).
///
/// `needs_script_engine` on its own tells a consumer that a machine lost
/// its pure-static lowering but not *which* construct cost it. A build
/// that gates on the flag then fails with nothing to act on. These
/// records name the construct, so the gate can point at a line of SCXML.
///
/// The projection is deliberate rather than a `derive(Serialize)` on the
/// enum: `kind` is a stable kebab-case wire token that does not move when
/// the Rust variant is renamed, and the anchors are flattened to one
/// optional field per identifier kind so a consumer reads
/// `cause.state` / `cause.invoke` without matching on a nested union.
/// [`ScriptEngineCauseKind::to_wire`] is an exhaustive match, so a new
/// variant cannot be added without choosing its wire shape.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScriptEngineCauseRecord {
    /// Stable kebab-case discriminator. Consumers dispatch on this and
    /// must tolerate unknown values (new constructs may be added).
    pub kind: &'static str,
    /// Owning state, for causes anchored to a state or a transition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Datamodel variable id, for the `<data>` initializer cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub var: Option<String>,
    /// `<param name="…">`, for the send-param cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// `<invoke id="…">`, for the invoke-anchored causes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invoke: Option<String>,
    /// Where in the source. Same `{file, line, col}` shape a diagnostic
    /// carries, so tooling anchors a degradation exactly as it anchors a
    /// rejection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<SourceLocation>,
}

impl ScriptEngineCauseRecord {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            state: None,
            var: None,
            param: None,
            invoke: None,
            location: None,
        }
    }

    fn at_state(kind: &'static str, state_id: &str) -> Self {
        Self {
            state: Some(state_id.to_string()),
            ..Self::new(kind)
        }
    }

    fn at_invoke(kind: &'static str, invoke_id: &str) -> Self {
        Self {
            invoke: Some(invoke_id.to_string()),
            ..Self::new(kind)
        }
    }
}

impl NeedsScriptEngineCause {
    /// Project onto the manifest wire shape. Exhaustive by construction —
    /// adding a variant without a wire `kind` does not compile.
    pub fn to_wire(&self) -> ScriptEngineCauseRecord {
        ScriptEngineCauseRecord {
            location: self.location.clone(),
            ..self.kind.to_wire()
        }
    }
}

impl ScriptEngineCauseKind {
    fn to_wire(&self) -> ScriptEngineCauseRecord {
        use ScriptEngineCauseKind as C;
        match self {
            C::DatamodelVariableInit { var_id } => ScriptEngineCauseRecord {
                var: Some(var_id.clone()),
                ..ScriptEngineCauseRecord::new("datamodel-variable-init")
            },
            C::GlobalScript => ScriptEngineCauseRecord::new("global-script"),
            C::UnresolvedExternalScript => {
                ScriptEngineCauseRecord::new("unresolved-external-script")
            }
            // The cause a typed-guard author must be able to see: an
            // EventSchema guard that did not lower natively lands here,
            // indistinguishable in the flag alone from any other guard.
            C::TransitionGuard { source_state } => {
                ScriptEngineCauseRecord::at_state("transition-guard", source_state)
            }
            C::SendNamelist { state_id } => {
                ScriptEngineCauseRecord::at_state("send-namelist", state_id)
            }
            C::SendParamExpr {
                state_id,
                param_name,
            } => ScriptEngineCauseRecord {
                param: Some(param_name.clone()),
                ..ScriptEngineCauseRecord::at_state("send-param-expr", state_id)
            },
            C::SendDynamicAttr { state_id } => {
                ScriptEngineCauseRecord::at_state("send-dynamic-attr", state_id)
            }
            C::SendContentExpr { state_id } => {
                ScriptEngineCauseRecord::at_state("send-content-expr", state_id)
            }
            C::IfCondition { state_id } => {
                ScriptEngineCauseRecord::at_state("if-condition", state_id)
            }
            C::ElseIfCondition { state_id } => {
                ScriptEngineCauseRecord::at_state("elseif-condition", state_id)
            }
            C::AssignAction { state_id } => {
                ScriptEngineCauseRecord::at_state("assign-action", state_id)
            }
            C::LogExpr { state_id } => ScriptEngineCauseRecord::at_state("log-expr", state_id),
            C::InlineScriptAction { state_id } => {
                ScriptEngineCauseRecord::at_state("inline-script-action", state_id)
            }
            C::CancelExpr { state_id } => {
                ScriptEngineCauseRecord::at_state("cancel-expr", state_id)
            }
            C::ForeachAction { state_id } => {
                ScriptEngineCauseRecord::at_state("foreach-action", state_id)
            }
            C::HybridInvoke { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("hybrid-invoke", invoke_id)
            }
            C::StaticInvokeNamelist { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("static-invoke-namelist", invoke_id)
            }
            C::MeshRpcSrcExpr { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("mesh-rpc-srcexpr", invoke_id)
            }
            C::MeshRpcRequestExpr { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("mesh-rpc-request-expr", invoke_id)
            }
            C::HostInvokeExpr { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("host-invoke-expr", invoke_id)
            }
            C::DonedataParam { state_id } => {
                ScriptEngineCauseRecord::at_state("donedata-param", state_id)
            }
            C::DonedataContent { state_id } => {
                ScriptEngineCauseRecord::at_state("donedata-content", state_id)
            }
            C::ChildInvokeNeedsScriptEngine { invoke_id } => {
                ScriptEngineCauseRecord::at_invoke("child-invoke-needs-script-engine", invoke_id)
            }
        }
    }
}

/// Walk `model` and return every distinct cause that would make the
/// document require a runtime script engine. The returned vector is
/// empty iff no such cause exists, i.e. [`requires_script_engine`]
/// would return `false`.
pub fn analyze(model: &SCXMLModel) -> Vec<NeedsScriptEngineCause> {
    let mut causes = Vec::new();
    collect_datamodel_causes(&model.variables, &mut causes);
    // §scxml-5.3: a `<datamodel>` under a `<state>` populates the same flat
    // set of names the document-level one does — `analyzer::classify_variables`
    // walks both for exactly that reason, and codegen initialises both into the
    // engine session. Collecting only the top level UNDER-reported, which is the
    // dangerous direction: a document whose only initializer was state-scoped
    // read as needing no engine while its generated code called one. Measured
    // 2026-09-17 on `integration_resources/send_param_payload/`, where
    // `<data id="tag">` inside `<state id="typedPhase">` produced none of that
    // document's causes.
    for state in model.states.values() {
        collect_datamodel_causes(&state.datamodel, &mut causes);
    }
    collect_global_script_causes(model, &mut causes);
    // A guard is native only over a schema read one entry per field; one that
    // holds a composition keeps the engine.
    let schemas = model.entry_event_schemas();
    // The names the document declares, which decide whether inline text is an
    // expression of it: the scope every backend's environment is built with.
    let scope = DocumentScope::from_model(model);
    let document = DocumentFacts {
        datamodel: model.datamodel,
        scope: &scope,
    };
    let blocks = model.content_blocks();
    for (state_id, state) in &model.states {
        collect_state_causes(state_id, state, &blocks, &schemas, &document, &mut causes);
    }
    if model.datamodel == crate::model::Datamodel::SceStatic {
        causes.retain(|cause| !cause.kind.is_typed_under_static());
    }
    causes
}

/// `true` iff `analyze(model)` would return any cause. Thin wrapper —
/// `analyze` is the single traversal, this spelling exists so callers
/// that only need the bool can read at the intent level without
/// spelling the `.is_empty()` check themselves.
pub fn requires_script_engine(model: &SCXMLModel) -> bool {
    !analyze(model).is_empty()
}

fn collect_datamodel_causes(variables: &[Variable], out: &mut Vec<NeedsScriptEngineCause>) {
    for var in variables {
        // §scxml-5.3: any initializer (expr/src/content) is a value the
        // data model holds, and the engine is what holds it, so how inline
        // text reads ([`crate::inline_content::inline_content_reading`]) does not
        // decide this cause as it decides a `<send>`'s or a `<donedata>`'s:
        // those values leave on an event, and these stay. Tighter
        // classification (int / string / bool literal → static init) is
        // orthogonal — it happens later in
        // [`crate::analyzer::classify_variables`] and doesn't affect this flag.
        if !var.expr.is_empty() || !var.src.is_empty() || !var.content.is_empty() {
            out.push(NeedsScriptEngineCause::new(
                ScriptEngineCauseKind::DatamodelVariableInit {
                    var_id: var.id.clone(),
                },
                var.source_location.as_ref(),
            ));
        }
    }
}

fn collect_global_script_causes(model: &SCXMLModel, out: &mut Vec<NeedsScriptEngineCause>) {
    // Anchored on the document root: a top-level `<script>` is not a model
    // element of its own, so the root is the finest anchor that exists.
    if !model.global_scripts.is_empty() {
        out.push(NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::GlobalScript,
            model.source_location.as_ref(),
        ));
    }
    if model.has_unresolved_external_script {
        out.push(NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::UnresolvedExternalScript,
            model.source_location.as_ref(),
        ));
    }
}

/// What a cause reads about the document beyond the element it is raised on.
struct DocumentFacts<'a> {
    datamodel: Datamodel,
    scope: &'a DocumentScope,
}

impl DocumentFacts<'_> {
    fn is_static(&self) -> bool {
        self.datamodel == Datamodel::SceStatic
    }
}

/// The causes of `state`: its guards and the content of its transitions, the
/// content of its eventless sites among `blocks`, a `<history>`'s default
/// transition at the history's parent ([`SCXMLModel::content_blocks`]), its
/// invocations and its done data.
fn collect_state_causes(
    state_id: &str,
    state: &State,
    blocks: &[ContentBlock<'_>],
    schemas: &BTreeMap<String, EntrySchema>,
    document: &DocumentFacts<'_>,
    out: &mut Vec<NeedsScriptEngineCause>,
) {
    for trans in &state.transitions {
        if transition_guard_needs_engine(trans, schemas) {
            out.push(NeedsScriptEngineCause::new(
                ScriptEngineCauseKind::TransitionGuard {
                    source_state: state_id.to_string(),
                },
                trans.source_location.as_ref(),
            ));
        }
        for action in &trans.actions {
            collect_action_causes(state_id, action, document, out);
        }
    }
    for block in blocks
        .iter()
        .filter(|block| block.state == state_id && block.site.is_eventless())
    {
        for action in block.actions() {
            collect_action_causes(state_id, action, document, out);
        }
    }
    for invoke in &state.invokes {
        collect_invoke_causes(invoke, out);
    }
    if let Some(dd) = &state.donedata {
        collect_donedata_causes(state_id, state, dd, document, out);
    }
}

fn transition_guard_needs_engine(
    trans: &crate::model::Transition,
    schemas: &BTreeMap<String, EntrySchema>,
) -> bool {
    // `check_expression_needs` is the single classifier — it returns
    // `(false, _)` for `cpp:` / `kt:` prefixes and pure-In() predicates,
    // so no additional native-case guard is needed here. `is_cpp_condition`
    // / `is_kt_condition` remain on [`crate::model::Transition`] for
    // codegen template branching, not for flag decisions.
    let (needs_se, _has_in) = crate::parser::check_expression_needs(&trans.cond);
    if !needs_se {
        return false;
    }
    // NL→IR Item C1 Path A (EventSchema MCU native lowering, step 2) — a
    // guard whose triggering event carries an imported EventSchema and
    // whose whole expression lowers through the typed-expression pipeline
    // needs no script engine: codegen emits it as a native typed-payload
    // comparison (`_event.data.<field>` → the bound payload variant
    // field) instead of routing the ECMAScript string through the runtime
    // engine that no_std MCU targets lack. The lowerability verdict is
    // the single source of truth shared with the codegen path — see
    // [`crate::forge::event_schema_check::guard_is_native_lowerable`].
    // Events without an imported schema keep the dynamic `_event.data`
    // baseline (schemaless fallback DL-9').
    if let Some(schema) = schemas.get(&trans.event) {
        if crate::forge::event_schema_check::guard_is_native_lowerable(&trans.cond, schema) {
            return false;
        }
    }
    true
}

fn collect_action_causes(
    state_id: &str,
    action: &Action,
    document: &DocumentFacts<'_>,
    out: &mut Vec<NeedsScriptEngineCause>,
) {
    match action.action_type.as_str() {
        "send" => {
            if !action.namelist.is_empty() {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::SendNamelist {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
            for param in &action.params {
                // A `location` is read from the data model as surely as an
                // `expr` is evaluated in it (§scxml-5.7), so either needs the
                // engine. An empty one names nothing and is refused where it
                // is emitted, without one.
                let reads_the_datamodel = (!param.expr.is_empty() && !param.is_static_literal)
                    || (param.expr.is_empty() && !param.location.is_empty());
                if reads_the_datamodel {
                    out.push(NeedsScriptEngineCause::new(
                        ScriptEngineCauseKind::SendParamExpr {
                            state_id: state_id.to_string(),
                            param_name: param.name.clone(),
                        },
                        action.source_location.as_ref(),
                    ));
                }
            }
            if send_has_dynamic_attr(action, document.is_static()) {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::SendDynamicAttr {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
            // §scxml-B-2-8-1: inline text is the value it reads as, and the
            // reading every send template takes is asked here, so the engine
            // follows from the text and never the text's reading from the
            // engine.
            if !action.content.is_empty()
                && crate::inline_content::inline_content_reading(
                    &action.content,
                    document.datamodel,
                    document.scope,
                )
                .is_evaluated()
            {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::SendContentExpr {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
        }
        "if" => {
            if cond_needs_engine(&action.cond) {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::IfCondition {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
            // `Action::nested_blocks` carries each branch's own cond, so
            // the condition that selects a block and the block itself are
            // read from one place — a branch cond needing the engine is
            // as much a cause as anything inside the branch.
            for block in action.nested_blocks() {
                if block.cond.is_some_and(cond_needs_engine) {
                    out.push(NeedsScriptEngineCause::new(
                        ScriptEngineCauseKind::ElseIfCondition {
                            state_id: state_id.to_string(),
                        },
                        action.source_location.as_ref(),
                    ));
                }
                for nested in block.actions {
                    collect_action_causes(state_id, nested, document, out);
                }
            }
        }
        "assign" => {
            // §scxml-5.4: `<assign>` is always engine-bound; even pure
            // location='var' expr='literal' routes through the assignment
            // helper which talks to the datamodel store.
            out.push(NeedsScriptEngineCause::new(
                ScriptEngineCauseKind::AssignAction {
                    state_id: state_id.to_string(),
                },
                action.source_location.as_ref(),
            ));
        }
        "log" => {
            if !action.expr.is_empty() {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::LogExpr {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
        }
        "script" => {
            // Inline `<script>` action. Native `<cpp>` / `<kt>` child
            // blocks are emitted as source code and set the respective
            // `is_*_function` flag — they do not require the engine.
            if !action.is_cpp_function && !action.is_kt_function {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::InlineScriptAction {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
        }
        "cancel" => {
            if !action.sendidexpr.is_empty() {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::CancelExpr {
                        state_id: state_id.to_string(),
                    },
                    action.source_location.as_ref(),
                ));
            }
        }
        "foreach" => {
            out.push(NeedsScriptEngineCause::new(
                ScriptEngineCauseKind::ForeachAction {
                    state_id: state_id.to_string(),
                },
                action.source_location.as_ref(),
            ));
            for nested in &action.actions {
                collect_action_causes(state_id, nested, document, out);
            }
        }
        "native_action" => {
            // §scxml-G-7 — `<sce:action>` Custom Action Element. A
            // native host-trait dispatch never needs a runtime engine:
            // codegen lowers each `<sce:arg>` through the typed-expression
            // pipeline and emits a direct call into the generated `Actions`
            // trait. An argument that cannot be statically lowered is
            // rejected at codegen time by the `expression/*` machinery — it
            // is never an engine cause. Listed explicitly (rather than left
            // to the `_` arm) so this guarantee is pinned by
            // `native_action_is_not_a_script_engine_cause`.
        }
        _ => {}
    }
}

/// Whether a `<send>` carries an attribute whose value is evaluated at run
/// time. Under `sce-static` a `<content expr>` is not one: the model admits it
/// only where it names a record, which is lowered as the pairs of its fields
/// ([`crate::forge::static_datamodel`]), so it costs no engine. Nor is a
/// `delayexpr`, which is lowered to the string it computes, read as a CSS2 time
/// when the send runs, nor an `eventexpr`, lowered to the string that names the
/// event it delivers, nor a `targetexpr`, lowered to the string that names the
/// route among the `sce:targets` the document declares, nor a `typeexpr`,
/// lowered to the string that names the processor among the `sce:types` it
/// declares. Nor is an `idlocation`, which names a string variable the machine
/// writes the id it generates to.
fn send_has_dynamic_attr(action: &Action, static_model: bool) -> bool {
    (!static_model && !action.eventexpr.is_empty())
        || (!static_model && !action.targetexpr.is_empty())
        || (!static_model && !action.delayexpr.is_empty())
        || (!static_model && !action.typeexpr.is_empty())
        || (!static_model && !action.contentexpr.is_empty())
        || (!static_model && !action.idlocation.is_empty())
}

fn cond_needs_engine(cond: &str) -> bool {
    // `check_expression_needs` is the single classifier. It returns
    // `(false, _)` for `cpp:` / `kt:` prefixes and pure-In() predicates
    // alike; no separate `cond_cpp` / `cond_kt` inspection is needed.
    let (needs_se, _has_in) = crate::parser::check_expression_needs(cond);
    needs_se
}

fn collect_invoke_causes(invoke: &Invoke, out: &mut Vec<NeedsScriptEngineCause>) {
    match invoke {
        Invoke::Hybrid(info) => {
            out.push(NeedsScriptEngineCause::new(
                ScriptEngineCauseKind::HybridInvoke {
                    invoke_id: info.common.base.invoke_id.clone(),
                },
                info.common.base.source_location.as_ref(),
            ));
            push_child_invoke_cause(&info.common, out);
            // §scxml-6.4: a declared candidate is a child the parent starts
            // and hands its engine to, so one that runs a script engine is
            // the same cause a static child is — once for the invoke.
            if info.candidates.iter().any(|c| c.child_needs_script_engine) {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::ChildInvokeNeedsScriptEngine {
                        invoke_id: info.common.base.invoke_id.clone(),
                    },
                    info.common.base.source_location.as_ref(),
                ));
            }
        }
        Invoke::Scxml(info) => {
            if !info.namelist.is_empty() {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::StaticInvokeNamelist {
                        invoke_id: info.common.base.invoke_id.clone(),
                    },
                    info.common.base.source_location.as_ref(),
                ));
            }
            push_child_invoke_cause(&info.common, out);
        }
        Invoke::MeshRpc(info) => {
            if matches!(&info.target, MeshRpcTarget::SrcExpr { .. }) {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::MeshRpcSrcExpr {
                        invoke_id: info.base.invoke_id.clone(),
                    },
                    info.base.source_location.as_ref(),
                ));
            }
            if !info.base.idlocation.is_empty()
                || info.base.params.iter().any(|p| !p.is_static_literal)
            {
                out.push(NeedsScriptEngineCause::new(
                    ScriptEngineCauseKind::MeshRpcRequestExpr {
                        invoke_id: info.base.invoke_id.clone(),
                    },
                    info.base.source_location.as_ref(),
                ));
            }
        }
        // §scxml-6.4.1: an invoke nobody declared lowers to one
        // `error.execution` raise and evaluates nothing. One the host runs
        // evaluates its request when it starts.
        Invoke::Unsupported(info) => {
            if let Some(cause) = host_invoke_cause(info) {
                out.push(cause);
            }
        }
    }
}

/// The cause a host-served `info` costs, if its request carries anything
/// evaluated when it starts (§scxml-6.4.1).
fn host_invoke_cause(info: &crate::model::UnsupportedInvokeInfo) -> Option<NeedsScriptEngineCause> {
    // `idlocation` writes the data model rather than reading it, and the
    // write goes through the script engine all the same.
    let evaluates = !info.srcexpr.is_empty()
        || !info.namelist.is_empty()
        || !info.contentexpr.is_empty()
        || !info.base.idlocation.is_empty()
        || info.base.params.iter().any(|p| !p.is_static_literal);
    (info.host_served && evaluates).then(|| {
        NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::HostInvokeExpr {
                invoke_id: info.base.invoke_id.clone(),
            },
            info.base.source_location.as_ref(),
        )
    })
}

/// Record the causes of the invokes a host declaration has just made
/// host-served (§scxml-6.4.1).
///
/// The declaration is applied after analysis, on every path that takes one
/// (`host_processor_analyzer::declare_host_surfaces`), so analysis saw these
/// invokes before it knew anyone would run them. Recorded here rather than
/// by re-running the whole analysis, which would re-derive every other cause
/// the model already carries.
pub fn record_host_invoke_causes(model: &mut SCXMLModel) {
    let mut found = Vec::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            if let Invoke::Unsupported(info) = invoke {
                if let Some(cause) = host_invoke_cause(info) {
                    // The same cut `analyze` makes: under `sce-static` what
                    // the request evaluates is lowered, so it costs no engine.
                    if model.datamodel == crate::model::Datamodel::SceStatic
                        && cause.kind.is_typed_under_static()
                    {
                        continue;
                    }
                    found.push(cause);
                }
            }
        }
    }
    for cause in found {
        if !model.script_engine_causes.contains(&cause) {
            model.script_engine_causes.push(cause);
        }
    }
    // The invariant `needs_script_engine == !script_engine_causes.is_empty()`.
    model.needs_script_engine = !model.script_engine_causes.is_empty();
}

fn push_child_invoke_cause(common: &InvokeSessionCommon, out: &mut Vec<NeedsScriptEngineCause>) {
    if common.child_needs_script_engine {
        out.push(NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::ChildInvokeNeedsScriptEngine {
                invoke_id: common.base.invoke_id.clone(),
            },
            common.base.source_location.as_ref(),
        ));
    }
}

// Each cause anchors on the element that raises it — the first `<param>`,
// the `<content>` — and on the `<final>` that owns the `<donedata>` only
// when that element has no recorded row (a model built from pseudocode).
fn collect_donedata_causes(
    state_id: &str,
    state: &State,
    dd: &DoneData,
    document: &DocumentFacts<'_>,
    out: &mut Vec<NeedsScriptEngineCause>,
) {
    if let Some(first) = dd.params.first() {
        out.push(NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::DonedataParam {
                state_id: state_id.to_string(),
            },
            first
                .source_location
                .as_ref()
                .or(state.source_location.as_ref()),
        ));
    }
    // `<content expr="...">` forces a script engine. Inline text forces one
    // only when it is an expression of the document, which is the one
    // reading of the text every backend's `<final>` template asks too
    // ([`crate::inline_content::inline_content_reading`]), so the engine follows
    // from the text and never the text's reading from the engine, as for a
    // `<send>`'s. Text that reads as a fixed value — XML, a literal, the
    // string it spells — is finished at build time; a machine with no engine
    // holds it itself ([`SCXMLModel::holds_done_data_outside_engine`]). The
    // Null data model has no expressions, so its inline text is never one.
    let evaluated = match &dd.content {
        DoneDataContent::Expression(_) => true,
        DoneDataContent::InlineText(text) => {
            crate::inline_content::inline_content_reading(text, document.datamodel, document.scope)
                .is_evaluated()
        }
        DoneDataContent::None => false,
    };
    if evaluated {
        out.push(NeedsScriptEngineCause::new(
            ScriptEngineCauseKind::DonedataContent {
                state_id: state_id.to_string(),
            },
            dd.content_location
                .as_ref()
                .or(state.source_location.as_ref()),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    fn parse(scxml: &str) -> SCXMLModel {
        SCXMLParser::new().parse_string(scxml, "test").unwrap()
    }

    /// The kind of the sole cause. Tests that assert *which* construct
    /// fired read the kind; the location is asserted separately by
    /// `causes_are_anchored_on_their_source`.
    fn single_cause(scxml: &str) -> ScriptEngineCauseKind {
        let model = parse(scxml);
        let causes = analyze(&model);
        assert_eq!(
            causes.len(),
            1,
            "expected exactly one cause, got {:?}",
            causes,
        );
        causes.into_iter().next().unwrap().kind
    }

    fn contains_cause<F>(scxml: &str, predicate: F)
    where
        F: Fn(&ScriptEngineCauseKind) -> bool,
    {
        let model = parse(scxml);
        let causes = analyze(&model);
        assert!(
            causes.iter().any(|c| predicate(&c.kind)),
            "expected a matching cause, got {:?}",
            causes,
        );
    }

    /// A document of the script data model that writes `content` in each
    /// place a document holds executable content, by the name of the place.
    fn at_every_site(content: &str) -> Vec<(&'static str, String)> {
        let document = |states: String| {
            format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
                <datamodel><data id="x"/><data id="xs"/></datamodel>
                {states}
            </scxml>"#
            )
        };
        let entered = |block: String| {
            document(format!(
                r#"<state id="s"><onentry>{block}</onentry></state>"#
            ))
        };
        vec![
            ("onentry", entered(content.to_string())),
            (
                "onexit",
                document(format!(
                    r#"<state id="s"><onexit>{content}</onexit></state>"#
                )),
            ),
            (
                "transition",
                document(format!(
                    r#"<state id="s"><transition event="go">{content}</transition></state>"#
                )),
            ),
            (
                "initial",
                document(format!(
                    r#"<state id="s"><initial><transition target="a">{content}</transition></initial><state id="a"/></state>"#
                )),
            ),
            (
                "history",
                document(format!(
                    r#"<state id="s" initial="a"><history id="h"><transition target="a">{content}</transition></history><state id="a"/></state>"#
                )),
            ),
            (
                "if",
                entered(format!(r#"<if cond="In('s')">{content}</if>"#)),
            ),
            (
                "elseif",
                entered(format!(
                    r#"<if cond="In('s')"><elseif cond="In('s')"/>{content}</if>"#
                )),
            ),
            (
                "else",
                entered(format!(r#"<if cond="In('s')"><else/>{content}</if>"#)),
            ),
            (
                "foreach",
                entered(format!(
                    r#"<foreach array="xs" item="x">{content}</foreach>"#
                )),
            ),
        ]
    }

    /// Outside the static data model an `<assign>` and a `<send idlocation>`
    /// each cost the document an engine wherever they are written, and the
    /// templates lean on it: none has an arm that writes a location for a
    /// machine with no engine and no lowered statement (docs/adr/0213). Turns
    /// red where one of the two stops being a cause in a place a document can
    /// write it, which is where such an arm would be reached.
    #[test]
    fn an_assign_and_an_idlocation_cost_an_engine_wherever_they_are_written() {
        fn is_an_assign(kind: &ScriptEngineCauseKind) -> bool {
            matches!(kind, ScriptEngineCauseKind::AssignAction { .. })
        }
        fn is_a_computed_send(kind: &ScriptEngineCauseKind) -> bool {
            matches!(kind, ScriptEngineCauseKind::SendDynamicAttr { .. })
        }
        // A content, and whether a cause is the one it is written to be.
        type CauseAt<'a> = (&'a str, fn(&ScriptEngineCauseKind) -> bool);
        let written: [CauseAt; 2] = [
            (r#"<assign location="x" expr="1"/>"#, is_an_assign),
            (r#"<send event="e" idlocation="x"/>"#, is_a_computed_send),
        ];
        for (content, is_the_cause) in written {
            for (site, document) in at_every_site(content) {
                let model = parse(&document);
                assert!(
                    model
                        .script_engine_causes
                        .iter()
                        .any(|cause| is_the_cause(&cause.kind)),
                    "{content} in {site}: {:?}",
                    model.script_engine_causes
                );
                assert!(model.needs_script_engine, "{content} in {site}");
            }
        }
    }

    #[test]
    fn empty_document_has_no_causes() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"/>
        </scxml>"#;
        let model = parse(scxml);
        assert!(analyze(&model).is_empty());
        assert!(!requires_script_engine(&model));
    }

    /// A `<send targetexpr>` of a `sce-static` document is lowered to the string
    /// it computes and held to the routes the document declares as `sce:targets`,
    /// so it costs no engine; under a script data model the same attribute is
    /// evaluated at run time and does (docs/adr/0005, decision 3).
    #[test]
    fn a_declared_computed_target_costs_a_static_document_no_engine() {
        let send = r##"<send event="go" targetexpr="route" sce:targets="#_internal"/>"##;
        let static_model = parse(&format!(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
                <datamodel><data id="route" sce:type="string" sce:capacity="16" expr="'#_internal'"/></datamodel>
                <state id="s"><onentry>{send}</onentry></state>
            </scxml>"##
        ));
        assert!(
            analyze(&static_model)
                .iter()
                .all(|cause| !matches!(cause.kind, ScriptEngineCauseKind::SendDynamicAttr { .. })),
            "a declared route set makes the target finite: {:?}",
            analyze(&static_model)
        );
        contains_cause(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
                <datamodel><data id="route" expr="'#_internal'"/></datamodel>
                <state id="s"><onentry><send event="go" targetexpr="route"/></onentry></state>
            </scxml>"##,
            |kind| matches!(kind, ScriptEngineCauseKind::SendDynamicAttr { .. }),
        );
    }

    /// A `<send typeexpr>` of a `sce-static` document is lowered to the string it
    /// computes and held to the processors the document declares as `sce:types`,
    /// so it costs no engine; under a script data model the same attribute is
    /// evaluated at run time and does (docs/adr/0005, decision 3).
    #[test]
    fn a_declared_computed_type_costs_a_static_document_no_engine() {
        let processor = "http://www.w3.org/TR/scxml/#SCXMLEventProcessor";
        let static_model = parse(&format!(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
                <datamodel><data id="kind" sce:type="string" sce:capacity="64" expr="'{processor}'"/></datamodel>
                <state id="s"><onentry><send event="go" typeexpr="kind" sce:types="{processor}"/></onentry></state>
            </scxml>"##
        ));
        assert!(
            analyze(&static_model)
                .iter()
                .all(|cause| !matches!(cause.kind, ScriptEngineCauseKind::SendDynamicAttr { .. })),
            "a declared processor set makes the type finite: {:?}",
            analyze(&static_model)
        );
        contains_cause(
            &format!(
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
                <datamodel><data id="kind" expr="'{processor}'"/></datamodel>
                <state id="s"><onentry><send event="go" typeexpr="kind"/></onentry></state>
            </scxml>"##
            ),
            |kind| matches!(kind, ScriptEngineCauseKind::SendDynamicAttr { .. }),
        );
    }

    /// A Mesh request's `<param>`s of a `sce-static` document are read from the
    /// machine's fields when the invocation starts, so they cost no engine; under a
    /// script data model the same params are evaluated by one and do
    /// (docs/adr/0005, decision 5).
    #[test]
    fn a_mesh_request_param_costs_a_static_document_no_engine() {
        let static_model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
                <datamodel><data id="speed" sce:type="uint32" expr="1"/></datamodel>
                <state id="s">
                    <invoke id="m1" type="sce:mesh-rpc" src="#motor">
                        <param name="_mesh_event" expr="'service.request.ping'"/>
                        <param name="speed" expr="speed + 1"/>
                    </invoke>
                </state>
            </scxml>"##,
        );
        assert!(
            analyze(&static_model).iter().all(|cause| !matches!(
                cause.kind,
                ScriptEngineCauseKind::MeshRpcRequestExpr { .. }
            )),
            "a request's params are native code under this data model: {:?}",
            analyze(&static_model)
        );
        contains_cause(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
                <datamodel><data id="speed" expr="1"/></datamodel>
                <state id="s">
                    <invoke id="m1" type="sce:mesh-rpc" src="#motor">
                        <param name="_mesh_event" expr="'service.request.ping'"/>
                        <param name="speed" expr="speed + 1"/>
                    </invoke>
                </state>
            </scxml>"##,
            |kind| matches!(kind, ScriptEngineCauseKind::MeshRpcRequestExpr { .. }),
        );
    }

    /// A Mesh request's `srcexpr` of a `sce-static` document is a string over the
    /// machine's fields, read when the invocation starts, so it costs no engine;
    /// under a script data model it is evaluated by one and does
    /// (docs/adr/0005, decision 7).
    #[test]
    fn a_mesh_request_srcexpr_costs_a_static_document_no_engine() {
        let static_model = parse(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static">
                <datamodel><data id="peer" sce:type="string" sce:capacity="16" expr="'#motor'"/></datamodel>
                <state id="s">
                    <invoke id="m1" type="sce:mesh-rpc" srcexpr="peer">
                        <param name="_mesh_event" expr="'service.request.ping'"/>
                    </invoke>
                </state>
            </scxml>"##,
        );
        assert!(
            analyze(&static_model)
                .iter()
                .all(|cause| !matches!(cause.kind, ScriptEngineCauseKind::MeshRpcSrcExpr { .. })),
            "a request's peer is native code under this data model: {:?}",
            analyze(&static_model)
        );
        contains_cause(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
                <datamodel><data id="peer" expr="'#motor'"/></datamodel>
                <state id="s">
                    <invoke id="m1" type="sce:mesh-rpc" srcexpr="peer">
                        <param name="_mesh_event" expr="'service.request.ping'"/>
                    </invoke>
                </state>
            </scxml>"##,
            |kind| matches!(kind, ScriptEngineCauseKind::MeshRpcSrcExpr { .. }),
        );
    }

    #[test]
    fn datamodel_variable_init_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
            <datamodel><data id="x" expr="1"/></datamodel>
            <state id="s"/>
        </scxml>"#;
        assert!(matches!(
            single_cause(scxml),
            ScriptEngineCauseKind::DatamodelVariableInit { var_id } if var_id == "x"
        ));
    }

    /// §scxml-5.3: a `<datamodel>` under a `<state>` is the same declaration
    /// into the same flat set of names, so it costs the same engine.
    ///
    /// Regression: `analyze` used to pass only `model.variables`, so this
    /// document reported NO cause while codegen still initialised `tag`
    /// into the engine session — an under-report, which reads as a false
    /// green rather than a false alarm.
    #[test]
    fn a_state_scoped_datamodel_init_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
            <state id="s">
                <datamodel><data id="tag" expr="'kept'"/></datamodel>
            </state>
        </scxml>"#;
        assert!(matches!(
            single_cause(scxml),
            ScriptEngineCauseKind::DatamodelVariableInit { var_id } if var_id == "tag"
        ));
    }

    /// The state-scoped collection ADDS to the document-level one rather
    /// than standing in for it.
    ///
    /// Without this, a fix that collected state datamodels *instead of* the
    /// top-level ones would satisfy both single-cause tests above and lose
    /// half the population in silence.
    #[test]
    fn both_datamodel_depths_are_counted() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
            <datamodel><data id="top" expr="1"/></datamodel>
            <state id="s">
                <datamodel><data id="scoped" expr="2"/></datamodel>
            </state>
        </scxml>"#;
        let model = parse(scxml);
        let mut ids: Vec<String> = analyze(&model)
            .into_iter()
            .filter_map(|c| match c.kind {
                ScriptEngineCauseKind::DatamodelVariableInit { var_id } => Some(var_id),
                _ => None,
            })
            .collect();
        ids.sort();
        assert_eq!(ids, vec!["scoped".to_string(), "top".to_string()]);
    }

    #[test]
    fn global_script_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <script>var x = 1;</script>
            <state id="s"/>
        </scxml>"#;
        assert!(matches!(
            single_cause(scxml),
            ScriptEngineCauseKind::GlobalScript
        ));
    }

    #[test]
    fn unresolved_external_script_triggers() {
        // parse_string has no base_dir, so the external src cannot be
        // loaded; the analyzer surfaces the document fact via the
        // `has_unresolved_external_script` model field.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <script src="unresolvable.js"/>
            <state id="s"/>
        </scxml>"#;
        let model = parse(scxml);
        assert!(model.has_unresolved_external_script);
        let causes = analyze(&model);
        assert!(causes
            .iter()
            .any(|c| matches!(c.kind, ScriptEngineCauseKind::UnresolvedExternalScript)));
    }

    #[test]
    fn transition_guard_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><transition event="e" cond="1 == 1" target="s"/></state>
        </scxml>"#;
        assert!(matches!(
            single_cause(scxml),
            ScriptEngineCauseKind::TransitionGuard { source_state } if source_state == "s"
        ));
    }

    #[test]
    fn send_namelist_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><send event="e" namelist="a b"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::SendNamelist { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn send_param_expr_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry>
                <send event="e"><param name="p" expr="1 + 2"/></send>
            </onentry></state>
        </scxml>"#;
        contains_cause(scxml, |c| {
            matches!(
                c,
                ScriptEngineCauseKind::SendParamExpr { param_name, .. } if param_name == "p"
            )
        });
    }

    /// A `<send>` whose inline `<content>` is `content`, in a document of
    /// `datamodel`; under ECMAScript it declares `<data id="x"/>` and
    /// initializes nothing.
    fn send_content_document(datamodel: &str, content: &str) -> String {
        let declarations = if datamodel == "ecmascript" {
            r#"<datamodel><data id="x"/></datamodel>"#
        } else {
            ""
        };
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
                      datamodel="{datamodel}">
                {declarations}
                <state id="s"><onentry>
                    <send event="e"><content>{content}</content></send>
                </onentry></state>
            </scxml>"#
        )
    }

    /// §scxml-B-2-8-1: inline text that reads as an expression of the document
    /// is evaluated when the send runs, so the machine carries the engine for
    /// it, and for nothing else here.
    #[test]
    fn send_content_expression_triggers() {
        for content in ["1 + 1", "x", "[x, 2]"] {
            let kind = single_cause(&send_content_document("ecmascript", content));
            assert!(
                matches!(
                    &kind,
                    ScriptEngineCauseKind::SendContentExpr { state_id } if state_id == "s"
                ),
                "{content}: {kind:?}"
            );
            assert_eq!(kind.to_wire().kind, "send-content-expr");
        }
    }

    /// A literal is the value it denotes, XML travels as written, and text
    /// that is no expression of the document is the string it spells: none of
    /// them is evaluated, so none costs an engine, and the reading of
    /// `<content>21</content>` cannot follow from what else the document
    /// holds.
    #[test]
    fn send_content_that_is_fixed_does_not_trigger() {
        for content in [
            "21",
            "-1.5",
            "'hi'",
            "{\"k\": [1, true, null]}",
            "two  words",
            "y + 1",
            "<a>1</a>",
        ] {
            let model = parse(&send_content_document("ecmascript", content));
            assert!(
                !model.needs_script_engine,
                "{content}: {:?}",
                model.script_engine_causes
            );
        }
    }

    /// With no value expression language the text is the value, whatever it
    /// spells.
    #[test]
    fn send_content_under_null_datamodel_does_not_trigger() {
        for content in ["1 + 1", "x"] {
            let model = parse(&send_content_document("null", content));
            assert!(
                !model.needs_script_engine,
                "{content}: {:?}",
                model.script_engine_causes
            );
        }
    }

    #[test]
    fn send_dynamic_attr_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><send eventexpr="'e'"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::SendDynamicAttr { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn if_condition_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><if cond="1 == 1"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::IfCondition { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn elseif_condition_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry>
                <if cond="In('s')"><elseif cond="1 == 1"/></if>
            </onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::ElseIfCondition { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn assign_action_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><assign location="x" expr="1"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::AssignAction { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn log_expr_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><log expr="1"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::LogExpr { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn inline_script_action_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><script>var y = 2;</script></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::InlineScriptAction { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn native_action_is_not_a_script_engine_cause() {
        // §scxml-G-7: a `<sce:action>` Custom Action Element dispatches
        // to a host trait method; it never needs a runtime engine even with
        // typed-payload arguments. The whole document must analyze clean.
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s">
            <state id="s">
                <transition event="e" target="s">
                    <sce:action name="do_effect" effect="notice">
                        <sce:arg expr="_event.data.payload"/>
                    </sce:action>
                </transition>
            </state>
        </scxml>"#;
        let model = parse(scxml);
        // Guard against a false positive: a *dropped* action also yields no
        // causes. Assert the action actually parsed onto the transition.
        let trans = &model.states.get("s").unwrap().transitions[0];
        assert_eq!(trans.actions.len(), 1, "the <sce:action> must parse");
        assert_eq!(trans.actions[0].action_type, "native_action");
        let causes = analyze(&model);
        assert!(
            causes.is_empty(),
            "<sce:action> must not require a script engine, got {:?}",
            causes,
        );
        assert!(!requires_script_engine(&model));
    }

    #[test]
    fn cancel_expr_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><cancel sendidexpr="'id'"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::CancelExpr { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn foreach_action_triggers() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s"><onentry><foreach array="xs" item="x"/></onentry></state>
        </scxml>"#;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::ForeachAction { state_id } if state_id == "s"),
        );
    }

    #[test]
    fn hybrid_invoke_triggers() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke id="h1" srcexpr="'child.scxml'"/>
            </state>
        </scxml>"##;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::HybridInvoke { invoke_id } if invoke_id == "h1"),
        );
    }

    #[test]
    fn static_invoke_namelist_triggers() {
        // Uses `content` inline SCXML to avoid filesystem resolution in
        // parse_string. Namelist is the cause under test.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <datamodel><data id="a"/></datamodel>
            <state id="s">
                <invoke id="i1" namelist="a">
                    <content><scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c"><state id="c"/></scxml></content>
                </invoke>
            </state>
        </scxml>"##;
        contains_cause(scxml, |c| {
            matches!(
                c,
                ScriptEngineCauseKind::StaticInvokeNamelist { invoke_id } if invoke_id == "i1"
            )
        });
    }

    #[test]
    fn mesh_rpc_srcexpr_triggers() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke id="m1" type="sce:mesh-rpc" srcexpr="'#motor'">
                    <param name="_mesh_event" expr="'service.request.ping'"/>
                </invoke>
            </state>
        </scxml>"##;
        contains_cause(scxml, |c| {
            matches!(
                c,
                ScriptEngineCauseKind::MeshRpcSrcExpr { invoke_id } if invoke_id == "m1"
            )
        });
    }

    #[test]
    fn mesh_rpc_request_expr_triggers() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s">
                <invoke id="m1" type="sce:mesh-rpc" src="#motor">
                    <param name="_mesh_event" expr="'service.request.ping'"/>
                    <param name="speed" expr="1 + 1"/>
                </invoke>
            </state>
        </scxml>"##;
        contains_cause(scxml, |c| {
            matches!(
                c,
                ScriptEngineCauseKind::MeshRpcRequestExpr { invoke_id } if invoke_id == "m1"
            )
        });
    }

    #[test]
    fn donedata_param_triggers() {
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s" initial="f"><final id="f"><donedata><param name="x" expr="1"/></donedata></final></state>
        </scxml>"##;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::DonedataParam { state_id } if state_id == "f"),
        );
    }

    #[test]
    fn donedata_content_expression_triggers() {
        // §scxml-5.5: `<content expr="...">` MUST be evaluated against the
        // datamodel — so the script engine is required.
        let scxml = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
            <state id="s" initial="f"><final id="f"><donedata><content expr="1"/></donedata></final></state>
        </scxml>"##;
        contains_cause(
            scxml,
            |c| matches!(c, ScriptEngineCauseKind::DonedataContent { state_id } if state_id == "f"),
        );
    }

    /// §scxml-5.5 + `datamodel="null"`: inline text is the same construct
    /// under the Null data model, read by the one reading, which finds no
    /// expression in it since the model has none: the XML as written or the
    /// space-normalized string, finished at build time, so no script engine.
    /// This is the native-only path (`cpp:` / `kt:` documents, tc8-harness
    /// verdict payloads). Text an ECMAScript document would evaluate is a
    /// string here.
    #[test]
    fn donedata_content_inline_text_under_null_does_not_trigger() {
        for content in [
            "{\"verdict\":\"pass\"}",
            "1 + 1",
            "<books xmlns=\"\"><book title=\"x\"/></books>",
        ] {
            let scxml = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="s">
                    <state id="s" initial="f">
                        <final id="f"><donedata><content>{content}</content></donedata></final>
                    </state>
                </scxml>"#
            );
            let model = parse(&scxml);
            assert!(
                matches!(
                    model.states["f"]
                        .donedata
                        .as_ref()
                        .map(|done| &done.content),
                    Some(DoneDataContent::InlineText(_))
                ),
                "{content}: inline text under the null datamodel is the inline form"
            );
            let causes = analyze(&model);
            assert!(
                causes.is_empty(),
                "{content}: inline <content> under the null datamodel must not force a \
                 script engine, got {causes:?}"
            );
            assert!(!requires_script_engine(&model));
            assert!(
                model.holds_done_data_outside_engine(),
                "{content}: a machine with no engine holds its done data itself"
            );
        }
    }

    /// A `<final>` whose `<donedata>` holds the inline `<content>` `content`, in
    /// an ECMAScript document that declares `<data id="x"/>` and initializes
    /// nothing.
    fn donedata_content_document(content: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
                      datamodel="ecmascript">
                <datamodel><data id="x"/></datamodel>
                <state id="s" initial="f">
                    <final id="f"><donedata><content>{content}</content></donedata></final>
                </state>
            </scxml>"#
        )
    }

    /// §scxml-B-2-8-1: inline text that reads as an expression of the document
    /// is evaluated as the final is entered, so the machine carries the engine
    /// for it, and for nothing else here.
    #[test]
    fn donedata_content_expression_text_triggers() {
        for content in ["1 + 1", "x", "[x, 2]"] {
            let kind = single_cause(&donedata_content_document(content));
            assert!(
                matches!(
                    &kind,
                    ScriptEngineCauseKind::DonedataContent { state_id } if state_id == "f"
                ),
                "{content}: {kind:?}"
            );
            assert_eq!(kind.to_wire().kind, "donedata-content");
        }
    }

    /// A literal is the value it denotes, XML travels as written, and text
    /// that is no expression of the document is the string it spells: the
    /// reading a `<send>`'s inline `<content>` takes, finished at build time,
    /// so none of them costs an engine. W3C test529's `21` and test294's
    /// `'foo'` are among them.
    #[test]
    fn donedata_content_that_is_fixed_does_not_trigger() {
        for content in [
            "21",
            "'foo'",
            "{\"k\": [1, true, null]}",
            "two  words",
            "y + 1",
            "<books xmlns=\"\"><book title=\"x\"/></books>",
        ] {
            let model = parse(&donedata_content_document(content));
            assert!(
                !model.needs_script_engine,
                "{content}: {:?}",
                model.script_engine_causes
            );
            assert!(
                model.holds_done_data_outside_engine(),
                "{content}: a machine with no engine holds its done data itself"
            );
        }
    }

    #[test]
    fn requires_script_engine_is_analyze_is_not_empty() {
        // `requires_script_engine` is a one-line wrapper over
        // `!analyze(model).is_empty()`. Pin the wrapper contract so that
        // a future optimisation that reintroduces a divergent fast path
        // fails here.
        let docs: &[(&str, bool)] = &[
            (
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"><state id="s"/></scxml>"#,
                false,
            ),
            (
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"><state id="s"><onentry><log expr="1"/></onentry></state></scxml>"#,
                true,
            ),
        ];
        for (scxml, expected) in docs {
            let model = parse(scxml);
            assert_eq!(
                requires_script_engine(&model),
                !analyze(&model).is_empty(),
                "requires_script_engine diverged from analyze for {scxml}",
            );
            assert_eq!(
                requires_script_engine(&model),
                *expected,
                "unexpected flag for {scxml}"
            );
        }
    }

    /// The parser stores the cause list on the model in the same statement
    /// that sets the flag, so a machine that needs the engine always names
    /// at least one cause and a pure-static machine names none. A consumer
    /// gating on the flag can therefore always act on the list — and no
    /// later pass can leave the two disagreeing, because neither is
    /// recomputed.
    #[test]
    fn model_flag_agrees_with_stored_causes() {
        let docs: &[&str] = &[
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"><state id="s"/></scxml>"#,
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"><state id="s"><onentry><log expr="1"/></onentry></state></scxml>"#,
        ];
        for scxml in docs {
            let model = parse(scxml);
            assert_eq!(
                model.needs_script_engine,
                !model.script_engine_causes.is_empty(),
                "stored flag and stored causes disagree for {scxml}",
            );
            assert_eq!(
                model.script_engine_causes,
                analyze(&model),
                "stored causes diverged from the analyzer for {scxml}",
            );
        }
    }

    /// Every cause projects to a non-empty, stable kebab-case wire token.
    /// `to_wire` is an exhaustive match, so a new variant cannot reach the
    /// manifest without one being chosen — this pins the token *shape*,
    /// which is what a consumer dispatches on.
    #[test]
    fn wire_kinds_are_kebab_case_tokens() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
                              datamodel="ecmascript">
              <datamodel><data id="v" expr="0"/></datamodel>
              <state id="s">
                <onentry><log expr="1"/><assign location="v" expr="1"/></onentry>
                <transition event="e" cond="v === 1" target="t"/>
              </state>
              <state id="t"/>
            </scxml>"#;
        let model = parse(scxml);
        let causes: Vec<ScriptEngineCauseRecord> = model
            .script_engine_causes
            .iter()
            .map(|c| c.to_wire())
            .collect();
        assert!(!causes.is_empty(), "fixture must need the script engine");
        for c in &causes {
            assert!(
                !c.kind.is_empty() && c.kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'),
                "wire kind must be a kebab-case token: {:?}",
                c.kind
            );
        }
        // The transition guard is anchored on its owning state, which is
        // what lets a build gate point at a line of SCXML.
        let guard = causes
            .iter()
            .find(|c| c.kind == "transition-guard")
            .expect("guard cause");
        assert_eq!(guard.state.as_deref(), Some("s"));
    }

    /// A cause must point at source. `needs_script_engine` fails a
    /// pure-static build; the record is what tells the author where to
    /// look, so an unanchored cause is only half a report. Every cause
    /// with an element to blame carries that element's own line — the same
    /// anchor a diagnostic on it would carry.
    #[test]
    fn causes_are_anchored_on_their_source() {
        let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s"
                              datamodel="ecmascript">
              <datamodel><data id="v" expr="0"/></datamodel>
              <state id="s">
                <transition event="e" cond="v === 1" target="t"/>
              </state>
              <state id="t"/>
            </scxml>"#;
        let model = parse(scxml);
        for cause in &model.script_engine_causes {
            let loc = cause
                .location
                .as_ref()
                .unwrap_or_else(|| panic!("cause has no source anchor: {:?}", cause.kind));
            assert!(
                loc.line.is_some(),
                "cause anchor carries no line: {:?}",
                cause
            );
        }
        // The `<data>` and the `<transition>` sit on different lines, so a
        // cause list that anchored everything on the document root would
        // collapse them — pinning distinctness keeps the anchors real.
        let lines: std::collections::BTreeSet<Option<u32>> = model
            .script_engine_causes
            .iter()
            .map(|c| c.location.as_ref().and_then(|l| l.line))
            .collect();
        assert_eq!(
            lines.len(),
            2,
            "each cause must carry its own element's line, got {:?}",
            model.script_engine_causes
        );
    }
}
