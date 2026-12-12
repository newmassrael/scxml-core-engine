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
//!
//! Whether a header can be refused is read once, beside the length, and a
//! link whose header nothing refuses generates no path for a lost boundary.
//! The framings that differ in it are `link_events_header.scxml` (a framer
//! whose decode of a header refuses none, its length counting what follows),
//! `link_events_judged.scxml` (a framer whose closed enum refuses a header)
//! and `link_events_counted.scxml` (a length that counts the whole frame).

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_framing::{frame_length, FrameLength, HeaderJudge};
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
        &[],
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
            judge: HeaderJudge::Frame,
        }
    );
    assert!(!frame.loses_boundary(), "the framer judges no header alone");
}

/// A framer of a header alone states its frame's length by a field of it, in
/// the document's byte order, and is its header: its decode of the header's
/// bytes reads it. Its fields are numbers, so the decode refuses no header and
/// a length that counts what follows loses no boundary. Red if the judge
/// counts a field past the header, or none, or holds a number's read to
/// refuse.
#[test]
fn a_header_only_framer_states_its_length_by_a_field_of_it() {
    let frame = frame_length(
        &codec(&read("link_events_frame.scxml")),
        &following("payload_len"),
        &[],
    )
    .expect("the framer's header states the length");
    assert_eq!(frame.header, 3);
    assert_eq!(frame.offset, 1);
    assert_eq!(frame.width, 2);
    assert!(!frame.big_endian, "the document's order is little-endian");
    assert!(frame.framer_is_header(), "every field is the header's");
    assert_eq!(frame.judge, HeaderJudge::Total);
    assert!(!frame.loses_boundary(), "no header can be refused");
}

/// A length that counts the whole frame can state one shorter than the
/// header, so even a header no decode refuses can lose the boundary. Red if
/// `loses_boundary` reads the judge alone.
#[test]
fn a_length_that_counts_the_frame_can_lose_the_boundary() {
    let frame = frame_length(
        &codec(&read("link_events_frame.scxml")),
        &FramerLength {
            field: "payload_len".to_string(),
            counts: LengthCounts::Frame,
        },
        &[],
    )
    .expect("the framer's header states the length");
    assert_eq!(frame.judge, HeaderJudge::Total);
    assert!(frame.loses_boundary(), "a length below the header loses it");
}

/// A field of a closed enum refuses a carrier no variant declares, so the
/// framer's decode can refuse a header, and the judge names the field. The
/// same field of an open enum reads every carrier. Red if `read_is_total`
/// holds every enum total, or none.
#[test]
fn a_closed_enum_in_the_header_can_refuse_it() {
    let framer = codec(&read("link_events_kinded_frame.scxml"));
    let closed = frame_length(&framer, &following("payload_len"), &[])
        .expect("the framer's header states the length");
    assert_eq!(
        closed.judge,
        HeaderJudge::Refusing {
            field: "kind".to_string()
        }
    );
    assert!(closed.framer_refuses_header());
    assert!(
        closed.loses_boundary(),
        "a refused header loses the boundary"
    );
    // An open enum is named by the alias its codec imports it under, which
    // is not the field's name: one document declares a name once.
    let open = frame_length(
        &framer,
        &following("payload_len"),
        &["frame_kind".to_string()],
    )
    .expect("the framer's header states the length");
    assert_eq!(open.judge, HeaderJudge::Total);
    assert!(!open.loses_boundary());
}

/// A field that states the one value every frame holds (`sce:fixed`,
/// docs/adr/0100, section 3) refuses any other, so the framer's decode can
/// refuse a header by it though the field is a number, and the judge names
/// the field. Red if `read_is_total` holds a fixed number total.
#[test]
fn a_fixed_field_in_the_header_can_refuse_it() {
    let plain = r#"<data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
    let text = read("link_events_frame.scxml");
    assert!(text.contains(plain), "the framer's first field is {plain}");
    let fixed = text.replace(
        plain,
        r#"<data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:fixed="0x5A"/>"#,
    );
    let frame = frame_length(&codec(&fixed), &following("payload_len"), &[])
        .expect("the framer's header states the length");
    assert_eq!(
        frame.judge,
        HeaderJudge::Refusing {
            field: "msg_id".to_string()
        }
    );
    assert!(frame.framer_refuses_header());
    assert!(
        frame.loses_boundary(),
        "a header that holds another value loses the boundary"
    );
}

