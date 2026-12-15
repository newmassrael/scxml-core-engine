// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0222: a codec may leave the bound of a byte string or a text to the
//! build that compiles its generated tree. The document declares the limit
//! (`<sce:build-limit name="..."/>`), the field's `sce:max-size="name=N"` names
//! it with its default `N`, and every analysis that proves something of the
//! bound proves it of every value the build may give: the most the field's
//! length field carries, at most `u32::MAX`. What the generated tree does with
//! the constant is held by `forge_conformance.rs`, which compiles one tree at
//! two values.

use std::path::{Path, PathBuf};

use sce_build::forge::codec_size::{self, Measure, Unbounded};
use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{CodecModel, ForgeDocument};
use sce_build::forge::term::Atom;
use sce_build::DocumentLabel;

/// The tree's fixtures, where the codec whose schema bound the build fixes is.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// A codec `env` whose root holds `limits` before its data model, and whose
/// data model holds a `uint16` length `len` and `fields` after it.
fn codec(limits: &str, fields: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="env">
  {limits}
  <datamodel>
    <sce:field id="len" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
    {fields}
  </datamodel>
</scxml>"#
    )
}

/// A byte string `payload` whose length `len` gives, bounded by `max_size`.
fn payload(max_size: &str) -> String {
    format!(
        r#"<sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="{max_size}"/>"#
    )
}

/// What `xml` parses to: the codec, or the refusal.
fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(xml, DocumentLabel::symmetric("env")) {
        Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
        Ok(_) => panic!("the document is a codec"),
        Err(located) => Err(located.error),
    }
}

/// The value and the rule of the refusal of the `<sce:build-limit>` `xml`
/// declares.
fn refusal(xml: &str) -> (String, String) {
    match parse(xml) {
        Err(ForgeError::Validation(boxed)) => match *boxed {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                rule,
            } => {
                assert_eq!(
                    (element.as_str(), attr.as_str()),
                    ("<sce:build-limit>", "name")
                );
                (value, rule)
            }
            other => panic!("expected validation/attribute-rule-violated, got {other:?}"),
        },
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed:\n{xml}"),
    }
}

const LIMIT: &str = r#"<sce:build-limit name="payload_max"/>"#;

/// The limit is the document's, and the field it bounds is counted at every
/// value the build may give it: no number at generation (`bound`), the
/// constant it is compared with (`late`), and as its most the most the
/// `uint16` length field carries. Red if the parser does not mark the field,
/// or if `bound` answers the default.
#[test]
fn a_bound_the_build_fixes_is_counted_at_what_its_length_field_carries() {
    let m = parse(&codec(LIMIT, &payload("payload_max=1024"))).expect("the codec parses");
    assert_eq!(m.build_limits, vec!["payload_max".to_string()]);
    let field = m
        .fields
        .iter()
        .find(|f| f.id == "payload")
        .expect("the codec holds the payload");
    assert!(field.max_size_at_build);
    assert_eq!(field.max_size, Some(1024));
    assert_eq!(field.max_size_limit.as_deref(), Some("payload_max"));
    assert_eq!(field.bound(&m.fields), None);
    let limit = field
        .bound_at_build()
        .expect("the field is bounded at the build");
    assert_eq!(limit.name(), "payload_max");
    assert_eq!(limit.constant(), "PAYLOAD_MAX");
    assert_eq!(limit.rust_path(), "super::limits::PAYLOAD_MAX");
    let bound = field
        .length_bound(&m.fields)
        .expect("the length is bounded");
    assert_eq!(bound.late, Some(limit));
    assert_eq!(bound.max, Some(u64::from(u16::MAX)));
}

/// A document that declares no limit keeps its AST: a `name=N` bound that no
/// `<sce:build-limit>` declares is the number `N` (docs/adr/0077 §8), and
/// neither key is written. Red if either is serialized for such a codec.
#[test]
fn a_document_that_declares_no_build_limit_keeps_its_ast() {
    let m = parse(&codec("", &payload("payload_max=1024"))).expect("the codec parses");
    assert!(m.build_limits.is_empty());
    let field = m
        .fields
        .iter()
        .find(|f| f.id == "payload")
        .expect("the codec holds the payload");
    assert!(!field.max_size_at_build);
    assert_eq!(field.bound(&m.fields), Some(1024));
    let ast = serde_json::to_string(&m).expect("the codec serializes");
    assert!(!ast.contains("build_limits"), "{ast}");
    assert!(!ast.contains("max_size_at_build"), "{ast}");
}

