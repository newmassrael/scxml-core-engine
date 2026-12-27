// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Model analysis pipeline — ports base.py shared analysis methods.
// Language-agnostic SCXML model enrichment: variable classification,
// feature detection, event prefix matching, internal transition resolution.

use crate::model::*;
use std::path::Path;

/// The analysis as a unit test of the core asks it: of a machine to which the
/// generator adds no member beside its templates. What it adds is spelled by the
/// printers, which stand above this crate.
#[cfg(test)]
pub(crate) fn analyze(model: &mut SCXMLModel, scxml_path: &str) {
    analyze_with(model, scxml_path, &|_, _| Default::default());
}

/// Whether a machine can be generated, asked as [`analyze`] is.
#[cfg(test)]
fn can_generate_static(
    model: &SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    can_generate_static_with(model, diag_label, &|_, _| Default::default())
}

/// Run the full analysis pipeline on a parsed model. `emitted` answers which
/// members the generator adds to the machine beside its templates, since no
/// variable's reader may take the name of one; the generator's own answer is
/// what `analyze` hands in.
pub fn analyze_with(
    model: &mut SCXMLModel,
    scxml_path: &str,
    emitted: crate::reader_names::EmittedMembers<'_>,
) {
    classify_variables(model, emitted);
    analyze_model_features(model);
    stamp_wildcard_descriptors(model);
    add_system_events(model);
    compute_external_ingress_events(model);
    compute_typed_inject_events(model);
    build_prefix_matching(model);

    // A delayed BasicHTTP send waits in the queue a delayed host-served send
    // does, so the storage for its request is owed whether or not the build
    // declared a host processor — the declaration is what re-derives this for
    // a host-served send once it moves the flags. The clauses are cited where
    // the answer is derived, in `record_delayed_host_sends`.
    crate::host_processor_analyzer::record_delayed_host_sends(model, false);

    // SCE_MESH.md §9.6 codegen-shape seam. Initial value from SCXML-only
    // state — `is_remote_invoke_target` is still false here because this
    // pipeline stage has not yet read deploy.yaml. The mesh-inject stage
    // (`inject_partition_context_for`) recomputes the derived flag after
    // populating `is_remote_invoke_target` from `scxml_remote_inbound_peers`.
    // The value set here is what pure-SCXML consumers (conformance harness,
    // WASM online codegen without deploy) observe; deploy.yaml-aware builds
    // override it with the two-input flag. Single source of truth for the
    // "emit ParentStateMachine template" condition consumed by
    // state_machine.jinja2 / process_transition.jinja2 /
    // entry_exit_actions.jinja2 / actions/send.jinja2.
    model.needs_parent_template = model.has_parent_communication && !model.is_remote_invoke_target;

    // Which entry point a host must drive this machine with. Derived from the
    // one method that owns the union so the manifest's answer and the constant
    // the policy emits cannot disagree — the templates read the field, the
    // manifest reads the method, and both come from the same three terms.
    model.needs_tick_driving = model.needs_event_scheduler_driving();

    // Whether the machine sends to its parent session — the manifest's
    // `needs_parent`, from the one analyzer both read, so the constant a
    // host's root-start policy asks and the manifest cannot disagree.
    model.needs_parent = crate::parent_send_analyzer::needs_parent(model);

    // The open questions a `<send>`'s computed route rests on, written onto
    // the send from the one reading the manifest's `computed_routes`
    // publishes, for the backend that carries them.
    crate::computed_route_analyzer::annotate(model);

    // §scxml-6.4.1: an invoke's generated id is written to `idlocation` the
    // same way a sendid is; the `<send>` half is set in `analyze_action`.
    if model.states.values().any(|state| {
        state
            .invokes
            .iter()
            .any(|invoke| !invoke.base().idlocation.is_empty())
    }) {
        model.needs_idlocation_store = true;
    }

    // Named Context: set needs_nonstatic_method
    model.needs_nonstatic_method = model.needs_script_engine
        || model.has_scxml_invoke()
        || model.has_parent_communication
        || model.has_parallel_states
        || model.uses_in_predicate
        || !model.context_objects.is_empty()
        // §scxml-G-7: a native `<sce:action>` calls through the policy's own
        // `actions_` member, so the C++ entry/exit block lambdas have to
        // capture `this` to reach it.
        || crate::forge::native_action::document_has_native_actions(model)
        // §scxml-5.2: so do a `sce-static` variable's members.
        || model.datamodel == crate::model::Datamodel::SceStatic;

    // `executeEntryActions` must be non-static whenever its switch body
    // emits a reference to `this` or requires engine-bound state that the
    // static form cannot reach. The set is derived rather than hand-maintained
    // in the template's conditional — new `this`-bearing features add one
    // clause here instead of threading another negation into a fragile
    // multi-line `{% if not A and not B and ... %}`.
    model.execute_entry_actions_needs_this = model.needs_script_engine
        || model.has_scxml_invoke()
        || model.has_mesh_rpc_invoke()
        // §scxml-G-7: a native `<sce:action>` in an `<onentry>` block calls
        // through the policy's own `actions_` member, which a static method
        // cannot reach. This is exactly the clause this derivation exists for
        // — the alternative is another negation threaded into the template's
        // conditional, where the next feature would forget it.
        || crate::forge::native_action::document_has_native_actions(model)
        // §scxml-6.4.1: the unsupported-type entry chain defers into
        // `pendingInvokes_` and stamps the invoke id from `this`.
        || model.has_unsupported_invoke()
        || model.has_parent_communication
        || model.needs_event_scheduler.unwrap_or(false)
        || model.has_parallel_states
        || !model.context_objects.is_empty()
        // §scxml-5.2: a `sce-static` variable is a member of the policy that
        // the block's lowered statements read and write, and the `In()`
        // predicate reads the active configuration the policy holds.
        || model.datamodel == crate::model::Datamodel::SceStatic
        || model.uses_in_predicate;

    // Rust-specific analysis
    resolve_internal_transitions(model);

    // Trust-boundary surface — must run LAST: the concrete-variant
    // intersection reads the FINAL `model.events` (post
    // `build_prefix_matching`), so a prefix/wildcard descriptor never
    // survives into the forgeable set.
    compute_externally_drivable_events(model);

    model.scxml_base_path = compute_scxml_base_path(scxml_path);
}

