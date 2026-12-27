//! Integration tests — `<sce:capacity>` SCXML attribute +
//! `default_event_queue_capacity` deploy.yaml fallback +
//! Rust codegen template `pub const EVENT_QUEUE_CAPACITY`
//! emission + `.cargo/config.toml` thumbv7em target registration.
//!
//! SCE Protocol-Synthesis RFC §synth-5-J-2 + §synth-5-L. The per-document capacity
//! flows: parser reads `<scxml sce:capacity>`
//! → SCXMLModel.event_queue_capacity → (optional fallback from
//! deploy.yaml) → Rust template emits `pub const EVENT_QUEUE_CAPACITY`
//! when present. The no_std runtime port consumes the const for
//! `heapless::spsc::Queue<E, EVENT_QUEUE_CAPACITY>`.
//!
//! The template-level `#![no_std]` switch is gated on the
//! `--no-std` flag (emission contract pinned in the section below);
//! the capacity plumbing covered here is profile-independent.

use std::path::Path;

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::generator::generate;
use sce_build::parser::SCXMLParser;

const PLAIN_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0">
    <transition event="go" target="s1"/>
  </state>
  <state id="s1"/>
</scxml>
"#;

const FSM_WITH_CAPACITY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s0" sce:capacity="32">
  <state id="s0">
    <transition event="go" target="s1"/>
  </state>
  <state id="s1"/>
</scxml>
"#;

// Parallel-state fixture: a chart with a `<parallel>` is one whose
// configuration holds several states at once and whose transitions select
// across regions, so the collection-alias and microstep assertions need a
// fixture that actually has one.
const PARALLEL_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <parallel id="p">
    <state id="r1">
      <transition event="go" target="r1"/>
    </state>
    <state id="r2">
      <transition event="go" target="r2"/>
    </state>
  </parallel>
</scxml>
"#;

fn parse(content: &str, label: &str) -> sce_build::model::SCXMLModel {
    let mut parser = SCXMLParser::new();
    parser
        .parse_string(content, label)
        .unwrap_or_else(|e| panic!("parse failed for {label}: {:?}", e.error))
}

fn template_dir() -> std::path::PathBuf {
    sce_build::find_template_dir_for(sce_build::generator::Language::Rust)
}

/// `code` without the block comment the generator writes before an entry of a
/// machine's tables, which names what the entry stands for (docs/adr/0234). The
/// names are held by the generator's own tests (`rust_tables` in
/// `crates/emit/src/generator.rs`); the tests here hold the numbers the entries are.
fn without_entry_names(code: &str) -> String {
    let mut kept = String::with_capacity(code.len());
    let mut rest = code;
    while let Some((before, after)) = rest.split_once("/* ") {
        kept.push_str(before);
        let (_, following) = after
            .split_once(" */ ")
            .expect("a block comment of the emission ends before an entry");
        rest = following;
    }
    kept.push_str(rest);
    kept
}

#[test]
fn sce_capacity_attribute_is_parsed_into_model() {
    let model = parse(FSM_WITH_CAPACITY, "cap_fsm");
    assert_eq!(model.event_queue_capacity, Some(32));
}

#[test]
fn missing_sce_capacity_attribute_leaves_model_field_none() {
    let model = parse(PLAIN_FSM, "plain");
    assert_eq!(model.event_queue_capacity, None);
}

#[test]
fn malformed_sce_capacity_attribute_is_refused_by_its_rule() {
    let malformed = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s0" sce:capacity="not-a-number">
  <state id="s0"/>
</scxml>
"#;
    let mut parser = SCXMLParser::new();
    let err = parser
        .parse_string(malformed, "bad_cap")
        .expect_err("non-numeric sce:capacity must reject");
    // "A positive u32" is a rule, not a set of values, so the refusal
    // carries it as the rule and offers no candidates.
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                ..
            } => {
                assert_eq!(element, "scxml");
                assert_eq!(attr, "sce:capacity");
                assert_eq!(value, "not-a-number");
            }
            other => panic!("expected AttributeRuleViolated, got: {other:?}"),
        },
        other => panic!("expected AttributeRuleViolated, got: {other:?}"),
    }
}

#[test]
fn zero_sce_capacity_attribute_rejects() {
    // Capacity is the event-queue size; zero is
    // not a meaningful value. Reject at parse time so downstream
    // codegen cannot emit a 0-sized `heapless::Vec<E, 0>` (which
    // compiles but always overflows on first push).
    let zero_cap = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s0" sce:capacity="0">
  <state id="s0"/>
</scxml>
"#;
    let mut parser = SCXMLParser::new();
    let err = parser
        .parse_string(zero_cap, "zero_cap")
        .expect_err("zero sce:capacity must reject");
    assert!(matches!(
        err.error,
        ForgeError::Validation(ref boxed) if matches!(**boxed, ValidationError::AttributeRuleViolated { .. })
    ));
}

#[test]
fn rust_template_emits_event_queue_capacity_const_when_set() {
    let model = parse(FSM_WITH_CAPACITY, "cap_fsm");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        code.contains("pub const EVENT_QUEUE_CAPACITY: usize = 32;"),
        "expected `pub const EVENT_QUEUE_CAPACITY: usize = 32;` in generated code, got first 100 lines:\n{}",
        code.lines().take(100).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn rust_template_omits_event_queue_capacity_const_when_absent() {
    let model = parse(PLAIN_FSM, "plain");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        !code.contains("EVENT_QUEUE_CAPACITY"),
        "no capacity declared ⇒ no const emitted"
    );
}

/// Sub-template `std::*` → `core::*` swaps keep the generated code
/// no_std-compatible.
/// Under std builds the swap is behavior-preserving — `core::time::*`
/// and `core::sync::atomic::*` are the same types `std::time::*` /
/// `std::sync::atomic::*` re-export. The drift guard locks in the
/// `core::*` spelling so a future template edit that reverts back to
/// `std::*` paths surfaces the regression here rather than waiting
/// for a `--no-std` build to fire compile errors against
/// the generated code.
#[test]
fn rust_template_emits_core_time_duration_not_std() {
    let model = parse(PLAIN_FSM, "plain");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        code.contains("use core::time::Duration;"),
        "template must emit `use core::time::Duration;` (B-γ2a swap)"
    );
    assert!(
        !code.contains("use std::time::Duration;"),
        "template must not emit `use std::time::Duration;` after B-γ2a swap"
    );
}

#[test]
fn populate_event_queue_capacity_from_deploy_fills_missing_attribute() {
    // Author omits `<scxml sce:capacity>`; deploy.yaml supplies
    // `machines.<m>.scheduler.default_event_queue_capacity`. The
    // populator threads the fallback into the model so codegen can
    // emit the same `pub const EVENT_QUEUE_CAPACITY` it would have
    // for a per-instance declaration.
    let dir = tempfile::tempdir().expect("tempdir");
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy_path,
        r#"version: "1.0"
topology:
  dev1:
    machines:
      plain:
        source: plain.scxml
        platform:
          class: ap
          os: linux
        scheduler:
          kind: cooperative
          worker_stack_budget: 1024
          tick_period_us: 1000
          worker_slot_budget_us: 100
          keepalive_jitter_budget_us: 50
          default_event_queue_capacity: 64
"#,
    )
    .expect("deploy.yaml write");

    let mut model = parse(PLAIN_FSM, "plain");
    assert_eq!(model.event_queue_capacity, None);
    sce_build::populate_event_queue_capacity_from_deploy(&mut model, &deploy_path)
        .expect("populator must succeed");
    assert_eq!(model.event_queue_capacity, Some(64));
    assert!(
        model.event_queue_capacity_deployed,
        "a capacity the deployment gives is marked the deployment's"
    );
}

#[test]
fn populate_event_queue_capacity_from_deploy_preserves_instance_attribute() {
    // Per-instance attribute wins over deploy.yaml fallback per
    // the capacity resolution rule.
    let dir = tempfile::tempdir().expect("tempdir");
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy_path,
        r#"version: "1.0"
topology:
  dev1:
    machines:
      cap_fsm:
        source: cap_fsm.scxml
        platform:
          class: ap
          os: linux
        scheduler:
          kind: cooperative
          worker_stack_budget: 1024
          tick_period_us: 1000
          worker_slot_budget_us: 100
          keepalive_jitter_budget_us: 50
          default_event_queue_capacity: 128
"#,
    )
    .expect("deploy.yaml write");

    let mut model = parse(FSM_WITH_CAPACITY, "cap_fsm");
    assert_eq!(model.event_queue_capacity, Some(32));
    sce_build::populate_event_queue_capacity_from_deploy(&mut model, &deploy_path)
        .expect("populator must succeed");
    // 32 from the instance attribute survives — not overwritten by 128.
    assert_eq!(model.event_queue_capacity, Some(32));
    assert!(
        !model.event_queue_capacity_deployed,
        "a capacity the document declares is not marked the deployment's"
    );
}

#[test]
fn populate_event_queue_capacity_from_deploy_silent_skip_when_field_absent() {
    // Deploy parses but lacks the new field ⇒ model stays None.
    // Mirrors the cache_platform silent-skip precedent (absent-input
    // silent-skip).
    let dir = tempfile::tempdir().expect("tempdir");
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy_path,
        r#"version: "1.0"
topology:
  dev1:
    machines:
      plain:
        source: plain.scxml
        platform:
          class: ap
          os: linux
"#,
    )
    .expect("deploy.yaml write");

    let mut model = parse(PLAIN_FSM, "plain");
    sce_build::populate_event_queue_capacity_from_deploy(&mut model, &deploy_path)
        .expect("populator must succeed");
    assert_eq!(model.event_queue_capacity, None);
}

