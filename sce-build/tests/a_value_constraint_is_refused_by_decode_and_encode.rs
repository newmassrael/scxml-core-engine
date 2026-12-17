// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §6: a codec narrows the values a frame holds in an integer
//! field to a range (`sce:range`) and a byte string to one that holds a byte
//! that is not zero (`sce:nonzero`). The parser reads both, holds a range to
//! the values its field holds and each attribute to the fields that take it,
//! and refuses a range beside a fixed value; no declaration derives a field a
//! rule narrows, the encode refuses a value that breaks a rule, so a codec that
//! states one states that its encode may fail. The Rust printer holds a frame
//! to each rule where its decode reads the field and a value to it before its
//! encode writes a byte, and so does the C11 printer for a codec it prints from
//! its plan, refusing by name one whose plan it does not lower; a backend that
//! prints no rule refuses the codec by name.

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

/// The Rust unit the codec fixture `codec_value_constraints` generates.
fn rust_unit() -> String {
    let name = "codec_value_constraints";
    let path = resources().join(format!("{name}.scxml"));
    let xml = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
    sce_build::compile_forge_with_imports(
        &xml,
        sce_build::DocumentLabel::symmetric(name),
        Language::Rust,
        &resources(),
        &options(Language::Rust),
    )
    .unwrap_or_else(|e| panic!("{name} generates for Rust: {:?}", e.error))
    .files
    .into_iter()
    .next()
    .map(|(_, code)| code)
    .unwrap_or_else(|| panic!("{name} generates a unit"))
}