/// First non-whitespace character of `s`, or `None` if `s` is empty or
/// contains only whitespace. Mirrors cpp's
/// `content.find_first_not_of(" \t\r\n")` pattern in
/// `DataModelInitHelper::initializeVariable` and `LuaEngine::setCurrentEvent`.
fn first_non_ws(s: &str) -> Option<char> {
    s.chars().find(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
}

/// §scxml-5.3: Classify datamodel variables by type.
///
/// `needs_script_engine` is not set here — it is derived for the whole
/// model by [`crate::script_engine_analyzer`] at the end of parse.
/// Every variable with a non-empty initializer contributes a
/// [`crate::script_engine_analyzer::ScriptEngineCauseKind::DatamodelVariableInit`]
/// cause, which is a superset of the non-literal case this function used
/// to flag individually.
///
/// The answer decides one thing only — which typed read accessor the
/// backends emit for this variable (`read_int` / `read_string` /
/// `read_bool` / `read_json`, or none for `runtime`). It does not reach
/// initialization: a `<data>` that carries `expr` or `content` is initialized by
/// evaluating that text whatever the type says, and `runtime` names the
/// remaining case, the declaration with nothing to evaluate.
fn classify_variables(model: &mut SCXMLModel, emitted: crate::reader_names::EmittedMembers<'_>) {
    for var in &mut model.variables {
        var.var_type = declared_type(&var.expr).to_string();
    }
    // A state-scoped `<data>` is classified by the same rule, because it is
    // the same kind of declaration into the same place: §scxml-5.3's data
    // model is one flat set of names for the whole document, and a
    // `<datamodel>` under a `<state>` populates that set rather than a scope
    // of its own. The generated initialization already writes it into the
    // session under its bare id; the only thing that used to differ was that
    // nothing read it back.
    for state in model.states.values_mut() {
        for var in &mut state.datamodel {
            var.var_type = declared_type(&var.expr).to_string();
        }
    }
    let mut unreadable = Vec::new();
    let candidates = readable_variables(model, &mut unreadable);
    model.readable_variables =
        crate::reader_names::assign(candidates, model, &mut unreadable, emitted);
    model.unreadable_variables = unreadable;
}

/// §scxml-5.3: the `<data>` declarations a typed read accessor is emitted
/// for — one entry per name, whichever depth the name was declared at.
///
/// The list exists because the answer takes both halves of the document
/// into account and the six backends must not each work that out for
/// themselves: a name declared at both depths is one variable, so an
/// emitter walking the two lists in turn would define the same accessor
/// twice and the generated code would not compile. W3C's own corpus writes
/// that shape — tests 240 and 241 declare `Var1` at the document level and
/// again inside a state, which is the point they are making about binding.
///
/// A name whose declarations disagree about type gets no accessor. That is
/// the same rule the classifier applies to `c ? 'a' : 7`, and for the same
/// reason: an accessor's type is a claim about what the document declares,
/// and a document that declares two things has not made one.
///
/// A `json` declaration additionally needs a name the reader can pronounce —
/// see [`reachable_as_an_expression`].
///
/// Each name refused here is recorded in `unreadable`, with why: a typed
/// declaration that yields no reader is otherwise indistinguishable, from the
/// host's side, from one the generator forgot. What survives is a candidate;
/// [`crate::reader_names::assign`] still has to give it a name in every
/// backend.
///
/// Empty under `datamodel="sce-static"`: an accessor reads the value a script
/// engine holds, and that model has no engine — its variables are fields of
/// the generated machine, read directly (docs/SCE_ACCEPTED_SUBSET.md §2.15).
fn readable_variables(
    model: &SCXMLModel,
    unreadable: &mut Vec<crate::reader_names::UnreadableVariable>,
) -> Vec<Variable> {
    use crate::reader_names::{UnreadableReason, UnreadableVariable};
    let refuse = |var: &Variable, reason| UnreadableVariable {
        var: var.id.clone(),
        reason,
        language: None,
        spelling: None,
        with: None,
        location: var.source_location.clone(),
    };
    const TYPED: [&str; 4] = ["int", "string", "bool", "json"];

    if model.datamodel == crate::model::Datamodel::SceStatic {
        return Vec::new();
    }

    let declarations = model
        .variables
        .iter()
        .chain(model.states.values().flat_map(|s| s.datamodel.iter()));

    // Insertion order is the emission order, and it is deterministic:
    // document-level declarations in source order, then state-scoped ones in
    // the `BTreeMap`'s key order. A generated file whose accessor order moved
    // with a hash seed would fail `regen-reproduces` on every second run.
    let mut order: Vec<&Variable> = Vec::new();
    let mut disagreed: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut unpronounceable: Vec<&Variable> = Vec::new();

    for var in declarations {
        if !TYPED.contains(&var.var_type.as_str()) {
            // An untyped declaration of a name declared typed elsewhere is
            // not a disagreement: `runtime` is the absence of a claim, not a
            // competing one.
            continue;
        }
        if var.var_type == "json" && !reachable_as_an_expression(&var.id) {
            if !unpronounceable.iter().any(|seen| seen.id == var.id) {
                unpronounceable.push(var);
            }
            continue;
        }
        match order.iter().find(|seen| seen.id == var.id) {
            Some(seen) if seen.var_type == var.var_type => {}
            Some(_) => {
                disagreed.insert(var.id.as_str());
            }
            None => order.push(var),
        }
    }

    // Refused only when no other declaration of the name made it readable.
    for var in unpronounceable {
        if !order.iter().any(|seen| seen.id == var.id) {
            unreadable.push(refuse(var, UnreadableReason::NotAnExpression));
        }
    }
    let mut candidates = Vec::new();
    for var in order {
        if disagreed.contains(var.id.as_str()) {
            unreadable.push(refuse(var, UnreadableReason::TypeDisagreement));
        } else {
            candidates.push(var.clone());
        }
    }
    candidates
}

/// Whether a `<data>` name can be written into an ECMAScript expression and
/// still denote that variable.
///
/// Only the `json` reader needs this, and it needs it because of how it
/// reads. The other three fetch the variable by name through the engine's
/// variable API, where the name is a key and any text does; `json` asks the
/// engine to serialize the value with its own `JSON.stringify`, which means
/// naming the variable inside an expression. `<data id>` is an XML id, so
/// `screen-rules` is a legal declaration — and `JSON.stringify(screen-rules)`
/// is a subtraction. A reader emitted for that name would answer with
/// something the document never held rather than refuse.
///
/// The question is put to the same front end that classifies the initializer,
/// which is the point: a hand-rolled character test for "does this look like
/// an identifier" is the exact mistake this axis already made once with
/// quotes, one layer up.
///
/// Refusing here rather than in the emitters is what keeps the six backends
/// answering alike. C11 reads its datamodel straight off the `lua_State` by
/// name and could pronounce `screen-rules` perfectly well; letting it do so
/// would make an accessor's existence depend on which backend a deployment
/// generated.
fn reachable_as_an_expression(id: &str) -> bool {
    matches!(
        crate::ecmascript::parser::parse_expression(id),
        Ok(crate::ecmascript::Expr {
            kind: crate::ecmascript::ExprKind::Ident(parsed),
            ..
        }) if parsed == id
    )
}

/// The typed accessor an initializer declares, or `"runtime"` for none.
///
/// This asks the ECMAScript front end what the initializer *is* instead of
/// deciding from the source text's first and last character. The
/// difference is not stylistic: the datamodel this classifies is
/// ECMAScript, where `'a'` and `"a"` are the same string literal, so a
/// check for a leading `"` answers a question about quoting rather than
/// about type. Under it, `<data id="north_star" expr="'…'"/>` — the shape
/// the AI-loop example uses for every one of its editable strategy strings
/// — declared no type, and so reached consumers with no accessor at all.
///
/// Reading the AST also settles the cases a character test can only get
/// wrong by accident: `'42'` is a string and not an integer, `0x1f` and
/// `1e3` are integers and not opaque text, and a string carrying an escape
/// is one literal rather than a shape with a suspicious interior.
fn declared_type(expr: &str) -> &'static str {
    const RUNTIME: &str = "runtime";
    if expr.trim().is_empty() {
        return RUNTIME;
    }
    // A parse failure is not this function's finding. The emitter parses
    // the same text and raises `ExprError` against the document, naming
    // the construct; classifying loudly here would report it twice and
    // from the place least able to say where it came from.
    let Ok(parsed) = crate::ecmascript::parser::parse_expression(expr) else {
        return RUNTIME;
    };
    literal_type(&parsed).unwrap_or(RUNTIME)
}

/// The host type of an expression, or `None` when it does not have one.
///
/// A literal answers for itself. Beyond literals this admits exactly the
/// forms whose result type ECMA-262 fixes without computing a value — an
/// initializer whose type would need constant folding to know is left to
/// the engine, because a classifier that folded arithmetic would be a
/// second evaluator disagreeing with the first one at the margins.
fn literal_type(expr: &crate::ecmascript::Expr) -> Option<&'static str> {
    use crate::ecmascript::{BinOp, ExprKind, UnaryOp};

    match &expr.kind {
        ExprKind::Str(_) => Some("string"),
        ExprKind::Bool(_) => Some("bool"),
        ExprKind::Number(spelling) => whole_number(spelling).map(|_| "int"),
        // An array or object literal denotes an array or an object whatever
        // its elements turn out to hold, so this arm admits `[a, b]` on the
        // same grounds as `[1, 2]` — the constructor is the literal, and
        // ECMA-262 fixes what it constructs. That is the same test the
        // arithmetic arms fail: `1 + 2` needs its value computed before its
        // type is known, while `[x]` is an Array before anything is
        // evaluated.
        //
        // Both spellings answer `json` rather than `array` and `object`
        // separately, because the reader they select is one reader. It hands
        // the value over as the text the engine's own `JSON.stringify`
        // produces, and that serializer is where the array/object
        // distinction is already carried — in the first character of the
        // answer. Splitting the type here would name a difference no host
        // signature could express: every backend returns the same string.
        ExprKind::Array(_) | ExprKind::Object(_) => Some("json"),
        // `-7` is not a numeric literal in ECMAScript — it is negation
        // applied to `7` — and the previous classifier's `strip_prefix('-')`
        // was that fact spelled as string surgery. `+7` reaches the same
        // value by the same shape and is admitted with it.
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Pos,
            operand,
        } => match &operand.kind {
            ExprKind::Number(spelling) => whole_number(spelling).map(|_| "int"),
            _ => None,
        },
        // ECMA-262 3rd ed. §11.6.1: if either operand of `+` is a String
        // after ToPrimitive, the result is the concatenation. So a string
        // on one side settles the type no matter what the other side turns
        // out to hold at run time — which is why this arm can admit
        // `'Milestone: ' + milestone` while no arm folds `1 + 2`. The
        // asymmetry is ECMAScript's, not a shortcut: `+` is the one
        // operator whose result type a single operand can decide.
        ExprKind::Binary {
            op: BinOp::Add,
            left,
            right,
        } => (literal_type(left) == Some("string") || literal_type(right) == Some("string"))
            .then_some("string"),
        // `c ? a : b` and `a || b` both yield one of two operands, so they
        // have a type exactly when the two agree on one. Which operand wins
        // never has to be decided.
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => agreed_type(consequent, alternate),
        ExprKind::Logical { left, right, .. } => agreed_type(left, right),
        _ => None,
    }
}

/// The type both expressions have, when that is one type.
fn agreed_type(a: &crate::ecmascript::Expr, b: &crate::ecmascript::Expr) -> Option<&'static str> {
    let a = literal_type(a)?;
    (a == literal_type(b)?).then_some(a)
}