// ═══════════════════════════════════════════════════════════════════
// Single-emit portability — `--no-std` emission contract
// ═══════════════════════════════════════════════════════════════════
//
// The generator takes a `no_std: bool` parameter (the `--no-std`
// CLI flag, wired through `cmd_generate`). When set, the Rust template
// emits `#![no_std]` at the crate root and elides the
// `parent_external_queue` field whose `Arc<Mutex<...>>` type is
// alloc-coupled (per SCE Protocol-Synthesis RFC §synth-5-J-2 —
// "no path from generated no_std code into alloc::*"). Owned
// collection TYPES, however, are profile-neutral: both modes name the
// runtime's profile-resolving aliases (SceBytes / SceString /
// BoundedVec), and the runtime's own cfg selects std vs heapless. One
// emission therefore compiles against both runtime profiles
// (sce-portable-emit-probe gates this); these tests pin the emission side.

#[test]
fn rust_template_emits_no_std_attribute_under_no_std_flag() {
    let model = parse(PLAIN_FSM, "plain_nostd");
    let code = generate(&model, &template_dir(), true).expect("template render must succeed");
    assert!(
        code.contains("#![no_std]"),
        "--no-std flag must emit `#![no_std]` crate attribute"
    );
}

#[test]
fn rust_template_omits_no_std_attribute_under_default_std() {
    let model = parse(PLAIN_FSM, "plain_std");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        !code.contains("#![no_std]"),
        "default (std) codegen must not emit `#![no_std]`"
    );
}

#[test]
fn rust_template_leaves_the_microstep_to_the_runtime() {
    // W3C SCXML Appendix D's microstep is the runtime's
    // (`sce_rust_runtime::helpers::microstep`), for a `<parallel>` chart as
    // for every other: the emission states which of a state's transitions an
    // event enables as rows of the document's tables (docs/adr/0064,
    // docs/adr/0127), which the runtime's one selection reads, and carries no
    // selection, conflict resolution,
    // exit set or entry walk of its own — nor the collections one would need,
    // nor the structure the runtime reads from the tables. It used to carry a
    // whole second microstep for exactly this shape, with its own dedup set
    // and buffers. The chart is of the compiled class, so the machine a host
    // names is printed after the policy as its own body (docs/adr/0168, stage
    // 3), which keeps its configuration as bits and answers
    // `get_active_states` from them; what is held here is the policy the
    // runtime's microstep reads, everything before that machine.
    //
    // The chart is p(0) > r1(1), r2(2), and its rows are r1's `go` (0), r2's
    // `go` (1) and the document's initial transition (2). Its one event, `go`,
    // is 0 and the null event 1: p's range of written transitions is empty,
    // r1's is row 0 and r2's row 1, and both answer the one list, `go`.
    let model = parse(PARALLEL_FSM, "parallel_microstep");
    for no_std in [false, true] {
        let code = without_entry_names(&generate(&model, &template_dir(), no_std).expect("render"));
        let policy = code
            .split_once("// The machine a host names (docs/adr/0159)")
            .map(|(policy, _)| policy)
            .expect("the machine a host names is printed after the policy");
        for expected in [
            "selection: Some(SelectionRows {",
            "first_written: &[TransitionId(0), TransitionId(0), TransitionId(1), TransitionId(2)],",
            "triggers: &[TriggerRow::at(0), TriggerRow::at(0), TriggerRow::NONE],",
            "trigger_events: &[TriggerEvent::count(1), TriggerEvent::new(EventId(0))],",
            "transition: ::sce_rust_runtime::TransitionId,",
            // No state of the chart has exit content, so the hook reads none
            // of what it is handed and names each parameter unread.
            "fn execute_exit_actions(\n        &mut self,\n        \
             _state: ::sce_rust_runtime::StateId,\n        \
             _sce_event_data: (),\n        \
             _engine: &mut sce_rust_runtime::EngineState<Self>,\n    ) {",
        ] {
            assert!(
                code.contains(expected),
                "emit (no_std={no_std}) must carry `{expected}`:\n{code}"
            );
        }
        for procedure in [
            "fn remove_conflicting_transitions",
            "fn compute_exit_set",
            "fn execute_microstep",
            "fn try_transition_in_state",
            "SceDedupSet",
            "EnabledTransition",
            "EntryTarget",
            "fn get_parent(",
            "fn is_final_state(",
            "fn is_compound_state(",
            "fn is_parallel_state(",
            "fn get_child_states(",
            "fn get_initial_targets(",
            "fn get_document_initial_targets(",
            "fn get_history_parent(",
            "fn get_history_default_targets(",
            "fn get_document_order(",
            "fn history_value(",
            "fn get_active_states(",
            "fn set_active_states(",
            "fn activate(",
            "fn deactivate(",
            "configuration_before_exit",
            "PolicyDocument",
            // The selection is the runtime's, from the rows above, and no
            // transition here has a guard to ask of the machine.
            "fn first_enabled_transition(",
            "fn guard_holds(",
        ] {
            assert!(
                !policy.contains(procedure),
                "emit (no_std={no_std}) must not carry `{procedure}` — the microstep is the runtime's"
            );
        }
    }
}

/// A document with entry, exit and history default content, so every behaviour
/// hook the runtime's procedures call is emitted. Sorted, its events are
/// `back`, `go` and `left`, then the null event. `s1` takes `left` into
/// itself, not back into `s0`, whose entry would raise `go` again: what the
/// machine raises for itself ends, so a bare-metal build has a depth.
const HOOK_NUMBERS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0" name="hook_numbers">
  <state id="s0">
    <onentry><raise event="go"/></onentry>
    <onexit><raise event="left"/></onexit>
    <transition event="go" target="p"/>
  </state>
  <state id="p">
    <history id="h">
      <transition target="s1"><raise event="back"/></transition>
    </history>
    <state id="s1">
      <transition event="left" target="s1"/>
    </state>
  </state>
</scxml>
"#;

/// The behaviour hooks are handed the numbers the tables are indexed by, and
/// match on the constants written beside each enum from its discriminant
/// (docs/adr/0123): structure and behaviour are one numbering, so the engine
/// converts nothing to call them. The enums stay the machine's names.
#[test]
fn rust_template_hooks_match_on_the_numbers_the_tables_are_indexed_by() {
    // Analysed, as the command line does before it renders: the analysis is
    // what resolves a transition's descriptor to the events it matches.
    let mut model = parse(HOOK_NUMBERS, "hook_numbers");
    sce_build::analyzer::analyze(&mut model, "hook_numbers");
    for no_std in [false, true] {
        let code = without_entry_names(&generate(&model, &template_dir(), no_std).expect("render"));
        for expected in [
            // One constant for each variant, written from the variant.
            "pub const ID_S0: ::sce_rust_runtime::StateId = \
             ::sce_rust_runtime::StateId(Self::S0 as u16);",
            "pub const ID_S1: ::sce_rust_runtime::StateId = \
             ::sce_rust_runtime::StateId(Self::S1 as u16);",
            "pub const ID_H: ::sce_rust_runtime::HistoryId = \
             ::sce_rust_runtime::HistoryId(Self::H as u16);",
            "pub const ID_Go: ::sce_rust_runtime::EventId = \
             ::sce_rust_runtime::EventId(Self::Go as u16);",
            "pub const ID_Null: ::sce_rust_runtime::EventId = \
             ::sce_rust_runtime::EventId(Self::Null as u16);",
            // The hooks take the numbers.
            "fn execute_entry_actions(&mut self, state: ::sce_rust_runtime::StateId,",
            "fn execute_history_default_content(&mut self, history: ::sce_rust_runtime::HistoryId,",
            // And match on them, each calling the state's content, a function
            // of its own (docs/adr/0175, D8).
            "HookNumbersState::ID_S0 => self.sce_on_entry_S0(sce_event_data, engine, is_default_entry),",
            "HookNumbersState::ID_S0 => self.sce_on_exit_S0(sce_event_data, engine),",
            "fn sce_on_entry_S0(&mut self,",
            "HookNumbersHistory::ID_H => {",
            // What enables a transition is rows of the same numbers
            // (docs/adr/0127): s0(0), p(1), s1(2); s0's `go` is row 0 and s1's
            // `left` row 1; `back` is event 0, `go` 1, `left` 2.
            "first_written: &[TransitionId(0), TransitionId(1), TransitionId(1), TransitionId(2)],",
            "triggers: &[TriggerRow::at(0), TriggerRow::at(2), TriggerRow::NONE, \
             TriggerRow::NONE, TriggerRow::NONE],",
            "trigger_events: &[TriggerEvent::count(1), TriggerEvent::new(EventId(1)), \
             TriggerEvent::count(1), TriggerEvent::new(EventId(2))],",
        ] {
            assert!(
                code.contains(expected),
                "emit (no_std={no_std}) must carry `{expected}`:\n{code}"
            );
        }
        for typed in [
            "HookNumbersState::S0 => {",
            "HookNumbersHistory::H => {",
            // No event is compared in the machine: the rows are read by the
            // runtime's selection.
            "event == HookNumbersEvent::",
        ] {
            assert!(
                !code.contains(typed),
                "emit (no_std={no_std}) must not match a hook's argument as the enum \
                 (`{typed}`)"
            );
        }
    }
}

