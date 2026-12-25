// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An exemption is explicit, local, gives its reason, and is counted
//! (docs/adr/0169, D4): `<sce:exempt obligation reason answers>` stands on the
//! element whose obligation it waives, an algorithm's signature for a call of it
//! and the root of a statechart for a macrostep of it, and the obligation
//! manifest lists it. One with no reason is refused
//! (`obligation/exemption-without-reason`), one of well-formedness, totality,
//! termination, a bound, an inductive invariant or a seam's contract
//! (`obligation/exemption-not-exemptible`), and one that waives nothing the generator
//! derives (`obligation/exemption-matches-nothing`).
//!
//! * `pairs_exempt`: the body of `pairs`, 117452806 ticks past the default of a
//!   call, whose signature waives the budget: generated on every backend.
//! * `macrostep_pairs_exempt`: the machine of `macrostep_pairs`, past the default of a
//!   macrostep, whose root waives it: generated, and still held to a
//!   deployment's budget of a reaction.

use std::path::{Path, PathBuf};

use sce_build::forge::cost_term::check;
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, Stage, ToDiagnostics};
use sce_build::forge::error::ForgeError;
use sce_build::forge::exemption::{COST, NOT_EXEMPTIBLE};
use sce_build::forge::model::{AlgorithmModel, ForgeDocument, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::formal::document_model::{Reading, Slots};
use sce_build::formal::obligations::{self, Limits, ROOT_NODE, SIGNATURE_NODE};
use sce_build::formal::properties::Unread;
use sce_build::generator::Language;
use sce_build::macrostep_cost::MacrostepCost;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// The exemption `pairs_exempt` writes, as a pseudo page and the manifest keep it.
const PAIRS_REASON: &str = "a test of the exemption ledger: the walk of every pair is the point";

/// The fixture `name`, under `sce-build/tests/fixtures/cost_budget`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cost_budget")
        .join(format!("{name}.scxml"))
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("the fixture reads")
}

fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the document parses: {e:?}\n{text}"))
        .expect("a forge document")
}

fn algorithm_of(parsed: &ParsedForge) -> &AlgorithmModel {
    match &parsed.document {
        ForgeDocument::Algorithm(model) => model,
        other => panic!("an algorithm, got {:?}", other.kind()),
    }
}

/// The first record of the refusal of `text` where it is read.
fn refused_where_read(text: &str) -> Diagnostic {
    match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("the document is read:\n{text}"),
        Err(refused) => refused.error.to_diagnostics().remove(0),
    }
}

/// `pairs_budgeted` with `exempt` written after its budget.
fn budgeted_with(exempt: &str) -> String {
    let text = read("pairs_budgeted");
    let budget = r#"<sce:budget ticks="134217728"/>"#;
    assert!(text.contains(budget), "the fixture declares its budget");
    text.replace(budget, &format!("{budget}\n    {exempt}"))
}

/// A call past its budget, whose signature waives the budget with its reason,
/// is generated on every backend and lowered for the Interpreter, and its model
/// keeps the exemption as it is written.
#[test]
fn a_call_past_its_budget_is_waived_where_its_signature_says_why() {
    let parsed = parse(&read("pairs_exempt"));
    let model = algorithm_of(&parsed);
    let exemption = &model.signature.exemptions[0];
    assert_eq!(exemption.obligation, COST);
    assert_eq!(exemption.reason, PAIRS_REASON);
    assert_eq!(exemption.answers.as_deref(), Some("docs/adr/0169, D4"));
    if let Err(refused) = check(model, &[]) {
        panic!("the exemption waives the budget: {refused}");
    }
    for &language in Language::ALL {
        if let Err(refused) = sce_build::compile_forge_file(
            &fixture("pairs_exempt"),
            language,
            &[],
            &ForgeCompileOptions {
                go_module_prefix: Some("example.com/probe".to_string()),
                ..ForgeCompileOptions::default()
            },
        ) {
            panic!(
                "pairs_exempt is refused on {}: {}",
                language.canonical_name(),
                refused.error
            );
        }
    }
    let path = fixture("pairs_exempt");
    if let Err(refused) = lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        panic!("the Interpreter refuses pairs_exempt: {}", refused.error);
    }
}