/// The value of an ECMAScript numeric literal when it is a whole number an
/// `i64` can hold, otherwise `None`.
///
/// ECMAScript has one number type, so `1.5` and `40` are the same kind of
/// literal to the grammar and only their values differ. The typed accessor
/// set is what draws the line here: `read_int` refuses a fractional value
/// at run time, so declaring one `int` would emit an accessor that answers
/// `None` forever. Such a variable stays `runtime` — visible through the
/// engine like any other, just without a typed reader of its own.
fn whole_number(spelling: &str) -> Option<i64> {
    let radix_body =
        |prefix_len: usize, radix: u32| i64::from_str_radix(&spelling[prefix_len..], radix).ok();
    if let Some(rest) = spelling.get(..2) {
        match rest {
            "0x" | "0X" => return radix_body(2, 16),
            "0b" | "0B" => return radix_body(2, 2),
            "0o" | "0O" => return radix_body(2, 8),
            _ => {}
        }
    }
    if let Ok(i) = spelling.parse::<i64>() {
        return Some(i);
    }
    // `1e3` and `40.0` denote whole numbers by a spelling `i64` will not
    // read directly; `1.5` and `1e400` do not denote one at all.
    let d = spelling.parse::<f64>().ok()?;
    (d.fract() == 0.0 && d >= i64::MIN as f64 && d <= i64::MAX as f64).then_some(d as i64)
}

/// Analyze model and set feature flags.
fn analyze_model_features(model: &mut SCXMLModel) {
    // Always true: every state machine needs transition handling
    model.needs_transition_helper = Some(true);
    model.needs_event_type_helper = Some(false);
    model.needs_assign_helper = Some(false);
    model.needs_foreach = Some(false);
    model.needs_guard_helper = Some(false);
    model.needs_send_helper = Some(false);
    model.needs_event_data_helper = Some(false);
    model.needs_donedata_helper = Some(false);
    model.needs_namelist_helper = Some(false);
    model.needs_dom_helper = Some(false);

    model.needs_event_name = false;
    model.needs_event_data = false;
    model.needs_event_type = false;
    model.needs_event_sendid = false;
    model.needs_event_origin = false;
    model.needs_event_origintype = false;
    model.needs_event_invokeid = false;

    // Temporarily take the states and the histories out of model to avoid a
    // borrow conflict: analyze_action needs &mut model (for events/flags) but
    // never accesses model.states or model.history_states.
    let states = std::mem::take(&mut model.states);
    let histories = std::mem::take(&mut model.history_states);
    if states
        .values()
        .flat_map(|state| &state.transitions)
        .any(|trans| !trans.cond.is_empty())
    {
        model.needs_guard_helper = Some(true);
    }
    // §scxml-3.11: every block of executable content, the `<initial>`'s and
    // each `<history>`'s default transition's included.
    for block in crate::model::content_blocks(&states, &histories) {
        for action in block.actions() {
            analyze_action(action, model);
        }
    }
    model.states = states;
    model.history_states = histories;

    // §scxml-5.2: Analyze document-level global scripts
    // Same pattern: take out to avoid borrow conflict with analyze_action(&mut model)
    let global_scripts = std::mem::take(&mut model.global_scripts);
    for action in &global_scripts {
        analyze_action(action, model);
    }
    model.global_scripts = global_scripts;

    // Script engine implies full event metadata
    if model.needs_script_engine {
        apply_script_engine_implications(model);
    }

    // Donedata detection
    for state in model.states.values() {
        if state.is_final && state.donedata.is_some() {
            model.needs_donedata_helper = Some(true);
            model.events.insert("error.execution".to_string());
            break;
        }
    }

    // SCE Protocol-Synthesis RFC §synth-5-E sample-callback codegen wire-up: collect the
    // unique set of forge link names referenced by any
    // `<sce:on-sample link="X" .../>` block across all states.
    // Empty for documents without sample subscriptions; non-empty
    // drives the Rust state_machine template's per-link delivery
    // method emission. Sorted via BTreeSet so codegen output is
    // deterministic across runs.
    //
    // The event-name side of the same iteration registers each
    // `<sce:on-sample event="Y">` value into `model.events` so
    // backends emitting an enum + per-name dispatch (C11
    // `<machine>_event_t`) include the on-sample-only events
    // even when the SCXML lacks a `<transition event="Y">`
    // declaration locally — without this, the W2 C11 codegen's
    // `WATCHER_EVENT_SCOUT_TICK` reference would fail to compile
    // for documents that subscribe but don't react in the same
    // file. Rust's by-name lookup tolerates absence (silent
    // drop), but registering uniformly keeps the two backends
    // semantically aligned.
    for state in model.states.values() {
        for block in &state.on_sample_blocks {
            model.on_sample_links.insert(block.link.clone());
            model.events.insert(block.event.clone());
        }
    }

    // §scxml-B-2 (test557): inline `<data>` content whose first
    // non-whitespace character is `<` triggers the host-side XML DOM
    // helper. Mirrors cpp `DataModelInitHelper::initializeVariable`
    // first-char check (sce/src/common/DataModelInitHelper.cpp:103).
    // Both top-level (`model.variables`) and state-local datamodel
    // entries are inspected. The `<data src="...">` path defers content
    // detection to the template (the file is read by the
    // `read_data_src` filter at codegen time and the same first-char
    // check fires there); this analyzer pass only handles inline
    // content because every src=XML fixture in the current corpus
    // (test557) also carries an inline `<` sibling that triggers here.
    let needs_dom_from_inline = model
        .variables
        .iter()
        .any(|v| first_non_ws(&v.content) == Some('<'))
        || model.states.values().any(|state| {
            state
                .datamodel
                .iter()
                .any(|v| first_non_ws(&v.content) == Some('<'))
        });
    if needs_dom_from_inline {
        model.needs_dom_helper = Some(true);
    }

    // §scxml-6.4.1: an `<invoke namelist="...">` reads the invoking
    // session's locations through the same helper a `<send namelist>`
    // does, so it needs the same declaration.
    //
    // The flag was set from `<send>` alone, and the C++ include that
    // gates on it therefore arrived only in documents that also sent
    // something. Every W3C IRP test with an invoke namelist (240, 241,
    // 244, 245) opens with `<send event="timeout" delay="2s"/>`, so all
    // four carried the include for an unrelated reason and the emitted
    // code compiled by coincidence — a document with an invoke namelist
    // and no `<send>` at all named `::SCE::NamelistHelper` with no
    // header declaring it. That is the same defect
    // [`SCXMLModel::needs_donedata_helper`] records for W3C 179, two
    // helpers over.
    if model.has_invoke_namelist() {
        model.needs_namelist_helper = Some(true);
    }

    // Donedata-param/content and child-invoke `needs_script_engine`
    // propagation used to flip the flag a second time here; both cases
    // are now folded into [`crate::script_engine_analyzer`]
    // ([`crate::script_engine_analyzer::NeedsScriptEngineCause::DonedataParam`] /
    // [`crate::script_engine_analyzer::NeedsScriptEngineCause::DonedataContent`] /
    // [`crate::script_engine_analyzer::NeedsScriptEngineCause::ChildInvokeNeedsScriptEngine`])
    // and applied during parse. `apply_script_engine_implications` above
    // has already fired once if the flag is set, so the downstream event
    // metadata is consistent with the pre-refactor behaviour.
}

fn apply_script_engine_implications(model: &mut SCXMLModel) {
    model.needs_event_name = true;
    model.needs_event_data = true;
    model.needs_event_type = true;
    model.needs_event_sendid = true;
    model.needs_event_origin = true;
    model.needs_event_origintype = true;
    model.needs_event_invokeid = true;
    // §scxml-B-2-8-1: which reading an arriving `_event.data` gets is decided
    // by the PAYLOAD, at run time, and a host may hand any scripted machine an
    // XML document. The other flips of `needs_dom_helper` are build-time facts
    // about the document — an XML `<data>` body, an XML `<send><content>`
    // literal — and none of them can see that, so a machine whose own text
    // never mentions `<` shipped without the DOM helper and answered a
    // space-normalized string where its six siblings answered a DOM.
    //
    // Sits with `needs_event_data` above rather than beside the inline scan
    // below, because it is the same claim: this machine can be handed event
    // data, so it owes that data every reading the clause names. The cost is
    // paid only by machines that already carry a script engine, which is the
    // only kind that can read the field at all.
    model.needs_dom_helper = Some(true);
    model.events.insert("error.execution".to_string());
    model.needs_event_type_helper = Some(true);
    model.needs_assign_helper = Some(true);
    model.needs_foreach = Some(true);
    model.needs_guard_helper = Some(true);
}

/// Check specific string fields of an action for _event.* metadata patterns.
/// Uses direct field inspection instead of Debug format to avoid false positives
/// (e.g., `_event.origin` matching inside `_event.origintype`).
fn check_action_event_fields(action: &Action, model: &mut SCXMLModel) {
    let fields_to_check = [
        &action.expr,
        &action.target,
        &action.targetexpr,
        &action.cond,
        &action.content,
        &action.contentexpr,
        &action.eventexpr,
        &action.namelist,
        &action.typeexpr,
        &action.idlocation,
        &action.answers,
        &action.observed_origin,
        &action.observed_version,
    ];
    for field in &fields_to_check {
        check_event_field(field, model);
    }
    for param in &action.params {
        check_event_field(&param.expr, model);
        check_event_field(&param.location, model);
    }
}