#[test]
fn rust_template_emits_profile_neutral_collection_aliases() {
    // Core of the single-emit portability contract: a parallel chart's active
    // set names the profile-resolving `BoundedVec` alias identically under both
    // codegen modes, and NEITHER emit names a std or heapless collection
    // directly — the no_std-only `sce_rust_runtime::heapless` re-export's
    // presence in a no_std emit was the `E0433: cannot find heapless in
    // sce_rust_runtime` bug against the std runtime. `sce-portable-emit-probe`
    // is the compile-level twin gate.
    let model = parse(PARALLEL_FSM, "parallel_neutral");
    for no_std in [false, true] {
        let code = generate(&model, &template_dir(), no_std).expect("render");
        // The configuration a host observes is the machine's own
        // Configuration, sized to its tree (p, r1 and r2); the engine keeps
        // the configuration itself, so the policy holds no active set
        // (docs/adr/0064).
        assert!(
            code.contains(
                "pub type ParallelNeutralConfiguration = \
                 ::sce_rust_runtime::helpers::hierarchy::BoundedVec<ParallelNeutralState, 3>;"
            ),
            "emit (no_std={no_std}) must name BoundedVec for the configuration"
        );
        assert!(
            code.contains("type Configuration = ParallelNeutralConfiguration;"),
            "emit (no_std={no_std}) must answer the configuration in the machine's own \
             Configuration"
        );
        for own_set in ["active_states:", "self.active_states"] {
            assert!(
                !code.contains(own_set),
                "emit (no_std={no_std}) must not keep an active set of its own (`{own_set}`)"
            );
        }
        assert!(
            !code.contains("sce_rust_runtime::heapless"),
            "emit (no_std={no_std}) must not reference the no_std-only heapless re-export"
        );
        assert!(
            !code.contains("std::collections::HashSet"),
            "emit (no_std={no_std}) must not name std::collections::HashSet directly"
        );
    }
}

/// The lines of `code` that start, once their indentation is trimmed, with
/// `head`, trimmed, in the order they are emitted.
fn lines_starting(code: &str, head: &str) -> Vec<String> {
    code.lines()
        .map(str::trim)
        .filter(|line| line.starts_with(head))
        .map(str::to_string)
        .collect()
}

/// The variants of the enum `pub enum <name> {` declares, each line trimmed,
/// without its comments and attributes.
fn enum_variants(code: &str, name: &str) -> Vec<String> {
    let open = format!("pub enum {name} {{");
    code.lines()
        .skip_while(|line| line.trim() != open)
        .skip(1)
        .take_while(|line| line.trim() != "}")
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// The error events the tables name are exactly those whose names begin with
/// `error.` (§3.12.2), numbered as the enum numbers them (docs/adr/0068): not a
/// name that has the word without the dot, nor one that has `error.` further
/// in. The null event is numbered last.
#[test]
fn rust_template_names_the_error_events_by_their_prefix() {
    // Sorted, the events are error.custom (0), errorless (1), go (2) and
    // not.error.here (3); the null event is 4.
    let model = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" name="error_names">
  <state id="s">
    <transition event="go" target="s"/>
    <transition event="error.custom" target="s"/>
    <transition event="errorless" target="s"/>
    <transition event="not.error.here" target="s"/>
  </state>
</scxml>"#,
        "error_names",
    );
    for no_std in [false, true] {
        let code = without_entry_names(&generate(&model, &template_dir(), no_std).expect("render"));
        assert_eq!(
            enum_variants(&code, "ErrorNamesEvent"),
            [
                "ErrorCustom = 0,",
                "Errorless = 1,",
                "Go = 2,",
                "NotErrorHere = 3,",
                "Null = 4,"
            ],
            "emit (no_std={no_std}): the events, sorted"
        );
        assert_eq!(
            lines_starting(&code, "error_events:"),
            ["error_events: &[::sce_rust_runtime::EventId(0),],"],
            "emit (no_std={no_std}): only `error.custom` is an error event"
        );
        assert_eq!(
            lines_starting(&code, "null_event:"),
            ["null_event: ::sce_rust_runtime::EventId(4),"],
            "emit (no_std={no_std}): the null event"
        );
    }
}

/// A transition with more than one target names its list in the pool, which
/// holds the list's length and then its targets; one with a single target holds
/// it in its row, and the pool holds nothing for it (docs/adr/0067).
#[test]
fn rust_template_puts_only_lists_of_targets_in_the_pool() {
    // p = 0, x = 1, x1 = 2, x2 = 3, y = 4, y1 = 5, y2 = 6. Row 0 is x2's
    // transition to x1 and y1; rows 1 and 2 the initial transitions of x and y;
    // row 3 the document's.
    let model = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" name="two_targets">
  <parallel id="p">
    <state id="x">
      <state id="x1"/>
      <state id="x2"><transition event="go" target="x1 y1"/></state>
    </state>
    <state id="y">
      <state id="y1"/>
      <state id="y2"/>
    </state>
  </parallel>
</scxml>"#,
        "two_targets",
    );
    for no_std in [false, true] {
        let code = without_entry_names(&generate(&model, &template_dir(), no_std).expect("render"));
        assert_eq!(
            lines_starting(&code, "TransitionRow::new("),
            [
                "TransitionRow::new(Some(StateId(3)), Target::list(0), false, false),",
                "TransitionRow::new(Some(StateId(1)), Target::state(StateId(2)), false, false),",
                "TransitionRow::new(Some(StateId(4)), Target::state(StateId(5)), false, false),",
                "TransitionRow::new(None, Target::state(StateId(0)), false, false),",
            ],
            "emit (no_std={no_std}): the transition rows"
        );
        assert!(
            code.contains(
                "targets: &[Target::count(2), Target::state(StateId(2)), \
                 Target::state(StateId(5))],"
            ),
            "emit (no_std={no_std}): the pool holds the one list, its length first"
        );
    }
}

