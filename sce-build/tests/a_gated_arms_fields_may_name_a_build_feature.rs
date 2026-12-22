// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The fields of a gated arm may name a build feature (docs/adr/0201).
//!
//! `feature="<name>"` on every field one `sce:present-if` test holds set names
//! a build feature the arm is compiled under, beside the arm the test's
//! negation holds, which every build keeps. A build without the feature has no
//! such arm, and its decode refuses a frame whose gate selects it.
//!
//! The parser holds a codec to that one shape and refuses every other as
//! `codec/group-feature-shape`, naming the field and the rule it breaks. The
//! Rust codec is the text of the two builds merged under `#[cfg]`, which the
//! generation checks against each build; resolved here for each, the arm's
//! fields are in the build with the feature alone and the refusal in the build
//! without it alone. Every other backend refuses the codec by name.
//!
//! The decode of each Rust build is run by
//! `backends/rust/forge-conformance/tests/forge_feature_gated_group.rs`.

use std::path::PathBuf;

use quote::ToTokens;
use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::lift_validation::Lifted;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const FEATURE: &str = "wide-value";

/// A codec handed the flag `wide`, with `fields` after its tag byte.
fn codec(fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_gated_group">
  <sce:flag-inputs>
    <sce:flag-input name="wide" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
{fields}
  </datamodel>
</scxml>"#
    )
}

/// The narrow arm every build keeps.
const NARROW: &str = r#"    <sce:field id="short_value" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="!wide"/>"#;

/// The wide arm, both of its fields under the feature.
const WIDE: &str = r#"    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide" feature="wide-value"/>
    <sce:field id="long_extra" sce:type="uint16" sce:byte="4" sce:bit-size="16"
               sce:present-if="wide" feature="wide-value"/>"#;

fn gated() -> String {
    codec(&format!("{NARROW}\n{WIDE}"))
}

fn parse(text: &str) -> Result<ForgeDocument, Located<ForgeError>> {
    parse_forge_with_imports(text, DocumentLabel::symmetric("codec_gated_group"))
        .map(|parsed| parsed.expect("a codec document").document)
}

/// The refusal of `text`, held to be `codec/group-feature-shape` of the field
/// `field`; its reason.
fn shape_refusal(text: &str, field: &str) -> String {
    let err = match parse(text) {
        Ok(_) => panic!("the document must be refused:\n{text}"),
        Err(e) => e,
    };
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "codec/group-feature-shape",
        "got {:?}",
        err.error
    );
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecGroupFeatureShape {
                field: refused,
                reason,
                ..
            } => {
                assert_eq!(refused, field, "the refusal names the field: {reason}");
                reason
            }
            other => panic!("expected the group feature shape; got {other:?}"),
        },
        other => panic!("expected a validation refusal; got {other:?}"),
    }
}

/// The name reaches every field of the arm, and a field without one
/// serializes as it did before the attribute existed.
#[test]
fn a_feature_reaches_the_fields_of_its_arm_and_no_other() {
    let document = parse(&gated()).expect("a gated arm beside an arm every build keeps parses");
    let ForgeDocument::Codec(m) = &document else {
        panic!("expected a codec");
    };
    let feature_of = |id: &str| {
        m.fields
            .iter()
            .find(|f| f.id == id)
            .unwrap_or_else(|| panic!("the codec declares {id}"))
            .feature
            .clone()
    };
    assert_eq!(feature_of("tag"), None);
    assert_eq!(feature_of("short_value"), None);
    assert_eq!(feature_of("long_value").as_deref(), Some(FEATURE));
    assert_eq!(feature_of("long_extra").as_deref(), Some(FEATURE));
    assert_eq!(m.group_feature(), Some(FEATURE));

    let plain = serde_json::to_value(&m.fields[1]).expect("a field serializes");
    assert!(
        plain.get("feature").is_none(),
        "a field without a feature must not carry the key on the wire: {plain}"
    );
    let named = serde_json::to_value(&m.fields[2]).expect("a field serializes");
    assert_eq!(named["feature"], FEATURE);
}