fn check_event_field(field: &str, model: &mut SCXMLModel) {
    if !field.contains("_event.") {
        return;
    }
    if field.contains("_event.sendid") {
        model.needs_event_sendid = true;
    }
    if field.contains("_event.origintype") {
        model.needs_event_origintype = true;
    }
    // Check _event.origin independently: exclude substring matches inside _event.origintype
    if field.contains("_event.origin") {
        // Set origin if field has _event.origin not followed by "type"
        let mut pos = 0;
        while let Some(idx) = field[pos..].find("_event.origin") {
            let abs_idx = pos + idx + "_event.origin".len();
            if abs_idx >= field.len() || !field[abs_idx..].starts_with("type") {
                model.needs_event_origin = true;
                break;
            }
            pos = abs_idx;
        }
    }
    if field.contains("_event.invokeid") {
        model.needs_event_invokeid = true;
    }
    if field.contains("_event.data") {
        model.needs_event_data = true;
    }
    if field.contains("_event.name") {
        model.needs_event_name = true;
    }
    if field.contains("_event.type") {
        model.needs_event_type = true;
    }
}

fn analyze_action(action: &Action, model: &mut SCXMLModel) {
    match action.action_type.as_str() {
        "send" => {
            model.needs_send_helper = Some(true);
            model.events.insert("error.execution".to_string());
            // §scxml-6.2.4: the generated sendid is written to `idlocation`
            // through the `<assign>` path. Under `sce-static` the machine
            // writes it to the variable itself (`Action::native_idlocation`),
            // so no store helper that goes through an engine is wanted. Either
            // way the id is generated when the send runs — one per execution,
            // not one per element — so the machine counts the ids it generates.
            if !action.idlocation.is_empty() {
                if action.id.is_empty() {
                    model.needs_auto_send_id = true;
                }
                if model.datamodel != crate::model::Datamodel::SceStatic {
                    model.needs_idlocation_store = true;
                }
            }
            if !action.params.is_empty() {
                model.needs_event_data_helper = Some(true);
            }
            // Inline `<content>` is evaluated by the same helper
            // `<donedata>` uses, for the same reason and against the same
            // clause: §scxml-B-2 gives the text one reading wherever
            // `<content>` appears, and `evaluateContent` is where that
            // reading becomes a value and its typed carrier. The flag is
            // named for the element it was written for; what it gates is
            // the include, which this needs too. Without it the emitted
            // C++ named `::SCE::DoneDataHelper` with no header declaring
            // it, and W3C 179 stopped compiling. `<content expr>` goes
            // through the same helper (§scxml-5.6.2), so it needs the
            // include as well.
            if !action.content.is_empty() || !action.contentexpr.is_empty() {
                model.needs_donedata_helper = Some(true);
            }
            if !action.delay.is_empty() || !action.delayexpr.is_empty() {
                model.needs_event_scheduler = Some(true);
                // §scxml-6.2.4: what the delayed send carries
                // waits on the entry until it is due, so an entry that cannot
                // hold it must be told to make room.
                if !action.params.is_empty()
                    || !action.namelist.is_empty()
                    || !action.content.is_empty()
                    || !action.contentexpr.is_empty()
                {
                    model.has_delayed_send_payload = true;
                }
            }
            // §scxml-C-1 (test553): namelist evaluation needs the
            // declared-var set so undeclared names trigger error.execution
            // (cpp `NamelistHelper::evaluateNamelist` calls `hasVariable`
            // before reading; lua's silent-nil-for-undeclared semantic is
            // bridged via the same `_scxml_declared` table donedata uses).
            if !action.namelist.is_empty() {
                model.needs_namelist_helper = Some(true);
            }
            // §scxml-B-2 (test561): a `<send><content>` literal whose
            // first non-whitespace character is `<` is delivered to the
            // receiver as an XML DOM object, mirroring cpp
            // `LuaEngine::setCurrentEvent` first-char check
            // (LuaEngine.cpp:1145-1149). The flag gates the host-side DOM
            // helper register call in scriptengine.jinja2 and the XML
            // branch on the event-promotion site.
            if first_non_ws(&action.content) == Some('<') {
                model.needs_dom_helper = Some(true);
            }
            // §scxml-C-2: BasicHTTP send detection
            if action.send_type == "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
                && (action.target.starts_with("http://")
                    || action.target.starts_with("https://")
                    || !action.targetexpr.is_empty())
            {
                model.needs_http_send = true;
                // The *where* beside the *whether*, recorded in the
                // same statement so the two cannot disagree. First
                // send wins: the no_std rejection is about the
                // document using BasicHTTP at all, so the earliest
                // site is the one an author reads first.
                if model.http_send_location.is_none() {
                    model.http_send_location = action.source_location.clone();
                }
            }
            check_action_event_fields(action, model);
        }
        "cancel" => {
            model.needs_event_scheduler = Some(true);
            // §scxml-6.3: a `<cancel>` makes the scheduler's per-entry
            // `send_id` load-bearing, so the Rust backend must keep `SceString`
            // for `StatePolicy::ScheduledSendId` rather than eliding it.
            model.uses_cancel = true;
        }
        "assign" => {
            model.needs_assign_helper = Some(true);
            check_action_event_fields(action, model);
        }
        "log" => {
            check_action_event_fields(action, model);
        }
        "foreach" => {
            model.needs_foreach = Some(true);
            check_action_event_fields(action, model);
            for nested in &action.actions {
                analyze_action(nested, model);
            }
        }
        "if" => {
            if !action.cond.is_empty() {
                model.needs_guard_helper = Some(true);
            }
            check_action_event_fields(action, model);
            // Blocks and the conditions selecting them both come from
            // `Action::nested_blocks`: an `<elseif>` cond can carry
            // `_event.*` metadata just as the branch body can.
            for block in action.nested_blocks() {
                if let Some(cond) = block.cond {
                    check_event_field(cond, model);
                }
                for nested in block.actions {
                    analyze_action(nested, model);
                }
            }
        }
        _ => {}
    }
}

/// §scxml-3.12.1: record, per transition, whether its descriptor set
/// matches every event.
///
/// Runs before every reader of that answer — [`add_system_events`] below,
/// and the C11 and Kotlin templates through
/// [`Transition::matches_any_event`] — so the question is decided once, by
/// [`crate::event_descriptor`], instead of once per reader. A reader that
/// cannot ask answers for itself, and the two templates that did had each
/// written a different list of wildcard spellings.
///
/// Per descriptor, not per attribute: `event="foo *"` carries a wildcard
/// just as `event="*"` does. An eventless transition carries no descriptor
/// at all, so it matches nothing here — it is dispatched on its own pass.
fn stamp_wildcard_descriptors(model: &mut SCXMLModel) {
    for state in model.states.values_mut() {
        for trans in &mut state.transitions {
            trans.matches_any_event = crate::event_descriptor::descriptors(&trans.event)
                .any(|d| d == crate::event_descriptor::EventDescriptor::Any);
        }
    }
}

/// The event-set entry that stands for `event="*"` (§scxml-3.12.1). It is
/// not an event a document raises: every backend's templates give it a member
/// of its own, which an arriving name that no event of the document matches is
/// delivered as (ARCHITECTURE.md, "Event Names at the Door").
pub const WILDCARD_EVENT: &str = "Wildcard";

/// The name that member goes by in a generated name table: the descriptor that
/// asks for it, which no document can write as the name of an event, so a table
/// that maps it to the member cannot be reached by an event of the document's own.
pub const WILDCARD_EVENT_WIRE_NAME: &str = "*";

/// Add system-level events (wildcards, invoke events).
fn add_system_events(model: &mut SCXMLModel) {
    let has_wildcard = model
        .states
        .values()
        .any(|state| state.transitions.iter().any(|t| t.matches_any_event));
    if has_wildcard {
        model.events.insert(WILDCARD_EVENT.to_string());
    }

    // §scxml-6.4: cancelling an invocation raises nothing in the invoking
    // session, so no cancel event belongs to this set — a document that
    // names `cancel.invoke` gets it as one of its own events.
    if model.has_scxml_invoke() {
        model.events.insert("done.invoke".to_string());
        model.events.insert("error.execution".to_string());
    }
    // SCE_MESH.md §9.5: mesh-rpc invokes raise done.invoke.<id> on reply
    // and error.invoke.<id> on timeout or non-Ok status; cancellation
    // erases the correlation entry silently.
    // error.execution (§scxml-6.4.1) is raised when `performMeshInvoke`
    // returns false — i.e. the document was rendered without a
    // TransportRouter installing the mesh-invoke callback. Same error
    // event scxml invokes emit on invocation failure; listing it here
    // keeps the generated `Event::Error_execution` enum value resolvable
    // whether or not the author wrote an explicit handler.
    if model.has_mesh_rpc_invoke() {
        model.events.insert("done.invoke".to_string());
        model.events.insert("error.invoke".to_string());
        model.events.insert("error.execution".to_string());
    }
    // §scxml-6.4.1: an `<invoke>` naming an unsupported processor raises
    // error.execution and nothing else — no session starts, so neither
    // done.invoke can ever follow. Registering the event
    // here keeps `Event::Error_execution` resolvable in the generated enum
    // whether or not the author wrote an explicit handler, exactly as the
    // mesh-rpc arm above does.
    if model.has_unsupported_invoke() {
        model.events.insert("error.execution".to_string());
    }
}

