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
//! * A variable of a statechart and a field of an event schema are places Rust
//!   serves: each is held in the type its parameters name, and an absent one
//!   beside it.
//! * What a machine sends in a decimal field is held to the field's type where
//!   the document is read: no text, no value of a type that would be rounded or
//!   that has more integer digits.
//! * `sce:scale` and `sce:offset` on a decimal are refused, and
//!   `sce:quantity` is read.
//! * `sce:default` and `sce:initial` of a decimal field are the canonical text
//!   of a value of its type, and every other text is refused.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::profile_suite::{write_event_schema, write_suite};
use sce_build::forge::cbor_codec::max_encoded_bytes;
use sce_build::forge::codegen_matrix::DECIMAL_BACKENDS;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::import_source::type_scope;
use sce_build::forge::model::{ForgeDocument, Measured};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::retention::check;
use sce_build::forge::schema_revision::composed_defaults_wire;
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
    parse_forge_with_imports(document, DocumentLabel::symmetric("probe"))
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

/// A default is the canonical text of a value of its type (docs/adr/0162, D6),
/// of a field that may be absent as of one that may not, and is what a delivery
/// that lacks the field is read with, as the JSON string a delivery would carry.
#[test]
fn a_default_of_a_decimal_is_its_canonical_text() {
    let grown = |ty: &str, extra: &str| {
        parsed(
            &schema_with(ty, extra).replace("sce:event-name", "sce:revision=\"2\" sce:event-name"),
        )
    };
    let read_with = |ty: &str, extra: &str| {
        let Ok(ForgeDocument::EventSchema(schema)) = grown(ty, extra) else {
            panic!("`{ty}` {extra} is read")
        };
        composed_defaults_wire(&schema)
    };
    for (ty, text) in [
        ("decimal(9, 2)", "2.50"),
        ("decimal(9, 2)", "-9999999.99"),
        ("decimal(3, 3)", "0.000"),
        ("decimal(38, 0)", "99999999999999999999999999999999999999"),
        ("optional&lt;decimal(9, 2)>", "-0.05"),
    ] {
        assert_eq!(
            read_with(ty, &format!("sce:since=\"2\" sce:default=\"{text}\"")).as_deref(),
            Some(format!("{{\"amount\":\"{text}\"}}").as_str()),
            "{ty}"
        );
    }
    assert_eq!(
        read_with("optional&lt;decimal(9, 2)>", "sce:since=\"2\"").as_deref(),
        Some("{\"amount\":null}")
    );

    for ty in ["decimal(9, 2)", "optional&lt;decimal(9, 2)>"] {
        for text in [
            "2.5",
            "2.500",
            "2",
            "+2.50",
            "02.50",
            "-0.00",
            ".50",
            " 2.50",
            "10000000.00",
            "2.5e1",
            "null",
            "",
        ] {
            let refusal =
                grown(ty, &format!("sce:since=\"2\" sce:default=\"{text}\"")).expect_err(text);
            assert_eq!(
                code_of(&refusal),
                "validation/attribute-rule-violated",
                "{ty} `{text}`"
            );
            let said = refusal.error.to_string();
            assert!(
                said.contains("sce:default")
                    && said.contains("from `-9999999.99` to `9999999.99`")
                    && said.contains("2 digits after the point"),
                "{ty} `{text}`: {said}"
            );
        }
    }
    let refusal = grown("decimal(9, 2)", "sce:since=\"2\"").expect_err("it declares none");
    assert_eq!(code_of(&refusal), "validation/missing-attribute");
}