#[test]
fn rust_template_sizes_the_microstep_to_the_documents_state_tree() {
    // The runtime names no capacity of its own for the buffers of Appendix D's
    // microstep, and reads a document only as its tables (docs/adr/0064): the
    // generator reads the document's tree (`sce_build::document_tables`,
    // `sce_build::microstep_bounds`) and writes the rows and the sizes on the
    // machine. The MCU probe machine is a `<parallel>` of three regions, one of
    // them holding a second `<parallel>`, numbered in document order:
    //
    //   top(0) (parallel)
    //     ra(1) > a1(2) a2(3) a3(4)      + ha_deep, deep history (0)
    //     rb(5) > b1(6) b2(7)            + hb_shallow, shallow history (1)
    //     rc(8) > pc(9) (parallel) > c1(10) c2(11)
    //
    // so the largest configuration is top, ra and a state of it, rb and a state
    // of it, rc, pc, c1 and c2 (9), a selection takes one transition from each
    // of the four atomic states a configuration holds, and two parents have a
    // history. The walks over the entry set run over a stack of three steps for
    // each of the four levels, one for each of the two histories and three of
    // headroom: 17. Every set of states the runtime keeps, the configuration
    // and each history's record among them, is a bit vector of the twelve
    // states, so the workspace and the run store are sized by that count.
    // No row lists a state's children: the numbering is a pre-order walk, so
    // they follow from each state's last descendant.
    let model = parse(
        include_str!("fixtures/no_std/parallel_history_probe.scxml"),
        "parallel_history_probe",
    );
    let state_row = |parent: Option<u16>, kind: &str, last: u16, initial: Option<u16>| {
        let parent = match parent {
            Some(p) => format!("Some(StateId({p}))"),
            None => "None".to_string(),
        };
        let initial = match initial {
            Some(t) => format!("Some(TransitionId({t}))"),
            None => "None".to_string(),
        };
        format!("StateRow::new({parent}, StateKind::{kind}, StateId({last}), {initial}),")
    };
    // A transition with one target holds it in its row (docs/adr/0067).
    let transition_row = |source: Option<u16>, target: &str| {
        let source = match source {
            Some(s) => format!("Some(StateId({s}))"),
            None => "None".to_string(),
        };
        format!("TransitionRow::new({source}, {target}, false, false),")
    };
    let state = |id: u16| format!("Target::state(StateId({id}))");
    let history = |id: u16| format!("Target::history(HistoryId({id}))");
    for no_std in [false, true] {
        let code = without_entry_names(&generate(&model, &template_dir(), no_std).expect("render"));
        assert_eq!(
            enum_variants(&code, "ParallelHistoryProbeState"),
            [
                "Top = 0,", "Ra = 1,", "A1 = 2,", "A2 = 3,", "A3 = 4,", "Rb = 5,", "B1 = 6,",
                "B2 = 7,", "Rc = 8,", "Pc = 9,", "C1 = 10,", "C2 = 11,",
            ],
            "emit (no_std={no_std}): the states are declared in document order, numbered by it"
        );
        assert_eq!(
            enum_variants(&code, "ParallelHistoryProbeHistory"),
            ["HaDeep = 0,", "HbShallow = 1,"],
            "emit (no_std={no_std}): the histories are numbered by their ids' order"
        );
        // Each event is numbered by its place in the enum, the null event
        // last, and `EVENTS` lists them in that order.
        let events = enum_variants(&code, "ParallelHistoryProbeEvent");
        assert_eq!(
            events.last().map(String::as_str),
            Some(format!("Null = {},", events.len() - 1).as_str()),
            "emit (no_std={no_std}): the null event is numbered after every named event"
        );
        for (number, variant) in events.iter().enumerate() {
            assert!(
                variant.ends_with(&format!(" = {number},")),
                "emit (no_std={no_std}): `{variant}` is numbered by its place"
            );
        }
        assert!(
            code.contains("ParallelHistoryProbeEvent::Null,\n    ];"),
            "emit (no_std={no_std}): `EVENTS` ends with the null event"
        );
        // The tables name the null event and the `error.*` events by the same
        // numbers (docs/adr/0068). The document's `error.*` events are the
        // enum's `Error…` variants: it names no event that begins with `error`
        // without the dot.
        let error_events: String = events
            .iter()
            .enumerate()
            .filter(|(_, variant)| variant.starts_with("Error"))
            .map(|(number, _)| format!("::sce_rust_runtime::EventId({number}),"))
            .collect();
        assert!(
            !error_events.is_empty(),
            "the fixture names `error.communication`"
        );
        assert_eq!(
            lines_starting(&code, "null_event:"),
            [format!(
                "null_event: ::sce_rust_runtime::EventId({}),",
                events.len() - 1
            )],
            "emit (no_std={no_std}): the null event"
        );
        assert_eq!(
            lines_starting(&code, "error_events:"),
            [format!("error_events: &[{error_events}],")],
            "emit (no_std={no_std}): the error events"
        );
        assert_eq!(
            lines_starting(&code, "StateRow::new("),
            [
                state_row(None, "Parallel", 11, None),
                state_row(Some(0), "Compound", 4, Some(14)),
                state_row(Some(1), "Atomic", 2, None),
                state_row(Some(1), "Atomic", 3, None),
                state_row(Some(1), "Atomic", 4, None),
                state_row(Some(0), "Compound", 7, Some(15)),
                state_row(Some(5), "Atomic", 6, None),
                state_row(Some(5), "Atomic", 7, None),
                state_row(Some(0), "Compound", 11, Some(16)),
                state_row(Some(8), "Parallel", 11, None),
                state_row(Some(9), "Atomic", 10, None),
                state_row(Some(9), "Atomic", 11, None),
            ],
            "emit (no_std={no_std}): the state rows"
        );
        assert_eq!(
            lines_starting(&code, "HistoryRow::new("),
            [
                "HistoryRow::new(StateId(1), TransitionId(17), true),",
                "HistoryRow::new(StateId(5), TransitionId(18), false),",
            ],
            "emit (no_std={no_std}): the history rows"
        );
        // The written transitions by source (a1's four, a2's two, a3's, b1's,
        // b2's two, c1's two, c2's two), then the initial transitions of ra,
        // rb and rc, the defaults of ha_deep and hb_shallow, and the
        // document's: each one target, held in its row.
        let rows = [
            (Some(2), state(3)),
            (Some(2), state(4)),
            (Some(2), state(3)),
            (Some(2), state(4)),
            (Some(3), state(2)),
            (Some(3), history(0)),
            (Some(4), state(2)),
            (Some(6), state(7)),
            (Some(7), state(6)),
            (Some(7), history(1)),
            (Some(10), state(10)),
            (Some(10), state(10)),
            (Some(11), state(11)),
            (Some(11), state(11)),
            (Some(1), state(2)),
            (Some(5), state(6)),
            (Some(8), state(9)),
            (Some(1), state(2)),
            (Some(5), state(6)),
            (None, state(0)),
        ];
        assert_eq!(
            lines_starting(&code, "TransitionRow::new("),
            rows.iter()
                .map(|(source, target)| transition_row(*source, target))
                .collect::<Vec<_>>(),
            "emit (no_std={no_std}): the transition rows"
        );
        for expected in [
            // No transition has more than one target, so the pool is empty.
            "targets: &[],",
            // The document has a `<history>` and a `<parallel>`, so its tables
            // carry the procedures of both (docs/adr/0066), and its microsteps'
            // sets are computed by the general walk, with no entry rows
            // (docs/adr/0125).
            "walk: &::sce_rust_runtime::GENERAL_WALK,\n        \
             entry_rows: &[],\n        \
             entry_paths: &[],\n        \
             history: Some(&::sce_rust_runtime::HISTORY),\n        \
             parallel: Some(&::sce_rust_runtime::PARALLEL),\n        \
             selection: Some(SelectionRows {",
            // The general walk selects from the selection rows and carries no
            // candidate rows (docs/adr/0135).
            "candidates: None,",
            "pub const PARALLEL_HISTORY_PROBE_TABLES: ::sce_rust_runtime::DocumentTables<'static> \
             = {",
            "const TABLES: &'static ::sce_rust_runtime::DocumentTables<'static> = \
             &PARALLEL_HISTORY_PROBE_TABLES;",
            "type Workspace = ::sce_rust_runtime::Workspace<\
             { ::sce_rust_runtime::state_scratch(12) }, 4, 17, 2>;",
            "type RunStore = ::sce_rust_runtime::RunStore<\
             { ::sce_rust_runtime::state_words(12) }, \
             { ::sce_rust_runtime::record_words(12, 2) }, 2>;",
            "pub type ParallelHistoryProbeConfiguration = \
             ::sce_rust_runtime::helpers::hierarchy::BoundedVec<ParallelHistoryProbeState, 9>;",
            "ParallelHistoryProbeHistory::HaDeep,\n        ParallelHistoryProbeHistory::HbShallow,\n    ];",
            "::sce_rust_runtime::StateId(state as u16)",
            "::sce_rust_runtime::HistoryId(history as u16)",
            "::sce_rust_runtime::EventId(event as u16)",
        ] {
            assert!(
                code.contains(expected),
                "emit (no_std={no_std}) must carry `{expected}`"
            );
        }
        for gone in [
            "MAX_CONFIGURATION",
            "MAX_ENABLED",
            "MAX_DEPTH",
            "type EnabledSet",
            "type HistoryDefaults",
            "type EntryWalk",
            "history_ha_deep",
            "history_hb_shallow",
            // Fields the tables no longer hold: the children follow from the
            // pre-order numbering, a history's record is a set of states, and
            // the buffer sizes are the policy's types.
            "children: &[",
            "record: Span",
            // A row's targets are no span into a pool (docs/adr/0067).
            "Span {",
            "history_records",
            "max_configuration:",
            "max_walk:",
            "Target::State(",
            "Target::History(",
        ] {
            assert!(
                !code.contains(gone),
                "emit (no_std={no_std}) must not carry `{gone}`: the runtime reads the tables"
            );
        }
    }

    // A flat machine holds one state and enables one transition, whatever the
    // size of a constant the runtime might once have chosen; its sets of
    // states are bit vectors of its two states; it has no history, so no
    // record and an uninhabited history type.
    let flat = without_entry_names(
        &generate(&parse(PLAIN_FSM, "plain_bounds"), &template_dir(), true)
            .expect("template render must succeed"),
    );
    assert_eq!(
        enum_variants(&flat, "PlainBoundsState"),
        ["S0 = 0,", "S1 = 1,"]
    );
    assert_eq!(
        lines_starting(&flat, "StateRow::new("),
        [
            state_row(None, "Atomic", 0, None),
            state_row(None, "Atomic", 1, None),
        ]
    );
    assert_eq!(
        lines_starting(&flat, "TransitionRow::new("),
        [
            transition_row(Some(0), &state(1)),
            transition_row(None, &state(0))
        ]
    );
    assert!(lines_starting(&flat, "HistoryRow::new(").is_empty());
    for expected in [
        "targets: &[],",
        "initial: TransitionId(1),",
        // No event whose name begins with `error.`.
        "error_events: &[],",
        // Neither a `<history>` nor a `<parallel>`: neither procedure set
        // (docs/adr/0066).
        "history: None,",
        "parallel: None,",
        // And one target a transition, so the document fixes its microsteps'
        // sets: the row walk, each transition's entry path in the pool once,
        // its length first (docs/adr/0125).
        "walk: &::sce_rust_runtime::ROW_WALK,",
        "entry_rows: &[EntryRow::at(0), EntryRow::at(2)],",
        "entry_paths: &[EntryStep::count(1), EntryStep::new(StateId(1), false), \
         EntryStep::count(1), EntryStep::new(StateId(0), false)],",
        // The row walk selects from candidate rows and carries no selection
        // rows (docs/adr/0135): `s0` answers `go` (0) with its transition 0,
        // `s1` answers nothing, so `s0` has one cell and `s1` none.
        "selection: None,",
        "candidates: Some(CandidateRows {",
        "first_cell: &[0, 1, 1],",
        "cells: &[CandidateCell::new(EventId(0), 0)],",
        "candidates: &[Candidate::count(1), Candidate::new(TransitionId(0))],",
        "pub type PlainBoundsConfiguration = \
         ::sce_rust_runtime::helpers::hierarchy::BoundedVec<PlainBoundsState, 1>;",
        // The row walk builds no set and walks no stack, so the workspace holds
        // the enabled set alone (docs/adr/0125).
        "type Workspace = ::sce_rust_runtime::Workspace<0, 1, 0, 0>;",
        "type RunStore = ::sce_rust_runtime::RunStore<\
         { ::sce_rust_runtime::state_words(2) }, \
         { ::sce_rust_runtime::record_words(2, 0) }, 0>;",
        "type History = sce_rust_runtime::NoHistory;",
        "const HISTORIES: &'static [Self::History] = &[];",
        "match history {}",
    ] {
        assert!(
            flat.contains(expected),
            "a flat machine must carry `{expected}`"
        );
    }
    assert!(
        !flat.contains("SelectionRows {"),
        "a machine of the row walk carries no selection rows (docs/adr/0135)"
    );
}

/// The `_MAX_SELECTED` a C11 machine is sized by.
fn c11_max_selected(model: &sce_build::model::SCXMLModel, stem: &str) -> String {
    let out = sce_build::generator::generate_c11(
        model,
        &sce_build::find_template_dir_for(sce_build::generator::Language::C11),
        stem,
        None,
    )
    .expect("C11 render");
    let source = out
        .files
        .iter()
        .find(|(name, _)| name.ends_with("_sm.c"))
        .map(|(_, code)| code.as_str())
        .expect("a C11 source file");
    source
        .lines()
        .find_map(|line| {
            let rest = line.strip_prefix("#define ")?;
            let (name, value) = rest.split_once(' ')?;
            name.ends_with("_MAX_SELECTED").then(|| value.to_string())
        })
        .expect("a `_MAX_SELECTED` definition")
}

#[test]
fn c11_template_sizes_a_selection_by_the_bound_the_rust_policy_carries() {
    // One bound, one function: the C11 selection, filter and entry buffers hold
    // `MicrostepBounds::enabled`, the number the Rust policy writes as
    // `MAX_ENABLED`. The document's atomic state count is not that bound, since a
    // configuration holds one path through the tree, so a compound state of many
    // leaves enables one transition and not one per leaf.
    let probe = parse(
        include_str!("fixtures/no_std/parallel_history_probe.scxml"),
        "parallel_history_probe",
    );
    assert_eq!(
        c11_max_selected(&probe, "parallel_history_probe"),
        "4u",
        "four atomic states are active at once in the probe's largest configuration"
    );

    let wide = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0"><transition event="go" target="s1"/></state>
  <state id="s1"><transition event="go" target="s2"/></state>
  <state id="s2"><transition event="go" target="s3"/></state>
  <state id="s3"><transition event="go" target="s4"/></state>
  <state id="s4"/>
</scxml>"#,
        "wide_flat",
    );
    assert_eq!(
        c11_max_selected(&wide, "wide_flat"),
        "1u",
        "five sibling states are never active together"
    );
}

