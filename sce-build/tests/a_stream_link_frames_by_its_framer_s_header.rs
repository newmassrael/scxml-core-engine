// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A stream link frames by a prefix of its own or by its framer's header
//! (docs/adr/0111, amendment of 2026-12-07).
//!
//! The committed documents are
//! `tests/forge/conformance/link_events/link_events_stream.scxml`, a link that
//! frames by its framer's header, and the framer and the payload codec it
//! reads, `stream_header_frame.scxml` and `stream_header_message.scxml`, a
//! consumer's fixture kept as it was given. Each refusal is a copy of them
//! with the one thing it breaks edited in.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_framing::{frame_length, FrameLength, LengthField};
use sce_build::forge::model::{CodecModel, ForgeDocument, LinkFraming, LinkModel};
use sce_build::forge::parser::parse_forge;
use sce_build::generator::Language;
use sce_build::DocumentLabel;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(name)).expect("read a committed document")
}

fn label(name: &str) -> DocumentLabel<'_> {
    DocumentLabel {
        identifier: name,
        diagnostic_label: name,
    }
}

fn codec(text: &str) -> CodecModel {
    match parse_forge(text, label("frame")) {
        Ok(Some(ForgeDocument::Codec(m))) => m,
        other => panic!("expected a codec, got {other:?}"),
    }
}

fn link(text: &str) -> LinkModel {
    match parse_forge(text, label("link")) {
        Ok(Some(ForgeDocument::Link(m))) => m,
        other => panic!("expected a link, got {other:?}"),
    }
}

/// The framer with its payload field's line replaced by `payload`.
fn framer_with_payload(payload: &str) -> String {
    let committed = read("stream_header_frame.scxml");
    let line = r#"<sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="length-ref"
               sce:length-field="payload_length" sce:max-size="4100"/>"#;
    assert!(
        committed.contains(line),
        "the committed framer declares its payload so"
    );
    committed.replace(line, payload)
}