/// Derive the external-ingress event set consumed by transport
/// switchboards (see [`SCXMLModel::external_ingress_events`]). Walks
/// every `<transition event="...">` trigger, splits the W3C SCXML
/// 3.12.1 space-separated descriptor list, and keeps the tokens that
/// are not engine-reserved. Runs before [`build_prefix_matching`] so it
/// reads the authored `transition.event` strings unmodified.
fn compute_external_ingress_events(model: &mut SCXMLModel) {
    let mut ingress = std::collections::BTreeSet::new();
    for state in model.states.values() {
        for transition in &state.transitions {
            for token in transition.event.split_whitespace() {
                if !is_reserved_ingress_event(token) {
                    ingress.insert(token.to_string());
                }
            }
        }
    }
    model.external_ingress_events = ingress;
}

/// Populate [`SCXMLModel::typed_inject_events`] — the per-event
/// typed-inject seam set (see that field's doc). Derived from the shared
/// [`crate::forge::event_schema_check::select_native_typed_guards`]
/// selection so the published set is byte-identical to the events for
/// which codegen emits a `<Machine>Inject::raise_<event>` method. Runs
/// before [`build_prefix_matching`] for the same reason
/// [`compute_external_ingress_events`] does: it reads the authored
/// `transition.event` (the key `imported_event_schemas` is indexed by)
/// before any prefix-matching enrichment. `imported_event_schemas` is
/// already resolved at parse time (the in-memory WASM path leaves it
/// empty, yielding an empty set — the schemaless baseline).
fn compute_typed_inject_events(model: &mut SCXMLModel) {
    model.typed_inject_events = crate::forge::event_schema_check::native_typed_inject_events(model);
}

/// Populate [`SCXMLModel::externally_drivable_events`] — the external
/// forgeability surface (see that field's doc for the full contract):
/// non-reserved `<transition event>` triggers
/// ([`SCXMLModel::external_ingress_events`]), minus the events the machine
/// puts on its own internal queue ([`SCXMLModel::internal_queue_events`]:
/// `<raise>` and a `<send>` to `#_internal`, captured authoritatively at
/// parse time), intersected with the concrete event-variant domain
/// ([`SCXMLModel::events`]).
///
/// Must run AFTER [`build_prefix_matching`] so `model.events` is final:
/// the `events` intersection is what drops a prefix/wildcard descriptor
/// (`foo.*`, `Wildcard`) — none of which is a concrete variant, so none
/// is a forgeable event. `internal_queue_events` comes from the parser
/// rather than a re-walk here precisely because a `<raise>` inside
/// `<finalize>` is held on its invoke, not in the states' blocks a walk of
/// the action tree reads at this stage.
fn compute_externally_drivable_events(model: &mut SCXMLModel) {
    let drivable: std::collections::BTreeSet<String> = model
        .external_ingress_events
        .iter()
        .filter(|e| e.as_str() != "Wildcard" && model.events.contains(*e))
        .filter(|e| !model.internal_queue_events.contains(*e))
        .cloned()
        .collect();
    model.externally_drivable_events = drivable;
}

/// True for event tokens a transport switchboard must not target:
/// engine-synthesized W3C platform events and the wildcard / eventless
/// sentinels. Mirrors the families [`add_system_events`] injects plus
/// the `<transition>` wildcard tokens, so the reserved-event taxonomy
/// has exactly one owner.
pub fn is_reserved_ingress_event(event: &str) -> bool {
    event.is_empty()
        // A descriptor pattern (`*`, `.*`, `foo.*`, `foo.`) names no event a
        // switchboard could target — §scxml-3.12.1 via `event_descriptor`.
        || crate::event_descriptor::literal_event(event).is_none()
        || event.starts_with("error.")
        || event.starts_with("done.invoke")
        || event.starts_with("done.state")
}

/// §scxml-3.12.1: Build prefix matching for event transitions.
fn build_prefix_matching(model: &mut SCXMLModel) {
    let all_events: Vec<String> = model.events.iter().cloned().collect();
    model.needs_event_matching_helper = false;

    let state_ids: Vec<String> = model.states.keys().cloned().collect();
    for state_id in &state_ids {
        // Take transitions out of the state to avoid cloning the entire state
        let mut updated_transitions =
            std::mem::take(&mut model.states.get_mut(state_id).unwrap().transitions);

        for trans in &mut updated_transitions {
            if trans.event.is_empty() {
                continue;
            }

            // Which of the document's events this transition catches is
            // §scxml-3.12.1, decided by `crate::event_descriptor` — the copy
            // that stood here left bare `foo` out of `foo.*` and matched
            // nothing for `foo.`, and C11 and Kotlin dispatch from this list.
            // `all_events` comes from the `BTreeSet` of document events, so
            // the list is already sorted and unique — the order generated
            // dispatch is emitted in.
            let matching: Vec<String> = all_events
                .iter()
                .filter(|event| crate::event_descriptor::attribute_matches(&trans.event, event))
                .cloned()
                .collect();

            // One literal descriptor keeps the enum fast path. Every other
            // spelling — several descriptors, `*`, `foo.*`, `foo.` — needs
            // runtime string matching in the backends that match at run time.
            let mut written = trans.event.split_whitespace();
            let single_literal = matches!(
                (written.next(), written.next()),
                (Some(only), None) if crate::event_descriptor::literal_event(only).is_some()
            );
            if !single_literal {
                trans.needs_string_matching = true;
                model.needs_event_matching_helper = true;
                trans.prefix_matching_events = matching;
                continue;
            }

            trans.prefix_matching_events = matching.clone();
            trans.matching_enum_values = matching;
            trans.needs_string_matching = false;
        }

        model.states.get_mut(state_id).unwrap().transitions = updated_transitions;
    }
}

/// §scxml-3.13: Resolve internal transition types.
/// Whether the states `token` stands for when a transition is taken are all
/// proper descendants of `source` — Appendix D's `getEffectiveTargetStates`
/// asked of one token, statically.
///
/// A state token stands for itself. A `<history>` token stands for its
/// recorded configuration, or its default when none is recorded, and both are
/// descendants of the state the history is declared in (§scxml-3.11); so it
/// is below `source` when that state is `source` or one of its descendants.
fn effective_targets_below(model: &SCXMLModel, token: &str, source: &str) -> bool {
    let mut current = match (model.states.get(token), model.history_states.get(token)) {
        (Some(state), _) => state.parent.clone(),
        (None, Some(history)) if history.parent == source => return true,
        (None, Some(history)) => Some(history.parent.clone()),
        (None, None) => None,
    };
    // Up the tree of the states, which ends at the root.
    while let Some(parent) = current {
        if parent == source {
            return true;
        }
        current = model.states.get(&parent).and_then(|s| s.parent.clone());
    }
    false
}

pub(crate) fn resolve_internal_transitions(model: &mut SCXMLModel) {
    let states_snapshot: Vec<(String, State)> = model
        .states
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    for (state_id, state) in &states_snapshot {
        let is_compound = !state.is_parallel
            && !state.is_final
            && model
                .states
                .values()
                .any(|s| s.parent.as_deref() == Some(state_id));

        let transitions = &state.transitions;
        let mut updates: Vec<(usize, String, bool, String)> = Vec::new();

        for (i, trans) in transitions.iter().enumerate() {
            if trans.transition_type == "internal" && !trans.targets.is_empty() {
                // §scxml-D-getTransitionDomain: internal only when EVERY
                // effective target is a proper descendant of the source. This
                // walked `target` as one id, so a target set never resolved and
                // every multi-target internal transition was demoted to
                // external in silence.
                let is_descendant = trans
                    .targets
                    .iter()
                    .all(|token| effective_targets_below(model, token, state_id));

                if !is_descendant || !is_compound {
                    updates.push((i, "external".to_string(), false, String::new()));
                } else {
                    updates.push((i, "internal".to_string(), true, state_id.clone()));
                }
            }
        }

        for (i, ttype, is_true_internal, source) in updates {
            let trans = &mut model.states.get_mut(state_id).unwrap().transitions[i];
            trans.transition_type = ttype;
            if is_true_internal {
                trans.is_true_internal = Some(true);
                trans.internal_source = Some(source);
            }
        }
    }
}

fn compute_scxml_base_path(scxml_path: &str) -> String {
    let parent = Path::new(scxml_path).parent().unwrap_or(Path::new("."));
    if let Ok(cwd) = std::env::current_dir() {
        if let Ok(rel) = parent.strip_prefix(&cwd) {
            return rel.to_string_lossy().to_string();
        }
    }
    parent.to_string_lossy().to_string()
}

