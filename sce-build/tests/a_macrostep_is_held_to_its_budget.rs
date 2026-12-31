// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a macrostep of a statechart costs is a term of the bounds its document
//! states (docs/adr/0169, D2 item 5, and its amendment of 2026-12-11): the
//! microstep that starts it, and each of the others the bound of its internal
//! queue admits at what an eventless microstep or the microstep of an event
//! that queue can hold costs, each its exit and entry sets, the transitions it
//! takes and the selections Appendix D's main event loop runs before it, every
//! statement costed by the rules an algorithm's are, a call of an imported
//! algorithm at the callee's term. Its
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
//! * `burst` and `activation`, written here: an external event whose
//!   transition is dear and raises internal events whose transitions are cheap,
//!   held to the first at its own cost and to each later microstep at its own,
//!   where the rule this replaced, every microstep at the dearest, refused them.
//!
//! A budget a document declares over a cost with no value at the build would
//! bind nothing, and is refused (`obligation/budget-over-unbounded-cost`): a
//! machine whose handler of `error.execution` can raise its own event has a
//! macrostep of no length, refused with a budget by this code, and without one
//! by the loop itself (`obligation/state-unbounded`, docs/adr/0169, D2 item 4).
//! A budget that is a term of limits is taken where the limits of the build
//! alone let the queue hold more than it counts: a build of lower limits is
//! held to it.
//!
//! Every value a transition reads is costed at the type its declaration
//! states: a variable at its `sce:type`, and a field of `_event.data` at the
//! type the schema of the transition's event gives it, so a comparison of two
//! of them has a value at the build.

use std::path::{Path, PathBuf};

use sce_build::forge::cost_term::{
    contract, unbounded_under_budget, Budget, DEFAULT_MACROSTEP_BUDGET,
};
use sce_build::forge::diagnostic::{DiagnosticCode, Stage, ToDiagnostics};
use sce_build::forge::error::ValidationError;
use sce_build::forge::intrinsic_registry::Operation;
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
        // The value is one SCE computed, which the document does not hold.
        assert_eq!(record.actual, None, "{why}");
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
/// as written; the same machine with no budget is refused by the loop that
/// leaves its macrostep with no length.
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
    match generated_text(&UNBOUNDED.replace(UNBOUNDED_BUDGET, ""), Language::Rust) {
        Ok(_) => panic!("unbounded with no budget generated"),
        Err(refusal) => assert!(
            matches!(
                refusal.error.to_diagnostics().remove(0).code,
                DiagnosticCode::ObligationStateUnbounded
            ),
            "{}",
            refusal.error
        ),
    }
}

