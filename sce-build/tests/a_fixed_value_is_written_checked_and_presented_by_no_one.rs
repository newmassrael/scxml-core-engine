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
//! tells its entries apart by nothing its entry fixes. The Rust printer writes
//! the value, holds a frame to it and gives no form a member of it; every other
//! backend refuses a codec that fixes a value by name until it prints one.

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
    // prints no fixed value yet.
    let detail = unsupported(refused(
        &of_enum("2"),
        "fixed_frame",
        Language::Python,
        &resources(),
    ));
    assert_eq!(
        detail,
        "codec 'fixed_frame': the field 'state' holds a fixed value (sce:fixed), which has no \
         Python lowering yet"
    );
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
    // asks for is declared, and the tree reaches the backend, which prints no
    // fixed value yet and names the body it refuses.
    let (dir, parent) = peek_tree(r#"fixed="1""#);
    let detail = unsupported(refused(&parent, "peek_parent", Language::Python, &dir));
    assert_eq!(
        detail,
        "codec 'peek_parent': the codec `arm_a` it imports is one the Python backend refuses \
         (codec 'arm_a': the flag 'header.kind' holds a fixed value (fixed), which has no \
         Python lowering yet)"
    );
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

/// Turns red where a backend's row of `prints_fixed_value` turns true while its
/// printer writes no fixed value, or `codec_construct_refusal` stops asking
/// `own_fixed_value_refusal`.
#[test]
fn a_backend_that_prints_no_fixed_value_refuses_it_by_name() {
    let only_field = r#"<sce:field id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>
    <sce:field id="payload" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#;
    for &lang in Language::ALL {
        // Rust prints a fixed value (`a_rust_decode_holds_a_frame_to_each_fixed_value`).
        if matches!(lang, Language::Rust) {
            continue;
        }
        // The first fixed element in wire order names the refusal: here the
        // flag of the header.
        let detail = unsupported(refused(&codec(FRAME), "fixed_frame", lang, &resources()));
        assert_eq!(
            detail,
            format!(
                "codec 'fixed_frame': the flag 'header.mid' holds a fixed value (fixed), which \
                 has no {lang:?} lowering yet"
            ),
            "{lang:?}"
        );
        let detail = unsupported(refused(
            &codec(only_field),
            "fixed_frame",
            lang,
            &resources(),
        ));
        assert_eq!(
            detail,
            format!(
                "codec 'fixed_frame': the field 'start' holds a fixed value (sce:fixed), which \
                 has no {lang:?} lowering yet"
            ),
            "{lang:?}"
        );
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
    .err()
    .expect("a fixed length field is refused");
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
    let error = refused(&excepted, "tagged", Language::Swift, &docs.0);
    assert!(!is_derived_twice(&error), "{error:?}");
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
    let error = refused(message, "message", Language::Swift, &docs.0);
    assert!(!is_derived_twice(&error), "{error:?}");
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
    let error = refused(&message(left_out), "message", Language::Swift, &docs.0);
    assert!(!is_derived_twice(&error), "{error:?}");
    let error = refused(
        &message(r#"entry-id="header.id""#),
        "message",
        Language::Swift,
        &docs.0,
    );
    assert!(!is_derived_twice(&error), "{error:?}");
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
/// fixed field off `fields` and not `wire_fields`, or `rust_fixed_check`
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
/// enum, `rust_enum_import_unnamed` keeps the import the unit no longer names,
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