/// The framer the judged link reads is a codec a build generates on its own,
/// as the conformance drivers do, and one document declares a name once: the
/// alias its enum is imported under is not the name of the field that holds
/// it. A link that imports the framer reads its fields and never asks, so
/// only the framer's own generation says so. Red if the alias and a field of
/// the framer share a name.
#[test]
fn the_judged_link_s_framer_generates_on_its_own() {
    for language in [Language::Rust, Language::C11] {
        let generated = sce_build::compile_forge_file(
            &fixtures().join("link_events_kinded_frame.scxml"),
            language,
            &[],
            &sce_build::ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|refused| {
            panic!(
                "the judged link's framer generates for {language:?}: {}",
                refused.error
            )
        });
        assert!(
            !generated.files.is_empty(),
            "the framer writes its unit for {language:?}"
        );
    }
}

/// A framer whose fields are all placed by its header but that reads a
/// variant's arm after them reads past its header, so it judges no header
/// alone. Red if the judge reads the fields alone and calls the variant's
/// framer its header.
#[test]
fn a_framer_with_a_variant_reads_past_its_header() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("sce-build has a parent")
            .join("tests/forge/resources/codec_variant_dispatch.scxml"),
    )
    .expect("read a committed document")
    .replace(
        r#"<data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        r#"<data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="length" sce:type="uint16" sce:byte="1" sce:bit-size="16"/>"#,
    );
    let frame = frame_length(&codec(&text), &following("length"), &[])
        .expect("the framer's header states the length");
    assert_eq!(frame.judge, HeaderJudge::Frame);
    assert!(!frame.framer_is_header());
    assert!(!frame.loses_boundary());
}