/// The Rust decode holds each field to its rule where it reads it: a range
/// of both ends by `contains`, an end the type holds already left out, and a
/// byte string by the runtime's `all_zero` of the slice it read, before the
/// slice is made a value of its bounds.
///
/// Turns red where the decode body drops `value_check` after a read, or
/// `rust_value_broken` compares another end or keeps an end the type holds.
#[test]
fn a_rust_decode_holds_a_frame_to_each_rule() {
    let code = rust_unit();
    for held in [
        "if !(1..=127).contains(&header) {",
        "if !(1..=65520).contains(&port) {",
        "if level > 100 {",
        "if count < 1 {",
        "if ::sce_forge_runtime::codec::all_zero(&key) {",
        "if ::sce_forge_runtime::codec::all_zero(&token) {",
        "cursor.fail(CodecError::ValueOutOfRange);",
        "cursor.fail(CodecError::BytesAllZero);",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    // `level` is narrowed at its most end alone, which leaves its least, the
    // least value of a `u8`, out.
    assert!(!code.contains("(0..=100)"), "{code}");
    // The key is tested as the slice the cursor took, before it is bounded.
    let tested = code.find("all_zero(&key)").expect("the key is tested");
    assert!(
        code[tested..].contains("let key = cursor.settle("),
        "the key is made a value of its bounds after its test:\n{code}"
    );
}

/// The Rust encode refuses a value that breaks a rule before it writes a
/// byte, by the test its decode makes of what its source presents.
///
/// Turns red where `write_wire` stops calling `value_checks`, or the check
/// reads another value than the source's.
#[test]
fn a_rust_encode_refuses_a_value_that_breaks_a_rule_before_its_first_byte() {
    let code = rust_unit();
    for held in [
        "if !(1..=127).contains(&src.header()) {",
        "if !(1..=65520).contains(&src.port()) {",
        "if src.level() > 100 {",
        "if src.count() < 1 {",
        "if ::sce_forge_runtime::codec::all_zero(src.key().inner()) {",
        "if ::sce_forge_runtime::codec::all_zero(src.token().inner()) {",
        "return Err(CodecError::ValueOutOfRange);",
        "return Err(CodecError::BytesAllZero);",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
    // Every function that writes the header checks the last field first.
    let writes: Vec<usize> = code
        .match_indices("w.write_u8(")
        .map(|(at, _)| at)
        .collect();
    assert!(!writes.is_empty(), "the encode writes the header:\n{code}");
    for at in writes {
        let start = code[..at].rfind("fn ").expect("a write is in a function");
        assert!(
            code[start..at].contains("all_zero(src.token().inner())"),
            "a write before the token is checked:\n{}",
            &code[start..at]
        );
    }
}

/// A gated field is held to its rule where the frame holds it: its decode's
/// local and its source's read are each an `Option`.
///
/// Turns red where `value_check_stmt` or `value_checks` tests a gated
/// field's `Option` as the value it holds.
#[test]
fn a_gated_field_is_held_to_its_rule_where_the_frame_holds_it() {
    let gated = codec(
        r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_port" bit="0"/>
      <sce:flag name="has_key" bit="1"/>
    </sce:flags>
    <sce:field id="port" sce:type="uint16" sce:byte="1" sce:bit-size="16" sce:range="1.." sce:present-if="header.has_port"/>
    <sce:field id="key" sce:type="bytes" sce:byte="3" sce:bit-size="tail" sce:max-size="8" sce:nonzero="true" sce:present-if="header.has_key"/>"#,
    );
    let code = sce_build::compile_forge_with_imports(
        &gated,
        sce_build::DocumentLabel::symmetric("ranged_frame"),
        Language::Rust,
        &resources(),
        &options(Language::Rust),
    )
    .unwrap_or_else(|e| panic!("the gated frame generates for Rust: {:?}", e.error))
    .files
    .into_iter()
    .next()
    .map(|(_, code)| code)
    .expect("the gated frame generates a unit");
    for held in [
        "if port.is_some_and(|_v| _v < 1) {",
        "if key.is_some_and(|_v| ::sce_forge_runtime::codec::all_zero(&_v)) {",
        "if src.port().is_some_and(|_v| _v < 1) {",
        "if src.key().is_some_and(|_v| ::sce_forge_runtime::codec::all_zero(_v.inner())) {",
    ] {
        assert!(code.contains(held), "{held:?} is not in:\n{code}");
    }
}

/// Turns red where a backend that prints no rule writes a codec that states
/// one, or names it otherwise than by the field and the attribute.
#[test]
fn a_backend_that_prints_no_rule_refuses_the_codec_by_name() {
    for &lang in Language::ALL {
        // The Rust and the C11 printer print each rule.
        if matches!(lang, Language::Rust | Language::C11) {
            continue;
        }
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

/// The C11 header the codec fixture `codec_value_constraints` generates.
fn c11_header() -> String {
    let name = "codec_value_constraints";
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::C11, &[], &options(Language::C11))
        .unwrap_or_else(|e| panic!("{name} generates for C11: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.h"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{name}.h`"))
}

/// The C11 decode holds each number to its rule where it reads it into its
/// member, an end the type holds already left out, and each byte string by the
/// runtime's `sce_forge_all_zero` of the frame's bytes, before they are held.
///
/// Turns red where the C template drops `value_check` after a streamed read,
/// `c11_value_broken` compares another end or keeps an end the type holds, or
/// `c11_take_bytes` holds the bytes before it judges them.
#[test]
fn a_c11_decode_holds_a_frame_to_each_rule() {
    let text = c11_header();
    for held in [
        "if (out->header < 1 || out->header > 127) return SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE;",
        "if (out->port < 1 || out->port > 65520) return SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE;",
        "if (out->level > 100) return SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE;",
        "if (out->count < 1) return SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE;",
    ] {
        assert!(text.contains(held), "{held:?} is not in:\n{text}");
    }
    // `level` is narrowed at its most end alone, which leaves its least, the
    // least value of a `uint8_t`, out.
    assert!(!text.contains("out->level < 0"), "{text}");
    // The key and the token are each judged off the bytes the cursor peeked,
    // before they are copied into the value's array.
    let judged = "if (sce_forge_all_zero(raw, _n)) return SCE_FORGE_CODEC_BYTES_ALL_ZERO;";
    assert_eq!(text.matches(judged).count(), 2, "{text}");
    for (at, _) in text.match_indices(judged) {
        let copied = text[at..]
            .find("memcpy(out->")
            .expect("the bytes are copied");
        let advanced = text[at..]
            .find("sce_forge_cursor_advance(cursor, _n)")
            .expect("the cursor is advanced past the bytes");
        assert!(
            copied < advanced,
            "the bytes are judged before they are held:\n{text}"
        );
    }
}

/// The C11 encode over a source refuses a value that breaks a rule before it
/// writes a byte, by the test its decode makes of what the source presents.
///
/// Turns red where `c11_source::encode_source` stops calling `value_checks`,
/// or the check reads another value than the source's.
#[test]
fn a_c11_encode_refuses_a_value_that_breaks_a_rule_before_its_first_byte() {
    let text = c11_header();
    let refused = |test: &str, status: &str| {
        format!("    if ({test}) {{\n        return {status};\n    }}\n")
    };
    let range = "SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE";
    let zero = "SCE_FORGE_CODEC_BYTES_ALL_ZERO";
    let checks = [
        refused("_e_header < 1 || _e_header > 127", range),
        refused("_e_port < 1 || _e_port > 65520", range),
        refused("_e_level > 100", range),
        refused("_e_count < 1", range),
        refused("sce_forge_all_zero(_e_key.data, _e_key.len)", zero),
        refused("sce_forge_all_zero(_e_token.data, _e_token.len)", zero),
    ];
    let start = text
        .find("_encode_source(const ")
        .expect("the header prints its encode over a source");
    let encode = &text[start..];
    let first_write = encode
        .find("SCE_FORGE_TRY_WRITE(sce_forge_writer_write")
        .expect("the encode writes the frame");
    for check in &checks {
        let at = encode
            .find(check.as_str())
            .unwrap_or_else(|| panic!("{check:?} is not in:\n{encode}"));
        assert!(
            at < first_write,
            "{check:?} is after the first write:\n{encode}"
        );
    }
}

/// A C11 program over the printed header reads the frames of the fixture's
/// comment, refuses a frame that breaks each rule with the status the rule
/// names, writes back what it read, and refuses each value that breaks a rule.
const C11_DRIVER: &str = r#"
#include <stdio.h>
#include <string.h>

#include "codec_value_constraints.h"

static int failures = 0;

#define CHECK(cond, what)                                    \
    do {                                                     \
        if (!(cond)) {                                       \
            fprintf(stderr, "FAIL: %s\n", what);             \
            ++failures;                                      \
        }                                                    \
    } while (0)

/* The decode answers `status` for the frame `bytes`. */
#define ANSWERS(bytes, status, what)                                          \
    do {                                                                      \
        static codec_value_constraints_t out_;                                \
        memset(&out_, 0, sizeof out_);                                        \
        sce_forge_cursor_t at_ = sce_forge_cursor_init(bytes, sizeof bytes);  \
        CHECK(codec_value_constraints_decode(&at_, &out_) == (status), what); \
    } while (0)

/* The encode of `v` answers `status`. */
static sce_forge_codec_status_t encoded(const codec_value_constraints_t *v) {
    uint8_t buf[64];
    size_t n = 0;
    return codec_value_constraints_encode_to_buf(v, buf, sizeof buf, &n);
}

int main(void) {
    static const uint8_t least[] = {0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t inside[] = {0x25, 0x12, 0x34, 0x32, 0x02, 0xAC, 0x02, 0x00, 0x07, 0x09, 0x00};
    ANSWERS(least, SCE_FORGE_CODEC_OK, "the least end of each range is read");

    codec_value_constraints_t v;
    memset(&v, 0, sizeof v);
    sce_forge_cursor_t at = sce_forge_cursor_init(inside, sizeof inside);
    CHECK(codec_value_constraints_decode(&at, &v) == SCE_FORGE_CODEC_OK && v.header == 0x25u &&
              v.port == 0x1234u && v.level == 0x32u && v.count == 300u && v.key_len == 2u &&
              v.key[0] == 0x00u && v.key[1] == 0x07u && v.token_len == 2u && v.token[0] == 0x09u &&
              v.token[1] == 0x00u,
          "a value inside each range is read");
    uint8_t buf[64];
    size_t n = 0;
    CHECK(codec_value_constraints_encode_to_buf(&v, buf, sizeof buf, &n) == SCE_FORGE_CODEC_OK &&
              n == sizeof inside && memcmp(buf, inside, n) == 0,
          "the value read is written back");

    static const uint8_t header_zero[] = {0x00, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t header_past[] = {0x80, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t port_zero[] = {0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t port_past[] = {0x01, 0xFF, 0xF1, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t level_past[] = {0x01, 0x00, 0x01, 0x65, 0x01, 0x01, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t count_zero[] = {0x01, 0x00, 0x01, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t key_zero[] = {0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01};
    static const uint8_t key_empty[] = {0x01, 0x00, 0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01};
    static const uint8_t token_zero[] = {0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00};
    static const uint8_t token_empty[] = {0x01, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01};
    ANSWERS(header_zero, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "header 0 is refused");
    ANSWERS(header_past, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "header 0x80 is refused");
    ANSWERS(port_zero, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "port 0 is refused");
    ANSWERS(port_past, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "port 0xFFF1 is refused");
    ANSWERS(level_past, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "level 101 is refused");
    ANSWERS(count_zero, SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "count 0 is refused");
    ANSWERS(key_zero, SCE_FORGE_CODEC_BYTES_ALL_ZERO, "a key of zeros is refused");
    ANSWERS(key_empty, SCE_FORGE_CODEC_BYTES_ALL_ZERO, "an empty key is refused");
    ANSWERS(token_zero, SCE_FORGE_CODEC_BYTES_ALL_ZERO, "a token of zeros is refused");
    ANSWERS(token_empty, SCE_FORGE_CODEC_BYTES_ALL_ZERO, "an empty token is refused");

    codec_value_constraints_t w = v;
    w.header = 0x80u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "a header of 0x80 is not written");
    w = v;
    w.port = 0u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "a port of 0 is not written");
    w = v;
    w.level = 101u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "a level of 101 is not written");
    w = v;
    w.count = 0u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE, "a count of 0 is not written");
    w = v;
    w.key[1] = 0x00u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_BYTES_ALL_ZERO, "a key of zeros is not written");
    w = v;
    w.token_len = 0u;
    CHECK(encoded(&w) == SCE_FORGE_CODEC_BYTES_ALL_ZERO, "an empty token is not written");

    return failures == 0 ? 0 : 1;
}
"#;

/// A program over the printed header compiles as C11 with the strictest
/// warnings, each decode refuses a frame that breaks a rule with the status
/// that rule names, and each encode refuses a value that breaks one.
///
/// Turns red where the header stops compiling (a comparison the type decides,
/// a status the runtime does not declare), where the C template or
/// `c11_take_bytes` drops a decode's check, or where the encode writes a value
/// that breaks a rule.
#[test]
fn a_c11_program_holds_frames_and_values_to_their_rules() {
    let dir = tempfile::tempdir().expect("tempdir");
    let name = "codec_value_constraints";
    let path = resources().join(format!("{name}.scxml"));
    let output = sce_build::compile_forge_file(&path, Language::C11, &[], &options(Language::C11))
        .unwrap_or_else(|e| panic!("{name} generates for C11: {:?}", e.error));
    for (file, text) in output.files {
        std::fs::write(dir.path().join(file), text).expect("write a generated file");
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
        "the driver compiles against the printed header:\n{}",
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

/// A C11 codec whose rule narrows an element a gate decides is refused by
/// name, the field and the form named, rather than written without the rule.
///
/// Turns red where `c11_source::positional_forms` stops naming such a field,
/// or `codec_construct_refusal` stops asking `value_constraint_unprinted`.
#[test]
fn a_c11_codec_refuses_a_rule_of_a_gated_element_by_name() {
    let gated = codec(
        r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_port" bit="0"/>
    </sce:flags>
    <sce:field id="port" sce:type="uint16" sce:byte="1" sce:bit-size="16" sce:range="1.." sce:present-if="header.has_port"/>"#,
    );
    let detail = match refused(&gated, Language::C11).error {
        ForgeError::Generate(boxed) => match *boxed {
            sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => detail,
            other => panic!("expected generate/unsupported-feature, got {other:?}"),
        },
        other => panic!("expected generate/unsupported-feature, got {other:?}"),
    };
    assert_eq!(
        detail,
        "codec 'ranged_frame': the field 'port' narrows the values a frame holds in it \
         (sce:range=\"1..\"), which has no C11 lowering yet: the C11 printer prints it only \
         from the codec's plan, which uses field 'port': a rule of the values of an element \
         a gate decides"
    );
}