/// Check if model can be statically code-generated.
///
/// Returns `Ok(())` when every precondition the static generator relies
/// on is met. The `Err` arm carries a typed [`ForgeError`] naming
/// *which* precondition failed.
///
/// The §wire-W5 D3 refit splits the prior single-reason channel
/// (`ValidationError::DynamicFeatures` for all three reasons) into
/// stage-correct typed surfaces:
///
/// - **Top-level `<script>` rejected (§scxml-5.8)** →
///   [`ScxmlSemanticError::TopLevelScriptUnloaded`]
///   (`scxml/top-level-script-unloaded`). Hard semantic violation;
///   the Interpreter would also reject. Mis-classified prior to the
///   §wire-W5 split as `validation/dynamic-features` — corrected here.
///
/// - **No initial-state attribute** (runtime default resolution
///   required) → [`ValidationError::DynamicFeatures`]
///   (`validation/dynamic-features`). Genuine "dynamic feature":
///   runtime CAN resolve via §3.3 default; static generator cannot.
///   Stays in DynamicFeatures (correctly classified).
///
/// - **Initial-state names undeclared state** →
///   [`ScxmlSemanticError::InitialStateUnknown`]
///   (`validation/invalid-reference`). Hard semantic violation.
///   Mis-classified prior to the §wire-W5 split — corrected here.
///
/// - **Any other state reference names nothing** (`<transition
///   target>`, a compound `<state initial>`, an `<initial>` child, a
///   `<history>` default configuration) →
///   [`ScxmlSemanticError::TransitionTargetUnknown`] /
///   [`ScxmlSemanticError::InitialStateUnknown`] via
///   [`crate::scxml_references::validate`]
///   (`validation/invalid-reference`). Hard semantic violation: the
///   emitters lower a target to a `State` enum variant, so an id that
///   names nothing produces target code the consumer's compiler
///   rejects.
///
/// - **A child the document carries that cannot be generated** → the
///   child's own refusal, as one of the above, placed where its author
///   wrote it ([`can_generate_carried_children_with`]). The child's machine is
///   a file of the run that generates the document, which the document's
///   machine names.
///
/// `emitted` is what the analysis of a carried child is handed
/// ([`analyze_with`]); `can_generate_static` hands in the generator's own.
///
/// [`ForgeError`]: crate::forge::error::ForgeError
/// [`ScxmlSemanticError::TopLevelScriptUnloaded`]: crate::scxml_semantic::ScxmlSemanticError::TopLevelScriptUnloaded
/// [`ScxmlSemanticError::InitialStateUnknown`]: crate::scxml_semantic::ScxmlSemanticError::InitialStateUnknown
/// [`ScxmlSemanticError::TransitionTargetUnknown`]: crate::scxml_semantic::ScxmlSemanticError::TransitionTargetUnknown
/// [`ValidationError::DynamicFeatures`]: crate::forge::error::ValidationError::DynamicFeatures
pub fn can_generate_static_with(
    model: &SCXMLModel,
    diag_label: &str,
    emitted: crate::reader_names::EmittedMembers<'_>,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    // NL→IR Mapping Roadmap Item 8 — every rejection this gate
    // produces leaves through here, so this is where it is given the
    // anchors enclosing its location (SCE_ERROR_CONTRACT.md §2.1.2).
    //
    // One call rather than one per raise site, and this function is
    // the right one to put it on for a reason its own doc comment
    // already states: it is "the only gate both pipelines share", and
    // it holds the parsed model, which is what the lookup needs.
    // `scxml_references::validate` is reached only from here, so its
    // rejections are covered by the same call without a second.
    can_generate_document(model, diag_label)?;
    can_generate_carried_children_with(model, emitted)
}

/// [`can_generate_static_with`] of `model`'s own text, without the children it
/// carries: what each carried child is asked as a document of its own
/// ([`can_generate_carried_children_with`]), each record anchored in the
/// coordinates of the document it was raised against, before it is placed.
pub fn can_generate_document(
    model: &SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    can_generate_static_impl(model, diag_label).map_err(|err| model.with_enclosing_anchor(err))
}

/// Whether the generator can generate every child `model` carries
/// ([`crate::model::ScxmlInvokeInfo::inline_child`]: one written in
/// `<content>`, or a standard statechart named by `src`), at any depth.
///
/// A carried child is a machine of the run that generates `model`, written
/// beside it, and `model`'s machine names it. One the generator cannot
/// generate is therefore a document the generator cannot generate: left out,
/// the run wrote a machine naming a file nobody wrote, exited 0, and the
/// output failed to build far from the cause. So it is asked here, in the gate
/// every route asks of a document before it writes or judges it (`generate`,
/// `check` on one document and on a set, `orchestrate`, `generate-w3c`, the
/// library's file and in-memory entry points), and the routes that read the
/// children (`crate::carried_children`) ask it again of the document they are
/// handed.
///
/// Each child, at every depth, is analysed and asked under the label it was
/// parsed under ([`crate::model::CarriedOrigin::label`]), and its refusal is
/// the one it earns as a document of its own, with its code and its fix,
/// placed where its author wrote it ([`crate::model::CarriedOrigin::place`]):
/// in the file of the document that holds its text, on the row of what it
/// names, through every child above it and every expansion of that document,
/// as a child that does not parse and a child's transition-function refusals
/// are placed. A refusal of the whole child, which names no row of it (it
/// holds no state, or a top-level script that cannot be loaded), stands on
/// the child's root element, which is where the child stands in that
/// document. A standard statechart has no place in the document's text, so
/// its refusal stays in its own coordinates, under its library name. The
/// children are asked in the order
/// [`SCXMLModel::inline_child_invokes`] gives them, a child before the
/// children it starts, so the refusal is the first a walk down the document
/// meets.
///
/// `emitted` is what the analysis of each child is handed ([`analyze_with`]);
/// `can_generate_carried_children` hands in the generator's own.
pub fn can_generate_carried_children_with(
    model: &SCXMLModel,
    emitted: crate::reader_names::EmittedMembers<'_>,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    for (invoke, origin) in model.carried_origins() {
        let Some(carried) = invoke.inline_child.as_deref() else {
            continue;
        };
        let label = origin.label();
        let mut child = carried.clone();
        analyze_with(&mut child, &label, emitted);
        can_generate_document(&child, &label).map_err(|refused| origin.place(refused))?;
    }
    Ok(())
}

fn can_generate_static_impl(
    model: &SCXMLModel,
    diag_label: &str,
) -> Result<(), crate::forge::error::Located<crate::forge::error::ForgeError>> {
    use crate::forge::error::{ForgeError, Located, ValidationError};
    use crate::scxml_semantic::{InitialStateScope, ScxmlSemanticError};

    // Document-scoped rejections: no node owns them, so they reach the
    // wire with a file and no line, which is what §2.2 allows when the
    // producer genuinely has no finer coordinate.
    let whole_document =
        |err: ForgeError| -> Located<ForgeError> { Located::new(err, diag_label, None, None) };

    if model.document_rejected {
        // Analyzer path doesn't have the failing script's index/src
        // (parse_global_scripts sets `model.document_rejected = true`
        // without preserving the metadata). Both fields stay None;
        // C++ side captures detail at parser-throw time. The drift
        // test pins both surfaces emit the same wire code.
        return Err(whole_document(ForgeError::Scxml(Box::new(
            ScxmlSemanticError::TopLevelScriptUnloaded {
                index: None,
                src: None,
            },
        ))));
    }
    if model.states.is_empty() {
        // §scxml-3.2 requires at least one `<state>`, `<parallel>` or
        // `<final>` child. Checked before the `initial` questions
        // because both of those are consequences: a document with no
        // states either has no `initial` (reported as a codegen
        // limitation) or an `initial` naming a state that cannot exist
        // (reported as an unresolved reference), and neither tells the
        // author the thing that is actually wrong.
        //
        // `scxml_references`, `scxml_reachability` and
        // `scxml_exhaustiveness` each document this variant as "the
        // earlier-firing diagnostic that owns the empty-document
        // rejection" and short-circuit on the assumption it fires.
        //
        // A statechart the parser read never arrives here empty: the
        // content model refuses a root that holds no state before a model
        // is built, in both engines (`crate::scxml_content_model`,
        // `Breach::NoneOf`). This is the refusal of a model built
        // otherwise, which those three passes still rely on.
        return Err(whole_document(ForgeError::Scxml(Box::new(
            ScxmlSemanticError::NoStates,
        ))));
    }
    if model.initial.is_empty() {
        // Genuine dynamic-feature: runtime default resolution per
        // §scxml-3.3 picks the first child; static generator
        // has no equivalent fallback. The Interpreter would NOT
        // reject this document — it's a codegen-pipeline limitation,
        // not a semantic violation.
        return Err(whole_document(ForgeError::Validation(Box::new(
            ValidationError::DynamicFeatures {
                name: model.name.clone(),
                reason: "no initial state (runtime default resolution required)".to_string(),
            },
        ))));
    }
    let initial_states: Vec<&str> = model.initial.split_whitespace().collect();
    let all_known = if initial_states.len() > 1 {
        initial_states.iter().all(|s| model.states.contains_key(*s))
    } else {
        model.states.contains_key(&model.initial)
    };
    if !all_known {
        // Hard semantic violation: an Interpreter would also reject
        // because §3.3 cannot resolve a non-existent state id. The
        // available list feeds the structured `ReplaceOneOf` fix.
        let available: Vec<String> = model.states.keys().cloned().collect();
        // The unresolved name is the root element's `initial`
        // attribute, so the record stands where that value is written
        // (SCE_ERROR_CONTRACT.md §2.2), and where the root begins for a
        // model no document wrote — placed by the model's own `locate`,
        // which resolves the authored file and the call site the way
        // every record over a model is placed.
        let err = ForgeError::Scxml(Box::new(ScxmlSemanticError::InitialStateUnknown {
            state_id: model.initial.clone(),
            scope: InitialStateScope::DocumentRoot,
            available,
        }));
        let root = model.source_location.as_ref();
        let written = model
            .initial_spelling
            .as_ref()
            .and_then(crate::attribute_spelling::AttributeSpelling::value)
            .map(|value| value.source_location(root.map_or("", |at| at.file.as_str())));
        return Err(model.locate(err, written.as_ref().or(root), diag_label));
    }
    // State-reference resolution — the rules and their spec
    // citations live in `crate::scxml_references`. Hosted here rather
    // than in `lib.rs::compile_model`'s
    // validator chain because this function is the only gate both
    // pipelines share: the CLI re-implements parse → analyze →
    // generate and never enters that chain. See
    // `crate::scxml_references` for the placement argument.
    crate::scxml_references::validate(model, diag_label)?;
    // A composed value (docs/adr/0086) the statechart's expressions are typed
    // over and no backend lowers yet is refused by name here, the one gate
    // every route asks before it generates or judges a machine, by the one
    // decision keyed by the lowering: what some backend lowers passes, and
    // each backend that does not lower it refuses it where it is generated.
    crate::forge::event_schema_check::check_composed_uses(
        model,
        diag_label,
        crate::forge::event_schema_check::ComposedLowering::ANY_BACKEND,
    )?;
    // Name collisions in the generated code — hosted here for the same
    // reason: `sce-codegen check` must refuse what `generate` would write
    // uncompilable, and this is the one gate both reach. After the
    // references, so a target naming nothing is reported as the typo it is
    // before any question about how names are spelled.
    crate::member_names::validate(model, diag_label)?;
    Ok(())
}