/// A machine that raises an event for each of the `rows` a list holds at most,
/// under the budget `budget` declares; `more` stands in the same transition.
fn fanned(rows: &str, budget: &str, more: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="fanned">
  <sce:budget ticks="{budget}"/>
  <datamodel>
    <data id="rows" sce:type="list&lt;uint32&gt;[{rows}]"/>
    <data id="seen" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="a">
    <transition event="go">
{more}
      <foreach array="rows" item="row">
        <raise event="row.told"/>
      </foreach>
    </transition>
    <transition event="row.told" type="internal">
      <assign location="seen" expr="1"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// What `text` is refused for by the budget of its macrostep under `limits`,
/// with whether a build of lower limits is held to that budget.
fn judged_under(
    text: &str,
    limits: &sce_build::limits::Limits,
) -> (Option<ValidationError>, bool, MacrostepCost) {
    let _scope = sce_build::limits::scope(limits);
    let (model, cost) = beside_pairs(text);
    let waits = cost.judged_at_lower_limits(&model);
    (cost.refusal(&model), waits, cost)
}

/// A budget written as a term of limits is taken where the limits of the build
/// are all that leaves the macrostep with no length, 70000 events being more
/// than a queue counts, and is judged at a build of lower ones: it holds the
/// machine at 100 rows, and refuses it there where it is too small. A number, a
/// list whose bound no limit names, a loop and a microstep with no value are
/// refused as they are, for no build of other limits would judge them.
#[test]
fn a_budget_of_limits_waits_for_a_build_whose_queue_counts() {
    use sce_build::limits::Limits;

    let unbounded = |refusal: &Option<ValidationError>| {
        matches!(
            refusal,
            Some(ValidationError::ObligationBudgetOverUnboundedCost { .. })
        )
    };
    let hundred = Limits::parse(["rows=100"]).expect("a limit");
    let affordable = "rows=70000 * 100 + 1000";

    let waiting = fanned("rows=70000", affordable, "");
    let (refusal, waits, cost) = judged_under(&waiting, &Limits::none());
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(waits && cost.past_by_limits && cost.length.is_err());
    if let Err(refused) = generated_text(&waiting, Language::Rust) {
        panic!(
            "the machine is generated at the limits it is written with: {}",
            refused.error
        );
    }

    let (refusal, waits, cost) = judged_under(&waiting, &hundred);
    assert!(refusal.is_none(), "{refusal:?}");
    assert!(!waits && !cost.past_by_limits);
    assert_eq!(
        cost.length
            .expect("a hundred rows are counted")
            .microsteps(),
        101
    );
    let (refusal, _, _) = judged_under(&fanned("rows=70000", "rows=70000 + 1", ""), &hundred);
    assert!(
        matches!(
            refusal,
            Some(ValidationError::ObligationCostOverBudget { .. })
        ),
        "{refusal:?}"
    );

    for (why, text) in [
        ("a number", fanned("rows=70000", "7001000", "")),
        ("no limit bounds the list", fanned("70000", affordable, "")),
        (
            "a microstep has no value",
            fanned(
                "rows=70000",
                affordable,
                r#"      <log expr="_event.origin"/>"#,
            ),
        ),
        (
            "a loop",
            UNBOUNDED.replace(r#"ticks="4096""#, r#"ticks="rows=4096""#),
        ),
    ] {
        let (refusal, waits, _) = judged_under(&text, &Limits::none());
        assert!(unbounded(&refusal) && !waits, "{why}: {refusal:?}");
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

/// The schema of the event `pair.sent`: two numbers, and two texts of 16 and 8
/// bytes.
const PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="pair" sce:event-name="pair.sent">
  <datamodel>
    <data id="left" sce:type="uint32" sce:direction="in"/>
    <data id="right" sce:type="uint32" sce:direction="in"/>
    <data id="who" sce:type="string[16]" sce:direction="in"/>
    <data id="whom" sce:type="string[8]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A machine that compares two fields of `pair.sent`'s payload, two numbers
/// and then two texts, and two of its own variables.
const PAIRED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="paired">
  <sce:import kind="event-schema" src="pair.scxml" as="Pair"/>
  <datamodel>
    <data id="seen" sce:type="uint32" expr="0"/>
    <data id="wanted" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="a">
    <transition event="pair.sent" cond="_event.data.left === _event.data.right" type="internal"/>
    <transition event="pair.sent" cond="_event.data.who === _event.data.whom" type="internal"/>
    <transition event="tick" cond="seen === wanted" type="internal">
      <assign location="seen" expr="seen + 1"/>
    </transition>
  </state>
</scxml>
"#;

/// The value at the build of the term of the transition of `paired` at
/// `index` among its state's: `None` where the term reads a length no bound
/// states.
fn paired_transition(index: usize) -> Option<u128> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("pair.scxml"), PAIR).expect("write the schema");
    let path = dir.path().join("paired.scxml");
    std::fs::write(&path, PAIRED).expect("write the machine");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("paired is read: {e:?}"));
    let cost = MacrostepCost::of(&model, dir.path());
    let transition = cost
        .transitions
        .iter()
        .find(|transition| transition.state == "a" && transition.index == index)
        .unwrap_or_else(|| {
            panic!(
                "transition {index} of `a` is listed: {:?}",
                cost.transitions
            )
        });
    transition.term.at_build()
}

/// A comparison of two numbers of an event's payload costs its tick: each
/// field is read at the type the schema of the transition's event states, not
/// as a value of any kind, which could be a text of any length. The test is
/// its own tick, each read of `_event.data.<field>` three and the comparison
/// one.
#[test]
fn a_field_of_an_events_payload_is_read_at_the_type_its_schema_states() {
    assert_eq!(paired_transition(0), Some(1 + 3 + 3 + 1));
}

/// A comparison of two texts of an event's payload walks the shorter, at the
/// bound the schema states for it: 8 bytes.
#[test]
fn a_text_of_an_events_payload_is_read_at_the_bound_its_schema_states() {
    let compared = contract(Operation::TextComparison, &Term::constant(8))
        .at_build()
        .expect("a comparison of 8 bytes has a value");
    assert_eq!(paired_transition(1), Some(1 + 3 + 3 + compared));
}

/// A variable is read at the type its `sce:type` states: a comparison of two
/// numbers of the machine's own costs its tick, and the store of one a tick
/// and the sum it stores.
#[test]
fn a_variable_is_read_at_the_type_it_declares() {
    assert_eq!(paired_transition(2), Some(1 + 3 + 1 + 3));
}

/// The machine `text`, written beside the algorithm `pairs_budgeted`, which it
/// imports as `Pairs` where it calls it: its model and the cost of a macrostep
/// of it.
fn beside_pairs(text: &str) -> (sce_build::model::SCXMLModel, MacrostepCost) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::copy(
        fixture("pairs_budgeted"),
        dir.path().join("pairs_budgeted.scxml"),
    )
    .expect("copy the import");
    let path = dir.path().join("machine.scxml");
    std::fs::write(&path, text).expect("write the machine");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the machine is read: {e:?}\n{text}"));
    let cost = MacrostepCost::of(&model, dir.path());
    (model, cost)
}

