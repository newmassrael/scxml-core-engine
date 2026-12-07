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
use sce_build::forge::link_framing::{frame_length, FrameLength};
use sce_build::forge::model::{CodecModel, ForgeDocument, FramerLength, LengthCounts, LinkModel};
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

/// The link's length field, counting what follows the header.
fn following(field: &str) -> FramerLength {
    FramerLength {
        field: field.to_string(),
        counts: LengthCounts::Following,
    }
}

/// The consumer's framer states its frame's length in its header: eight bytes,
/// the length of the payload a big-endian 32-bit field at byte 4. Red if the
/// judge reads the header's length, the field's offset, width or byte order
/// wrong.
#[test]
fn the_consumer_s_framer_states_its_frame_length_in_its_header() {
    let frame = frame_length(
        &codec(&read("stream_header_frame.scxml")),
        &following("payload_length"),
    )
    .expect("the framer's header states the length");
    assert_eq!(
        frame,
        FrameLength {
            header: 8,
            field: "payload_length".to_string(),
            offset: 4,
            width: 4,
            big_endian: true,
            counts: LengthCounts::Following,
            framer_is_header: false,
        }
    );
}

/// A framer of a header alone states its frame's length by a field of it, in
/// the document's byte order, and is its header: its decode of the header's
/// bytes judges the header. Red if `framer_is_header` counts a field past the
/// header, or none.
#[test]
fn a_header_only_framer_states_its_length_by_a_field_of_it() {
    let frame = frame_length(
        &codec(&read("link_events_frame.scxml")),
        &following("payload_len"),
    )
    .expect("the framer's header states the length");
    assert_eq!(frame.header, 3);
    assert_eq!(frame.offset, 1);
    assert_eq!(frame.width, 2);
    assert!(!frame.big_endian, "the document's order is little-endian");
    assert!(frame.framer_is_header, "every field is the header's");
}

/// A field the header does not place states no length: the payload follows a
/// field of no fixed width, the payload itself.
#[test]
fn a_field_the_header_does_not_place_is_refused() {
    let why = frame_length(
        &codec(&read("stream_header_frame.scxml")),
        &following("payload"),
    )
    .expect_err("the payload is not placed by the header");
    assert!(why.contains("not placed by the header alone"), "{why}");
}

/// A field the framer does not have is refused by its name.
#[test]
fn a_field_the_framer_does_not_have_is_refused() {
    let why = frame_length(
        &codec(&read("stream_header_frame.scxml")),
        &following("length"),
    )
    .expect_err("no such field");
    assert!(why.contains("no field 'length'"), "{why}");
}

/// A length carried by a signed field is refused: a length is a count.
#[test]
fn a_length_carried_by_a_signed_field_is_refused() {
    let text = read("stream_header_frame.scxml").replace(
        r#"<sce:field id="payload_type" sce:type="uint16""#,
        r#"<sce:field id="payload_type" sce:type="int16""#,
    );
    let why = frame_length(&codec(&text), &following("payload_type"))
        .expect_err("a signed length is refused");
    assert!(why.contains("no unsigned integer"), "{why}");
}

/// The length field is read from the framer's element, counting what follows
/// the header unless it says it counts the frame; a link that names none
/// frames by a prefix of its own.
#[test]
fn the_length_field_is_read_from_the_framer_s_element() {
    assert_eq!(
        link(&read("link_events_stream.scxml")).framer_length,
        Some(following("payload_length"))
    );
    assert_eq!(link(&read("link_events_session.scxml")).framer_length, None);
    let frame = read("link_events_stream.scxml").replace(
        r#"length-field="payload_length""#,
        r#"length-field="payload_length" length-counts="frame""#,
    );
    assert_eq!(
        link(&frame).framer_length.map(|length| length.counts),
        Some(LengthCounts::Frame)
    );
}

