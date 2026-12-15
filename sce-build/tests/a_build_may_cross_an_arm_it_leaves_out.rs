// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A build without an arm's feature may cross the arm (docs/adr/0072,
//! amendment of 2026-12-15).
//!
//! `unbuilt="cross"` on an `<sce:arm>` or the catch-all `<sce:default>` says a
//! build without the element's feature reads past the arm's body by its framing
//! and hands over its tag and bytes; `unbuilt="refuse"`, the default, is the
//! refusal of section 2. The attribute needs a feature on the same element, and
//! a feature on the catch-all or on the `default="true"` arm is admitted only
//! where the build crosses it, since every build holds those as the arm or as
//! its crossing.
//!
//! The grammar declares the attribute's two values, and the parser refuses any
//! other where the grammar does not run (`sce-build-wasm`, `default-features =
//! false`): those two cases are asserted per build, as in
//! `a_variant_arm_may_name_a_build_feature`.

use sce_build::forge::diagnostic::SingleDiagnostic;
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::model::{ForgeDocument, VariantArm};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::{compile_forge_file, DocumentLabel, ForgeCompileOptions};

/// A peek-byte variant over a one-bit tag, with `arms` as its children.
fn peek_variant(arms: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="crossing">
  <sce:import src="codec_peek_arm_a.scxml" kind="codec" as="codec_peek_arm_a"/>
  <sce:import src="codec_peek_arm_b.scxml" kind="codec" as="codec_peek_arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="1"/>
      </sce:peek-byte>
{arms}
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

fn parse(text: &str) -> Result<ForgeDocument, Located<ForgeError>> {
    parse_forge_with_imports(text, DocumentLabel::symmetric("crossing"))
        .map(|parsed| parsed.expect("a codec document").document)
}

fn refusal(text: &str) -> Located<ForgeError> {
    match parse(text) {
        Ok(_) => panic!("the document must be refused:\n{text}"),
        Err(e) => e,
    }
}

/// The arms of the document's variant, the catch-all last.
fn arms_of(document: &ForgeDocument) -> Vec<VariantArm> {
    match document {
        ForgeDocument::Codec(m) => {
            let v = m.variant.as_ref().expect("a variant");
            v.arms.iter().chain(v.default_arm.iter()).cloned().collect()
        }
        _ => panic!("expected a codec"),
    }
}

/// `cross` reaches the arm it is written on, `refuse` and no attribute read as
/// the refusal, and an arm that crosses nothing serializes as it did before the
/// attribute existed.
#[test]
fn cross_reaches_its_arm_and_refuse_is_the_default() {
    let document = parse(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="peek-b" unbuilt="cross"/>"#,
    ))
    .expect("a crossed arm parses");
    let arms = arms_of(&document);
    assert_eq!(
        arms.iter()
            .map(|a| (a.feature.as_deref(), a.crosses))
            .collect::<Vec<_>>(),
        [(None, false), (Some("peek-b"), true)]
    );
    let crossed = serde_json::to_value(&arms[1]).expect("an arm serializes");
    assert_eq!(crossed["crosses"], true);
    let plain = serde_json::to_value(&arms[0]).expect("an arm serializes");
    assert!(
        plain.get("crosses").is_none(),
        "an arm that crosses nothing must not carry the key on the wire: {plain}"
    );

    let refusing = parse(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="peek-b" unbuilt="refuse"/>"#,
    ))
    .expect("an arm that says the refusal parses");
    assert!(!arms_of(&refusing)[1].crosses);
}

/// `unbuilt` says what a build without the element's feature does, so an
/// element with no feature cannot say it, in every build.
#[test]
fn unbuilt_needs_a_feature_on_its_element() {
    let err = refusal(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" unbuilt="cross"/>"#,
    ));
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "validation/attribute-rule-violated"
    );
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed) if matches!(
                **boxed,
                ValidationError::AttributeRuleViolated { ref attr, ref value, .. }
                    if attr == "unbuilt" && value == "cross"
            )
        ),
        "the refusal names the attribute; got {:?}",
        err.error
    );
}

/// A value outside the two.
const SKIPPING: &str = r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="peek-b" unbuilt="skip"/>"#;

/// Where the grammar runs, its enumeration refuses it.
#[cfg(feature = "xsd")]
#[test]
fn the_grammar_refuses_an_unbuilt_outside_its_two_values() {
    let err = refusal(&peek_variant(SKIPPING));
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "xml/schema-validation"
    );
}