/// A limit the document declares and no field names, one declared twice, and
/// a name that is not one of a limit's are each refused, at the
/// `<sce:build-limit>`: the first two by the parser, the third by the grammar,
/// whose pattern is the parser's name rule (`limits::is_name`). Red if any of
/// the three is accepted.
#[test]
fn a_limit_no_field_names_declared_twice_or_misspelled_is_refused() {
    let (value, rule) = refusal(&codec(LIMIT, &payload("1024")));
    assert_eq!(value, "payload_max");
    assert!(
        rule.contains("a name the `sce:max-size=\"name=N\"`"),
        "{rule}"
    );

    let twice = format!("{LIMIT}\n  {LIMIT}");
    let (value, rule) = refusal(&codec(&twice, &payload("payload_max=1024")));
    assert_eq!(value, "payload_max");
    assert!(rule.contains("no other <sce:build-limit>"), "{rule}");

    let misspelled = codec(
        r#"<sce:build-limit name="Payload"/>"#,
        &payload("payload_max=1024"),
    );
    assert!(
        matches!(
            parse(&misspelled),
            Err(ForgeError::Xml(
                sce_build::forge::error::XmlError::SchemaValidation(_)
            ))
        ),
        "a name that is not a limit's is refused by the grammar"
    );
}

/// A list's count named by a limit is refused: the build fixes the bound of a
/// byte string or a text. Red if a `max-count` that names the limit is
/// accepted.
#[test]
fn a_limit_that_bounds_a_list_is_refused() {
    let limits = format!(
        r#"<sce:import src="elem.scxml" kind="codec" as="elem"/>
  {LIMIT}"#
    );
    let list = r#"<sce:repeat id="items" type="elem" sce:byte="2" count="len" max-count="payload_max=8"/>"#;
    let (value, rule) = refusal(&codec(&limits, list));
    assert_eq!(value, "payload_max");
    assert!(
        rule.contains("the field 'items' names it as the bound of a list"),
        "{rule}"
    );
}

/// Two fields named by one limit write one default, and a default the length
/// field cannot carry is refused (a `uint8` length carries at most 255). Red if
/// either is accepted.
#[test]
fn a_limit_of_two_defaults_or_past_its_length_field_is_refused() {
    let two = format!(
        r#"{}
    <sce:field id="rest" sce:type="bytes" sce:byte="3" sce:bit-size="tail"
               sce:max-size="payload_max=512"/>"#,
        payload("payload_max=1024")
    );
    let (_, rule) = refusal(&codec(LIMIT, &two));
    assert!(rule.starts_with("one default for the constant"), "{rule}");
    assert!(rule.contains("1024") && rule.contains("512"), "{rule}");

    let past = codec(
        LIMIT,
        r#"<sce:field id="small" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="small" sce:max-size="payload_max=256"/>"#,
    );
    let (_, rule) = refusal(&past);
    assert!(
        rule.contains("it writes 256, and its length field carries at most 255"),
        "{rule}"
    );
}

/// The frame of a codec whose bound the build fixes has no number at
/// generation; the build states it as a term of that limit, the bytes the limit
/// does not move plus the limit once. `codec_zenoh_encoding_build_limit`
/// writes at most 14 bytes besides its schema (`codec_zenoh_encoding`'s 269
/// less its 255). Red if the size answers the default as a number, or counts
/// the field twice.
#[test]
fn the_frame_of_a_bound_the_build_fixes_is_stated_by_the_build() {
    let xml = std::fs::read_to_string(resources().join("codec_zenoh_encoding_build_limit.scxml"))
        .expect("the resource reads");
    let m = match sce_build::forge::parser::parse_forge(
        &xml,
        DocumentLabel::symmetric("codec_zenoh_encoding_build_limit"),
    ) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        other => panic!(
            "the resource is a codec: {:?}",
            other.map(|_| ()).map_err(|located| located.error)
        ),
    };
    let sized = codec_size::SizedCodec {
        model: m.clone(),
        imports: Default::default(),
        declared: Vec::new(),
        scope: Default::default(),
    };
    match codec_size::largest_encoded_bytes(&sized) {
        Err(Unbounded::AtBuild { subject, limit }) => {
            assert_eq!(limit, "schema_max");
            assert!(subject.contains("schema"), "{subject}");
        }
        other => panic!("no number states the frame at generation: {other:?}"),
    }
    let at_build = codec_size::largest_frame_term_at_build(&m, Measure::LANGUAGE, &mut |_| None)
        .expect("the build states the frame");
    assert_eq!(at_build.at_build(), None, "{at_build}");
    let schema_max = Atom::BuildLimit {
        name: "schema_max".to_string(),
    };
    assert_eq!(at_build.linear(), Some((14, vec![(&schema_max, 1)])));
}
