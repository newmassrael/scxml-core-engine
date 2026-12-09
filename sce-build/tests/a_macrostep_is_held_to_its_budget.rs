// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a macrostep of a statechart costs is a term of the bounds its document
//! states (docs/adr/0169, D2 item 5): the most microsteps the bound of its
//! internal queue admits, each its exit and entry sets, the transitions it
//! takes and two selections, every statement costed by the rules an
//! algorithm's are, a call of an imported algorithm at the callee's term. Its
//! value at the build's limits is held to the budget the root declares
//! (`<sce:budget ticks>`), or to the default of a macrostep, 2^26 ticks, and to
//! the budget of a reaction the deployment declares (`reaction_budget_ticks`).
//!
//! * `macrostep_pairs`: a transition calls an algorithm of 117452806 ticks,
//!   which the algorithm's own budget admits and a macrostep's does not:
//!   refused at `validation`.
//! * `macrostep_pairs_budgeted`: the same machine, which declares 2^28 ticks:
//!   generated.
//! * `macrostep_xor`: a call of 86 ticks, refused at `generate` by a
//!   deployment whose budget of a reaction is below it, and generated under one
//!   above it.
//!
//! A budget a document declares over a cost with no value at the build would
//! bind nothing, and is refused (`obligation/budget-over-unbounded-cost`): a
//! machine whose handler of `error.execution` can raise its own event has a
//! macrostep of no length, refused with a budget and generated without one.

use std::path::{Path, PathBuf};

use sce_build::forge::cost_term::{unbounded_under_budget, Budget, DEFAULT_MACROSTEP_BUDGET};
use sce_build::forge::diagnostic::{DiagnosticCode, Stage, ToDiagnostics};
use sce_build::forge::error::ValidationError;
use sce_build::forge::term::{Atom, Term};
use sce_build::generator::Language;
use sce_build::internal_queue_bound::MacrostepLength;
use sce_build::macrostep_cost::MacrostepCost;

/// What pairs_budgeted costs a call over 4096 bytes.
const PAIRS_CALL: u128 = 7 * 4096 * 4096 + 3 * 4096 + 6;

/// What xor_all costs a call over 16 bytes.
const XOR_CALL: u128 = 5 * 16 + 6;

/// The fixture `name`, under `sce-build/tests/fixtures/cost_budget`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cost_budget")
        .join(format!("{name}.scxml"))
}

/// The cost of a macrostep of the fixture `name`.
fn cost_of(name: &str) -> MacrostepCost {
    let path = fixture(name);
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} is read: {e:?}"));
    MacrostepCost::of(&model, path.parent().expect("the fixtures' directory"))
}

/// The value at the build of the cost of a macrostep of `name`.
fn value_of(name: &str) -> u128 {
    let cost = cost_of(name);
    let term = cost
        .term()
        .unwrap_or_else(|| panic!("{name}: a macrostep has a length: {:?}", cost.length));
    term.at_build()
        .unwrap_or_else(|| panic!("{name}: the term {term} has a value at the build"))
}

/// The fixture `name` generated for `language`.
fn generated(
    name: &str,
    language: Language,
) -> Result<sce_build::generator::GeneratedOutput, sce_build::CompileError> {
    sce_build::compile_scxml_lang_typed(
        fixture(name).to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(language),
        language,
    )
}

/// A macrostep that takes a transition costs at least the call the
/// transition's content makes, and the transition's own term holds it.
#[test]
fn a_macrostep_costs_the_call_its_transition_makes() {
    let cost = cost_of("macrostep_pairs");
    let length = cost
        .length
        .expect("nothing is raised, so a macrostep has a length");
    assert_eq!(
        length.microsteps(),
        1,
        "one microstep: nothing raised, nothing eventless"
    );
    let taken = cost
        .transitions
        .iter()
        .find(|transition| transition.state == "idle" && transition.event == "check")
        .expect("the transition is listed");
    let call = taken
        .term
        .at_build()
        .expect("the transition's term has a value");
    assert!(call > PAIRS_CALL, "{} is {call}", taken.term);
    let value = value_of("macrostep_pairs");
    assert!(
        value >= call,
        "the macrostep, {value}, costs the transition, {call}"
    );
    assert!(value > u128::from(DEFAULT_MACROSTEP_BUDGET));
}