/// A sce-static document that asks `In()` in a `<send>` param, inside a
/// `<foreach>` (an `<assign>` and an `<if>` of its body) and in an `<invoke>`
/// param handed to its child.
const IN_EVERYWHERE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="running" datamodel="sce-static" name="in_everywhere">
  <datamodel>
    <data id="picked" sce:type="list&lt;uint8&gt;" sce:capacity="4"/>
    <data id="hits" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="seen" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="running">
    <invoke type="scxml" id="child">
      <param name="flag" expr="In('running')"/>
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               version="1.0" initial="waiting" datamodel="sce-static">
          <datamodel>
            <data id="flag" sce:type="bool" expr="false"/>
          </datamodel>
          <state id="waiting">
            <transition cond="flag" target="leaf"/>
          </state>
          <final id="leaf"/>
        </scxml>
      </content>
    </invoke>
    <transition event="walk" type="internal">
      <foreach array="picked" item="v">
        <assign location="seen" expr="In('running')"/>
        <if cond="In('running')">
          <assign location="hits" expr="hits + v"/>
        </if>
      </foreach>
      <send event="report">
        <param name="busy" expr="In('running')"/>
      </send>
    </transition>
    <transition event="report" type="internal">
      <assign location="hits" expr="hits + 1"/>
    </transition>
    <transition event="done.invoke.child" type="internal"/>
  </state>
</scxml>
"#;

/// Every file the Rust backend writes for the document at `path`, joined.
fn rust_output(path: &Path) -> Result<String, String> {
    let output = sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a UTF-8 path"),
        &template_dir(),
        sce_build::generator::Language::Rust,
    )
    .map_err(|refusal| refusal.to_string())?;
    Ok(output
        .files
        .iter()
        .map(|(_, code)| code.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

#[test]
fn rust_asks_the_engine_for_every_in_the_static_lowering_writes() {
    // docs/adr/0064: the configuration is the engine's, so a generated machine
    // has no `is_state_active` of its own. The sce-static lowering spells an
    // In() as a call of it wherever an expression stands, and every template
    // site that writes lowered text turns it into the engine's test of the
    // state's variant (`rust_in_predicate`); one site that did not would leave
    // a call of a method that does not exist.
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("in_everywhere.scxml");
    std::fs::write(&path, IN_EVERYWHERE).expect("write the document");
    let code = rust_output(&path).expect("the document generates");
    assert!(
        !code.contains("is_state_active("),
        "every In() is asked of the engine:\n{code}"
    );
    // The send's param, the foreach's assignment and condition, and the
    // invoke's param: four tests of the one state.
    assert!(
        code.matches("engine.is_active(InEverywhereState::Running)")
            .count()
            >= 4,
        "each In() names the state's variant:\n{code}"
    );

    // And every document of the fixtures that asks In() and generates for
    // Rust.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut pending = vec![fixtures];
    let mut generated: Vec<String> = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("read a fixture directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("scxml") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read a fixture");
            if !text.contains("In(") {
                continue;
            }
            // A fixture written for another backend, or to be refused, is
            // not a Rust machine.
            let Ok(code) = rust_output(&path) else {
                continue;
            };
            assert!(
                !code.contains("is_state_active("),
                "{}: every In() is asked of the engine",
                path.display()
            );
            generated.push(path.display().to_string());
        }
    }
    assert!(
        generated
            .iter()
            .any(|p| p.ends_with("static_datamodel/static_counter.scxml")),
        "the sweep reached the sce-static counter, whose guard asks In(): {generated:?}"
    );
}

#[test]
fn rust_template_builds_a_bare_metal_machine_in_a_constant_expression() {
    // A `static` holds the machine and its engine, so nothing runs at start-up
    // and no copy is made on a stack (`Engine::new_const`). The generated policy
    // supplies a constant constructor of its own, and only where every field
    // starts at a constant: the bare-metal profile, with no typed payload and no
    // datamodel variable. The engine needs nothing else of it: its queues start
    // at their storage type's constant (docs/adr/0070).
    let bare = generate(&parse(PLAIN_FSM, "plain_const"), &template_dir(), true)
        .expect("template render must succeed");
    for expected in [
        "pub const fn new_const(session_id: &'static str) -> Self {",
        "const fn build(session_id: &'static str) -> Self {",
        // The state the engine names before it initialises is a number in the
        // tables, so the constant engine needs no constant of the state type.
        "default_state: ::sce_rust_runtime::StateId(PlainConstState::",
        // The tables are a constant the policy refers to (docs/adr/0064): a
        // `static` could not be, on the toolchain the runtime supports.
        "pub const PLAIN_CONST_TABLES: ::sce_rust_runtime::DocumentTables<'static> = {",
        "const TABLES: &'static ::sce_rust_runtime::DocumentTables<'static> = &PLAIN_CONST_TABLES;",
    ] {
        assert!(
            bare.contains(expected),
            "a bare-metal machine must carry `{expected}`"
        );
    }
    assert!(
        !bare.contains("static PLAIN_CONST_TABLES"),
        "a constant cannot refer to a static before Rust 1.83"
    );
    assert!(
        !bare.contains("ConstStatePolicy"),
        "the engine's queues are their storage type's constant, so a policy declares none"
    );

    // Under std the engine holds a hash set and a registry no constant
    // expression can build, so the machine has no constant constructor either.
    let hosted = generate(&parse(PLAIN_FSM, "plain_const"), &template_dir(), false)
        .expect("template render must succeed");
    for absent in ["new_const", "const fn build"] {
        assert!(
            !hosted.contains(absent),
            "a std machine must not carry `{absent}`"
        );
    }
}

#[test]
fn rust_template_builds_no_string_for_a_send_id_or_an_origin() {
    // A `<send>` names an id and stamps an origin, and the bare-metal profile keeps
    // neither on the event it raises. An owned string for each (`SceString`, a
    // buffer of the string bound) made at the send site and cloned into metadata
    // that drops it sat in the frame of the action, several times over where an
    // entry block holds several sends; the id is text, borrowed, and the engine
    // builds the one string it stores. The MCU probe's worst-case stack and
    // `.text` hold the same fact from the object's side.
    let mut model = parse(
        include_str!("fixtures/no_std/parallel_history_probe.scxml"),
        "parallel_history_probe",
    );
    // Analysed, as the command line does before it renders: whether the document
    // cancels is what decides whether the scheduler keeps its sends' ids.
    sce_build::analyzer::analyze(&mut model, "parallel_history_probe");
    let code = generate(&model, &template_dir(), true).expect("render");
    assert!(
        code.contains("let send_id: &str = \"__send_0\";"),
        "a generated send id is text"
    );
    // A delayed send hands its id over and gets none back: the scheduler's other
    // entry point returns an owned string, a buffer of the string bound that the
    // send site would drop, on the stack of the deepest call chain.
    assert!(
        code.contains("engine.schedule_event_as("),
        "a delayed send names its id and takes none back"
    );
    assert!(
        !code.contains("engine.schedule_event("),
        "a delayed send must not take an owned id back"
    );
    // The probe cancels, so the scheduler keeps its sends' ids, and keeps them in
    // the document's own size: its longest is `d_delayed`, nine bytes, where a
    // buffer of the string bound would be 256 for each slot of the scheduler.
    assert!(
        code.contains("type ScheduledSendId = ::sce_rust_runtime::SendIdString<9>;"),
        "the cancel key is the document's longest send id"
    );
    assert!(
        !code.contains("type ScheduledSendId = sce_rust_runtime::SceString;"),
        "the cancel key must not be a buffer of the string bound"
    );
    for owned in [
        "let send_id = ::sce_rust_runtime::sce_string_from_str(",
        "EventMetadata::external(send_id.clone()",
        "&::sce_rust_runtime::SceString::new()",
    ] {
        assert!(
            !code.contains(owned),
            "a bare-metal emission must not build `{owned}` for a send"
        );
    }
}

/// A delay postpones a send and does not change where it goes. A
/// `<send target="#_internal">` with a delay is armed on the delayed-send queue
/// under its id, so a `<cancel>` reaches it, and joins the internal queue when
/// it comes due, under both profiles alike. Turns red if the bare-metal
/// emission raises it at once, which drops the delay and the id.
#[test]
fn rust_template_arms_a_delayed_send_to_the_internal_queue_on_both_profiles() {
    const INTERNAL_TIMER_FSM: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="waiting">
  <state id="waiting">
    <onentry>
      <send event="tock" target="#_internal" id="t" delay="1s"/>
    </onentry>
    <transition event="tock" target="done"/>
    <transition event="stop" target="done">
      <cancel sendid="t"/>
    </transition>
  </state>
  <state id="done"/>
</scxml>
"##;
    for no_std in [true, false] {
        let mut model = parse(INTERNAL_TIMER_FSM, "internal_timer");
        sce_build::analyzer::analyze(&mut model, "internal_timer");
        let code = generate(&model, &template_dir(), no_std).expect("render");
        assert!(
            code.contains("engine.schedule_internal_as("),
            "a delayed send to #_internal is armed under its id (no_std: {no_std})"
        );
        for line in code.lines() {
            assert!(
                !(line.contains("raise_with(") && line.contains("Event::Tock")),
                "a delayed send to #_internal must not be raised at once (no_std: {no_std}): {line}"
            );
        }
        assert!(
            !code.contains("ScheduledRoute::InternalQueue"),
            "one call arms it on both profiles, and the route is the runtime's (no_std: {no_std})"
        );
    }
}