/// An exemption of a call within its budget waives nothing, and is refused
/// where the cost is judged, naming the cost and the budget it is within.
#[test]
fn an_exemption_of_a_call_within_its_budget_matches_nothing() {
    let parsed = parse(&budgeted_with(
        r#"<sce:exempt obligation="cost" reason="no longer needed"/>"#,
    ));
    let refused = match check(algorithm_of(&parsed), &[]) {
        Ok(()) => panic!("an exemption of a cost within its budget is read"),
        Err(refused) => refused,
    };
    let why = refused.to_string();
    let record = refused.to_diagnostics().remove(0);
    assert_eq!(
        record.code,
        DiagnosticCode::ObligationExemptionMatchesNothing,
        "{why}"
    );
    assert!(matches!(record.stage, Stage::Validation), "{why}");
    assert_eq!(record.actual.as_deref(), Some(COST));
    for held in ["algorithm 'pairs_budgeted'", "117452806", "134217728"] {
        assert!(why.contains(held), "no `{held}` in: {why}");
    }
}

/// An exemption states its reason: one with none, one empty and one of spaces
/// alone are refused where they are read.
#[test]
fn an_exemption_without_its_reason_is_refused() {
    for exempt in [
        r#"<sce:exempt obligation="cost"/>"#,
        r#"<sce:exempt obligation="cost" reason=""/>"#,
        r#"<sce:exempt obligation="cost" reason="   " answers="docs/adr/0169"/>"#,
    ] {
        let record = refused_where_read(&budgeted_with(exempt));
        assert_eq!(
            record.code,
            DiagnosticCode::ObligationExemptionWithoutReason,
            "{exempt}: {}",
            record.message
        );
        assert!(matches!(record.stage, Stage::Validation));
    }
}

/// Well-formedness, totality, termination, a bound, an inductive invariant
/// and a seam's contract are never exempted, whatever reason is given.
#[test]
fn an_exemption_of_an_obligation_never_waived_is_refused() {
    assert_eq!(NOT_EXEMPTIBLE.len(), 6);
    for (kind, _, _) in NOT_EXEMPTIBLE {
        let record = refused_where_read(&budgeted_with(&format!(
            r#"<sce:exempt obligation="{kind}" reason="it is slow to state"/>"#
        )));
        assert_eq!(
            record.code,
            DiagnosticCode::ObligationExemptionNotExemptible,
            "{kind}: {}",
            record.message
        );
        assert_eq!(record.actual.as_deref(), Some(kind));
    }
}

/// An exemption of a kind of obligation the generator derives nothing of
/// waives nothing, and is refused where it is read.
#[test]
fn an_exemption_of_a_kind_nothing_derives_matches_nothing() {
    let record = refused_where_read(&budgeted_with(
        r#"<sce:exempt obligation="noninterference" reason="not yet stated"/>"#,
    ));
    assert_eq!(
        record.code,
        DiagnosticCode::ObligationExemptionMatchesNothing,
        "{}",
        record.message
    );
    assert_eq!(record.actual.as_deref(), Some("noninterference"));
}

/// One element waives one obligation once.
#[test]
fn a_second_exemption_of_one_obligation_is_refused() {
    let exempt = r#"<sce:exempt obligation="cost" reason="the first"/>"#;
    let record = refused_where_read(&budgeted_with(&format!(
        "{exempt}\n    <sce:exempt obligation=\"cost\" reason=\"the second\"/>"
    )));
    assert_eq!(
        record.code,
        DiagnosticCode::ValidationDuplicateId,
        "{}",
        record.message
    );
    assert!(record.message.contains("exemption"), "{}", record.message);
}

/// An exemption stands on the element whose obligation it waives: one under
/// an algorithm's root, beside its signature, is read nowhere and refused.
#[test]
fn an_exemption_out_of_its_place_is_refused() {
    let text = read("pairs_budgeted").replace(
        "  <sce:signature>",
        "  <sce:exempt obligation=\"cost\" reason=\"misplaced\"/>\n  <sce:signature>",
    );
    let record = refused_where_read(&text);
    assert_eq!(
        record.code,
        DiagnosticCode::ValidationMisplacedElement,
        "{}",
        record.message
    );
}

/// A generic within its budget at every instance waives nothing by an
/// exemption, and is refused where it is read, with no instance.
#[test]
fn a_generic_within_its_budget_at_every_instance_waives_nothing() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="walk" version="1.0">
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint16"/>
    <sce:budget ticks="8 * $N + 16"/>
    <sce:exempt obligation="cost" reason="kept from an older body"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint16" init="0"/>
    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;
    let record = refused_where_read(text);
    assert_eq!(
        record.code,
        DiagnosticCode::ObligationExemptionMatchesNothing,
        "{}",
        record.message
    );
    assert!(
        record.message.contains("every instance"),
        "{}",
        record.message
    );
}