/// A transition that calls an algorithm whose cost passes the budget of a
/// macrostep is refused, on every backend, at `validation`, the term and its
/// value in the message.
#[test]
fn a_machine_whose_macrostep_passes_its_budget_is_refused() {
    let value = value_of("macrostep_pairs");
    for &language in Language::ALL {
        let refusal = match generated("macrostep_pairs", language) {
            Ok(_) => panic!("macrostep_pairs generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(matches!(record.stage, Stage::Validation), "{why}");
        for held in [
            "machine 'macrostep_pairs'".to_string(),
            "a macrostep".to_string(),
            value.to_string(),
            DEFAULT_MACROSTEP_BUDGET.to_string(),
        ] {
            assert!(why.contains(&held), "no `{held}` in: {why}");
        }
        assert_eq!(record.actual.as_deref(), Some(value.to_string().as_str()));
    }
}

/// A machine that declares the budget its macrostep needs is held to that
/// budget, and generates.
#[test]
fn a_declared_budget_admits_the_macrostep_it_covers() {
    let value = value_of("macrostep_pairs_budgeted");
    assert!(
        value <= 1 << 28,
        "{value} is within the 2^28 the machine declares"
    );
    if let Err(refusal) = generated("macrostep_pairs_budgeted", Language::Rust) {
        panic!("macrostep_pairs_budgeted is refused: {}", refusal.error);
    }
}

/// A budget is a positive number of ticks, and a root declares one.
#[test]
fn a_root_budget_that_states_no_positive_number_is_refused() {
    let text =
        std::fs::read_to_string(fixture("macrostep_pairs_budgeted")).expect("the fixture reads");
    let declared = r#"<sce:budget ticks="268435456"/>"#;
    assert!(text.contains(declared));
    for written in [
        r#"<sce:budget ticks="0"/>"#,
        r#"<sce:budget ticks="many"/>"#,
        r#"<sce:budget ticks="18446744073709551616"/>"#,
        r#"<sce:budget ticks="1"/><sce:budget ticks="2"/>"#,
    ] {
        let dir = tempfile::tempdir().expect("a scratch directory");
        std::fs::copy(
            fixture("pairs_budgeted"),
            dir.path().join("pairs_budgeted.scxml"),
        )
        .expect("copy the import");
        let path = dir.path().join("macrostep_pairs_budgeted.scxml");
        std::fs::write(&path, text.replace(declared, written)).expect("write the machine");
        let refusal = match sce_build::parser::SCXMLParser::new()
            .parse_file(path.to_str().expect("a utf-8 path"))
        {
            Ok(_) => panic!("{written} is read"),
            Err(refusal) => refusal,
        };
        let why = refusal.error.to_string();
        assert!(why.contains("budget"), "{written}: {why}");
    }
}

/// A machine under the null data model, which the static lowering leaves as it
/// is: its macrostep's length is the one its queue's bound reads off the
/// document as written, an event it raises taken in the same macrostep, and
/// never the refusal of a lowering.
#[test]
fn a_machine_the_lowering_leaves_as_it_is_is_read_as_written() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a"
       datamodel="null" name="relay">
  <state id="a">
    <transition event="start" target="b">
      <raise event="next"/>
    </transition>
  </state>
  <state id="b">
    <transition event="next" target="a"/>
  </state>
</scxml>
"#;
    let model = sce_build::parser::SCXMLParser::new()
        .parse_string(text, "relay")
        .unwrap_or_else(|e| panic!("relay is read: {e:?}"));
    let cost = MacrostepCost::of(&model, Path::new("."));
    let length = cost
        .length
        .unwrap_or_else(|why| panic!("a macrostep of relay has a length: {why}"));
    assert_eq!(Ok(length), MacrostepLength::of(&model));
    assert!(
        length.internal_events >= 1,
        "the event relay raises is taken in the macrostep: {length:?}"
    );
}

/// The machine of `macrostep_xor`, with its import, beside a deployment whose
/// budget of a reaction is `ticks`; the machine's path and the deployment's.
fn deployed(ticks: u64) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in ["macrostep_xor", "xor_all"] {
        std::fs::copy(fixture(name), dir.path().join(format!("{name}.scxml")))
            .expect("copy the fixture");
    }
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy,
        format!(
            "version: \"1.0\"\nreaction_budget_ticks: {ticks}\ntopology:\n  device:\n    \
             machines:\n      macrostep_xor:\n        source: macrostep_xor.scxml\n        \
             platform:\n          class: ap\n          os: linux\n"
        ),
    )
    .expect("write the deployment");
    let machine = dir.path().join("macrostep_xor.scxml");
    (dir, machine, deploy)
}

/// The machine generated for Rust under a deployment whose budget of a
/// reaction is `ticks`.
fn generated_under(ticks: u64) -> Result<(), sce_build::CompileError> {
    let (_dir, machine, deploy) = deployed(ticks);
    sce_build::compile_scxml_lang_with_deploy(
        machine.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &deploy,
        None,
    )
    .map(|_| ())
}