// ── Shared computed analysis (language-agnostic) ─────────────────
//
// These functions compute derived data structures from the parsed SCXML model.
// Used by language generators that need pre-computed context (e.g., Kotlin).
// C++/Rust templates access model fields directly and do not need these.

use std::collections::BTreeMap;

/// §scxml-3.3: Build parent map for state hierarchy.
pub fn compute_parent_map(model: &SCXMLModel) -> BTreeMap<String, String> {
    let mut parent_map = BTreeMap::new();

    for (state_id, state) in &model.states {
        if let Some(ref parent) = state.parent {
            if model.states.contains_key(parent) {
                parent_map.insert(state_id.clone(), parent.clone());
            }
        }
    }

    parent_map
}

/// The name an entry of the document's event set goes by in a generated name
/// table: its own, except the wildcard entry, which is the descriptor that asks
/// for it ([`WILDCARD_EVENT_WIRE_NAME`]). The table that maps `*` to the member
/// is what a name that no event of the document matches is delivered through.
/// It is also the name a Rust machine's `get_event_name` answers for the
/// member, which the selection rows match descriptors against (ADR 0127).
pub fn event_wire_name(name: String) -> String {
    if name == WILDCARD_EVENT {
        WILDCARD_EVENT_WIRE_NAME.to_string()
    } else {
        name
    }
}