/// What a length counts, written with no length field, is refused.
#[test]
fn a_count_with_no_length_field_is_refused() {
    let text = read("link_events_stream.scxml").replace(
        r#"length-field="payload_length""#,
        r#"length-counts="frame""#,
    );
    match parse_forge(&text, label("link")) {
        Err(located) => match located.error {
            ForgeError::Validation(refused) => match *refused {
                ValidationError::AttributeRuleViolated { attr, .. } => {
                    assert_eq!(attr, "length-counts");
                }
                other => panic!("refused, but not by the attribute's rule: {other:?}"),
            },
            other => panic!("refused, but not by validation: {other:?}"),
        },
        Ok(other) => panic!("a count with no field is refused, got {other:?}"),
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

/// A link that names a length field its framer's header does not place is
/// refused by its own code, naming the link, the framer, the field and what
/// breaks it.
#[test]
fn a_link_framed_by_a_field_the_header_does_not_place_is_refused() {
    let edited = read("link_events_stream.scxml").replace(
        r#"length-field="payload_length""#,
        r#"length-field="payload""#,
    );
    let refused = generate_link(&[("link_events_stream.scxml", edited)], Language::Rust)
        .map(|_| ())
        .expect_err("the link is refused");
    match refused {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::LinkFramingLengthField {
                link_name,
                framer_alias,
                length_field,
                why,
            } => {
                assert_eq!(link_name, "link_events_stream");
                assert_eq!(framer_alias, "stream_header_frame");
                assert_eq!(length_field, "payload");
                assert!(why.contains("not placed by the header alone"), "{why}");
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

/// The one file of the committed link for `language`.
fn stream_link(language: Language) -> String {
    let generated = generate_link(&[], language)
        .unwrap_or_else(|refused| panic!("the stream link generates for {language:?}: {refused}"));
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

fn assert_has(code: &str, needle: &str) {
    assert!(
        code.contains(needle),
        "expected `{needle}` in the generated link; full source:\n{code}"
    );
}

/// The Rust link reads the stream by the length its framer's header states:
/// eight bytes, the length a big-endian four-byte field at byte 4, counting
/// what follows the header; the framer reads past its header (its payload),
/// so it judges a frame once the whole of it is read and no header alone; and
/// a row decodes the bytes after the header, not after the framer's value.
/// Red if `FRAME_LENGTH` or `header_ok` is written from another fact, or the
/// row decodes behind the framer's cursor.
#[test]
fn the_rust_stream_link_reads_by_its_framer_s_header() {
    let code = stream_link(Language::Rust);
    assert_has(
        &code,
        "use sce_link_runtime::stream::{Counts, Deframe, HeaderLength, Read};",
    );
    assert_has(
        &code,
        "pub const FRAME_LENGTH: HeaderLength = HeaderLength {\n    header: 8,\n    offset: 4,\n    \
         width: 4,\n    big_endian: true,\n    counts: Counts::Following,\n};",
    );
    assert_has(&code, "fn header_ok(_header: &[u8]) -> bool {\n    true\n}");
    assert_has(&code, "slot: &mut [u8],");
    assert_has(&code, "deframe: Deframe::new(),");
    assert_has(
        &code,
        "let mut body = SceCursor::new(frame.get(8..).unwrap_or_default());",
    );
    assert_has(
        &code,
        "path: LinkEventsStreamRefusalPath::StreamHeaderMessage,",
    );
    assert_has(&code, "pub fn is_lost(&self) -> bool {");
    // Both rows have a `when`, so a frame of another type is unmatched.
    assert_has(&code, "path: LinkEventsStreamRefusalPath::NoRow,");
}

/// The C11 link reads the stream as the Rust one does.
#[test]
fn the_c11_stream_link_reads_by_its_framer_s_header() {
    let code = stream_link(Language::C11);
    assert_has(&code, "#include \"sce/forge/link_stream.h\"");
    assert_has(
        &code,
        "    length.header = 8u;\n    length.offset = 4u;\n    length.width = 4u;",
    );
    assert_has(
        &code,
        "    length.big_endian = true;\n    length.counts = SCE_LINK_COUNTS_FOLLOWING;",
    );
    assert_has(&code, "    sce_link_deframe_t deframe;");
    assert_has(&code, "sce_link_deframe_init(&self->deframe);");
    assert_has(
        &code,
        "sce_forge_cursor_t body = sce_forge_cursor_init(data + 8u, len - 8u);",
    );
    assert_has(
        &code,
        "uint8_t *slot, size_t slot_len, uint32_t deadline_us,",
    );
    assert_has(&code, "LINK_EVENTS_STREAM_REFUSAL_PATH_NO_ROW,");
}