/// A machine `name` under the budget `budget` declares (none where empty),
/// which keeps `frame`, `bytes` bytes long, and `repeated`, whose transition
/// on the external event `go` runs `go` and whose transition on the internal
/// event `tick` runs `tick`. It imports `pairs_budgeted` as `Pairs` where
/// `go` or `tick` calls it, and not otherwise: a document that imports an
/// algorithm it never calls is refused where it is read.
fn ticking(name: &str, budget: &str, bytes: u32, go: &str, tick: &str) -> String {
    let import = if go.contains("Pairs(") || tick.contains("Pairs(") {
        r#"  <sce:import kind="algorithm" src="pairs_budgeted.scxml" as="Pairs"/>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="{name}">
{import}
{budget}
  <datamodel>
    <data id="frame" sce:type="bytes[{bytes}]" expr="''"/>
    <data id="repeated" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="a">
    <transition event="go" type="internal">
{go}
    </transition>
    <transition event="tick" type="internal">
{tick}
    </transition>
  </state>
</scxml>
"#
    )
}

/// The walk of every pair of `frame`, a call of `pairs_budgeted`: at 16 bytes
/// `7*16^2 + 3*16 + 6` = 1846 ticks, the store of its answer and its own tick
/// and the read of `frame` 3 more.
const CALL: &str = r#"      <assign location="repeated" expr="Pairs(frame)"/>"#;

/// `count` raises of `tick`, a tick each.
fn raises(count: usize) -> String {
    vec![r#"      <raise event="tick"/>"#; count].join("\n")
}

/// The value at the build of `term`.
fn valued(term: &Term) -> u128 {
    term.at_build()
        .unwrap_or_else(|| panic!("the term {term} has a value at the build"))
}

/// A macrostep whose external event's transition is dear (the call, 1849, and
/// three raises of `tick`) and whose three internal events' transition does
/// nothing is held to the first microstep at its cost and to each of the three
/// after it at its own: 1857 ticks, within the 4096 the machine declares, where
/// every microstep read at the dearest, 4 * 1856 = 7424, is past it. Turns red
/// if a later microstep is read at the dearest transition again
/// (`Microstep::later`), or the external selection's or the content's cost
/// is left out of the first (`Microstep::external`).
#[test]
fn a_dear_external_microstep_is_counted_once_and_each_cheap_one_after_it_once() {
    let budget = r#"  <sce:budget ticks="4096"/>"#;
    let (model, cost) = beside_pairs(&ticking(
        "burst",
        budget,
        16,
        &format!("{CALL}\n{}", raises(3)),
        "",
    ));
    let length = cost
        .length
        .clone()
        .unwrap_or_else(|why| panic!("burst: a macrostep has a length: {why}"));
    assert_eq!(
        length.microsteps(),
        4,
        "the external event and three ticks: {length:?}"
    );
    // The selection of both transitions on `go` (2), the call (1849) and three
    // raises (3); no eventless transition ends it.
    assert_eq!(valued(&cost.first), 2 + 1849 + 3);
    // A tick: the selection of its one transition, which does nothing.
    assert_eq!(valued(&cost.later), 1);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert_eq!(term.to_string(), "1857");
    assert_eq!(valued(&term), 1854 + 3);
    // The rule this replaced: four microsteps, each every block, the dearest
    // transition's content and two selections of both transitions.
    let replaced: u128 = 4 * (1849 + 3 + 2 * 2);
    assert!(
        replaced > 4096 && valued(&term) <= 4096,
        "{replaced}, {term}"
    );
    if let Some(refused) = cost.refusal(&model) {
        panic!("burst is within the budget it declares: {refused}");
    }
}

/// A macrostep whose internal event's transition is the dear one pays it in
/// each of the three microsteps after the first: the event's selection (1) and
/// the call (1849), 1850 each, 1851 + 3 * 1850 = 7401 in all, past the 4096
/// the machine declares, and the refusal says so part by part. Turns red if a
/// later microstep is read at the transitions of the external event alone, or
/// at no transition, or the refusal leaves the parts out
/// (`MacrostepCost::parts`).
#[test]
fn a_dear_internal_microstep_is_counted_for_each_microstep_after_the_first() {
    let budget = r#"  <sce:budget ticks="4096"/>"#;
    let (model, cost) = beside_pairs(&ticking("burst", budget, 16, &raises(3), CALL));
    assert_eq!(valued(&cost.later), 1 + 1849);
    assert_eq!(valued(&cost.first), 2 + 1849);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert_eq!(valued(&term), 1851 + 3 * 1850);
    let refused = cost
        .refusal(&model)
        .expect("a macrostep past the budget it declares is refused");
    assert!(
        matches!(refused, ValidationError::ObligationCostOverBudget { .. }),
        "{refused:?}"
    );
    let why = refused.to_string();
    for held in [
        "7401 in all (the microstep that starts it at most 1851, and each of the 3 after it at \
         most 1850)",
        "the budget it declares, 4096",
        "make the microstep that starts a macrostep, or each one after it, cost less",
    ] {
        assert!(why.contains(held), "no `{held}` in: {why}");
    }
}

/// A machine whose states are `states`, which keeps `frame`, 16 bytes long,
/// and `repeated`, and calls `pairs_budgeted` as `Pairs`.
fn moving(name: &str, initial: &str, states: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="{initial}" datamodel="sce-static" name="{name}">
  <sce:import kind="algorithm" src="pairs_budgeted.scxml" as="Pairs"/>
  <datamodel>
    <data id="frame" sce:type="bytes[16]" expr="''"/>
    <data id="repeated" sce:type="bool" expr="false"/>
  </datamodel>
{states}
</scxml>
"#
    )
}