/// The named events of a Rust machine, in the order its event enum numbers
/// them; the null event is numbered after the last (docs/adr/0068). The
/// template declares the enum, its `ID_<variant>` numbers, `EVENTS`, the name
/// tables and the tables' `error_events` from this list, and the selection
/// rows are made from it (docs/adr/0127), so what is numbered and what the
/// rows are made from are one list.
///
/// The order is the one the template's `sort` filter gave the events before
/// the list was made here, so no machine's numbers moved: the names compared
/// with their ASCII letters folded to lower case, and names that compare equal
/// so in the set's own order, by a stable sort.
pub fn rust_numbered_events(model: &SCXMLModel) -> Vec<&str> {
    let mut events: Vec<&str> = model.events.iter().map(String::as_str).collect();
    events.sort_by_key(|name| name.to_ascii_lowercase());
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::error::{ForgeError, ValidationError};
    use crate::scxml_semantic::{InitialStateScope, ScxmlSemanticError};

    fn empty_model() -> SCXMLModel {
        SCXMLModel {
            name: "probe".into(),
            ..Default::default()
        }
    }

    /// `external_ingress_events` keeps only non-reserved `<transition
    /// event>` triggers — the set a transport switchboard validates its
    /// injection targets against. Reserved W3C platform families
    /// (`error.*` / `done.invoke*` / `done.state*`), the wildcard
    /// sentinels, and the eventless token are excluded, and the
    /// §scxml-3.12.1 space-separated descriptor list is split per token so
    /// a reserved token never masks an app token sharing its transition.
    /// `cancel.invoke` is kept: §scxml-6.4 raises no cancel event, so a
    /// document naming it can only receive it from outside.
    #[test]
    fn external_ingress_events_excludes_reserved_and_wildcard() {
        let mut model = empty_model();
        let state = State {
            transitions: vec![
                Transition {
                    event: "temp_update".into(),
                    ..Default::default()
                },
                Transition {
                    event: "error.execution".into(),
                    ..Default::default()
                },
                Transition {
                    event: "done.invoke.child".into(),
                    ..Default::default()
                },
                Transition {
                    event: "done.state.region".into(),
                    ..Default::default()
                },
                Transition {
                    event: "cancel.invoke".into(),
                    ..Default::default()
                },
                Transition {
                    event: "*".into(),
                    ..Default::default()
                },
                Transition {
                    event: String::new(),
                    ..Default::default()
                },
                // W3C 3.12.1 descriptor list: the app token survives, the
                // reserved token in the same list is dropped.
                Transition {
                    event: "humidity_update done.invoke.x".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        model.states.insert("s1".into(), state);

        compute_external_ingress_events(&mut model);

        let got: Vec<&str> = model
            .external_ingress_events
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(got, vec!["cancel.invoke", "humidity_update", "temp_update"]);
    }

    /// The externally-drivable surface is the machine's trust boundary:
    /// non-reserved triggers, minus internally raised events (incl. any
    /// captured from `<finalize>`), intersected with the concrete
    /// event-variant domain so a prefix/wildcard descriptor is never a
    /// member. Locks the [`compute_externally_drivable_events`] set logic.
    #[test]
    fn externally_drivable_excludes_raised_wildcard_and_nonconcrete() {
        let mut model = empty_model();
        // Concrete event-variant domain (what the Event enum emits).
        model.events = ["go", "finev", "raised_only", "Wildcard"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Non-reserved transition triggers — external_ingress carries raw
        // authored tokens, including a prefix descriptor with no variant.
        model.external_ingress_events = ["go", "finev", "foo.bar"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Internally raised: `finev` stands in for a `<finalize><raise>`
        // the parser captured; `raised_only` is raised but not a trigger.
        model.internal_queue_events = ["finev", "raised_only"]
            .iter()
            .map(|s| s.to_string())
            .collect();

        compute_externally_drivable_events(&mut model);

        let got: Vec<&str> = model
            .externally_drivable_events
            .iter()
            .map(String::as_str)
            .collect();
        // go: trigger, not raised, concrete → drivable.
        // finev: raised (e.g. in <finalize>) → excluded (trust boundary).
        // foo.bar: not a concrete variant (prefix descriptor) → excluded.
        // Wildcard / raised_only: not a non-raised concrete trigger → absent.
        assert_eq!(got, vec!["go"]);
    }

    /// §wire-W5 D3 split, branch #2: "no initial attribute" stays
    /// classified as `ValidationError::DynamicFeatures` because the
    /// Interpreter CAN resolve via §3.3 default; only the static
    /// generator cannot. Genuine codegen limitation, not a semantic
    /// violation. Triggered at the analyzer level by setting
    /// `model.initial = ""` directly (`parser.rs` auto-defaults to
    /// the first child state, so this path is unreachable through
    /// normal parsing — pinning it here keeps the classification
    /// intact for any future caller that doesn't go through
    /// `parser.rs`).
    #[test]
    fn no_initial_attribute_keeps_dynamic_features() {
        let mut model = empty_model();
        model.initial = String::new();
        // states map non-empty so we don't hit document_rejected first
        model.states.insert("s1".into(), Default::default());

        let err = can_generate_static(&model, "probe.scxml")
            .expect_err("no initial attribute must surface a precondition failure");
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::DynamicFeatures { name, reason } => {
                    assert_eq!(name, "probe");
                    assert_eq!(
                        reason,
                        "no initial state (runtime default resolution required)"
                    );
                }
                other => panic!(
                    "expected ValidationError::DynamicFeatures for no-initial path, got: {other:?}"
                ),
            },
            other => panic!(
                "expected ValidationError::DynamicFeatures for no-initial path, got: {other:?}"
            ),
        }
    }

    /// §wire-W5 D3 split, branch #3: "initial names undeclared state"
    /// is a hard semantic violation — the Interpreter would also
    /// reject. §wire-W5 corrects the prior mis-classification (was
    /// DynamicFeatures, now `ScxmlSemanticError::InitialStateUnknown`
    /// → `validation/invalid-reference`).
    #[test]
    fn undeclared_initial_routes_to_scxml_semantic() {
        let mut model = empty_model();
        model.initial = "nope".into();
        model.states.insert("s1".into(), Default::default());

        let err =
            can_generate_static(&model, "probe.scxml").expect_err("undeclared initial must reject");
        match err.error {
            ForgeError::Scxml(boxed) => match *boxed {
                ScxmlSemanticError::InitialStateUnknown {
                    state_id,
                    scope,
                    available,
                } => {
                    assert_eq!(state_id, "nope");
                    assert!(matches!(scope, InitialStateScope::DocumentRoot));
                    assert_eq!(available, vec!["s1".to_string()]);
                }
                other => panic!("expected ScxmlSemanticError::InitialStateUnknown, got: {other:?}"),
            },
            other => panic!("expected ScxmlSemanticError::InitialStateUnknown, got: {other:?}"),
        }
    }

    /// §wire-W5 D3 split, branch #1: top-level `<script>` rejected
    /// per §scxml-5.8 is a hard semantic violation, not a
    /// codegen limitation. `model.document_rejected = true` is the
    /// signal `parse_global_scripts` sets when it encounters a
    /// failing script.
    #[test]
    fn document_rejected_routes_to_top_level_script_unloaded() {
        let mut model = empty_model();
        model.document_rejected = true;

        let err = can_generate_static(&model, "probe.scxml")
            .expect_err("document_rejected must surface a typed error");
        match err.error {
            ForgeError::Scxml(boxed) => match *boxed {
                ScxmlSemanticError::TopLevelScriptUnloaded { index, src } => {
                    // Analyzer path doesn't have the failing script's
                    // metadata — both fields stay None per §wire-W5 D2
                    // payload-asymmetry note.
                    assert!(index.is_none());
                    assert!(src.is_none());
                }
                other => {
                    panic!("expected ScxmlSemanticError::TopLevelScriptUnloaded, got: {other:?}")
                }
            },
            other => panic!("expected ScxmlSemanticError::TopLevelScriptUnloaded, got: {other:?}"),
        }
    }

    /// W4 D4 fold success criterion at the analyzer level: when the
    /// analyzer routes a precondition failure to a `ScxmlSemanticError`
    /// variant, the resulting wire `code` MUST match what the
    /// matching forge `ValidationError` variant would emit for the
    /// same conceptual failure. Locks the cross-document-type
    /// concept identity that motivates the §wire-W5 D2 fold.
    #[test]
    fn analyzer_emitted_codes_obey_fold_invariant() {
        use crate::forge::diagnostic::ToDiagnostics;
        use crate::forge::model::ForgeKind;

        let mut model = empty_model();
        model.initial = "nope".into();
        model.states.insert("s1".into(), Default::default());
        let scxml_err = can_generate_static(&model, "probe.scxml").expect_err("undeclared");
        let scxml_diags = scxml_err.to_diagnostics();
        assert_eq!(scxml_diags.len(), 1);
        assert_eq!(scxml_diags[0].code.as_str(), "validation/invalid-reference");

        // Symmetric forge case: a forge document referencing an
        // undeclared symbol emits the same wire code.
        let forge_err: ForgeError = ValidationError::InvalidReference {
            kind: ForgeKind::Statechart,
            what: "transition target".into(),
            name: "nope".into(),
            available: vec!["a".into(), "b".into()],
        }
        .into();
        let forge_diags = forge_err.to_diagnostics();
        assert_eq!(forge_diags[0].code.as_str(), scxml_diags[0].code.as_str());
    }

    /// §scxml-6.3: a `<cancel>` nested inside executable content (`<if>`,
    /// and by the same recursion `<foreach>`) must still flag `uses_cancel`,
    /// so the Rust backend keeps the load-bearing `SceString` for
    /// `StatePolicy::ScheduledSendId` instead of eliding it to `ElidedSendId`.
    /// Were the analyzer walk to stop at top-level actions, a nested cancel
    /// would select `ElidedSendId` — whose `matches` always returns false —
    /// turning the cancel into a silent no-op (the delayed event would fire
    /// after it should have been cancelled). Guards the recursive descent in
    /// [`analyze_action`].
    #[test]
    fn nested_cancel_in_if_flags_uses_cancel() {
        let mut model = empty_model();
        let cancel = Action {
            action_type: "cancel".into(),
            sendid: "t1".into(),
            ..Default::default()
        };
        let if_action = Action::if_then("true", vec![cancel]);
        let state = State {
            on_entry_blocks: vec![vec![if_action]],
            ..Default::default()
        };
        model.states.insert("s1".into(), state);

        analyze_model_features(&mut model);

        assert!(
            model.uses_cancel,
            "a <cancel> nested in <if> must set uses_cancel; otherwise \
             StatePolicy::ScheduledSendId wrongly elides to ElidedSendId and \
             the cancel silently no-ops"
        );
    }

    /// Inverse axis: a machine that uses the delayed-send scheduler but never
    /// `<cancel>`s keeps `uses_cancel` false, so the Rust backend elides the
    /// per-entry `send_id` (`ScheduledSendId = ElidedSendId`). Pins that
    /// "needs the scheduler" and "needs the cancel key" are distinct signals —
    /// only the latter blocks the no_std footprint elision.
    #[test]
    fn delayed_send_without_cancel_leaves_uses_cancel_false() {
        let mut model = empty_model();
        let send = Action {
            action_type: "send".into(),
            delay: "1s".into(),
            ..Default::default()
        };
        let state = State {
            on_entry_blocks: vec![vec![send]],
            ..Default::default()
        };
        model.states.insert("s1".into(), state);

        analyze_model_features(&mut model);

        assert_eq!(
            model.needs_event_scheduler,
            Some(true),
            "a delayed <send> must still flag the scheduler"
        );
        assert!(
            !model.uses_cancel,
            "no <cancel> means uses_cancel stays false so send_id elides"
        );
    }

    /// A compound `src` holding a `<parallel>` of regions `ra` (leaves `a1`,
    /// `a2`) and `rb` (leaf `b1`), plus `away` outside it. `src` carries one
    /// `type="internal"` transition to `targets`.
    fn internal_probe(targets: &[&str]) -> SCXMLModel {
        let mut model = empty_model();
        let under = |id: &str, parent: &str| State {
            id: id.into(),
            parent: Some(parent.into()),
            ..Default::default()
        };
        model.states.insert(
            "src".into(),
            State {
                id: "src".into(),
                transitions: vec![Transition {
                    event: "go".into(),
                    target: targets.join(" "),
                    targets: targets.iter().map(|t| t.to_string()).collect(),
                    transition_type: "internal".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        let mut p = under("p", "src");
        p.is_parallel = true;
        for state in [
            p,
            under("ra", "p"),
            under("a1", "ra"),
            under("a2", "ra"),
            under("rb", "p"),
            under("b1", "rb"),
        ] {
            model.states.insert(state.id.clone(), state);
        }
        model.states.insert(
            "away".into(),
            State {
                id: "away".into(),
                ..Default::default()
            },
        );
        model
    }

    fn resolved(model: &SCXMLModel) -> (String, Option<bool>) {
        let t = &model.states["src"].transitions[0];
        (t.transition_type.clone(), t.is_true_internal)
    }

    #[test]
    fn an_internal_target_set_below_its_source_stays_internal() {
        // W3C SCXML Appendix D, getTransitionDomain: every target a proper
        // descendant of a compound source. Walking `target` as one id
        // ("a1 b1") found no such state and demoted the transition to
        // external.
        let mut model = internal_probe(&["a1", "b1"]);
        resolve_internal_transitions(&mut model);
        assert_eq!(("internal".to_string(), Some(true)), resolved(&model));
    }

    #[test]
    fn one_target_outside_its_source_makes_it_external() {
        let mut model = internal_probe(&["a1", "away"]);
        resolve_internal_transitions(&mut model);
        assert_eq!(("external".to_string(), None), resolved(&model));
    }

    #[test]
    fn a_history_declared_below_the_source_stands_for_states_below_it() {
        let mut model = internal_probe(&["h", "b1"]);
        model.history_states.insert(
            "h".into(),
            crate::model::HistoryInfo {
                parent: "ra".into(),
                history_type: "shallow".into(),
                default_target: "a1".into(),
                ..Default::default()
            },
        );
        resolve_internal_transitions(&mut model);
        assert_eq!(("internal".to_string(), Some(true)), resolved(&model));
    }
}