/// The model of the build without the feature holds none of the arm's fields,
/// and records the arm's gate as an arm it does not hold.
#[test]
fn the_build_without_the_feature_leaves_the_arm_out() {
    let ForgeDocument::Codec(m) = parse(&gated()).expect("parses") else {
        panic!("expected a codec");
    };
    let without = m.without_feature(FEATURE);
    let ids: Vec<&str> = without.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["tag", "short_value"]);
    assert_eq!(without.unbuilt.len(), 1, "one arm left out");
    assert_eq!(without.unbuilt[0].feature, FEATURE);
    assert!(
        without.unbuilt[0]
            .gate
            .as_literal()
            .is_some_and(|test| !test.negate),
        "the arm left out is the one its gate selects where the flag is set"
    );
    let narrow = without.fields[1]
        .present_if
        .as_ref()
        .expect("the narrow arm is gated");
    assert!(
        without.absent_only_unbuilt(narrow),
        "the narrow arm is absent only where the value holds the arm left out"
    );
    assert!(m.unbuilt.is_empty(), "the parsed model leaves out no arm");
}

#[test]
fn a_feature_on_a_field_no_gate_decides_is_refused() {
    let reason = shape_refusal(
        &codec(
            r#"    <sce:field id="short_value" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               feature="wide-value"/>"#,
        ),
        "short_value",
    );
    assert!(reason.contains("not gated"), "{reason}");
}

#[test]
fn a_feature_under_a_negated_gate_is_refused() {
    let reason = shape_refusal(
        &codec(
            r#"    <sce:field id="short_value" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="!wide" feature="wide-value"/>
    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide"/>"#,
        ),
        "short_value",
    );
    assert!(reason.contains("one positive test"), "{reason}");
}

#[test]
fn a_field_of_the_arm_that_names_no_feature_is_refused() {
    let reason = shape_refusal(
        &codec(&format!(
            r#"{NARROW}
    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide" feature="wide-value"/>
    <sce:field id="long_extra" sce:type="uint16" sce:byte="4" sce:bit-size="16"
               sce:present-if="wide"/>"#
        )),
        "long_extra",
    );
    assert!(reason.contains("names none itself"), "{reason}");
}

#[test]
fn a_second_feature_is_refused() {
    let reason = shape_refusal(
        &codec(&format!(
            r#"{NARROW}
    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide" feature="wide-value"/>
    <sce:field id="long_extra" sce:type="uint16" sce:byte="4" sce:bit-size="16"
               sce:present-if="wide" feature="other-value"/>"#
        )),
        "long_extra",
    );
    assert!(reason.contains("'other-value'"), "{reason}");
}

#[test]
fn an_arm_with_no_arm_beside_it_is_refused() {
    let reason = shape_refusal(&codec(WIDE), "long_value");
    assert!(reason.contains("no other"), "{reason}");
}

/// A length every build holds, measuring a field of the arm, would measure
/// nothing in the build without it.
#[test]
fn a_measurer_every_build_holds_of_a_field_of_the_arm_is_refused() {
    let reason = shape_refusal(
        &codec(
            r#"    <sce:field id="extra_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="short_value" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="!wide"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="extra_len" sce:max-size="16"
               sce:present-if="wide" feature="wide-value"/>"#,
        ),
        "extra_len",
    );
    assert!(reason.contains("measures a field of the arm"), "{reason}");
}

/// The variant every build holds may not be chosen by a field of the arm.
#[test]
fn a_variant_chosen_by_a_field_of_the_arm_is_refused() {
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_gated_group">
  <sce:import src="codec_peek_arm_a.scxml" kind="codec" as="codec_peek_arm_a"/>
  <sce:flag-inputs>
    <sce:flag-input name="wide" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
{NARROW}
    <sce:field id="kind" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="wide" feature="wide-value"/>
    <sce:variant tag="kind">
      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:default type="codec_peek_arm_a"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    );
    let reason = shape_refusal(&text, "kind");
    assert!(reason.contains("<sce:variant>"), "{reason}");
}

/// Where the grammar runs, a name outside Cargo's kebab case is refused by it.
#[cfg(feature = "xsd")]
#[test]
fn the_grammar_refuses_a_name_outside_the_feature_grammar() {
    let err = parse(&codec(&format!(
        r#"{NARROW}
    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide" feature="Wide_Value"/>"#
    )))
    .expect_err("a feature name in capitals is refused");
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "xml/schema-validation"
    );
}