/// The documents of the committed link, each replaced where `edited` names it,
/// written to a directory of their own, and the link generated for `language`.
fn generate_link(
    edited: &[(&str, String)],
    language: Language,
) -> Result<sce_build::generator::GeneratedOutput, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in [
        "link_events_stream.scxml",
        "stream_header_frame.scxml",
        "stream_header_message.scxml",
    ] {
        let text = edited
            .iter()
            .find(|(edited, _)| *edited == name)
            .map_or_else(|| read(name), |(_, text)| text.clone());
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    sce_build::compile_forge_file(
        &dir.path().join("link_events_stream.scxml"),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .map_err(|located| located.error)
}

/// The consumer's framer states its frame's length in its header: eight bytes,
/// the length of the payload a big-endian 32-bit field at byte 4, the payload
/// held to its bound. Red if the judge reads the length field's offset, width
/// or byte order wrong, or takes the payload's bound from the field's width.
#[test]
fn the_consumer_s_framer_states_its_frame_length_in_its_header() {
    let frame = frame_length(&codec(&read("stream_header_frame.scxml")))
        .expect("the framer frames a stream by its header");
    assert_eq!(
        frame,
        FrameLength {
            header: 8,
            length: Some(LengthField {
                field: "payload_length".to_string(),
                offset: 4,
                width: 4,
                big_endian: true,
                adjust: 0,
            }),
            body_max: 4100,
            body: Some("payload".to_string()),
        }
    );
    assert_eq!(frame.max_frame(), 4108);
}

/// A framer whose every field is of fixed width frames one length: the frame
/// is its header, and no field carries a length.
#[test]
fn a_framer_of_fixed_fields_frames_one_length() {
    let frame = frame_length(&codec(&read("link_events_frame.scxml")))
        .expect("a framer of fixed fields frames a stream");
    assert_eq!(
        frame,
        FrameLength {
            header: 3,
            length: None,
            body_max: 0,
            body: None,
        }
    );
}

/// A length field in little-endian order is read so, and its
/// `sce:length-arith` is the adjustment of the body's length.
#[test]
fn a_little_endian_length_field_and_its_adjustment_are_read() {
    let text = framer_with_payload(
        r#"<sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="length-ref"
               sce:length-field="payload_length" sce:length-arith="1" sce:max-size="4100"/>"#,
    )
    .replace(
        r#"sce:default-endian="big""#,
        r#"sce:default-endian="little""#,
    );
    let frame = frame_length(&codec(&text)).expect("the framer frames a stream");
    let length = frame.length.expect("a field carries the length");
    assert!(!length.big_endian, "the document's order is little-endian");
    assert_eq!(length.adjust, 1);
}

/// A payload that runs to the end of the frame has no length the header
/// states: a stream has no end of frame to run to.
#[test]
fn a_payload_that_runs_to_the_end_is_no_frame_a_header_bounds() {
    let text = framer_with_payload(
        r#"<sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="tail"
               sce:max-size="4100"/>"#,
    );
    let why = frame_length(&codec(&text)).expect_err("a tail is not framed by the header");
    assert!(why.contains("last field 'payload'"), "{why}");
}

/// A payload that states no bound is refused, though its 32-bit length field
/// bounds it: no buffer is made to the width of a length field.
#[test]
fn a_payload_of_no_stated_bound_is_refused() {
    let text = framer_with_payload(
        r#"<sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="length-ref"
               sce:length-field="payload_length"/>"#,
    );
    let why = frame_length(&codec(&text)).expect_err("an unbounded payload is refused");
    assert!(why.contains("states no bound"), "{why}");
}

/// A length carried by a signed field is refused: a length is a count.
#[test]
fn a_length_carried_by_a_signed_field_is_refused() {
    let text = read("stream_header_frame.scxml").replace(
        r#"<sce:field id="payload_length" sce:type="uint32""#,
        r#"<sce:field id="payload_length" sce:type="int32""#,
    );
    let why = frame_length(&codec(&text)).expect_err("a signed length is refused");
    assert!(why.contains("'payload_length'"), "{why}");
}

/// The framing is read from the framer's element: `codec` where the link
/// says so, `prefix` where it says nothing.
#[test]
fn the_framing_is_read_from_the_framer_s_element() {
    assert_eq!(
        link(&read("link_events_stream.scxml")).framing,
        LinkFraming::Codec
    );
    assert_eq!(
        link(&read("link_events_session.scxml")).framing,
        LinkFraming::Prefix
    );
}

/// A framing the grammar does not name is refused at parse, by the schema or
/// by the reader of the element, whichever reads it first; either names the
/// value written.
#[test]
fn a_framing_the_grammar_does_not_name_is_refused() {
    let text =
        read("link_events_stream.scxml").replace(r#"framing="codec""#, r#"framing="length""#);
    match parse_forge(&text, label("link")) {
        Err(located) => {
            let said = located.error.to_string();
            assert!(said.contains("length"), "{said}");
        }
        Ok(other) => panic!("the framing 'length' is refused, got {other:?}"),
    }
}

/// The committed link generates in both lanes that write links.
#[test]
fn the_committed_stream_link_generates() {
    for language in [Language::Rust, Language::C11] {
        if let Err(refused) = generate_link(&[], language) {
            panic!("the stream link generates for {language:?}: {refused}");
        }
    }
}

/// A link that frames by a framer whose header states no length is refused by
/// its own code, naming the link, the framer and what breaks it.
#[test]
fn a_link_framed_by_a_header_that_states_no_length_is_refused() {
    let framer = framer_with_payload(
        r#"<sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="tail"
               sce:max-size="4100"/>"#,
    );
    let refused = generate_link(&[("stream_header_frame.scxml", framer)], Language::Rust)
        .map(|_| ())
        .expect_err("the link is refused");
    match refused {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::LinkCodecFramingUnbounded {
                link_name,
                framer_alias,
                why,
            } => {
                assert_eq!(link_name, "link_events_stream");
                assert_eq!(framer_alias, "stream_header_frame");
                assert!(why.contains("last field 'payload'"), "{why}");
            }
            other => panic!("refused, but not for its framing: {other:?}"),
        },
        other => panic!("refused, but not by validation: {other:?}"),
    }
}

/// The words of the link generation's own refusal.
fn link_refusal(error: ForgeError) -> String {
    match error {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::InvalidConfig(why) => why,
            other => panic!("refused, but not as the link refuses it: {other:?}"),
        },
        other => panic!("refused by something other than generation: {other:?}"),
    }
}

/// Under codec framing a frame is the framer's bytes, so an outbound row
/// encodes by the framer and no other codec.
#[test]
fn an_outbound_row_of_another_codec_is_refused_under_codec_framing() {
    let edited = read("link_events_stream.scxml").replace(
        r#"<sce:outbound event="stream.send" encode="stream_header_frame"/>"#,
        r#"<sce:outbound event="stream.send" encode="stream_header_message"/>"#,
    );
    let why = link_refusal(
        generate_link(&[("link_events_stream.scxml", edited)], Language::Rust)
            .map(|_| ())
            .expect_err("the link is refused"),
    );
    assert!(why.contains("not by the framer"), "{why}");
}

/// Under codec framing the link writes nothing in front of a frame, so a
/// headroom is refused.
#[test]
fn a_headroom_is_refused_under_codec_framing() {
    let edited = read("link_events_stream.scxml").replace(
        "<sce:instances capacity=\"1\"/>",
        "<sce:instances capacity=\"1\"/>\n  <sce:tx-pool ref=\"stream_pool\" headroom=\"4\"/>",
    );
    let why = link_refusal(
        generate_link(&[("link_events_stream.scxml", edited)], Language::Rust)
            .map(|_| ())
            .expect_err("the link is refused"),
    );
    assert!(why.contains("keeps no headroom"), "{why}");
}
