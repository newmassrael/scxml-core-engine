// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §6: a codec narrows the values a frame holds in an integer
//! field to a range (`sce:range`) and a byte string to one that holds a byte
//! that is not zero (`sce:nonzero`). The parser reads both, holds a range to
//! the values its field holds and each attribute to the fields that take it,
//! and refuses a range beside a fixed value; no declaration derives a field a
//! rule narrows, the encode refuses a value that breaks a rule, so a codec that
//! states one states that its encode may fail, and a backend that prints no
//! rule refuses the codec by name.

use sce_build::forge::codec_totality::{self, RefusalKind};
use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{CodecField, CodecModel, ForgeDocument, ValueRange};
use sce_build::generator::Language;

/// A codec named `ranged_frame` whose datamodel is `{body}`, which states that
/// its encode may fail.
fn codec(body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" sce:encode-may-fail="true" name="ranged_frame">
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// A carrier that is never zero, a port of 1 to 0xFFF0, a signed offset of -16
/// to 15, a count of at least one written as a `vle`, and a key that holds a
/// byte that is not zero.
const FRAME: &str = r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:range="1..">
      <sce:flag name="kind" bit="0" width="4"/>
      <sce:flag name="more" bit="7"/>
    </sce:flags>
    <sce:field id="port" sce:type="uint16" sce:byte="1" sce:bit-size="16" sce:range="1..0xFFF0"/>
    <sce:field id="offset" sce:type="int8" sce:byte="3" sce:bit-size="8" sce:range="-0x10..0b1111"/>
    <sce:field id="count" sce:type="uint32" sce:byte="4" sce:bit-size="vle" sce:range="1.."/>
    <sce:field id="key" sce:type="bytes" sce:byte="5" sce:bit-size="tail" sce:max-size="16" sce:nonzero="true"/>"#;

fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(
        xml,
        sce_build::DocumentLabel::symmetric("ranged_frame"),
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

/// The rule the range `range` of a field of `ty` and `size` is refused by.
fn range_refused(ty: &str, size: &str, range: &str) -> String {
    let xml = codec(&format!(
        r#"<sce:field id="n" sce:type="{ty}" sce:byte="0" sce:bit-size="{size}" sce:range="{range}"/>"#
    ));
    let (attr, value, rule) = rule_violated(&xml);
    assert_eq!((attr.as_str(), value.as_str()), ("sce:range", range));
    rule
}

/// The tree's fixtures.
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

/// What generating the codec `xml` on `lang` is refused with.
fn refused(xml: &str, lang: Language) -> sce_build::forge::error::Located<ForgeError> {
    sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric("ranged_frame"),
        lang,
        &resources(),
        &options(lang),
    )
    .err()
    .unwrap_or_else(|| panic!("{lang:?} generated a document it refuses"))
}

/// What generating `xml` is refused with where a rule narrows an element
/// another declaration derives, as `(element, declaration, derived_by)`.
fn derived_twice(xml: &str) -> (String, String, String) {
    match refused(xml, Language::Python).error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecConstraintOnDerivedElement {
                element,
                declaration,
                derived_by,
                ..
            } => (element, declaration, derived_by),
            other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
        },
        other => panic!("expected codec/constraint-on-derived-element, got {other:?}"),
    }
}

/// Turns red where `parse_codec_field_from_node` stops reading `sce:range` or
/// `sce:nonzero`, or `ValueRange::read` reads an end of another radix.
#[test]
fn a_range_and_a_nonzero_byte_string_are_read_with_their_spelling() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let read = |id: &str| {
        let f = field(&model, id);
        (f.range, f.range_text.as_str(), f.nonzero)
    };
    let range = |min: Option<i128>, max: Option<i128>| Some(ValueRange { min, max });
    assert_eq!(read("header"), (range(Some(1), None), "1..", false));
    assert_eq!(
        read("port"),
        (range(Some(1), Some(0xFFF0)), "1..0xFFF0", false)
    );
    assert_eq!(
        read("offset"),
        (range(Some(-16), Some(15)), "-0x10..0b1111", false)
    );
    assert_eq!(read("count"), (range(Some(1), None), "1..", false));
    assert_eq!(read("key"), (None, "", true));

    // A `<data>` of the datamodel takes the attributes as a `<sce:field>` does.
    let on_data = r#"<data id="port" sce:type="uint16" sce:byte="0" sce:bit-size="16" sce:range="..0x7FFF"/>
    <data id="key" sce:type="bytes" sce:byte="2" sce:bit-size="tail" sce:max-size="8" sce:nonzero="1"/>"#;
    let model = parse(&codec(on_data)).expect("the frame parses");
    assert_eq!(field(&model, "port").range, range(None, Some(0x7FFF)));
    assert!(field(&model, "key").nonzero);

    // `false` states nothing.
    let stated_false = FRAME.replace(r#"sce:nonzero="true""#, r#"sce:nonzero="false""#);
    let model = parse(&codec(&stated_false)).expect("the frame parses");
    assert!(!field(&model, "key").nonzero);
}