/// The engine's delayed-send queue and donedata slot are the policy's, chosen by
/// what the document uses: a machine that can arm no delayed send keeps no
/// queue (`NoDelayedSends`), one with no `<donedata>` on a top-level `<final>`
/// keeps no slot (`NoDoneData`), and every other keeps the one it fills. Under
/// the bare-metal profile the two were 528 B and 260 B of every engine.
#[test]
fn rust_template_chooses_the_scheduler_and_the_donedata_slot_by_what_the_document_uses() {
    const DELAYED_SEND_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0">
    <onentry>
      <send event="go" delay="1s"/>
    </onentry>
    <transition event="go" target="s1"/>
  </state>
  <state id="s1"/>
</scxml>
"#;
    // A `<cancel>` with no delayed send of its own document finds nothing, so
    // the machine keeps no queue for it to look in (docs/adr/0132).
    const CANCEL_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0">
    <onentry>
      <cancel sendid="t"/>
    </onentry>
    <transition event="go" target="s1"/>
  </state>
  <state id="s1"/>
</scxml>
"#;
    const TOP_LEVEL_DONEDATA_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0">
    <transition event="go" target="f"/>
  </state>
  <final id="f">
    <donedata><content>done</content></donedata>
  </final>
</scxml>
"#;
    // A `<final>` inside a compound state raises `done.state.<parent>` with its
    // data and keeps nothing for a parent session.
    const NESTED_DONEDATA_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="c">
  <state id="c" initial="s0">
    <state id="s0">
      <transition event="go" target="f"/>
    </state>
    <final id="f">
      <donedata><content>done</content></donedata>
    </final>
  </state>
</scxml>
"#;
    const NO_SCHEDULER: &str = "type Scheduler = sce_rust_runtime::NoDelayedSends;";
    // The delayed send of `DELAYED_SEND_FSM` is in a state no transition enters
    // again, so one waits at most, and the queue is of that capacity
    // (docs/adr/0132).
    const PULL_SCHEDULER: &str =
        "type Scheduler = sce_rust_runtime::PullScheduler<Self::ScheduledSendId, ";
    const NO_SLOT: &str = "type DoneData = sce_rust_runtime::NoDoneData;";
    const STRING_SLOT: &str = "type DoneData = ::sce_rust_runtime::SceString;";
    const STASH: &str = "engine.stash_donedata_at_final(";

    // Analysed, as the command line does before it renders: the analysis is
    // what records whether the document delays or cancels a send.
    let render = |content: &str, label: &str, no_std: bool| {
        let mut model = parse(content, label);
        sce_build::analyzer::analyze(&mut model, label);
        generate(&model, &template_dir(), no_std).expect("template render must succeed")
    };

    for no_std in [false, true] {
        let plain = render(PLAIN_FSM, "plain_slots", no_std);
        assert!(
            plain.contains(NO_SCHEDULER),
            "no_std={no_std}: a document with no delayed send and no <cancel> keeps no queue"
        );
        assert!(
            !plain.contains("PullScheduler"),
            "no_std={no_std}: a document with no delayed send must not name a scheduler ring"
        );
        assert!(
            plain.contains(NO_SLOT),
            "no_std={no_std}: a document with no <donedata> keeps no slot"
        );

        let delayed = render(DELAYED_SEND_FSM, "delayed_slots", no_std);
        assert!(
            delayed.contains(PULL_SCHEDULER),
            "no_std={no_std}: a delayed send waits in a PullScheduler"
        );
        assert!(
            delayed.contains("PullScheduler<Self::ScheduledSendId, 1>;"),
            "no_std={no_std}: one delayed send in a state entered once waits at most once"
        );
        assert!(
            delayed.contains("type ScheduledSendId = sce_rust_runtime::ElidedSendId;"),
            "no_std={no_std}: a cancel-free queue keys its entries by the zero-size id"
        );
        assert!(
            !delayed.contains(NO_SCHEDULER),
            "no_std={no_std}: a document that delays a send must keep a queue"
        );
        assert!(
            delayed.contains(NO_SLOT),
            "no_std={no_std}: a delayed send does not need a donedata slot"
        );

        let cancel = render(CANCEL_FSM, "cancel_slots", no_std);
        assert!(
            cancel.contains(NO_SCHEDULER),
            "no_std={no_std}: a <cancel> in a document that arms nothing finds nothing, and \
             the machine keeps no queue"
        );
        assert!(
            cancel.contains("// Proven capacity 0:"),
            "no_std={no_std}: the policy says why it keeps no queue"
        );
        assert!(
            cancel.contains("type ScheduledSendId = ::sce_rust_runtime::SendIdString<"),
            "no_std={no_std}: a document that cancels keys its entries by their id"
        );
    }

    // A top-level `<final>`'s `<donedata>` waits in a slot for the parent,
    // asked of the hosted profile. Its `done` is no expression of the document,
    // so the text is finished at build time and no engine reads it.
    let top_level = render(TOP_LEVEL_DONEDATA_FSM, "top_level_donedata", false);
    assert!(
        top_level.contains(STRING_SLOT),
        "a top-level <final> with <donedata> keeps its payload for the parent in a string"
    );
    assert!(
        top_level.contains(STASH),
        "the slot is the one the top-level <final>'s entry stashes into"
    );
    assert!(
        top_level.contains(NO_SCHEDULER),
        "donedata does not need a delayed-send queue"
    );

    let nested = render(NESTED_DONEDATA_FSM, "nested_donedata", false);
    assert!(
        nested.contains(NO_SLOT),
        "a <donedata> on a nested <final> is carried by done.state and keeps no slot"
    );
    assert!(
        !nested.contains(STASH),
        "a machine with no slot must not stash into one"
    );
}

/// The internal queue's depth is what the document can raise for itself, and
/// the policy says why (docs/adr/0076); the external queue keeps the declared
/// capacity or the runtime default.
#[test]
fn rust_template_sizes_the_internal_queue_by_what_the_document_can_raise() {
    // Two `<raise>`s in two blocks, neither taken by a transition, and no
    // eventless transition: two events a microstep, one microstep.
    const RAISING_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0">
  <state id="s0">
    <transition event="go" target="s1">
      <raise event="note"/>
    </transition>
  </state>
  <state id="s1">
    <onentry>
      <raise event="arrived"/>
    </onentry>
  </state>
</scxml>
"#;
    // A raised event a transition takes into the state that raised it, whose
    // entry raises it again: no depth is proven, and the hosted internal queue,
    // which grows, follows the declared capacity as the external one does. A
    // bare-metal queue cannot grow, and the document is refused there.
    const RAISED_AND_TAKEN_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s0" sce:capacity="2">
  <state id="s0">
    <onentry>
      <raise event="go"/>
    </onentry>
    <transition event="go" target="s0"/>
    <transition event="leave" target="s1"/>
  </state>
  <state id="s1"/>
</scxml>
"#;
    const DEFAULT_EXTERNAL: &str =
        "type ExternalQueue = sce_rust_runtime::EventQueue<Self::Payload>;";
    const DECLARED_EXTERNAL: &str =
        "type ExternalQueue = sce_rust_runtime::EventQueue<Self::Payload, { EVENT_QUEUE_CAPACITY }>;";

    let render = |content: &str, label: &str, no_std: bool| {
        let mut model = parse(content, label);
        sce_build::analyzer::analyze(&mut model, label);
        generate(&model, &template_dir(), no_std).expect("template render must succeed")
    };

    for no_std in [false, true] {
        let plain = render(PLAIN_FSM, "plain_internal_queue", no_std);
        assert!(
            plain.contains("type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload, 0>;"),
            "no_std={no_std}: a document that raises nothing keeps an internal queue of no slots"
        );
        assert!(
            plain.contains("// Proven depth 0:"),
            "no_std={no_std}: the policy states the case that gave the depth"
        );
        assert!(
            plain.contains(DEFAULT_EXTERNAL),
            "no_std={no_std}: the external queue keeps the runtime default"
        );
        assert!(
            !plain.contains("type EventQueue"),
            "no_std={no_std}: the policy names two queue types, not one"
        );

        let raising = render(RAISING_FSM, "raising_internal_queue", no_std);
        assert!(
            raising
                .contains("type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload, 2>;"),
            "no_std={no_std}: two raises in two blocks and no eventless transition are a depth \
             of two"
        );
        assert!(
            raising.contains("// Proven depth 2:"),
            "no_std={no_std}: the policy states the depth with its case"
        );

        if no_std {
            let mut model = parse(RAISED_AND_TAKEN_FSM, "taken_internal_queue");
            sce_build::analyzer::analyze(&mut model, "taken_internal_queue");
            match generate(&model, &template_dir(), true) {
                Err(GenerateError::CodegenNoStdInternalQueueUnbounded {
                    document,
                    reason,
                    at,
                }) => {
                    assert_eq!(document, model.name);
                    assert!(reason.contains("raises more"), "{reason}");
                    assert!(at.is_some(), "the refusal is located on the document");
                }
                other => panic!("expected codegen/no-std-internal-queue-unbounded, got {other:?}"),
            }
        } else {
            let taken = render(RAISED_AND_TAKEN_FSM, "taken_internal_queue", no_std);
            assert!(
                taken.contains(
                    "type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload, { EVENT_QUEUE_CAPACITY }>;"
                ),
                "with no depth proven the hosted internal queue takes the declared capacity"
            );
            assert!(
                taken.contains(DECLARED_EXTERNAL),
                "the external queue keeps the declared capacity"
            );
            assert!(
                taken.contains("// No depth is proven"),
                "the policy says why no depth is proven"
            );
        }
    }
}

