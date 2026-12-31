// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A decimal, `decimal(P, S)`, is a type of the one type grammar
//! (docs/adr/0162, D1): read with its precision and its scale, refused where
//! its parameters break the grammar, a key, sized by its parameters alone (D8,
//! D9), exported in the forge AST by its constructor, and refused by name by
//! every lane that does not serve it (D12).
//!
//! # What is held
//!
//! * `decimal(9, 2)` and `decimal(9,2)` are one type; a parameter out of its
//!   range, past the precision, left out, signed, written with a leading zero
//!   or as a name is refused as `validation/attribute-rule-violated` on the
//!   attribute.
//! * `map<decimal(9, 2), uint8>[4]` is a type: a decimal is a key.
//! * `J(decimal(9, 2))` is 13 and `C(decimal(9, 2))` is 8; `C(decimal(38, 0))`
//!   is 21.
//! * A generation of a document that declares a decimal is refused by name on
//!   every backend but Rust, naming the lanes that serve one; on Rust, which
//!   serves it place by place, a place not lowered yet is refused by name
//!   naming the order of work. The Interpreter and the TTCN-3 export refuse it
//!   by name.
//! * A variable of a statechart is one of the places Rust serves: it is held
//!   in the type its parameters name, and an absent one beside it. What the
//!   machine sends of one is not served yet.
//! * `sce:scale` and `sce:offset` on a decimal are refused, and
//!   `sce:quantity` is read.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::profile_suite::{write_event_schema, write_suite};
use sce_build::forge::codegen_matrix::DECIMAL_BACKENDS;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::value_type::{
    cbor_max_len, json_max_len, DecimalType, TypeRefusal, TypeScope, ValueType, WrittenType,
};
use sce_build::generator::Language;
use sce_build::ttcn3_export::{export_suite, ExportError};
use sce_build::DocumentLabel;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `text` read as a type every bound of which is stated.
fn value_type(text: &str) -> ValueType {
    WrittenType::read(text)
        .unwrap_or_else(|refusal| panic!("{text} is read: {refusal:?}"))
        .bounded()
        .unwrap_or_else(|refusal| panic!("{text} is bounded: {refusal:?}"))
}

fn decimal(precision: u8, scale: u8) -> DecimalType {
    DecimalType::new(precision, scale).expect("parameters of the grammar")
}

fn code_of(refusal: &Located<ForgeError>) -> String {
    serde_json::to_value(refusal.error.to_diagnostics()[0].code)
        .expect("a code serialises")
        .as_str()
        .expect("a code is a string")
        .to_string()
}