/// A field the header does not place states no length: the payload follows a
/// field of no fixed width, the payload itself.
#[test]
fn a_field_the_header_does_not_place_is_refused() {
    let why = frame_length(
        &codec(&read("stream_header_frame.scxml")),
        &following("payload"),
        &[],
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
        &[],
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
    let why = frame_length(&codec(&text), &following("payload_type"), &[])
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

fn assert_lacks(code: &str, needle: &str) {
    assert!(
        !code.contains(needle),
        "expected no `{needle}` in the generated link; full source:\n{code}"
    );
}

/// What a Rust link writes only where a header can be refused: the field that
/// says a refusal closes the instance, the question whether the stream is
/// lost, the reader's forms that end a frame lost, the refusals of a header
/// the framer refused and of one that states a frame shorter than itself, and
/// the framer's judgment.
const LOST_PATH_RUST: [&str; 7] = [
    "closes",
    "fn is_lost",
    "Read::Lost",
    "Framed::",
    "fn refuse_lost",
    "fn refuse_short",
    "fn judge_header",
];

/// What a C11 link writes only where a header can be refused.
const LOST_PATH_C11: [&str; 4] = ["closes", "_is_lost", "SCE_LINK_READ_LOST", "_judge_header"];

/// How many times `code` writes the framer's judgment followed by its
/// arguments. Its definition is the one such place where the reader is handed
/// the judgment by name and hands its refusal on: no refusal judges again.
fn judgments_called(code: &str) -> usize {
    code.matches("judge_header(").count()
}

/// The definition in `code` of the function whose head starts with `head`, to
/// the line that closes its body.
fn function<'c>(code: &'c str, head: &str) -> &'c str {
    let start = code
        .find(head)
        .unwrap_or_else(|| panic!("the lane writes {head}:\n{code}"));
    let end = start
        + code[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{head} ends"));
    &code[start..end]
}

/// The Rust link reads the stream by the length its framer's header states:
/// eight bytes, the length a big-endian four-byte field at byte 4, counting
/// what follows the header; the framer reads past its header (its payload),
/// so it judges a frame once the whole of it is read and no header alone, and
/// no header is refused: the link has no path for a lost boundary, and a frame
/// the framer refuses is refused whole. A row decodes the bytes after the
/// header, not after the framer's value. Red if `FRAME_LENGTH` is written
/// from another fact, the pump reads in a form that can lose the stream, or
/// the row decodes behind the framer's cursor.
#[test]
fn the_rust_stream_link_reads_by_its_framer_s_header() {
    let code = stream_link(Language::Rust);
    assert_has(
        &code,
        "use sce_link_runtime::stream::{Counts, Deframe, HeaderLength, Whole};",
    );
    assert_has(
        &code,
        "pub const FRAME_LENGTH: HeaderLength = HeaderLength {\n    header: 8,\n    offset: 4,\n    \
         width: 4,\n    big_endian: true,\n    counts: Counts::Following,\n};",
    );
    assert_has(
        &code,
        "self.deframe.feed_whole(&FRAME_LENGTH, slot, piece.data, |read|",
    );
    assert_has(&code, "if slot.len() < FRAME_LENGTH.header {");
    assert_has(&code, "slot: &mut [u8],");
    assert_has(&code, "deframe: Deframe::new(),");
    assert_has(
        &code,
        "::decode(&mut cursor) {\n        Ok(decoded) => decoded,",
    );
    assert_has(
        &code,
        "let mut body = SceCursor::new(frame.get(8..).unwrap_or_default());",
    );
    assert_has(
        &code,
        "path: LinkEventsStreamRefusalPath::StreamHeaderMessage,",
    );
    // Both rows have a `when`, so a frame of another type is unmatched.
    assert_has(&code, "path: LinkEventsStreamRefusalPath::NoRow,");
    for absent in LOST_PATH_RUST {
        assert_lacks(&code, absent);
    }
}

/// The C11 link reads the stream as the Rust one does.
#[test]
fn the_c11_stream_link_reads_by_its_framer_s_header() {
    let code = stream_link(Language::C11);
    assert_has(&code, "#include \"sce/c/forge/link_stream.h\"");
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
    assert_has(&code, "if (slot_len < length.header) {");
    assert_has(
        &code,
        "piece.data, piece.len,\n            NULL, link_events_stream_read, &reading);",
    );
    for absent in LOST_PATH_C11 {
        assert_lacks(&code, absent);
    }
}

/// The one file `name`, a link of the fixtures, generates alone for
/// `language`, with the documents it imports beside it.
fn fixture_link(name: &str, language: Language) -> String {
    let generated = sce_build::compile_forge_file(
        &fixtures().join(name),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {}", refused.error));
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

/// The judged link, its framer and the framer's enum, with its length
/// counting the whole frame, generated for `language`.
fn judged_by_frame(language: Language) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in [
        "link_events_kind.scxml",
        "link_events_kinded_frame.scxml",
        "link_events_judged.scxml",
    ] {
        let text = read(name).replace(
            r#"length-field="payload_len"/>"#,
            r#"length-field="payload_len" length-counts="frame"/>"#,
        );
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let generated = sce_build::compile_forge_file(
        &dir.path().join("link_events_judged.scxml"),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| {
        panic!(
            "the judged link generates for {language:?}: {}",
            refused.error
        )
    });
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

/// A framer whose decode of a header refuses none, its length counting what
/// follows: no header can be refused, so the link writes no path for a lost
/// boundary. The pump reads in the form that ends a frame whole or oversize
/// alone, the framer's value of a whole frame is its total read, with no arm
/// for a refusal that cannot come, and an oversize frame's refusal carries
/// the value of its header. Red if `loses_boundary` holds for a total header,
/// or the template writes the lost path whatever it says.
#[test]
fn a_rust_link_whose_header_nothing_refuses_has_no_lost_path() {
    let code = fixture_link("link_events_header.scxml", Language::Rust);
    assert_has(
        &code,
        "use sce_link_runtime::stream::{Counts, Deframe, HeaderLength, Whole};",
    );
    assert_has(&code, "use sce_forge_runtime::codec::SceReader;");
    assert_has(
        &code,
        "self.deframe.feed_whole(&FRAME_LENGTH, slot, piece.data, |read|",
    );
    assert_has(&code, "let mut cursor = SceReader::new(frame);");
    assert_has(&code, "let decoded = LinkEventsFrame::read(&mut cursor);");
    assert_has(
        &code,
        "let decoded = LinkEventsFrame::read(&mut SceReader::new(header));",
    );
    assert_has(&code, "header: Some(&decoded),");
    assert_has(&code, "if slot.len() < FRAME_LENGTH.header {");
    for absent in LOST_PATH_RUST {
        assert_lacks(&code, absent);
    }
    assert_lacks(&code, "::decode(&mut cursor)");
    assert_lacks(&code, "CodecError::LengthOutOfRange");
}

/// The C11 link of a header nothing refuses writes no lost path either: its
/// reader judges no header (`NULL`), its refusal has no `closes`, and the
/// framer's decode of a whole frame keeps no branch for a refusal.
#[test]
fn a_c11_link_whose_header_nothing_refuses_has_no_lost_path() {
    let code = fixture_link("link_events_header.scxml", Language::C11);
    assert_has(
        &code,
        "piece.data, piece.len,\n            NULL, link_events_header_read, &reading);",
    );
    assert_has(
        &code,
        "while (self->driver.ops->rx(self->driver.self, &piece)) {",
    );
    assert_has(&code, "if (slot_len < length.header) {");
    assert_has(&code, "(void)link_events_frame_decode(&cursor, &decoded);");
    for absent in LOST_PATH_C11 {
        assert_lacks(&code, absent);
    }
    assert_lacks(&code, "SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE");
}

/// A framer whose closed enum can refuse a header, its length counting what
/// follows: the reader judges each header by the framer's decode, and the
/// decode's own refusal, which the reader hands on, is the lost header's
/// reason, so the header is decoded once. No length loses the stream, so the
/// refusal of a length is not written. Red if the judged form is not chosen
/// for a refusing header, a `LengthOutOfRange` arm is written under
/// `following`, or the refusal decodes the header again.
#[test]
fn a_rust_link_whose_framer_refuses_a_header_judges_each_by_it() {
    let code = fixture_link("link_events_judged.scxml", Language::Rust);
    assert_has(
        &code,
        "use sce_link_runtime::stream::{Counts, Deframe, HeaderLength, Judged};",
    );
    assert_has(
        &code,
        "fn judge_header(header: &[u8]) -> Result<(), CodecError> {",
    );
    assert_has(
        &code,
        "self.deframe.feed_judged(&FRAME_LENGTH, slot, piece.data, judge_header, |read|",
    );
    assert_has(
        &code,
        "reason: LinkEventsJudgedRefusalReason::Codec(error),",
    );
    assert_has(&code, "pub closes: bool,");
    assert_has(&code, "pub fn is_lost(&self) -> bool {");
    assert_has(
        &code,
        "let decoded = LinkEventsKindedFrame::read(&mut cursor);",
    );
    assert_eq!(judgments_called(&code), 1, "{code}");
    assert_lacks(function(&code, "fn refuse_lost<R>("), "decode(");
    assert_lacks(&code, "fn refuse_short");
    assert_lacks(&code, "Read::Lost");
    assert_lacks(&code, "CodecError::LengthOutOfRange");
}

/// The C11 link of a refusing framer judges each header by its decode and
/// hands on the status the reader handed on with the header, with no
/// `LENGTH_OUT_OF_RANGE` branch and no second decode of the header. Red if
/// the refusal of a lost header decodes it again.
#[test]
fn a_c11_link_whose_framer_refuses_a_header_judges_each_by_it() {
    let code = fixture_link("link_events_judged.scxml", Language::C11);
    assert_has(
        &code,
        "static inline int link_events_judged_judge_header(void *ctx, const uint8_t *header, size_t len) {",
    );
    assert_has(
        &code,
        "piece.data, piece.len,\n            link_events_judged_judge_header, link_events_judged_read, &reading);",
    );
    assert_has(&code, "    bool closes;");
    assert_has(&code, "link_events_judged_link_is_lost(");
    assert_has(
        &code,
        "link_events_judged_refuse_header(reading->refused, reading->ctx, read->bytes, read->len,\n        \
         read->kind == SCE_LINK_READ_LOST, read->refused);",
    );
    let lost = lost_branch(&code);
    assert_has(lost, "(sce_forge_codec_status_t)judged, len, NULL, true);");
    assert_lacks(lost, "_decode(");
    assert_lacks(&code, "SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE");
}

/// What the C11 link of `code`'s `<link>_refuse_header` does with a lost
/// header: its branch `if (lost)`, to the return that ends it.
fn lost_branch(code: &str) -> &str {
    let refuse = function(code, "static inline void link_events_judged_refuse_header(");
    let start = refuse
        .find("    if (lost) {")
        .unwrap_or_else(|| panic!("the refusal has a lost branch:\n{refuse}"));
    let end = start
        + refuse[start..]
            .find("        return;\n    }\n")
            .unwrap_or_else(|| panic!("the lost branch returns:\n{refuse}"));
    &refuse[start..end]
}

/// A framer whose decode refuses no header, its length counting the whole
/// frame: no framer judgment, and a length below the header is the one lost
/// header, refused as `LengthOutOfRange` with the framer's value of it.
#[test]
fn a_link_whose_length_counts_the_frame_refuses_a_short_length() {
    let rust = fixture_link("link_events_counted.scxml", Language::Rust);
    assert_has(
        &rust,
        "self.deframe.feed_unjudged(&FRAME_LENGTH, slot, piece.data, |read|",
    );
    assert_has(
        &rust,
        "reason: LinkEventsCountedRefusalReason::Codec(CodecError::LengthOutOfRange),",
    );
    assert_has(
        &rust,
        "Read::Lost { header } => refuse_short(header, &mut refused),",
    );
    assert_has(&rust, "pub closes: bool,");
    assert_has(&rust, "pub fn is_lost(&self) -> bool {");
    assert_lacks(&rust, "fn refuse_lost");
    assert_lacks(&rust, "fn judge_header");
    let c11 = fixture_link("link_events_counted.scxml", Language::C11);
    assert_has(
        &c11,
        "piece.data, piece.len,\n            NULL, link_events_counted_read, &reading);",
    );
    assert_has(&c11, "SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE");
    assert_has(&c11, "    bool closes;");
    assert_lacks(&c11, "_judge_header");
}

/// A framer that refuses a header and a length that counts the whole frame:
/// both lose the boundary, so the reader judges each header and a header the
/// framer reads is refused for its length. The judgment's refusal comes with
/// the header, so a header the framer refuses is decoded once, to judge it,
/// and a header whose length is short, which is not judged, once, to refuse
/// it. Red if the `LengthOutOfRange` arm is dropped where the length counts
/// the frame, or a refused header is decoded again for its refusal.
#[test]
fn a_refusing_framer_whose_length_counts_the_frame_keeps_both_refusals() {
    let rust = judged_by_frame(Language::Rust);
    assert_has(
        &rust,
        "use sce_link_runtime::stream::{Counts, Deframe, Framed, HeaderLength};",
    );
    assert_has(
        &rust,
        "self.deframe.feed(&FRAME_LENGTH, slot, piece.data, judge_header, |read|",
    );
    assert_has(
        &rust,
        "fn judge_header(header: &[u8]) -> Result<(), CodecError> {",
    );
    assert_has(
        &rust,
        "Framed::Refused { header, refused: error } => refuse_lost(header, error, &mut refused),",
    );
    assert_has(
        &rust,
        "Framed::Lost { header } => refuse_short(header, &mut refused),",
    );
    assert_has(
        &rust,
        "Ok(_) => LinkEventsJudgedRefusalReason::Codec(CodecError::LengthOutOfRange),",
    );
    assert_eq!(judgments_called(&rust), 1, "{rust}");
    assert_lacks(function(&rust, "fn refuse_lost<R>("), "decode(");
    let c11 = judged_by_frame(Language::C11);
    assert_has(
        &c11,
        "piece.data, piece.len,\n            link_events_judged_judge_header, link_events_judged_read, &reading);",
    );
    let lost = lost_branch(&c11);
    in_order(
        lost,
        &[
            "if (judged != 0) {",
            "(sce_forge_codec_status_t)judged, len, NULL, true);",
            "return;",
            "_decode(&cursor, &decoded);",
            "SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE, len, &decoded, true);",
        ],
    );
    assert_eq!(lost.matches("_decode(").count(), 1, "{lost}");
}

/// Each of `parts` is in `text`, one after the other.
fn in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..]
            .find(part)
            .unwrap_or_else(|| panic!("`{part}` follows what is written before it:\n{text}"));
        from += at + part.len();
    }
}

/// docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte string
/// it reads": the codec of the link's message ends in a byte string its C11
/// decode lends, so the C11 link decodes the row's value by the decode that
/// borrows and hands the event on as that value, whose body is a view of the
/// frame where the link received it. The keepalive carries the framer's own
/// value, which owns its bytes. The Rust link, whose codec borrows already,
/// is written as it was.
///
/// Red if the row decodes by `stream_header_message_decode`, which copies the
/// body into an array of its bound on the pump's stack, or if the member the
/// event is handed on by is of one type and the value decoded of the other.
#[test]
fn the_c11_stream_link_decodes_a_message_by_the_decode_that_borrows() {
    let code = stream_link(Language::C11);
    assert_has(&code, "#include \"stream_header_message.h\"");
    assert_has(
        &code,
        "        stream_header_message_borrowed_t value;\n        sce_forge_codec_status_t \
         row_status = stream_header_message_decode_borrowed(&body, &value);",
    );
    assert_has(
        &code,
        "    const stream_header_message_borrowed_t *ev_stream_message;",
    );
    assert_has(
        &code,
        "    const stream_header_frame_t *ev_stream_keepalive;",
    );
    assert_lacks(&code, "stream_header_message_t");
    assert_lacks(&code, "stream_header_message_decode(");
    // The framer's own value is not lent.
    assert_has(
        &code,
        "sce_forge_codec_status_t status = stream_header_frame_decode(&cursor, &decoded);",
    );
    assert_lacks(&code, "stream_header_frame_borrowed_t");

    let rust = stream_link(Language::Rust);
    assert_lacks(&rust, "borrowed_t");
    assert_lacks(&rust, "decode_borrowed");
}

/// The committed link with the framer's codec imported a second time, as
/// `inner`, and `rows` written after its keepalive's row.
fn stream_link_with(rows: &str) -> String {
    let edited = read("link_events_stream.scxml")
        .replace(
            "  <sce:link-class>tcp</sce:link-class>",
            "  <sce:import as=\"inner\" src=\"stream_header_frame.scxml\" kind=\"codec\"/>\n  \
             <sce:link-class>tcp</sce:link-class>",
        )
        .replace(
            r#"    <sce:inbound event="stream.keepalive" when="decoded.payload_type === 1"/>"#,
            &format!(
                "    <sce:inbound event=\"stream.keepalive\" when=\"decoded.payload_type === \
                 1\"/>\n{rows}"
            ),
        );
    assert!(
        edited.contains("as=\"inner\"") && edited.contains(rows),
        "the committed link writes what the edit replaces"
    );
    let generated = generate_link(&[("link_events_stream.scxml", edited)], Language::C11)
        .unwrap_or_else(|refused| panic!("the edited stream link generates: {refused}"));
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

/// The rows of one event carry one type, and the framer's own value is not
/// lent: an event one of whose rows carries the framer's value is handed on as
/// the value that owns its bytes by every row, though another of its rows
/// decodes by a codec that lends, here the framer's codec read again behind
/// the header. An event whose every row decodes by that codec is handed on as
/// the value that borrows.
///
/// Red if each row decides for itself (the link is then refused in the C11
/// lane alone, its rows carrying two types), or if no row of the framer's
/// codec borrows.
#[test]
fn an_event_a_row_of_which_carries_the_framer_s_value_is_handed_on_as_the_value_that_owns() {
    let owned = stream_link_with(
        "    <sce:inbound event=\"stream.nested\" when=\"decoded.payload_type === 3\"/>\n    \
         <sce:inbound event=\"stream.nested\" when=\"decoded.payload_type === 4\" \
         decode=\"inner\"/>",
    );
    assert_has(&owned, "    const stream_header_frame_t *ev_stream_nested;");
    assert_has(
        &owned,
        "        stream_header_frame_t value;\n        sce_forge_codec_status_t row_status = \
         stream_header_frame_decode(&body, &value);",
    );
    assert_lacks(&owned, "stream_header_frame_borrowed_t");
    assert_lacks(&owned, "stream_header_frame_decode_borrowed(");
    // The message, each row of which decodes by a codec that lends, borrows
    // as it does in the committed link.
    assert_has(
        &owned,
        "    const stream_header_message_borrowed_t *ev_stream_message;",
    );

    let lent = stream_link_with(
        "    <sce:inbound event=\"stream.nested\" when=\"decoded.payload_type === 4\" \
         decode=\"inner\"/>",
    );
    assert_has(
        &lent,
        "    const stream_header_frame_borrowed_t *ev_stream_nested;",
    );
    assert_has(
        &lent,
        "        stream_header_frame_borrowed_t value;\n        sce_forge_codec_status_t \
         row_status = stream_header_frame_decode_borrowed(&body, &value);",
    );
}

/// The C11 path of `code`'s link `link` that hands a whole frame to its rows,
/// from its head to the line that closes its body.
fn c11_deliver<'c>(code: &'c str, link: &str) -> &'c str {
    function(code, &format!("static inline size_t {link}_deliver("))
}