/// The value a store holds before anything was written to it is a decimal's
/// canonical text too, the one spelling the reader of the type takes.
#[test]
fn a_retained_decimal_begins_at_its_canonical_text() {
    let read = |ty: &str, extra: &str| {
        let parsed =
            parse_forge_with_imports(&schema_with(ty, extra), DocumentLabel::symmetric("probe"))?
                .expect("a forge document");
        check(&parsed, Path::new("."), "probe").map(|()| parsed.document)
    };
    for ty in ["decimal(9, 2)", "optional&lt;decimal(9, 2)>"] {
        let Ok(ForgeDocument::EventSchema(schema)) =
            read(ty, "sce:retain=\"nvm\" sce:initial=\"-2.50\"")
        else {
            panic!("a retained `{ty}` is read")
        };
        assert_eq!(schema.fields[0].retain.as_deref(), Some("nvm"));
        assert_eq!(schema.fields[0].initial.as_deref(), Some("-2.50"));
        for (extra, says) in [
            (
                "sce:retain=\"nvm\" sce:initial=\"2.5\"",
                "2 digits after the point",
            ),
            (
                "sce:retain=\"nvm\" sce:initial=\"10000000.00\"",
                "9999999.99",
            ),
            ("sce:retain=\"nvm\"", "sce:initial"),
            ("sce:initial=\"2.50\"", "sce:retain"),
        ] {
            let refusal = read(ty, extra).expect_err(extra);
            assert_eq!(
                code_of(&refusal),
                "validation/attribute-rule-violated",
                "{ty} {extra}"
            );
            let said = refusal.error.to_string();
            assert!(said.contains(says), "{ty} {extra}: {said}");
        }
    }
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
        for (document, place) in [
            (schema.as_str(), "the field 'amount'"),
            (LEDGER_CODEC, "the entry 'amount'"),
        ] {
            let (ok, out) = run(
                &["generate", "-l", name],
                &[("payment.scxml", document)],
                "payment.scxml",
            );
            if DECIMAL_BACKENDS.contains(lang) {
                assert!(ok, "{name} serves {place}: {out}");
                continue;
            }
            assert!(!ok, "{name} generated a decimal:\n{out}");
            assert!(
                out.contains("generate/unsupported-feature"),
                "{name}: {out}"
            );
            assert!(
                out.contains(place) && out.contains("decimal(9, 2)"),
                "{name}: {out}"
            );
            assert!(
                out.contains(&format!("the {name} backend does not serve one"))
                    && out.contains("the lanes that serve one are rust")
                    && out.contains("docs/adr/0162, D12"),
                "{name}: {out}"
            );
        }
    }
}

/// A codec holds a decimal through a list of a record of another document: the
/// lanes that serve none refuse the codec by name, and not only the record's
/// own unit, though each of them prints a list of records.
#[test]
fn a_codec_that_reaches_a_decimal_through_a_record_is_refused_by_name() {
    let row = schema_with("decimal(9, 2)", "");
    let codec = LEDGER_CODEC
        .replace(
            "  <datamodel>",
            "  <sce:import kind=\"event-schema\" src=\"row.scxml\" as=\"Row\"/>\n  <datamodel>",
        )
        .replace("decimal(9, 2)", "list&lt;record:Row&gt;[2]");
    for lang in Language::ALL {
        let name = lang.canonical_name();
        // Go names the packages of what a document imports by a module path.
        let (ok, out) = run(
            &[
                "generate",
                "-l",
                name,
                "--go-module-prefix",
                "example.com/generated",
            ],
            &[
                ("payment.scxml", codec.as_str()),
                ("row.scxml", row.as_str()),
            ],
            "payment.scxml",
        );
        if DECIMAL_BACKENDS.contains(lang) {
            assert!(ok, "{name} serves a record of a decimal in a codec: {out}");
            continue;
        }
        assert!(!ok, "{name} generated a codec of a decimal:\n{out}");
        assert!(
            out.contains("generate/unsupported-feature")
                && out.contains("the entry 'amount': `decimal(9, 2)`")
                && out.contains(&format!("the {name} backend does not serve one"))
                && out.contains("docs/adr/0162, D12"),
            "{name}: {out}"
        );
    }
}