/// A state a macrostep passes through and does not come back to runs its entry
/// and its exit once, however many microsteps the macrostep takes: both calls
/// (1849 each) stand in `once`, and neither in what each later microstep costs.
/// Red where a later microstep is charged the blocks of every state.
#[test]
fn a_state_that_does_not_come_back_is_counted_once_in_a_macrostep() {
    let (_, cost) = beside_pairs(&moving(
        "passing",
        "a",
        &format!(
            r#"  <state id="a">
    <transition event="go" target="b">
{}
    </transition>
  </state>
  <state id="b">
    <transition target="c"/>
  </state>
  <state id="c">
    <onentry>
{CALL}
    </onentry>
    <onexit>
{CALL}
    </onexit>
    <transition target="d"/>
  </state>
  <state id="d">
    <transition event="tick" type="internal"/>
  </state>"#,
            raises(3)
        ),
    ));
    let length = cost.length.clone().expect("a macrostep has a length");
    assert!(length.microsteps() > 4, "{length:?}");
    assert_eq!(valued(&cost.once), 2 * 1849);
    assert!(valued(&cost.first) < 1849, "{}", cost.first);
    // The selection of the two eventless transitions, and of the one on `tick`.
    assert_eq!(valued(&cost.later), 3);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert_eq!(
        valued(&term),
        valued(&cost.first) + 2 * 1849 + (length.microsteps() - 1) * 3
    );
    assert!(
        cost.parts()
            .contains(", what runs once after it at most 3698,"),
        "{}",
        cost.parts()
    );
}

/// A microstep that enters a compound state enters the child its `<initial>`
/// names and not the one beside it: the call (1849) in the entry of `d` is no part
/// of what the microstep that enters `c` costs, and is where `c` starts in `d`.
/// Red where every state below a target is read as entered.
#[test]
fn a_state_beside_the_default_child_is_not_counted_where_its_parent_is_entered() {
    let first = |initial: &str| {
        let (_, cost) = beside_pairs(&moving(
            &format!("starts_in_{initial}"),
            "a",
            &format!(
                r#"  <state id="a">
    <transition event="go" target="c"/>
  </state>
  <state id="c" initial="{initial}">
    <state id="b"/>
    <state id="d">
      <onentry>
{CALL}
      </onentry>
    </state>
  </state>"#
            ),
        ));
        valued(&cost.first)
    };
    assert!(first("b") < 1849, "{}", first("b"));
    assert!(first("d") > 1849, "{}", first("d"));
}

/// A state the internal events of one macrostep lead back to runs its entry each
/// time, and is counted in each later microstep: `tick` moves the machine from
/// `a` to `b` and back. Red where a state is counted once though a chain of
/// microsteps enters it again.
#[test]
fn a_state_that_comes_back_is_counted_in_each_microstep() {
    let (_, cost) = beside_pairs(&moving(
        "returning",
        "a",
        &format!(
            r#"  <state id="a">
    <transition event="go" type="internal">
{}
    </transition>
    <transition event="tick" target="b"/>
  </state>
  <state id="b">
    <onentry>
{CALL}
    </onentry>
    <transition event="tick" target="a"/>
  </state>"#,
            raises(3)
        ),
    ));
    let length = cost.length.clone().expect("a macrostep has a length");
    assert_eq!(length.microsteps(), 4, "{length:?}");
    assert_eq!(valued(&cost.once), 0);
    assert!(valued(&cost.later) >= 1849, "{}", cost.later);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert!(valued(&term) >= 3 * 1849, "{term}");
    assert!(!cost.parts().contains("once"), "{}", cost.parts());
}

/// A state comes back through a transition of a state beside it: `x` takes no
/// event, and each `tick` the other region takes enters the `<parallel>` anew
/// with `x` in it. Red where only what `x` itself leads to is followed.
#[test]
fn a_state_another_region_enters_again_is_counted_in_each_microstep() {
    let (_, cost) = beside_pairs(&moving(
        "beside",
        "idle",
        &format!(
            r#"  <state id="idle">
    <transition event="go" target="p">
{}
    </transition>
  </state>
  <parallel id="p">
    <state id="r1" initial="x">
      <state id="x">
        <onentry>
{CALL}
        </onentry>
      </state>
    </state>
    <state id="r2" initial="w">
      <state id="w">
        <transition event="tick" target="x"/>
      </state>
    </state>
  </parallel>"#,
            raises(2)
        ),
    ));
    assert_eq!(valued(&cost.once), 0);
    assert!(valued(&cost.later) >= 1849, "{}", cost.later);
}