/// `link_events_header.scxml` with its one row held to `when`, generated for
/// `language` with the framer it imports beside it.
fn header_link_held_when(when: &str, language: Language) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("link_events_frame.scxml"),
        read("link_events_frame.scxml"),
    )
    .expect("write a document");
    let row = r#"<sce:inbound event="header.frame"/>"#;
    let text = read("link_events_header.scxml");
    assert!(text.contains(row), "the committed link's row is {row}");
    let held = text.replace(
        row,
        &format!(r#"<sce:inbound event="header.frame" when="{when}"/>"#),
    );
    std::fs::write(dir.path().join("link_events_header.scxml"), held).expect("write a document");
    let generated = sce_build::compile_forge_file(
        &dir.path().join("link_events_header.scxml"),
        language,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("the held header link generates: {}", refused.error));
    let [(_, code)] = generated.files.as_slice() else {
        panic!("a link with no transmit pool writes one file");
    };
    code.clone()
}

/// A link whose framer is its header alone and whose one row, with no `when`
/// and no codec of its own, holds for every frame refuses no whole frame: the
/// stream's reader judged the header before it hands the frame on, and the
/// frame raises the row's event whatever it holds. Its C11 path to the rows
/// takes no `refused`, which a compiler that warns of an unused parameter
/// refuses, while the reader still hands each refused header to `refused`.
/// Red if `deliver_refuses` holds for such a link, or the template hands the
/// path `refused` whatever it says.
#[test]
fn a_c11_path_that_can_refuse_no_whole_frame_takes_no_refused() {
    for link in [
        "link_events_header",
        "link_events_counted",
        "link_events_judged",
    ] {
        let code = fixture_link(&format!("{link}.scxml"), Language::C11);
        let deliver = c11_deliver(&code, link);
        assert!(
            deliver.starts_with(&format!(
                "static inline size_t {link}_deliver(const uint8_t *data, size_t len,\n    \
                 {link}_inject_fn inject, void *ctx) {{"
            )),
            "{link}'s path to its rows takes no refused:\n{deliver}"
        );
        assert!(
            !deliver.contains("refused") && !deliver.contains("_refuse("),
            "{link}'s path to its rows refuses nothing:\n{deliver}"
        );
        assert_has(
            &code,
            &format!(
                "reading->injected += {link}_deliver(read->bytes, read->len, reading->inject, \
                 reading->ctx);"
            ),
        );
        assert_has(
            &code,
            &format!("{link}_refuse_header(reading->refused, reading->ctx, read->bytes, read->len"),
        );
    }
}

