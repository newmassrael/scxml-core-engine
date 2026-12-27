// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §3: a codec states the one value every frame holds in a flag
//! (`fixed`) or in a whole field (`sce:fixed`). The parser reads both, holds the
//! value to the element's width and the element to the kinds that take one,
//! refuses `fixed` beside `value=` and a gate that reads a fixed flag; a field of
//! an enum is fixed to one of the enum's variants; a peek-byte parent's arm is
//! held to the flag its body fixes. The roles derive a fixed element from its
//! declaration alone, the encode plan writes it and holds no element of it,
//! and no refusal of the encode names it; an element another declaration
//! derives takes no fixed value, a field a gate decides takes none, and a chain
//! tells its entries apart by nothing its entry fixes. The Rust, the C++ and
//! the Python printer write the value, hold a frame to it and give no form a
//! member of it, and so do the C11, the Go, the Kotlin and the Swift printer
//! for a codec each prints from its plan, refusing by name one whose plan it
//! does not lower: every backend writes a codec that fixes a value.

use crate::common;

use sce_build::forge::codec_roles::{self, Derivation, ElementId};
use sce_build::forge::codec_totality;
use sce_build::forge::encode_plan::{Derive, EncodePlan};
use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{CodecField, CodecModel, ForgeDocument};
use sce_build::generator::Language;

/// A codec named `fixed_frame` whose datamodel is `{body}`.
fn codec(body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="fixed_frame">
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// A header whose message id is fixed, a version written as a `vle` and a
/// start byte, both fixed, and one field the value states.
const FRAME: &str = r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" fixed="0x1D"/>
      <sce:flag name="ack" bit="5"/>
    </sce:flags>
    <sce:field id="version" sce:type="uint16" sce:byte="1" sce:bit-size="vle" sce:fixed="300"/>
    <sce:field id="start" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:fixed="0x7E"/>
    <sce:field id="payload" sce:type="uint8" sce:byte="3" sce:bit-size="8"/>"#;

fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(
        xml,
        sce_build::DocumentLabel::symmetric("fixed_frame"),
    ) {
        Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
        Ok(_) => panic!("the document is a codec"),
        Err(located) => Err(located.error),
    }
}

/// The field `id` of `model`.
fn field<'a>(model: &'a CodecModel, id: &str) -> &'a CodecField {
    model
        .fields
        .iter()
        .find(|f| f.id == id)
        .unwrap_or_else(|| panic!("the codec has a field '{id}'"))
}

/// The attribute-rule refusal `xml` is parsed to, as `(attr, value, rule)`.
fn rule_violated(xml: &str) -> (String, String, String) {
    match parse(xml) {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => (attr, value, rule),
            other => panic!("expected attribute-rule-violated, got {other:?}"),
        },
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed"),
    }
}

/// The tree's fixtures, where the enum a fixed field is of is.
fn resources() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The options the generation of `lang` names: Go qualifies every import by
/// its module.
fn options(lang: Language) -> sce_build::ForgeCompileOptions {
    match lang {
        Language::Go => sce_build::ForgeCompileOptions {
            go_module_prefix: Some("example.com/generated".to_string()),
            ..Default::default()
        },
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Python
        | Language::C11
        | Language::Swift => sce_build::ForgeCompileOptions::default(),
    }
}

/// What generating the codec `name`, written as `xml`, on `lang` is refused
/// with, its imports read from `base`.
fn refused(xml: &str, name: &str, lang: Language, base: &std::path::Path) -> ForgeError {
    sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric(name),
        lang,
        base,
        &options(lang),
    )
    .err()
    .unwrap_or_else(|| panic!("{lang:?} generated a document it refuses"))
    .error
}

/// The sentence of a refusal by name, `generate/unsupported-feature`.
fn unsupported(error: ForgeError) -> String {
    match error {
        ForgeError::Generate(boxed) => match *boxed {
            sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("expected generate/unsupported-feature, got {other:?}"),
    }
}

/// Turns red where `parse_codec_flags_from_node` stops reading `fixed`, or
/// `parse_codec_field_from_node` stops reading `sce:fixed`.
#[test]
fn a_fixed_flag_and_a_fixed_field_are_read_with_their_spelling() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let header = field(&model, "header");
    assert_eq!(header.fixed, None, "a carrier is fixed flag by flag");
    let mid = &header.flags[0];
    assert_eq!((mid.fixed, mid.fixed_text.as_str()), (Some(0x1D), "0x1D"));
    assert_eq!(mid.value, None, "fixed is no seed of the default");
    assert_eq!(mid.constant(), Some(0x1D));
    assert_eq!(header.flags[1].fixed, None);
    let version = field(&model, "version");
    assert_eq!(
        (version.fixed, version.fixed_text.as_str()),
        (Some(300), "300")
    );
    let start = field(&model, "start");
    assert_eq!(
        (start.fixed, start.fixed_text.as_str()),
        (Some(0x7E), "0x7E")
    );
    assert_eq!(field(&model, "payload").fixed, None);

    // A `<data>` of the datamodel takes the attribute as a `<sce:field>` does.
    let on_data = r#"<data id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>
    <data id="payload" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#;
    let model = parse(&codec(on_data)).expect("the frame parses");
    assert_eq!(field(&model, "start").fixed, Some(0x7E));
    assert_eq!(field(&model, "payload").fixed, None);
}