/// Turns red where `range` or `nonzero` loses its `skip_serializing_if` on
/// `CodecField`, or the author's spelling reaches the AST.
#[test]
fn a_document_that_narrows_nothing_serializes_as_it_did() {
    let plain = FRAME
        .replace(r#" sce:range="1..""#, "")
        .replace(r#" sce:range="1..0xFFF0""#, "")
        .replace(r#" sce:range="-0x10..0b1111""#, "")
        .replace(r#" sce:nonzero="true""#, "");
    let model = parse(&codec(&plain)).expect("the frame parses");
    let ast = serde_json::to_string(&model.fields).expect("the fields serialize");
    assert!(!ast.contains(r#""range":"#), "{ast}");
    assert!(!ast.contains(r#""nonzero":"#), "{ast}");

    let model = parse(&codec(FRAME)).expect("the frame parses");
    let ast = serde_json::to_string(&model.fields).expect("the fields serialize");
    for held in [
        r#""range":{"min":1}"#,
        r#""range":{"min":1,"max":65520}"#,
        r#""range":{"min":-16,"max":15}"#,
        r#""nonzero":true"#,
    ] {
        assert!(ast.contains(held), "{held}: {ast}");
    }
    assert!(!ast.contains("range_text"), "{ast}");
}

/// Turns red where `ValueRange::read` takes a text that is no `min..max`.
#[test]
fn a_malformed_range_is_refused_at_its_attribute() {
    for malformed in ["1-10", "a..b", "1..2..3", "--1..2", "0x..1", "1"] {
        let rule = range_refused("uint16", "16", malformed);
        assert!(
            rule.contains("is written \"min..max\""),
            "{malformed}: {rule}"
        );
    }
}

/// Turns red where `read_field_range` stops holding each end to
/// `value_domain_of`, or the domain of an unsigned field stops following its
/// bits.
#[test]
fn each_end_lies_within_the_values_the_field_holds() {
    let rule = range_refused("uint16", "16", "0..0x10000");
    assert!(
        rule.contains("the end 65536 is outside the values the field holds (0..65535)"),
        "{rule}"
    );
    let rule = range_refused("int8", "8", "-129..");
    assert!(
        rule.contains("the end -129 is outside the values the field holds (-128..127)"),
        "{rule}"
    );
    let rule = range_refused("uint8", "4", "..16");
    assert!(
        rule.contains("the end 16 is outside the values the field holds (0..15)"),
        "{rule}"
    );
    let rule = range_refused("uint32", "vle", "-1..5");
    assert!(
        rule.contains("the end -1 is outside the values the field holds (0..4294967295)"),
        "{rule}"
    );
    // Each end of the field's values is taken where the other end narrows.
    for (ty, size, range) in [
        ("uint16", "16", "1..65535"),
        ("int8", "8", "-128..0"),
        ("uint8", "4", "..14"),
        ("uint64", "64", "..0xFFFFFFFFFFFFFFFE"),
        ("int64", "64", "-0x8000000000000000..-1"),
    ] {
        let xml = codec(&format!(
            r#"<sce:field id="n" sce:type="{ty}" sce:byte="0" sce:bit-size="{size}" sce:range="{range}"/>"#
        ));
        parse(&xml).unwrap_or_else(|e| panic!("{ty} {range}: {e:?}"));
    }
}

/// Turns red where the order of a range's ends, or a range that narrows
/// nothing, is let through.
#[test]
fn a_range_narrows_the_values_of_its_field() {
    let rule = range_refused("uint16", "16", "10..1");
    assert!(
        rule.contains("the least end 10 is past the most end 1"),
        "{rule}"
    );
    for (ty, size, range) in [
        ("uint16", "16", "0..0xFFFF"),
        ("uint16", "16", ".."),
        ("int8", "8", "-128..127"),
        ("uint8", "8", "0.."),
        ("uint8", "4", "..15"),
    ] {
        let rule = range_refused(ty, size, range);
        assert!(
            rule.contains("admits every value the field holds"),
            "{ty} {range}: {rule}"
        );
    }
}

/// Turns red where `read_field_range` takes a field that is no integer.
#[test]
fn a_range_is_stated_of_an_integer_field_alone() {
    for (ty, size, why) in [
        ("bool", r#"sce:bit-size="8""#, "a bool holds two values"),
        ("float32", r#"sce:bit-size="32""#, "a real has no range"),
        (
            "bytes",
            r#"sce:bit-size="tail" sce:max-size="8""#,
            "a text or a byte string",
        ),
    ] {
        let xml = codec(&format!(
            r#"<sce:field id="n" sce:type="{ty}" sce:byte="0" {size} sce:range="1..2"/>"#
        ));
        let (attr, _, rule) = rule_violated(&xml);
        assert_eq!(attr, "sce:range");
        let stated = format!("a range is stated of an integer field, not of `{ty}`");
        assert!(rule.contains(&stated), "{ty}: {rule}");
        assert!(rule.contains(why), "{ty}: {rule}");
    }
}

/// Turns red where a range is read beside `sce:fixed` on a field or beside a fixed
/// flag of the carrier it narrows.
#[test]
fn a_range_is_not_stated_beside_a_fixed_value() {
    let fixed = codec(
        r#"<sce:field id="start" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x7E" sce:range="1.."/>"#,
    );
    let (attr, _, rule) = rule_violated(&fixed);
    assert_eq!(attr, "sce:range");
    assert!(
        rule.contains("state sce:fixed or sce:range, not both"),
        "{rule}"
    );

    let fixed_flag = FRAME.replace(
        r#"<sce:flag name="kind" bit="0" width="4"/>"#,
        r#"<sce:flag name="kind" bit="0" width="4" fixed="3"/>"#,
    );
    let (attr, value, rule) = rule_violated(&codec(&fixed_flag));
    assert_eq!((attr.as_str(), value.as_str()), ("sce:range", "1.."));
    assert!(rule.contains("the flag 'kind' is fixed"), "{rule}");
}

/// Turns red where `read_field_nonzero` takes a field that is no `tail` or
/// `length-ref` byte string.
#[test]
fn nonzero_is_stated_of_a_byte_string_alone() {
    for (ty, size) in [
        ("uint8", r#"sce:bit-size="8""#),
        (
            "string",
            r#"sce:bit-size="length-ref" sce:length-field="len" sce:max-size="8""#,
        ),
    ] {
        let xml = codec(&format!(
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="n" sce:type="{ty}" sce:byte="1" {size} sce:nonzero="true"/>"#
        ));
        let (attr, _, rule) = rule_violated(&xml);
        assert_eq!(attr, "sce:nonzero");
        assert!(
            rule.contains("sce:nonzero is stated of a byte string"),
            "{ty}: {rule}"
        );
    }
    let length_ref = codec(
        r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="n" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref" sce:length-field="len" sce:max-size="8" sce:nonzero="true"/>"#,
    );
    let model = parse(&length_ref).expect("a length-ref byte string takes it");
    assert!(field(&model, "n").nonzero);
}

/// Turns red where `validate_codec_value_constraints_underived` is not asked
/// before a backend is, or passes a field a length names or a carrier one of
/// whose flags a gate derives.
#[test]
fn a_derived_element_takes_no_range() {
    let length = codec(
        r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:range="1.."/>
    <sce:field id="body" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="32"/>"#,
    );
    assert_eq!(
        derived_twice(&length),
        (
            "the field 'len'".to_string(),
            "sce:range=\"1..\" on field 'len'".to_string(),
            "the length of 'body' (sce:length-field)".to_string()
        )
    );
    let gate = codec(
        r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:range="..0x81">
      <sce:flag name="has_x" bit="0"/>
    </sce:flags>
    <sce:field id="x" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="header.has_x"/>"#,
    );
    let (element, declaration, derived_by) = derived_twice(&gate);
    assert_eq!(element, "the field 'header'");
    assert_eq!(declaration, "sce:range=\"..0x81\" on field 'header'");
    assert!(!derived_by.is_empty());
    // The refusal is placed at the row of the field the rule narrows.
    let located = refused(&length, Language::Python);
    assert_eq!(located.location.line, Some(4), "on the field 'len'");
}

/// Turns red where `codec_totality::positional` stops counting a rule as a
/// refusal of the encode.
#[test]
fn the_encode_refuses_a_value_that_breaks_a_rule() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let totality = codec_totality::analyse(&model, &mut codec_totality::Resolved(&[]));
    let refusals: Vec<(RefusalKind, &str)> = totality
        .refusals()
        .iter()
        .map(|r| (r.kind, r.element.as_str()))
        .collect();
    for held in [
        (RefusalKind::ValueOutOfRange, "header"),
        (RefusalKind::ValueOutOfRange, "port"),
        (RefusalKind::ValueOutOfRange, "offset"),
        (RefusalKind::ValueOutOfRange, "count"),
        (RefusalKind::BytesAllZero, "key"),
    ] {
        assert!(refusals.contains(&held), "{held:?}: {refusals:?}");
    }
    assert_eq!(
        RefusalKind::ValueOutOfRange.error_variant(),
        Some("ValueOutOfRange")
    );
    assert_eq!(
        RefusalKind::BytesAllZero.error_variant(),
        Some("BytesAllZero")
    );
}

/// Turns red where a codec that narrows a value is let through without
/// `sce:encode-may-fail="true"`.
#[test]
fn a_codec_that_narrows_a_value_states_that_its_encode_may_fail() {
    let undeclared = codec(FRAME).replace(r#" sce:encode-may-fail="true""#, "");
    match refused(&undeclared, Language::Rust).error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecUndeclaredEncodeRefusal { element, kind, .. } => {
                assert_eq!(
                    (element.as_str(), kind.as_str()),
                    ("header", "ValueOutOfRange")
                );
            }
            other => panic!("expected codec/undeclared-encode-refusal, got {other:?}"),
        },
        other => panic!("expected codec/undeclared-encode-refusal, got {other:?}"),
    }
}

/// Turns red where a page drops a range or `nonzero`, respells a range, or its
/// reader stops reading either back.
#[test]
fn a_rule_is_on_the_page_as_the_author_spelled_it() {
    let model = parse(&codec(FRAME)).expect("the frame parses");
    let page =
        sce_build::forge::pseudo::render(&ForgeDocument::Codec(model)).expect("a codec renders");
    for line in [
        "    range 1..",
        "    range 1..0xFFF0",
        "    range -0x10..0b1111",
        "    nonzero",
    ] {
        assert!(
            page.lines().any(|written| written == line),
            "{line:?} is a line of the page:\n{page}"
        );
    }
    let back = sce_build::forge::unpseudo::parse(&page).expect("the page reads back");
    assert_eq!(
        sce_build::forge::pseudo::render(&back).expect("a codec renders"),
        page
    );
    let ForgeDocument::Codec(back) = back else {
        panic!("a codec page reads back as a codec");
    };
    assert_eq!(
        field(&back, "offset").range,
        Some(ValueRange {
            min: Some(-16),
            max: Some(15)
        })
    );
    assert!(field(&back, "key").nonzero);
}

/// Turns red where a backend that prints no rule writes a codec that states
/// one, or names it otherwise than by the field and the attribute.
#[test]
fn a_backend_that_prints_no_rule_refuses_the_codec_by_name() {
    for &lang in Language::ALL {
        let detail = match refused(&codec(FRAME), lang).error {
            ForgeError::Generate(boxed) => match *boxed {
                sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
            },
            other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
        };
        assert_eq!(
            detail,
            format!(
                "codec 'ranged_frame': the field 'header' narrows the values a frame holds in \
                 it (sce:range=\"1..\"), which has no {lang:?} lowering yet"
            )
        );
    }
}