/// A path that can refuse a whole frame takes `refused` and hands it each
/// refusal: the stream link's framer reads past its header, so its decode of a
/// frame can refuse it, and the header link with a `when` on its row can be
/// handed a frame no row holds for. Red if `deliver_refuses` reads the framer
/// alone or the rows alone.
#[test]
fn a_c11_path_that_can_refuse_a_whole_frame_takes_refused() {
    let stream = stream_link(Language::C11);
    assert!(
        c11_deliver(&stream, "link_events_stream").starts_with(
            "static inline size_t link_events_stream_deliver(const uint8_t *data, size_t len,\n    \
             link_events_stream_inject_fn inject, link_events_stream_refused_fn refused, void *ctx) {"
        ),
        "{stream}"
    );
    assert_has(
        &stream,
        "reading->injected += link_events_stream_deliver(read->bytes, read->len, reading->inject, \
         reading->refused, reading->ctx);",
    );

    let held = header_link_held_when("decoded.msg_id === 1", Language::C11);
    let deliver = c11_deliver(&held, "link_events_header");
    assert!(
        deliver.starts_with(
            "static inline size_t link_events_header_deliver(const uint8_t *data, size_t len,\n    \
             link_events_header_inject_fn inject, link_events_header_refused_fn refused, void *ctx) {"
        ),
        "{deliver}"
    );
    assert!(
        deliver.contains("LINK_EVENTS_HEADER_REFUSAL_PATH_NO_ROW,"),
        "a frame no row holds for is refused:\n{deliver}"
    );
}