/// An event schema whose one field `amount` is typed `ty` and carries
/// `extra` attributes.
fn schema_with(ty: &str, extra: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="payment" sce:event-name="payment.made">
  <datamodel>
    <data id="amount" sce:type="{ty}" {extra} sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// `document` read as the forge parser reads it.
fn parsed(document: &str) -> Result<ForgeDocument, Located<ForgeError>> {
    sce_build::forge::parser::parse_forge_with_imports(document, DocumentLabel::symmetric("probe"))
        .map(|parsed| parsed.expect("a forge document").document)
}

#[test]
fn a_decimal_is_read_with_its_precision_and_its_scale() {
    let spaced = value_type("decimal(9, 2)");
    let tight = value_type("decimal(9,2)");
    assert_eq!(spaced, tight);
    assert_eq!(spaced, ValueType::Decimal(decimal(9, 2)));
    assert_eq!(spaced.to_string(), "decimal(9, 2)");
    assert_eq!(decimal(9, 2).precision(), 9);
    assert_eq!(decimal(9, 2).scale(), 2);
    // The edges of the grammar are types.
    assert_eq!(
        value_type("decimal(1, 0)"),
        ValueType::Decimal(decimal(1, 0))
    );
    assert_eq!(
        value_type("decimal(38, 38)"),
        ValueType::Decimal(decimal(38, 38))
    );
    // A field of an event schema holds one.
    let Ok(ForgeDocument::EventSchema(schema)) = parsed(&schema_with("decimal(9,2)", "")) else {
        panic!("an event schema of a decimal field is read")
    };
    assert_eq!(schema.fields[0].sce_type, ValueType::Decimal(decimal(9, 2)));
}

#[test]
fn a_decimal_whose_parameters_break_the_grammar_is_refused_at_the_attribute() {
    for written in [
        "decimal(0, 0)",
        "decimal(39, 0)",
        "decimal(2, 3)",
        "decimal(9)",
        "decimal(9, -1)",
        "decimal(09, 2)",
        "decimal(digits=9, 2)",
    ] {
        assert!(
            matches!(
                WrittenType::read(written),
                Err(TypeRefusal::DecimalParameters { .. })
            ),
            "{written}: {:?}",
            WrittenType::read(written)
        );
        let refusal = parsed(&schema_with(written, "")).expect_err(written);
        assert_eq!(
            code_of(&refusal),
            "validation/attribute-rule-violated",
            "{written}"
        );
        let message = refusal.error.to_string();
        assert!(
            message.contains("decimal(P, S)") && message.contains("docs/adr/0162, D1"),
            "{written}: {message}"
        );
    }
    assert_eq!(DecimalType::new(0, 0), None);
    assert_eq!(DecimalType::new(39, 0), None);
    assert_eq!(DecimalType::new(2, 3), None);
}

#[test]
fn a_decimal_is_a_key() {
    let map = value_type("map<decimal(9, 2), uint8>[4]");
    assert_eq!(
        map.map_key(),
        Some(&ValueType::Decimal(decimal(9, 2))),
        "{map}"
    );
    let set = value_type("set<decimal(5, 0)>[2]");
    assert_eq!(set.map_key(), Some(&ValueType::Decimal(decimal(5, 0))));
}

#[test]
fn a_decimal_is_sized_by_its_parameters() {
    let env = TypeScope::default();
    let nine_two = ValueType::Decimal(decimal(9, 2));
    assert_eq!(json_max_len(&nine_two, &env).unwrap(), 13);
    assert_eq!(cbor_max_len(&nine_two, &env).unwrap(), 8);
    let widest = ValueType::Decimal(decimal(38, 0));
    assert_eq!(cbor_max_len(&widest, &env).unwrap(), 21);
    // Past 64 bits the mantissa is a bignum (docs/adr/0162, D8).
    assert_eq!(decimal(20, 0).cbor_max_len(), 14);
    assert_eq!(decimal(9, 2).zero_text(), "0.00");
    assert_eq!(decimal(5, 0).zero_text(), "0");
}

#[test]
fn a_decimal_crosses_the_forge_ast_by_its_constructor() {
    assert_eq!(
        serde_json::to_value(ValueType::Decimal(decimal(9, 2))).unwrap(),
        serde_json::json!({"decimal": {"precision": 9, "scale": 2}})
    );
}

#[test]
fn a_decimal_takes_a_quantity_and_no_conversion_factor() {
    for attr in ["sce:scale=\"2\"", "sce:offset=\"1\""] {
        let refusal = parsed(&schema_with(
            "decimal(9, 2)",
            &format!("sce:quantity=\"eur\" {attr}"),
        ))
        .expect_err(attr);
        assert_eq!(
            code_of(&refusal),
            "validation/attribute-rule-violated",
            "{attr}"
        );
        assert!(
            refusal.error.to_string().contains("docs/adr/0162, D1"),
            "{attr}: {}",
            refusal.error
        );
    }
    let Ok(ForgeDocument::EventSchema(schema)) =
        parsed(&schema_with("decimal(9, 2)", "sce:quantity=\"eur\""))
    else {
        panic!("a decimal field of a quantity is read")
    };
    let quantity = schema.fields[0].quantity.expect("the quantity is read");
    assert_eq!(quantity.unit.as_str(), "eur");
    assert!(quantity.is_identity());
}

/// `sce-codegen <args> <file>` over `documents` written to a directory of
/// their own, and whether it succeeded, with what it said.
fn run(args: &[&str], documents: &[(&str, &str)], file: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let out_dir = tempdir().expect("tempdir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(dir.path().join(file));
    if matches!(args.first(), Some(&"generate" | &"lower")) {
        command.arg("-o").arg(out_dir.path());
    }
    let out = command.output().expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

#[test]
fn every_lane_but_rust_refuses_a_decimal_by_name() {
    assert_eq!(DECIMAL_BACKENDS, [Language::Rust].as_slice());
    let schema = schema_with("decimal(9, 2)", "");
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, out) = run(
            &["generate", "-l", name],
            &[("payment.scxml", &schema)],
            "payment.scxml",
        );
        assert!(!ok, "{name} generated a decimal:\n{out}");
        assert!(
            out.contains("generate/unsupported-feature"),
            "{name}: {out}"
        );
        assert!(
            out.contains("the field 'amount'") && out.contains("decimal(9, 2)"),
            "{name}: {out}"
        );
        if DECIMAL_BACKENDS.contains(lang) {
            // Rust serves a decimal place by place, and lowers none yet.
            assert!(
                out.contains("docs/adr/0162, Order of work"),
                "{name}: {out}"
            );
        } else {
            assert!(
                out.contains(&format!("the {name} backend does not serve one"))
                    && out.contains("the lanes that serve one are rust")
                    && out.contains("docs/adr/0162, D12"),
                "{name}: {out}"
            );
        }
    }
}

/// A `datamodel="sce-static"` machine `ledger` that declares `variables` and
/// runs `block` where the event `counted` is taken.
fn ledger(variables: &str, block: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="ledger">
  <datamodel>
    {variables}
  </datamodel>
  <state id="idle">
    <transition event="counted" type="internal">
      {block}
    </transition>
  </state>
</scxml>
"#
    )
}