/// The start of a machine stores its data, with no event: a frame of 4096
/// bytes stored at its declaration is the dearest way a macrostep of a machine
/// whose transitions do nothing starts, 4097 for the store and 1 for its
/// value, beside 2 for `repeated`. Turns red if the start is not a way a
/// macrostep starts (`Microstep::start`), or its data is not stored there
/// (`Walk::initial`).
#[test]
fn the_start_of_a_machine_is_a_macrostep_that_stores_its_data() {
    let (_, cost) = beside_pairs(&ticking("started", "", 4096, "", ""));
    assert_eq!(valued(&cost.first), 4097 + 1 + 2);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert_eq!(term.to_string(), "4100");
}

/// The shape of a machine of activation in miniature: an external event whose
/// transition walks every pair of a 90-byte frame (`7*90^2 + 3*90 + 6` =
/// 56976 ticks) and raises 1219 internal events, each taken by a transition
/// that does nothing. A macrostep is 1220 microsteps; its first costs the
/// selection (2), the call with its store (56979) and the raises (1219), each
/// later one its selection (1): 59419 in all, within the default budget of a
/// macrostep, where 1220 microsteps each at the dearest, 1220 * 58202 =
/// 71006440, is past it. Turns red if a later microstep is read at the dearest
/// transition, or the first is counted more than once.
#[test]
fn a_machine_of_activation_in_miniature_is_within_the_default_budget() {
    let go = format!("{CALL}\n{}", raises(1219));
    let (model, cost) = beside_pairs(&ticking("activation", "", 90, &go, ""));
    let length = cost
        .length
        .clone()
        .unwrap_or_else(|why| panic!("activation: a macrostep has a length: {why}"));
    assert_eq!(length.microsteps(), 1220, "{length:?}");
    assert_eq!(valued(&cost.first), 2 + 56979 + 1219);
    assert_eq!(valued(&cost.later), 1);
    let term = cost.term().expect("a macrostep with a length has a term");
    assert_eq!(term.to_string(), "59419");
    let replaced: u128 = 1220 * (56979 + 1219 + 2 * 2);
    assert_eq!(replaced, 71_006_440);
    assert!(replaced > u128::from(DEFAULT_MACROSTEP_BUDGET));
    if let Some(refused) = cost.refusal(&model) {
        panic!("activation is within the default budget of a macrostep: {refused}");
    }
}

/// A machine that copies a list and a map whole, and a number, so the stores'
/// costs can be told apart from the reads of their values; that appends and puts a
/// text, and walks a list its body writes and one it does not.
const WHOLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="whole">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="other" sce:type="uint32" expr="0"/>
    <data id="bits" sce:type="list&lt;uint64&gt;[16]"/>
    <data id="kept" sce:type="list&lt;uint64&gt;[16]"/>
    <data id="slots" sce:type="map&lt;string[8],uint32&gt;[4]"/>
    <data id="saved" sce:type="map&lt;string[8],uint32&gt;[4]"/>
    <data id="called" sce:type="string[8]" expr="''"/>
    <data id="names" sce:type="list&lt;string[8]&gt;[4]"/>
    <data id="known" sce:type="set&lt;string[8]&gt;[4]"/>
  </datamodel>
  <state id="a">
    <transition event="number" type="internal">
      <assign location="count" expr="other"/>
    </transition>
    <transition event="list" type="internal">
      <assign location="kept" expr="bits"/>
    </transition>
    <transition event="map" type="internal">
      <assign location="saved" expr="slots"/>
    </transition>
    <transition event="append" type="internal">
      <sce:append target="names" expr="called"/>
    </transition>
    <transition event="put" type="internal">
      <sce:put target="slots" key="called" expr="count"/>
    </transition>
    <transition event="put.set" type="internal">
      <sce:put target="known" key="called"/>
    </transition>
    <transition event="walk" type="internal">
      <foreach item="bit" array="bits">
        <assign location="count" expr="other"/>
      </foreach>
    </transition>
    <transition event="walk.written" type="internal">
      <foreach item="bit" array="bits">
        <sce:clear target="bits"/>
      </foreach>
    </transition>
  </state>
</scxml>
"#;

/// A list or a map taken whole by an `<assign>` costs each cell it holds at
/// its bound besides the store's tick (docs/adr/0223, D5): the list sixteen
/// numbers, the map four entries of an 8-byte key and a number. Each
/// transition reads one variable, so the difference from the store of a
/// number is the copy's cells.
#[test]
fn a_list_or_a_map_stored_whole_costs_each_cell_it_holds_at_its_bound() {
    let at = whole_transitions();
    let whole = |cells: u128| {
        contract(Operation::WholeStore, &Term::constant(cells))
            .at_build()
            .expect("a store of a bounded value has a value")
    };
    let number = at[0];
    assert_eq!(at[1], number - 1 + whole(16), "a list of sixteen numbers");
    assert_eq!(
        at[2],
        number - 1 + whole(4 * (8 + 1)),
        "a map of four entries"
    );
}

