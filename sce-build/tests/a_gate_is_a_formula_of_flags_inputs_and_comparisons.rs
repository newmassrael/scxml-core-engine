// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A gate is a formula (docs/adr/0100 §1.3): `!`, `&&`, `||` and
//! parentheses over one-bit flags, one-bit flag inputs and a chain's
//! membership, and a comparison of a wider flag or input with a constant.
//!
//! Held here: the parser reads the formula as written; it refuses a string
//! that is no sentence of the grammar, and reads a flag or an input only at
//! the width its reading takes (`codec/predicate-operand-width`); two gates are
//! the same gate for the co-gating rules where they mean the same; the roles
//! make a gate group of a formula over the codec's own flags (docs/adr/0065 §6
//! R4c, widened); and every backend refuses a codec that holds a formula that
//! is no disjunction of clauses by name, until its step of docs/adr/0100.

use std::path::Path;

use sce_build::forge::codec_roles::{self, GateVar};
use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{
    CodecModel, ForgeDocument, PresentIfAtom, PresentIfComparison, PresentIfOp, PresentIfPredicate,
};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const NAME: &str = "codec_present_if_formula";

/// The one-bit input `urgent` and the three-bit input `level`.
const BOTH_INPUTS: &str = r#"    <sce:flag-input name="urgent" width="1"/>
    <sce:flag-input name="level" width="3"/>"#;

/// A codec handed the one-bit input `urgent` and the three-bit input `level`
/// ([`codec_with`]).
fn codec(fields: &str) -> String {
    codec_with(BOTH_INPUTS, fields)
}

/// A codec handed `inputs`, whose carrier `head` holds the one-bit flags `A`
/// to `D` and the two-bit flag `enc`, with `fields` after it.
fn codec_with(inputs: &str, fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{NAME}">
  <sce:flag-inputs>
{inputs}
  </sce:flag-inputs>
  <datamodel>
    <sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="A" bit="0"/>
      <sce:flag name="B" bit="1"/>
      <sce:flag name="enc" bit="2" width="2"/>
      <sce:flag name="C" bit="4"/>
      <sce:flag name="D" bit="5"/>
    </sce:flags>
{fields}
  </datamodel>
</scxml>"#
    )
}

/// A one-byte field `id` at `byte` gated on `gate`, written as the attribute
/// holds it.
fn gated(id: &str, byte: u32, gate: &str) -> String {
    let gate = gate.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"    <sce:field id="{id}" sce:type="uint8" sce:byte="{byte}" sce:bit-size="8"
               sce:present-if="{gate}"/>"#
    )
}

fn parse(text: &str) -> Result<CodecModel, Located<ForgeError>> {
    parse_forge_with_imports(text, DocumentLabel::symmetric(NAME)).map(|parsed| {
        match parsed.expect("a codec document").document {
            ForgeDocument::Codec(model) => model,
            other => panic!("expected a codec, got {other:?}"),
        }
    })
}

/// The gate of the field `id` of the codec `fields` makes.
fn gate_of(fields: &str, id: &str) -> PresentIfPredicate {
    let model = parse(&codec(fields)).unwrap_or_else(|e| panic!("the codec parses: {e:?}"));
    model
        .fields
        .iter()
        .find(|f| f.id == id)
        .and_then(|f| f.present_if.clone())
        .unwrap_or_else(|| panic!("the field {id} is gated"))
}

/// The code of the refusal of `fields`, with its `expected` and `actual`.
fn refusal(fields: &str) -> (String, Option<Vec<String>>, Option<String>) {
    let err = match parse(&codec(fields)) {
        Ok(_) => panic!("the codec must be refused:\n{fields}"),
        Err(e) => e,
    };
    let payload = err.diagnostic_payload();
    (
        payload.code.as_str().to_string(),
        payload.expected,
        payload.actual,
    )
}

fn local(flag: &str) -> PresentIfPredicate {
    PresentIfPredicate::Atom(PresentIfAtom::local("head", flag))
}

/// A conjunction, a negated group and an input are read as the tree they
/// write, `&&` binding tighter than `||`, and spelled back as written.
#[test]
fn a_formula_is_read_as_the_tree_it_writes() {
    let gate = gate_of(&gated("x", 1, "head.A && !(head.B || urgent)"), "x");
    assert_eq!(
        gate,
        PresentIfPredicate::And(vec![
            local("A"),
            PresentIfPredicate::Not(Box::new(PresentIfPredicate::Or(vec![
                local("B"),
                PresentIfPredicate::Atom(PresentIfAtom::input("urgent")),
            ]))),
        ])
    );
    assert_eq!(gate.to_string(), "head.A && !(head.B || urgent)");
    assert!(
        gate.clauses().is_none(),
        "a conjunction is no disjunction of clauses"
    );

    let gate = gate_of(&gated("y", 1, "head.C || head.D && !head.A"), "y");
    assert_eq!(
        gate,
        PresentIfPredicate::Or(vec![
            local("C"),
            PresentIfPredicate::And(vec![
                local("D"),
                PresentIfPredicate::literal(PresentIfAtom::local("head", "A"), true),
            ]),
        ])
    );
}