/// A deployment's budget of a reaction holds every machine it places: one
/// whose macrostep passes it is refused at `generate`, where the deployment is
/// read, and one within it generates.
#[test]
fn a_deployment_holds_a_machine_to_its_budget_of_a_reaction() {
    let value = value_of("macrostep_xor");
    assert!(
        value > XOR_CALL,
        "the macrostep, {value}, costs the call, {XOR_CALL}"
    );
    assert!(value < u128::from(DEFAULT_MACROSTEP_BUDGET));

    let refusal = match generated_under(10) {
        Ok(()) => panic!("macrostep_xor generated under a budget of a reaction of 10 ticks"),
        Err(refusal) => refusal,
    };
    let record = refusal.error.to_diagnostics().remove(0);
    let why = refusal.error.to_string();
    assert!(
        matches!(record.code, DiagnosticCode::ObligationCostOverBudget),
        "{:?}: {why}",
        record.code
    );
    assert!(matches!(record.stage, Stage::Generate), "{why}");
    assert!(why.contains("reaction"), "{why}");
    assert!(why.contains(&value.to_string()), "{why}");

    if let Err(refusal) = generated_under(1_000_000) {
        panic!(
            "macrostep_xor is refused under a budget of a reaction of 10^6: {}",
            refusal.error
        );
    }
}

/// A machine whose handler of `error.execution` can fail, and so raise the
/// event it takes again: no bound of its internal queue is proven, its
/// macrostep has no length and its cost no value at the build. It declares a
/// budget of 4096 ticks.
const UNBOUNDED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="unbounded">
  <sce:budget ticks="4096"/>
  <datamodel>
    <data id="refusals" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="a">
    <transition event="error.execution" type="internal">
      <assign location="refusals" expr="refusals + 1"/>
    </transition>
  </state>
</scxml>
"#;

/// The budget [`UNBOUNDED`] declares, as written.
const UNBOUNDED_BUDGET: &str = r#"  <sce:budget ticks="4096"/>
"#;

/// The machine `text`, written in a scratch directory, generated for
/// `language`.
fn generated_text(
    text: &str,
    language: Language,
) -> Result<sce_build::generator::GeneratedOutput, sce_build::CompileError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("unbounded.scxml");
    std::fs::write(&path, text).expect("write the machine");
    sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(language),
        language,
    )
}

/// A budget declared over a macrostep of no length is refused on every
/// backend, at `validation`, with why the macrostep has none and the budget
/// as written; the same machine with no budget generates.
#[test]
fn a_budget_over_a_macrostep_of_no_length_is_refused() {
    for &language in Language::ALL {
        let refusal = match generated_text(UNBOUNDED, language) {
            Ok(_) => panic!("unbounded generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(
                record.code,
                DiagnosticCode::ObligationBudgetOverUnboundedCost
            ),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(matches!(record.stage, Stage::Validation), "{why}");
        for held in [
            "machine 'unbounded'",
            "a macrostep has no length",
            "error.execution",
            "the budget it declares, 4096",
        ] {
            assert!(why.contains(held), "no `{held}` in: {why}");
        }
        assert_eq!(record.actual.as_deref(), Some("4096"));
    }
    assert!(UNBOUNDED.contains(UNBOUNDED_BUDGET));
    if let Err(refusal) = generated_text(&UNBOUNDED.replace(UNBOUNDED_BUDGET, ""), Language::Rust) {
        panic!("unbounded with no budget is refused: {}", refusal.error);
    }
}

/// A budget a document declares over a cost with no value, a term that reads
/// a length no bound states or a macrostep of no length, is refused, for a
/// call and a macrostep alike; a cost with a value is not, and neither is a
/// budget no document declares, its kind's default or a deployment's.
#[test]
fn only_a_declared_budget_over_a_cost_with_no_value_is_refused() {
    let unbounded = Term::atom(Atom::unbounded("the start of an <invoke> of `s`"));
    let bounded = Term::constant(92);
    let no_length: Result<&Term, &str> = Err("a macrostep has no length: no bound is proven");
    for (budget, what) in [
        (Budget::Macrostep(Some(4096)), "a macrostep"),
        (Budget::Call(Some(4096)), "a call"),
    ] {
        for (cost, held) in [
            (Ok(&unbounded), "`|the start of an <invoke> of `s`|`"),
            (no_length, "a macrostep has no length: no bound is proven"),
        ] {
            let refusal = unbounded_under_budget("subject 'm'", cost, budget, "4096")
                .unwrap_or_else(|| panic!("{what}: a declared budget over {held} is refused"));
            assert!(
                matches!(
                    refusal,
                    ValidationError::ObligationBudgetOverUnboundedCost { .. }
                ),
                "{refusal:?}"
            );
            let why = refusal.to_string();
            for expected in ["subject 'm'", what, held, "the budget it declares, 4096"] {
                assert!(why.contains(expected), "no `{expected}` in: {why}");
            }
        }
        assert!(
            unbounded_under_budget("subject 'm'", Ok(&bounded), budget, "4096").is_none(),
            "{what}: a cost with a value is judged against its budget, not refused here"
        );
    }
    for budget in [
        Budget::Macrostep(None),
        Budget::Call(None),
        Budget::Reaction(10),
    ] {
        for cost in [Ok(&unbounded), no_length] {
            assert!(
                unbounded_under_budget("subject 'm'", cost, budget, "").is_none(),
                "{budget:?}: a budget no document declares refuses nothing"
            );
        }
    }
}