#[test]
fn a_statechart_holds_a_decimal_on_rust_alone() {
    let variables = r#"<data id="amount" sce:type="decimal(9, 2)" expr="0"/>
    <data id="wide" sce:type="decimal(38, 4)" expr="0"/>
    <data id="share" sce:type="optional&lt;decimal(12, 0)&gt;" expr="null"/>"#;
    let document = ledger(
        variables,
        r#"<assign location="amount" expr="amount + 0.25"/>
      <assign location="share" expr="7"/>"#,
    );
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let dir = tempdir().expect("tempdir");
        let file = dir.path().join("ledger.scxml");
        std::fs::write(&file, &document).expect("write the document");
        let out_dir = tempdir().expect("tempdir");
        let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .arg("--workspace-root")
            .arg(repo_root())
            .args(["--error-format=json", "generate", "-l", name])
            .arg(&file)
            .arg("-o")
            .arg(out_dir.path())
            .output()
            .expect("invoke sce-codegen");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        if !DECIMAL_BACKENDS.contains(lang) {
            assert!(!out.status.success(), "{name} generated a decimal");
            assert!(
                said.contains("generate/unsupported-feature")
                    && said.contains("amount")
                    && said.contains("decimal(9, 2)")
                    && said.contains("the lanes that serve one are rust"),
                "{name}: {said}"
            );
            continue;
        }
        assert!(out.status.success(), "{name}: {said}");
        let machine: String = std::fs::read_to_string(out_dir.path().join("ledger_sm.rs"))
            .expect("the machine's unit")
            .split_whitespace()
            .collect();
        for held in [
            "Decimal32<9,2>",
            "Decimal128<38,4>",
            "Option<",
            "Decimal64<12,0>",
        ] {
            assert!(machine.contains(held), "{held}: {machine}");
        }
    }
}