/// A multi-bit flag and a multi-bit input are compared with a constant, kept
/// as written.
#[test]
fn a_wide_flag_or_input_is_compared_with_a_constant() {
    let gate = gate_of(&gated("x", 1, "head.enc == 0b10 || level != 7"), "x");
    let PresentIfPredicate::Or(each) = &gate else {
        panic!("a disjunction of two comparisons: {gate:?}");
    };
    assert_eq!(
        each[0],
        PresentIfPredicate::Cmp(PresentIfComparison {
            operand: PresentIfAtom::local("head", "enc"),
            op: PresentIfOp::Eq,
            value: 2,
            value_text: "0b10".to_string(),
        })
    );
    assert_eq!(
        each[1],
        PresentIfPredicate::Cmp(PresentIfComparison {
            operand: PresentIfAtom::input("level"),
            op: PresentIfOp::Ne,
            value: 7,
            value_text: "7".to_string(),
        })
    );
    assert_eq!(gate.to_string(), "head.enc == 0b10 || level != 7");
}

/// A flag or an input wider than one bit read as a truth value is refused,
/// naming it and the one-bit width the reading takes.
#[test]
fn a_wide_flag_or_input_read_as_a_truth_value_is_refused() {
    for (gate, operand) in [("head.enc", "head.enc"), ("head.A || level", "level")] {
        let (code, expected, actual) = refusal(&gated("x", 1, gate));
        assert_eq!(code, "codec/predicate-operand-width", "{gate}");
        assert_eq!(
            expected,
            Some(vec!["a one-bit flag or input".to_string()]),
            "{gate}"
        );
        assert_eq!(actual.as_deref(), Some(operand), "{gate}");
    }
}

/// A one-bit flag or input compared is refused: it has one spelling, the atom.
#[test]
fn a_one_bit_flag_or_input_compared_is_refused() {
    for (gate, operand) in [("head.A == 1", "head.A"), ("urgent != 0", "urgent")] {
        let (code, expected, actual) = refusal(&gated("x", 1, gate));
        assert_eq!(code, "codec/predicate-operand-width", "{gate}");
        assert_eq!(
            expected,
            Some(vec!["a flag or an input wider than one bit".to_string()]),
            "{gate}"
        );
        assert_eq!(actual.as_deref(), Some(operand), "{gate}");
    }
}

/// A constant past the width of what it is compared with is refused, and the
/// largest the width holds is not.
#[test]
fn a_constant_past_the_operand_s_width_is_refused() {
    let (code, expected, actual) = refusal(&gated("x", 1, "head.enc == 4"));
    assert_eq!(code, "codec/predicate-operand-width");
    assert_eq!(expected, Some(vec!["a constant below 4".to_string()]));
    assert_eq!(actual.as_deref(), Some("head.enc"));
    let (code, expected, _) = refusal(&gated("x", 1, "level == 0x8"));
    assert_eq!(code, "codec/predicate-operand-width");
    assert_eq!(expected, Some(vec!["a constant below 8".to_string()]));
    gate_of(&gated("x", 1, "head.enc == 3 && level == 7"), "x");
}

/// A string that is no sentence of the grammar is refused on the attribute,
/// whose text the refusal quotes as the document writes it (its `&` an
/// entity, SCE_ERROR_CONTRACT.md §2.4).
#[test]
fn what_is_no_sentence_of_the_grammar_is_refused() {
    for gate in [
        "head.A &&",
        "(head.A || head.B",
        "head.A head.B",
        "head.enc ==",
        "!",
        "head.A || || head.B",
    ] {
        let (code, _, actual) = refusal(&gated("x", 1, gate));
        assert_eq!(code, "validation/attribute-rule-violated", "{gate}");
        assert_eq!(actual, Some(gate.replace('&', "&amp;")), "{gate}");
    }
}

/// A gated field and its gated length are co-gated by meaning: two spellings
/// of one truth table are one gate, and two truth tables are not.
#[test]
fn a_length_and_its_field_are_co_gated_by_meaning() {
    let measured = |length_gate: &str, field_gate: &str| {
        let length_gate = length_gate.replace('&', "&amp;");
        let field_gate = field_gate.replace('&', "&amp;");
        codec(&format!(
            r#"    <sce:field id="body_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="{length_gate}"/>
    <sce:field id="body" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="body_len" sce:max-size="8"
               sce:present-if="{field_gate}"/>"#
        ))
    };
    for (length_gate, field_gate) in [
        ("head.A || head.B", "head.B || head.A"),
        ("!(head.A || head.B)", "!head.A && !head.B"),
        ("head.enc != 0", "!(head.enc == 0)"),
    ] {
        parse(&measured(length_gate, field_gate)).unwrap_or_else(|e| {
            panic!(
                "'{length_gate}' and '{field_gate}' are one gate: {:?}",
                e.error
            )
        });
    }
    let err = parse(&measured("head.A || head.B", "head.A && head.B"))
        .expect_err("two truth tables are two gates");
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "validation/attribute-rule-violated"
    );
}