/// The value at the build of each transition of [`WHOLE`], in document order.
fn whole_transitions() -> Vec<u128> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("whole.scxml");
    std::fs::write(&path, WHOLE).expect("write the machine");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("whole is read: {e:?}"));
    MacrostepCost::of(&model, dir.path())
        .transitions
        .iter()
        .map(|transition| valued(&transition.term))
        .collect()
}

/// A text appended to a list or put into a map or a set costs each of its bytes, as
/// one stored in a variable does (docs/adr/0223, D5, as amended 2026-12-31): beside
/// the test's tick, the statement's own and the reads of the key and the value, and
/// a put's search, which reads its key and compares it with those of four entries.
/// Red where a value put into a collection costs a number's tick.
#[test]
fn a_text_put_into_a_collection_costs_each_byte_it_holds() {
    let at = whole_transitions();
    assert_eq!(at[3], 1 + (1 + 8) + 1, "a text appended");
    let searched = 1 + 4 * (1 + 8) + 8;
    assert_eq!(at[4], 1 + searched + 8 + 2, "a number put under a text");
    assert_eq!(at[5], 1 + searched + 8 + 1, "a text put into a set");
}

/// A `<foreach>` whose body writes the list it walks walks a copy of it, and one
/// whose body does not walks the list where it stands: beside the test's tick, the
/// loop's own, its source, its sixteen rounds, and a round's assignment (2) or its
/// clear of sixteen elements. Red where the copy is not counted.
#[test]
fn a_foreach_whose_body_writes_its_list_costs_a_copy_of_it() {
    let at = whole_transitions();
    let own = 1 + (1 + 1 + 16);
    assert_eq!(at[6], own + 16 * 2, "a list the body reads");
    assert_eq!(at[7], own + 16 + 16 * (1 + 16), "a list the body clears");
}

/// An `<if>` costs its tests and the dearest of its blocks, whichever block
/// that is: a call in its `<elseif>` or its `<else>` is counted as one in its
/// then-block is, and an `<if>` whose blocks call nothing costs less than the
/// call. The transition on `tick` makes the call in every variant, since a
/// document that imports an algorithm calls it. Turns red if the walk of an
/// `<if>`'s blocks (`Action::nested_blocks`) leaves out a block.
#[test]
fn an_if_costs_the_dearest_of_its_blocks_whichever_it_is() {
    let cheap = r#"      <assign location="repeated" expr="true"/>"#;
    let shaped = |then: &str, elseif: &str, otherwise: &str| {
        format!(
            "      <if cond=\"repeated\">\n{then}\n      <elseif cond=\"repeated === false\"/>\n\
             {elseif}\n      <else/>\n{otherwise}\n      </if>"
        )
    };
    let go_term = |go: &str| {
        let (_, cost) = beside_pairs(&ticking("branches", "", 16, go, CALL));
        cost.transitions
            .iter()
            .find(|transition| transition.state == "a" && transition.index == 0)
            .map(|transition| valued(&transition.term))
            .unwrap_or_else(|| panic!("the transition on `go` is listed: {:?}", cost.transitions))
    };
    let nowhere = go_term(&shaped(cheap, cheap, cheap));
    assert!(
        nowhere < 1849,
        "no block calls, and the <if> costs {nowhere}"
    );
    for (block, go) in [
        ("then", shaped(CALL, cheap, cheap)),
        ("elseif", shaped(cheap, CALL, cheap)),
        ("else", shaped(cheap, cheap, CALL)),
    ] {
        let value = go_term(&go);
        assert!(
            value >= nowhere + 1800,
            "the call in the {block} block: {value}, {nowhere} with no call"
        );
    }
}
/// A record that names a person `called` and a field called `value`, beside a
/// union of it and of a note whose own `called` is shorter, and the record a
/// person an event was said for is read as.
const SHAPED_IMPORTS: [(&str, &str); 5] = [
    (
        "card.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="card" sce:event-name="card.sent">
  <datamodel>
    <data id="value" sce:type="string[8]" sce:direction="in"/>
    <data id="called" sce:type="string[64]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "note.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="note" sce:event-name="note.sent">
  <datamodel>
    <data id="called" sce:type="string[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "said_kind.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="said_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="none" value="0"/>
      <sce:variant name="card" value="1"/>
      <sce:variant name="note" value="2"/>
    </data>
  </datamodel>
</scxml>
"#,
    ),
    (
        "said.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="said">
  <sce:import kind="enum" src="said_kind.scxml" as="SaidKind"/>
  <sce:import kind="event-schema" src="card.scxml" as="Card"/>
  <sce:import kind="event-schema" src="note.scxml" as="Note"/>
  <datamodel>
    <data id="kind" sce:type="enum:SaidKind">
      <sce:case variant="none"/>
      <sce:case variant="card" record="Card"/>
      <sce:case variant="note" record="Note"/>
    </data>
  </datamodel>
</scxml>
"#,
    ),
    (
        "person.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="person" sce:event-name="person">
  <datamodel>
    <data id="subject" sce:type="string[256]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
];

/// The value at the build of the term of a transition with the test `cond` and
/// the content `content`, of a machine that keeps two optional records and two
/// optional unions of [`SHAPED_IMPORTS`] and an optional JSON object of 256
/// bytes, reads a person as one of those records, and names the limit `room`.
/// It keeps a text `given` of 4096 bytes and why one was not read, too. `None`
/// where the term reads a length no bound states.
fn shaped_transition(cond: &str, content: &str) -> Option<u128> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in SHAPED_IMPORTS {
        std::fs::write(dir.path().join(name), text).expect("write an import");
    }
    let path = dir.path().join("shaped.scxml");
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="shaped" sce:principal="Person">
  <sce:import kind="event-schema" src="card.scxml" as="Card"/>
  <sce:import kind="enum" src="said_kind.scxml" as="SaidKind"/>
  <sce:import kind="union" src="said.scxml" as="Said"/>
  <sce:import kind="event-schema" src="person.scxml" as="Person"/>
  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="LiftRefusal"/>
  <datamodel>
    <data id="given" sce:type="string[4096]" expr="''"/>
    <data id="why" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null"/>
    <data id="count" sce:type="uint32" expr="0"/>
    <data id="roomy" sce:type="string[room=4]" expr="''"/>
    <data id="pick" sce:type="optional&lt;record:Card&gt;" expr="null"/>
    <data id="other" sce:type="optional&lt;record:Card&gt;" expr="null"/>
    <data id="extra" sce:type="optional&lt;json_object[256, depth 4, members 8]&gt;" expr="null"/>
    <data id="one" sce:type="optional&lt;union:Said&gt;" expr="null"/>
    <data id="two" sce:type="optional&lt;union:Said&gt;" expr="null"/>
  </datamodel>
  <state id="a">
    <transition event="go" cond="{cond}" type="internal">
{content}
    </transition>
  </state>
</scxml>
"#
    );
    std::fs::write(&path, &text).expect("write the machine");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("shaped is read: {e:?}\n{text}"));
    let cost = MacrostepCost::of(&model, dir.path());
    let [transition] = cost.transitions.as_slice() else {
        panic!("one transition is listed: {:?}", cost.transitions)
    };
    transition.term.at_build()
}