/// The Rust path of `code`'s link that hands a whole frame to its rows, from
/// its head to the line that closes its body.
fn rust_deliver(code: &str) -> &str {
    function(code, "fn deliver<")
}

/// The Rust link of a framer that is its header alone, whose one row, with no
/// `when` and no codec of its own, holds for every frame, refuses no whole
/// frame either: its path to the rows takes no `refused` and no type for it,
/// which rustc warns of as an unused variable, while the stream's reader still
/// hands an oversize frame's header to `refused`. The link allows no unused
/// variable. Red if `deliver_refuses` holds for such a link, the template
/// hands the path `refused` whatever it says, or the link opens with
/// `#![allow(unused_variables)]` again.
#[test]
fn a_rust_path_that_can_refuse_no_whole_frame_takes_no_refused() {
    for (link, frame) in [
        ("link_events_header", "Whole::Frame(frame)"),
        ("link_events_counted", "Read::Frame(frame)"),
        ("link_events_judged", "Judged::Frame(frame)"),
    ] {
        let code = fixture_link(&format!("{link}.scxml"), Language::Rust);
        let deliver = rust_deliver(&code);
        assert!(
            deliver.starts_with("fn deliver<I>(frame: &[u8], inject: &mut I) -> usize\nwhere\n"),
            "{link}'s path to its rows takes no refused:\n{deliver}"
        );
        assert!(
            !deliver.contains("refused") && !deliver.contains("Refusal"),
            "{link}'s path to its rows refuses nothing:\n{deliver}"
        );
        assert_has(
            &code,
            &format!("{frame} => injected += deliver(frame, &mut inject),"),
        );
        assert_has(&code, "=> refuse_oversize(header, &mut refused),");
        assert_lacks(&code, "unused_variables");
    }
}