/// `C` of a codec of decimals (docs/adr/0162, D8) is the length of its largest
/// value, which the corpus writes: every type of its vectors, a scale of 25, a
/// list, a record and a union.
#[test]
fn the_size_of_a_codec_of_decimals_is_the_length_of_its_largest_value() {
    let conformance = repo_root().join("tests/forge/conformance");
    let documents = conformance.join("codec_cbor_decimal");
    let text = std::fs::read_to_string(documents.join("codec_cbor_decimal.scxml"))
        .expect("read the codec");
    let parsed = parse_forge_with_imports(&text, DocumentLabel::symmetric("codec_cbor_decimal"))
        .unwrap_or_else(|e| panic!("the codec is read: {e:?}"))
        .expect("a forge document");
    let ForgeDocument::Codec(codec) = &parsed.document else {
        panic!("a codec");
    };
    let reference: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(conformance.join("numerical_reference.json"))
            .expect("read the reference"),
    )
    .expect("the reference is JSON");
    let largest = reference["codecs"]["codec_cbor_decimal"]["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(|case| case["encoded"].as_array().expect("bytes").len() as u64)
        .max();
    let scope = type_scope(&parsed.imports, &documents);
    assert_eq!(
        max_encoded_bytes(codec, Measured::Bound, &scope).ok(),
        largest
    );
}

/// A CBOR codec whose one entry holds a decimal.
const LEDGER_CODEC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="payment" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="amount" sce:type="decimal(9, 2)" sce:key="0" sce:direction="out"/>
  </datamodel>
</scxml>
"#;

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