/// What a comparison of two texts of `bytes` costs.
fn compared(bytes: u128) -> u128 {
    valued(&contract(Operation::TextComparison, &Term::constant(bytes)))
}

/// A field of the present value of an optional record is read at the type its
/// schema states, and `.value` names that present value though the record has a
/// field called `value` too. The test's tick, the two tests of presence (3
/// each), the two `&&` and the two reads (3 each) are 15. Red where the present
/// record is not read, which leaves the comparison no value, and where
/// `pick.value` is the record's own field of 8 bytes.
#[test]
fn a_field_of_a_present_record_is_read_at_the_type_its_schema_states() {
    let present = "pick !== null &amp;&amp; other !== null";
    for (field, bytes) in [("called", 64), ("value", 8)] {
        assert_eq!(
            shaped_transition(
                &format!("{present} &amp;&amp; pick.value.{field} === other.value.{field}"),
                ""
            ),
            Some(15 + compared(bytes)),
            "{field}"
        );
    }
}

/// A field two cases of a union have is the longer of the two, and its tag is a
/// number. Each value is tested present (3) and for its case (6): 18, four
/// `&&`, two reads of a field (3 each) and the test's tick, 29. Red where a union
/// is not read.
#[test]
fn a_field_of_a_union_is_as_long_as_the_longest_of_its_cases() {
    let proven =
        "one !== null &amp;&amp; one.value.kind === SaidKind.card &amp;&amp; two !== null \
                  &amp;&amp; two.value.kind === SaidKind.card";
    assert_eq!(
        shaped_transition(
            &format!("{proven} &amp;&amp; one.value.called === two.value.called"),
            ""
        ),
        Some(29 + compared(64))
    );
}

/// A union taken whole copies its tag and the fields of the case that holds the
/// most, the card's 72 bytes. Beside the store, the test's tick, the test
/// `count === 0` (3) and the read of `two`. Red where the store of a union
/// costs a number's tick.
#[test]
fn a_union_stored_whole_costs_its_tag_and_its_largest_case() {
    let stored = valued(&contract(
        Operation::WholeStore,
        &Term::constant(1 + 8 + 64),
    ));
    assert_eq!(
        shaped_transition(
            "count === 0",
            r#"      <assign location="one" expr="two"/>"#
        ),
        Some(1 + 3 + stored + 1)
    );
}

/// A limit of the build is a number, so a sum of two costs a tick: the test's
/// tick, the two reads (3 each), the sum, the read of `count` and the
/// comparison. Red where the limit's shape is not read, whose sum may be a text
/// of any length.
#[test]
fn a_limit_of_the_build_is_read_as_a_number() {
    assert_eq!(
        shaped_transition("_x.limits.room + _x.limits.room &gt; count", ""),
        Some(1 + 3 + 3 + 1 + 1 + 1)
    );
}