/// Where it does not, the parser refuses it in its own words.
#[cfg(not(feature = "xsd"))]
#[test]
fn the_parser_refuses_a_name_outside_the_feature_grammar() {
    let err = parse(&codec(&format!(
        r#"{NARROW}
    <sce:field id="long_value" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="wide" feature="Wide_Value"/>"#
    )))
    .expect_err("a feature name in capitals is refused");
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "validation/attribute-rule-violated"
    );
}

/// Where the grammar does not run, a flags carrier may be gated: a field every
/// build holds may not be gated on a flag of one in the arm.
#[cfg(not(feature = "xsd"))]
#[test]
fn a_field_every_build_holds_gated_on_a_carrier_of_the_arm_is_refused() {
    let reason = shape_refusal(
        &codec(&format!(
            r#"{NARROW}
    <sce:flags id="opts" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="wide" feature="wide-value">
      <sce:flag name="more" bit="0"/>
    </sce:flags>
    <sce:field id="more_value" sce:type="uint8" sce:byte="3" sce:bit-size="8"
               sce:present-if="opts.more"/>"#
        )),
        "more_value",
    );
    assert!(reason.contains("reads 'opts'"), "{reason}");
}

/// The Rust text of the gated codec.
fn rust() -> String {
    let output = sce_build::compile_forge_with_imports(
        &gated(),
        DocumentLabel::symmetric("codec_gated_group"),
        Language::Rust,
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("the gated codec generates for Rust: {e}"));
    output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with(".rs"))
        .map(|(_, code)| code)
        .expect("a Rust source")
}

/// The Rust text resolved for the build with the feature (`on`) or without.
fn build(code: &str, on: bool) -> String {
    Lifted::parse(code, &|name| name == FEATURE)
        .expect("the merged text parses")
        .resolve(&|name| (name == FEATURE).then_some(on))
        .to_token_stream()
        .to_string()
}

/// The arm and what it brings are compiled where the feature is on, and the
/// refusal of a frame that selects it where the feature is off: the two builds
/// differ under `#[cfg]` of the feature, and each resolves to the codec it is.
#[test]
fn the_rust_arm_is_compiled_only_where_its_feature_is_on() {
    let code = rust();
    assert!(
        code.contains(&format!("#[cfg(feature = \"{FEATURE}\")]")),
        "the arm stands under the feature:\n{code}"
    );
    assert!(
        code.contains(&format!("#[cfg(not(feature = \"{FEATURE}\"))]")),
        "what the build without it holds instead stands under its negation:\n{code}"
    );
    let with = build(&code, true);
    let without = build(&code, false);
    for field in ["long_value", "long_extra"] {
        assert!(
            with.contains(field),
            "the build with the feature holds {field}"
        );
        assert!(
            !without.contains(field),
            "the build without the feature names {field} nowhere"
        );
    }
    assert!(
        without.contains("VariantArmNotBuilt"),
        "the build without the feature refuses a frame that selects the arm"
    );
    assert!(
        !with.contains("VariantArmNotBuilt"),
        "the build with the feature refuses no frame for it"
    );
    for held in ["short_value", "NotWide"] {
        assert!(
            with.contains(held) && without.contains(held),
            "both builds hold {held}"
        );
    }
}

/// Every other backend refuses the codec by name.
#[test]
fn every_other_backend_refuses_the_gated_arm_by_name() {
    for language in [
        Language::Kotlin,
        Language::Cpp,
        Language::C11,
        Language::Go,
        Language::Python,
    ] {
        let err = sce_build::compile_forge_with_imports(
            &gated(),
            DocumentLabel::symmetric("codec_gated_group"),
            language,
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")),
            &ForgeCompileOptions::default(),
        )
        .err()
        .unwrap_or_else(|| panic!("{language:?} must refuse the gated arm"));
        let message = err.to_string();
        assert!(
            message.contains(&format!("names the build feature '{FEATURE}'"))
                && message.contains(&format!("has no {language:?} lowering yet")),
            "{language:?} refuses it by name: {message}"
        );
    }
}