/// Turns red where `fixed` loses its `skip_serializing_if` on `CodecField`
/// or `FlagDef`, or is skipped whole.
#[test]
fn a_document_that_fixes_nothing_serializes_as_it_did() {
    let plain = FRAME
        .replace(r#" fixed="0x1D""#, "")
        .replace(r#" sce:fixed="300""#, "")
        .replace(r#" sce:fixed="0x7E""#, "");
    let model = parse(&codec(&plain)).expect("the frame parses");
    let ast = serde_json::to_string(&model.fields).expect("the fields serialize");
    assert!(!ast.contains(r#""fixed":"#), "{ast}");

    let model = parse(&codec(FRAME)).expect("the frame parses");
    let ast = serde_json::to_string(&model.fields).expect("the fields serialize");
    for held in [r#""fixed":29"#, r#""fixed":300"#, r#""fixed":126"#] {
        assert!(ast.contains(held), "{held}: {ast}");
    }
    assert!(!ast.contains("fixed_text"), "{ast}");
}

/// Turns red where the width test of a flag's `fixed`, of a field's bits or of
/// a `vle` field's type is dropped.
#[test]
fn a_fixed_value_fits_the_width_of_its_element() {
    let wide_flag = FRAME.replace(r#"fixed="0x1D""#, r#"fixed="0x20""#);
    let (attr, value, rule) = rule_violated(&codec(&wide_flag));
    assert_eq!((attr.as_str(), value.as_str()), ("fixed", "0x20"));
    assert!(rule.contains("width=5; max=0x1f"), "{rule}");

    let wide_field = FRAME.replace(r#"sce:fixed="0x7E""#, r#"sce:fixed="0x100""#);
    let (attr, value, rule) = rule_violated(&codec(&wide_field));
    assert_eq!((attr.as_str(), value.as_str()), ("sce:fixed", "0x100"));
    assert!(rule.contains("8 bits (max=0xff)"), "{rule}");

    let wide_vle = FRAME.replace(r#"sce:fixed="300""#, r#"sce:fixed="65536""#);
    let (attr, value, rule) = rule_violated(&codec(&wide_vle));
    assert_eq!((attr.as_str(), value.as_str()), ("sce:fixed", "65536"));
    assert!(rule.contains("16 bits (max=0xffff)"), "{rule}");

    // The largest value each width holds is taken.
    let largest = FRAME
        .replace(r#"fixed="0x1D""#, r#"fixed="0x1F""#)
        .replace(r#"sce:fixed="300""#, r#"sce:fixed="65535""#)
        .replace(r#"sce:fixed="0x7E""#, r#"sce:fixed="255""#);
    parse(&codec(&largest)).expect("the largest value of each width fits");
}

/// Turns red where `read_field_fixed` stops judging the field's type or its
/// size.
#[test]
fn a_fixed_field_is_an_unsigned_integer_or_an_enum_of_bits_or_vle() {
    let signed =
        r#"<sce:field id="level" sce:type="int8" sce:byte="0" sce:bit-size="8" sce:fixed="1"/>"#;
    let (attr, _, rule) = rule_violated(&codec(signed));
    assert_eq!(attr, "sce:fixed");
    assert!(rule.contains("not `int8`"), "{rule}");

    let tail = r#"<sce:field id="rest" sce:type="bytes" sce:byte="0" sce:bit-size="tail" sce:max-size="32" sce:fixed="1"/>"#;
    let (attr, _, rule) = rule_violated(&codec(tail));
    assert_eq!(attr, "sce:fixed");
    assert!(rule.contains("not `bytes`"), "{rule}");

    let quic = r#"<sce:field id="n" sce:type="uint32" sce:byte="0" sce:bit-size="quic-varint" sce:fixed="1"/>"#;
    let (attr, _, rule) = rule_violated(&codec(quic));
    assert_eq!(attr, "sce:fixed");
    assert!(
        rule.contains(r#"not of sce:bit-size="quic-varint""#),
        "{rule}"
    );
}

/// Turns red where the `value.is_some()` test beside a flag's `fixed` is
/// dropped.
#[test]
fn fixed_and_value_on_one_flag_are_two_statements_of_one_constant() {
    let both = FRAME.replace(r#"fixed="0x1D""#, r#"value="0x1D" fixed="0x1D""#);
    let (attr, value, rule) = rule_violated(&codec(&both));
    assert_eq!((attr.as_str(), value.as_str()), ("fixed", "0x1D"));
    assert!(rule.contains("keep one"), "{rule}");

    // value= alone keeps its meaning: it seeds the default and fixes nothing.
    let seeded = FRAME.replace(r#"fixed="0x1D""#, r#"value="0x1D""#);
    let model = parse(&codec(&seeded)).expect("value= alone parses");
    let mid = &field(&model, "header").flags[0];
    assert_eq!((mid.value, mid.fixed), (Some(0x1D), None));
    assert_eq!(mid.constant(), Some(0x1D));
}

/// Turns red where a `<sce:flags>` carrier, a flag of a `<sce:peek-byte>` or a
/// field with a physical quantity takes a fixed value.
#[test]
fn a_carrier_a_peeked_flag_and_a_quantity_take_no_fixed_value() {
    let carrier = FRAME.replace(
        r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">"#,
        r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x1D">"#,
    );
    // The grammar declares no sce:fixed on a carrier, so where it is held to
    // the grammar (the `xsd` feature, on by default) the document is refused
    // there; a build without it is answered by the parser's own rule.
    match parse(&codec(&carrier)) {
        Err(ForgeError::Xml(sce_build::forge::error::XmlError::SchemaValidation(errors))) => {
            let said = errors.to_string();
            assert!(said.contains("fixed"), "{said}");
        }
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => {
                assert_eq!((attr.as_str(), value.as_str()), ("sce:fixed", "0x1D"));
                assert!(rule.contains("flag by flag"), "{rule}");
            }
            other => panic!("expected attribute-rule-violated, got {other:?}"),
        },
        other => panic!("a carrier takes no sce:fixed, got {other:?}"),
    }

    let peeked = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="fixed_frame">
  <sce:import src="codec_peek_arm_a.scxml" kind="codec" as="arm_a"/>
  <sce:import src="codec_peek_arm_b.scxml" kind="codec" as="arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="1" fixed="0"/>
      </sce:peek-byte>
      <sce:arm value="0x00" type="arm_a" default="true"/>
      <sce:arm value="0x01" type="arm_b"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let (attr, value, rule) = rule_violated(peeked);
    assert_eq!((attr.as_str(), value.as_str()), ("fixed", "0"));
    assert!(rule.contains("in the body each arm names"), "{rule}");

    let physical = r#"<sce:field id="temperature" sce:type="uint8" sce:byte="0" sce:bit-size="8"
               sce:quantity="celsius" sce:scale="0.5" sce:offset="-40" sce:fixed="1"/>"#;
    let (attr, _, rule) = rule_violated(&codec(physical));
    assert_eq!(attr, "sce:fixed");
    assert!(rule.contains("sce:quantity or sce:fixed"), "{rule}");
}

/// Turns red where a malformed `fixed` is read as absent.
#[test]
fn a_fixed_value_that_is_no_number_is_refused_at_its_attribute() {
    for (xml, named) in [
        (FRAME.replace(r#"fixed="0x1D""#, r#"fixed="mid""#), "fixed"),
        (
            FRAME.replace(r#"sce:fixed="300""#, r#"sce:fixed="-1""#),
            "sce:fixed",
        ),
        (
            FRAME.replace(r#"sce:fixed="0x7E""#, r#"sce:fixed="""#),
            "sce:fixed",
        ),
    ] {
        match parse(&codec(&xml)) {
            Err(ForgeError::Validation(boxed)) => match *boxed {
                ValidationError::NumericParse { attr, .. } => assert_eq!(attr, named),
                other => panic!("expected validation/numeric-parse, got {other:?}"),
            },
            other => panic!("expected validation/numeric-parse, got {other:?}"),
        }
    }
}

/// Turns red where `validate_codec_present_if_predicates` stops refusing a
/// clause that names a fixed flag.
#[test]
fn no_predicate_reads_a_fixed_flag() {
    let gated = |predicate: &str| {
        codec(&format!(
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="marked" bit="0" fixed="1"/>
      <sce:flag name="ack" bit="1"/>
    </sce:flags>
    <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="{predicate}"/>"#
        ))
    };
    for predicate in [
        "header.marked",
        "!header.marked",
        "header.ack || header.marked",
    ] {
        match parse(&gated(predicate)) {
            Err(ForgeError::Validation(boxed)) => match *boxed {
                ValidationError::CodecConstraintOnDerivedElement {
                    codec,
                    element,
                    declaration,
                    derived_by,
                } => {
                    assert_eq!(codec, "fixed_frame");
                    assert_eq!(element, "the flag 'header.marked'");
                    assert_eq!(
                        declaration,
                        format!("sce:present-if=\"{predicate}\" on field 'extra'")
                    );
                    assert_eq!(derived_by, "fixed=\"1\" on <sce:flag name='marked'>");
                }
                other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
            },
            other => panic!("{predicate}: expected a refusal, got {other:?}"),
        }
    }
    // A gate on the flag beside it reads no constant.
    parse(&gated("header.ack")).expect("a gate on a flag the value states parses");
}

/// Turns red where `refuse_fixed_value_no_variant_declares` is not asked, or
/// takes a number no variant declares.
#[test]
fn a_field_of_an_enum_is_fixed_to_one_of_its_variants() {
    let of_enum = |fixed: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="fixed_frame">
  <sce:import src="enum_session_state.scxml" kind="enum" as="session"/>
  <datamodel>
    <sce:field id="state" sce:type="enum:session" sce:byte="0" sce:bit-size="8" sce:fixed="{fixed}"/>
    <sce:field id="detail" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        )
    };
    // 16 lies between two declared numbers: the parse takes it, since the
    // enum is another document's, and the generation refuses it.
    parse(&of_enum("16")).expect("the parse does not know the enum");
    match refused(
        &of_enum("16"),
        "fixed_frame",
        Language::Python,
        &resources(),
    ) {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => {
                assert_eq!((attr.as_str(), value.as_str()), ("sce:fixed", "16"));
                assert!(rule.contains("programming = 2"), "{rule}");
                assert!(rule.contains("safetySystem = 64"), "{rule}");
            }
            other => panic!("expected attribute-rule-violated, got {other:?}"),
        },
        other => panic!("expected attribute-rule-violated, got {other:?}"),
    }
    // A declared number passes that judgement and reaches the backend, which
    // writes it.
    written(&of_enum("2"), "fixed_frame", Language::Python, &resources());
}

/// Holds that generating `xml`, named `name`, on `lang` with its imports read
/// from `base` writes it.
fn written(xml: &str, name: &str, lang: Language, base: &std::path::Path) {
    if let Err(located) = sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric(name),
        lang,
        base,
        &options(lang),
    ) {
        panic!("{name} is refused on {lang:?}: {:?}", located.error);
    }
}

/// A peek-byte parent `peek_parent` and the two bodies its arms name, written
/// to a directory of their own; arm B's body states its flag with `{arm_b}`.
fn peek_tree(arm_b: &str) -> (std::path::PathBuf, String) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_fixed_peek_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let body = |name: &str, kind: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="1" {kind}/>
    </sce:flags>
    <sce:field id="payload" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        )
    };
    std::fs::write(dir.join("arm_a.scxml"), body("arm_a", r#"fixed="0""#)).expect("write arm a");
    std::fs::write(dir.join("arm_b.scxml"), body("arm_b", arm_b)).expect("write arm b");
    let parent = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="peek_parent">
  <sce:import src="arm_a.scxml" kind="codec" as="arm_a"/>
  <sce:import src="arm_b.scxml" kind="codec" as="arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="1"/>
      </sce:peek-byte>
      <sce:arm value="0x00" type="arm_a" default="true"/>
      <sce:arm value="0x01" type="arm_b"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    (dir, parent.to_string())
}

/// Turns red where `validate_one_arm_inner_mid` reads `value` alone and not
/// the flag's constant, or names `value` for a flag the body fixes.
#[test]
fn a_peek_byte_arm_is_held_to_the_flag_its_body_fixes() {
    // The body fixes the peeked flag to its arm's tag: the constant the arm
    // asks for is declared, and the tree reaches the backend, which writes it.
    let (dir, parent) = peek_tree(r#"fixed="1""#);
    written(&parent, "peek_parent", Language::Python, &dir);
    let _ = std::fs::remove_dir_all(&dir);

    // Fixed to another value than the arm's tag: the mismatch value= gets.
    let (dir, parent) = peek_tree(r#"fixed="0""#);
    match refused(&parent, "peek_parent", Language::Python, &dir) {
        ForgeError::Validation(boxed) => {
            let message = boxed.to_string();
            match *boxed {
                ValidationError::CodecVariantArmMidMismatch {
                    arm_value,
                    inner_flag,
                    inner_flag_attr,
                    inner_flag_value,
                    ..
                } => {
                    assert_eq!((arm_value, inner_flag_value), (1, 0));
                    assert_eq!((inner_flag.as_str(), inner_flag_attr), ("kind", "fixed"));
                    assert!(
                        message.contains("<sce:flag name='kind' fixed=0x0/>"),
                        "{message}"
                    );
                }
                other => panic!("expected codec/variant-arm-mid-mismatch, got {other:?}"),
            }
        }
        other => panic!("expected codec/variant-arm-mid-mismatch, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);

    // Neither value= nor fixed: the constant is undeclared, as it was.
    let (dir, parent) = peek_tree("");
    match refused(&parent, "peek_parent", Language::Python, &dir) {
        ForgeError::Validation(boxed) => assert!(
            matches!(
                boxed.as_ref(),
                ValidationError::CodecVariantArmInnerMidUndeclared { .. }
            ),
            "{boxed:?}"
        ),
        other => panic!("expected codec/variant-arm-inner-mid-undeclared, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Turns red where a backend's row of `prints_fixed_value` turns false, so
/// that `codec_construct_refusal` refuses by name a codec that fixes a value
/// on a backend that prints one. Every backend prints a fixed value: Rust, C++
/// and Python in every codec (`a_rust_decode_holds_a_frame_to_each_fixed_value`,
/// `a_cpp_decode_holds_a_frame_to_each_fixed_value`,
/// `a_python_decode_holds_a_frame_to_each_fixed_value`), and C11, Go, Kotlin
/// and Swift in a codec each prints from its plan, which both of these are
/// (`a_c11_decode_holds_a_frame_to_each_fixed_value`,
/// `a_go_decode_holds_a_frame_to_each_fixed_value`,
/// `a_kotlin_decode_holds_a_frame_to_each_fixed_value`,
/// `a_swift_decode_holds_a_frame_to_each_fixed_value`).
#[test]
fn every_backend_writes_a_codec_that_fixes_a_value() {
    let only_field = r#"<sce:field id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>
    <sce:field id="payload" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#;
    for &lang in Language::ALL {
        for xml in [codec(FRAME), codec(only_field)] {
            written(&xml, "fixed_frame", lang, &resources());
        }
    }
}

/// Turns red where the pseudocode page drops a fixed value, respells it, or
/// its reader stops reading the clause back.
#[test]
fn a_fixed_value_is_on_the_page_as_the_author_spelled_it() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let page =
        sce_build::forge::pseudo::render(&ForgeDocument::Codec(model)).expect("a codec renders");
    for line in [
        "    flag mid bit 0 width 5 fixed 0x1D",
        "    flag ack bit 5 width 1",
        "    fixed 300",
        "    fixed 0x7E",
    ] {
        assert!(
            page.lines().any(|written| written == line),
            "{line:?} is a line of the page:\n{page}"
        );
    }
    assert_eq!(
        page.lines()
            .filter(|written| written.trim_start().starts_with("fixed "))
            .count(),
        2,
        "the two fields the frame fixes, and no other:\n{page}"
    );

    let back = sce_build::forge::unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        sce_build::forge::pseudo::render(&back).expect("a codec renders"),
        page
    );
    let ForgeDocument::Codec(back) = back else {
        panic!("a codec page reads back as a codec");
    };
    let header = field(&back, "header");
    let mid = &header.flags[0];
    assert_eq!((mid.fixed, mid.value), (Some(0x1D), None));
    assert_eq!(header.flags[1].fixed, None);
    assert_eq!(field(&back, "version").fixed, Some(300));
    let start = field(&back, "start");
    assert_eq!(
        (start.fixed, start.fixed_text.as_str()),
        (Some(0x7E), "0x7E")
    );
    assert_eq!(field(&back, "payload").fixed, None);

    let refused = sce_build::forge::unpseudo::parse(&page.replace("fixed 300", "fixed many"))
        .expect_err("a fixed value is a number");
    assert!(refused.why.contains("is not a fixed value"), "{refused:?}");
}

/// Turns red where `classify_with` stops deriving what `fixed_values` reads,
/// where `codec_totality::derived` refuses at a fixed element, or where
/// `encode_plan::derivations` plans it as anything but `Derive::Fixed`.
#[test]
fn a_fixed_element_is_derived_from_its_declaration_and_refuses_nothing() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let roles = codec_roles::classify(&model, &[]);
    let flag = |name: &str| ElementId::Flag {
        field: "header".to_string(),
        flag: name.to_string(),
    };
    let derived: Vec<(ElementId, Vec<Derivation>)> = roles
        .derived()
        .map(|(id, by)| (id.clone(), by.to_vec()))
        .collect();
    assert_eq!(
        derived,
        vec![
            (flag("mid"), vec![Derivation::Fixed { value: 0x1D }]),
            (
                ElementId::Field("version".to_string()),
                vec![Derivation::Fixed { value: 300 }]
            ),
            (
                ElementId::Field("start".to_string()),
                vec![Derivation::Fixed { value: 0x7E }]
            ),
        ],
        "{}",
        roles.table()
    );
    let table = roles.table();
    for row in [
        "header.mid  derived  fixed(0x1d)",
        "version     derived  fixed(0x12c)",
        "header.ack  presented",
        "payload     presented",
    ] {
        assert!(table.contains(row), "{row:?} is a row of:\n{table}");
    }
    assert!(roles.ambiguous().is_empty(), "{table}");
    assert!(roles.fixed_and_derived().is_empty(), "{table}");
    // The carrier is the value's, less the flag the document fixes; a field
    // fixed whole is no element of the value.
    assert!(codec_totality::presented(&roles, field(&model, "header")));
    for fixed in ["version", "start"] {
        assert!(
            !codec_totality::presented(&roles, field(&model, fixed)),
            "{fixed}"
        );
        assert!(
            !codec_totality::stated(&model, &roles, field(&model, fixed)),
            "{fixed}: a constant is stated by no source"
        );
    }

    // No value says a fixed element, so the encode refuses none at one.
    let totality = codec_totality::analyse(&model, &mut codec_totality::Resolved(&[]));
    for element in ["header.mid", "version", "start"] {
        assert!(
            totality.refusals().iter().all(|r| r.element != element),
            "{element}: {:?}",
            totality.refusals()
        );
    }

    // The plan writes each from the declaration and presents the other two.
    let plan = EncodePlan::of(&model, &[]);
    let presented: Vec<&str> = plan.elements.iter().map(|e| e.field.id.as_str()).collect();
    assert_eq!(presented, ["header", "payload"]);
    let planned: Vec<(String, u64)> = plan
        .derivations
        .iter()
        .filter_map(|d| match &d.by {
            Derive::Fixed { value } => Some((d.element.to_string(), *value)),
            _ => None,
        })
        .collect();
    assert_eq!(
        planned,
        [
            ("header.mid".to_string(), 0x1D),
            ("version".to_string(), 300),
            ("start".to_string(), 0x7E)
        ]
    );
    assert_eq!(plan.derivations.len(), 3, "the frame derives nothing else");
    // A parent may set the one-bit flag the value presents, and no other.
    let overridable: Vec<&str> = plan
        .overridable
        .iter()
        .map(|(_, flag)| flag.name.as_str())
        .collect();
    assert_eq!(overridable, ["ack"]);
}

/// A directory of documents a test writes, removed with the value.
struct Documents(std::path::PathBuf);

impl Documents {
    fn new(tag: &str, documents: &[(&str, String)]) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce_fixed_{tag}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        for (name, text) in documents {
            std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write document");
        }
        Self(dir)
    }
}

impl Drop for Documents {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A codec of one byte, `v`.
fn leaf(name: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel><sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/></datamodel>
</scxml>"#
    )
}

/// What generating `xml`, named `name`, with its imports read from `base`
/// is refused with where a declaration states an element another derives, as
/// `(codec, element, declaration, derived_by)`.
fn derived_twice(
    xml: &str,
    name: &str,
    base: &std::path::Path,
) -> (String, String, String, String) {
    match refused(xml, name, Language::Python, base) {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecConstraintOnDerivedElement {
                codec,
                element,
                declaration,
                derived_by,
            } => (codec, element, declaration, derived_by),
            other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
        },
        other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
    }
}

/// Whether `error` is `codec/constraint-on-derived-element`.
fn is_derived_twice(error: &ForgeError) -> bool {
    matches!(
        error,
        ForgeError::Validation(boxed)
            if matches!(**boxed, ValidationError::CodecConstraintOnDerivedElement { .. })
    )
}

/// Holds that generating `xml`, named `name`, on Rust with its imports read
/// from `base` is not refused as a declaration of an element another derives:
/// it is written, or refused for another reason.
fn written_or_refused_otherwise(xml: &str, name: &str, base: &std::path::Path) {
    if let Err(located) = sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric(name),
        Language::Rust,
        base,
        &options(Language::Rust),
    ) {
        assert!(!is_derived_twice(&located.error), "{:?}", located.error);
    }
}

/// Turns red where `validate_codec_fixed_values_underived` is not asked before
/// a backend is, or `CodecRoles::fixed_and_derived` passes a field a length,
/// a count or an encoded length names.
#[test]
fn a_length_a_count_and_an_encoded_length_take_no_fixed_value() {
    let with_import = |body: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="fixed_frame">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
        )
    };
    let length = codec(
        r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="4"/>
    <sce:field id="body" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="32"/>"#,
    );
    assert_eq!(
        derived_twice(&length, "fixed_frame", &resources()),
        (
            "fixed_frame".to_string(),
            "the field 'len'".to_string(),
            "sce:fixed=\"4\" on field 'len'".to_string(),
            "the length of 'body' (sce:length-field)".to_string()
        )
    );
    let count = with_import(
        r#"<sce:field id="count" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x2"/>
    <sce:repeat id="items" type="codec_repeat_elem" sce:byte="1" count="count" max-count="4"/>"#,
    );
    assert_eq!(
        derived_twice(&count, "fixed_frame", &resources()),
        (
            "fixed_frame".to_string(),
            "the field 'count'".to_string(),
            "sce:fixed=\"0x2\" on field 'count'".to_string(),
            "the count of 'items' (count=)".to_string()
        )
    );
    let encoded = with_import(
        r#"<sce:field id="inner_len" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="2"/>
    <sce:embed id="inner" type="codec_repeat_elem" sce:byte="1" sce:length-from="inner_len"/>"#,
    );
    assert_eq!(
        derived_twice(&encoded, "fixed_frame", &resources()),
        (
            "fixed_frame".to_string(),
            "the field 'inner_len'".to_string(),
            "sce:fixed=\"2\" on field 'inner_len'".to_string(),
            "the encoded length of 'inner' (sce:length-from)".to_string()
        )
    );
    // The refusal is placed at the row that fixes the field, and says which
    // two declarations to choose between.
    let located = sce_build::compile_forge_with_imports(
        &length,
        sce_build::DocumentLabel::symmetric("fixed_frame"),
        Language::Python,
        &resources(),
        &options(Language::Python),
    )
    .expect_err("a fixed length field is refused");
    assert_eq!(located.location.line, Some(4), "on the field 'len'");
    match located.error {
        ForgeError::Validation(boxed) => assert_eq!(
            boxed.to_string(),
            "codec 'fixed_frame': sce:fixed=\"4\" on field 'len' states the field 'len', and \
             the length of 'body' (sce:length-field) derives it; an element one declaration \
             derives is stated by no other, so remove one of the two"
        ),
        other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
    }
}

/// A variant on `{tag}` over a header of `{flags}` and a field `kind` of
/// `{kind}`, its arms three leaves and a catch-all.
fn tagged(tag: &str, flags: &str, kind: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="tagged">
  <sce:import src="one.scxml" kind="codec" as="one"/>
  <sce:import src="two.scxml" kind="codec" as="two"/>
  <sce:import src="other.scxml" kind="codec" as="other"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      {flags}
    </sce:flags>
    <sce:field id="kind" sce:type="uint8" sce:byte="1" sce:bit-size="8"{kind}/>
    <sce:variant {tag}>
      <sce:arm value="0x21" type="one" default="true"/>
      <sce:arm value="0x42" type="two"/>
      <sce:default type="other"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    )
}

/// Turns red where `CodecRoles::fixed_and_derived` passes a tag field, a flag
/// a tag covers or a flag of a carrier that is the tag whole, or refuses a
/// flag the tag leaves out.
#[test]
fn a_variants_tag_and_the_flags_it_covers_take_no_fixed_value() {
    let docs = Documents::new(
        "tag",
        &[
            ("one", leaf("one")),
            ("two", leaf("two")),
            ("other", leaf("other")),
        ],
    );
    let flags = |m: &str, z: &str| {
        format!(
            r#"<sce:flag name="id" bit="0" width="4"/>
      <sce:flag name="M" bit="4"{m}/>
      <sce:flag name="enc" bit="5" width="2"/>
      <sce:flag name="Z" bit="7"{z}/>"#
        )
    };
    let by_tag = "the tag of the codec's variant".to_string();
    let codec_name = "tagged".to_string();

    // The tag is a field of its own.
    let own = tagged(r#"tag="kind""#, &flags("", ""), r#" sce:fixed="0x21""#);
    assert_eq!(
        derived_twice(&own, "tagged", &docs.0),
        (
            codec_name.clone(),
            "the field 'kind'".to_string(),
            "sce:fixed=\"0x21\" on field 'kind'".to_string(),
            by_tag.clone()
        )
    );
    // The tag is the header with Z left out: M is the arm's.
    let masked = r#"tag="header" tag-except="header.Z""#;
    let covered = tagged(masked, &flags(r#" fixed="0""#, ""), "");
    let on_m = (
        codec_name.clone(),
        "the flag 'header.M'".to_string(),
        "fixed=\"0\" on <sce:flag name='M'>".to_string(),
        by_tag.clone(),
    );
    assert_eq!(derived_twice(&covered, "tagged", &docs.0), on_m);
    // The tag is the header whole: every flag of it is the arm's.
    let whole = tagged(r#"tag="header""#, &flags(r#" fixed="0""#, ""), "");
    assert_eq!(derived_twice(&whole, "tagged", &docs.0), on_m);

    // Z is left out of the tag and keeps its role: fixing it is one statement.
    let excepted = tagged(masked, &flags("", r#" fixed="1""#), "");
    let model = parse(&excepted).expect("a flag the tag leaves out parses fixed");
    let roles = codec_roles::classify(&model, &[]);
    assert!(roles.fixed_and_derived().is_empty(), "{}", roles.table());
    assert_eq!(
        roles
            .derived()
            .find(|(id, _)| id.to_string() == "header.Z")
            .map(|(_, by)| by.to_vec()),
        Some(vec![Derivation::Fixed { value: 1 }])
    );
    written_or_refused_otherwise(&excepted, "tagged", &docs.0);
}

/// Turns red where `validate_codec_fixed_values_underived` classifies without
/// the imports, which is where a dispatch is declared.
#[test]
fn a_dispatched_flag_takes_no_fixed_value() {
    let by_enc = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="by_enc">
  <sce:import src="one.scxml" kind="codec" as="one"/>
  <sce:import src="two.scxml" kind="codec" as="two"/>
  <sce:import src="three.scxml" kind="codec" as="three"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x0" type="one" default="true"/>
      <sce:arm value="0x1" type="two"/>
      <sce:arm value="0x2" type="three"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let docs = Documents::new(
        "dispatch",
        &[
            ("one", leaf("one")),
            ("two", leaf("two")),
            ("three", leaf("three")),
            ("by_enc", by_enc.to_string()),
        ],
    );
    let parent = |enc: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="dispatching">
  <sce:import src="one.scxml" kind="codec" as="one"/>
  <sce:import src="by_enc.scxml" kind="codec" as="body">
    <sce:variant-dispatch flag="hdr.enc"/>
  </sce:import>
  <sce:import src="by_enc.scxml" kind="codec" as="fallback">
    <sce:variant-dispatch flag="hdr.alt"/>
  </sce:import>
  <datamodel>
    <sce:flags id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="enc" bit="0" width="2"{enc}/>
      <sce:flag name="alt" bit="2" width="2"/>
    </sce:flags>
    <sce:field id="kind" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:variant tag="kind">
      <sce:arm value="0x1" type="one" default="true"/>
      <sce:arm value="0x2" type="body"/>
      <sce:default type="fallback"/>
    </sce:variant>
  </datamodel>
</scxml>"#
        )
    };
    assert_eq!(
        derived_twice(&parent(r#" fixed="1""#), "dispatching", &docs.0),
        (
            "dispatching".to_string(),
            "the flag 'hdr.enc'".to_string(),
            "fixed=\"1\" on <sce:flag name='enc'>".to_string(),
            "the dispatch of '<arm 0x2>' (<sce:variant-dispatch>)".to_string()
        )
    );
    // The same document with the flag left to the dispatch states it once.
    if let Err(located) = sce_build::compile_forge_with_imports(
        &parent(""),
        sce_build::DocumentLabel::symmetric("dispatching"),
        Language::Rust,
        &docs.0,
        &options(Language::Rust),
    ) {
        assert!(!is_derived_twice(&located.error), "{:?}", located.error);
    }
}

/// Turns red where `validate_cross_codec_chain_end_unfixed` is not asked, or
/// reads the flag's `value` and not what the entry fixes.
#[test]
fn a_chain_does_not_end_on_a_flag_its_entry_fixes() {
    let entry = |more: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="entry">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="id" bit="0" width="4"/>
      <sce:flag name="more" bit="7"{more}/>
    </sce:flags>
    <sce:field id="v" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        )
    };
    let message = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="message">
  <sce:import src="entry.scxml" kind="codec" as="entry"/>
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="more"/>
  </datamodel>
</scxml>"#;
    let docs = Documents::new("chain_end", &[("entry", entry(r#" fixed="1""#))]);
    assert_eq!(
        derived_twice(message, "message", &docs.0),
        (
            "message".to_string(),
            "the flag 'header.more' of 'entry'".to_string(),
            "<sce:tlv-chain id='exts' entry-flag-name=\"more\">".to_string(),
            "fixed=\"1\" on <sce:flag name='more'> of 'entry'".to_string()
        )
    );
    // A flag of the entry the chain does not end on is the entry's to fix.
    let docs = Documents::new(
        "chain_other",
        &[(
            "entry",
            entry("").replace(
                r#"<sce:flag name="id" bit="0" width="4"/>"#,
                r#"<sce:flag name="id" bit="0" width="4" fixed="0x3"/>"#,
            ),
        )],
    );
    written_or_refused_otherwise(message, "message", &docs.0);
}

/// Turns red where `parse_codec_field_from_node` stops refusing `sce:fixed`
/// beside `sce:present-if`.
#[test]
fn a_field_a_gate_decides_takes_no_fixed_value() {
    let gated = r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="ext" bit="0"/>
    </sce:flags>
    <sce:field id="marker" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="header.ext" sce:fixed="0x7E"/>"#;
    let (attr, value, rule) = rule_violated(&codec(gated));
    assert_eq!(attr, "sce:fixed");
    assert_eq!(value, "0x7E");
    assert!(
        rule.contains("state sce:present-if or sce:fixed, not both"),
        "{rule}"
    );
}

/// Turns red where `validate_cross_codec_chain_entry_id_unfixed` is not asked,
/// or passes an identifier that is a field the entry fixes, a flag it fixes,
/// or a carrier with a fixed flag the chain does not leave out of it.
#[test]
fn a_chain_tells_its_entries_apart_by_nothing_its_entry_fixes() {
    // An entry whose header holds an identifier, two spare bits and the flag
    // its chain ends on, then a kind and a value.
    let entry = |id: &str, spare: &str, kind: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="entry">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="id" bit="0" width="4"{id}/>
      <sce:flag name="spare" bit="4" width="2"{spare}/>
      <sce:flag name="more" bit="7"/>
    </sce:flags>
    <sce:field id="kind" sce:type="uint8" sce:byte="1" sce:bit-size="8"{kind}/>
    <sce:field id="v" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        )
    };
    let message = |identifier: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="message">
  <sce:import src="entry.scxml" kind="codec" as="entry"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="exts" type="entry" sce:byte="1"
                   terminate-on="entry-flag" entry-flag-name="more" {identifier}/>
  </datamodel>
</scxml>"#
        )
    };

    // The identifier is one flag, which the entry fixes.
    let docs = Documents::new("id_flag", &[("entry", entry(r#" fixed="0x3""#, "", ""))]);
    assert_eq!(
        derived_twice(&message(r#"entry-id="header.id""#), "message", &docs.0),
        (
            "message".to_string(),
            "the flag 'header.id' of 'entry'".to_string(),
            "<sce:tlv-chain id='exts' entry-id=\"header.id\">".to_string(),
            "fixed=\"0x3\" on <sce:flag name='id'> of 'entry'".to_string()
        )
    );

    // The identifier is a field the entry fixes whole.
    let docs = Documents::new(
        "id_field",
        &[("entry", entry("", "", r#" sce:fixed="0x7E""#))],
    );
    assert_eq!(
        derived_twice(&message(r#"entry-id="kind""#), "message", &docs.0),
        (
            "message".to_string(),
            "the field 'kind' of 'entry'".to_string(),
            "<sce:tlv-chain id='exts' entry-id=\"kind\">".to_string(),
            "sce:fixed=\"0x7E\" on field 'kind' of 'entry'".to_string()
        )
    );

    // The identifier is the carrier, less the flag the chain ends on: the
    // spare bits the entry fixes are among its bits.
    let docs = Documents::new("id_carrier", &[("entry", entry("", r#" fixed="0x2""#, ""))]);
    let whole = r#"entry-id="header" entry-id-except="header.more""#;
    assert_eq!(
        derived_twice(&message(whole), "message", &docs.0),
        (
            "message".to_string(),
            "the flag 'header.spare' of 'entry'".to_string(),
            "<sce:tlv-chain id='exts' entry-id=\"header\">".to_string(),
            "fixed=\"0x2\" on <sce:flag name='spare'> of 'entry'".to_string()
        )
    );

    // A flag the chain leaves out of the identifier is the entry's to fix, and
    // so is a field or a flag the identifier is not.
    let left_out = r#"entry-id="header" entry-id-except="header.more header.spare""#;
    written_or_refused_otherwise(&message(left_out), "message", &docs.0);
    written_or_refused_otherwise(&message(r#"entry-id="header.id""#), "message", &docs.0);
}

/// The Rust unit the codec fixture `name` generates.
fn rust_unit(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let xml = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    let output = sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric(name),
        Language::Rust,
        &resources(),
        &options(Language::Rust),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {:?}", e.error));
    output
        .files
        .into_iter()
        .next()
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("{name} generates a unit"))
}

/// Turns red where `stored_and_wire` keeps a field fixed whole among the
/// fields a form holds, or `build_flag_ctx` gives a fixed flag an accessor.
#[test]
fn no_form_of_a_rust_value_holds_a_member_of_a_fixed_element() {
    let code = rust_unit("codec_fixed");
    for absent in [
        "pub version:",
        "fn version(",
        "fn kind(&self)",
        "fn magic(&self)",
        "fn set_kind(",
        "fn set_magic(",
    ] {
        assert!(!code.contains(absent), "{absent:?} is in:\n{code}");
    }
    // What the value states keeps its members: the carrier, the flag that is
    // its own, and the field after the fixed one.
    for present in [
        "pub header: u8,",
        "pub payload: u8,",
        "fn ack(&self) -> bool",
        "fn set_ack(&mut self, v: bool)",
    ] {
        assert!(code.contains(present), "{present:?} is not in:\n{code}");
    }

    let other = rust_unit("codec_fixed_other");
    for absent in [
        "pub marker:",
        "fn marker(",
        "fn kind(&self)",
        "fn set_kind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    assert!(other.contains("fn urgent(&self) -> bool"), "{other}");
}

/// Turns red where the decode body drops `fixed_check` after a read, reads a
/// fixed field off `fields` and not `wire_fields`, or `fixed_check_stmt`
/// compares another mask or value. The three shapes of a decode each hold one:
/// a streamed layout, a layout at declared bytes and the fields ahead of a
/// variant.
#[test]
fn a_rust_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value.
    let code = rust_unit("codec_fixed");
    for held in [
        "if (header & 0x1F) != 0x14 {",
        "if version != 0x12C {",
        "cursor.fail(CodecError::FixedValueMismatch);",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = rust_unit("codec_fixed_other");
    for held in [
        "if (header & 0x1) != 0x1 {",
        "if marker != 0xCAFE {",
        "cursor.fail(CodecError::FixedValueMismatch);",
    ] {
        assert!(other.contains(held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = rust_unit("codec_fixed_tagged");
    for held in [
        "if epoch != 0x12C {",
        "cursor.fail(CodecError::FixedValueMismatch);",
        "let _d_epoch: u16 = 0x12C;",
    ] {
        assert!(tagged.contains(held), "{held:?} is not in:\n{tagged}");
    }
    assert!(!tagged.contains("pub epoch:"), "{tagged}");
}

/// Turns red where the template takes a peek-byte parent for the head of a
/// sequence of records by the fields its forms hold (`fields`) and not by the
/// fields its wire holds (`wire_fields`): a parent that opens with a fixed
/// field has none of the first and one of the second, and a record that began
/// at the peeked byte would skip it.
#[test]
fn a_peek_parent_behind_a_fixed_field_is_not_the_head_of_a_record() {
    let views = sce_build::ForgeCompileOptions {
        views: true,
        ..Default::default()
    };
    let unit = |xml: &str, name: &str| {
        sce_build::compile_forge_with_imports(
            xml,
            sce_build::DocumentLabel::symmetric(name),
            Language::Rust,
            &resources(),
            &views,
        )
        .unwrap_or_else(|e| panic!("{name} generates for Rust: {:?}", e.error))
        .files
        .into_iter()
        .next()
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("{name} generates a unit"))
    };
    let path = resources().join("codec_fixed_parent.scxml");
    let parent = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    // The parent as the resources hold it has no field of its own.
    let plain = unit(&parent, "codec_fixed_parent");
    assert!(
        plain.contains("pub struct CodecFixedParentRecords<'f>("),
        "{plain}"
    );

    let opened = "<datamodel>";
    assert_eq!(parent.matches(opened).count(), 1, "{parent}");
    let synced = parent.replace(
        opened,
        r#"<datamodel>
    <sce:field id="sync" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>"#,
    );
    let synced = unit(&synced, "codec_fixed_parent");
    assert!(synced.contains("if sync != 0x7E {"), "{synced}");
    assert!(!synced.contains("pub sync:"), "{synced}");
    assert!(!synced.contains("Records"), "{synced}");
}

/// Turns red where `derive_fixed` stops making the local a fixed field is
/// written from, or `Derived::close` stops folding a carrier's fixed bits.
#[test]
fn a_rust_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let code = rust_unit("codec_fixed");
    for written in [
        "_c_header: u8 = (src.header() & !0x1F) | 0x14;",
        "let _d_version: u16 = 0x12C;",
    ] {
        assert!(code.contains(written), "{written:?} is not in:\n{code}");
    }
    assert!(!code.contains("src.version()"), "{code}");

    let other = rust_unit("codec_fixed_other");
    for written in [
        "_c_header: u8 = (src.header() & !0x1) | 0x1;",
        "let _d_marker: u16 = 0xCAFE;",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    assert!(!other.contains("src.marker()"), "{other}");
}

/// Turns red where `flag_default_carrier_value` reads a flag's `value=` and
/// not what the document fixes it to.
#[test]
fn a_rust_default_holds_the_bits_the_document_fixes() {
    let code = rust_unit("codec_fixed");
    assert!(code.contains("header: 0x14u8,"), "{code}");
    let other = rust_unit("codec_fixed_other");
    assert!(other.contains("header: 0x01u8,"), "{other}");
}

/// Turns red where `fixed_field_as_read` reads a fixed field of an enum as the
/// enum, `enum_import_unnamed` keeps the import the unit no longer names,
/// or `write_body` leaves the source of a codec that reads none unnamed.
#[test]
fn a_rust_codec_of_fixed_elements_alone_reads_no_source_and_names_no_enum() {
    let code = rust_unit("codec_fixed_sync");
    for held in [
        "if sync != 0xA55A {",
        "if mode != 0x2 {",
        "let _ = src;",
        "let _d_sync: u16 = 0xA55A;",
        "let _d_mode: u8 = 0x2;",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    for absent in [
        "use super::enum_session_state",
        "from_underlying",
        "to_underlying",
        "pub sync:",
        "pub mode:",
    ] {
        assert!(!code.contains(absent), "{absent:?} is in:\n{code}");
    }
    // A codec that holds a value of the enum still names it.
    let named = rust_unit("codec_group_enum");
    assert!(named.contains("use super::enum_session_state;"), "{named}");
}

/// The options a C11 tree of the resources is generated with: the capacities
/// of the conformance run (`tests/forge/conformance/deploy.yaml`,
/// docs/adr/0077 §7), as the goldens and the conformance build give them.
fn c11_options() -> sce_build::ForgeCompileOptions {
    let path = resources()
        .parent()
        .expect("the resources sit under tests/forge")
        .join("conformance/deploy.yaml");
    let deployment = sce_build::mesh::deploy::parse_deploy(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    sce_build::ForgeCompileOptions {
        codec_capacities: deployment.codec_capacities(),
        ..Default::default()
    }
}

/// The C11 header the codec fixture `name` generates.
fn c11_header(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::C11, &[], &c11_options())
        .unwrap_or_else(|e| panic!("{name} generates for C11: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.h"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{name}.h`"))
}

/// The statement a C11 decode refuses a frame that holds another value with.
const C11_REFUSES: &str = "return SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH;";

/// Turns red where `derived_whole` of the C11 printer leaves a fixed field a
/// member of the value or a function of the source's table, or
/// `build_flag_ctx` gives a fixed flag an accessor.
#[test]
fn no_member_of_a_c11_value_holds_a_fixed_element() {
    let text = c11_header("codec_fixed");
    for absent in [
        " version;",
        "(*version)(",
        "codec_fixed_kind(",
        "codec_fixed_magic(",
        "codec_fixed_set_kind(",
        "codec_fixed_set_magic(",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its members: the carrier, the flag that is
    // its own, and the field after the fixed one.
    for present in [
        "    uint8_t header;",
        "    uint8_t payload;",
        "codec_fixed_ack(const codec_fixed_t *self)",
        "codec_fixed_set_ack(",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = c11_header("codec_fixed_other");
    for absent in [
        " marker;",
        "(*marker)(",
        "codec_fixed_other_kind(",
        "codec_fixed_other_set_kind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    assert!(
        other.contains("codec_fixed_other_urgent(const codec_fixed_other_t *self)"),
        "{other}"
    );
}

/// Turns red where the C template drops `fixed_check` after a read, the
/// generator binds the check to another local or member than the read sets,
/// or `fixed_check_stmt` compares another mask or value. The three shapes of
/// a decode each hold one: a streamed layout, a layout at declared bytes and
/// the fields ahead of a variant.
#[test]
fn a_c11_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value, read
    // into the local of an element the encode derives.
    let text = c11_header("codec_fixed");
    for held in [
        format!("if ((out->header & 0x1F) != 0x14) {C11_REFUSES}"),
        format!("if (_d_version != 0x12C) {C11_REFUSES}"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = c11_header("codec_fixed_other");
    for held in [
        format!("if ((out->header & 0x1) != 0x1) {C11_REFUSES}"),
        "const uint16_t _d_marker = ".to_string(),
        format!("if (_d_marker != 0xCAFE) {C11_REFUSES}"),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = c11_header("codec_fixed_tagged");
    let held = format!("if (_d_epoch != 0x12C) {C11_REFUSES}");
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains(" epoch;"), "{tagged}");
}

/// Turns red where the C11 encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in `encode_source`), or
/// stops folding a fixed flag into its carrier over the bits the source
/// presents (the arm of a flag).
#[test]
fn a_c11_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = c11_header("codec_fixed");
    for written in [
        "const uint16_t _d_version = 0x12C;",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "_f_header = (_f_header & ~0x1ull) | 0x0ull;",
        "_f_header = (_f_header & ~0x1Eull) | (0xAull << 1);",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = c11_header("codec_fixed_other");
    for written in [
        "const uint16_t _d_marker = 0xCAFE;",
        "_f_header = (_f_header & ~0x1ull) | 0x1ull;",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = c11_header("codec_fixed_tagged");
    assert!(
        tagged.contains("const uint16_t _d_epoch = 0x12C;"),
        "{tagged}"
    );
}

/// Turns red where the macro of a C11 value's defaults leaves a carrier's
/// fixed bits clear (`flag_default_carrier_value`): a value made by it would
/// not be the one a decode of its own frame reads.
#[test]
fn a_c11_default_holds_the_bits_the_document_fixes() {
    let text = c11_header("codec_fixed");
    assert!(text.contains(".header = 0x14u,"), "{text}");
    let other = c11_header("codec_fixed_other");
    assert!(other.contains(".header = 0x01u,"), "{other}");
}

/// Turns red where a C11 value of fixed elements alone is declared with no
/// member (`c11_no_members`), where its decode stops reading the frame, or
/// where a fixed field of an enum is read or written through the enum's
/// conversion and not as its carrier (`fixed_field_as_read`).
#[test]
fn a_c11_codec_of_fixed_elements_alone_holds_a_placeholder_and_names_no_enum_value() {
    let text = c11_header("codec_fixed_sync");
    for present in [
        "    char _reserved;\n} codec_fixed_sync_t;",
        "out->_reserved = 0;",
        "const uint16_t _d_sync = 0xA55A;",
        "const uint8_t _d_mode = 0x2;",
        "    (void)src;\n    (void)ctx;\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [
        format!("if (_d_sync != 0xA55A) {C11_REFUSES}"),
        format!("if (_d_mode != 0x2) {C11_REFUSES}"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in ["_from_underlying(", "_to_underlying(", " sync;", " mode;"] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
}

/// Turns red where `codec_construct_refusal` stops asking
/// `fixed_value_unprinted`, or it answers nothing for C11, for Go, for Kotlin
/// or for Swift: a codec of any of them whose plan the printer does not lower
/// keeps the template's encode, which reads every field off a member of the
/// value, and would write a fixed flag as the value holds it.
#[test]
fn a_codec_whose_plan_is_not_lowered_refuses_its_fixed_value_by_name() {
    // A fixture the Go printer does not lower (a group of a chain's
    // memberships), one flag of its header fixed.
    let marker = (
        "codec_chain_has_marker",
        r#"<sce:flag name="kind" bit="0" width="5"/>"#,
        r#"<sce:flag name="kind" bit="0" width="5" fixed="3"/>"#,
        "header.kind",
    );
    // A fixture the Kotlin printer does not lower (a list on one side of a
    // gate held to a law), a fixed flag added to its carrier.
    let group = (
        "codec_repeat_flag_group",
        r#"<sce:flag name="L" bit="1"/>"#,
        r#"<sce:flag name="L" bit="1"/>
      <sce:flag name="ver" bit="4" width="2" fixed="2"/>"#,
        "head.ver",
    );
    for (lang, options, (name, flag, fixed_flag, element)) in [
        (Language::Go, options(Language::Go), marker),
        (Language::Kotlin, options(Language::Kotlin), group),
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let xml = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
        assert!(
            xml.contains(flag),
            "{name} declares the flag this test fixes or fixes one beside"
        );
        let fixed = xml.replace(flag, fixed_flag);
        let error = sce_build::compile_forge_with_imports(
            &fixed,
            sce_build::DocumentLabel::symmetric(name),
            lang,
            &resources(),
            &options,
        )
        .err()
        .unwrap_or_else(|| panic!("{lang:?} generated a codec it refuses"))
        .error;
        let detail = unsupported(error);
        let named = format!(
            "codec '{name}': the flag '{element}' holds a fixed value (fixed), which has no \
             {lang:?} lowering yet: the {lang:?} printer prints it only from the codec's plan, \
             which uses "
        );
        assert!(
            detail.starts_with(&named) && detail.len() > named.len(),
            "{lang:?}: {detail}"
        );
    }
    // For the C11 and the Swift printer the codec is one of a value neither
    // lowers, not a fixture either may come to lower: a reading in a
    // `float32`, beside a start byte the document fixes. It is refused for the
    // fixed value first, the form named, before the template is asked of the
    // float.
    let measure = codec(
        r#"<sce:field id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>
    <sce:field id="reading" sce:type="float32" sce:byte="1" sce:bit-size="32"/>"#,
    );
    for (lang, form) in [
        (Language::C11, "field 'reading': a `float32` field"),
        (Language::Swift, "field 'reading': a `float32` value"),
    ] {
        let detail = unsupported(refused(&measure, "fixed_frame", lang, &resources()));
        assert_eq!(
            detail,
            format!(
                "codec 'fixed_frame': the field 'start' holds a fixed value (sce:fixed), which \
                 has no {lang:?} lowering yet: the {lang:?} printer prints it only from the \
                 codec's plan, which uses {form}"
            )
        );
    }
}

/// A C11 program over the printed headers of the fixed-value fixtures: what
/// each value's encode writes and what each decode answers, as bytes.
const C11_DRIVER: &str = r#"
#include <stdio.h>
#include <string.h>

#include "codec_fixed.h"
#include "codec_fixed_other.h"
#include "codec_fixed_parent.h"
#include "codec_fixed_sync.h"
#include "codec_fixed_tagged.h"

static int failures = 0;

#define CHECK(cond, what)                                    \
    do {                                                     \
        if (!(cond)) {                                       \
            fprintf(stderr, "FAIL: %s\n", what);             \
            ++failures;                                      \
        }                                                    \
    } while (0)

/* The decode of `codec` answers `status` for the frame `bytes`. */
#define ANSWERS(codec, bytes, status, what)                                      \
    do {                                                                         \
        static codec##_t out_;                                                   \
        memset(&out_, 0, sizeof out_);                                           \
        sce_forge_cursor_t at_ = sce_forge_cursor_init(bytes, sizeof bytes);     \
        CHECK(codec##_decode(&at_, &out_) == (status), what);                    \
    } while (0)

int main(void) {
    /* A streamed layout. Whatever the carrier holds in the bits the document
     * fixes, the encode writes kind 0 and magic 0xA there, and keeps the
     * value's own flag; the fixed VLE follows, of which the value has no
     * member. */
    static const uint8_t held[] = {0x00, 0x3F, 0x20, 0x1F};
    for (size_t i = 0; i < sizeof held; ++i) {
        codec_fixed_t v;
        memset(&v, 0, sizeof v);
        v.header = held[i];
        v.payload = 0x05u;
        const uint8_t frame[] = {(uint8_t)((held[i] & 0x20u) | 0x14u), 0xAC, 0x02, 0x05};
        uint8_t buf[8];
        size_t n = 0;
        CHECK(codec_fixed_encode_to_buf(&v, buf, sizeof buf, &n) == SCE_FORGE_CODEC_OK &&
                  n == sizeof frame && memcmp(buf, frame, n) == 0,
              "codec_fixed writes its fixed flags and its fixed field whatever the value holds");
        codec_fixed_t back;
        memset(&back, 0, sizeof back);
        sce_forge_cursor_t at = sce_forge_cursor_init(frame, sizeof frame);
        CHECK(codec_fixed_decode(&at, &back) == SCE_FORGE_CODEC_OK && back.header == frame[0] &&
                  back.payload == 0x05u && sce_forge_cursor_remaining(&at) == 0,
              "codec_fixed reads the frame it wrote");
    }
    static const uint8_t magic_low[] = {0x16, 0xAC, 0x02, 0x05};
    static const uint8_t magic_high[] = {0x04, 0xAC, 0x02, 0x05};
    static const uint8_t kind_set[] = {0x15, 0xAC, 0x02, 0x05};
    static const uint8_t version_301[] = {0x14, 0xAD, 0x02, 0x05};
    ANSWERS(codec_fixed, magic_low, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "magic 0xB is refused");
    ANSWERS(codec_fixed, magic_high, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "magic 0x2 is refused");
    ANSWERS(codec_fixed, kind_set, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "kind 1 is refused");
    ANSWERS(codec_fixed, version_301, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "version 301 is refused");

    /* A layout whose fields lie at their declared bytes. */
    static const uint8_t other_held[] = {0x00, 0x03, 0x02};
    for (size_t i = 0; i < sizeof other_held; ++i) {
        codec_fixed_other_t v;
        memset(&v, 0, sizeof v);
        v.header = other_held[i];
        v.code = 0x09u;
        const uint8_t frame[] = {(uint8_t)((other_held[i] & 0x02u) | 0x01u), 0xCA, 0xFE, 0x09};
        uint8_t buf[8];
        size_t n = 0;
        CHECK(codec_fixed_other_encode_to_buf(&v, buf, sizeof buf, &n) == SCE_FORGE_CODEC_OK &&
                  n == sizeof frame && memcmp(buf, frame, n) == 0,
              "codec_fixed_other writes its fixed flag and its marker whatever the value holds");
        codec_fixed_other_t back;
        memset(&back, 0, sizeof back);
        sce_forge_cursor_t at = sce_forge_cursor_init(frame, sizeof frame);
        CHECK(codec_fixed_other_decode(&at, &back) == SCE_FORGE_CODEC_OK &&
                  back.header == frame[0] && back.code == 0x09u,
              "codec_fixed_other reads the frame it wrote");
    }
    static const uint8_t marker_low[] = {0x01, 0xCA, 0xFF, 0x09};
    static const uint8_t marker_high[] = {0x01, 0x4A, 0xFE, 0x09};
    static const uint8_t kind_clear[] = {0x00, 0xCA, 0xFE, 0x09};
    ANSWERS(codec_fixed_other, marker_low, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "marker 0xCAFF is refused");
    ANSWERS(codec_fixed_other, marker_high, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "marker 0x4AFE is refused");
    ANSWERS(codec_fixed_other, kind_clear, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "kind 0 is refused");

    /* Every element fixed, one a field of an enum: the value holds no member,
     * and its frame is the document's. */
    static const uint8_t sync[] = {0xA5, 0x5A, 0x02};
    codec_fixed_sync_t s;
    memset(&s, 0, sizeof s);
    uint8_t sync_buf[8];
    size_t sync_n = 0;
    CHECK(codec_fixed_sync_encode_to_buf(&s, sync_buf, sizeof sync_buf, &sync_n) == SCE_FORGE_CODEC_OK &&
              sync_n == sizeof sync && memcmp(sync_buf, sync, sync_n) == 0,
          "codec_fixed_sync writes the frame its document states");
    ANSWERS(codec_fixed_sync, sync, SCE_FORGE_CODEC_OK, "codec_fixed_sync reads its one frame");
    static const uint8_t sync_low[] = {0xA5, 0x5B, 0x02};
    static const uint8_t mode_other[] = {0xA5, 0x5A, 0x03};
    static const uint8_t mode_undeclared[] = {0xA5, 0x5A, 0x10};
    static const uint8_t sync_cut[] = {0xA5, 0x5A};
    ANSWERS(codec_fixed_sync, sync_low, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "sync 0xA55B is refused");
    ANSWERS(codec_fixed_sync, mode_other, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "another variant is refused");
    ANSWERS(codec_fixed_sync, mode_undeclared, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH,
            "a number no variant declares is held to the fixed value");
    ANSWERS(codec_fixed_sync, sync_cut, SCE_FORGE_CODEC_NEED_MORE_BYTES, "a frame cut before mode waits");

    /* A fixed field ahead of a variant: written before the arm's tag, and the
     * frame held to it before the tag is read. */
    static codec_fixed_tagged_t t;
    memset(&t, 0, sizeof t);
    t.body.kind = CODEC_FIXED_TAGGED_BODY_KIND_DEFAULT;
    t.body.default_tag = 0x7Fu;
    t.body.arm.default_body.reason = 0x09u;
    static const uint8_t unknown[] = {0xAC, 0x02, 0x7F, 0x09};
    uint8_t tagged_buf[8];
    size_t tagged_n = 0;
    CHECK(codec_fixed_tagged_encode_to_buf(&t, tagged_buf, sizeof tagged_buf, &tagged_n) == SCE_FORGE_CODEC_OK &&
              tagged_n == sizeof unknown && memcmp(tagged_buf, unknown, tagged_n) == 0,
          "codec_fixed_tagged writes its epoch before the tag its arm holds");
    static const uint8_t opened[] = {0xAC, 0x02, 0x01, 0x01, 0x02};
    static codec_fixed_tagged_t topen;
    memset(&topen, 0, sizeof topen);
    sce_forge_cursor_t tat = sce_forge_cursor_init(opened, sizeof opened);
    CHECK(codec_fixed_tagged_decode(&tat, &topen) == SCE_FORGE_CODEC_OK &&
              topen.body.kind == CODEC_FIXED_TAGGED_BODY_KIND_CODEC_VARIANT_SESSION_OPEN &&
              topen.body.arm.codec_variant_session_open.version == 0x0102u,
          "codec_fixed_tagged reads the arm its tag names after the epoch");
    static const uint8_t epoch_301[] = {0xAD, 0x02, 0x01, 0x01, 0x02};
    static const uint8_t epoch_44[] = {0x2C, 0x02, 0x03};
    ANSWERS(codec_fixed_tagged, epoch_301, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "epoch 301 is refused");
    ANSWERS(codec_fixed_tagged, epoch_44, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH, "epoch 44 is refused");

    /* A peek-byte parent: the arm its first byte names is held to that arm's
     * fixed elements, and the arm's own encode writes the tag. */
    static const uint8_t first[] = {0x14, 0xAC, 0x02, 0x05};
    static const uint8_t second[] = {0x01, 0xCA, 0xFE, 0x09};
    static codec_fixed_parent_t p;
    memset(&p, 0, sizeof p);
    sce_forge_cursor_t pat = sce_forge_cursor_init(first, sizeof first);
    CHECK(codec_fixed_parent_decode(&pat, &p) == SCE_FORGE_CODEC_OK &&
              p.body.kind == CODEC_FIXED_PARENT_BODY_KIND_CODEC_FIXED &&
              p.body.arm.codec_fixed.payload == 0x05u,
          "codec_fixed_parent reads the arm kind 0 names");
    memset(&p, 0, sizeof p);
    pat = sce_forge_cursor_init(second, sizeof second);
    CHECK(codec_fixed_parent_decode(&pat, &p) == SCE_FORGE_CODEC_OK &&
              p.body.kind == CODEC_FIXED_PARENT_BODY_KIND_CODEC_FIXED_OTHER &&
              p.body.arm.codec_fixed_other.code == 0x09u,
          "codec_fixed_parent reads the arm kind 1 names");
    memset(&p, 0, sizeof p);
    p.body.kind = CODEC_FIXED_PARENT_BODY_KIND_CODEC_FIXED_OTHER;
    p.body.arm.codec_fixed_other.code = 0x09u;
    uint8_t parent_buf[8];
    size_t parent_n = 0;
    CHECK(codec_fixed_parent_encode_to_buf(&p, parent_buf, sizeof parent_buf, &parent_n) == SCE_FORGE_CODEC_OK &&
              parent_n == sizeof second && memcmp(parent_buf, second, parent_n) == 0,
          "codec_fixed_parent writes the tag its arm fixes, of a value that states none");
    ANSWERS(codec_fixed_parent, magic_low, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH,
            "the arm kind 0 names refuses another magic");
    ANSWERS(codec_fixed_parent, marker_low, SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH,
            "the arm kind 1 names refuses another marker");

    return failures == 0 ? 0 : 1;
}
"#;

/// A program over the printed headers compiles as C11 with the strictest
/// warnings, each value's encode writes the fixed values whatever the value
/// holds, and each decode refuses a frame that holds another.
///
/// Turns red where a header of a fixed-value fixture stops compiling (a value
/// of fixed elements alone declared with no member, a fixed field read off a
/// member the value lacks), where the C template drops a decode's check, or
/// where the C11 encode writes what its source presents in place of a fixed
/// value.
#[test]
fn a_c11_program_reads_and_writes_frames_of_fixed_values() {
    let dir = tempfile::tempdir().expect("tempdir");
    for name in [
        "enum_session_state",
        "codec_variant_session_open",
        "codec_variant_session_close",
        "codec_fixed",
        "codec_fixed_other",
        "codec_fixed_parent",
        "codec_fixed_sync",
        "codec_fixed_tagged",
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let output = sce_build::compile_forge_file(&path, Language::C11, &[], &c11_options())
            .unwrap_or_else(|e| panic!("{name} generates for C11: {:?}", e.error));
        for (file, text) in output.files {
            std::fs::write(dir.path().join(file), text).expect("write a generated file");
        }
    }
    let driver = dir.path().join("driver.c");
    std::fs::write(&driver, C11_DRIVER).expect("write the driver");
    let binary = dir.path().join("driver");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/c");
    let compiled = std::process::Command::new(&cc)
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(dir.path())
        .arg("-I")
        .arg(backends_c.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends_c.join("runtime/include"))
        .arg(&driver)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C compiler runs");
    assert!(
        compiled.status.success(),
        "the driver compiles against the printed headers:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = std::process::Command::new(&binary)
        .output()
        .expect("the driver runs");
    assert!(
        run.status.success(),
        "the driver's checks hold:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The C++ header the codec fixture `name` generates.
fn cpp_header(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Cpp, &[], &options(Language::Cpp))
        .unwrap_or_else(|e| panic!("{name} generates for C++: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.h"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{name}.h`"))
}

/// The statement a C++ decode refuses a frame that holds another value with.
const CPP_REFUSES: &str = "return ::SCE::Forge::CodecError::FixedValueMismatch;";

/// Turns red where `derived_number` of the C++ printer leaves a fixed field an
/// element the value presents, or `build_flag_ctx` gives a fixed flag an
/// accessor.
#[test]
fn no_element_of_a_cpp_value_holds_a_fixed_element() {
    let text = cpp_header("codec_fixed");
    for absent in [
        "detail_version",
        " version() const",
        " kind() const noexcept",
        " magic() const noexcept",
        "set_kind(",
        "set_magic(",
        "wire_version(",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its elements: the carrier, the flag that is
    // its own, and the field after the fixed one.
    for present in [
        "CodecFixed(uint8_t header, uint8_t payload)",
        "detail_header",
        "detail_payload",
        " ack() const noexcept",
        "set_ack(",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = cpp_header("codec_fixed_other");
    for absent in [
        "detail_marker",
        " marker() const",
        " kind() const noexcept",
        "set_kind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    assert!(
        other.contains("CodecFixedOther(uint8_t header, uint8_t code)"),
        "{other}"
    );
}

/// Turns red where the C++ template drops `fixed_check` after a read, the
/// generator binds the check to another local than the read binds, or
/// `fixed_check_stmt` compares another mask or value. The three shapes of a
/// decode each hold one: a streamed layout, a layout at declared bytes and the
/// fields ahead of a variant.
#[test]
fn a_cpp_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value.
    let text = cpp_header("codec_fixed");
    for held in [
        format!("if ((header & 0x1F) != 0x14) {CPP_REFUSES}"),
        format!("if (version != 0x12C) {CPP_REFUSES}"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = cpp_header("codec_fixed_other");
    for held in [
        format!("if ((header & 0x1) != 0x1) {CPP_REFUSES}"),
        format!("if (marker != 0xCAFE) {CPP_REFUSES}"),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = cpp_header("codec_fixed_tagged");
    let held = format!("if (epoch != 0x12C) {CPP_REFUSES}");
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains("detail_epoch"), "{tagged}");
}

/// Turns red where the C++ encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in the printer's encode), or
/// stops folding a fixed flag into its carrier over the bits the source
/// presents (the arm of a flag).
#[test]
fn a_cpp_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = cpp_header("codec_fixed");
    for written in [
        "const uint16_t _d_version = 0x12C;",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "_f_header = (_f_header & ~0x1ull) | 0x0ull;",
        "_f_header = (_f_header & ~0x1Eull) | (0xAull << 1);",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = cpp_header("codec_fixed_other");
    for written in [
        "const uint16_t _d_marker = 0xCAFE;",
        "_f_header = (_f_header & ~0x1ull) | 0x1ull;",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = cpp_header("codec_fixed_tagged");
    assert!(
        tagged.contains("const uint16_t _d_epoch = 0x12C;"),
        "{tagged}"
    );
}

/// Turns red where a C++ value made by default leaves a carrier's fixed bits
/// clear (the member's initializer in the printer, which asks a flag's
/// constant): it would not be the value a decode of its own frame reads.
#[test]
fn a_cpp_default_holds_the_bits_the_document_fixes() {
    let text = cpp_header("codec_fixed");
    assert!(text.contains("uint8_t header_{0x14u};"), "{text}");
    let other = cpp_header("codec_fixed_other");
    assert!(other.contains("uint8_t header_{0x01u};"), "{other}");
}

/// Turns red where a fixed field of an enum is read through the enum's
/// conversion and not as its carrier (`fixed_field_as_read`), or where a C++
/// value of fixed elements alone presents one.
#[test]
fn a_cpp_codec_of_fixed_elements_alone_presents_no_element_and_names_no_enum_value() {
    let text = cpp_header("codec_fixed_sync");
    for present in [
        "struct is_source<S, void> : std::true_type {};",
        "const uint16_t _d_sync = 0xA55A;",
        "const uint8_t _d_mode = 0x2;",
        "uint8_t mode = ",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [
        format!("if (sync != 0xA55A) {CPP_REFUSES}"),
        format!("if (mode != 0x2) {CPP_REFUSES}"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in [
        "from_underlying(",
        "to_underlying(",
        "detail_sync",
        "detail_mode",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
}

/// A C++ program over the printed headers of the fixed-value fixtures: what
/// each value's encode writes and what each decode answers.
const CPP_DRIVER: &str = r#"
#include "codec_fixed.h"
#include "codec_fixed_other.h"
#include "codec_fixed_parent.h"
#include "codec_fixed_sync.h"
#include "codec_fixed_tagged.h"

#include <cstdint>
#include <cstdio>
#include <vector>

namespace {

using Fixed = ::SCE::Generated::CodecFixed::CodecFixed;
using Other = ::SCE::Generated::CodecFixedOther::CodecFixedOther;
using Parent = ::SCE::Generated::CodecFixedParent::CodecFixedParent;
using Sync = ::SCE::Generated::CodecFixedSync::CodecFixedSync;
using Tagged = ::SCE::Generated::CodecFixedTagged::CodecFixedTagged;
using Frame = std::vector<std::uint8_t>;

int failures = 0;

void check(bool held, const char* what) {
    if (!held) {
        std::printf("FAIL: %s\n", what);
        ++failures;
    }
}

// The bytes the encode of `value` writes.
template <class V>
Frame written(const V& value) {
    Frame out;
    ::SCE::Forge::VectorSink sink(out);
    check(!value.encode(sink).has_value(), "a value of the codec encodes");
    return out;
}

// Whether the decode of `V` refuses `frame` for a fixed value it does not hold.
template <class V>
bool mismatches(const Frame& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<V> decoded = V::decode(cursor);
    return !decoded.has_value() && decoded.error() == ::SCE::Forge::CodecError::FixedValueMismatch;
}

// Whether the decode of `V` reads `frame` whole and its value encodes to it.
template <class V>
bool round_trips(const Frame& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    const ::SCE::Forge::Decoded<V> decoded = V::decode(cursor);
    return decoded.has_value() && cursor.remaining() == 0 && written(*decoded) == frame;
}

}  // namespace

int main() {
    // A streamed layout. Whatever the carrier holds in the bits the document
    // fixes, the encode writes kind 0 and magic 0xA there, and keeps the
    // value's own flag; the fixed VLE follows, of which the value presents no
    // element.
    const std::uint8_t held[] = {0x00, 0x3F, 0x20, 0x1F};
    for (const std::uint8_t header : held) {
        const Fixed value(header, 0x05);
        const Frame frame = {static_cast<std::uint8_t>((header & 0x20) | 0x14), 0xAC, 0x02, 0x05};
        check(written(value) == frame,
              "codec_fixed writes its fixed flags and its fixed field whatever the value holds");
        ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
        const ::SCE::Forge::Decoded<Fixed> back = Fixed::decode(cursor);
        check(back.has_value() && back->header() == frame[0] && back->payload() == 0x05,
              "codec_fixed reads the frame it wrote");
    }
    check(written(Fixed{}) == Frame({0x14, 0xAC, 0x02, 0x00}),
          "a codec_fixed made by default holds the fixed bits");
    check(mismatches<Fixed>({0x16, 0xAC, 0x02, 0x05}), "magic 0xB is refused");
    check(mismatches<Fixed>({0x04, 0xAC, 0x02, 0x05}), "magic 0x2 is refused");
    check(mismatches<Fixed>({0x15, 0xAC, 0x02, 0x05}), "kind 1 is refused");
    check(mismatches<Fixed>({0x14, 0xAD, 0x02, 0x05}), "version 301 is refused");

    // A layout whose fields lie at their declared bytes.
    const std::uint8_t other_held[] = {0x00, 0x03, 0x02};
    for (const std::uint8_t header : other_held) {
        const Other value(header, 0x09);
        const Frame frame = {static_cast<std::uint8_t>((header & 0x02) | 0x01), 0xCA, 0xFE, 0x09};
        check(written(value) == frame,
              "codec_fixed_other writes its fixed flag and its marker whatever the value holds");
        check(round_trips<Other>(frame), "codec_fixed_other reads the frame it wrote");
    }
    check(mismatches<Other>({0x01, 0xCA, 0xFF, 0x09}), "marker 0xCAFF is refused");
    check(mismatches<Other>({0x01, 0x4A, 0xFE, 0x09}), "marker 0x4AFE is refused");
    check(mismatches<Other>({0x00, 0xCA, 0xFE, 0x09}), "kind 0 is refused");

    // Every element fixed, one a field of an enum: the value presents no
    // element, and its frame is the document's.
    check(written(Sync{}) == Frame({0xA5, 0x5A, 0x02}),
          "codec_fixed_sync writes the frame its document states");
    check(round_trips<Sync>({0xA5, 0x5A, 0x02}), "codec_fixed_sync reads its one frame");
    check(mismatches<Sync>({0xA5, 0x5B, 0x02}), "sync 0xA55B is refused");
    check(mismatches<Sync>({0xA5, 0x5A, 0x03}), "another variant is refused");
    check(mismatches<Sync>({0xA5, 0x5A, 0x10}),
          "a number no variant declares is held to the fixed value");

    // A fixed field ahead of a variant: the frame is held to it before the
    // tag is read, and it is written before the arm's tag.
    check(round_trips<Tagged>({0xAC, 0x02, 0x01, 0x01, 0x02}),
          "codec_fixed_tagged reads and writes its epoch before a named arm");
    check(round_trips<Tagged>({0xAC, 0x02, 0x7F, 0x09}),
          "codec_fixed_tagged reads and writes its epoch before the catch-all");
    check(mismatches<Tagged>({0xAD, 0x02, 0x01, 0x01, 0x02}), "epoch 301 is refused");
    check(mismatches<Tagged>({0x2C, 0x02, 0x03}), "epoch 44 is refused");

    // A peek-byte parent: the arm its first byte names is held to that arm's
    // fixed elements, and the arm's own encode writes the tag.
    check(round_trips<Parent>({0x14, 0xAC, 0x02, 0x05}),
          "codec_fixed_parent reads and writes the arm kind 0 names");
    check(round_trips<Parent>({0x01, 0xCA, 0xFE, 0x09}),
          "codec_fixed_parent reads and writes the arm kind 1 names");
    check(mismatches<Parent>({0x16, 0xAC, 0x02, 0x05}),
          "the arm kind 0 names refuses another magic");
    check(mismatches<Parent>({0x01, 0xCA, 0xFF, 0x09}),
          "the arm kind 1 names refuses another marker");

    return failures == 0 ? 0 : 1;
}
"#;

/// A program over the printed headers compiles as C++17 with the strictest
/// warnings, each value's encode writes the fixed values whatever the value
/// holds, and each decode refuses a frame that holds another.
///
/// Turns red where a header of a fixed-value fixture stops compiling (a fixed
/// field read off an element the value lacks, a fixed field of an enum bound
/// to a local of the enum's type), where the C++ template drops a decode's
/// check, or where the C++ encode writes what its source presents in place of
/// a fixed value.
#[test]
fn a_cpp_program_reads_and_writes_frames_of_fixed_values() {
    let Some(gxx) = sce_build::toolchain::require_or_skip(
        "g++",
        "compile and run a C++ program over the codecs of fixed values",
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    for name in [
        "enum_session_state",
        "codec_variant_session_open",
        "codec_variant_session_close",
        "codec_fixed",
        "codec_fixed_other",
        "codec_fixed_parent",
        "codec_fixed_sync",
        "codec_fixed_tagged",
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let output =
            sce_build::compile_forge_file(&path, Language::Cpp, &[], &options(Language::Cpp))
                .unwrap_or_else(|e| panic!("{name} generates for C++: {:?}", e.error));
        for (file, text) in output.files {
            std::fs::write(dir.path().join(file), text).expect("write a generated file");
        }
    }
    let driver = dir.path().join("driver.cpp");
    std::fs::write(&driver, CPP_DRIVER).expect("write the driver");
    let binary = dir.path().join("driver");
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/cpp/forge-runtime/include");
    let compiled = std::process::Command::new(gxx)
        .args(["-std=c++17", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(dir.path())
        .arg("-I")
        .arg(runtime)
        .arg(&driver)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C++ compiler runs");
    assert!(
        compiled.status.success(),
        "the driver compiles against the printed headers:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = std::process::Command::new(&binary)
        .output()
        .expect("the driver runs");
    assert!(
        run.status.success(),
        "the driver's checks hold:\n{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The Go file a document named `name` generates as its own, its imports read
/// from the resources.
fn go_of_document(name: &str, xml: &str) -> String {
    sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric(name),
        Language::Go,
        &resources(),
        &options(Language::Go),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Go: {:?}", e.error))
    .files
    .into_iter()
    .find(|(file, _)| *file == sce_build::go_file_name::go_file_name(name, ""))
    .map(|(_, text)| text)
    .unwrap_or_else(|| panic!("{name} generates a Go file of its own"))
}

/// The Go file the codec fixture `name` generates.
fn go_file(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    let xml = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    go_of_document(name, &xml)
}

/// The statement a Go decode holds a frame to a fixed value by: it refuses
/// one in which `differs` holds.
fn go_held(differs: &str) -> String {
    format!("\tif {differs} {{\n\t\treturn nil, codec.ErrFixedValueMismatch\n\t}}\n")
}

/// Turns red where `derived_fields` of the Go printer leaves a fixed field an
/// element the value presents, or `build_flag_ctx` gives a fixed flag an
/// accessor.
#[test]
fn no_element_of_a_go_value_holds_a_fixed_element() {
    let text = go_file("codec_fixed");
    for absent in [
        "\tversion uint16\n",
        "\tVersion() uint16\n",
        "func (s *CodecFixed) Kind()",
        "func (s *CodecFixed) Magic()",
        "SetKind(",
        "SetMagic(",
        "WireVersion(",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its elements: the carrier, the flag that is
    // its own, and the field after the fixed one.
    for present in [
        "func MakeCodecFixed(header uint8, payload uint8) CodecFixed {\n",
        "\tHeader() uint8\n\tPayload() uint8\n}",
        "func (s *CodecFixed) Ack() bool {\n",
        "func (s *CodecFixed) SetAck(v bool) {\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = go_file("codec_fixed_other");
    for absent in [
        "\tmarker uint16\n",
        "\tMarker() uint16\n",
        "func (s *CodecFixedOther) Kind()",
        "SetKind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    assert!(
        other.contains("func MakeCodecFixedOther(header uint8, code uint8) CodecFixedOther {\n"),
        "{other}"
    );
}

/// Turns red where the Go template drops `fixed_check` after a read, the
/// generator binds the check to another local than the read binds, or
/// `fixed_check_stmt` compares another mask or value. The three shapes of a
/// decode each hold one: a streamed layout, a layout at declared bytes and the
/// fields ahead of a variant.
#[test]
fn a_go_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value.
    let text = go_file("codec_fixed");
    for held in [
        go_held("(Header & 0x1F) != 0x14"),
        go_held("Version != 0x12C"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = go_file("codec_fixed_other");
    for held in [
        go_held("(Header & 0x1) != 0x1"),
        go_held("Marker != 0xCAFE"),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = go_file("codec_fixed_tagged");
    let held = go_held("Epoch != 0x12C");
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains("\tEpoch() uint16\n"), "{tagged}");
}

/// Turns red where the Go encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in `encode_source`), or
/// stops folding a fixed flag into its carrier over the bits the source
/// presents (the arm of a flag).
#[test]
fn a_go_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = go_file("codec_fixed");
    for written in [
        "\t_dVersion := uint16(0x12C)\n",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "\t_cHeader = (_cHeader &^ 0x1) | (uint8(0x0 & 0x1) << 0)\n",
        "\t_cHeader = (_cHeader &^ 0x1E) | (uint8(0xA & 0xF) << 1)\n",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = go_file("codec_fixed_other");
    for written in [
        "\t_dMarker := uint16(0xCAFE)\n",
        "\t_cHeader = (_cHeader &^ 0x1) | (uint8(0x1 & 0x1) << 0)\n",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = go_file("codec_fixed_tagged");
    assert!(tagged.contains("\t_dEpoch := uint16(0x12C)\n"), "{tagged}");
}

/// Turns red where a Go value made by its constructor of defaults leaves a
/// carrier's fixed bits clear (`flag_default_carrier_value`, which asks a
/// flag's constant), where the codec that fixes a flag prints no such
/// constructor (`has_flag_default`), or where a parent makes the arm it holds
/// by default without it (`codec_emits_default_ctor`).
#[test]
fn a_go_default_holds_the_bits_the_document_fixes() {
    let text = go_file("codec_fixed");
    assert!(
        text.contains(
            "func NewCodecFixed() *CodecFixed {\n\treturn &CodecFixed{\n\t\theader: uint8(0x14),\n"
        ),
        "{text}"
    );
    let other = go_file("codec_fixed_other");
    assert!(
        other.contains(
            "func NewCodecFixedOther() *CodecFixedOther {\n\treturn &CodecFixedOther{\n\t\theader: uint8(0x01),\n"
        ),
        "{other}"
    );
    let parent = go_file("codec_fixed_parent");
    for made in [
        "codec_fixed.NewCodecFixed()",
        "codec_fixed_other.NewCodecFixedOther()",
    ] {
        assert!(parent.contains(made), "{made:?} is not in:\n{parent}");
    }
}

/// Turns red where a fixed field of an enum is read through the enum's
/// conversion and not as its carrier (`fixed_field_as_read`), where the file
/// imports the enum it names nowhere (`enum_import_unnamed`), which Go
/// refuses to compile, or where a Go value of fixed elements alone presents
/// one.
#[test]
fn a_go_codec_of_fixed_elements_alone_presents_no_element_and_names_no_enum() {
    let text = go_file("codec_fixed_sync");
    for present in [
        "type CodecFixedSyncSource interface {\n}",
        "func MakeCodecFixedSync() CodecFixedSync {\n\treturn CodecFixedSync{}\n}\n",
        "\t_dSync := uint16(0xA55A)\n",
        "\t_dMode := uint8(0x2)\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [go_held("Sync != 0xA55A"), go_held("Mode != 0x2")] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in [
        "enum_session_state",
        "ToUnderlying(",
        "ErrUndeclaredEnumValue",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // A codec that holds a value of the enum still names it.
    let named = go_file("codec_group_enum");
    assert!(named.contains("enum_session_state"), "{named}");
}

/// A flag the document fixes in a carrier a counted body is handed a flag of
/// is folded into the carrier the value answers as the frame carries it, as
/// the encode folds it, so the body's length is counted of the frame's bits.
///
/// Turns red where `wire_carrier` of the Go printer stops folding a
/// `Derive::Fixed` flag, or `folded_carriers` stops naming its carrier.
#[test]
fn a_go_value_answers_a_carrier_with_its_fixed_flag_as_the_frame_carries_it() {
    let name = "go_counted_body_beside_a_fixed_flag";
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="{name}">
  <sce:import src="codec_chain_handed_entry.scxml" kind="codec" as="codec_chain_handed_entry">
    <sce:flag-bind input="after_marker" source="flags.marked"/>
  </sce:import>
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="marked" bit="0"/>
      <sce:flag name="ver" bit="4" width="2" fixed="2"/>
    </sce:flags>
    <sce:field id="size" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:embed id="entry" type="codec_chain_handed_entry" sce:byte="2"
               sce:length-from="size"/>
  </datamodel>
</scxml>
"#
    );
    let text = go_of_document(name, &document);
    for present in [
        // The encode folds the fixed flag before it counts the body.
        "\t_cFlags = (_cFlags &^ 0x30) | (uint8(0x2 & 0x3) << 4)\n",
        // The value's own answer of the carrier folds it too.
        "func (s *GoCountedBodyBesideAFixedFlag) WireFlags() uint8 {\n",
        "\t_c = (_c &^ 0x30) | (uint8(0x2 & 0x3) << 4)\n\treturn _c\n}\n",
        "byte((s.WireFlags() >> 0) & 0x1))",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    let held = go_held("(Flags & 0x30) != 0x20");
    assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    assert!(
        !text.contains("func (s *GoCountedBodyBesideAFixedFlag) Ver()"),
        "{text}"
    );
}

/// A Go program over the generated packages of the fixed-value fixtures:
/// what each value's encode writes and what each decode answers.
const GO_DRIVER: &str = r#"// What each value's encode writes and what each decode answers, over the
// generated packages of the fixed-value fixtures.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"

	"github.com/newmassrael/sce-forge-runtime/codec"

	"example.com/generated/codec_fixed"
	"example.com/generated/codec_fixed_other"
	"example.com/generated/codec_fixed_parent"
	"example.com/generated/codec_fixed_sync"
	"example.com/generated/codec_fixed_tagged"
)

var failed bool

func check(held bool, what string) {
	if !held {
		fmt.Println("FAIL: " + what)
		failed = true
	}
}

// value is what every generated codec's value is: it encodes itself.
type value interface {
	Encode(w codec.SceSink) error
}

// written is the bytes the encode of v writes.
func written(v value) []byte {
	var out []byte
	check(v.Encode(codec.NewBytesSink(&out)) == nil, "a value of the codec encodes")
	return out
}

// mismatches says whether read refuses frame for a fixed value it does not
// hold.
func mismatches[V value](read func(*codec.SceCursor) (V, error), frame []byte) bool {
	cursor := codec.NewSceCursor(frame)
	_, err := read(&cursor)
	return errors.Is(err, codec.ErrFixedValueMismatch)
}

// roundTrips says whether read reads frame whole and its value encodes to it.
func roundTrips[V value](read func(*codec.SceCursor) (V, error), frame []byte) bool {
	cursor := codec.NewSceCursor(frame)
	v, err := read(&cursor)
	if err != nil {
		return false
	}
	return cursor.Remaining() == 0 && bytes.Equal(written(v), frame)
}

func main() {
	// A streamed layout. Whatever the carrier holds in the bits the document
	// fixes, the encode writes kind 0 and magic 0xA there, and keeps the
	// value's own flag; the fixed VLE follows, of which the value presents no
	// element.
	for _, header := range []uint8{0x00, 0x3F, 0x20, 0x1F} {
		made := codec_fixed.MakeCodecFixed(header, 0x05)
		frame := []byte{(header & 0x20) | 0x14, 0xAC, 0x02, 0x05}
		check(bytes.Equal(written(&made), frame),
			"codec_fixed writes its fixed flags and its fixed field whatever the value holds")
		cursor := codec.NewSceCursor(frame)
		back, err := codec_fixed.DecodeCodecFixed(&cursor)
		check(err == nil && back.Header() == frame[0] && back.Payload() == 0x05,
			"codec_fixed reads the frame it wrote")
	}
	check(codec_fixed.NewCodecFixed().Header() == 0x14,
		"a codec_fixed made by default presents the fixed bits")
	check(bytes.Equal(written(codec_fixed.NewCodecFixed()), []byte{0x14, 0xAC, 0x02, 0x00}),
		"a codec_fixed made by default writes the fixed bits")
	var zero codec_fixed.CodecFixed
	check(bytes.Equal(written(&zero), []byte{0x14, 0xAC, 0x02, 0x00}),
		"the zero value of codec_fixed writes the fixed bits")
	check(mismatches(codec_fixed.DecodeCodecFixed, []byte{0x16, 0xAC, 0x02, 0x05}), "magic 0xB is refused")
	check(mismatches(codec_fixed.DecodeCodecFixed, []byte{0x04, 0xAC, 0x02, 0x05}), "magic 0x2 is refused")
	check(mismatches(codec_fixed.DecodeCodecFixed, []byte{0x15, 0xAC, 0x02, 0x05}), "kind 1 is refused")
	check(mismatches(codec_fixed.DecodeCodecFixed, []byte{0x14, 0xAD, 0x02, 0x05}), "version 301 is refused")

	// A layout whose fields lie at their declared bytes.
	for _, header := range []uint8{0x00, 0x03, 0x02} {
		made := codec_fixed_other.MakeCodecFixedOther(header, 0x09)
		frame := []byte{(header & 0x02) | 0x01, 0xCA, 0xFE, 0x09}
		check(bytes.Equal(written(&made), frame),
			"codec_fixed_other writes its fixed flag and its marker whatever the value holds")
		check(roundTrips(codec_fixed_other.DecodeCodecFixedOther, frame),
			"codec_fixed_other reads the frame it wrote")
	}
	check(mismatches(codec_fixed_other.DecodeCodecFixedOther, []byte{0x01, 0xCA, 0xFF, 0x09}),
		"marker 0xCAFF is refused")
	check(mismatches(codec_fixed_other.DecodeCodecFixedOther, []byte{0x01, 0x4A, 0xFE, 0x09}),
		"marker 0x4AFE is refused")
	check(mismatches(codec_fixed_other.DecodeCodecFixedOther, []byte{0x00, 0xCA, 0xFE, 0x09}),
		"kind 0 is refused")

	// Every element fixed, one a field of an enum: the value presents no
	// element, and its frame is the document's.
	sync := codec_fixed_sync.MakeCodecFixedSync()
	check(bytes.Equal(written(&sync), []byte{0xA5, 0x5A, 0x02}),
		"codec_fixed_sync writes the frame its document states")
	check(roundTrips(codec_fixed_sync.DecodeCodecFixedSync, []byte{0xA5, 0x5A, 0x02}),
		"codec_fixed_sync reads its one frame")
	check(mismatches(codec_fixed_sync.DecodeCodecFixedSync, []byte{0xA5, 0x5B, 0x02}),
		"sync 0xA55B is refused")
	check(mismatches(codec_fixed_sync.DecodeCodecFixedSync, []byte{0xA5, 0x5A, 0x03}),
		"another variant is refused")
	check(mismatches(codec_fixed_sync.DecodeCodecFixedSync, []byte{0xA5, 0x5A, 0x10}),
		"a number no variant declares is held to the fixed value")

	// A fixed field ahead of a variant: the frame is held to it before the
	// tag is read, and it is written before the arm's tag.
	check(roundTrips(codec_fixed_tagged.DecodeCodecFixedTagged, []byte{0xAC, 0x02, 0x01, 0x01, 0x02}),
		"codec_fixed_tagged reads and writes its epoch before a named arm")
	check(roundTrips(codec_fixed_tagged.DecodeCodecFixedTagged, []byte{0xAC, 0x02, 0x7F, 0x09}),
		"codec_fixed_tagged reads and writes its epoch before the catch-all")
	check(mismatches(codec_fixed_tagged.DecodeCodecFixedTagged, []byte{0xAD, 0x02, 0x01, 0x01, 0x02}),
		"epoch 301 is refused")
	check(mismatches(codec_fixed_tagged.DecodeCodecFixedTagged, []byte{0x2C, 0x02, 0x03}),
		"epoch 44 is refused")

	// A peek-byte parent: the arm its first byte names is held to that arm's
	// fixed elements, and the arm's own encode writes the tag.
	check(roundTrips(codec_fixed_parent.DecodeCodecFixedParent, []byte{0x14, 0xAC, 0x02, 0x05}),
		"codec_fixed_parent reads and writes the arm kind 0 names")
	check(roundTrips(codec_fixed_parent.DecodeCodecFixedParent, []byte{0x01, 0xCA, 0xFE, 0x09}),
		"codec_fixed_parent reads and writes the arm kind 1 names")
	check(mismatches(codec_fixed_parent.DecodeCodecFixedParent, []byte{0x16, 0xAC, 0x02, 0x05}),
		"the arm kind 0 names refuses another magic")
	check(mismatches(codec_fixed_parent.DecodeCodecFixedParent, []byte{0x01, 0xCA, 0xFF, 0x09}),
		"the arm kind 1 names refuses another marker")

	if failed {
		os.Exit(1)
	}
}
"#;

/// A program over the generated packages passes `go vet` and runs: each
/// value's encode writes the fixed values whatever the value holds, the zero
/// value's among them, and each decode refuses a frame that holds another.
///
/// Turns red where a file of a fixed-value fixture stops compiling (a local
/// the decode binds and nothing reads, an import of an enum the file no
/// longer names, a fixed field read off an element the value lacks), where
/// the Go template drops a decode's check, or where the Go encode writes what
/// its source presents in place of a fixed value.
#[test]
fn a_go_program_reads_and_writes_frames_of_fixed_values() {
    let Some(go) = sce_build::toolchain::require_or_skip(
        "go",
        "build and run a Go program over the codecs of fixed values",
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    for name in [
        "codec_variant_session_open",
        "codec_variant_session_close",
        "codec_fixed",
        "codec_fixed_other",
        "codec_fixed_parent",
        "codec_fixed_sync",
        "codec_fixed_tagged",
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let output =
            sce_build::compile_forge_file(&path, Language::Go, &[], &options(Language::Go))
                .unwrap_or_else(|e| panic!("{name} generates for Go: {:?}", e.error));
        // A Go file is in a directory of its own, named by its package.
        for (file, text) in output.files {
            let path = std::path::Path::new(&file);
            if path.extension().and_then(|e| e.to_str()) != Some("go") {
                continue;
            }
            let package = dir
                .path()
                .join(path.file_stem().expect("a Go file has a stem"));
            std::fs::create_dir_all(&package).expect("make a package directory");
            std::fs::write(
                package.join(path.file_name().expect("a generated file has a name")),
                text,
            )
            .expect("write a generated file");
        }
    }
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/go/forge-runtime")
        .canonicalize()
        .expect("the Go runtime is in the tree");
    std::fs::write(
        dir.path().join("go.mod"),
        format!(
            "module example.com/generated\n\n\
             go 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            runtime.display()
        ),
    )
    .expect("write go.mod");
    std::fs::write(dir.path().join("main.go"), GO_DRIVER).expect("write the driver");
    for (arguments, what) in [
        (
            ["vet", "./..."],
            "go vet passes the generated packages and the driver",
        ),
        (["run", "."], "the driver's checks hold"),
    ] {
        let ran = std::process::Command::new(&go)
            .args(arguments)
            .current_dir(dir.path())
            .output()
            .expect("the go tool runs");
        assert!(
            ran.status.success(),
            "{what}:\n{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// The Kotlin file the codec fixture `name` generates: the one that declares its
/// class.
fn kotlin_file(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Kotlin, &[], &options(Language::Kotlin))
        .unwrap_or_else(|e| panic!("{name} generates for Kotlin: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| file.ends_with(".kt") && !file.ends_with("TestVectors.kt"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates a Kotlin file"))
}

/// The statement a Kotlin decode holds a frame to a fixed value by: it
/// refuses one in which `differs` holds.
fn kotlin_held(differs: &str) -> String {
    format!("            if ({differs}) return Decoded.Refused(CodecError.FixedValueMismatch)\n")
}

/// Turns red where `derived_fields` of the Kotlin printer leaves a fixed field
/// an element the value presents, or `build_flag_ctx` gives a fixed flag an
/// accessor.
#[test]
fn no_property_of_a_kotlin_value_holds_a_fixed_element() {
    let text = kotlin_file("codec_fixed");
    for absent in [
        "val version: UShort",
        "var version: UShort",
        "fun kind()",
        "fun magic()",
        "fun setKind(",
        "fun setMagic(",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its properties: the carrier, the flag that
    // is its own, and the field after the fixed one.
    for present in [
        "interface CodecFixedSource {\n    val header: UByte\n    val payload: UByte\n}",
        "    fun ack(): Boolean = ",
        "    fun setAck(v: Boolean) {\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = kotlin_file("codec_fixed_other");
    for absent in [
        "val marker: UShort",
        "var marker: UShort",
        "fun kind()",
        "fun setKind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    let presented =
        "interface CodecFixedOtherSource {\n    val header: UByte\n    val code: UByte\n}";
    assert!(other.contains(presented), "{other}");
}

/// Turns red where the Kotlin template drops `fixed_check` after a read, the
/// generator binds the check to another local than the read binds, or
/// `fixed_check_stmt` compares another mask or value, or compares a local of
/// a narrow unsigned type with a literal of another. The three shapes of a
/// decode each hold one: a streamed layout, a layout at declared bytes and the
/// fields ahead of a variant.
#[test]
fn a_kotlin_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value.
    let text = kotlin_file("codec_fixed");
    for held in [
        kotlin_held("(header.toULong() and 0x1FuL) != 0x14uL"),
        kotlin_held("version.toULong() != 0x12CuL"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = kotlin_file("codec_fixed_other");
    for held in [
        kotlin_held("(header.toULong() and 0x1uL) != 0x1uL"),
        kotlin_held("marker.toULong() != 0xCAFEuL"),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = kotlin_file("codec_fixed_tagged");
    let held = kotlin_held("epoch.toULong() != 0x12CuL");
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains("val epoch: UShort"), "{tagged}");
}

/// Turns red where the Kotlin encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in `encode_source`), or
/// stops folding a fixed flag into its carrier over the bits the source
/// presents (the arm of a flag).
#[test]
fn a_kotlin_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = kotlin_file("codec_fixed");
    for written in [
        "            val _d_version = 0x12Cu.toUShort()\n",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "            _u_header = (_u_header and 0x1u.inv()) or ((0x0uL and 0x1uL).toUInt() shl 0)\n",
        "            _u_header = (_u_header and 0x1Eu.inv()) or ((0xAuL and 0xFuL).toUInt() shl 1)\n",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = kotlin_file("codec_fixed_other");
    for written in [
        "            val _d_marker = 0xCAFEu.toUShort()\n",
        "            _u_header = (_u_header and 0x1u.inv()) or ((0x1uL and 0x1uL).toUInt() shl 0)\n",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = kotlin_file("codec_fixed_tagged");
    assert!(
        tagged.contains("            val _d_epoch = 0x12Cu.toUShort()\n"),
        "{tagged}"
    );
}

/// Turns red where a Kotlin value made by default leaves a carrier's fixed
/// bits clear (`flag_default_carrier_value`, which asks a flag's constant).
#[test]
fn a_kotlin_default_holds_the_bits_the_document_fixes() {
    let text = kotlin_file("codec_fixed");
    let made = "    override var header: UByte = 0x14.toUByte(),\n";
    assert!(text.contains(made), "{made:?} is not in:\n{text}");
    let other = kotlin_file("codec_fixed_other");
    let made = "    override var header: UByte = 0x01.toUByte(),\n";
    assert!(other.contains(made), "{made:?} is not in:\n{other}");
}

/// Turns red where a fixed field of an enum is read through the enum's
/// conversion and not as its carrier (`fixed_field_as_read`), where the file
/// imports the enum it names nowhere (`enum_import_unnamed`), or where a Kotlin
/// value of fixed elements alone is declared a data class, which Kotlin
/// refuses of a class of no property (`kotlin_source.no_properties`).
#[test]
fn a_kotlin_codec_of_fixed_elements_alone_is_a_class_of_no_property_and_names_no_enum() {
    let text = kotlin_file("codec_fixed_sync");
    for present in [
        "interface CodecFixedSyncSource\n",
        "class CodecFixedSync : CodecFixedSyncSource {\n    \
         override fun equals(other: Any?): Boolean = other is CodecFixedSync\n",
        "            val _d_sync = 0xA55Au.toUShort()\n",
        "            val _d_mode = 0x2u.toUByte()\n",
        "            return Decoded.Ok(\n                CodecFixedSync(\n                )\n            )\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [
        kotlin_held("sync.toULong() != 0xA55AuL"),
        kotlin_held("mode.toULong() != 0x2uL"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in [
        "enum_session_state",
        "data class CodecFixedSync(",
        "CodecError.UndeclaredEnumValue",
        "fromUnderlying(",
        "toUnderlying()",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // A codec that holds a value of the enum still names it.
    let named = kotlin_file("codec_enum_fields");
    assert!(named.contains("enum_session_state"), "{named}");
}

/// A Kotlin program over the generated classes of the fixed-value fixtures:
/// what each value's encode writes and what each decode answers.
const KOTLIN_DRIVER: &str = r#"// What each value's encode writes and what each decode answers, over the
// generated classes of the fixed-value fixtures.
import com.sce.forge.runtime.CodecError
import com.sce.forge.runtime.Decoded
import com.sce.forge.runtime.MutableListSink
import com.sce.forge.runtime.SceCursor
import com.sce.forge.runtime.SceSink
import com.sce.generated.codec_fixed.CodecFixed
import com.sce.generated.codec_fixed.CodecFixedSource
import com.sce.generated.codec_fixed_other.CodecFixedOther
import com.sce.generated.codec_fixed_parent.CodecFixedParent
import com.sce.generated.codec_fixed_sync.CodecFixedSync
import com.sce.generated.codec_fixed_tagged.CodecFixedTagged
import kotlin.system.exitProcess

var failed = false

fun hold(held: Boolean, what: String) {
    if (!held) {
        println("FAIL: $what")
        failed = true
    }
}

// The bytes `numbers` name.
fun bytes(vararg numbers: Int): ByteArray = ByteArray(numbers.size) { numbers[it].toByte() }

// The bytes `encode` writes into a sink, or null where it refuses.
fun written(encode: (SceSink) -> CodecError?): ByteArray? {
    val out = mutableListOf<Byte>()
    return if (encode(MutableListSink(out)) == null) out.toByteArray() else null
}

// Whether `read` refuses `frame` for a fixed value it does not hold.
fun <V> mismatches(frame: ByteArray, read: (SceCursor) -> Decoded<V>): Boolean =
    read(SceCursor(frame)) == Decoded.Refused(CodecError.FixedValueMismatch)

// Whether `read` reads `frame` whole and `write` writes its value back to it.
fun <V : Any> roundTrips(
    frame: ByteArray,
    read: (SceCursor) -> Decoded<V>,
    write: (V, SceSink) -> CodecError?,
): Boolean {
    val cursor = SceCursor(frame)
    val value = read(cursor).valueOrNull() ?: return false
    return cursor.remaining() == 0 && written { write(value, it) }.contentEquals(frame)
}

fun main() {
    // A streamed layout. Whatever the carrier holds in the bits the document
    // fixes, the encode writes kind 0 and magic 0xA there, and keeps the
    // value's own flag; the fixed VLE follows, of which the value presents no
    // element.
    for (carrier in listOf(0x00, 0x3F, 0x20, 0x1F)) {
        val made = CodecFixed(header = carrier.toUByte(), payload = 0x05.toUByte())
        val frame = bytes((carrier and 0x20) or 0x14, 0xAC, 0x02, 0x05)
        hold(
            written { made.encode(it) }.contentEquals(frame),
            "codec_fixed writes its fixed flags and its fixed field whatever the value holds",
        )
        val back = CodecFixed.decode(SceCursor(frame)).valueOrNull()
        hold(
            back != null && back.header == frame[0].toUByte() && back.payload == 0x05.toUByte(),
            "codec_fixed reads the frame it wrote",
        )
        // Any source of the codec is written so, a value of the class or not.
        val source = object : CodecFixedSource {
            override val header: UByte = carrier.toUByte()
            override val payload: UByte = 0x05.toUByte()
        }
        hold(
            written { CodecFixed.encodeSource(source, it) }.contentEquals(frame),
            "codec_fixed writes its fixed values whatever a source presents",
        )
    }
    hold(CodecFixed().header == 0x14.toUByte(), "a codec_fixed made by default presents the fixed bits")
    hold(
        written { CodecFixed().encode(it) }.contentEquals(bytes(0x14, 0xAC, 0x02, 0x00)),
        "a codec_fixed made by default writes the fixed bits",
    )
    hold(mismatches(bytes(0x16, 0xAC, 0x02, 0x05)) { CodecFixed.decode(it) }, "magic 0xB is refused")
    hold(mismatches(bytes(0x04, 0xAC, 0x02, 0x05)) { CodecFixed.decode(it) }, "magic 0x2 is refused")
    hold(mismatches(bytes(0x15, 0xAC, 0x02, 0x05)) { CodecFixed.decode(it) }, "kind 1 is refused")
    hold(mismatches(bytes(0x14, 0xAD, 0x02, 0x05)) { CodecFixed.decode(it) }, "version 301 is refused")

    // A layout whose fields lie at their declared bytes.
    for (carrier in listOf(0x00, 0x03, 0x02)) {
        val made = CodecFixedOther(header = carrier.toUByte(), code = 0x09.toUByte())
        val frame = bytes((carrier and 0x02) or 0x01, 0xCA, 0xFE, 0x09)
        hold(
            written { made.encode(it) }.contentEquals(frame),
            "codec_fixed_other writes its fixed flag and its marker whatever the value holds",
        )
        hold(
            roundTrips(frame, { CodecFixedOther.decode(it) }) { value, sink -> value.encode(sink) },
            "codec_fixed_other reads the frame it wrote",
        )
    }
    hold(
        mismatches(bytes(0x01, 0xCA, 0xFF, 0x09)) { CodecFixedOther.decode(it) },
        "marker 0xCAFF is refused",
    )
    hold(
        mismatches(bytes(0x01, 0x4A, 0xFE, 0x09)) { CodecFixedOther.decode(it) },
        "marker 0x4AFE is refused",
    )
    hold(mismatches(bytes(0x00, 0xCA, 0xFE, 0x09)) { CodecFixedOther.decode(it) }, "kind 0 is refused")

    // Every element fixed, one a field of an enum: the value presents no
    // element, every value of the class is the one value of the codec, and
    // its frame is the document's.
    hold(CodecFixedSync() == CodecFixedSync(), "codec_fixed_sync has one value")
    hold(
        written { CodecFixedSync().encode(it) }.contentEquals(bytes(0xA5, 0x5A, 0x02)),
        "codec_fixed_sync writes the frame its document states",
    )
    hold(
        roundTrips(bytes(0xA5, 0x5A, 0x02), { CodecFixedSync.decode(it) }) { value, sink -> value.encode(sink) },
        "codec_fixed_sync reads its one frame",
    )
    hold(mismatches(bytes(0xA5, 0x5B, 0x02)) { CodecFixedSync.decode(it) }, "sync 0xA55B is refused")
    hold(mismatches(bytes(0xA5, 0x5A, 0x03)) { CodecFixedSync.decode(it) }, "another variant is refused")
    hold(
        mismatches(bytes(0xA5, 0x5A, 0x10)) { CodecFixedSync.decode(it) },
        "a number no variant declares is held to the fixed value",
    )

    // A fixed field ahead of a variant: the frame is held to it before the
    // tag is read, and it is written before the arm's tag.
    hold(
        roundTrips(bytes(0xAC, 0x02, 0x01, 0x01, 0x02), { CodecFixedTagged.decode(it) }) { value, sink ->
            value.encode(sink)
        },
        "codec_fixed_tagged reads and writes its epoch before a named arm",
    )
    hold(
        roundTrips(bytes(0xAC, 0x02, 0x7F, 0x09), { CodecFixedTagged.decode(it) }) { value, sink ->
            value.encode(sink)
        },
        "codec_fixed_tagged reads and writes its epoch before the catch-all",
    )
    hold(
        mismatches(bytes(0xAD, 0x02, 0x01, 0x01, 0x02)) { CodecFixedTagged.decode(it) },
        "epoch 301 is refused",
    )
    hold(mismatches(bytes(0x2C, 0x02, 0x03)) { CodecFixedTagged.decode(it) }, "epoch 44 is refused")

    // A peek-byte parent: the arm its first byte names is held to that arm's
    // fixed elements, and the arm's own encode writes the tag.
    hold(
        roundTrips(bytes(0x14, 0xAC, 0x02, 0x05), { CodecFixedParent.decode(it) }) { value, sink ->
            value.encode(sink)
        },
        "codec_fixed_parent reads and writes the arm kind 0 names",
    )
    hold(
        roundTrips(bytes(0x01, 0xCA, 0xFE, 0x09), { CodecFixedParent.decode(it) }) { value, sink ->
            value.encode(sink)
        },
        "codec_fixed_parent reads and writes the arm kind 1 names",
    )
    hold(
        mismatches(bytes(0x16, 0xAC, 0x02, 0x05)) { CodecFixedParent.decode(it) },
        "the arm kind 0 names refuses another magic",
    )
    hold(
        mismatches(bytes(0x01, 0xCA, 0xFF, 0x09)) { CodecFixedParent.decode(it) },
        "the arm kind 1 names refuses another marker",
    )
    hold(
        written { CodecFixedParent().encode(it) }.contentEquals(bytes(0x14, 0xAC, 0x02, 0x00)),
        "a codec_fixed_parent made by default writes the fixed bits of the arm it holds",
    )

    if (failed) {
        exitProcess(1)
    }
}
"#;

/// A program over the generated classes compiles under `-Werror` with the
/// forge runtime's sources and runs: each value's encode writes the fixed
/// values whatever the value or a source of its own holds, and each decode
/// refuses a frame that holds another. Skipped where no `kotlinc` or no
/// `java` is on the path.
///
/// Turns red where a file of a fixed-value fixture stops compiling (a data
/// class of no property, a comparison of a `UByte` with a literal of another
/// type, an import of an enum's package the build does not hold, a fixed
/// field read off a property the source lacks), where the Kotlin template
/// drops a decode's check, or where the Kotlin encode writes what its source
/// presents in place of a fixed value.
#[test]
fn a_kotlin_program_reads_and_writes_frames_of_fixed_values() {
    let purpose = "compile and run a Kotlin program over the codecs of fixed values";
    let Some(kotlinc) = sce_build::toolchain::require_or_skip("kotlinc", purpose) else {
        return;
    };
    let Some(java) = sce_build::toolchain::require_or_skip("java", purpose) else {
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    // The enum codec_fixed_sync imports is not generated: its file names no
    // package of it.
    for name in [
        "codec_variant_session_open",
        "codec_variant_session_close",
        "codec_fixed",
        "codec_fixed_other",
        "codec_fixed_parent",
        "codec_fixed_sync",
        "codec_fixed_tagged",
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let output =
            sce_build::compile_forge_file(&path, Language::Kotlin, &[], &options(Language::Kotlin))
                .unwrap_or_else(|e| panic!("{name} generates for Kotlin: {:?}", e.error));
        for (file, text) in output.files {
            if !file.ends_with(".kt") || file.ends_with("TestVectors.kt") {
                continue;
            }
            let written = dir.path().join(
                std::path::Path::new(&file)
                    .file_name()
                    .expect("a generated file has a name"),
            );
            std::fs::write(&written, text).expect("write a generated file");
            sources.push(written);
        }
    }
    let driver = dir.path().join("Driver.kt");
    std::fs::write(&driver, KOTLIN_DRIVER).expect("write the driver");
    sources.push(driver);
    sources.extend(common::kotlin::forge_runtime_sources());
    let jar = dir.path().join("driver.jar");
    let built = common::kotlin::kotlinc(&kotlinc)
        .args(["-Werror", "-include-runtime", "-d"])
        .arg(&jar)
        .args(&sources)
        .output()
        .expect("kotlinc runs");
    assert!(
        built.status.success(),
        "the generated classes and the driver compile under -Werror:\n{}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = std::process::Command::new(java)
        .arg("-cp")
        .arg(&jar)
        .arg("DriverKt")
        .output()
        .expect("the driver runs");
    assert!(
        ran.status.success(),
        "the driver's checks hold:\n{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// The Python module the codec fixture `name` generates.
fn python_module(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Python, &[], &options(Language::Python))
        .unwrap_or_else(|e| panic!("{name} generates for Python: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.py"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates a module of its own"))
}

/// The statement a Python decode holds a frame to a fixed value by: it raises
/// for one in which `differs` holds.
fn python_held(differs: &str) -> String {
    format!("        if {differs}:\n            raise FixedValueMismatch()\n")
}

/// Turns red where `derived_whole` of the Python printer leaves a fixed field
/// an element the value presents, or `build_flag_ctx` gives a fixed flag an
/// accessor.
#[test]
fn no_attribute_of_a_python_value_holds_a_fixed_element() {
    let text = python_module("codec_fixed");
    for absent in [
        "    version: ",
        "def version(self)",
        "def kind(self)",
        "def magic(self)",
        "def set_kind(",
        "def set_magic(",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its attributes: the carrier, the flag that
    // is its own, and the field after the fixed one.
    for present in [
        "    @property\n    def header(self) -> CodecFixedHeaderInt: ...\n",
        "    @property\n    def payload(self) -> CodecFixedPayloadInt: ...\n",
        "    def ack(self) -> bool:\n",
        "    def set_ack(self, v: bool) -> None:\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = python_module("codec_fixed_other");
    for absent in [
        "    marker: ",
        "def marker(self)",
        "def kind(self)",
        "def set_kind(",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    let presented = "    @property\n    def code(self) -> CodecFixedOtherCodeInt: ...\n";
    assert!(other.contains(presented), "{other}");
}

/// Turns red where the Python template drops `fixed_check` after a read, the
/// generator binds the check to another local than the read binds, or
/// `fixed_check_stmt` compares another mask or value, or where the module
/// does not import the error it raises (`has_fixed_values`). The three shapes
/// of a decode each hold one: a streamed layout, a layout at declared bytes
/// and the fields ahead of a variant.
#[test]
fn a_python_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value.
    let text = python_module("codec_fixed");
    for held in [
        python_held("(f_header & 0x1F) != 0x14"),
        python_held("f_version != 0x12C"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes.
    let other = python_module("codec_fixed_other");
    for held in [
        python_held("(f_header & 0x1) != 0x1"),
        python_held("f_marker != 0xCAFE"),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = python_module("codec_fixed_tagged");
    let held = python_held("f_epoch != 0x12C");
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains("def epoch(self)"), "{tagged}");
    // Each names the error class its decode raises, and a codec that fixes
    // nothing does not.
    let imported = "import BytearraySink, CodecError, FixedValueMismatch, ";
    for module in [&text, &other, &tagged] {
        assert!(
            module.contains(imported),
            "{imported:?} is not in:\n{module}"
        );
    }
    let plain = python_module("codec_flags_basic");
    assert!(!plain.contains("FixedValueMismatch"), "{plain}");
}

/// Turns red where the Python encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in `encode_source`), or
/// stops folding a fixed flag into its carrier over the bits the source
/// presents (the arm of a flag).
#[test]
fn a_python_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = python_module("codec_fixed");
    for written in [
        "    _d_version = 0x12C\n",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "    _c_header = (_c_header & ~0x1) | ((0x0 & 0x1) << 0)\n",
        "    _c_header = (_c_header & ~0x1E) | ((0xA & 0xF) << 1)\n",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = python_module("codec_fixed_other");
    for written in [
        "    _d_marker = 0xCAFE\n",
        "    _c_header = (_c_header & ~0x1) | ((0x1 & 0x1) << 0)\n",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = python_module("codec_fixed_tagged");
    assert!(tagged.contains("    _d_epoch = 0x12C\n"), "{tagged}");
}

/// Turns red where a Python value made by default leaves a carrier's fixed
/// bits clear (`flag_default_carrier_value`, which asks a flag's constant).
#[test]
fn a_python_default_holds_the_bits_the_document_fixes() {
    let text = python_module("codec_fixed");
    let made = "    header: CodecFixedHeaderInt = 0x14\n";
    assert!(text.contains(made), "{made:?} is not in:\n{text}");
    let other = python_module("codec_fixed_other");
    let made = "    header: CodecFixedOtherHeaderInt = 0x01\n";
    assert!(other.contains(made), "{made:?} is not in:\n{other}");
}

/// Turns red where a fixed field of an enum is read through the enum's
/// conversion and not as its carrier (`fixed_field_as_read`), where the
/// module imports the enum it names nowhere (`enum_import_unnamed`) or the
/// error only an enum's conversion raises (`has_closed_enum_fields`), or
/// where a Python value of fixed elements alone declares a field.
#[test]
fn a_python_codec_of_fixed_elements_alone_declares_no_field_and_names_no_enum() {
    let text = python_module("codec_fixed_sync");
    for present in [
        "    _d_sync = 0xA55A\n",
        "    _d_mode = 0x2\n",
        // The number is written as it is, through no conversion of the enum.
        "    w.write_u8(_d_mode & 0xFF)\n",
        "        value = cls(\n        )\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [
        python_held("f_sync != 0xA55A"),
        python_held("f_mode != 0x2"),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in [
        "enum_session_state",
        "raise UndeclaredEnumValue(",
        ", UndeclaredEnumValue\n",
        "from_underlying(",
        "to_underlying()",
        "    sync: ",
        "    mode: ",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // A codec that holds a value of the enum still names it, and the error
    // its conversion raises.
    let named = python_module("codec_enum_fields");
    for present in ["enum_session_state", ", UndeclaredEnumValue\n"] {
        assert!(named.contains(present), "{present:?} is not in:\n{named}");
    }
}

/// The package the generated modules of the Python driver are in: they
/// import each other relatively.
const PYTHON_PACKAGE: &str = "fx";

/// A Python program over the generated modules of the fixed-value fixtures:
/// what each value's encode writes and what each decode answers.
const PYTHON_DRIVER: &str = r#"# What each value's encode writes and what each decode answers, over the
# generated modules of the fixed-value fixtures.
import sys

from sce_forge_runtime.codec import BytearraySink, FixedValueMismatch, SceCursor

from fx.codec_fixed import CodecFixed
from fx.codec_fixed import encode_source as encode_fixed
from fx.codec_fixed_other import CodecFixedOther
from fx.codec_fixed_parent import CodecFixedParent
from fx.codec_fixed_sync import CodecFixedSync
from fx.codec_fixed_tagged import CodecFixedTagged

failed = False


def hold(held, what):
    global failed
    if not held:
        print("FAIL: " + what)
        failed = True


def mismatches(codec, frame):
    """Whether the decode of `codec` refuses `frame` for a fixed value it does
    not hold."""
    try:
        codec.decode(SceCursor(bytes(frame)))
    except FixedValueMismatch:
        return True
    return False


def round_trips(codec, frame):
    """Whether the decode of `codec` reads `frame` whole and its value encodes
    to it."""
    cursor = SceCursor(bytes(frame))
    value = codec.decode(cursor)
    return cursor.remaining() == 0 and value.encode_to_bytes() == bytes(frame)


class Presented:
    """A source of codec_fixed that is no value of its class."""

    def __init__(self, header, payload):
        self.header = header
        self.payload = payload


# A streamed layout. Whatever the carrier holds in the bits the document
# fixes, the encode writes kind 0 and magic 0xA there, and keeps the value's
# own flag; the fixed VLE follows, of which the value presents no element.
for carrier in (0x00, 0x3F, 0x20, 0x1F):
    made = CodecFixed(header=carrier, payload=0x05)
    frame = bytes([(carrier & 0x20) | 0x14, 0xAC, 0x02, 0x05])
    hold(made.encode_to_bytes() == frame,
         "codec_fixed writes its fixed flags and its fixed field whatever the value holds")
    back = CodecFixed.decode(SceCursor(frame))
    hold(back.header == frame[0] and back.payload == 0x05, "codec_fixed reads the frame it wrote")
    out = bytearray()
    encode_fixed(Presented(carrier, 0x05), BytearraySink(out))
    hold(bytes(out) == frame, "codec_fixed writes its fixed values whatever a source presents")
hold(CodecFixed().header == 0x14, "a codec_fixed made by default presents the fixed bits")
hold(CodecFixed().encode_to_bytes() == bytes([0x14, 0xAC, 0x02, 0x00]),
     "a codec_fixed made by default writes the fixed bits")
hold(mismatches(CodecFixed, [0x16, 0xAC, 0x02, 0x05]), "magic 0xB is refused")
hold(mismatches(CodecFixed, [0x04, 0xAC, 0x02, 0x05]), "magic 0x2 is refused")
hold(mismatches(CodecFixed, [0x15, 0xAC, 0x02, 0x05]), "kind 1 is refused")
hold(mismatches(CodecFixed, [0x14, 0xAD, 0x02, 0x05]), "version 301 is refused")

# A layout whose fields lie at their declared bytes.
for carrier in (0x00, 0x03, 0x02):
    made = CodecFixedOther(header=carrier, code=0x09)
    frame = bytes([(carrier & 0x02) | 0x01, 0xCA, 0xFE, 0x09])
    hold(made.encode_to_bytes() == frame,
         "codec_fixed_other writes its fixed flag and its marker whatever the value holds")
    hold(round_trips(CodecFixedOther, frame), "codec_fixed_other reads the frame it wrote")
hold(mismatches(CodecFixedOther, [0x01, 0xCA, 0xFF, 0x09]), "marker 0xCAFF is refused")
hold(mismatches(CodecFixedOther, [0x01, 0x4A, 0xFE, 0x09]), "marker 0x4AFE is refused")
hold(mismatches(CodecFixedOther, [0x00, 0xCA, 0xFE, 0x09]), "kind 0 is refused")

# Every element fixed, one a field of an enum: the value presents no element,
# and its frame is the document's.
hold(CodecFixedSync() == CodecFixedSync(), "codec_fixed_sync has one value")
hold(CodecFixedSync().encode_to_bytes() == bytes([0xA5, 0x5A, 0x02]),
     "codec_fixed_sync writes the frame its document states")
hold(round_trips(CodecFixedSync, [0xA5, 0x5A, 0x02]), "codec_fixed_sync reads its one frame")
hold(mismatches(CodecFixedSync, [0xA5, 0x5B, 0x02]), "sync 0xA55B is refused")
hold(mismatches(CodecFixedSync, [0xA5, 0x5A, 0x03]), "another variant is refused")
hold(mismatches(CodecFixedSync, [0xA5, 0x5A, 0x10]),
     "a number no variant declares is held to the fixed value")

# A fixed field ahead of a variant: the frame is held to it before the tag is
# read, and it is written before the arm's tag.
hold(round_trips(CodecFixedTagged, [0xAC, 0x02, 0x01, 0x01, 0x02]),
     "codec_fixed_tagged reads and writes its epoch before a named arm")
hold(round_trips(CodecFixedTagged, [0xAC, 0x02, 0x7F, 0x09]),
     "codec_fixed_tagged reads and writes its epoch before the catch-all")
hold(mismatches(CodecFixedTagged, [0xAD, 0x02, 0x01, 0x01, 0x02]), "epoch 301 is refused")
hold(mismatches(CodecFixedTagged, [0x2C, 0x02, 0x03]), "epoch 44 is refused")

# A peek-byte parent: the arm its first byte names is held to that arm's
# fixed elements, and the arm's own encode writes the tag.
hold(round_trips(CodecFixedParent, [0x14, 0xAC, 0x02, 0x05]),
     "codec_fixed_parent reads and writes the arm kind 0 names")
hold(round_trips(CodecFixedParent, [0x01, 0xCA, 0xFE, 0x09]),
     "codec_fixed_parent reads and writes the arm kind 1 names")
hold(mismatches(CodecFixedParent, [0x16, 0xAC, 0x02, 0x05]),
     "the arm kind 0 names refuses another magic")
hold(mismatches(CodecFixedParent, [0x01, 0xCA, 0xFF, 0x09]),
     "the arm kind 1 names refuses another marker")
hold(CodecFixedParent().encode_to_bytes() == bytes([0x14, 0xAC, 0x02, 0x00]),
     "a codec_fixed_parent made by default writes the fixed bits of the arm it holds")

sys.exit(1 if failed else 0)
"#;

/// A program over the generated modules runs under `-W error`: each value's
/// encode writes the fixed values whatever the value or a source of its own
/// holds, and each decode raises for a frame that holds another. Skipped
/// where no `python3` is on the path.
///
/// Turns red where a module of a fixed-value fixture stops importing (an
/// enum's module the package does not hold, an error class the module raises
/// and does not import), where the Python template drops a decode's check,
/// or where the Python encode writes what its source presents in place of a
/// fixed value.
#[test]
fn a_python_program_reads_and_writes_frames_of_fixed_values() {
    let Some(python) = sce_build::toolchain::require_or_skip(
        "python3",
        "run a Python program over the codecs of fixed values",
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let package = dir.path().join(PYTHON_PACKAGE);
    std::fs::create_dir_all(&package).expect("make the Python package");
    std::fs::write(package.join("__init__.py"), "").expect("write __init__.py");
    // The enum codec_fixed_sync imports is not generated: its module names
    // nothing of it.
    for name in [
        "codec_variant_session_open",
        "codec_variant_session_close",
        "codec_fixed",
        "codec_fixed_other",
        "codec_fixed_parent",
        "codec_fixed_sync",
        "codec_fixed_tagged",
    ] {
        let path = resources().join(format!("{name}.scxml"));
        let output =
            sce_build::compile_forge_file(&path, Language::Python, &[], &options(Language::Python))
                .unwrap_or_else(|e| panic!("{name} generates for Python: {:?}", e.error));
        for (file, text) in output.files {
            let path = std::path::Path::new(&file);
            if path.extension().and_then(|e| e.to_str()) != Some("py") {
                continue;
            }
            std::fs::write(
                package.join(path.file_name().expect("a generated file has a name")),
                text,
            )
            .expect("write a generated module");
        }
    }
    std::fs::write(dir.path().join("driver.py"), PYTHON_DRIVER).expect("write the driver");
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/python/forge-runtime")
        .canonicalize()
        .expect("the Python runtime is in the tree");
    let ran = std::process::Command::new(python)
        .args(["-W", "error", "driver.py"])
        .env("PYTHONPATH", runtime)
        .current_dir(dir.path())
        .output()
        .expect("the driver runs");
    assert!(
        ran.status.success(),
        "the driver's checks hold:\n{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// The Swift unit the codec fixture `name` generates.
fn swift_unit(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Swift, &[], &options(Language::Swift))
        .unwrap_or_else(|e| panic!("{name} generates for Swift: {:?}", e.error))
        .files
        .into_iter()
        .next()
        .map(|(_, code)| code)
        .unwrap_or_else(|| panic!("{name} generates a unit"))
}

/// The statement a Swift decode holds a frame to a fixed value by: it throws
/// for one in which `differs` holds.
fn swift_held(differs: &str) -> String {
    format!("        if {differs} {{ throw CodecError.fixedValueMismatch }}\n")
}

/// Turns red where the Swift printer leaves a field fixed whole an element the
/// value presents (the `Derive::Fixed` arm of a field in `source::context`),
/// or the Swift render gives a fixed flag a property.
#[test]
fn no_property_of_a_swift_value_holds_a_fixed_element() {
    let text = swift_unit("codec_fixed");
    for absent in [
        "public var version:",
        "var version: UInt16 { get }",
        "public var kind:",
        "public var magic:",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
    // What the value states keeps its properties: the carrier, the flag that
    // is its own, and the field after the fixed one.
    for present in [
        "    var header: UInt8 { get }\n",
        "    var payload: UInt8 { get }\n",
        "    public var ack: Bool {\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }

    let other = swift_unit("codec_fixed_other");
    for absent in [
        "public var marker:",
        "var marker: UInt16 { get }",
        "public var kind:",
    ] {
        assert!(!other.contains(absent), "{absent:?} is in:\n{other}");
    }
    let presented = "    var code: UInt8 { get }\n";
    assert!(other.contains(presented), "{other}");
}

/// Turns red where the Swift template drops `fixed_check` after a read, in
/// the decode of a frame read field by field or in that of a frame laid out
/// by byte, or where `fixed_check_stmt` compares another mask or value. The
/// three shapes of a decode each hold one: a streamed layout, a layout at
/// declared bytes and the fields ahead of a variant.
#[test]
fn a_swift_decode_holds_a_frame_to_each_fixed_value() {
    // A streamed layout: the carrier's fixed flags in one comparison, kind 0
    // at bit 0 and magic 0xA at bits 1 to 4, and the VLE by its value, each
    // where it is read.
    let text = swift_unit("codec_fixed");
    for held in [
        format!(
            "        let header = try reader.readInteger(UInt8.self, .big)\n{}",
            swift_held("(header & 0x1F) != 0x14")
        ),
        format!(
            "        let version = try reader.readVle(UInt16.self)\n{}",
            swift_held("version != 0x12C")
        ),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    // A layout whose fields lie at their declared bytes: each element held to
    // a value is read into a local and held to it, and the value is made of
    // the fields it presents, the marker none of them.
    let other = swift_unit("codec_fixed_other");
    for held in [
        format!(
            "        let header = try cursor.peekInteger(UInt8.self, at: 0, .big)\n{}",
            swift_held("(header & 0x1) != 0x1")
        ),
        format!(
            "        let marker = try cursor.peekInteger(UInt16.self, at: 1, .big)\n{}",
            swift_held("marker != 0xCAFE")
        ),
        "        let frame = CodecFixedOther(\n            header: header,\n            code: try \
         cursor.peekInteger(UInt8.self, at: 3, .big)\n        )\n"
            .to_string(),
    ] {
        assert!(other.contains(&held), "{held:?} is not in:\n{other}");
    }
    // The fields ahead of a variant, read before its tag.
    let tagged = swift_unit("codec_fixed_tagged");
    let held = format!(
        "        let epoch = try reader.readVle(UInt16.self)\n{}",
        swift_held("epoch != 0x12C")
    );
    assert!(tagged.contains(&held), "{held:?} is not in:\n{tagged}");
    assert!(!tagged.contains("var epoch: UInt16 { get }"), "{tagged}");
    // A codec that fixes nothing holds no frame to a value.
    let plain = swift_unit("codec_flags_basic");
    assert!(!plain.contains("fixedValueMismatch"), "{plain}");
}

/// Turns red where the Swift encode stops deriving a fixed field from its
/// declaration (the `Derive::Fixed` arm of a field in `source::context`), or
/// stops setting a fixed flag in its carrier over the bits the source
/// presents (the arm of a flag), or where the printer stops lowering a fixed
/// value and the codec keeps the template's encode.
#[test]
fn a_swift_encode_writes_each_fixed_value_whatever_its_source_presents() {
    let text = swift_unit("codec_fixed");
    for written in [
        "        let version_derived: UInt16 = 0x12C\n",
        "        var header_folded = source.header\n",
        // kind 0 at bit 0, then magic 0xA at bits 1 to 4.
        "        header_folded = (header_folded & ~0x1) | ((UInt8(truncatingIfNeeded: 0x0) & 0x1) << 0)\n",
        "        header_folded = (header_folded & ~0x1E) | ((UInt8(truncatingIfNeeded: 0xA) & 0xF) << 1)\n",
        "        appendVle(version_derived, to: &frame)\n",
    ] {
        assert!(text.contains(written), "{written:?} is not in:\n{text}");
    }
    let other = swift_unit("codec_fixed_other");
    for written in [
        "        let marker_derived: UInt16 = 0xCAFE\n",
        "        header_folded = (header_folded & ~0x1) | ((UInt8(truncatingIfNeeded: 0x1) & 0x1) << 0)\n",
        "        storeInteger(marker_derived, into: &frame, at: 1, .big)\n",
    ] {
        assert!(other.contains(written), "{written:?} is not in:\n{other}");
    }
    let tagged = swift_unit("codec_fixed_tagged");
    assert!(
        tagged.contains("        let epoch_derived: UInt16 = 0x12C\n"),
        "{tagged}"
    );
}

/// Turns red where a Swift value made by default leaves a carrier's fixed
/// bits clear (`flag_default_carrier_value`, which asks a flag's constant).
#[test]
fn a_swift_default_holds_the_bits_the_document_fixes() {
    let text = swift_unit("codec_fixed");
    let made = "    public var header: UInt8 = 0x14\n";
    assert!(text.contains(made), "{made:?} is not in:\n{text}");
    let other = swift_unit("codec_fixed_other");
    let made = "    public var header: UInt8 = 0x1\n";
    assert!(other.contains(made), "{made:?} is not in:\n{other}");
}

/// Turns red where a fixed field of an enum is read or written through the
/// enum's conversion and not as its carrier (`fixed_field_as_read` in
/// `carriers`), or where a Swift value of fixed elements alone presents an
/// element.
#[test]
fn a_swift_codec_of_fixed_elements_alone_presents_no_element_and_converts_no_enum() {
    let text = swift_unit("codec_fixed_sync");
    for present in [
        "public protocol CodecFixedSyncSource {\n}\n",
        "        let sync_derived: UInt16 = 0xA55A\n",
        "        let mode_derived: UInt8 = 0x2\n",
        // The number is written as it is, through no conversion of the enum.
        "        storeInteger(mode_derived, into: &frame, at: 2, .big)\n",
        "        let frame = CodecFixedSync(\n        )\n",
    ] {
        assert!(text.contains(present), "{present:?} is not in:\n{text}");
    }
    for held in [
        format!(
            "        let sync = try cursor.peekInteger(UInt16.self, at: 0, .big)\n{}",
            swift_held("sync != 0xA55A")
        ),
        format!(
            "        let mode = try cursor.peekInteger(UInt8.self, at: 2, .big)\n{}",
            swift_held("mode != 0x2")
        ),
    ] {
        assert!(text.contains(&held), "{held:?} is not in:\n{text}");
    }
    for absent in [
        "declaredEnumValue(",
        "EnumSessionState",
        "public var sync:",
        "public var mode:",
    ] {
        assert!(!text.contains(absent), "{absent:?} is in:\n{text}");
    }
}