/// The person an event was said for and one quoted are optional records of the
/// schema the document declares, and the instant of the turn is a number. Each
/// person is tested present (4) and read (4), with two `&&` and the test's tick:
/// 19. Red where what the platform holds under `_x` is not read.
#[test]
fn a_person_is_read_at_the_type_the_document_declares() {
    assert_eq!(
        shaped_transition(
            "_x.principal !== null &amp;&amp; _x.quoted !== null \
             &amp;&amp; _x.principal.value.subject === _x.quoted.value.subject",
            ""
        ),
        Some(19 + compared(256))
    );
    assert_eq!(
        shaped_transition("_x.now_ms + _x.now_ms &gt; count", ""),
        Some(1 + 2 + 2 + 1 + 1 + 1)
    );
}

/// A member of a JSON object is a text as long as the object at most, so a text
/// joined to it, its default an empty one, is logged a byte a tick. The test's
/// tick and `count === 0` (3) besides, the join's own nodes and its bytes are
/// more than the 256 again. Red where what `member` answers is a number, whose
/// join is one tick and whose log has no length.
#[test]
fn a_member_of_a_json_object_is_as_long_as_the_object() {
    let logged = shaped_transition(
        "count === 0",
        r#"      <if cond="extra !== null">
        <log expr="'x' + (member(extra.value, 'a') ?? '')"/>
      </if>"#,
    );
    assert!(
        logged.is_some_and(|ticks| ticks >= 2 * (1 + 256)),
        "{logged:?}"
    );
}

/// A read of a member walks the object, each of its bytes at most once
/// (docs/adr/0163, "Amendment (2026-12-25)", A3): beside a comparison of the object
/// itself, the read adds its walk, the name it reads and the read of the present
/// value. Red where the read is a tick whatever the object holds.
#[test]
fn a_member_of_a_json_object_costs_the_walk_of_the_object() {
    let of = |cond: &str| shaped_transition(cond, "").unwrap_or_else(|| panic!("{cond}: no value"));
    assert_eq!(
        of("extra !== null &amp;&amp; member(extra.value, 'a') === null")
            - of("extra !== null &amp;&amp; extra === null"),
        1 + 1 + (1 + 256)
    );
}

/// What an event is known by, `_event.origin`, is a text no declaration bounds,
/// so a text joined to it and to a number has no value: never the tick of a sum
/// of two numbers. Red where a member of `_event` is read as an enum's variant.
#[test]
fn a_text_the_platform_gives_an_event_has_no_length() {
    assert_eq!(
        shaped_transition("(_event.origin + count) === ''", ""),
        None
    );
}

/// An event holds a copy of each value it carries, so a `<send>` costs each cell of
/// a `<param>`'s value, of a variable its namelist names and of its `<content>`
/// (docs/adr/0223, D5, as amended 2026-12-31): the text of 4096 bytes over a
/// number. Red where any of the three costs a tick.
#[test]
fn a_send_costs_each_cell_of_the_values_its_event_carries() {
    let of = |send: &str| {
        shaped_transition("count === 0", send).unwrap_or_else(|| panic!("{send}: no value"))
    };
    for (text, number) in [
        (
            r#"<send event="told"><param name="said" expr="given"/></send>"#,
            r#"<send event="told"><param name="said" expr="count"/></send>"#,
        ),
        (
            r#"<send event="told"><param name="said" location="given"/></send>"#,
            r#"<send event="told"><param name="said" location="count"/></send>"#,
        ),
        (
            r#"<send event="told" namelist="given"/>"#,
            r#"<send event="told" namelist="count"/>"#,
        ),
        (
            r#"<send event="told"><content expr="given"/></send>"#,
            r#"<send event="told"><content expr="count"/></send>"#,
        ),
    ] {
        assert_eq!(of(text), of(number) + 4096, "{text}");
    }
}

/// What an event is known by is a text no declaration bounds, so an event that
/// carries it on has no bound of what its `<send>` copies. Red where a value whose
/// kind is not read is copied in a tick.
#[test]
fn a_value_that_is_not_read_has_no_bound_where_it_is_copied() {
    assert_eq!(
        shaped_transition(
            "count === 0",
            r#"      <send event="told"><param name="by" expr="_event.origin"/></send>"#
        ),
        None
    );
}

/// A lift reads its text once, a byte a tick, and stores what it says or why it
/// says nothing: the record's 72 cells, and the refusal's code, its path of 256
/// bytes, its bound and its offset. Beside them the read of `given`, the test's
/// tick and `count === 0` (3). Red where the work of a lift is not counted,
/// which leaves every machine that lifts no value.
#[test]
fn a_lift_costs_its_text_and_what_it_stores() {
    let read = valued(&contract(Operation::Lift, &Term::constant(4096)));
    let stored = |cells: u128| valued(&contract(Operation::WholeStore, &Term::constant(cells)));
    assert_eq!(
        shaped_transition(
            "count === 0",
            r#"      <sce:lift text="given" schema="Card" location="pick" refusal="why"/>"#
        ),
        Some(1 + 3 + read + 1 + stored(8 + 64) + stored(1 + 256 + 1 + 1))
    );
}