/// A document whose typed payload guard is lowered natively and whose error
/// handler takes `error.execution` raises nothing for itself: the door answers
/// a delivery it refuses with `error.execution` in its place and never queues
/// it (docs/adr/0086, section 4.2), and a guard over a payload the door
/// admitted cannot fail. So the transition on `error.execution` takes no event
/// the internal queue can hold, and the depth is `0` (docs/adr/0076). The
/// committed `statechart_lifted` machine the Rust event-schema tests drive is
/// this one, and a test build holds every internal raise to its bound.
#[test]
fn a_typed_payload_door_with_an_error_handler_keeps_an_internal_queue_of_no_slots() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/event_schema/statechart_lifted.scxml");
    let code = rust_output(&path).expect("statechart_lifted generates for Rust");
    // The shape this pins: a transition on `error.execution`, and the typed
    // guard lowered to a comparison of the payload with no script engine.
    assert!(
        code.contains("StatechartLiftedEvent::ErrorExecution"),
        "the document takes error.execution:\n{code}"
    );
    assert!(
        code.contains("matches!(sce_event_data, StatechartLiftedEventData::"),
        "the payload guard is lowered natively:\n{code}"
    );
    assert!(
        code.contains("type InternalQueue = sce_rust_runtime::EventQueue<Self::Payload, 0>;"),
        "a refused delivery is answered in place and nothing else raises, so the \
         internal queue keeps no slots:\n{code}"
    );
    assert!(
        code.contains("const INTERNAL_QUEUE_BOUND: Option<usize> = Some(0);"),
        "a test build holds every internal raise to the depth of no slots:\n{code}"
    );
    assert!(
        code.contains("// Proven depth 0:"),
        "the policy states the case that gave the depth:\n{code}"
    );
}

#[test]
fn rust_template_elides_parent_external_queue_field_under_no_std() {
    let model = parse(PLAIN_FSM, "plain_nostd_pq");
    let code = generate(&model, &template_dir(), true).expect("template render must succeed");
    // The Arc<Mutex<Vec<...>>> type is alloc-coupled (`alloc::sync::Arc`
    // / `std::sync::Mutex`), so the field is elided entirely under
    // --no-std. SCXML <invoke> is also codegen-rejected under --no-std
    // (B-γ2c diagnostic), so no usage site for this field ever appears
    // in a valid --no-std generation.
    assert!(
        !code.contains("parent_external_queue"),
        "--no-std codegen must elide the parent_external_queue field"
    );
}

#[test]
fn rust_template_emits_parent_external_queue_field_under_default_std() {
    let model = parse(PLAIN_FSM, "plain_std_pq");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        code.contains("pub parent_external_queue:"),
        "default (std) codegen must emit the parent_external_queue field"
    );
    // The policy is written into its slot a field at a time (docs/adr/0175, D1).
    assert!(
        code.contains(
            "::sce_rust_runtime::place::put(::core::ptr::addr_of_mut!((*sce_policy).parent_external_queue), || None);"
        ),
        "default (std) codegen must initialize parent_external_queue to None"
    );
}

/// The predicate the runtime compiles `helpers::session_id::drawn` under: the
/// targets with a source of randomness it reads.
const DRAWS: &str =
    r#"#[cfg(not(any(target_os = "none", all(target_arch = "wasm32", target_os = "unknown"))))]"#;

/// The line above the first line of `code` that starts (after indentation)
/// with `item`, trimmed.
fn line_above(code: &str, item: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim_start().starts_with(item))
        .unwrap_or_else(|| panic!("`{item}` is emitted:\n{code}"));
    assert!(at > 0, "`{item}` is the first line");
    lines[at - 1].trim().to_string()
}

#[test]
fn a_no_std_machine_is_built_only_under_a_session_id_its_host_gives() {
    // docs/adr/0045, "Questions the owner answered" 2: a `no_std` target has no
    // source of randomness, so its host gives the session id as a required
    // argument of every constructor there is, held to the Nmtoken rule there
    // with nothing allocated, and held by the policy as the text it was given.
    let model = parse(PLAIN_FSM, "plain_nostd_session_id");
    let code = generate(&model, &template_dir(), true).expect("template render must succeed");
    assert!(
        code.contains("pub fn new_with_session_id(session_id: &'static str"),
        "the no_std constructor takes the id:\n{code}"
    );
    assert!(
        code.contains("::sce_rust_runtime::helpers::session_id::checked(session_id)?"),
        "the id is held to the rule where the machine is built:\n{code}"
    );
    assert!(
        code.contains("pub session_id: &'static str,"),
        "the policy holds the text it was given:\n{code}"
    );
    for absent in [
        "pub fn new(",
        "impl Default for",
        "helpers::session_id::drawn",
    ] {
        assert!(
            !code.contains(absent),
            "a no_std machine has no way to be built without an id, so `{absent}` \
             is not emitted:\n{code}"
        );
    }
}

#[test]
fn a_session_id_proven_to_be_an_nmtoken_builds_the_machine_without_a_check() {
    // docs/adr/0073: the constructor that takes a `SessionId` has nothing to
    // refuse, so it neither returns a `Result` nor calls the run-time check;
    // a program whose machines are all built this way does not link it. Its
    // `_in_place` form builds the policy where it lives (docs/adr/0175), and the
    // by-value form is that call into a slot of its own.
    for no_std in [true, false] {
        let model = parse(PLAIN_FSM, "plain_checked_session_id");
        let code = generate(&model, &template_dir(), no_std).expect("template render must succeed");
        let body_of = |signature: &str| -> String {
            let start = code
                .find(signature)
                .unwrap_or_else(|| panic!("no_std={no_std}: `{signature}` is emitted:\n{code}"));
            code[start..start + code[start..].find("\n    }").expect("its body ends")].to_string()
        };
        let by_value = body_of("pub fn new_with_checked_session_id(");
        assert!(
            by_value.contains("session_id: ::sce_rust_runtime::helpers::session_id::SessionId")
                && by_value.contains(") -> Self {")
                && by_value.contains("Self::new_with_checked_session_id_in_place(slot, session_id"),
            "no_std={no_std}: it takes a SessionId, cannot fail, and is its in-place form:\n{by_value}"
        );
        let in_place = body_of("pub fn new_with_checked_session_id_in_place<'s>(");
        for body in [&by_value, &in_place] {
            assert!(
                !body.contains("session_id::checked") && !body.contains("session_id::given"),
                "no_std={no_std}: it does not check the id again:\n{body}"
            );
        }
        assert!(
            in_place.contains(") -> &'s mut Self {")
                && in_place.contains(if no_std {
                    "Self::build_in_place(slot, session_id.as_str()"
                } else {
                    "Self::build_in_place(slot, session_id.as_str().to_string()"
                }),
            "no_std={no_std}: the policy holds the proven text:\n{in_place}"
        );
    }
}

/// A static-datamodel machine whose second variable's initial value reads its first.
const READS_AN_EARLIER_VARIABLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s0" datamodel="sce-static" name="reads_earlier">
  <datamodel>
    <data id="base" sce:type="uint32" expr="3" sce:direction="out"/>
    <data id="copied" sce:type="uint32" expr="base" sce:direction="out"/>
    <data id="items" sce:type="list&lt;uint32&gt;[16]" sce:direction="out"/>
  </datamodel>
  <state id="s0">
    <transition event="go" target="s1">
      <assign location="base" expr="copied"/>
    </transition>
  </state>
  <state id="s1"/>
</scxml>
"#;

#[test]
fn a_policy_is_written_into_its_slot_one_field_at_a_time() {
    // docs/adr/0175, D1 and D2: every constructor reaches `build_in_place`, which
    // writes each field through its own address in a call of its own and checks
    // by a destructuring that it named every field. A variable a later initial
    // value reads is a local until the last write, as every variable was; every
    // other is written where it lives, so no frame holds it, and a list that
    // starts empty is written empty there, so no frame holds its bound either.
    let model = parse(READS_AN_EARLIER_VARIABLE, "reads_earlier");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    let write_of = |field: &str| {
        format!(
            "::sce_rust_runtime::place::put(::core::ptr::addr_of_mut!((*sce_policy).{field}), ||"
        )
    };
    for expected in [
        "fn build_in_place<'s>(sce_slot: &'s mut ::core::mem::MaybeUninit<Self>".to_string(),
        "let _every_field_is_listed".to_string(),
        "let v_base: ".to_string(),
        format!("{} v_base);", write_of("v_base")),
        write_of("v_copied"),
        "::sce_rust_runtime::portable::BoundedList::write_empty(\
         ::core::ptr::addr_of_mut!((*sce_policy).v_items));"
            .to_string(),
        write_of("session_id"),
    ] {
        assert!(
            code.contains(&expected),
            "the policy's build carries `{expected}`:\n{code}"
        );
    }
    for absent in ["let v_copied: ", "let v_items: ", "    fn build("] {
        assert!(
            !code.contains(absent),
            "a variable no later initial value reads is written where it lives, and a std \
             machine has no by-value build, so `{absent}` is not emitted:\n{code}"
        );
    }
}