/// A Rust path that can refuse a whole frame takes `refused` and hands it
/// each refusal, as the C11 one does: the stream link's framer reads past its
/// header, and the header link with a `when` on its row can be handed a frame
/// no row holds for. Red if `deliver_refuses` reads the framer alone or the
/// rows alone, or the template drops `refused` whatever it says.
#[test]
fn a_rust_path_that_can_refuse_a_whole_frame_takes_refused() {
    let head = "fn deliver<I, R>(frame: &[u8], inject: &mut I, refused: &mut R) -> usize\nwhere\n";
    let stream = stream_link(Language::Rust);
    assert!(rust_deliver(&stream).starts_with(head), "{stream}");
    assert_has(
        &stream,
        "Whole::Frame(frame) => injected += deliver(frame, &mut inject, &mut refused),",
    );
    assert_lacks(&stream, "unused_variables");

    let held = header_link_held_when("decoded.msg_id === 1", Language::Rust);
    let deliver = rust_deliver(&held);
    assert!(deliver.starts_with(head), "{deliver}");
    assert!(
        deliver.contains("path: LinkEventsHeaderRefusalPath::NoRow,"),
        "a frame no row holds for is refused:\n{deliver}"
    );
    assert_has(
        &held,
        "Whole::Frame(frame) => injected += deliver(frame, &mut inject, &mut refused),",
    );
}