/// The model of the machine `name` written as `text` beside the algorithm it
/// imports, and the cost of a macrostep of it.
fn machine(text: &str) -> (sce_build::model::SCXMLModel, MacrostepCost) {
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
        .unwrap_or_else(|e| panic!("the machine is read: {e:?}"));
    let cost = MacrostepCost::of(&model, dir.path());
    (model, cost)
}

/// A machine past the default budget of a macrostep, whose root waives it with
/// its reason, generates; a deployment's budget of a reaction is the
/// deployment's, and holds it still, at `generate`.
#[test]
fn a_machine_waives_the_budget_of_its_macrostep_and_not_its_deployments() {
    let (mut model, cost) = machine(&read("macrostep_pairs_exempt"));
    assert_eq!(model.exemptions.len(), 1);
    assert_eq!(model.exemptions[0].obligation, COST);
    if let Some(refused) = cost.refusal(&model) {
        panic!("the root's exemption waives the macrostep's budget: {refused}");
    }
    if let Err(refused) = sce_build::compile_scxml_lang_typed(
        fixture("macrostep_pairs_exempt")
            .to_str()
            .expect("a utf-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
    ) {
        panic!("macrostep_pairs_exempt is refused: {}", refused.error);
    }
    model.reaction_budget = Some(10);
    let refused = cost
        .refusal(&model)
        .expect("a deployment's budget of a reaction holds");
    let record = ForgeError::from(refused).to_diagnostics().remove(0);
    assert_eq!(record.code, DiagnosticCode::ObligationCostOverBudget);
    assert!(matches!(record.stage, Stage::Generate));
}

/// A machine within the budget its root declares waives nothing by an
/// exemption, and is refused where its macrostep is judged.
#[test]
fn a_machine_exemption_within_its_budget_matches_nothing() {
    let text = read("macrostep_pairs_budgeted");
    let budget = r#"<sce:budget ticks="268435456"/>"#;
    assert!(text.contains(budget));
    let (model, cost) = machine(&text.replace(
        budget,
        &format!("{budget}\n  <sce:exempt obligation=\"cost\" reason=\"no longer needed\"/>"),
    ));
    let refused = cost
        .refusal(&model)
        .expect("an exemption of a macrostep within its budget waives nothing");
    let record = ForgeError::from(refused).to_diagnostics().remove(0);
    assert_eq!(
        record.code,
        DiagnosticCode::ObligationExemptionMatchesNothing
    );
    assert_eq!(record.actual.as_deref(), Some(COST));
}

/// The obligation manifest lists every exemption the documents write, the
/// element it stands on and its reason, and the listing counts them. The
/// machine here waives a cost it does not pass, which `generate` refuses: the
/// ledger lists what the documents write, and the generator judges it.
#[test]
fn the_obligation_manifest_lists_every_exemption() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let lamp = dir.path().join("lamp.scxml");
    std::fs::write(
        &lamp,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <sce:exempt obligation="cost" reason="a reason the ledger keeps"/>
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#,
    )
    .expect("write the lamp");
    let documents = [fixture("pairs_exempt"), lamp.clone()];
    let manifest = match obligations::derive(
        sce_build::GENERATOR_SOURCE_DIGEST,
        &documents,
        Limits {
            outside: &[],
            features: None,
            slots: Slots::default(),
        },
        Reading::default(),
    ) {
        Ok(manifest) => manifest,
        Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
        Err(Unread::Formal(err)) => panic!("refused: {err}"),
    };
    let ledger: Vec<(&str, &str, &str)> = manifest
        .exemptions
        .iter()
        .map(|e| (e.node, e.obligation.as_str(), e.reason.as_str()))
        .collect();
    assert_eq!(
        ledger,
        [
            (SIGNATURE_NODE, COST, PAIRS_REASON),
            (ROOT_NODE, COST, "a reason the ledger keeps"),
        ]
    );
    assert_eq!(
        manifest.exemptions[0].answers.as_deref(),
        Some("docs/adr/0169, D4")
    );
    assert_eq!(manifest.exemptions[1].answers, None);
    assert_eq!(manifest.exemptions[1].document, lamp.to_string_lossy());
    let lines = obligations::listing(&manifest);
    assert!(
        lines.iter().any(|line| line == "2 exemption(s)"),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("exempt: ") && line.contains(PAIRS_REASON)),
        "{lines:?}"
    );
}
