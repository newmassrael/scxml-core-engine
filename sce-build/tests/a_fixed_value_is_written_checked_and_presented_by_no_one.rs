// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §3: a codec states the one value every frame holds in a flag
//! (`fixed`) or in a whole field (`sce:fixed`). The parser reads both, holds the
//! value to the element's width and the element to the kinds that take one,
//! refuses `fixed` beside `value=` and a gate that reads a fixed flag; a field of
//! an enum is fixed to one of the enum's variants; a peek-byte parent's arm is
//! held to the flag its body fixes. Every backend refuses a codec that fixes a
//! value by name until it prints one.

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
fn every_backend_refuses_a_fixed_value_by_name() {
    let only_field = r#"<sce:field id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E"/>
    <sce:field id="payload" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#;
    for &lang in Language::ALL {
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