/// The machines `backends/rust/scenarios` drives generate for Rust: the till,
/// with a rounding by a named mode, a division whose divisor an event hands
/// it, a comparison in a condition and the saved text of each variable; and the
/// order, which reads decimals from its payloads and a lifted text and writes
/// them in what it sends and ends with; the quote, whose host hands a record of
/// them in; and the split, which hands them to its child.
#[test]
fn the_machines_of_the_scenarios_are_generated_for_rust() {
    for (machine, called) in [
        (
            "decimal_till",
            ["rounding_product", "rounding_quotient"].as_slice(),
        ),
        ("decimal_order", [".decimal::<", ".to_string())"].as_slice()),
        (
            "decimal_quote",
            ["pub struct DecimalQuoteQuoteResult", "pub amount: "].as_slice(),
        ),
        ("decimal_split", ["seed.whole = ", "seed.tip = "].as_slice()),
    ] {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/decimal_machine")
            .join(format!("{machine}.scxml"));
        let out_dir = tempdir().expect("tempdir");
        let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .arg("--workspace-root")
            .arg(repo_root())
            .args(["generate", "--with-imports", "-l", "rust"])
            .args(["--host-invoker", "x-sce-host"])
            .arg(&fixture)
            .arg("-o")
            .arg(out_dir.path())
            .output()
            .expect("invoke sce-codegen");
        assert!(
            out.status.success(),
            "{machine}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let unit = std::fs::read_to_string(out_dir.path().join(format!("{machine}_sm.rs")))
            .expect("the machine's unit");
        for called in called {
            assert!(unit.contains(called), "{called}: {unit}");
        }
    }
}

/// A place whose lowering holds no decimal yet refuses it on the lane that
/// serves one too, and by its type: a list, a map and a set of a variable, and
/// the record of an algorithm's parameter (docs/adr/0162, "Decided while
/// building step 5", item 6).
#[test]
fn a_place_that_holds_no_decimal_yet_refuses_it_by_name() {
    let nothing = r#"<assign location="count" expr="count"/>"#;
    let count = r#"<data id="count" sce:type="uint32" expr="0"/>"#;
    let holding = |variable: &str| ledger(&format!("{count}\n    {variable}"), nothing);
    let row = schema_with("decimal(9, 2)", "");
    let mut unnamed = Vec::new();
    let taking = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="taking" version="1.0">
  <sce:import kind="event-schema" src="row.scxml" as="Row"/>
  <sce:signature>
    <sce:param name="row" type="record:Row"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#;
    for (place, document) in [
        (
            "a list",
            holding(r#"<data id="kept" sce:type="list&lt;decimal(9, 2)&gt;[2]"/>"#),
        ),
        (
            "a map's value",
            holding(r#"<data id="kept" sce:type="map&lt;uint32, decimal(9, 2)&gt;[2]"/>"#),
        ),
        (
            "a map's key",
            holding(r#"<data id="kept" sce:type="map&lt;decimal(9, 2), uint32&gt;[2]"/>"#),
        ),
        (
            "a set",
            holding(r#"<data id="kept" sce:type="set&lt;decimal(9, 2)&gt;[2]"/>"#),
        ),
        ("an algorithm's record", taking.to_string()),
    ] {
        let documents = [
            ("one.scxml", document.as_str()),
            ("row.scxml", row.as_str()),
        ];
        let (ok, out) = run(&["generate", "-l", "rust"], &documents, "one.scxml");
        if ok || !(out.contains("`decimal(9, 2)`") && out.contains("docs/adr/")) {
            unnamed.push(format!("{place}, generated {ok}: {out}"));
        }
    }
    assert!(unnamed.is_empty(), "{}", unnamed.join("\n"));
}

/// A machine of the data model `datamodel` that hands `<invoke id="pay">` to its
/// host with `attributes`, beside the import of the schema `Payment`.
fn hosted(datamodel: &str, attributes: &str, params: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="paying" datamodel="{datamodel}" name="payer">
  <sce:import kind="event-schema" src="payment.scxml" as="Payment"/>
  <state id="paying">
    <invoke type="x-sce-host" id="pay" {attributes}>{params}</invoke>
    <transition event="done.invoke.pay" target="paid"/>
  </state>
  <state id="paid"/>
</scxml>
"##
    )
}

/// The record a host completes an invocation with holds a decimal on Rust, in
/// the machine's own type for it, written as its canonical text (docs/adr/0162,
/// D9); every other lane, and the Interpreter, refuses the machine at the
/// attribute, naming the invocation, the field and the lane that serves one.
#[test]
fn a_host_completes_an_invocation_with_a_decimal_on_rust_alone() {
    let machine = hosted("sce-static", r#"sce:result="Payment""#, "");
    for ty in ["decimal(9, 2)", "optional&lt;decimal(9, 2)&gt;"] {
        let schema = schema_with(ty, "");
        let documents = [
            ("payer.scxml", machine.as_str()),
            ("payment.scxml", schema.as_str()),
        ];
        for lang in Language::ALL {
            let name = lang.canonical_name();
            let (ok, out) = run(
                &["generate", "-l", name, "--host-invoker", "x-sce-host"],
                &documents,
                "payer.scxml",
            );
            if DECIMAL_BACKENDS.contains(lang) {
                assert!(ok, "{name}, {ty}: {out}");
                continue;
            }
            assert!(!ok, "{name} generated a decimal result:\n{out}");
            assert!(
                out.contains("generate/unsupported-feature")
                    && out.contains(r#"<invoke id=\"pay\"> names the result record 'Payment'"#)
                    && out.contains("the lanes that serve one are rust"),
                "{name}, {ty}: {out}"
            );
        }
        let (ok, out) = run(&["lower"], &documents, "payer.scxml");
        assert!(!ok, "the Interpreter took a decimal result:\n{out}");
        assert!(out.contains("decimal(9, 2)"), "{out}");
    }
}

/// What a typed invocation holds no decimal in: a request, which its host reads
/// from the text of each `<param>`; a result under a data model with no value of
/// one; and a list of them, which no host-run record holds.
#[test]
fn a_host_run_record_refuses_every_other_decimal() {
    let amount = schema_with("decimal(9, 2)", "");
    let list = schema_with("list&lt;decimal(9, 2)&gt;[3]", "");
    let param = r#"<param name="amount" expr="1"/>"#;
    let result = r#"sce:result="Payment""#;
    for (machine, schema, code, says) in [
        (
            hosted("sce-static", r#"sce:request="Payment""#, param),
            &amount,
            "validation/typed-invoke-schema",
            "a host-run request holds none",
        ),
        (
            hosted("ecmascript", result, ""),
            &amount,
            "validation/typed-invoke-schema",
            "write the machine under sce-static",
        ),
        (
            hosted("sce-static", result, ""),
            &list,
            "generate/unsupported-feature",
            "a host-run invocation's result",
        ),
    ] {
        let (ok, out) = run(
            &["generate", "-l", "rust", "--host-invoker", "x-sce-host"],
            &[("payer.scxml", &machine), ("payment.scxml", schema)],
            "payer.scxml",
        );
        assert!(!ok, "generated:\n{machine}");
        assert!(out.contains(code) && out.contains(says), "{says}: {out}");
    }
}

/// A machine that signs the record `Payment` by name and verifies one: the
/// record it holds, and the one the verification hands it.
const NOTARY: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" datamodel="sce-static" name="notary">
  <sce:import kind="event-schema" src="sce:std/host/cose_sign1_request.scxml" as="Sign1Request"/>
  <sce:import kind="event-schema" src="sce:std/host/cose_sign1_result.scxml" as="Sign1Result"/>
  <sce:import kind="event-schema" src="sce:std/host/cose_verify1_request.scxml" as="Verify1Request"/>
  <sce:import kind="event-schema" src="sce:std/host/cose_verify1_result.scxml" as="Verify1Result"/>
  <sce:import kind="event-schema" src="payment.scxml" as="Payment"/>
  <datamodel>
    <data id="payment" sce:type="record:Payment"/>
    <data id="signed" sce:type="bytes[cose_signed=4352]" expr="''"/>
    <data id="read" sce:type="optional&lt;record:Payment&gt;" expr="null"/>
  </datamodel>
  <state id="waiting">
    <transition event="payment.made" target="signing">
      <assign location="payment.amount" expr="_event.data.amount"/>
    </transition>
  </state>
  <state id="signing">
    <invoke type="sce-host-cose-sign1" id="sign" sce:request="Sign1Request" sce:result="Sign1Result" sce:payload="Payment">
      <param name="key_id" expr="'till'"/>
      <param name="payload" expr="payment"/>
      <param name="external_aad" expr="''"/>
    </invoke>
    <transition event="done.invoke.sign" target="verifying">
      <assign location="signed" expr="_event.data.cose"/>
    </transition>
  </state>
  <state id="verifying">
    <invoke type="sce-host-cose-verify1" id="verify" sce:request="Verify1Request" sce:result="Verify1Result" sce:payload="Payment">
      <param name="trust_set" expr="'tills'"/>
      <param name="cose" expr="signed"/>
      <param name="external_aad" expr="''"/>
    </invoke>
    <transition event="done.invoke.verify">
      <assign location="read" expr="_event.data.payload"/>
    </transition>
  </state>
</scxml>
"##;

/// A record that holds a decimal is signed and verified by name on Rust, whose
/// record codec is handed the decimal's description; C++ reads records by name
/// and serves no decimal, and refuses the machine naming the invocation, the
/// type and the lanes that serve one (docs/adr/0162, D10 and D12).
#[test]
fn a_record_signed_by_name_holds_a_decimal_on_rust_alone() {
    // A variable of the record starts with its amount absent.
    let optional = schema_with("optional&lt;decimal(9, 2)&gt;", "");
    let payment = schema_with("decimal(9, 2)", "");
    // Without the signing, so that the machine holds no variable of the record.
    let verifier = NOTARY
        .replace("initial=\"waiting\"", "initial=\"verifying\"")
        .replace(
            "<data id=\"read\" sce:type=\"optional&lt;record:Payment&gt;\" expr=\"null\"/>",
            "",
        )
        .replace(
            "<assign location=\"read\" expr=\"_event.data.payload\"/>",
            "",
        );
    let waiting = verifier
        .find("  <state id=\"waiting\">")
        .expect("the state");
    let verifying = verifier
        .find("  <state id=\"verifying\">")
        .expect("the state");
    let verifier = format!("{}{}", &verifier[..waiting], &verifier[verifying..])
        .replace("<data id=\"payment\" sce:type=\"record:Payment\"/>", "");
    for (machine, payment, invoke) in [
        (NOTARY, &optional, "sign"),
        (verifier.as_str(), &payment, "verify"),
    ] {
        let documents = [
            ("notary.scxml", machine),
            ("payment.scxml", payment.as_str()),
        ];
        let (ok, out) = run(&["generate", "-l", "rust"], &documents, "notary.scxml");
        assert!(ok, "rust serves {invoke}: {out}");
        let (ok, out) = run(&["generate", "-l", "cpp"], &documents, "notary.scxml");
        assert!(!ok, "cpp generated {invoke}:\n{out}");
        assert!(
            out.contains("generate/unsupported-feature")
                && out.contains(&format!(
                    r#"<invoke id=\"{invoke}\" sce:payload=\"Payment\">: `decimal(9, 2)`"#
                ))
                && out.contains("the cpp backend does not serve one")
                && out.contains("docs/adr/0162, D12"),
            "{invoke}: {out}"
        );
    }
}

/// The Rust of a machine that sends `expr` as the field `amount` of the event
/// `payment.made`, whose schema types it `field`, beside variables of three
/// decimals, none of them `decimal(9, 2)`, of an integer and of a real; or what
/// refused it.
fn sent(field: &str, expr: &str) -> Result<String, String> {
    let machine = ledger(
        r#"<data id="small" sce:type="decimal(5, 2)" expr="0"/>
    <data id="fine" sce:type="decimal(9, 3)" expr="0"/>
    <data id="share" sce:type="optional&lt;decimal(8, 2)&gt;" expr="null"/>
    <data id="count" sce:type="uint8" expr="0"/>
    <data id="near" sce:type="float64" expr="0"/>"#,
        &format!(
            r##"<send event="payment.made" target="#_internal"><param name="amount" expr="{expr}"/></send>"##
        ),
    )
    .replace(
        "  <datamodel>",
        "  <sce:import kind=\"event-schema\" src=\"payment.scxml\" as=\"Payment\"/>\n  <datamodel>",
    );
    let schema = schema_with(field, "");
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("ledger.scxml"), machine).expect("write a document");
    std::fs::write(dir.path().join("payment.scxml"), schema).expect("write a document");
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["--error-format=json", "generate", "-l", "rust"])
        .arg(dir.path().join("ledger.scxml"))
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(std::fs::read_to_string(out_dir.path().join("ledger_sm.rs")).expect("the machine's unit"))
}

/// What a machine sends in a field of a decimal is brought to the field's type
/// and written as a text (docs/adr/0162, D9): a decimal of fewer digits, an
/// integer, a literal read from its text and an optional value in an optional
/// field.
#[test]
fn a_decimal_a_machine_sends_is_written_in_the_type_of_its_field() {
    let optional = "optional&lt;decimal(9, 2)&gt;";
    for (field, expr) in [
        ("decimal(9, 2)", "small"),
        ("decimal(9, 2)", "count"),
        ("decimal(9, 2)", "2.5"),
        ("decimal(9, 2)", "share ?? 0"),
        (optional, "share"),
        (optional, "small"),
        (optional, "2.5"),
    ] {
        let machine =
            sent(field, expr).unwrap_or_else(|said| panic!("`{expr}` in `{field}`: {said}"));
        let machine: String = machine.split_whitespace().collect();
        assert!(
            machine.contains("Decimal32<9,2>") && machine.contains(").to_string())"),
            "`{expr}` in `{field}`: {machine}"
        );
    }
}

/// What the field of a decimal cannot hold is refused where the document is
/// read: a text, a real, a value of more fraction digits, one of more integer
/// digits, and one that may be absent where the field may not be.
#[test]
fn a_value_the_field_of_a_decimal_cannot_hold_is_refused() {
    for (field, expr, says) in [
        ("decimal(9, 2)", "'2.50'", "decimal(9, 2)"),
        (
            "decimal(9, 2)",
            "near",
            "a real where decimal(9, 2) is declared would be rounded",
        ),
        ("decimal(9, 2)", "2.505", "2.505"),
        ("decimal(9, 2)", "fine", "decimal(9, 3)"),
        ("decimal(4, 2)", "small", "more digits before the point"),
        ("decimal(4, 2)", "count", "more digits before the point"),
        ("decimal(9, 2)", "share", "optional"),
    ] {
        match sent(field, expr) {
            Ok(machine) => panic!("`{expr}` is sent in `{field}`:\n{machine}"),
            Err(said) => assert!(said.contains(says), "`{expr}` in `{field}`: {said}"),
        }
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