/// Where it does not, the parser refuses it in its own words.
#[cfg(not(feature = "xsd"))]
#[test]
fn the_parser_refuses_an_unbuilt_outside_its_two_values() {
    let err = refusal(&peek_variant(SKIPPING));
    assert_eq!(
        err.diagnostic_payload().code.as_str(),
        "validation/invalid-attribute"
    );
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed) if matches!(
                **boxed,
                ValidationError::InvalidAttribute { ref attr, ref value, ref allowed, .. }
                    if attr == "unbuilt" && value == "skip" && allowed == &["refuse", "cross"]
            )
        ),
        "the refusal names the attribute and its two values; got {:?}",
        err.error
    );
}

/// The `default="true"` arm and the catch-all may name a feature where a build
/// without it crosses them: every build holds them, as the arm or as its
/// crossing.
#[test]
fn the_default_arm_and_the_catch_all_may_name_a_feature_they_are_crossed_without() {
    let document = parse(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true" feature="peek-a" unbuilt="cross"/>
      <sce:arm value="0x01" type="codec_peek_arm_b"/>
      <sce:default type="codec_peek_arm_a" feature="peek-a" unbuilt="cross"/>"#,
    ))
    .expect("a crossed default arm and a crossed catch-all parse");
    let arms = arms_of(&document);
    assert_eq!(
        arms.iter()
            .map(|a| (a.is_default, a.feature.as_deref(), a.crosses))
            .collect::<Vec<_>>(),
        [
            (true, Some("peek-a"), true),
            (false, None, false),
            (false, Some("peek-a"), true)
        ]
    );
}

/// The model answers which arms a build without their features crosses, the
/// catch-all among them.
#[test]
fn the_model_names_the_arms_a_build_crosses() {
    let document = parse(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="peek-b" unbuilt="cross"/>"#,
    ))
    .expect("a crossed arm parses");
    let ForgeDocument::Codec(m) = &document else {
        panic!("expected a codec");
    };
    let v = m.variant.as_ref().expect("a variant");
    assert!(v.crosses_any());
    assert_eq!(
        v.crossed_arms().map(|a| a.value).collect::<Vec<_>>(),
        [0x01]
    );
}

/// The deploy overlay may make a crossed arm the default, as the document may:
/// every build holds it, as the arm or as its crossing.
#[test]
fn the_overlay_may_make_a_crossed_arm_the_default() {
    use sce_build::forge::variant_default_overlay::apply_variant_default_overlay;
    use sce_build::mesh::deploy::parse_deploy_str;

    let mut document = parse(&peek_variant(
        r#"      <sce:arm value="0x00" type="codec_peek_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_peek_arm_b" feature="peek-b" unbuilt="cross"/>"#,
    ))
    .expect("the document parses");
    let deploy =
        parse_deploy_str("version: \"1.0\"\ntopology: {}\nvariant_defaults:\n  crossing: 0x1\n")
            .expect("the deploy parses");
    apply_variant_default_overlay(&mut document, &deploy, "crossing")
        .expect("a crossed arm may be the default");
    let arms = arms_of(&document);
    assert_eq!(
        arms.iter().map(|a| a.is_default).collect::<Vec<_>>(),
        [false, true]
    );
}

/// A lane whose printer does not print the crossing refuses a codec that
/// crosses an arm by name, naming the arm and the lane, where it would
/// otherwise leave the arm out and refuse its frames one by one; the Rust
/// printer prints it, and the lanes that read every arm in every build have
/// nothing to cross (docs/adr/0072, amendment of 2026-12-15, section E).
///
/// The C11 printer prints it too, held by `a_c_build_crosses_an_arm_it_leaves_out`.
///
/// Turns red where `prints_crossed_arm` answers true for C++ or Swift before
/// that lane prints the crossing, or false for Rust, Kotlin or Python.
#[test]
fn a_lane_that_prints_no_crossing_refuses_the_codec_by_name() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/rust/forge-conformance/fixtures/codec_crossed_request.scxml");
    let options = ForgeCompileOptions::default();
    for language in [Language::Cpp, Language::Swift] {
        let refusal = match compile_forge_file(&path, language, &[], &options) {
            Ok(_) => panic!("{language:?} prints no crossing and must refuse the codec"),
            Err(e) => format!("{e:?}"),
        };
        assert!(
            refusal.contains("UnsupportedFeature")
                && refusal.contains("the arm of 'codec_crossed_query' is crossed by a build")
                && refusal.contains(&format!("which has no {language:?} lowering yet")),
            "{language:?} refuses the codec by its crossed arm: {refusal}"
        );
    }
    compile_forge_file(&path, Language::Rust, &[], &options)
        .unwrap_or_else(|e| panic!("the Rust printer prints the crossing: {e:?}"));
    for language in [Language::Kotlin, Language::Python] {
        compile_forge_file(&path, language, &[], &options)
            .unwrap_or_else(|e| panic!("{language:?} reads every arm in every build: {e:?}"));
    }
}