/// The machine `backends/rust/scenarios/src/decimal.rs` drives generates for
/// Rust: a rounding by a named mode, a division whose divisor an event hands
/// it, a comparison in a condition, and the saved text of each variable.
#[test]
fn the_till_of_the_scenarios_is_generated_for_rust() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/decimal_machine/decimal_till.scxml");
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "--with-imports", "-l", "rust"])
        .arg(&fixture)
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let machine = std::fs::read_to_string(out_dir.path().join("decimal_till_sm.rs"))
        .expect("the machine's unit");
    for called in ["rounding_product", "rounding_quotient"] {
        assert!(machine.contains(called), "{called}: {machine}");
    }
}

/// A decimal in a `<param>` crosses as its canonical text, whose writer lands
/// with the payload's (docs/adr/0162, "Order of work", step 5): until then it
/// is refused by name, present or optional.
#[test]
fn a_decimal_a_machine_sends_is_refused_by_name() {
    for ty in ["decimal(9, 2)", "optional&lt;decimal(9, 2)&gt;"] {
        let document = ledger(
            &format!(r#"<data id="amount" sce:type="{ty}" expr="0"/>"#),
            r##"<send event="told" target="#_internal"><param name="amount" expr="amount"/></send>"##,
        );
        let (ok, out) = run(
            &["generate", "-l", "rust"],
            &[("ledger.scxml", &document)],
            "ledger.scxml",
        );
        assert!(!ok, "a decimal is sent:\n{out}");
        assert!(
            out.contains("decimal(9, 2)") && out.contains("docs/adr/0162, Order of work"),
            "{ty}: {out}"
        );
    }
}

/// An algorithm of the document `name` that takes a decimal and an optional one,
/// each named by its parameter, and answers `answer` by `body`.
fn of_an_amount(name: &str, params: &str, answer: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="enum" src="sce:std/decimal/rounding.scxml" as="Rounding"/>
  <sce:signature>
    {params}
    <sce:return type="{answer}" may-fail="true"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// A decimal is one type on both sides of a call, handed over and taken back
/// as it is, present or not, beside a value of an enum, which crosses by its
/// name, and alone (docs/adr/0162). On a lane that holds no decimal the call is
/// refused by the decimal its algorithm declares, in its signature or a local.
#[test]
fn a_statechart_calls_an_algorithm_of_a_decimal_on_rust_alone() {
    let due = of_an_amount(
        "due",
        r#"<sce:param name="amount" type="decimal(9, 2)"/>
    <sce:param name="share" type="optional&lt;decimal(9, 2)&gt;"/>
    <sce:param name="mode" type="enum:Rounding"/>"#,
        "decimal(9, 2)",
        r#"<sce:return expr="roundingMul(share ?? amount, 1.025, 2, mode)"/>"#,
    );
    let left = of_an_amount(
        "left",
        r#"<sce:param name="amount" type="decimal(9, 2)"/>
    <sce:param name="share" type="optional&lt;decimal(9, 2)&gt;"/>"#,
        "optional&lt;decimal(9, 2)&gt;",
        r#"<sce:if cond="share === null">
      <sce:return expr="null"/>
    </sce:if>
    <sce:return expr="amount - (share ?? 0)"/>"#,
    );
    let tenths = of_an_amount(
        "tenths",
        r#"<sce:param name="count" type="uint16"/>"#,
        "bool",
        r#"<sce:var name="held" type="decimal(9, 1)" init="count"/>
    <sce:return expr="held &gt; 1"/>"#,
    );
    let held = r#"<data id="amount" sce:type="decimal(9, 2)" expr="0"/>
    <data id="share" sce:type="optional&lt;decimal(9, 2)&gt;" expr="null"/>"#;
    let calling = |alias: &str, src: &str, variables: &str, assigned: &str| {
        ledger(variables, assigned).replace(
            "  <datamodel>",
            &format!(
                "  <sce:import kind=\"algorithm\" src=\"{src}\" as=\"{alias}\"/>\n  \
                 <sce:import kind=\"enum\" src=\"sce:std/decimal/rounding.scxml\" as=\"Rounding\"/>\n  \
                 <datamodel>"
            ),
        )
    };
    // A machine of its own calls each, and the last holds no decimal itself.
    let cases = [
        (
            calling(
                "Due",
                "due.scxml",
                held,
                r#"<assign location="amount" expr="Due(amount, share, Rounding.ties_to_even)"/>"#,
            ),
            ("due.scxml", due),
            None,
        ),
        (
            calling(
                "Left",
                "left.scxml",
                held,
                r#"<assign location="share" expr="Left(amount, null)"/>"#,
            ),
            ("left.scxml", left),
            None,
        ),
        (
            calling(
                "Tenths",
                "tenths.scxml",
                r#"<data id="past" sce:type="bool" expr="false"/>"#,
                r#"<assign location="past" expr="Tenths(12)"/>"#,
            ),
            ("tenths.scxml", tenths),
            Some("'held'"),
        ),
    ];
    for (machine, (name, algorithm), refused) in &cases {
        let documents = [
            ("ledger.scxml", machine.as_str()),
            (*name, algorithm.as_str()),
        ];
        for lang in Language::ALL {
            let lane = lang.canonical_name();
            let mut args = vec!["generate", "-l", lane];
            // An import of a Go unit is written under the module it lives in.
            if *lang == Language::Go {
                args.extend(["--go-module-prefix", "example.test/generated"]);
            }
            let (ok, out) = run(&args, &documents, "ledger.scxml");
            assert_eq!(ok, DECIMAL_BACKENDS.contains(lang), "{lane}, {name}: {out}");
            if !ok {
                assert!(
                    out.contains("generate/unsupported-feature")
                        && out.contains("the lanes that serve one are rust")
                        && out.contains(refused.unwrap_or("decimal(9, 2)")),
                    "{lane}, {name}: {out}"
                );
            }
        }
        let (ok, out) = run(&["lower"], &documents, "ledger.scxml");
        assert!(!ok, "the Interpreter calls {name}:\n{out}");
        assert!(
            out.contains("docs/adr/0162") && out.contains(refused.unwrap_or("decimal(9, 2)")),
            "{name}: {out}"
        );
    }
}

#[test]
fn the_interpreter_refuses_a_decimal_by_name() {
    let statechart = ledger(
        r#"<data id="amount" sce:type="decimal(9, 2)" expr="0"/>"#,
        r#"<log expr="'counted'"/>"#,
    );
    let (ok, out) = run(&["lower"], &[("ledger.scxml", &statechart)], "ledger.scxml");
    assert!(!ok, "the Interpreter took a decimal:\n{out}");
    assert!(
        out.contains("decimal(9, 2)") && out.contains("docs/adr/0162"),
        "{out}"
    );
}

#[test]
fn the_ttcn3_export_refuses_a_decimal_by_name() {
    let dir = tempdir().expect("a scratch directory");
    write_event_schema(
        dir.path(),
        "payment",
        "probe.payment",
        "",
        "    <data id=\"amount\" sce:type=\"decimal(9, 2)\" sce:direction=\"in\"/>\n",
    );
    let suite = write_suite(dir.path(), "payment", false);
    let record = match export_suite(&suite, &[]) {
        Ok(export) => panic!("a decimal is exported:\n{}", export.types_module),
        Err(ExportError::NotASuite(what)) => panic!("{what}"),
        Err(ExportError::Refused(refused)) => {
            let records = refused.to_diagnostics();
            serde_json::to_value(records[0].written_by(sce_build::GENERATOR_SOURCE_DIGEST))
                .expect("a record is JSON")
        }
    };
    assert_eq!(record["code"], "generate/unsupported-feature", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("decimal(9, 2)")),
        "{record}"
    );
}
