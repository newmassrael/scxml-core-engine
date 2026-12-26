// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec is a message type of the test profile through its record view
//! (docs/adr/0102, section 1.1, as amended 2026-12-21), and the suite binds a
//! codec message type its system port carries to a consumer's module
//! (section 1.3). Conformance C-1, C-2 and C-3 of the record:
//!
//! - C-1: the record view of every content-line and CBOR codec of
//!   `tests/forge/resources` and of the CBOR conformance codec is the table of
//!   section 4, or is refused by name;
//! - C-2: every decoded case of `numerical_reference.json` of those codecs,
//!   converted to the record view, is read as a value of it by the reader of
//!   the canonical form, the one a trace's input is read by;
//! - C-3: each rule of `test-profile/codec-binding` is refused with that code,
//!   on the binding, its type the `actual`.
//!
//! The documents of the test are under
//! `sce-build/tests/fixtures/test_profile/codec_message/`: a binary codec with a
//! variable-length integer, an enum, a variant and a chain of entries, a port
//! type that carries it, a template that matches it, a tester, and the suites
//! that bind it, one `refused_*` document per refusal.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{ParsedForge, SceType};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::record_view::{message_view, MessageView};
use sce_build::forge::value_type::{ScopedRecord, TypeOf, TypeScope, ValueType};
use sce_build::forge::{test_profile_assembly, test_template_check};
use sce_build::generator::Language;
use sce_build::ttcn3_export::trace_check;
use sce_build::{DocumentLabel, ForgeCompileOptions};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build's parent is the repo root")
        .to_path_buf()
}

/// The documents of a codec message type and of the suites that bind one.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/codec_message")
}

/// The codecs of the forge conformance fixtures.
fn resources() -> PathBuf {
    repo().join("tests/forge/resources")
}