#[test]
fn a_std_machine_draws_its_session_id_only_where_the_target_can() {
    // On a std target the host may give the id or have one drawn; `new`, which
    // draws, and the `Default` that calls it are compiled only where the runtime
    // has a source of randomness. A constructor given the id draws the root's
    // incarnation with it (docs/adr/0150, D6), so it is compiled only there too,
    // and on `wasm32-unknown-unknown` the machine is built through
    // `new_with_identity`, which is given both.
    let model = parse(PLAIN_FSM, "plain_std_session_id");
    let code = generate(&model, &template_dir(), false).expect("template render must succeed");
    assert!(
        code.contains("pub fn new_with_session_id(session_id: &str"),
        "a std host may give the id:\n{code}"
    );
    assert!(
        code.contains("::sce_rust_runtime::helpers::session_id::given(session_id)?"),
        "the id given is held to the rule where the machine is built:\n{code}"
    );
    assert_eq!(line_above(&code, "pub fn new("), DRAWS);
    if code.contains("impl Default for") {
        assert_eq!(line_above(&code, "impl Default for"), DRAWS);
    }
    for draws in [
        "pub fn new_with_session_id(",
        "pub fn new_with_session_id_in_place<'s>(",
        "pub fn new_with_checked_session_id(",
        "pub fn new_with_checked_session_id_in_place<'s>(",
    ] {
        assert_eq!(
            line_above(&code, draws),
            DRAWS,
            "{draws} draws the incarnation"
        );
    }
    assert!(
        code.contains(
            "pub fn new_with_identity(session_id: &str, incarnation: \
             ::sce_rust_runtime::helpers::session_id::Incarnation"
        ),
        "a host on any target may give the id and the incarnation:\n{code}"
    );
    for given in [
        "pub fn new_with_identity(",
        "pub fn new_with_identity_in_place<'s>(",
    ] {
        assert_ne!(
            line_above(&code, given),
            DRAWS,
            "{given} is on every target"
        );
    }
    assert!(
        code.contains("Self::build_in_place(slot, ::sce_rust_runtime::helpers::session_id::given(session_id)?, Some(incarnation)"),
        "the incarnation given is the one the policy holds:\n{code}"
    );
    assert!(
        !code.contains("pub fn with_session_id("),
        "an id is given where the machine is built, not bound afterwards:\n{code}"
    );
}

#[test]
fn rust_template_omits_std_collections_hashset_under_no_std_with_capacity() {
    let model = parse(FSM_WITH_CAPACITY, "cap_nostd");
    let code = generate(&model, &template_dir(), true).expect("template render must succeed");
    // Capacity-aware fixture still must not pull std::collections::HashSet.
    assert!(
        !code.contains("std::collections::HashSet"),
        "no_std + capacity must not regress to std::collections::HashSet"
    );
    assert!(
        code.contains("pub const EVENT_QUEUE_CAPACITY: usize = 32;"),
        "no_std + capacity must still emit EVENT_QUEUE_CAPACITY const (B-γ1)"
    );
}

#[test]
fn rust_template_no_std_emission_is_byte_idempotent() {
    // Same model + same no_std flag = byte-identical output (jinja2
    // determinism). Locks in that the no_std switch has no nondetermin-
    // istic side effects (e.g., HashMap iteration order in context).
    let model = parse(PLAIN_FSM, "plain_idempotent");
    let a = generate(&model, &template_dir(), true).expect("first render");
    let b = generate(&model, &template_dir(), true).expect("second render");
    assert_eq!(
        a, b,
        "no_std=true must produce byte-identical output across calls"
    );
}

#[test]
fn cargo_config_declares_thumbv7em_target() {
    // Workspace `.cargo/config.toml` registers the canonical Cortex-
    // M4F target so consumers can build with
    // `cargo --target=thumbv7em-none-eabihf` from any directory.
    // The no_std runtime port makes the build actually succeed;
    // this test pins presence of the section + linker config.
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let cfg = std::fs::read_to_string(workspace_root.join(".cargo").join("config.toml"))
        .expect("workspace `.cargo/config.toml` must exist");
    assert!(
        cfg.contains("[target.thumbv7em-none-eabihf]"),
        ".cargo/config.toml must declare the thumbv7em-none-eabihf target"
    );
    assert!(
        cfg.contains("linker = \"rust-lld\""),
        "thumbv7em target must specify rust-lld as linker"
    );
}

/// The session lifecycle a bare-metal consumer writes: a deadline in each
/// state, armed on entry and cancelled by its id on exit, and an overall limit
/// on the compound state around them. One child is active at a time, so the
/// delayed-send queue holds two at most, and the policy names that capacity,
/// states why, and holds every test run to it (docs/adr/0132).
const DEADLINES_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="session"{declared}>
  <state id="session" initial="connecting">
    <onentry><send id="limit" event="session.timeout" delay="30s"/></onentry>
    <onexit><cancel sendid="limit"/></onexit>
    <transition event="session.timeout" target="ended"/>
    <state id="connecting">
      <onentry><send id="t_connect" event="connect.timeout" delay="2s"/></onentry>
      <onexit><cancel sendid="t_connect"/></onexit>
      <transition event="connected" target="established"/>
      <transition event="connect.timeout" target="connecting"/>
    </state>
    <state id="established">
      <onentry><send id="t_idle" event="idle.timeout" delay="10s"/></onentry>
      <onexit><cancel sendid="t_idle"/></onexit>
      <transition event="idle.timeout" target="connecting"/>
    </state>
  </state>
  <final id="ended"/>
</scxml>
"#;

/// A delayed send never cancelled in a state a transition enters again: no
/// capacity is proven.
const PILING_FSM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a"{declared}>
  <state id="a">
    <onentry><send event="tick" delay="1s"/></onentry>
    <transition event="go" target="b"/>
  </state>
  <state id="b">
    <transition event="back" target="a"/>
  </state>
</scxml>
"#;

/// `document` with `declared` written on its `<scxml>`, analysed as the
/// command line does before it renders.
fn analysed(document: &str, declared: &str, label: &str) -> sce_build::model::SCXMLModel {
    let mut model = parse(&document.replace("{declared}", declared), label);
    sce_build::analyzer::analyze(&mut model, label);
    model
}

#[test]
fn sce_scheduler_capacity_attribute_is_parsed_into_model() {
    let declared = analysed(PILING_FSM, r#" sce:scheduler-capacity="4""#, "declared");
    assert_eq!(declared.scheduler_capacity, Some(4));
    let absent = analysed(PILING_FSM, "", "absent");
    assert_eq!(absent.scheduler_capacity, None);
}

#[test]
fn a_zero_or_malformed_sce_scheduler_capacity_is_refused_by_its_rule() {
    for written in ["0", "many"] {
        let document = PILING_FSM.replace(
            "{declared}",
            &format!(r#" sce:scheduler-capacity="{written}""#),
        );
        let err = SCXMLParser::new()
            .parse_string(&document, "bad_scheduler_capacity")
            .expect_err("a capacity that is not a positive u32 must reject");
        match err.error {
            ForgeError::Validation(boxed) => match *boxed {
                ValidationError::AttributeRuleViolated { attr, value, .. } => {
                    assert_eq!(attr, "sce:scheduler-capacity");
                    assert_eq!(value, written);
                }
                other => panic!("expected AttributeRuleViolated, got: {other:?}"),
            },
            other => panic!("expected AttributeRuleViolated, got: {other:?}"),
        }
    }
}

#[test]
fn rust_template_sizes_the_delayed_send_queue_by_what_the_document_can_leave_waiting() {
    const SIZED: &str = "type Scheduler = sce_rust_runtime::PullScheduler<Self::ScheduledSendId, ";
    const HELD: &str = "const SCHEDULER_BOUND: Option<usize> = Some(";
    for no_std in [false, true] {
        let code = generate(
            &analysed(DEADLINES_FSM, "", "deadlines"),
            &template_dir(),
            no_std,
        )
        .expect("a document whose deadlines are proven generates on both profiles");
        assert!(
            code.contains("PullScheduler<Self::ScheduledSendId, 2>;"),
            "no_std={no_std}: the limit and one state's deadline wait at once:\n{code}"
        );
        assert!(
            code.contains(SIZED),
            "no_std={no_std}: the queue is of that capacity"
        );
        assert!(
            code.contains(HELD),
            "no_std={no_std}: a test build holds every run to the proven capacity"
        );
        assert!(
            code.contains("// Proven capacity 2"),
            "no_std={no_std}: the policy states why"
        );

        // A proven capacity is used even where the document declares one.
        let declared = generate(
            &analysed(
                DEADLINES_FSM,
                r#" sce:scheduler-capacity="9""#,
                "deadlines_declared",
            ),
            &template_dir(),
            no_std,
        )
        .expect("render");
        assert!(
            declared.contains("PullScheduler<Self::ScheduledSendId, 2>;"),
            "no_std={no_std}: the proven capacity wins over the declared one"
        );
    }
}

#[test]
fn a_document_whose_delayed_sends_are_not_bounded_takes_its_declared_capacity() {
    for no_std in [false, true] {
        let code = generate(
            &analysed(
                PILING_FSM,
                r#" sce:scheduler-capacity="4""#,
                "piling_declared",
            ),
            &template_dir(),
            no_std,
        )
        .expect("a declared capacity sizes a queue no capacity is proven for");
        assert!(
            code.contains("PullScheduler<Self::ScheduledSendId, 4>;"),
            "no_std={no_std}: the declared capacity sizes the queue:\n{code}"
        );
        assert!(
            !code.contains("const SCHEDULER_BOUND"),
            "no_std={no_std}: a declared capacity is not a proven one"
        );
        assert!(
            code.contains("// No capacity is proven:"),
            "no_std={no_std}: the policy says why none is proven"
        );
    }
}

#[test]
fn a_bare_metal_document_with_no_proven_or_declared_capacity_is_refused() {
    let model = analysed(PILING_FSM, "", "piling");
    match generate(&model, &template_dir(), true) {
        Err(GenerateError::CodegenNoStdSchedulerUnbounded {
            document,
            reason,
            at,
        }) => {
            assert_eq!(document, model.name);
            assert!(reason.contains("can run again"), "{reason}");
            assert!(at.is_some(), "the refusal is located on the <send>");
        }
        other => panic!("expected codegen/no-std-scheduler-unbounded, got {other:?}"),
    }
    // The hosted profile's queue grows, so the same document generates there,
    // and says why its queue has no stated capacity.
    let hosted = generate(&model, &template_dir(), false).expect("a hosted machine generates");
    assert!(
        hosted.contains("type Scheduler = sce_rust_runtime::PullScheduler<Self::ScheduledSendId>;"),
        "the hosted queue names no capacity:\n{hosted}"
    );
    assert!(!hosted.contains("PullScheduler<Self::ScheduledSendId, "));
}
