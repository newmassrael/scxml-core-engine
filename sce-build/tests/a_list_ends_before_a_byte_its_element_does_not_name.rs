// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0100 §5: a list ends before a byte its element does not name
//! (`<sce:repeat until="unmatched">`). The parser reads `until`, which takes the
//! one value `unmatched`, excludes `count` and `until-eof` and asks for
//! `max-count`. The build holds the element to a variant on a peek-byte flag
//! with no default arm and no field before it, and the bytes that begin an
//! element to be disjoint from those that begin what follows the list; such a
//! variant used anywhere else is judged where it is used. The Rust printer
//! reads the list by peeking each byte, and the element's own decode answers a
//! byte it names nothing for with `TagUnmatched`; every other backend refuses
//! the codec by name.

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::model::{BitSize, CodecModel, CountRef, ForgeDocument};
use sce_build::generator::Language;

/// A codec named `listing_frame` whose datamodel is `{body}`, importing the
/// tree's fixtures.
fn codec(body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="listing_frame">
  <sce:import src="codec_repeat_until_unmatched_message.scxml" kind="codec" as="message"/>
  <sce:import src="codec_repeat_until_unmatched_tail.scxml" kind="codec" as="tail"/>
  <sce:import src="codec_variant_refuse_short.scxml" kind="codec" as="short"/>
  <sce:import src="codec_variant_peek_basic.scxml" kind="codec" as="peek_basic"/>
  <sce:import src="codec_zenoh_network_envelope.scxml" kind="codec" as="envelope"/>
  <datamodel>
    <sce:field id="sn" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// The list of messages the tests read, of `attributes`.
fn list(attributes: &str) -> String {
    format!(r#"<sce:repeat id="messages" type="message" sce:byte="1" {attributes}/>"#)
}

fn parse(xml: &str) -> Result<CodecModel, ForgeError> {
    match sce_build::forge::parser::parse_forge(
        xml,
        sce_build::DocumentLabel::symmetric("listing_frame"),
    ) {
        Ok(Some(ForgeDocument::Codec(m))) => Ok(m),
        Ok(_) => panic!("the document is a codec"),
        Err(located) => Err(located.error),
    }
}

/// The validation refusal `xml` is parsed to.
fn refused_at_parse(xml: &str) -> ValidationError {
    match parse(xml) {
        Err(ForgeError::Validation(boxed)) => *boxed,
        Err(other) => panic!("expected a validation refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, the document parsed"),
    }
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

/// Generating `xml` for Rust, with the tree's fixtures as its imports.
fn compile(
    xml: &str,
) -> Result<sce_build::generator::GeneratedOutput, sce_build::forge::error::Located<ForgeError>> {
    sce_build::compile_forge_with_imports(
        xml,
        sce_build::DocumentLabel::symmetric("listing_frame"),
        Language::Rust,
        &resources(),
        &options(Language::Rust),
    )
}

/// The validation refusal generating `xml` for Rust is refused with.
fn refused_at_build(xml: &str) -> ValidationError {
    match compile(xml).err().map(|e| e.error) {
        Some(ForgeError::Validation(boxed)) => *boxed,
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

/// The Rust unit the fixture `name` generates.
fn rust_unit(name: &str) -> String {
    let path = resources().join(format!("{name}.scxml"));
    sce_build::compile_forge_file(&path, Language::Rust, &[], &options(Language::Rust))
        .unwrap_or_else(|e| panic!("{name} generates for Rust: {:?}", e.error))
        .files
        .into_iter()
        .find(|(file, _)| *file == format!("{name}.rs"))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{name} generates `{name}.rs`"))
}

/// Turns red where `parse_codec_repeat_from_node` stops reading
/// `until="unmatched"` as its own form of list.
#[test]
fn until_unmatched_is_a_form_of_list() {
    let model =
        parse(&codec(&list(r#"until="unmatched" max-count="3""#))).expect("the list parses");
    let messages = model
        .fields
        .iter()
        .find(|f| f.id == "messages")
        .expect("the codec has the list");
    assert!(
        matches!(
            messages.bit_size,
            BitSize::Repeat {
                count_ref: CountRef::UntilUnmatched
            }
        ),
        "{:?}",
        messages.bit_size
    );
    assert_eq!(messages.max_count, Some(3));
}

/// Turns red where the grammar lets `until` take another value, or the parser
/// lets it stand beside `count` or `until-eof` or lets a list ended by
/// lookahead through with no bound.
#[test]
fn until_takes_one_value_one_form_and_a_bound() {
    match parse(&codec(&list(r#"until="eof" max-count="3""#))) {
        Err(ForgeError::Xml(error)) => {
            let text = format!("{error:?}");
            assert!(
                text.contains("SchemaValidation") && text.contains("attribute 'until'"),
                "{text}"
            );
        }
        other => panic!("expected the schema's refusal of until, got {other:?}"),
    }
    for other_form in [r#"count="sn""#, r#"until-eof="true""#] {
        match refused_at_parse(&codec(&list(&format!(
            r#"{other_form} until="unmatched" max-count="3""#
        )))) {
            ValidationError::ExactlyOneAttribute { alternatives, .. } => assert_eq!(
                alternatives,
                vec![
                    "count".to_string(),
                    "until-eof".to_string(),
                    "until".to_string()
                ]
            ),
            other => panic!("expected one form of list, got {other:?}"),
        }
    }
    match refused_at_parse(&codec(&list(r#"until="unmatched""#))) {
        ValidationError::MissingAttribute { element, attr } => {
            assert_eq!(element, r#"<sce:repeat id='messages' until="unmatched">"#);
            assert_eq!(attr, "max-count");
        }
        other => panic!("expected the bound asked for, got {other:?}"),
    }
}

/// Turns red where `validate_cross_codec_until_unmatched_lists` takes an
/// element that is no variant, dispatches on no peeked byte, or has a default
/// arm.
#[test]
fn the_element_is_a_variant_on_a_peeked_byte_without_a_default() {
    let reason = |element: &str| {
        let xml = codec(&format!(
            r#"<sce:repeat id="messages" type="{element}" sce:byte="1" until="unmatched" max-count="3"/>"#
        ));
        match refused_at_build(&xml) {
            ValidationError::CodecRepeatUntilUnmatchedElement {
                field,
                element: named,
                reason,
                ..
            } => {
                assert_eq!((field.as_str(), named.as_str()), ("messages", element));
                reason
            }
            other => panic!("expected codec/repeat-until-unmatched-element, got {other:?}"),
        }
    };
    assert_eq!(
        reason("short"),
        "the codec 'codec_variant_refuse_short' has no <sce:variant>"
    );
    assert_eq!(
        reason("envelope"),
        "the variant of 'codec_zenoh_network_envelope' has a <sce:default>, which takes \
         every byte no arm names, so the list would end before none"
    );
    // A variant on a peeked byte whose arms cover its domain is an element:
    // the list ends at the end of its scope.
    compile(&codec(
        r#"<sce:repeat id="messages" type="peek_basic" sce:byte="1" until="unmatched" max-count="3"/>"#,
    ))
    .expect("a variant on a peeked byte without a default is an element");
}

/// Turns red where the FIRST and FOLLOW check stops counting a refused tag as
/// the element's, reads the first byte of what follows otherwise, or misses
/// what follows a list that ends an embedded codec.
#[test]
fn the_bytes_that_begin_an_element_and_what_follows_are_disjoint() {
    let ambiguous = |body: &str| match refused_at_build(&codec(body)) {
        ValidationError::CodecRepeatUntilUnmatchedAmbiguous {
            field,
            follower,
            tags,
            ..
        } => (field, follower, tags),
        other => panic!("expected codec/repeat-until-unmatched-ambiguous, got {other:?}"),
    };
    let after = |fixed: &str| {
        format!(
            r#"{}
    <sce:field id="next" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:fixed="{fixed}"/>"#,
            list(r#"until="unmatched" max-count="3""#)
        )
    };
    assert_eq!(
        ambiguous(&after("0x1d")),
        (
            "messages".to_string(),
            "the field 'next'".to_string(),
            vec!["0x1d".to_string()]
        )
    );
    // A byte of a refused id is the element's: a frame that holds it after the
    // list is refused, so it cannot begin what follows.
    assert_eq!(ambiguous(&after("0x3f")).2, vec!["0x1f".to_string()]);
    compile(&codec(&after("0x04"))).expect("the id 4 names no message");

    // A list that ends an embedded codec is followed by what follows the embed.
    let embedded = r#"<sce:embed id="frame" type="tail" sce:byte="1"/>
    <sce:field id="next" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:fixed="0x1e"/>"#;
    assert_eq!(
        ambiguous(embedded),
        (
            "frame.messages".to_string(),
            "the field 'next'".to_string(),
            vec!["0x1e".to_string()]
        )
    );
    compile(&codec(&embedded.replace("0x1e", "0x04"))).expect("the id 4 names no message");
}

/// Turns red where `validate_cross_codec_peek_variant_uses` stops judging a
/// variant on a peeked byte with no default where it is used, or judges it as
/// the element of a list ended by lookahead.
#[test]
fn a_variant_on_a_peeked_byte_without_a_default_is_judged_where_it_is_used() {
    match refused_at_build(&codec(r#"<sce:embed id="m" type="message" sce:byte="1"/>"#)) {
        ValidationError::CodecVariantArmUnreachable {
            tag_field,
            domain_size,
            left,
            ..
        } => {
            assert_eq!(tag_field, "peek.mid");
            assert_eq!(domain_size, Some(32));
            assert_eq!(
                left.as_deref(),
                Some(
                    "the tag 0x0 of 'codec_repeat_until_unmatched_message' reaches no arm and \
                     no refusal where the embed 'm' uses it"
                )
            );
        }
        other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
    }
    match refused_at_build(&codec(
        r#"<sce:repeat id="messages" type="message" sce:byte="1" until-eof="true" max-count="3"/>"#,
    )) {
        ValidationError::CodecVariantArmUnreachable { left, .. } => {
            assert!(
                left.as_deref()
                    .is_some_and(|left| left.ends_with("where the list 'messages' uses it")),
                "{left:?}"
            );
        }
        other => panic!("expected codec/variant-arm-unreachable, got {other:?}"),
    }
    // The element's own document leaves the tags to the lists that read it.
    rust_unit("codec_repeat_until_unmatched_message");
}

/// Turns red where the Rust decode of a list ended by lookahead stops peeking
/// each byte through the reader, or the element's decode stops answering a tag
/// it names nothing for with `TagUnmatched`.
#[test]
fn the_rust_decode_peeks_each_byte_before_it_reads_an_element() {
    let list = rust_unit("codec_repeat_until_unmatched");
    assert!(list.contains(".unmatched_entry("), "{list}");
    let element = rust_unit("codec_repeat_until_unmatched_message");
    assert!(
        element.contains("_ => cursor.fail(CodecError::TagUnmatched),"),
        "{element}"
    );
}

/// Turns red where a backend that prints no list ended by lookahead writes a
/// codec that holds one, or names it otherwise than by the list.
#[test]
fn a_backend_that_prints_no_such_list_refuses_the_codec_by_name() {
    let path = resources().join("codec_repeat_until_unmatched_tail.scxml");
    for &lang in Language::ALL {
        if matches!(lang, Language::Rust) {
            continue;
        }
        let detail = match sce_build::compile_forge_file(&path, lang, &[], &options(lang))
            .err()
            .unwrap_or_else(|| panic!("{lang:?} generated a list it does not print"))
            .error
        {
            ForgeError::Generate(boxed) => match *boxed {
                GenerateError::UnsupportedFeature { detail, .. } => detail,
                other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
            },
            other => panic!("{lang:?}: expected generate/unsupported-feature, got {other:?}"),
        };
        assert_eq!(
            detail,
            format!(
                "codec 'codec_repeat_until_unmatched_tail': the <sce:repeat id='messages' \
                 until=\"unmatched\">, which ends before a byte its element names no arm for, \
                 has no {lang:?} lowering yet"
            )
        );
    }
}