/// The CBOR codec of the conformance catalog whose entries hold every type.
fn composed() -> PathBuf {
    repo().join("tests/forge/conformance/codec_cbor_composed")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text`, labelled `name`, parsed as the forge document it is.
fn parsed(text: &str, name: &str) -> ParsedForge {
    parse_forge_with_imports(
        text,
        DocumentLabel {
            identifier: name.strip_suffix(".scxml").unwrap_or(name),
            diagnostic_label: name,
        },
    )
    .unwrap_or_else(|e| panic!("{name} parses: {e:?}"))
    .unwrap_or_else(|| panic!("{name} is a forge document"))
}

/// The fixture `name` held to the rules its imports decide
/// ([`test_profile_assembly::check`]); its refusals carry its path.
fn check(name: &str) -> Result<(), Located<ForgeError>> {
    let path = fixtures().join(name);
    let label = path.to_str().expect("a UTF-8 path").to_string();
    test_profile_assembly::check(&parsed(&read(&path), name), &fixtures(), &label)
}

/// The record view of the codec `src` of `dir`, as a port type that names it
/// as its message type imports it.
fn view_of(dir: &Path, src: &str) -> Result<MessageView, ForgeError> {
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="probe_port">
  <sce:import kind="codec" src="{src}" as="Message"/>
  <sce:message type="Message" direction="in"/>
</scxml>"#
    );
    let probe = parsed(&text, "probe_port.scxml");
    message_view(dir, &probe.imports[0])
}

/// Each field of `record` as `<id>: <type>`, the type as the grammar spells it.
fn shape(record: &ScopedRecord) -> Vec<String> {
    record
        .fields
        .iter()
        .map(|(id, ty)| format!("{id}: {ty}"))
        .collect()
}

/// The record `alias` the view `view` derives, by its fields.
fn made(view: &MessageView, alias: &str) -> Vec<String> {
    let (_, _, record) = view
        .made
        .iter()
        .find(|(made, ..)| made == alias)
        .unwrap_or_else(|| panic!("the view derives no record '{alias}'"));
    shape(record)
}

/// The wire code of the first record of `error`, and its whole text.
fn refusal(error: &ForgeError) -> (&'static str, String) {
    let diagnostic = &error.to_diagnostics()[0];
    (diagnostic.code.as_str(), format!("{error:?}"))
}

fn options() -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    }
}

// ── C-1: a codec is a message type through its record view ──────

/// Every content-line and CBOR codec of the conformance fixtures, by its
/// directory and its file name: what `sce:encoding` its root writes says
/// which, so a codec added later is held too.
fn text_codecs() -> Vec<(PathBuf, String)> {
    let mut codecs = Vec::new();
    for dir in [resources(), composed()] {
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("the directory reads")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.starts_with("codec_") && name.ends_with(".scxml"))
            .collect();
        names.sort();
        for name in names {
            let text = read(&dir.join(&name));
            if text.contains("sce:encoding=\"content-line\"")
                || text.contains("sce:encoding=\"cbor\"")
            {
                codecs.push((dir.clone(), name));
            }
        }
    }
    codecs
}

/// docs/adr/0102, sections 1.1 and 4: every content-line and CBOR codec of the
/// fixtures is a message type, but the one whose entries have no type of the
/// profile, which is refused by name, naming the entry and why.
#[test]
fn every_content_line_and_cbor_codec_is_a_message_type_or_refused_by_name() {
    let codecs = text_codecs();
    assert!(
        codecs.len() >= 7,
        "only {} content-line and CBOR codec(s) were found: {codecs:?}",
        codecs.len()
    );
    let mut refused: Vec<String> = Vec::new();
    for (dir, name) in &codecs {
        match view_of(dir, name) {
            Ok(view) => assert!(!view.record.fields.is_empty(), "{name}"),
            Err(error) => {
                let (code, text) = refusal(&error);
                assert_eq!(
                    code,
                    DiagnosticCode::GenerateUnsupportedFeature.as_str(),
                    "{name}: {text}"
                );
                refused.push(format!("{name}: {text}"));
            }
        }
    }
    assert_eq!(refused.len(), 1, "{refused:#?}");
    assert!(
        refused[0].starts_with("codec_content_line_open.scxml")
            && refused[0].contains(
                "the entry 'description' of the codec 'codec_content_line_open' is a text \
                 with no sce:max-size"
            ),
        "{refused:#?}"
    );
}

/// docs/adr/0102, section 4.1: each entry of a content-line codec is a field
/// of the view in declaration order. A required list states one element at
/// least, an optional entry's none; a repeated property with a parameter is a
/// list of its line records, the parameter a field of the line and the value
/// under the property's id; an enum entry is a value of its enum; a separator
/// is a list of values; a parameter of a single-valued property is a field.
#[test]
fn the_record_view_of_each_content_line_codec_is_the_table_of_section_4_1() {
    let event = view_of(&resources(), "codec_content_line_event.scxml").expect("a view");
    assert_eq!(
        shape(&event.record),
        [
            "uid: string[24]",
            "dtstart: string[20]",
            "dtstartTzid: string[24]",
            "summary: optional<string[24]>",
            "description: optional<string[160]>",
            "organizer: optional<string[40]>",
            "organizerCn: optional<string[24]>",
            "rrule: optional<string[40]>",
            "exdate: list<string[20]>[3]",
            "sequence: optional<uint16>",
            "priority: optional<int32>",
            "allDay: optional<bool>",
        ]
    );
    assert_eq!(event.schema.event_name, "codec_content_line_event");

    let lists = view_of(&resources(), "codec_content_line_required_lists.scxml").expect("a view");
    assert_eq!(
        shape(&lists.record),
        [
            "uid: string[16]",
            "tag: list<string[8]>[1..2]",
            "cats: list<string[8]>[1..3]",
            "rec: list<record:codec_content_line_required_lists_rec_line>[1..2]",
        ]
    );
    assert_eq!(
        made(&lists, "codec_content_line_required_lists_rec_line"),
        ["recKind: optional<string[8]>", "rec: string[8]"]
    );

    let enums = view_of(&resources(), "codec_content_line_enums.scxml").expect("a view");
    assert_eq!(
        shape(&enums.record),
        [
            "uid: string[16]",
            "status: optional<enum:lifecycle>",
            "clazz: enum:access",
            "history: list<enum:lifecycle>[3]",
            "attendee: list<record:codec_content_line_enums_attendee_line>[3]",
            "step: list<record:codec_content_line_enums_step_line>[2]",
            "note: optional<string[120]>",
        ]
    );
    assert_eq!(
        made(&enums, "codec_content_line_enums_attendee_line"),
        [
            "attendeeRole: enum:role",
            "attendeeStatus: optional<enum:lifecycle>",
            "attendee: string[24]",
        ]
    );
    assert_eq!(
        made(&enums, "codec_content_line_enums_step_line"),
        ["stepNote: optional<string[16]>", "step: enum:lifecycle"]
    );
    for alias in ["lifecycle", "access"] {
        assert!(enums.record.scope.enums.contains_key(alias), "{alias}");
    }

    let records = view_of(&resources(), "codec_content_line_records.scxml").expect("a view");
    assert_eq!(
        made(&records, "codec_content_line_records_exdate_line"),
        [
            "exdateTzid: optional<string[24]>",
            "exdate: list<string[20]>[1..3]"
        ]
    );
}

/// docs/adr/0102, section 4.3: a CBOR codec's view is its entries, each of its
/// own type: an exact-length byte string by its length, a record at depth and
/// a union read in the scope of the codec's imports.
#[test]
fn the_record_view_of_a_cbor_codec_is_its_entries_each_of_its_own_type() {
    let map = view_of(&resources(), "codec_cbor_map.scxml").expect("a view");
    assert_eq!(
        shape(&map.record),
        [
            "source: string[64]",
            "id: bytes[16]",
            "pattern: uint8",
            "payload: bytes[256]",
            "deadline: optional<uint64>",
            "urgent: optional<bool>",
        ]
    );
    let composed = view_of(&composed(), "codec_cbor_composed.scxml").expect("a view");
    let ids: Vec<&str> = composed
        .record
        .fields
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "small", "wide", "ratio", "precise", "level", "color", "code", "octets", "sparse",
            "grid", "flags", "reading", "spare", "choice", "choices", "maybe", "note", "revised",
        ]
    );
    let scope = &composed.record.scope;
    assert!(scope.records.contains_key("Reading") && scope.records.contains_key("Point"));
    assert!(scope.unions.contains_key("Choice"));
    let reading = &scope.records["Reading"];
    assert!(reading.scope.records.contains_key("Point"), "{reading:?}");
}

/// docs/adr/0102, sections 1.1 and 4.4 as amended: a binary codec's view holds
/// a variable-length integer as its integer, an enum field as its enum, the
/// variant as the union of its arms and a chain as a list of the entry's view;
/// the tag and the length the encoding derives are no field.
#[test]
fn a_binary_codec_s_record_view_holds_its_arms_its_chain_and_its_enum() {
    let frame = view_of(&fixtures(), "codec_message_frame.scxml").expect("a view");
    assert_eq!(
        shape(&frame.record),
        [
            "stamp: uint64",
            "mood: enum:Mood",
            "arm: union:codec_message_frame_arm"
        ]
    );
    assert_eq!(
        made(&frame, "codec_message_ping"),
        [
            "serial: uint32",
            "options: list<record:codec_message_option>[4]"
        ]
    );
    assert_eq!(
        made(&frame, "codec_message_option"),
        ["code: uint8", "data: bytes[8]"]
    );
    assert_eq!(
        made(&frame, "codec_message_frame_other"),
        ["kind: uint8", "echo: uint16"]
    );
}

/// docs/adr/0102, amendment of 2026-12-22: a carrier of flags the encoding
/// derives is held by the flags it leaves, each a field of its own, a `bool`
/// of one bit and the narrowest integer of its bits otherwise; a chain ended
/// by the flag of its entries is a list of entries that hold no such flag; a
/// body whose fields its inputs gate holds them as optional ones; and the
/// record of a catch-all arm whose tag is a part of a byte, of the arm's own
/// first byte or of a carrier, holds the tag as the narrowest integer of its
/// bits, and one whose tag is a whole field but the flag its chain writes
/// (`tag-except`) holds it as a number of the field's type, beside the arm of
/// a body the tag's bits choose.
#[test]
fn a_carrier_of_derived_flags_is_held_by_the_flags_it_leaves() {
    let envelope = view_of(&fixtures(), "codec_message_envelope.scxml").expect("a view");
    assert_eq!(
        shape(&envelope.record),
        ["arm: union:codec_message_envelope_arm"]
    );
    assert_eq!(
        made(&envelope, "codec_message_call"),
        [
            "serial: uint32",
            "key: record:codec_message_key",
            "exts: optional<list<record:codec_message_ext>[4]>",
        ]
    );
    assert_eq!(
        made(&envelope, "codec_message_key"),
        ["scope: optional<uint32>", "name: optional<string[16]>"]
    );
    assert_eq!(
        made(&envelope, "codec_message_cast"),
        [
            "header_p: bool",
            "header_r: bool",
            "count: uint16",
            "exts: optional<list<record:codec_message_ext>[4]>",
        ]
    );
    assert_eq!(
        made(&envelope, "codec_message_ext"),
        [
            "header_id: uint8",
            "header_m: bool",
            "arm: union:codec_message_ext_arm"
        ]
    );
    assert_eq!(made(&envelope, "codec_message_ext_other"), ["enc: uint8"]);
    assert_eq!(
        made(&envelope, "codec_message_envelope_other"),
        ["mid: uint8", "header_kind: uint8", "word: uint16"]
    );

    let batch = view_of(&fixtures(), "codec_message_batch.scxml").expect("a view");
    assert_eq!(
        shape(&batch.record),
        ["units: list<record:codec_message_unit>[4]"]
    );
    assert_eq!(
        made(&batch, "codec_message_unit"),
        [
            "header_r: bool",
            "header_pri: uint8",
            "arm: union:codec_message_unit_arm"
        ]
    );
    assert_eq!(
        made(&batch, "codec_message_carry"),
        [
            "sn: uint32",
            "envelopes: list<record:codec_message_envelope>[4]"
        ]
    );
    assert_eq!(
        made(&batch, "codec_message_unit_other"),
        ["mid: uint8", "lease: uint32"]
    );

    let bundle = view_of(&fixtures(), "codec_message_bundle.scxml").expect("a view");
    assert_eq!(
        shape(&bundle.record),
        ["items: list<record:codec_message_item>[4]"]
    );
    assert_eq!(
        made(&bundle, "codec_message_item"),
        [
            "header_id: uint8",
            "attrs: optional<list<record:codec_message_attr>[4]>"
        ]
    );
    assert_eq!(
        made(&bundle, "codec_message_attr"),
        ["arm: union:codec_message_attr_arm"]
    );
    assert_eq!(
        made(&bundle, "codec_message_attr_other"),
        ["header: uint8", "arm: union:codec_message_attr_body_arm"]
    );
    assert_eq!(made(&bundle, "codec_message_blob"), ["octets: bytes[8]"]);
}

/// docs/adr/0102, amendment of 2026-12-25: a carrier that is a variable-length
/// integer is held by the flags the encoding leaves as one of a fixed size is,
/// where its flags name every bit a frame holds of it: every bit of the type of
/// a `vle`, whether what follows it derives a flag of it or the chain that
/// holds it does, and the sixty-two bits a 64-bit `quic-varint` carries.
#[test]
fn a_carrier_of_a_variable_length_integer_is_held_by_the_flags_it_leaves() {
    let packed = view_of(&fixtures(), "codec_message_packed.scxml").expect("a view");
    assert_eq!(
        shape(&packed.record),
        ["packed_id_id: uint32", "schema: optional<string[16]>"]
    );

    let parcel = view_of(&fixtures(), "codec_message_parcel.scxml").expect("a view");
    assert_eq!(
        shape(&parcel.record),
        ["tally: record:codec_message_tally", "trailer: uint8"]
    );
    assert_eq!(
        made(&parcel, "codec_message_tally"),
        [
            "header_serial: uint64",
            "marks: optional<list<record:codec_message_mark>[4]>"
        ]
    );
    assert_eq!(
        made(&parcel, "codec_message_mark"),
        ["header_code: uint8", "header_rank: uint8"]
    );
}

/// docs/adr/0102, amendment of 2026-12-25: a carrier of a flag the encoding
/// derives is held by its flags where they name every bit a frame holds of it,
/// and refused by name where one is left with no name, by the form of its size:
/// the bits of a fixed size, those of the type of a `vle`, and the sixty-two of
/// a 64-bit `quic-varint`, whose two others no frame holds.
#[test]
fn a_carrier_with_a_bit_no_flag_names_is_refused_whatever_its_size() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    // A carrier whose last bit is Z, which gates the field after it and is so
    // derived, beside an identifier of `width` bits from bit 0.
    let view = |ty: &str, size: &str, after: u32, bits: u32, width: u32| {
        let last = bits - 1;
        let name = format!("carrier_{}_{bits}_{width}", size.replace('-', "_"));
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:flags id="head" sce:type="{ty}" sce:byte="0" sce:bit-size="{size}">
      <sce:flag name="id" bit="0" width="{width}"/>
      <sce:flag name="Z" bit="{last}"/>
    </sce:flags>
    <sce:field id="rest" sce:type="uint8" sce:byte="{after}" sce:bit-size="8"
               sce:present-if="head.Z"/>
  </datamodel>
</scxml>"#
        );
        let src = format!("{name}.scxml");
        std::fs::write(dir.path().join(&src), text).expect("write the carrier");
        view_of(dir.path(), &src)
    };
    for (ty, size, after, bits) in [
        ("uint8", "8", 1, 8),
        ("uint32", "24", 3, 24),
        ("uint32", "vle", 1, 32),
        ("uint64", "vle", 1, 64),
        ("uint32", "quic-varint", 1, 32),
        ("uint64", "quic-varint", 1, 62),
    ] {
        let named = view(ty, size, after, bits, bits - 1)
            .unwrap_or_else(|e| panic!("{ty} {size}: every bit is named: {e:?}"));
        assert_eq!(
            shape(&named.record),
            [
                format!("head_id: {ty}"),
                "rest: optional<uint8>".to_string()
            ],
            "{ty} {size}"
        );
        let unnamed = view(ty, size, after, bits, bits - 2)
            .expect_err("a bit no flag names is held by no field of the view");
        let (_, text) = refusal(&unnamed);
        assert!(
            text.contains("the field 'head' of the codec")
                && text.contains("carries a flag the encoding derives beside bits no flag names"),
            "{ty} {size}: {text}"
        );
    }

    // A codec of the resources whose carrier names its first bit alone.
    let unnamed = view_of(&resources(), "codec_zenoh_encoding.scxml")
        .expect_err("thirty-one bits of the carrier have no name");
    let (_, text) = refusal(&unnamed);
    assert!(
        text.contains(
            "the field 'packed_id' of the codec 'codec_zenoh_encoding' carries a flag the \
             encoding derives beside bits no flag names"
        ),
        "{text}"
    );
}

/// docs/adr/0102, amendment of 2026-12-25: a flag the arm of a body says is no
/// field of the view of a codec every value of which holds the body; where a
/// value may hold none, by a gate or in an arm that says nothing of the flag,
/// the flag is an optional field, since the frame carries it all the same.
#[test]
fn a_flag_a_body_s_arm_says_is_a_field_only_where_a_value_may_hold_no_such_arm() {
    let tagged = view_of(&fixtures(), "codec_message_tagged.scxml").expect("a view");
    assert_eq!(
        shape(&tagged.record),
        [
            "header_ext_id: uint8",
            "header_m: bool",
            "header_z: bool",
            "body: record:codec_message_attr_body",
        ]
    );
    assert_eq!(
        made(&tagged, "codec_message_attr_body"),
        ["arm: union:codec_message_attr_body_arm"]
    );
    let hint = view_of(&fixtures(), "codec_message_hint.scxml").expect("a view");
    assert_eq!(
        shape(&hint.record),
        [
            "header_id: uint8",
            "header_enc: optional<uint8>",
            "header_r: bool",
            "body: optional<record:codec_message_attr_body>",
        ]
    );
    let choice = view_of(&fixtures(), "codec_message_choice.scxml").expect("a view");
    assert_eq!(
        shape(&choice.record),
        [
            "header_enc: optional<uint8>",
            "header_id: uint8",
            "arm: union:codec_message_choice_arm",
        ]
    );
    assert_eq!(
        made(&choice, "codec_message_choice_other"),
        ["kind: uint8", "arm: union:codec_message_attr_body_arm"]
    );
}

/// A directory of the codec message fixtures, for a test that writes a
/// document of its own beside them.
fn beside_the_fixtures() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    for entry in std::fs::read_dir(fixtures()).expect("the fixture directory reads") {
        let path = entry.expect("an entry").path();
        std::fs::copy(&path, dir.path().join(path.file_name().expect("a file")))
            .expect("the fixture is copied");
    }
    dir
}

/// docs/adr/0102, the two amendments of 2026-12-25 together: a flag the arm of
/// a body says leaves the view of a carrier of any size by the rule of a byte.
/// The flags beside it are its fields where they and it name every bit a frame
/// holds of the carrier, and the carrier is refused by name where one is left
/// with no name.
#[test]
fn a_flag_a_body_s_arm_says_leaves_a_carrier_of_any_size() {
    let dir = beside_the_fixtures();
    // A serial of `width` bits from bit 0, then in the last three of the
    // `bits` a frame holds the encoding of the body and G, which gates the body
    // where `gated`.
    let view = |ty: &str, size: &str, bits: u32, width: u32, gated: bool| {
        let (enc, last) = (bits - 3, bits - 1);
        let (gate, id) = if gated {
            (" sce:present-if=\"header.G\"", "gated")
        } else {
            ("", "held")
        };
        let name = format!("wide_{ty}_{}_{width}_{id}", size.replace('-', "_"));
        // A carrier of a variable length is one place of the layout.
        let after = size.parse::<u32>().map_or(1, |fixed| fixed / 8);
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_message_attr_body.scxml" kind="codec" as="by_enc">
    <sce:variant-dispatch flag="header.enc"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="{ty}" sce:byte="0" sce:bit-size="{size}">
      <sce:flag name="serial" bit="0" width="{width}"/>
      <sce:flag name="enc" bit="{enc}" width="2"/>
      <sce:flag name="G" bit="{last}"/>
    </sce:flags>
    <sce:embed id="body" type="by_enc" sce:byte="{after}"{gate}/>
  </datamodel>
</scxml>"#
        );
        let src = format!("{name}.scxml");
        std::fs::write(dir.path().join(&src), text).expect("the codec is written");
        view_of(dir.path(), &src)
    };
    for (ty, size, bits, serial) in [
        ("uint8", "8", 8, "uint8"),
        ("uint32", "24", 24, "uint32"),
        ("uint16", "vle", 16, "uint16"),
        ("uint64", "vle", 64, "uint64"),
        ("uint64", "quic-varint", 62, "uint64"),
    ] {
        for (gated, fields) in [
            (
                false,
                [
                    format!("header_serial: {serial}"),
                    "header_g: bool".to_string(),
                    "body: record:codec_message_attr_body".to_string(),
                ],
            ),
            (
                true,
                [
                    format!("header_serial: {serial}"),
                    "header_enc: optional<uint8>".to_string(),
                    "body: optional<record:codec_message_attr_body>".to_string(),
                ],
            ),
        ] {
            let named = view(ty, size, bits, bits - 3, gated)
                .unwrap_or_else(|e| panic!("{ty} {size}: every bit is named: {e:?}"));
            assert_eq!(shape(&named.record), fields, "{ty} {size}");
            let unnamed = view(ty, size, bits, bits - 4, gated)
                .expect_err("a bit no flag names is held by no field of the view");
            let (_, text) = refusal(&unnamed);
            assert!(
                text.contains("carries a flag the encoding derives beside bits no flag names"),
                "{ty} {size}: {text}"
            );
        }
    }
}

/// docs/adr/0102, amendment of 2026-12-25: whether the view holds a derived
/// flag is asked of everything that derives it. One part that is in every
/// value leaves no field, whatever else derives the flag beside it; parts a
/// value may each leave out leave an optional one, a flag bound to an input a
/// body says and a length held in a flag as a flag a body's arm fills.
#[test]
fn a_derived_flag_is_a_field_where_a_value_may_hold_nothing_that_says_it() {
    const ENC: &str = r#"<sce:import src="codec_message_attr_body.scxml" kind="codec" as="by_enc">
    <sce:variant-dispatch flag="header.e"/></sce:import>"#;
    const KEY: &str = r#"<sce:import src="codec_message_key.scxml" kind="codec" as="key">
    <sce:flag-bind input="A" source="header.a"/><sce:flag-bind input="S" source="header.s"/>
  </sce:import>"#;
    const ARMS: &str = r#"<sce:variant tag="header.k">
      <sce:arm value="0x0" type="by_enc" default="true"/>
      <sce:default type="by_enc"/>
    </sce:variant>"#;
    let embed = |id: &str, body: &str, byte: u32, gate: &str| {
        let gate = if gate.is_empty() {
            String::new()
        } else {
            format!(" sce:present-if=\"header.{gate}\"")
        };
        format!("<sce:embed id=\"{id}\" type=\"{body}\" sce:byte=\"{byte}\"{gate}/>")
    };
    // The flags of the header, one letter a bit, `e` and `l` two; what the
    // codec imports; what follows the header; the fields the view holds.
    let cases: [(&str, &str, String, &[&str]); 7] = [
        (
            "eemnopqr",
            ENC,
            embed("one", "by_enc", 1, "") + &embed("two", "by_enc", 2, ""),
            &["header_m: bool"],
        ),
        (
            "eemnopqr",
            ENC,
            embed("one", "by_enc", 1, "") + &embed("two", "by_enc", 2, "n"),
            &["header_m: bool"],
        ),
        (
            "eemnopqr",
            ENC,
            embed("one", "by_enc", 1, "m") + &embed("two", "by_enc", 2, "n"),
            &["header_e: optional<uint8>", "header_o: bool"],
        ),
        ("eekmnopq", ENC, ARMS.to_string(), &["header_m: bool"]),
        (
            "asmnopqr",
            KEY,
            embed("one", "key", 1, ""),
            &["header_m: bool"],
        ),
        (
            "asmnopqr",
            KEY,
            embed("one", "key", 1, "m"),
            &["header_a: optional<bool>", "header_s: optional<bool>"],
        ),
        (
            "llmnopqr",
            "",
            r#"<sce:field id="one" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="header.l" sce:max-size="3" sce:present-if="header.m"/>"#
                .to_string(),
            &["header_l: optional<uint8>", "header_n: bool"],
        ),
    ];
    let dir = beside_the_fixtures();
    for (index, (bits, imports, body, holds)) in cases.iter().enumerate() {
        let mut flags = String::new();
        for (bit, name) in bits.char_indices() {
            if bits.find(name) != Some(bit) {
                continue;
            }
            let width = bits.matches(name).count();
            flags += &format!("<sce:flag name=\"{name}\" bit=\"{bit}\" width=\"{width}\"/>");
        }
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="probe_{index}">
  {imports}
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">{flags}</sce:flags>
    {body}
  </datamodel>
</scxml>"#
        );
        let name = format!("probe_{index}.scxml");
        std::fs::write(dir.path().join(&name), &text).expect("the probe is written");
        let view = view_of(dir.path(), &name).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        let held = shape(&view.record);
        let first: Vec<&str> = held.iter().map(String::as_str).take(holds.len()).collect();
        assert_eq!(first, *holds, "{held:?} of {text}");
    }
}

/// docs/adr/0102, section 1.1: a codec whose value is not read from octets
/// alone is no message type, refused by name where a port type names it.
#[test]
fn a_codec_that_takes_a_flag_input_is_refused_where_a_port_type_names_it() {
    let err = check("refused_port_type_flag_input.scxml").expect_err("refused");
    let (code, text) = refusal(&err.error);
    assert_eq!(
        code,
        DiagnosticCode::GenerateUnsupportedFeature.as_str(),
        "{text}"
    );
    assert!(text.contains("takes the flag input 'N'"), "{text}");
    assert!(err
        .location
        .file
        .ends_with("refused_port_type_flag_input.scxml"));
    assert_eq!(err.location.line, Some(8), "{err:?}");
}

// ── The template reads the record view ───────────────────────────

/// A template `body` over the frame's record view, held to the rules of its
/// matchers that the documents it imports decide.
fn template_over_frame(body: &str) -> Result<(), Located<ForgeError>> {
    template_over("frame", "Frame", body)
}

/// A template `body` over the record view of the fixture `codec_message_{codec}`,
/// imported as `alias`, held to the same rules.
fn template_over(codec: &str, alias: &str, body: &str) -> Result<(), Located<ForgeError>> {
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="probe_seen" sce:type="record:{alias}">
  <sce:import kind="codec" src="codec_message_{codec}.scxml" as="{alias}"/>
  {body}
</scxml>"#
    );
    test_template_check::check(
        &parsed(&text, "probe_seen.scxml"),
        &fixtures(),
        "probe_seen.scxml",
    )
}

/// docs/adr/0102, section 1.1: the matcher of a template over a codec reads
/// the codec's record view: the fixture's template, whose record-match holds
/// the view's fields, an enum by name and the ping arm with its chain, is
/// accepted; one that matches the catch-all arm reads its record of the tag
/// and the body; one that matches the tag the encoding reads, which the view
/// does not hold, is refused as a field of no record is.
#[test]
fn a_template_over_a_codec_reads_its_record_view() {
    let path = fixtures().join("codec_message_seen.scxml");
    let seen = parsed(&read(&path), "codec_message_seen.scxml");
    if let Err(err) = test_template_check::check(&seen, &fixtures(), "codec_message_seen.scxml") {
        panic!("the template over the frame is refused: {err:?}");
    }
    if let Err(err) = template_over_frame(
        r#"<sce:record-match>
    <sce:any-value field="stamp"/>
    <sce:any-value field="mood"/>
    <sce:union-match field="arm" variant="other">
      <sce:record-match>
        <sce:specific field="kind" value="9"/>
        <sce:any-value field="echo"/>
      </sce:record-match>
    </sce:union-match>
  </sce:record-match>"#,
    ) {
        panic!("the catch-all arm is refused: {err:?}");
    }
    let err = template_over_frame(
        r#"<sce:record-match>
    <sce:any-value field="stamp"/>
    <sce:any-value field="mood"/>
    <sce:any-value field="kind"/>
    <sce:any-value field="arm"/>
  </sce:record-match>"#,
    )
    .expect_err("the tag is no field of the view");
    let (code, text) = refusal(&err.error);
    assert_eq!(
        code,
        DiagnosticCode::TestProfileRecordFields.as_str(),
        "{text}"
    );
    assert!(text.contains("kind"), "{text}");
}

/// What generating a tester says that takes, by one receive branch, what the
/// template `template` matches of the codec `codec` on a port of the type
/// `port`, each named by its file in `dir`. The branch stores what `redirect`
/// says into the variables `ext`, a `uint8`, and `amount`, a `uint64`, and runs
/// `content`.
fn tester_over(
    dir: &Path,
    (port, template, codec): (&str, &str, &str),
    redirect: &str,
    content: &str,
) -> Result<(), Located<ForgeError>> {
    let redirect = if redirect.is_empty() {
        String::new()
    } else {
        format!("sce:value-redirect=\"{redirect}\" ")
    };
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-component" name="probe_tester"
       datamodel="sce-static" initial="waiting">
  <sce:import kind="test-port-type" src="{port}.scxml" as="Port"/>
  <sce:import kind="test-template" src="{template}.scxml" as="Taken"/>
  <sce:import kind="codec" src="{codec}.scxml" as="Message"/>
  <sce:test-port id="sut" type="Port"/>
  <datamodel>
    <data id="ext" sce:type="uint8" expr="0"/>
    <data id="amount" sce:type="uint64" expr="0"/>
  </datamodel>
  <state id="waiting">
    <transition sce:receive="sut" sce:test-template="Taken" {redirect}target="passed">
      {content}
      <sce:setverdict value="pass"/>
    </transition>
  </state>
  <final id="passed"/>
</scxml>"#
    );
    let path = dir.join("probe_tester.scxml");
    std::fs::write(&path, text).expect("the tester is written");
    sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .map(|_| ())
}

/// docs/adr/0102, section 1.1, and docs/SCE_TEST_PROFILE.md §11.5: a value
/// redirect stores a part of a codec message, typed by the codec's record view,
/// as it stores one of an event schema's: a field, and a field of the
/// alternative the template proves the body holds. A part the template does not
/// prove, one of another type than its variable, and one of a codec that has no
/// record view are each refused, the last in the words of the view's refusal, on
/// the import the component reaches the codec by.
#[test]
fn a_value_redirect_stores_a_part_of_the_record_view_of_a_codec() {
    const NUMBER: (&str, &str, &str) = (
        "codec_message_tagged_port",
        "codec_message_tagged_number",
        "codec_message_tagged",
    );
    let dir = beside_the_fixtures();
    let stored = "ext := header_ext_id, amount := body.arm.number.amount";
    if let Err(err) = tester_over(dir.path(), NUMBER, stored, "") {
        panic!("a tester that stores two parts of the view is refused: {err:?}");
    }
    for (redirect, why) in [
        (
            "ext := body.arm.blob.octets",
            "the template does not match 'body.arm' only in the alternative 'blob'",
        ),
        (
            "ext := body.arm.number.amount",
            "the part is of uint64, and the variable 'ext' is of uint8",
        ),
    ] {
        let err = tester_over(dir.path(), NUMBER, redirect, "").expect_err("refused");
        let (code, text) = refusal(&err.error);
        assert_eq!(code, DiagnosticCode::TestProfileMessageRead.as_str());
        assert!(text.contains(why), "{redirect}: {text}");
    }

    // The scope of the key's fields is its caller's to say: a flag input.
    for (name, text) in [
        (
            "key_port",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-port-type" name="key_port">
  <sce:import kind="codec" src="codec_message_key.scxml" as="Key"/>
  <sce:message type="Key" direction="in"/>
</scxml>"#,
        ),
        (
            "key_any",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-template" name="key_any" sce:type="record:Key">
  <sce:import kind="codec" src="codec_message_key.scxml" as="Key"/>
  <sce:any-value/>
</scxml>"#,
        ),
    ] {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text)
            .expect("the document is written");
    }
    let err = tester_over(
        dir.path(),
        ("key_port", "key_any", "codec_message_key"),
        "amount := scope",
        "",
    )
    .expect_err("a codec that takes a flag input has no record view");
    let (code, text) = refusal(&err.error);
    assert_eq!(
        code,
        DiagnosticCode::GenerateUnsupportedFeature.as_str(),
        "{text}"
    );
    assert!(text.contains("takes the flag input 'A'"), "{text}");
    assert_eq!(err.location.line, Some(5), "{err:?}");
}

/// docs/adr/0102, amendment of 2026-12-25: a template, a value redirect, and an
/// expression of a branch's content that name an element the encoding derives
/// are refused as ones that name no field are, by the code each rule has, and
/// the message says what the element is derived from; one that names no element
/// of the codec is refused without a reason.
#[test]
fn a_refusal_of_a_derived_element_s_name_says_what_derives_it() {
    let whole = r#"<sce:any-value field="header_ext_id"/><sce:any-value field="header_m"/>
    <sce:any-value field="header_z"/><sce:any-value field="body"/>"#;
    let from_the_arm = "the encoding derives the flag 'header.enc' of the codec \
                        'codec_message_tagged' from the dispatch of 'body' (<sce:variant-dispatch>)";
    if let Err(err) = template_over(
        "tagged",
        "Tagged",
        &format!("<sce:record-match>{whole}</sce:record-match>"),
    ) {
        panic!("the template over the tagged value is refused: {err:?}");
    }
    for (codec, alias, name, why) in [
        ("tagged", "Tagged", "header_enc", Some(from_the_arm)),
        (
            "frame",
            "Frame",
            "kind",
            Some(
                "the encoding derives the field 'kind' of the codec 'codec_message_frame' from \
                 the tag of the codec's variant",
            ),
        ),
        ("tagged", "Tagged", "header_missing", None),
    ] {
        let err = template_over(
            codec,
            alias,
            &format!(r#"<sce:record-match><sce:any-value field="{name}"/></sce:record-match>"#),
        )
        .expect_err("no field of the view");
        let diagnostic = &err.error.to_diagnostics()[0];
        assert_eq!(diagnostic.code, DiagnosticCode::TestProfileRecordFields);
        let said = format!(
            "does not declare{} (declared: ",
            match why {
                Some(why) => format!(", since {why}"),
                None => String::new(),
            }
        );
        assert!(diagnostic.message.contains(&said), "{}", diagnostic.message);
    }

    // An extension of a call is an entry of a chain that writes its flag Z.
    let err = template_over(
        "call",
        "Call",
        r#"<sce:record-match>
    <sce:any-value field="serial"/><sce:any-value field="key"/>
    <sce:list-match field="exts"><sce:record-match>
      <sce:any-value field="header_z"/>
    </sce:record-match></sce:list-match>
  </sce:record-match>"#,
    )
    .expect_err("the chain writes Z");
    let message = &err.error.to_diagnostics()[0].message;
    assert!(
        message.contains(
            "since the codec that holds a 'codec_message_ext' writes its flag 'header.Z'"
        ),
        "{message}"
    );

    let dir = beside_the_fixtures();
    for (redirect, content, code) in [
        (
            "ext := header_enc",
            "",
            DiagnosticCode::TestProfileMessageRead,
        ),
        (
            "",
            r#"<assign location="ext" expr="_event.data.header_enc"/>"#,
            DiagnosticCode::ExpressionUnknownMember,
        ),
        (
            "",
            r#"<if cond="_event.data.header_enc === 1"><sce:setverdict value="fail"/></if>"#,
            DiagnosticCode::ExpressionUnknownMember,
        ),
    ] {
        let err = tester_over(
            dir.path(),
            (
                "codec_message_tagged_port",
                "codec_message_tagged_bare",
                "codec_message_tagged",
            ),
            redirect,
            content,
        )
        .expect_err("no part of the view is the encoding");
        let diagnostic = &err.error.to_diagnostics()[0];
        assert_eq!(diagnostic.code, code, "{}", diagnostic.message);
        assert!(
            diagnostic
                .message
                .contains(&format!(", since {from_the_arm}")),
            "{}",
            diagnostic.message
        );
    }
}

/// docs/adr/0102, sections 1.1 and 2.2: a backend that generates a codec
/// message type (`CODEC_MESSAGE_BACKENDS`, Rust) writes a template of one,
/// and a configuration whose system port carries one declares the codec door
/// of each codec type the port carries: the frame, which the port takes in,
/// decoded and encoded, and the ping, which it only sends, encoded. A backend
/// that generates none refuses both by name. The export writes it since step 3
/// (`a_test_suite_is_exported_to_ttcn3.rs`).
#[test]
fn a_codec_message_type_is_generated_or_refused_by_name() {
    sce_build::compile_forge_file(
        &fixtures().join("codec_message_seen.scxml"),
        Language::Rust,
        &[],
        &options(),
    )
    .unwrap_or_else(|err| panic!("a template of a codec message type is generated: {err:?}"));
    let configuration = sce_build::compile_forge_file(
        &fixtures().join("codec_message_configuration.scxml"),
        Language::Rust,
        &[],
        &options(),
    )
    .unwrap_or_else(|err| {
        panic!("a configuration that carries a codec message type is generated: {err:?}")
    });
    let text: String = configuration
        .files
        .iter()
        .map(|(_, content)| content.as_str())
        .collect();
    for needle in [
        "fn decode_codec_message_frame(octets: &[u8])",
        "fn encode_codec_message_frame(message: &::sce_rust_runtime::test::Message)",
        "fn encode_codec_message_ping(message: &::sce_rust_runtime::test::Message)",
        "fn view_of_codec_message_option(",
        "fn codec_of_codec_message_option(",
        "fn codec_of_codec_message_attr(",
        "::CodecMessageAttrDefaultArm::new(",
        "Default(pair) => ",
        "\"codec_message_frame\" => Some(decode_codec_message_frame(octets)),",
        "decode: decode_octets,",
        "encode: encode_message,",
    ] {
        assert!(
            text.contains(needle),
            "the configuration holds `{needle}`:\n{text}"
        );
    }
    assert!(
        !text.contains("fn decode_codec_message_ping("),
        "the ping is only sent, so the door decodes none: {text}"
    );
    assert!(
        !text.contains("Codecs::NONE;"),
        "the configuration declares its door: {text}"
    );

    let err = sce_build::compile_forge_file(
        &fixtures().join("codec_message_seen.scxml"),
        Language::Go,
        &[],
        &options(),
    )
    .expect_err("a template of a codec message type is refused");
    let (code, text) = refusal(&err.error);
    assert_eq!(
        code,
        DiagnosticCode::GenerateUnsupportedFeature.as_str(),
        "{text}"
    );
    assert!(
        text.contains("is the record view of the codec the document imports as 'Frame'"),
        "{text}"
    );
    assert!(text.contains("is not generated on go yet"), "{text}");

    let err = sce_build::compile_forge_file(
        &fixtures().join("codec_message_configuration.scxml"),
        Language::Go,
        &[],
        &options(),
    )
    .expect_err("a configuration that carries a codec message type is refused");
    let (code, text) = refusal(&err.error);
    assert_eq!(
        code,
        DiagnosticCode::GenerateUnsupportedFeature.as_str(),
        "{text}"
    );
    assert!(
        text.contains("carries 'Frame', the record view of a codec"),
        "{text}"
    );
}

/// The configuration `name` in `dir` generated on `language`, its files as one
/// text, or the code and the text of its refusal.
fn configuration_text(
    dir: &Path,
    name: &str,
    language: Language,
) -> Result<String, (String, String)> {
    sce_build::compile_forge_file(&dir.join(name), language, &[], &options())
        .map(|output| {
            output
                .files
                .iter()
                .map(|(_, content)| content.as_str())
                .collect()
        })
        .map_err(|err| {
            let (code, text) = refusal(&err.error);
            (code.to_string(), text)
        })
}

/// docs/adr/0102, amendment of 2026-12-25: the door writes a flag a value may
/// leave to nobody from the one of the two that says it, and its refusal of a
/// value names that rule in the types that have such a flag alone: a tagged
/// value, whose body is always there, has none.
#[test]
fn a_door_names_the_flag_nothing_says_only_where_its_codec_has_one() {
    const RULE: &str = "or a flag beside what says it, or no flag where nothing does";
    let text = configuration_text(
        &fixtures(),
        "codec_message_tagged_configuration.scxml",
        Language::Rust,
    )
    .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    let encode_of = |name: &str| {
        let start = text
            .find(&format!("fn encode_{name}("))
            .unwrap_or_else(|| panic!("the door encodes '{name}':\n{text}"));
        &text[start..start + text[start..].find("\n}").expect("the end of the function")]
    };
    assert!(!encode_of("codec_message_tagged").contains(RULE), "{text}");
    for name in [
        "codec_message_hint",
        "codec_message_choice",
        "codec_message_stamp",
    ] {
        assert!(encode_of(name).contains(RULE), "{name}: {text}");
    }
    let frames = configuration_text(
        &fixtures(),
        "codec_message_configuration.scxml",
        Language::Rust,
    )
    .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    assert!(!frames.contains(RULE), "{frames}");
}

/// docs/adr/0102, amendment of 2026-12-23: a configuration whose system port
/// takes the octets message type in declares its decode, its encode and the
/// reader of its canonical form in Rust, one that only sends it the encode
/// alone; a backend that generates no codec door refuses both by the type's
/// name.
#[test]
fn a_configuration_of_the_octets_message_type_is_generated_or_refused_by_name() {
    let dir = fixtures().with_file_name("octets_message");
    let both = "octets_message_echo_configuration.scxml";
    let sent = "octets_message_configuration.scxml";
    let text = configuration_text(&dir, both, Language::Rust)
        .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    for needle in [
        "fn decode_octets_16(octets: &[u8])",
        "fn encode_octets_16(message: &::sce_rust_runtime::test::Message)",
        "\"octets_16\" => Some(decode_octets_16(octets)),",
        "fn read_octets_16(",
        "fn canonical_octets_16(",
        "decode: decode_octets,",
    ] {
        assert!(text.contains(needle), "`{needle}` in:\n{text}");
    }
    let text = configuration_text(&dir, sent, Language::Rust)
        .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    assert!(text.contains("fn encode_octets_16("), "{text}");
    assert!(!text.contains("fn decode_octets_16("), "{text}");
    assert!(!text.contains("fn read_octets_16("), "{text}");

    assert_eq!(
        CODEC_MESSAGE_BACKENDS,
        [Language::Rust],
        "a backend that joins the registry is held above, as Rust is"
    );
    for &language in Language::ALL
        .iter()
        .filter(|language| !CODEC_MESSAGE_BACKENDS.contains(language))
    {
        for name in [both, sent] {
            let (code, text) = configuration_text(&dir, name, language)
                .expect_err("a configuration of the octets message type is refused");
            assert_eq!(
                code,
                DiagnosticCode::GenerateUnsupportedFeature.as_str(),
                "{language:?} {name}: {text}"
            );
            assert!(
                text.contains("carries the octets message type 'octets_16'"),
                "{language:?} {name}: {text}"
            );
        }
    }
}

/// The document `name` of the kind and attributes `attributes`, whose content is
/// `body`, written into `dir`.
fn document(dir: &Path, name: &str, attributes: &str, body: &str) {
    let text = format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         version=\"1.0\" name=\"{name}\" {attributes}>{body}</scxml>"
    );
    std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a document");
}

/// The configuration in Rust of one system port that takes the codec `codec`
/// of `dir` in and sends it, written into `dir` beside it, or the code and the
/// text of its refusal.
fn configuration_over(dir: &Path, codec: &str) -> Result<String, (String, String)> {
    document(
        dir,
        "over_port",
        "sce:kind=\"test-port-type\"",
        &format!(
            "<sce:import kind=\"codec\" src=\"{codec}.scxml\" as=\"Message\"/>\
             <sce:message type=\"Message\" direction=\"inout\"/>"
        ),
    );
    document(
        dir,
        "over_tester",
        "sce:kind=\"test-component\" datamodel=\"sce-static\" initial=\"passing\"",
        "<sce:import kind=\"test-port-type\" src=\"over_port.scxml\" as=\"Port\"/>\
         <sce:test-port id=\"sut\" type=\"Port\"/>\
         <state id=\"passing\"><transition target=\"passed\">\
         <sce:setverdict value=\"pass\"/></transition></state><final id=\"passed\"/>",
    );
    document(
        dir,
        "over_configuration",
        "sce:kind=\"test-configuration\"",
        "<sce:import kind=\"test-component\" src=\"over_tester.scxml\" as=\"Tester\"/>\
         <sce:import kind=\"test-port-type\" src=\"over_port.scxml\" as=\"Port\"/>\
         <sce:mtc type=\"Tester\"/><sce:system-port id=\"sut\" type=\"Port\"/>\
         <sce:map component=\"mtc\" port=\"sut\" system-port=\"sut\"/>",
    );
    configuration_text(dir, "over_configuration.scxml", Language::Rust)
}

/// docs/adr/0102, section 4.3 and the amendment of 2026-12-27: the door of a
/// CBOR codec crosses each entry by its id. A codec whose decode lends its texts
/// and byte strings is held in its owned form, one whose value lends nothing as
/// it is; a record, a union and a list are of one type on both sides and cross
/// whole, a record of plain data copied; an entry that may be absent crosses by
/// the option both sides hold; and an id is spelled as each side's struct
/// spells it.
#[test]
fn a_cbor_codec_crosses_a_door_of_its_own_entries() {
    let text = configuration_text(
        &fixtures().with_file_name("cbor_message"),
        "cbor_message_configuration.scxml",
        Language::Rust,
    )
    .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    for needle in [
        "cbor_message_note::CborMessageNote::decode(&mut cursor)",
        "value.try_into_owned_in::<::sce_forge_runtime::codec::DefaultStorage>()",
        "cbor_message_note::CborMessageNoteOwned {",
        "cbor_message_batch::CborMessageBatch::decode(&mut cursor)",
        "short_memo: match &value.short_memo {",
        "offset: value.offset,",
        "place: value.place.clone()",
        "marks: view.marks.clone()",
        "gaps: view.gaps.clone()",
    ] {
        assert!(text.contains(needle), "`{needle}` in:\n{text}");
    }
}

/// docs/adr/0102, amendment of 2026-12-27: the door refuses, by the entry's
/// name, a codec that holds a value the test log writes no form of, at any
/// depth, and says what a float is written as instead; the record view of the
/// same codec is derived, since it is the codec's alone.
#[test]
fn a_codec_no_trace_writes_is_refused_by_the_entry_that_has_no_form() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    let dir = dir.path();
    let schema = "sce:kind=\"event-schema\" sce:event-name=\"load.held\"";
    document(
        dir,
        "over_load",
        schema,
        "<datamodel><data id=\"grams\" sce:type=\"float32\" sce:direction=\"in\"/></datamodel>",
    );
    document(
        dir,
        "over_kind",
        "sce:kind=\"enum\" sce:underlying-type=\"uint8\"",
        "<datamodel><data id=\"variants\"><sce:variant name=\"empty\" value=\"0\"/>\
         <sce:variant name=\"laden\" value=\"1\"/></data></datamodel>",
    );
    document(
        dir,
        "over_scale",
        "sce:kind=\"union\"",
        "<sce:import kind=\"enum\" src=\"over_kind.scxml\" as=\"Kind\"/>\
         <sce:import kind=\"event-schema\" src=\"over_load.scxml\" as=\"Load\"/>\
         <datamodel><data id=\"kind\" sce:type=\"enum:Kind\"><sce:case variant=\"empty\"/>\
         <sce:case variant=\"laden\" record=\"Load\"/></data></datamodel>",
    );
    for (ty, float) in [
        ("float64", "float64"),
        ("optional&lt;float32&gt;", "float32"),
        ("list&lt;float64&gt;[2]", "float64"),
        ("record:Load", "float32"),
        ("optional&lt;record:Load&gt;", "float32"),
        ("list&lt;union:Scale&gt;[2]", "float32"),
    ] {
        document(
            dir,
            "over_codec",
            "sce:kind=\"codec\" sce:encoding=\"cbor\" sce:codec-format=\"2\"",
            &format!(
                "<sce:import kind=\"event-schema\" src=\"over_load.scxml\" as=\"Load\"/>\
                 <sce:import kind=\"union\" src=\"over_scale.scxml\" as=\"Scale\"/>\
                 <datamodel><data id=\"raw\" sce:type=\"bytes\" sce:direction=\"in\"/>\
                 <data id=\"serial\" sce:type=\"uint8\" sce:key=\"0\" sce:direction=\"out\"/>\
                 <data id=\"weight\" sce:type=\"{ty}\" sce:key=\"1\" sce:direction=\"out\"/>\
                 </datamodel>"
            ),
        );
        let view = view_of(dir, "over_codec.scxml");
        assert!(view.is_ok(), "{ty}: the view is derived: {view:?}");
        let (code, text) =
            configuration_over(dir, "over_codec").expect_err("a float has no form in the test log");
        assert_eq!(
            code,
            DiagnosticCode::GenerateUnsupportedFeature.as_str(),
            "{ty}: {text}"
        );
        for part in [
            "no trace writes the field 'weight' of the record view of 'over_codec'",
            &format!("a value of {float} has no form in the test log"),
            "write an integer that counts a stated fraction of the unit, or a text of a stated \
             bound",
        ] {
            assert!(text.contains(part), "{ty}: `{part}` in: {text}");
        }
    }
}

/// docs/adr/0102, amendment of 2026-12-27: the door of a content-line codec is
/// not written yet, and is refused by that name where a port type carries one.
#[test]
fn a_content_line_codec_has_no_door_yet() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    for entry in std::fs::read_dir(resources()).expect("the fixture directory reads") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .expect("a file")
            .to_string_lossy()
            .into_owned();
        if name.contains("_content_line_") {
            std::fs::copy(&path, dir.path().join(&name)).expect("the fixture is copied");
        }
    }
    let (code, text) = configuration_over(dir.path(), "codec_content_line_records")
        .expect_err("a content-line codec has no door yet");
    assert_eq!(code, DiagnosticCode::GenerateUnsupportedFeature.as_str());
    assert!(
        text.contains(
            "the door of a content-line codec, which 'codec_content_line_records' is, is not \
             written yet"
        ),
        "{text}"
    );
}

/// A field of a positional codec is spelled on both sides of the door as each
/// side's struct spells it, whatever case its id is written in.
#[test]
fn a_door_spells_a_field_as_its_structs_do() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    document(
        dir.path(),
        "over_codec",
        "sce:kind=\"codec\" sce:default-endian=\"big\"",
        "<datamodel><sce:field id=\"pageCount\" sce:type=\"uint8\" sce:byte=\"0\" \
         sce:bit-size=\"8\"/></datamodel>",
    );
    let text = configuration_over(dir.path(), "over_codec")
        .unwrap_or_else(|refused| panic!("the configuration is generated: {refused:?}"));
    for needle in [
        "page_count: value.page_count",
        "page_count: view.page_count",
    ] {
        assert!(text.contains(needle), "`{needle}` in:\n{text}");
    }
}

/// docs/adr/0102, amendment of 2026-12-23: a record the system ports carry
/// under the name of an octets message type they carry too would be one name
/// for two types in the test log, so the configuration is refused.
#[test]
fn a_record_named_as_an_octets_message_type_is_refused() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    let document = |name: &str, attributes: &str, body: &str| {
        document(dir.path(), name, attributes, body);
    };
    document(
        "octets_16",
        "sce:kind=\"event-schema\" sce:event-name=\"octets.sixteen\"",
        "<datamodel><data id=\"count\" sce:type=\"uint8\" sce:direction=\"in\"/></datamodel>",
    );
    document(
        "alike_port",
        "sce:kind=\"test-port-type\"",
        "<sce:import kind=\"event-schema\" src=\"octets_16.scxml\" as=\"Alike\"/>\
         <sce:message type=\"octets\" max-size=\"16\" direction=\"out\"/>\
         <sce:message type=\"Alike\" direction=\"in\"/>",
    );
    document(
        "alike_tester",
        "sce:kind=\"test-component\" datamodel=\"sce-static\" initial=\"passing\"",
        "<sce:import kind=\"test-port-type\" src=\"alike_port.scxml\" as=\"AlikePort\"/>\
         <sce:test-port id=\"sut\" type=\"AlikePort\"/>\
         <state id=\"passing\"><transition target=\"passed\">\
         <sce:setverdict value=\"pass\"/></transition></state><final id=\"passed\"/>",
    );
    document(
        "alike_configuration",
        "sce:kind=\"test-configuration\"",
        "<sce:import kind=\"test-component\" src=\"alike_tester.scxml\" as=\"Tester\"/>\
         <sce:import kind=\"test-port-type\" src=\"alike_port.scxml\" as=\"AlikePort\"/>\
         <sce:mtc type=\"Tester\"/><sce:system-port id=\"sut\" type=\"AlikePort\"/>\
         <sce:map component=\"mtc\" port=\"sut\" system-port=\"sut\"/>",
    );
    let (_, text) = configuration_text(dir.path(), "alike_configuration.scxml", Language::Rust)
        .expect_err("two types of one name are refused");
    assert!(
        text.contains("two types its system ports carry are named 'octets_16'"),
        "{text}"
    );
}

/// docs/adr/0102, section 1.1: a test component that receives a codec message
/// type, its branch reading the message, is generated in Rust: the machine
/// holds every record the view derives, the enum its field names and the enum
/// of the tag of its arms, and makes its value from the value of the view's
/// unit.
#[test]
fn a_tester_that_reads_a_codec_message_is_generated_in_rust() {
    let tester = fixtures().join("codec_message_tester.scxml");
    if let Err(err) = sce_build::compile_scxml_lang_typed(
        tester.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
    ) {
        panic!("the tester is generated in Rust: {err:?}");
    }
}

// ── C-2: the record view is the oracle's value ──────────────────

/// `value`, a decoded value of the numerical reference, as the canonical form of
/// a value of `ty`, read in `scope` (docs/SCE_TEST_PROFILE.md §12.5): an
/// integer as its digits, an enum's number as its variant's name, a byte
/// string as upper-case hex, an absent field left out, and the `value` or
/// `values` of a line record under the id of the property it is the value of. A key of a
/// decoded record the view does not hold fails the test.
fn canonical(ty: &ValueType, value: &Value, scope: &TypeScope) -> Value {
    match ty {
        TypeOf::Scalar(SceType::Bool) => value.clone(),
        TypeOf::Scalar(SceType::Enum(reference)) => {
            let declared = &scope.enums[&reference.alias];
            match value {
                Value::Number(number) => {
                    let number = i128::from(number.as_i64().expect("an enum's number"));
                    let variant = declared
                        .variants
                        .iter()
                        .find(|variant| variant.value == number)
                        .unwrap_or_else(|| panic!("{number} names no variant of {declared:?}"));
                    Value::String(variant.name.clone())
                }
                other => other.clone(),
            }
        }
        TypeOf::Scalar(_) => match value {
            Value::Number(number) => Value::String(number.to_string()),
            other => other.clone(),
        },
        TypeOf::Text { .. } => value.clone(),
        TypeOf::Bytes { .. } => {
            let octets = value
                .as_array()
                .expect("a byte string is decoded as its octets");
            Value::String(
                octets
                    .iter()
                    .map(|octet| format!("{:02X}", octet.as_u64().expect("an octet")))
                    .collect(),
            )
        }
        TypeOf::Optional { elem } => match value {
            Value::Null => Value::Null,
            held => canonical(elem, held, scope),
        },
        TypeOf::List { elem, .. } => Value::Array(
            value
                .as_array()
                .unwrap_or_else(|| panic!("a list ({ty}) is decoded as an array: {value}"))
                .iter()
                .map(|element| canonical(elem, element, scope))
                .collect(),
        ),
        TypeOf::Record { alias } => {
            let record = &scope.records[alias];
            let decoded = value.as_object().expect("a record is decoded as an object");
            let last = record.fields.last().map(|(id, _)| id.as_str());
            let line = alias.ends_with("_line");
            let mut object = serde_json::Map::new();
            let mut read: Vec<&str> = Vec::new();
            for (id, field) in &record.fields {
                let key = match ["value", "values"]
                    .iter()
                    .find(|key| decoded.contains_key(**key))
                {
                    Some(key) if line && Some(id.as_str()) == last && !decoded.contains_key(id) => {
                        *key
                    }
                    _ => id.as_str(),
                };
                read.push(key);
                let held = decoded.get(key).unwrap_or(&Value::Null);
                match field {
                    TypeOf::Optional { elem } if !held.is_null() => {
                        object.insert(id.clone(), canonical(elem, held, &record.scope));
                    }
                    TypeOf::Optional { .. } => {}
                    other => {
                        object.insert(id.clone(), canonical(other, held, &record.scope));
                    }
                }
            }
            for key in decoded.keys() {
                assert!(
                    read.contains(&key.as_str()),
                    "the view '{alias}' holds no field for the decoded '{key}'"
                );
            }
            Value::Object(object)
        }
        TypeOf::Union { alias } => {
            let union = &scope.unions[alias];
            let (variant, case) = value
                .as_object()
                .and_then(|object| object.iter().next())
                .expect("a union is decoded as an object of its case");
            let record = union
                .cases
                .iter()
                .find(|c| c.variant.name == *variant)
                .and_then(|c| c.record.clone());
            let held = match record {
                Some(record) => canonical(&TypeOf::Record { alias: record }, case, &union.scope),
                None => Value::Object(serde_json::Map::new()),
            };
            let mut object = serde_json::Map::new();
            object.insert(variant.clone(), held);
            Value::Object(object)
        }
        other => panic!("the view holds no {other} in the fixtures"),
    }
}

/// docs/adr/0102, C-2: every decoded case of the content-line and CBOR codecs
/// of the numerical reference, converted to the record view, is a value of the
/// view: the reader of the canonical form a trace's input is read by reads it,
/// every bound and every enum held. The cases are the independent models'
/// (`tests/forge/conformance/content_line_model.py` and the CBOR catalog), so
/// the view is held to them and not to itself. `codec_cbor_composed` is not
/// among them: a float has no type of the profile (docs/SCE_TEST_PROFILE.md
/// §8.1), so its view has no canonical form.
#[test]
fn the_record_view_is_the_value_the_reference_decodes() {
    let reference: Value = serde_json::from_str(&read(
        &repo().join("tests/forge/conformance/numerical_reference.json"),
    ))
    .expect("the numerical reference is JSON");
    let mut read_cases = 0;
    for name in [
        "codec_content_line_event",
        "codec_content_line_records",
        "codec_content_line_required_lists",
        "codec_content_line_enums",
        "codec_cbor_map",
    ] {
        let view = view_of(&resources(), &format!("{name}.scxml")).expect("a view");
        let mut scope = TypeScope::default();
        scope
            .records
            .insert("Message".to_string(), view.record.clone());
        let ty = TypeOf::Record {
            alias: "Message".to_string(),
        };
        let cases = reference["codecs"][name]["cases"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} has cases"));
        for (index, case) in cases.iter().enumerate() {
            let Some(decoded) = case.get("decoded") else {
                continue;
            };
            let text = canonical(&ty, decoded, &scope).to_string();
            if let Err(why) = trace_check::read_canonical(&text, &ty, &scope) {
                panic!("{name} case {index}: {text} is no value of the view: {why}");
            }
            read_cases += 1;
        }
    }
    assert!(read_cases > 300, "only {read_cases} case(s) were read");
}

// ── C-3: the binding is the suite's ─────────────────────────────

/// docs/adr/0102, section 1.3: a suite that binds every codec message type its
/// system port carries to one module is accepted with the documents it
/// reaches: the port type, the template, the configuration and the test case.
#[test]
fn a_suite_that_binds_the_codecs_its_system_port_carries_is_accepted() {
    for name in [
        "codec_message_port.scxml",
        "codec_message_configuration.scxml",
        "codec_message_case.scxml",
        "codec_message_suite.scxml",
        "codec_message_tagged_port.scxml",
        "codec_message_tagged_configuration.scxml",
        "codec_message_tagged_case.scxml",
        "codec_message_tagged_suite.scxml",
    ] {
        if let Err(err) = check(name) {
            panic!("{name} is refused: {err:?}");
        }
    }
    let path = fixtures().join("codec_message_suite.scxml");
    let suite = parsed(&read(&path), "codec_message_suite.scxml");
    let sce_build::forge::model::ForgeDocument::TestSuite(suite) = suite.document else {
        panic!("a suite");
    };
    let bindings: Vec<(&str, &str, bool)> = suite
        .codec_bindings
        .iter()
        .map(|b| (b.codec_type.as_str(), b.ttcn3_module.as_str(), b.canonical))
        .collect();
    assert_eq!(
        bindings,
        [
            ("Frame", "frame_types", true),
            ("Ping", "frame_types", false),
            ("Envelope", "frame_types", false),
            ("Batch", "frame_types", false),
            ("Bundle", "frame_types", false),
            ("Packed", "frame_types", false),
            ("Parcel", "frame_types", false)
        ]
    );
}

/// Each refusal of a binding: the suite, the `actual` its record reports, the
/// line of the binding it stands on, and what its message says.
const REFUSALS: &[(&str, &str, u32, &str)] = &[
    (
        "refused_binding_event_schema.scxml",
        "Report",
        9,
        "names the event schema 'codec_message_report.scxml'",
    ),
    (
        "refused_binding_unimported.scxml",
        "Frame",
        7,
        "names no document the suite imports",
    ),
    (
        "refused_binding_not_carried.scxml",
        "Pong",
        12,
        "binds the codec 'codec_message_pong.scxml', which no system port of the suite carries",
    ),
    (
        "refused_binding_twice.scxml",
        "Frame",
        11,
        "which <sce:codec-binding type=\"Frame\"> binds already",
    ),
    (
        "refused_binding_two_modules.scxml",
        "Ping",
        11,
        "the closure of the module 'frame_types' holds too",
    ),
    (
        "refused_binding_reference_bound.scxml",
        "Frame",
        11,
        "which the message type 'Ping' of the port type",
    ),
    (
        "refused_binding_reached_by_a_variable.scxml",
        "Frame",
        11,
        "which the variable 'last' of the component 'codec_message_tester_report' reaches",
    ),
];

/// docs/adr/0102, C-3: each rule of section 1.3 is refused as
/// `test-profile/codec-binding`, in the suite, on the binding that breaks it,
/// its `type` the `actual`.
#[test]
fn a_codec_binding_is_declared_by_its_suite() {
    let mut wrong: Vec<String> = Vec::new();
    for (name, actual, line, says) in REFUSALS {
        let Err(err) = check(name) else {
            wrong.push(format!("{name}: accepted"));
            continue;
        };
        let diagnostic = &err.error.to_diagnostics()[0];
        let text = format!("{err:?}");
        if diagnostic.code != DiagnosticCode::TestProfileCodecBinding {
            wrong.push(format!("{name}: {}: {text}", diagnostic.code.as_str()));
            continue;
        }
        if diagnostic.actual.as_deref() != Some(*actual) {
            wrong.push(format!(
                "{name}: actual {:?}, expected {actual:?}",
                diagnostic.actual
            ));
        }
        if !err.location.file.ends_with(name) || err.location.line != Some(*line) {
            wrong.push(format!(
                "{name}: placed at {}:{:?}, expected line {line}",
                err.location.file, err.location.line
            ));
        }
        if !diagnostic.message.contains(says) {
            wrong.push(format!("{name}: does not say {says:?}: {text}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every refusal fixture of the directory is judged by one of the tests above,
/// so a fixture whose row is lost cannot pass by not being read.
#[test]
fn every_refusal_fixture_is_judged() {
    let mut on_disk: Vec<String> = std::fs::read_dir(fixtures())
        .expect("the fixture directory reads")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.starts_with("refused_"))
        .collect();
    on_disk.sort();
    let mut judged: Vec<String> = REFUSALS
        .iter()
        .map(|(name, ..)| (*name).to_string())
        .chain(std::iter::once(
            "refused_port_type_flag_input.scxml".to_string(),
        ))
        .collect();
    judged.sort();
    assert_eq!(on_disk, judged);
}