/// The model of `fields` and its roles.
fn roles_of(fields: &str) -> codec_roles::CodecRoles {
    let model = parse(&codec(fields)).unwrap_or_else(|e| panic!("the codec parses: {e:?}"));
    codec_roles::classify(&model, &[])
}

fn flag(name: &str) -> GateVar {
    GateVar::Flag {
        carrier: "head".to_string(),
        flag: name.to_string(),
    }
}

/// A formula over two one-bit flags of the codec's own carrier that no other
/// gate reads is a group (docs/adr/0065 §6 R4c, widened): an arm for the
/// assignment that satisfies it holding the fields it gates, and, as three
/// assignments falsify it, an arm of no field for each of those, so the value
/// says which and the flags are derived from the arm.
#[test]
fn a_conjunction_of_the_codec_s_own_flags_is_a_group_of_arms() {
    let roles = roles_of(&format!(
        "{}\n{}",
        gated("p", 1, "head.A && head.B"),
        gated("q", 2, "head.A && head.B")
    ));
    let group = roles
        .groups
        .iter()
        .find(|g| g.contains("p"))
        .expect("the conjunction makes a group");
    assert_eq!(group.gates, vec![flag("A"), flag("B")]);
    let arms: Vec<(Vec<bool>, Vec<String>)> = group
        .arms
        .iter()
        .map(|arm| (arm.values.clone(), arm.fields.clone()))
        .collect();
    assert_eq!(
        arms,
        vec![
            (vec![true, true], vec!["p".to_string(), "q".to_string()]),
            (vec![false, false], vec![]),
            (vec![true, false], vec![]),
            (vec![false, true], vec![]),
        ]
    );
    assert_eq!(group.absent, None, "the value always says one arm");
}

/// A disjunction keeps the group it was (docs/adr/0065 §6 R4c): an arm for each
/// assignment that satisfies it, and none under the one that does not.
#[test]
fn a_disjunction_keeps_the_group_it_was() {
    let roles = roles_of(&format!(
        "{}\n{}",
        gated("p", 1, "head.C || head.D"),
        gated("q", 2, "head.C || head.D")
    ));
    let group = roles
        .groups
        .iter()
        .find(|g| g.contains("p"))
        .expect("the disjunction makes a group");
    assert_eq!(group.gates, vec![flag("C"), flag("D")]);
    let values: Vec<Vec<bool>> = group.arms.iter().map(|arm| arm.values.clone()).collect();
    assert_eq!(
        values,
        vec![vec![true, false], vec![false, true], vec![true, true]]
    );
    assert_eq!(group.absent, Some(vec![false, false]));
}

/// A formula that compares, or reads an input, is a check of the encode and
/// no group.
#[test]
fn a_formula_that_compares_or_reads_an_input_is_a_check() {
    for gate in ["head.A && head.enc == 2", "head.A && urgent"] {
        let roles = roles_of(&format!("{}\n{}", gated("p", 1, gate), gated("q", 2, gate)));
        assert!(
            roles.group_of("p").is_none(),
            "'{gate}' decides no group: {:?}",
            roles.groups
        );
        assert!(
            roles.checks.iter().any(|check| check.field == "p"),
            "'{gate}' is a check"
        );
    }
}

/// Every backend refuses a codec whose gate is a formula that is no
/// disjunction of clauses by name, naming the field and the formula. The codec
/// is handed one-bit inputs alone: a wider one is named before any gate
/// (`a_flag_input_is_as_wide_as_it_declares.rs`).
#[test]
fn every_backend_refuses_a_formula_by_name() {
    let text = codec_with(
        r#"    <sce:flag-input name="urgent" width="1"/>"#,
        &gated("x", 1, "head.A && head.B"),
    );
    for language in [
        Language::Rust,
        Language::Cpp,
        Language::C11,
        Language::Go,
        Language::Kotlin,
        Language::Python,
        Language::Swift,
    ] {
        let options = match language {
            Language::Go => ForgeCompileOptions {
                go_module_prefix: Some("example.com/generated".to_string()),
                ..ForgeCompileOptions::default()
            },
            _ => ForgeCompileOptions::default(),
        };
        let err = sce_build::compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(NAME),
            language,
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &options,
        )
        .err()
        .unwrap_or_else(|| panic!("{language:?} must refuse the formula"));
        let message = err.to_string();
        assert!(
            message.contains("the field 'x' is gated on `head.A && head.B`")
                && message.contains(&format!("has no {language:?} lowering yet")),
            "{language:?} refuses it by name: {message}"
        );
    }
}

/// A disjunction of clauses is printed as it was: the Rust backend generates
/// the codec whose gate is one, beside a one-bit input.
#[test]
fn a_disjunction_of_clauses_is_printed() {
    let text = codec_with(
        r#"    <sce:flag-input name="urgent" width="1"/>"#,
        &gated("x", 1, "head.C || head.D"),
    );
    sce_build::compile_forge_with_imports(
        &text,
        DocumentLabel::symmetric(NAME),
        Language::Rust,
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("a disjunction of clauses is printed: {e}"));
}
