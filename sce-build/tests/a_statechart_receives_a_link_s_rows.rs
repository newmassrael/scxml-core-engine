// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that imports a link whose rows carry values of their own
//! (docs/adr/0111, D1, as amended 2026-12-07): each row's event is an event of
//! the machine whose data is the record view of the value its row carries,
//! with the handle of the instance it came from as `link` and, where the
//! value is decoded behind the framer's, the framer's view as `header`.
//!
//! The committed document is
//! `tests/forge/conformance/link_events/link_events_sessions.scxml`, read with
//! its imports. Each refusal is a document of its own, written beside copies
//! of the link and the codecs it imports, so the refusal is the one rule it
//! breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_rows::{row_alias, view_alias, HEADER_FIELD, LINK_FIELD};
use sce_build::forge::model::SceType;
use sce_build::forge::value_type::ValueType;
use sce_build::model::{SCXMLModel, SLOT_INDEX_SRC};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// The text of the committed document.
fn sessions_text() -> String {
    std::fs::read_to_string(fixtures().join("link_events_sessions.scxml"))
        .expect("read the document")
}

/// The committed document, parsed from its file so its imports resolve.
fn sessions() -> SCXMLModel {
    let path = fixtures().join("link_events_sessions.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The link the committed document imports, the dialed link, and the codecs
/// they read.
const LINKS: &[&str] = &[
    "link_events_session.scxml",
    "link_events_dialed.scxml",
    "link_events_frame.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
];

/// The committed link the document imports as `session`.
fn session_link() -> String {
    std::fs::read_to_string(fixtures().join("link_events_session.scxml")).expect("read the link")
}

/// A `sce-static` document importing the link of the file `link` as
/// `session`, with `peer` a handle of it, whose root carries `root` and whose
/// one state `s0` carries `state`.
fn document(link: &str, root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="sessions" initial="s0">
  <sce:import kind="link" src="{link}" as="session"/>
  {root}
  <datamodel>
    <data id="peer" sce:type="link:session"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}</state>
</scxml>"#
    )
}

/// `text` parsed from a file of its own beside copies of the committed link
/// and codecs (`extra` written beside them too), so its imports resolve: the
/// file `sessions.scxml`, which names the machine `sessions`.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    read_beside_as("sessions.scxml", text, extra)
}

/// `text` parsed from the file `file` beside copies of the committed link and
/// codecs (`extra` written beside them too), so its imports resolve. A
/// statechart's machine is named by the stem of its file, so a copy of a
/// committed document written under the committed name is the machine the
/// committed document is.
fn read_beside_as(
    file: &str,
    text: &str,
    extra: &[(&str, &str)],
) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in LINKS {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join(file);
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

fn refusal(text: &str, extra: &[(&str, &str)]) -> ForgeError {
    match read_beside(text, extra) {
        Ok(_) => panic!("the document is refused"),
        Err(error) => error,
    }
}

/// The document importing a copy of the committed link, edited by `edit`,
/// refused. The copy is written in the committed link's place: a document is
/// named by its file, so the link keeps its name, and a refusal names it as
/// it names the committed one.
fn refusal_of_link(edit: impl Fn(&str) -> String) -> ForgeError {
    let committed = session_link();
    let edited = edit(&committed);
    assert_ne!(edited, committed, "the copy is edited");
    refusal(
        &document("link_events_session.scxml", "", ""),
        &[("link_events_session.scxml", &edited)],
    )
}

/// The `generate/invalid-config` refusal `error` is: the link generation's own
/// words.
fn link_refusal(error: ForgeError) -> String {
    match error {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::InvalidConfig(why) => why,
            other => panic!("refused, but not as the link refuses it: {other:?}"),
        },
        other => panic!("refused by something other than generation: {other:?}"),
    }
}

/// The fields of the record `alias` names in the machine's scope.
fn fields<'m>(m: &'m SCXMLModel, alias: &str) -> &'m [(String, ValueType)] {
    &m.imported_type_scope
        .records
        .get(alias)
        .unwrap_or_else(|| panic!("the record {alias} is derived"))
        .fields
}

fn field(id: &str, ty: ValueType) -> (String, ValueType) {
    (id.to_string(), ty)
}

fn record(alias: &str) -> ValueType {
    ValueType::Record {
        alias: alias.to_string(),
    }
}

const EVENTS: [&str; 3] = ["session.greeting", "session.item", "session.frame"];

#[test]
fn the_derived_records_are_named_after_the_codec_and_the_event() {
    assert_eq!(view_alias("link_events_frame"), "LinkEventsFrameView");
    assert_eq!(row_alias("session.greeting"), "SessionGreetingRow");
    assert_eq!((LINK_FIELD, HEADER_FIELD), ("link", "header"));
}

#[test]
fn each_row_s_event_carries_the_record_view_of_its_value() {
    let m = sessions();
    let slot = m
        .host_handle_record(SLOT_INDEX_SRC)
        .expect("a handle's record is imported");
    let header = view_alias("link_events_frame");
    for (event, carried) in [
        (
            "session.greeting",
            vec![
                field(LINK_FIELD, record(slot)),
                field(HEADER_FIELD, record(&header)),
                field("peer", ValueType::Scalar(SceType::Uint8)),
                field(
                    "version",
                    ValueType::Optional {
                        elem: Box::new(ValueType::Scalar(SceType::Uint16)),
                    },
                ),
            ],
        ),
        (
            "session.item",
            vec![
                field(LINK_FIELD, record(slot)),
                field(HEADER_FIELD, record(&header)),
                field("seq", ValueType::Scalar(SceType::Uint16)),
            ],
        ),
        (
            "session.frame",
            vec![
                field(LINK_FIELD, record(slot)),
                field("msg_id", ValueType::Scalar(SceType::Uint8)),
                field("payload_len", ValueType::Scalar(SceType::Uint16)),
            ],
        ),
    ] {
        let alias = row_alias(event);
        assert_eq!(fields(&m, &alias), carried.as_slice(), "{event}");
        let schema = m
            .imported_event_schemas
            .get(event)
            .unwrap_or_else(|| panic!("{event} is typed"));
        assert_eq!(schema.event_name, event);
        let derived = m
            .imported_records
            .get(&alias)
            .unwrap_or_else(|| panic!("{alias} is a record of the machine"));
        assert_eq!(schema.name, derived.name, "{event} carries {alias}");
    }
}

#[test]
fn the_framer_s_view_is_a_record_of_the_fields_its_value_says() {
    let m = sessions();
    let header = view_alias("link_events_frame");
    assert_eq!(
        fields(&m, &header),
        [
            field("msg_id", ValueType::Scalar(SceType::Uint8)),
            field("payload_len", ValueType::Scalar(SceType::Uint16)),
        ]
        .as_slice()
    );
    let identity = &m.imported_type_scope.records[&header].identity;
    assert!(identity.ends_with("#record-view"), "{identity}");
    assert!(m.imported_records.contains_key(&header));
}

#[test]
fn each_row_s_event_is_an_event_of_the_machine_carried_by_its_link() {
    let m = sessions();
    assert_eq!(m.link_kinds.len(), 1);
    assert_eq!(m.link_kinds[0].alias, "session");
    assert_eq!(m.link_kinds[0].rows, EVENTS.map(str::to_string).to_vec());
    for event in EVENTS {
        assert!(
            m.events.contains(event),
            "{event} is an event of the machine"
        );
        assert!(m.is_link_table_event(event), "{event} is the link's");
        assert_eq!(m.link_carried_by(event), Some(0), "{event}");
        assert_eq!(m.link_opened_by(event), None, "{event} opens nothing");
    }
    assert!(!m.is_link_table_event("stop"));
    assert_eq!(m.link_carried_by("stop"), None);
}

#[test]
fn a_row_s_link_stored_where_no_handle_is_held_is_refused() {
    let state = r#"<transition event="session.item"><assign location="count" expr="_event.data.link"/></transition>"#;
    match refusal(&document("link_events_session.scxml", "", state), &[]) {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct, rule, ..
            } => {
                assert_eq!(construct, "<assign location=\"count\">");
                assert!(rule.contains("link:session"), "{rule}");
            }
            other => panic!("refused as something other than a static rule: {other:?}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}"),
    }
}

#[test]
fn an_event_an_imported_schema_types_too_is_refused() {
    let schema = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_greeting"
       sce:event-name="session.greeting">
  <datamodel>
    <data id="peer" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>"#;
    let root = r#"<sce:import kind="event-schema" src="schema_greeting.scxml" as="Greeting"/>"#;
    let text = document("link_events_session.scxml", root, "");
    match refusal(&text, &[("schema_greeting.scxml", schema)]) {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::LinkRowTypedTwice {
                construct,
                event,
                detail,
            } => {
                assert_eq!(construct, "<sce:import kind=\"link\" as=\"session\">");
                assert_eq!(event, "session.greeting");
                assert!(
                    detail.contains("the imported schema schema_greeting types it too"),
                    "{detail}"
                );
            }
            other => panic!("refused, but not as an event typed twice: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

#[test]
fn an_event_a_link_s_table_posts_is_refused() {
    let committed = session_link();
    let twin = committed.replace("event=\"session.frame\"", "event=\"dialed.closed\"");
    assert_ne!(twin, committed, "the copy renames the row");
    let root = r#"<sce:import kind="link" src="link_events_dialed.scxml" as="dialed"/>"#;
    let text = document("twin.scxml", root, "");
    match refusal(&text, &[("twin.scxml", &twin)]) {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::DuplicateId { id, .. } => assert_eq!(id, "dialed.closed"),
            other => panic!("refused, but not for the event: {other:?}"),
        },
        other => panic!("an event two producers post is refused, not {other:?}"),
    }
}

#[test]
fn a_row_that_binds_no_flag_input_its_codec_takes_is_refused_in_the_link_s_words() {
    let why = link_refusal(refusal_of_link(|link| {
        link.replace("<sce:input name=\"wide\" expr=\"0\"/>", "")
    }));
    assert!(
        why.starts_with(
            "link 'link_events_session': its <sce:inbound event=\"session.greeting\"> row: \
             the codec 'link_events_greeting' takes the flag input 'wide'"
        ),
        "{why}"
    );
}

#[test]
fn a_row_whose_each_names_no_list_is_refused_in_the_link_s_words() {
    let why = link_refusal(refusal_of_link(|link| {
        link.replace("each=\"items\"", "each=\"count\"")
    }));
    assert!(
        why.contains(
            "each=\"count\" names a field of the codec 'link_events_batch' that is no list"
        ),
        "{why}"
    );
}

#[test]
fn rows_of_one_event_that_carry_values_of_two_codecs_are_refused() {
    let why = link_refusal(refusal_of_link(|link| {
        link.replace("event=\"session.item\"", "event=\"session.greeting\"")
    }));
    assert!(
        why.contains("carry values of two codecs, link_events_greeting and link_events_item"),
        "{why}"
    );
}

#[test]
fn a_value_the_record_view_does_not_hold_yet_is_refused_by_name() {
    let mood = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="link_events_mood" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="calm" value="1"/>
      <sce:variant name="cross" value="2"/>
    </data>
  </datamodel>
</scxml>"#;
    let moody = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="link_events_moody">
  <sce:import src="link_events_mood.scxml" kind="enum" as="mood"/>
  <datamodel>
    <sce:field id="mood" sce:type="enum:mood" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let committed = session_link();
    let moody_link = committed
        .replace(
            "  <sce:events>\n",
            "  <sce:import as=\"link_events_moody\" src=\"link_events_moody.scxml\" kind=\"codec\"/>\n  <sce:events>\n",
        )
        .replace(
            "    <sce:inbound event=\"session.frame\"/>\n",
            "    <sce:inbound event=\"session.mood\" when=\"decoded.msg_id === 0x05\"\n                 decode=\"link_events_moody\"/>\n    <sce:inbound event=\"session.frame\"/>\n",
        );
    assert_eq!(
        moody_link.matches("link_events_moody").count(),
        3,
        "the copy imports the codec and decodes a row by it"
    );
    let text = document("moody_link.scxml", "", "");
    match refusal(
        &text,
        &[
            ("link_events_mood.scxml", mood),
            ("link_events_moody.scxml", moody),
            ("moody_link.scxml", &moody_link),
        ],
    ) {
        ForgeError::Generate(refused) => match *refused {
            GenerateError::UnsupportedFeature { detail, .. } => {
                assert!(
                    detail.contains("<sce:import kind=\"link\" as=\"session\">"),
                    "{detail}"
                );
                assert!(
                    detail.contains(
                        "the field 'mood' of the codec 'link_events_moody' is of an enumeration"
                    ),
                    "{detail}"
                );
            }
            other => panic!("refused as something other than unsupported: {other:?}"),
        },
        other => panic!("refused by something other than generation: {other:?}"),
    }
}

/// The templates every generator reads.
fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tools/codegen/templates")
}

/// The committed document, as the Rust lane writes it.
fn rust_machine() -> String {
    rust_of(sessions())
}

/// The statechart `m`, as the Rust lane writes it.
fn rust_of(mut m: SCXMLModel) -> String {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .unwrap_or_else(|refused| panic!("the Rust machine is written: {refused:?}"))
}

/// The definition in `rust` of the struct `name`, to the line that closes
/// it. The machine holds its own variables in the storage it keeps in place,
/// `<data id="tag" sce:type="bytes[4]">` among them, so what a record holds is
/// read off the record and not off the whole machine.
fn rust_struct<'r>(rust: &'r str, name: &str) -> &'r str {
    let head = format!("pub struct {name} {{\n");
    let start = rust
        .find(&head)
        .unwrap_or_else(|| panic!("the Rust machine writes {head}:\n{rust}"));
    let end = start
        + rust[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{name} ends"));
    &rust[start..=end]
}

/// The statechart `m`, as the C11 lane writes it from the tree of every lane's
/// templates: its header and its source, one after the other.
fn c11_of(mut m: SCXMLModel) -> String {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(&m, &templates(), &stem, None)
        .unwrap_or_else(|refused| panic!("the C11 machine is written: {refused:?}"));
    output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The two lanes that keep a machine's link table write the machine whose
/// events carry the record views of the rows of its link. The Rust machine
/// reads its own lane's templates, and the C11 machine the tree of every
/// lane's. A row's event has no inject seam: the link that receives the frame
/// raises it.
#[test]
fn the_lanes_that_keep_the_table_write_a_machine_that_receives_rows() {
    let rust = rust_machine();
    for event in ["session_greeting", "session_item", "session_frame"] {
        assert!(
            !rust.contains(&format!("fn raise_{event}(")),
            "no inject seam raises {event}"
        );
    }
    let c11 = c11_of(sessions());
    for event in ["session_greeting", "session_item", "session_frame"] {
        for seam in [
            format!("link_events_sessions_raise_{event}_typed("),
            format!("link_events_sessions_process_{event}_with("),
        ] {
            assert!(
                !c11.contains(&seam),
                "no inject seam or lend of a host raises {event}"
            );
        }
    }
}

/// docs/adr/0111, D2: the Rust machine receives each event its link's pump
/// raises through the coupling it writes, which names the link's module and
/// its framer's by the sibling convention: under the drive by
/// `LinkEventsSessionsReceive`, off it by `LinkEventsSessionsPost`. Each event
/// is made of the value its row carries, the framer's value where its record
/// holds a header, and the handle of the instance, which the policy hands the
/// engine back as the link's `link_row`.
#[test]
fn the_rust_machine_receives_each_row_s_event_through_its_coupling() {
    let rust = rust_machine();
    for written in [
        "pub trait LinkEventsSessionsReceive {",
        "fn receive_session(",
        "pub trait LinkEventsSessionsPost {",
        "fn post_session(",
        "impl LinkEventsSessionsPost for ::sce_rust_runtime::EngineInbox<LinkEventsSessionsPolicy> {",
        "received: &super::link_events_session::LinkEventsSessionReceived,",
        "header: &super::link_events_frame::LinkEventsFrame,",
        "super::link_events_session::LinkEventsSessionReceived::SessionGreeting(value) => (",
        "version: value.version.as_option().copied(),",
        "header: LinkEventsSessionsLinkEventsFrameViewRecord { msg_id: header.msg_id, payload_len: header.payload_len },",
        "seq: value.seq,",
        "msg_id: value.msg_id,",
        "self.process_event_with(event, payload.data());",
        "::sce_rust_runtime::InboxInput::external_typed(event, payload);",
        "fn link_row(",
        "LinkEventsSessionsEventData::SessionItem(row) => (0, row.link.slot, row.link.generation),",
    ] {
        assert!(rust.contains(written), "the Rust machine writes {written}");
    }
    assert!(
        rust.contains("-> (LinkEventsSessionsEvent, Self) {"),
        "no value of the link's rows can fail its record, so the maker answers the event itself"
    );
    assert!(
        !rust.contains("fn row_wire("),
        "a machine whose readers read the typed data alone writes no wire"
    );
}

/// docs/adr/0124, as amended 2026-12-07: the record of a row that holds a text
/// and a byte string is read through its borrowed form, whose text and byte
/// string borrow for `'e`, the turn the drive lends it for. The drive makes it
/// of the slices the codec decoded in the slot, copying neither; a post makes
/// the owned record, which reads itself as the form. The committed document is
/// `tests/forge/conformance/link_events/link_events_notes.scxml`.
#[test]
fn a_row_s_text_and_byte_string_are_lent_borrowed_from_the_slot() {
    let rust = rust_of(notes());
    for written in [
        "pub struct LinkEventsNotesNotedNoteRef<'e> {",
        "pub name: &'e str,",
        "pub tag: &'e [u8],",
        "NotedNote(LinkEventsNotesNotedNoteRef<'e>),",
        "pub fn data(&self) -> LinkEventsNotesNotedNoteRef<'_> {",
        "name: &self.name,",
        "tag: &self.tag,",
        "let event_data = LinkEventsNotesEventData::NotedNote(LinkEventsNotesNotedNoteRef {",
        "name: &value.name[..],",
        "tag: &value.tag[..],",
        "self.process_event_with(LinkEventsNotesEvent::NotedNote, event_data);",
        "name: ::sce_rust_runtime::portable::SceString::from_text(&value.name[..]).ok()?,",
        "::sce_rust_runtime::InboxInput::external_typed(event, payload);",
    ] {
        assert!(rust.contains(written), "the Rust machine writes {written}");
    }
    assert_eq!(
        rust.matches("LinkEventsNotesPayload::received_noted(")
            .count(),
        1,
        "every row of the link is lent in its borrowed form, so only a post makes the owned record"
    );
}

/// The committed document `link_events_notes.scxml`, whose link's row carries
/// a text and a byte string.
fn notes() -> SCXMLModel {
    let path = fixtures().join("link_events_notes.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The definition in `c11` of the function whose head starts with `head`, to
/// the line that closes its body: each line of the body whole, the last one's
/// end of line with it.
fn c11_function<'c>(c11: &'c str, head: &str) -> &'c str {
    let start = c11
        .find(head)
        .unwrap_or_else(|| panic!("the C11 machine writes {head}:\n{c11}"));
    let end = start
        + c11[start..]
            .find("\n}\n")
            .unwrap_or_else(|| panic!("{head} ends"));
    &c11[start..=end]
}

/// The definition in `c11` of the writer of a record's JSON whose head starts
/// with `head`, to where it ends the text. The statements that write the
/// record's pairs stand at no indent, so a line that closes one of them is no
/// end of the function, and [`c11_function`] would stop at the first.
fn c11_wire_writer<'c>(c11: &'c str, head: &str) -> &'c str {
    let start = c11
        .find(head)
        .unwrap_or_else(|| panic!("the C11 machine writes {head}:\n{c11}"));
    let end = start
        + c11[start..]
            .find("sce_forge_wire_end(")
            .unwrap_or_else(|| panic!("{head} ends its text"));
    &c11[start..end]
}

/// docs/adr/0111, D2, as amended 2026-12-08: the C11 machine receives each
/// event its link's pump raises through `_receive_<link>`, which it writes
/// beside the link's header, by the sibling convention. The record is made in
/// the machine's own storage, in two steps that are each a function of the
/// machine's source: the value is held to every bound of the record, and the
/// record is written of the handle of the instance, the value the row carries
/// and the framer's value. It is lent to the call that processes the event.
/// The machine holds the handle to the link's table where it takes the event.
#[test]
fn the_c11_machine_receives_each_row_s_event_through_its_coupling() {
    let c11 = c11_of(sessions());
    for written in [
        "#include \"link_events_session.h\"",
        "bool link_events_sessions_receive_session(link_events_sessions_t *sm, sce_slot_index_t instance,",
        "const link_events_session_received_t *received, const link_events_frame_t *header);",
        "        link_events_sessions_session_greeting_payload_t session_greeting;\n",
        "    } received;\n",
        "SCE_SM_FN static bool link_events_sessions_row_fits_session_greeting(\
         const link_events_session_received_t *received, const link_events_frame_t *header) {\n    \
         const link_events_sessions_session_greeting_payload_t *const _row = NULL;\n",
        "SCE_SM_FN static void link_events_sessions_row_make_session_greeting(\
         link_events_sessions_session_greeting_payload_t *_row, sce_slot_index_t instance,\n",
        "    _row->link.slot = instance.slot;\n    _row->link.generation = instance.generation;\n",
        "    _row->header.msg_id = (*header).msg_id;\n",
        "    _row->peer = received->value.ev_session_greeting->peer;\n",
        "    _row->version.present = received->value.ev_session_greeting->version.present;\n",
        "        _row->version.value = received->value.ev_session_greeting->version.value;\n",
        "    _row->seq = received->value.ev_session_item->seq;\n",
        "    _row->msg_id = received->value.ev_session_frame->msg_id;\n",
        "    case LINK_EVENTS_SESSION_INBOUND_SESSION_GREETING:\n        \
         if (!link_events_sessions_row_fits_session_greeting(received, header)) {\n            \
         return false;\n        }\n        \
         memset(&sm->received.session_greeting, 0, sizeof(sm->received.session_greeting));\n        \
         link_events_sessions_row_make_session_greeting(&sm->received.session_greeting, instance, \
         received, header);\n        \
         return link_events_sessions_lend_session_greeting(sm, &sm->received.session_greeting);\n",
        "SCE_SM_FN static bool link_events_sessions_lend_session_greeting(link_events_sessions_t *sm, \
         const link_events_sessions_session_greeting_payload_t *payload) {",
        "    case LINK_EVENTS_SESSIONS_PAYLOAD_SESSION_ITEM:\n        \
         return sce_link_holds(sm->links.session_entries, 1u,",
        "&& !link_events_sessions_row_held(sm)) {",
    ] {
        assert!(c11.contains(written), "the C11 machine writes {written}:\n{c11}");
    }
    // No value of the link's rows has a bound, so each record holds whatever
    // its row carries.
    let fits = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_sessions_row_fits_session_greeting(",
    );
    assert!(
        fits.ends_with("    (void)header;\n    return true;\n"),
        "a record of numbers is held to no bound:\n{fits}"
    );
    // The frame's own row is the framer's value: it holds no header.
    let frame = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_sessions_row_make_session_frame(",
    );
    assert!(
        !frame.contains("(*header)"),
        "the frame's record holds no header:\n{frame}"
    );
    assert!(
        !c11.contains("link_events_sessions_received_text"),
        "a machine whose records hold no text holds none to a buffer and copies none"
    );
}

/// docs/adr/0111, D2, as amended 2026-12-08: a C11 machine reads a text as a
/// buffer that ends in a NUL, and the codec's text in the slot ends in none, so
/// the coupling copies a row's text into the record's buffer of its bound. A
/// byte string the row carries as a field of its own is lent, as the Rust
/// machine is lent it: the record holds a view, which the coupling aims at the
/// bytes the pump decoded, once their count was held to the bound of the
/// field's type, and nothing of them is copied. A text past its buffer or
/// holding a NUL and a byte string past its bound are refused before anything
/// is written: the function that holds the value to the record's bounds
/// returns for them, and the function that writes the record returns nowhere
/// but at its end. The record is unmade when the call that lent it returns,
/// so the machine holds no view of bytes that are the pump's again. The
/// committed document is
/// `tests/forge/conformance/link_events/link_events_notes.scxml`.
///
/// Red if the record holds the byte string in a buffer of its bound
/// (`sce_static_bytes_4_t tag;`), if the coupling copies a byte of it
/// (`memcpy`), if its count is held to the size of the view's pointer
/// (`sizeof(_row->tag.data)`), or if the record outlives the call.
#[test]
fn a_c11_row_s_text_is_copied_and_its_byte_string_is_lent() {
    let c11 = c11_of(notes());
    for written in [
        "#include \"link_events_noted.h\"",
        "SCE_SM_FN static bool link_events_notes_received_text_fits(size_t cap, const char *text, size_t len) {",
        "        if (text[at] == '\\0') {\n            return false;\n        }",
        "SCE_SM_FN static void link_events_notes_received_text(char *out, const char *text, size_t len) {",
        "            const bool _taken = link_events_notes_lend_noted_note(sm, &sm->received.noted_note);\n\
         \x20           memset(&sm->received.noted_note, 0, sizeof(sm->received.noted_note));\n\
         \x20           return _taken;\n",
    ] {
        assert!(c11.contains(written), "the C11 machine writes {written}:\n{c11}");
    }
    // The record: the text in a buffer that ends in a NUL, the byte string a
    // view of bytes another holds.
    let closes = c11
        .find("} link_events_notes_noted_note_payload_t;")
        .expect("the record of the note is declared");
    let opens = c11[..closes]
        .rfind("typedef struct ")
        .expect("the record is a struct");
    let record = &c11[opens..closes];
    for member in [
        "    sce_static_string_8_t name;\n",
        "    sce_forge_bytes_view_t tag;\n",
    ] {
        assert!(
            record.contains(member),
            "the record holds {member}:\n{record}"
        );
    }
    assert!(
        !record.contains("sce_static_bytes_"),
        "the record holds no buffer of a byte string's bound:\n{record}"
    );
    let fits = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_notes_row_fits_noted_note(",
    );
    for held in [
        "    if (!link_events_notes_received_text_fits(sizeof(_row->name.data), \
         received->value.ev_noted_note->name, (size_t)received->value.ev_noted_note->name_len)) {\n\
         \x20       return false;\n    }\n",
        "    if ((size_t)received->value.ev_noted_note->tag_len > 4u) {\n\
         \x20       return false;\n    }\n",
    ] {
        assert!(fits.contains(held), "the value is held by {held}:\n{fits}");
    }
    assert!(
        !fits.contains("memcpy(")
            && !fits.contains("link_events_notes_received_text(")
            && !fits.contains("_row->tag"),
        "holding a value to its bounds writes nothing, and reads no bound off a view:\n{fits}"
    );
    let make = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_row_make_noted_note(",
    );
    for written in [
        "    link_events_notes_received_text(_row->name.data, received->value.ev_noted_note->name, \
         (size_t)received->value.ev_noted_note->name_len);\n",
        "    _row->tag.data = received->value.ev_noted_note->tag;\n",
        "    _row->tag.len = (size_t)received->value.ev_noted_note->tag_len;\n",
    ] {
        assert!(make.contains(written), "the record is written by {written}:\n{make}");
    }
    assert!(
        !make.contains("memcpy("),
        "no byte of the byte string is copied:\n{make}"
    );
    assert!(
        !make.contains("return"),
        "the writer of a record cannot fail, as the inbox's writer that calls it cannot:\n{make}"
    );
}

/// The committed document `link_events_reader.scxml`, whose link's row carries
/// a byte string its codec's C11 decode lends.
fn reader() -> SCXMLModel {
    let path = fixtures().join("link_events_reader.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte string
/// it reads": the link `link_events_stream` hands its message on as the value
/// that borrows, whose body is a view of the frame already, so the record's
/// view is aimed where that one points, at the frame where the link received
/// it, once its count was held to the bound of the field's type. The framer's
/// value, which is not lent, is made as it was: its payload copied into the
/// record's buffer of it.
///
/// Red if the body is read as an array beside its count
/// (`->body_len`, which the value that borrows has none of, so the machine
/// does not compile), if a byte of it is copied, if its bound is not held, or
/// if the reading that types the rows does not say which events are lent.
#[test]
fn a_c11_row_s_byte_string_is_a_view_of_the_frame_where_its_codec_lends_it() {
    let model = reader();
    let kind = model
        .link_kinds
        .iter()
        .find(|kind| kind.alias == "stream")
        .expect("the document imports the link as `stream`");
    assert_eq!(
        kind.rows,
        ["stream.keepalive", "stream.message"],
        "the events of the link's rows, in the order the rows name them"
    );
    assert_eq!(
        kind.lent_rows,
        ["stream.message"],
        "the message decodes by a codec that lends, and the keepalive carries the framer's value"
    );
    let c11 = c11_of(model);
    assert!(
        c11.contains("#include \"link_events_stream.h\""),
        "the machine includes its link's header:\n{c11}"
    );
    let closes = c11
        .find("} link_events_reader_stream_message_payload_t;")
        .expect("the record of the message is declared");
    let opens = c11[..closes]
        .rfind("typedef struct ")
        .expect("the record is a struct");
    let record = &c11[opens..closes];
    assert!(
        record.contains("    sce_forge_bytes_view_t body;\n"),
        "the record holds the body as a view:\n{record}"
    );
    let fits = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_reader_row_fits_stream_message(",
    );
    assert!(
        fits.contains(
            "    if (received->value.ev_stream_message->body.len > 4096u) {\n\
             \x20       return false;\n    }\n"
        ),
        "the view's count is held to the bound of the field's type:\n{fits}"
    );
    let make = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_reader_row_make_stream_message(",
    );
    for written in [
        "    _row->address = received->value.ev_stream_message->address;\n",
        "    _row->body.data = received->value.ev_stream_message->body.data;\n",
        "    _row->body.len = received->value.ev_stream_message->body.len;\n",
        // The framer's value owns its payload, and the record copies it.
        "    memcpy(_row->header.payload.data, (*header).payload, (size_t)(*header).payload_len);\n",
    ] {
        assert!(make.contains(written), "the record is written by {written}:\n{make}");
    }
    assert!(
        !make.contains("memcpy(_row->body"),
        "no byte of the body is copied:\n{make}"
    );
    assert!(
        !c11.contains("ev_stream_message->body_len"),
        "the value that borrows holds no count beside an array:\n{c11}"
    );
}

/// docs/adr/0086, section 8, item 8, and docs/adr/0111, D2, as amended
/// 2026-12-08: a post is taken after the pump's call returned, when the bytes
/// a view is of are the pump's again. A row whose record holds a byte string
/// lent is kept by a post as its record, with the bytes themselves in the slot
/// of the entry: the post's writer makes the record, copies the bytes its
/// views name into the slot and aims the views nowhere; each holder on the way
/// copies as many bytes as the record counts, since a byte string may hold a
/// NUL; and the machine aims the views of the record it holds at the slot of
/// its current external event where it takes the event, before any reader
/// reads the event's data. No JSON of the row is written and none is read.
///
/// Red if the post writes the record's JSON or unmakes the record (`memset`
/// of the payload, no tag), if the bytes are not copied or a view still names
/// the poster's, if an entry counts the bytes as a text, if a count past the
/// bound of its field is copied, or if the views are aimed after the event's
/// data is bound, or never.
#[test]
fn a_c11_post_keeps_a_lent_byte_string_as_its_bytes_in_the_slot() {
    let c11 = c11_of(notes());
    let writer = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_post_write_noted(",
    );
    let posted = "    case LINK_EVENTS_NOTED_INBOUND_NOTED_NOTE:\n        \
         input->as.event.event = LINK_EVENTS_NOTES_EVENT_NOTED_NOTE;\n        \
         input->as.event.payload.tag = LINK_EVENTS_NOTES_PAYLOAD_NOTED_NOTE;\n        \
         link_events_notes_row_make_noted_note(&input->as.event.payload.as.noted_note, \
         posted->instance, posted->received,\n                posted->header);\n";
    let kept =
        "        link_events_notes_link_row_keep_noted_note(&input->as.event.payload.as.noted_note, \
         input->as.event.data);\n        break;\n";
    for written in [posted, kept] {
        assert!(
            writer.contains(written),
            "the post writes {written}:\n{writer}"
        );
    }
    assert!(
        !writer.contains("_wire_noted_note") && !writer.contains("memset(&input->as.event.payload"),
        "the slot keeps the record, and no JSON of it:\n{writer}"
    );
    let keep = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_link_row_keep_noted_note(\
         link_events_notes_noted_note_payload_t *_row, char *slot) {",
    );
    assert!(
        keep.ends_with(
            "    size_t at = 0u;\n    \
             if (_row->tag.len != 0u) {\n        \
             memcpy(slot + at, _row->tag.data, _row->tag.len);\n        \
             at += _row->tag.len;\n    }\n    \
             _row->tag.data = NULL;\n    \
             slot[at] = '\\0';\n"
        ),
        "the bytes are copied into the slot, and the view names the poster's no longer:\n{keep}"
    );
    assert!(
        c11.contains(
            "SCE_STATIC_ASSERT((size_t)LINK_EVENTS_NOTES_DATA_LEN > (size_t)4u,\n                  \
             \"the slot of _event.data holds the byte strings a posted row lends\");\n\
             SCE_SM_FN static void link_events_notes_link_row_keep_noted_note("
        ),
        "the build holds the slot to the bytes the writer copies into it:\n{c11}"
    );
    // Each holder copies what the record counts.
    let counted = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_notes_link_event_kept(",
    );
    assert!(
        counted.contains(
            "    switch (src->payload.tag) {\n    \
             case LINK_EVENTS_NOTES_PAYLOAD_NOTED_NOTE: {\n        \
             size_t kept = 0u;\n        \
             if (src->payload.as.noted_note == NULL) {\n            return false;\n        }\n        \
             if (src->payload.as.noted_note->tag.len > 4u) {\n            return false;\n        }\n        \
             kept += src->payload.as.noted_note->tag.len;\n        \
             if (kept != 0u && src->data == NULL) {\n            return false;\n        }\n        \
             *len = kept;\n        return true;\n    }\n    \
             default:\n        \
             *len = sce_text_length(src->data != NULL ? src->data : \"\");\n        return true;\n"
        ),
        "an entry counts a kept row's bytes by its record, and any other data as a text:\n{counted}"
    );
    let holder = c11_function(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED bool link_events_notes_event_keep(",
    );
    assert!(
        holder.contains(
            "    size_t len = 0u;\n    \
             if (!link_events_notes_link_event_kept(src, &len)) {\n        return false;\n    }\n    \
             if (len >= sizeof(dst->data)) {\n        return false;\n    }\n"
        ) && holder.ends_with(
            "    memcpy(dst->data, data, len);\n    dst->data[len] = '\\0';\n    return true;\n"
        ),
        "the entry copies the bytes counted, and ends them with a NUL:\n{holder}"
    );
    assert!(
        !holder.contains("sce_text_length("),
        "the entry reads no byte string as a text:\n{holder}"
    );
    // The take aims the views, before the event's data is bound.
    let aim = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_link_aim_kept(link_events_notes_t *sm) {",
    );
    assert!(
        aim.ends_with(
            "    const uint8_t *at = (const uint8_t *)sm->current_external.data;\n    \
             switch (sm->pending_payload.tag) {\n    \
             case LINK_EVENTS_NOTES_PAYLOAD_NOTED_NOTE:\n        \
             sm->pending_payload.as.noted_note.tag.data = at;\n        break;\n    \
             default:\n        break;\n    }\n"
        ),
        "the view is aimed at the slot of the machine's current external event:\n{aim}"
    );
    // The machine takes an external event in the hook the engine's main event
    // loop calls for one.
    let take = c11_function(
        &c11,
        "SCE_SM_FN static sce_loop_take_t engine_take_external(void *machine, uint32_t *event) {",
    );
    let aimed = take
        .find("    link_events_notes_link_aim_kept(sm);\n")
        .expect("the take aims the views");
    let taken = take[..aimed]
        .rfind("event_queue_pop(sm, &sm->external_queue, &sm->current_external)")
        .expect("the views are aimed where an external event is taken");
    let between = &take[taken..aimed];
    assert!(
        between.contains("    link_events_notes_payload_keep(&sm->pending_payload, &evt.payload);\n")
            && !between.contains("_event_data_of(")
            && !between.contains("_lift_payload("),
        "the views are aimed once the machine holds the record, before a reader is bound:\n{between}"
    );
    assert_eq!(
        c11.matches("link_events_notes_link_aim_kept(sm);").count(),
        c11.matches("event_queue_pop(sm, &sm->external_queue, &sm->current_external)")
            .count(),
        "once where an external event is taken, and nowhere else: no event of the internal \
         queue holds a row:\n{c11}"
    );
    // The record's JSON, which the trace port writes where it reads it.
    let wire = c11_wire_writer(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED bool link_events_notes_wire_noted_note(",
    );
    assert!(
        wire.contains("if (((*payload).tag).len > 4u) {\n")
            && wire.contains("sce_forge_wire_bytes(((*payload).tag))"),
        "the writer holds the view to the bound of its field and writes it as it is:\n{wire}"
    );
    assert!(
        !wire.contains("sizeof(((*payload).tag).data)"),
        "the size of a view's pointer is no bound:\n{wire}"
    );
}

/// The committed document `link_events_holder.scxml`, whose link receives into
/// its receive pool and whose message is decoded by a codec that lends.
fn holder() -> SCXMLModel {
    let path = fixtures().join("link_events_holder.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// docs/adr/0111, D4, amendments of 2026-12-08: a row whose byte string is a
/// view of its frame, on a link pumped over its receive pool, is posted with
/// no byte copied. The post is handed the index of the frame's slot, holds the
/// value's byte string to that slot in the pool the host registered, takes a
/// hold of the slot before it offers the input, and releases it where the
/// inbox has no room. The entry keeps the record, whose view stays aimed at
/// the slot, with the slot's index and its hold. A row that views nothing of
/// the slot, the keepalive, is posted as on a link with no pool, and so is
/// every row of a link that receives into none.
///
/// Red if the reading that types the rows does not say the pool, if the post
/// takes no index or the machine no pool, if the bytes are copied into the
/// entry's slot, if a view is not held to the slot, if the hold is taken after
/// the offer or kept by a post the inbox refused, or if a link with no pool is
/// written any of it.
#[test]
fn a_c11_post_of_a_row_that_views_its_frame_holds_the_slot_of_the_receive_pool() {
    let model = holder();
    let kind = model
        .link_kinds
        .iter()
        .find(|kind| kind.alias == "gathered")
        .expect("the document imports the link as `gathered`");
    assert_eq!(
        kind.frames_pool.as_deref(),
        Some("link_events_rx_pool"),
        "the link is pumped over the pool its rx-pool names"
    );
    assert_eq!(
        kind.lent_rows,
        ["gathered.message"],
        "the message decodes by a codec that lends, and the keepalive carries the framer's value"
    );
    let c11 = c11_of(model);
    for written in [
        "#include \"link_events_gathered.h\"\n",
        "#include \"link_events_rx_pool_over.h\"\n",
        // The entry says whether it holds, beside the index.
        "    bool framed;\n    sce_slot_index_t frame;\n",
        // The pool the host registered, in the part a restart keeps.
        "    struct {\n        link_events_rx_pool_over_t *gathered;\n    } link_frames;\n",
        "sce_link_post_t link_events_holder_post_gathered(link_events_holder_t *sm, \
         sce_slot_index_t instance,\n        sce_slot_index_t frame, \
         const link_events_gathered_received_t *received, const stream_header_frame_t *header);\n",
        "void link_events_holder_register_link_frames_gathered(link_events_holder_t *sm,\n        \
         link_events_rx_pool_over_t *frames);\n",
    ] {
        assert!(
            c11.contains(written),
            "the machine writes {written}:\n{c11}"
        );
    }
    let register = c11_function(
        &c11,
        "SCE_SM_FN void link_events_holder_register_link_frames_gathered(",
    );
    assert!(
        register.ends_with("    sm->link_frames.gathered = frames;\n"),
        "the registration keeps the pool:\n{register}"
    );

    // The value's byte string is held to the slot the index names.
    let framed = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_holder_link_row_framed_gathered_message(",
    );
    assert!(
        framed.contains(
            "    link_events_rx_pool_span_t slot;\n    \
             if (sm->link_frames.gathered == NULL) {\n        return false;\n    }\n    \
             slot = link_events_rx_pool_over_lent(sm->link_frames.gathered, frame);\n    \
             if (slot.ptr == NULL) {\n        return false;\n    }\n    \
             if (!link_events_holder_link_lies_in(slot.ptr, slot.len, \
             received->value.ev_gathered_message->body.data, \
             received->value.ev_gathered_message->body.len)) {\n        return false;\n    }\n    \
             return true;"
        ),
        "no pool, an index that names no lent slot and a body that lies elsewhere each answer \
         false:\n{framed}"
    );
    let lies = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_holder_link_lies_in(",
    );
    assert!(
        lies.contains("    if (len == 0u) {\n        return true;\n    }\n")
            && lies.ends_with(
                "    return at >= first && (size_t)(at - first) <= room && \
                 len <= room - (size_t)(at - first);\n"
            ),
        "a view lies in the slot where its first byte and its last do:\n{lies}"
    );
    assert!(
        !c11.contains("link_events_holder_link_row_framed_gathered_keepalive("),
        "the keepalive views nothing of the slot:\n{c11}"
    );

    // The writer copies no byte, and the entry keeps the index.
    let writer = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_post_write_gathered(",
    );
    assert!(
        writer.contains(
            "        input->as.event.payload.tag = LINK_EVENTS_HOLDER_PAYLOAD_GATHERED_MESSAGE;\n        \
             link_events_holder_row_make_gathered_message(\
             &input->as.event.payload.as.gathered_message, posted->instance, posted->received,\n                \
             posted->header);\n"
        ) && writer.contains(
            "        input->as.event.framed = true;\n        \
             input->as.event.frame = posted->frame;\n        break;\n"
        ),
        "the entry keeps the record and the index of the frame's slot:\n{writer}"
    );
    assert_eq!(
        writer.matches("input->as.event.framed = true;").count(),
        1,
        "the message alone holds a slot:\n{writer}"
    );
    // The keepalive's row is not framed, so the slot keeps its bytes and
    // `_link_aim_kept` aims its view there; the message has neither.
    let aim = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_link_aim_kept(",
    );
    assert!(
        !c11.contains("link_events_holder_link_row_keep_gathered_message(")
            && aim.contains("case LINK_EVENTS_HOLDER_PAYLOAD_GATHERED_KEEPALIVE:")
            && !aim.contains("GATHERED_MESSAGE")
            && !writer.contains("_wire_gathered_message"),
        "no byte of the body is copied into the entry's slot, and none is aimed at there:\n{c11}"
    );
    let line = slot_input(&c11, "gathered.message");
    assert!(
        line.contains("), which a row of a link raises: ")
            && line.ends_with(" bytes of text, which no entry holds"),
        "the slot of _event.data holds nothing of the message: {line}"
    );

    // The post holds before it offers, and releases where the inbox refuses.
    let post = c11_function(
        &c11,
        "SCE_SM_FN sce_link_post_t link_events_holder_post_gathered(",
    );
    let held_to_the_slot = "    case LINK_EVENTS_GATHERED_INBOUND_GATHERED_MESSAGE:\n        \
         if (!link_events_holder_row_fits_gathered_message(received, header)) {\n            \
         return SCE_LINK_POST_UNFIT;\n        }\n";
    let viewed = "        if (!link_events_holder_link_row_framed_gathered_message(sm, frame, received)) {\n            \
         return SCE_LINK_POST_UNFIT;\n        }\n        framed = true;\n        break;\n";
    let hold = "    if (framed && !link_events_rx_pool_over_hold(sm->link_frames.gathered, frame)) {\n        \
         return SCE_LINK_POST_UNFIT;\n    }\n    \
         if (sce_inbox_post_with(&sm->inbox, (unsigned char *)sm->inbox_slots, \
         sizeof(sm->inbox_slots[0]),\n            \
         link_events_holder_post_write_gathered, &posted)) {\n        \
         return SCE_LINK_POST_TAKEN;\n    }\n    \
         if (framed) {\n        \
         (void)link_events_rx_pool_over_release(sm->link_frames.gathered, frame);\n    }\n    \
         return SCE_LINK_POST_FULL;\n";
    for written in [held_to_the_slot, viewed, "    posted.frame = frame;\n"] {
        assert!(post.contains(written), "the post writes {written}:\n{post}");
    }
    assert!(
        post.ends_with(hold),
        "the hold is taken before the input is offered, and released where the inbox has no \
         room:\n{post}"
    );
    assert_eq!(
        post.matches("framed = true;").count(),
        1,
        "the keepalive's post takes no hold:\n{post}"
    );

    // A link that receives into no pool is posted as it was.
    let plain = c11_of(reader());
    for unwritten in [
        "framed",
        "link_frames",
        "_link_lies_in(",
        "_frame_end(",
        "sce_slot_index_t frame",
    ] {
        assert!(
            !plain.contains(unwritten),
            "a machine whose link has no receive pool writes no {unwritten}:\n{plain}"
        );
    }
    assert!(
        plain.contains(
            "sce_link_post_t link_events_reader_post_stream(link_events_reader_t *sm, \
             sce_slot_index_t instance,\n        \
             const link_events_stream_received_t *received, const stream_header_frame_t *header);\n"
        ) && plain.contains("link_events_reader_link_row_keep_stream_message("),
        "and keeps the bytes of a lent body in the entry's slot:\n{plain}"
    );
}

/// The committed document `link_events_keeper.scxml`, whose link receives into
/// a receive pool that is shared and whose note is a text and a byte string of
/// the row's own record.
fn keeper() -> SCXMLModel {
    let path = fixtures().join("link_events_keeper.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The documents a copy of `link_events_keeper.scxml` is read beside, and
/// the document itself: what [`keeper_with`] edits.
const KEEPER: &str = "link_events_keeper.scxml";
const KEEPER_IMPORTS: [&str; 3] = [
    "link_events_gathered_notes.scxml",
    "link_events_note.scxml",
    "link_events_rx_pool.scxml",
];

/// The committed document `link_events_keeper.scxml` beside copies of what it
/// imports, each of `edits` applied to the copy it names: the document, the
/// text it replaces and the text written in its place. An edit that names no
/// document of the set, or that changes nothing, is a stale test.
fn keeper_with(edits: &[(&str, &str, &str)]) -> SCXMLModel {
    for (document, _, _) in edits {
        assert!(
            *document == KEEPER || KEEPER_IMPORTS.contains(document),
            "{document} is a document of the keeper's set"
        );
    }
    let copy = |name: &str| {
        let committed = std::fs::read_to_string(fixtures().join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        edits
            .iter()
            .filter(|(document, _, _)| *document == name)
            .fold(committed, |text, (_, from, to)| {
                let edited = text.replace(*from, to);
                assert_ne!(edited, text, "the copy of {name} is edited: {from}");
                edited
            })
    };
    let imported = KEEPER_IMPORTS.map(|name| (name, copy(name)));
    let beside: Vec<(&str, &str)> = imported
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    read_beside_as(KEEPER, &copy(KEEPER), &beside)
        .unwrap_or_else(|refused| panic!("the copy is read: {refused:?}"))
}

/// What a Rust machine writes only where an event of it holds the slot of its
/// frame (docs/adr/0111, D4, amendment of 2026-12-09).
const FRAME_HELD: [&str; 6] = [
    "FramePool",
    "FrameHold",
    "FrameBytes",
    "FrameText",
    "FramePostRefusal",
    "sce_framed_",
];

/// docs/adr/0111, D4, amendment of 2026-12-09: the Rust machine's post of a
/// row whose record views its frame, on a link pumped over a receive pool that
/// is `shared`, copies no byte of the frame. The record holds the note's name
/// as a `FrameText` and its tag as a `FrameBytes`, views that hold the slot;
/// the post is handed the pool and the index of the slot, takes the hold its
/// views are made of in the arm of the row that holds, and answers
/// `FramePostRefusal`. Every row of the committed link views its frame, so
/// the machine writes no maker of a record that owns. Under the drive the
/// record is lent as it was, borrowed from the slot.
///
/// Red if the reading that types the rows does not say the pool is shared, if
/// the record keeps an array of a member's bound, if a maker copies the name
/// or the tag, if the post is handed no pool or answers the inbox's refusal
/// alone, or if the drive makes a view.
#[test]
fn a_rust_post_of_a_row_that_views_its_frame_holds_the_slot_of_a_shared_receive_pool() {
    let model = keeper();
    let kind = model
        .link_kinds
        .iter()
        .find(|kind| kind.alias == "kept")
        .expect("the document imports the link as `kept`");
    assert_eq!(
        (kind.frames_pool.as_deref(), kind.frames_shared),
        (Some("link_events_rx_pool"), true),
        "the link is pumped over the pool, which says it is shared"
    );
    let rust = rust_of(model);
    for written in [
        // The record holds the name and the tag as views, and reads itself as
        // the borrowed form every reader reads.
        "pub name: ::sce_rust_runtime::portable::FrameText,",
        "pub tag: ::sce_rust_runtime::portable::FrameBytes,",
        "pub name: &'e str,",
        "pub tag: &'e [u8],",
        "name: &self.name,",
        "tag: &self.tag,",
        // The maker of the record a post queues.
        "fn sce_framed_kept<P>(",
        "frames: &'static P,",
        "P: ::sce_rust_runtime::portable::FramePool + 'static,",
        "super::link_events_gathered_notes::LinkEventsGatheredNotesReceived::KeptNote(value) => {",
        "let frame = ::sce_rust_runtime::portable::FrameHold::take(frames, frame)?;",
        "name: frame.text_of(&value.name[..])?,",
        "tag: frame.bytes_of(&value.tag[..])?,",
        // The post.
        "fn post_kept<St>(",
        "frames: &'static super::link_events_rx_pool::LinkEventsRxPool<St>,",
        "frame: ::sce_rust_runtime::portable::SlotIndex,",
        ") -> ::core::result::Result<(), ::sce_rust_runtime::FramePostRefusal>",
        "St: super::link_events_rx_pool::SlotStore + ::core::marker::Send + 'static,",
        "LinkEventsKeeperPayload::sce_framed_kept(frames, frame, link, received, header)",
        "return ::core::result::Result::Err(::sce_rust_runtime::FramePostRefusal::Unfit);",
        "::sce_rust_runtime::FramePostRefusal::Inbox(refused.map(|_| ()))",
        // Under the drive, the borrowed form made of the slot.
        "name: &value.name[..],",
        "tag: &value.tag[..],",
        "self.process_event_with(LinkEventsKeeperEvent::KeptNote, event_data);",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    assert_eq!(
        rust.matches("Self::KeptNote(LinkEventsKeeperKeptNotePayload {")
            .count(),
        1,
        "the record of the note is made once, of views: no maker copies it"
    );
    assert!(
        !rust.contains("fn received_kept("),
        "every row of the link views its frame, so no record that owns is made:\n{rust}"
    );
    assert_eq!(
        rust.matches("FrameHold::take(").count(),
        1,
        "one hold is taken, where the views are made of it"
    );
    assert_eq!(
        rust.matches("fn post_kept").count(),
        2,
        "the trait's and the inbox's, each handed the pool: no post of the link copies a frame"
    );
}

/// docs/adr/0111, D4, amendment of 2026-12-09, "Which link holds": a row of
/// the same link whose record views nothing of the slot is posted as the
/// record it owns, by the maker a link with no pool has, and takes no hold; a
/// link whose pool is an `owner`'s, and a link that receives into no pool,
/// are posted as they were, every text and byte string copied under its bound.
///
/// Red if the hold is taken for a row that views nothing, if the maker of the
/// records that own makes the note too, if the post of a row that owns is not
/// reached from the post of the link, or if a link whose pool is an
/// `owner`'s, or that has none, is written any of what holds a slot.
#[test]
fn a_rust_post_holds_no_slot_for_a_row_that_views_nothing_or_a_pool_that_is_not_shared() {
    // The link's note behind a message id, and a second row that carries the
    // framer's own value, which the machine counts.
    let mixed = rust_of(keeper_with(&[
        (
            "link_events_gathered_notes.scxml",
            "    <sce:inbound event=\"kept.note\" decode=\"link_events_note\"/>\n",
            "    <sce:inbound event=\"kept.note\" when=\"decoded.msg_id === 0x02\"\n                 \
             decode=\"link_events_note\"/>\n    <sce:inbound event=\"kept.frame\"/>\n",
        ),
        (
            KEEPER,
            "    <transition event=\"stop\" target=\"stopped\"/>\n",
            "    <transition event=\"kept.frame\">\n      \
             <assign location=\"others\" expr=\"others + 1\"/>\n    </transition>\n    \
             <transition event=\"stop\" target=\"stopped\"/>\n",
        ),
    ]));
    for written in [
        "fn received_kept(",
        "super::link_events_gathered_notes::LinkEventsGatheredNotesReceived::KeptFrame(value) => (",
        "_ => return ::core::option::Option::None,",
        "fn sce_framed_kept<P>(",
        "super::link_events_gathered_notes::LinkEventsGatheredNotesReceived::KeptNote(value) => {",
        "_ => Self::received_kept(link, received, header),",
        "fn post_kept<St>(",
    ] {
        assert!(
            mixed.contains(written),
            "the Rust machine writes {written}:\n{mixed}"
        );
    }
    assert!(
        !mixed.contains(
            "super::link_events_gathered_notes::LinkEventsGatheredNotesReceived::KeptNote(value) => ("
        ),
        "the maker of the records that own makes no note:\n{mixed}"
    );
    assert_eq!(
        mixed.matches("FrameHold::take(").count(),
        1,
        "the arm of the row that views nothing takes no hold"
    );

    // A pool only the holder of the drive moves: no value that names it is
    // `Send`, so the post copies, as on a link with no pool.
    let owner = keeper_with(&[(
        "link_events_rx_pool.scxml",
        "  <sce:sharing>shared</sce:sharing>\n",
        "",
    )]);
    let kind = owner
        .link_kinds
        .iter()
        .find(|kind| kind.alias == "kept")
        .expect("the copy imports the link as `kept`");
    assert_eq!(
        (kind.frames_pool.as_deref(), kind.frames_shared),
        (Some("link_events_rx_pool"), false),
        "the link is pumped over the pool, which is its owner's"
    );
    for (what, plain, record) in [
        ("an owner's pool", rust_of(owner), "LinkEventsKeeperPayload"),
        (
            "no receive pool",
            rust_of(notes()),
            "LinkEventsNotesPayload",
        ),
    ] {
        for unwritten in FRAME_HELD {
            assert!(
                !plain.contains(unwritten),
                "a machine whose link has {what} writes no {unwritten}:\n{plain}"
            );
        }
        assert!(
            plain.contains(
                "name: ::sce_rust_runtime::portable::SceString::from_text(&value.name[..]).ok()?,"
            ),
            "its post copies the name under the record's bound ({what}):\n{plain}"
        );
        assert!(
            plain
                .contains(") -> ::core::result::Result<(), ::sce_rust_runtime::InboxRefusal<()>>;"),
            "and answers the inbox's refusal, as it did ({what}):\n{plain}"
        );
        assert!(
            plain.contains(&format!("{record}::received_")),
            "by the maker of the record that owns ({what}):\n{plain}"
        );
    }
}

/// docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it has":
/// where a link leaves a Rust machine's post no slot to view, a link that
/// receives into no pool and one whose pool is an `owner`'s, the record the
/// post copies a row's value into holds each text and byte string on the
/// heap, at the bound the codec states. The record is then a few words
/// whatever that bound, and so is the machine's payload of every event, which
/// the drive's maker of a row with no byte string, an inbox entry and every
/// step of the engine hold. The post over a shared pool keeps its views and
/// copies nothing. Every reader reads the record through its borrowed form.
///
/// Red if a copied record holds a member in the storage the machine keeps in
/// place (`SceStorage`): every event of the machine would be the size of its
/// largest row, on every stack that holds one. Red, too, if a record that
/// views its frame is given a copy. The variable the machine keeps the tag in
/// is the machine's own and held in place, so the record is read alone.
#[test]
fn a_rust_post_that_copies_a_row_holds_its_text_and_byte_string_on_the_heap() {
    const COPIED: [&str; 2] = [
        "pub name: ::sce_rust_runtime::portable::SceString<8, ::sce_rust_runtime::portable::Heap>,",
        "pub tag: ::sce_rust_runtime::portable::SceBytes<4, ::sce_rust_runtime::portable::Heap>,",
    ];
    const IN_PLACE: [&str; 2] = [
        "pub name: ::sce_rust_runtime::portable::SceString<8, SceStorage>,",
        "pub tag: ::sce_rust_runtime::portable::SceBytes<4, SceStorage>,",
    ];
    let owner = keeper_with(&[(
        "link_events_rx_pool.scxml",
        "  <sce:sharing>shared</sce:sharing>\n",
        "",
    )]);
    for (what, rust, record) in [
        (
            "no receive pool",
            rust_of(notes()),
            "LinkEventsNotesNotedNotePayload",
        ),
        (
            "an owner's pool",
            rust_of(owner),
            "LinkEventsKeeperKeptNotePayload",
        ),
    ] {
        let held = rust_struct(&rust, record);
        for written in COPIED {
            assert!(
                held.contains(written),
                "a post over {what} copies onto the heap: {written}\n{rust}"
            );
        }
        for unwritten in IN_PLACE {
            assert!(
                !held.contains(unwritten),
                "a post over {what} holds no array of the bound: {unwritten}\n{rust}"
            );
        }
        for read in ["name: &self.name,", "tag: &self.tag,"] {
            assert!(
                rust.contains(read),
                "the copy is read as the borrowed form ({what}): {read}\n{rust}"
            );
        }
    }

    let shared = rust_of(keeper());
    assert!(
        shared.contains("pub tag: ::sce_rust_runtime::portable::FrameBytes,"),
        "a post over a shared pool views its frame:\n{shared}"
    );
    assert!(
        !shared.contains("::sce_rust_runtime::portable::Heap>,"),
        "and copies nothing onto the heap:\n{shared}"
    );
}

/// docs/adr/0111, amendment of 2026-12-09, "A copy holds the bytes it has":
/// a Rust machine whose own readers read the text of every event (a script
/// engine) holds the record of a link's row as a machine that copies does,
/// each text and byte string on the heap, and its door lifts the row out of
/// the text onto the heap too: the lift makes no value of the member's bound
/// on the stack, and the machine's payload of every event is a few words.
///
/// Red if the record holds a member in the storage the machine keeps in place
/// (`SceStorage`), or if the lift reads one into it: either is an array of
/// the row's bound in every frame that makes or holds the event. The machine's
/// own variable of the tag is held in place, so the record is read alone.
#[test]
fn a_rust_machine_that_reads_text_lifts_a_row_s_text_and_byte_string_onto_the_heap() {
    const HELD: [&str; 2] = [
        "pub name: ::sce_rust_runtime::portable::SceString<8, ::sce_rust_runtime::portable::Heap>,",
        "pub tag: ::sce_rust_runtime::portable::SceBytes<4, ::sce_rust_runtime::portable::Heap>,",
    ];
    const LIFTED: [&str; 2] = [
        "name: fields.field(\"name\").and_then(|v| v.text::<8, ::sce_rust_runtime::portable::Heap>())?,",
        "tag: fields.field(\"tag\").and_then(|v| v.bytes::<4, ::sce_rust_runtime::portable::Heap>())?,",
    ];
    const IN_PLACE: [&str; 2] = [
        "pub name: ::sce_rust_runtime::portable::SceString<8, SceStorage>,",
        "pub tag: ::sce_rust_runtime::portable::SceBytes<4, SceStorage>,",
    ];
    const LIFTED_IN_PLACE: [&str; 2] = [
        "name: fields.field(\"name\").and_then(|v| v.text::<8, SceStorage>())?,",
        "tag: fields.field(\"tag\").and_then(|v| v.bytes::<4, SceStorage>())?,",
    ];
    let mut m = notes();
    m.needs_script_engine = true;
    let rust = rust_of(m);
    let record = rust_struct(&rust, "LinkEventsNotesNotedNotePayload");
    for written in HELD {
        assert!(
            record.contains(written),
            "the row is held on the heap: {written}\n{rust}"
        );
    }
    for written in LIFTED {
        assert!(
            rust.contains(written),
            "the row is lifted onto the heap: {written}\n{rust}"
        );
    }
    for unwritten in IN_PLACE {
        assert!(
            !record.contains(unwritten),
            "no array of the bound is held: {unwritten}\n{rust}"
        );
    }
    for unwritten in LIFTED_IN_PLACE {
        assert!(
            !rust.contains(unwritten),
            "no array of the bound is lifted: {unwritten}\n{rust}"
        );
    }
}

/// docs/adr/0111, amendment of 2026-12-08, "where a C11 entry holds its
/// frame's slot, and where it lets go": the post takes the one hold of an
/// event, which moves with the entry and is released once where the entry
/// ends. A queue keeps no event that does not say of a slot what its record
/// does, releases what it has no room for and what it drops, and hands its
/// hold on with the entry it pops. A view of a holder carries no hold but the
/// view of an input the inbox held. The machine releases the slot of its
/// current external event when the macrostep is complete, before it drains
/// the inbox, with the record its readers read unbound first; and `_destroy`
/// releases what the queue, the current event and the inbox still hold.
///
/// Red if a place an entry ends keeps the hold (a slot never returns to the
/// pool), if a copy of an entry takes the hold with it (a slot is released
/// twice), if the record stays bound to a slot the pool took back, or if the
/// release follows the drain that takes the next event.
#[test]
fn a_c11_entry_that_holds_its_frame_s_slot_releases_it_once_where_it_ends() {
    let c11 = c11_of(holder());
    let whole = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_holder_event_frame_whole(",
    );
    assert!(
        whole.ends_with(
            "    switch (src->payload.tag) {\n    \
             case LINK_EVENTS_HOLDER_PAYLOAD_GATHERED_MESSAGE:\n        \
             return src->framed;\n    \
             default:\n        return !src->framed;\n    }\n"
        ),
        "an event of the message holds, and no other does:\n{whole}"
    );
    let release = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_frame_release(",
    );
    assert!(
        release.contains(
            "    case LINK_EVENTS_HOLDER_PAYLOAD_GATHERED_MESSAGE:\n        \
             if (sm->link_frames.gathered != NULL) {\n            \
             (void)link_events_rx_pool_over_release(sm->link_frames.gathered, frame);\n        }\n        \
             break;\n"
        ),
        "the hold is released in the pool of the event's link:\n{release}"
    );
    let held = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_held_frame_end(",
    );
    assert!(
        held.ends_with(
            "    if (held->framed) {\n        held->framed = false;\n        \
             link_events_holder_frame_release(sm, held->payload.tag, held->frame);
    }
"
        ),
        "a holder that let go holds none:\n{held}"
    );

    // The queues.
    let keep = c11_function(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED bool link_events_holder_event_keep(",
    );
    let refused = keep
        .find(
            "    if (!link_events_holder_event_frame_whole(src)) {\n        return false;\n    }\n",
        )
        .expect("an entry is kept of an event that says what its record does");
    assert!(
        refused
            < keep
                .find("link_events_holder_event_keep_members(dst, src);")
                .expect("the entry keeps the members"),
        "the event is refused before the entry is written:\n{keep}"
    );
    let members = c11_function(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED void link_events_holder_event_keep_members(",
    );
    assert!(
        members.contains("    dst->framed = src->framed;\n    dst->frame = src->frame;\n"),
        "the hold moves with the event:\n{members}"
    );
    let push = c11_function(&c11, "SCE_SM_FN static void event_queue_push(");
    assert_eq!(
        push.matches("        link_events_holder_event_frame_end(sm, evt);\n")
            .count(),
        2,
        "an event the queue has no room for, and one it refuses, each end there:\n{push}"
    );
    let drop = c11_function(&c11, "SCE_SM_FN static void event_queue_drop(");
    assert!(
        drop.contains("    link_events_holder_held_frame_end(sm, &q->buf[q->head]);\n"),
        "an entry dropped releases what it holds:\n{drop}"
    );
    let pop = c11_function(&c11, "SCE_SM_FN static bool event_queue_pop(");
    assert!(
        pop.contains(
            "    link_events_holder_held_frame_end(sm, out);\n    \
             *out = q->buf[q->head];\n    \
             q->buf[q->head].framed = false;\n"
        ),
        "the hold moves to the holder the entry is popped into:\n{pop}"
    );

    // A view carries no hold but the one of an input the inbox held.
    let view = c11_function(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED link_events_holder_event_with_meta_t \
         link_events_holder_event_view(",
    );
    assert!(
        view.contains("    view.framed = false;\n    view.frame = src->frame;\n"),
        "a view of a holder takes no hold with it:\n{view}"
    );
    let apply = c11_function(&c11, "SCE_SM_FN static void apply_inbox_input(");
    assert!(
        apply.contains(
            "        view.framed = input->as.event.framed;\n        \
             link_events_holder_raise_external(sm, &view);\n"
        ),
        "the input's hold is handed on to the queue:\n{apply}"
    );
    assert_eq!(
        c11.matches("view.framed = input->as.event.framed;").count(),
        1,
        "and no other view hands one on:\n{c11}"
    );

    // The end of the macrostep, before the drain that takes the next event.
    let ended = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_current_frame_end(",
    );
    assert!(
        ended.ends_with(
            "    if (!sm->current_external.framed) {\n        return;\n    }\n    \
             if (sm->pending_payload.tag == sm->current_external.payload.tag) {\n        \
             sm->pending_payload.tag = LINK_EVENTS_HOLDER_PAYLOAD_NONE;\n        \
             sm->event_data = link_events_holder_event_data_of(&sm->pending_payload);\n    }\n    \
             link_events_holder_held_frame_end(sm, &sm->current_external);\n"
        ),
        "the record is unbound, and then the slot released:\n{ended}"
    );
    // The engine's main event loop ends the macrostep before it does what it does
    // between two macrosteps (`c11_unit_engine_loop` holds that order), so the
    // machine's part is the hook that ends the hold, named by the loop of each
    // walk, and the drain of the inbox in the other hook.
    let completed = c11_function(
        &c11,
        "SCE_SM_FN static void engine_macrostep_complete(void *machine) {",
    );
    assert!(
        completed.contains("    link_events_holder_current_frame_end(sm);\n"),
        "the end of the macrostep releases the slot of the event it took:\n{completed}"
    );
    let between = c11_function(
        &c11,
        "SCE_SM_FN static void engine_between_macrosteps(void *machine) {",
    );
    assert!(
        between.contains("    drain_inbox(sm);\n") && !between.contains("current_frame_end"),
        "the inbox is drained between two macrosteps, and no hold ends there:\n{between}"
    );
    let loops = c11
        .match_indices("static const sce_loop_ops_t k_")
        .map(|(at, _)| at)
        .collect::<Vec<_>>();
    assert!(
        !loops.is_empty(),
        "the machine runs a main event loop:\n{c11}"
    );
    for at in &loops {
        let table = &c11[*at..];
        let table = &table[..table.find("\n};\n").expect("the table ends")];
        assert!(
            table.contains("    .macrostep_complete = engine_macrostep_complete,\n"),
            "the loop ends each macrostep through the hook:\n{table}"
        );
    }

    // The machine's destruction.
    let all = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_holder_held_frames_end(",
    );
    assert!(
        all.contains(
            "    while (sm->external_queue.count != 0u) {\n        \
             event_queue_drop(sm, &sm->external_queue);\n    }\n    \
             link_events_holder_current_frame_end(sm);\n"
        ) && all.contains(
            "        if (sm->inbox_taken.kind == LINK_EVENTS_HOLDER_INBOX_EXTERNAL_EVENT) {\n            \
             link_events_holder_held_frame_end(sm, &sm->inbox_taken.as.event);\n        }\n"
        ),
        "the queue, the current event and each input of the inbox:\n{all}"
    );
    let destroy = c11_function(&c11, "SCE_SM_FN void link_events_holder_destroy(");
    assert!(
        destroy.contains("    link_events_holder_held_frames_end(sm);\n"),
        "the machine's destruction releases what it still holds:\n{destroy}"
    );
    assert_eq!(
        c11.matches("link_events_holder_current_frame_end(sm);")
            .count(),
        2,
        "the end of the macrostep and the destruction, and nothing else, end the current \
         event's hold:\n{c11}"
    );
}

/// docs/adr/0086, section 8, item 8: the coupling of a link is the one
/// producer of the events it raises whose delivery is read, and it hands the
/// machine the record. So the door of a machine whose own readers read typed
/// data lifts no record of such an event out of text; one whose own readers
/// read the text of every event is posted a row as that text, and lifts it.
/// Any other event is lifted as it was.
///
/// Red if the door lifts a row's, a refusal's or a signal's record in a machine
/// that reads typed data, or lifts none of an event no link raises, or if a
/// machine that reads the text is left with no lift of a row.
#[test]
fn a_door_lifts_no_record_of_an_event_a_link_raises() {
    use sce_build::forge::link_coupling::door_lifts;
    let read = |name: &str| {
        let path = fixtures().join(name);
        SCXMLParser::new()
            .parse_file(path.to_str().expect("a utf-8 path"))
            .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
    };
    let mut raised = 0;
    for (name, refuses, signals) in [
        ("link_events_sessions.scxml", false, false),
        ("link_events_notes.scxml", false, false),
        ("link_events_auditor.scxml", true, false),
        ("link_events_signalled.scxml", true, true),
    ] {
        let m = read(name);
        assert_eq!(
            m.link_kinds.iter().any(|kind| kind.refused.is_some()),
            refuses,
            "{name}: a link that names the event its refusals are posted as"
        );
        assert_eq!(
            m.link_kinds
                .iter()
                .any(|kind| kind.backpressure_event.is_some()),
            signals,
            "{name}: a link that signals its backpressure by an event"
        );
        let events: Vec<String> = m
            .link_kinds
            .iter()
            .flat_map(|kind| kind.raised_events())
            .map(str::to_string)
            .collect();
        assert!(!events.is_empty(), "{name}: its links raise events");
        for event in &events {
            assert!(
                !door_lifts(&m, event, false),
                "{name}: {event} is its link's to raise, and no text under its name is read"
            );
            assert!(
                door_lifts(&m, event, true),
                "{name}: a machine that reads the text is posted {event} as text, and lifts it"
            );
            raised += 1;
        }
        assert!(
            door_lifts(&m, "stop", false) && door_lifts(&m, "no.such.event", false),
            "{name}: an event no link raises is lifted as it was"
        );
    }
    assert!(
        raised >= 6,
        "the rows, a refusal and a signal were asked: {raised}"
    );
}

/// docs/adr/0086, section 8, item 8: a delivery that is named as a row's event
/// and carries no record came from elsewhere than the link's coupling: a host
/// or a peer handed the machine text under the name, a save an earlier build
/// wrote held one, or the call that lent the record returned before the
/// machine's turn reached it. The C11 door refuses it whole, with the event
/// and the sentence both lanes say, and reads no text: the machine has no
/// reader of the row's record, and holds no buffer for the byte string the
/// record lends.
///
/// Red if the machine writes a reader of the note's record or a buffer for its
/// tag, if the arm of the note admits a delivery or fills the payload, or if
/// its reason is another text.
#[test]
fn the_c11_door_refuses_a_delivery_named_as_a_row_s_event_that_carries_no_record() {
    let c11 = c11_of(notes());
    assert!(
        !c11.contains("link_events_notes_lift_noted_note(")
            && !c11.contains("lifted_noted_note_tag"),
        "no reader lifts the note's record, and the machine holds no buffer for its tag:\n{c11}"
    );
    let door = c11_function(
        &c11,
        "static link_events_notes_door_t link_events_notes_lift_payload(link_events_notes_t *sm, \
         link_events_notes_event_with_meta_t *evt) {",
    );
    let (_, arm) = door
        .split_once("    case LINK_EVENTS_NOTES_EVENT_NOTED_NOTE:\n")
        .unwrap_or_else(|| panic!("the door has an arm for the note:\n{door}"));
    let (arm, _) = arm
        .split_once("        break;\n")
        .unwrap_or_else(|| panic!("the arm of the note leaves the switch:\n{door}"));
    assert!(
        arm.ends_with(
            "        { sce_text_writer_t sce_reason_ = sce_text_writer(_message, \
             SCE_SCRATCH_CAP(message)); SCE_TEXT_PUT_LITERAL(&sce_reason_, \"`noted.note` payload: \
             the event is its link's to raise, and this delivery carries no record of its \
             link\"); }\n"
        ),
        "the arm writes the reason the door refuses with, and nothing after it:\n{arm}"
    );
    assert!(
        !arm.contains("DOOR_ADMITTED")
            && !arm.contains("pending_payload")
            && !arm.contains("evt->data"),
        "the arm admits nothing and reads no text:\n{arm}"
    );
    // The sessions' rows, whose records lend nothing, are refused alike.
    let c11 = c11_of(sessions());
    for (event, constant) in [
        (
            "session.greeting",
            "LINK_EVENTS_SESSIONS_EVENT_SESSION_GREETING",
        ),
        ("session.item", "LINK_EVENTS_SESSIONS_EVENT_SESSION_ITEM"),
        ("session.frame", "LINK_EVENTS_SESSIONS_EVENT_SESSION_FRAME"),
    ] {
        assert!(
            c11.contains(&format!(
                "    case {constant}:\n        /* docs/adr/0086, section 8, item 8: `{event}` is its \
                 link's to raise, and the\n"
            )) && c11.contains(&format!(
                "SCE_TEXT_PUT_LITERAL(&sce_reason_, \"`{event}` payload: the event is its link's to \
                 raise, and this delivery carries no record of its link\"); }}\n        break;\n"
            )),
            "the door refuses a delivery named {event} that carries no record:\n{c11}"
        );
    }
    assert!(
        !c11.contains("link_events_sessions_lift_session_"),
        "and the machine writes no reader of a row's record:\n{c11}"
    );
}

/// docs/adr/0086, section 8, item 8: the Rust door refuses the same delivery
/// with the same sentence, which the engine says behind the event's name as it
/// says every refusal of a door (`crate::door::admit`), and reads no text of
/// it: the arm of a row's event answers the refusal where it read the record
/// out of the delivery's data.
///
/// Red if the arm of a row's event reads the delivery's data, or if its
/// refusal is another sentence than the C11 door's.
#[test]
fn the_rust_door_refuses_a_delivery_named_as_a_row_s_event_that_carries_no_record() {
    for (rust, machine, variants) in [
        (rust_of(notes()), "LinkEventsNotes", &["NotedNote"][..]),
        (
            rust_machine(),
            "LinkEventsSessions",
            &["SessionGreeting", "SessionItem", "SessionFrame"][..],
        ),
    ] {
        let (_, lift) = rust
            .split_once("    fn lift_event_payload(")
            .unwrap_or_else(|| panic!("the machine has a door of its payloads:\n{rust}"));
        let (lift, _) = lift
            .split_once("\n    }\n")
            .unwrap_or_else(|| panic!("the door ends:\n{rust}"));
        for variant in variants {
            let opens = format!("            {machine}Event::{variant} => {{\n");
            let (_, arm) = lift
                .split_once(&opens)
                .unwrap_or_else(|| panic!("the door has an arm for {variant}:\n{lift}"));
            let (arm, _) = arm
                .split_once("\n            }\n")
                .unwrap_or_else(|| panic!("the arm of {variant} ends:\n{lift}"));
            for written in [
                "return ::core::result::Result::Err(",
                "::sce_rust_runtime::event_payload::PayloadRefusal::new(",
                "\"the event is its link's to raise, and this delivery carries no record of its link\",",
            ] {
                assert!(
                    arm.contains(written),
                    "the arm of {variant} refuses by {written}:\n{arm}"
                );
            }
            assert!(
                !arm.contains("PayloadFields") && !arm.contains("try_assign"),
                "the arm of {variant} reads no text and makes no payload:\n{arm}"
            );
        }
    }
}

/// docs/adr/0086, section 8, item 8: an entry keeps the byte strings a record
/// lends end to end, in the order the record declares them, so each holder
/// counts every one of them and the take aims each view past the bytes of
/// those before it. The copy makes the note's name a byte string too, of at
/// most eight bytes, before its tag of at most four.
///
/// Red if a byte string after the first is left out of the count or of the
/// copy, if its view is aimed where the first's is, or if the slot is held to
/// the largest bound and not to their sum.
#[test]
fn a_c11_entry_keeps_the_byte_strings_a_record_lends_end_to_end() {
    let c11 = c11_of(notes_of(
        |codec| {
            codec.replace(
                "<sce:field id=\"name\" sce:type=\"string\"",
                "<sce:field id=\"name\" sce:type=\"bytes\"",
            )
        },
        |document| {
            document
                .replace(
                    "cond=\"_event.data.name === 'ada'\"",
                    "cond=\"named === 0\"",
                )
                .replace(
                    "      <assign location=\"who\" expr=\"_event.data.name\"/>\n",
                    "",
                )
        },
    ));
    let line = slot_input(&c11, "noted.note");
    assert!(
        line.ends_with(": 12 bytes of the byte strings its record lends, in a build with an inbox"),
        "{line}"
    );
    assert!(
        c11.contains("SCE_STATIC_ASSERT((size_t)LINK_EVENTS_NOTES_DATA_LEN > (size_t)12u,\n"),
        "the slot is held to the sum of the bounds:\n{c11}"
    );
    let counted = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_notes_link_event_kept(",
    );
    assert!(
        counted.contains(
            "        size_t kept = 0u;\n        \
             if (src->payload.as.noted_note == NULL) {\n            return false;\n        }\n        \
             if (src->payload.as.noted_note->name.len > 8u) {\n            return false;\n        }\n        \
             kept += src->payload.as.noted_note->name.len;\n        \
             if (src->payload.as.noted_note->tag.len > 4u) {\n            return false;\n        }\n        \
             kept += src->payload.as.noted_note->tag.len;\n        \
             if (kept != 0u && src->data == NULL) {\n"
        ),
        "an entry counts each byte string, held to its own bound:\n{counted}"
    );
    let keep = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_link_row_keep_noted_note(",
    );
    assert!(
        keep.ends_with(
            "    size_t at = 0u;\n    \
             if (_row->name.len != 0u) {\n        \
             memcpy(slot + at, _row->name.data, _row->name.len);\n        \
             at += _row->name.len;\n    }\n    \
             _row->name.data = NULL;\n    \
             if (_row->tag.len != 0u) {\n        \
             memcpy(slot + at, _row->tag.data, _row->tag.len);\n        \
             at += _row->tag.len;\n    }\n    \
             _row->tag.data = NULL;\n    \
             slot[at] = '\\0';\n"
        ),
        "the bytes of each are copied after those before it:\n{keep}"
    );
    let aim = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_notes_link_aim_kept(link_events_notes_t *sm) {",
    );
    assert!(
        aim.contains(
            "    case LINK_EVENTS_NOTES_PAYLOAD_NOTED_NOTE:\n        \
             sm->pending_payload.as.noted_note.name.data = at;\n        \
             at += sm->pending_payload.as.noted_note.name.len;\n        \
             sm->pending_payload.as.noted_note.tag.data = at;\n        break;\n"
        ),
        "each view is aimed past the bytes of those before it:\n{aim}"
    );
}

/// docs/adr/0111, D2, as amended 2026-12-08 (the post off the drive): the C11
/// machine posts each event its link's pump raises through `_post_<link>`,
/// which exists where the deployment declares an inbox. The inbox writes an
/// input in its slot through a writer that cannot fail, so the post holds the
/// value to the record's bounds before it takes a slot, by the function the
/// drive holds it by, and its writer makes the record in the slot by the
/// function the drive makes it by. The post answers which of the three
/// happened: taken, no room, or a value no record holds.
#[test]
fn the_c11_machine_posts_each_row_s_event_into_its_inbox() {
    let c11 = c11_of(sessions());
    for written in [
        "sce_link_post_t link_events_sessions_post_session(link_events_sessions_t *sm, \
         sce_slot_index_t instance,\n        \
         const link_events_session_received_t *received, const link_events_frame_t *header);",
        "typedef struct {\n    sce_slot_index_t instance;\n    \
         const link_events_session_received_t *received;\n    \
         const link_events_frame_t *header;\n} link_events_sessions_link_posted_session_t;",
        "SCE_SM_FN static void link_events_sessions_post_write_session(void *slot, const void *context) {",
        "    input->kind = LINK_EVENTS_SESSIONS_INBOX_EXTERNAL_EVENT;\n    \
         switch (posted->received->event) {\n",
        "    case LINK_EVENTS_SESSION_INBOUND_SESSION_GREETING:\n        \
         input->as.event.event = LINK_EVENTS_SESSIONS_EVENT_SESSION_GREETING;\n        \
         input->as.event.payload.tag = LINK_EVENTS_SESSIONS_PAYLOAD_SESSION_GREETING;\n        \
         link_events_sessions_row_make_session_greeting(&input->as.event.payload.as.session_greeting, \
         posted->instance, posted->received,\n                posted->header);\n",
        "    case LINK_EVENTS_SESSION_INBOUND_SESSION_ITEM:\n        \
         if (!link_events_sessions_row_fits_session_item(received, header)) {\n            \
         return SCE_LINK_POST_UNFIT;\n        }\n        break;\n",
        "    default:\n        return SCE_LINK_POST_UNFIT;\n    }\n    posted.instance = instance;\n",
        "link_events_sessions_post_write_session, &posted)\n               \
         ? SCE_LINK_POST_TAKEN\n               : SCE_LINK_POST_FULL;\n",
    ] {
        assert!(c11.contains(written), "the C11 machine writes {written}:\n{c11}");
    }
    // The post is the inbox's: a machine built with no inbox has none.
    let posted = c11
        .find("} link_events_sessions_link_posted_session_t;")
        .expect("the post's context is declared");
    let inbox = c11[..posted]
        .rfind("\n#if SCE_MAX_INBOX > 0\n")
        .expect("an inbox's code comes before the post");
    assert!(
        !c11[inbox..posted].contains("\n#endif"),
        "the post is written where the machine has an inbox:\n{}",
        &c11[inbox..posted]
    );
    // docs/adr/0086, section 8, item 8: this machine's readers read an event's
    // typed data alone, so the post keeps each row as its record and writes no
    // JSON of it, in any build. The writer of that JSON is the trace port's,
    // and a function no build without the trace port calls is marked as one
    // that may go unused.
    let writer = c11_function(
        &c11,
        "SCE_SM_FN static void link_events_sessions_post_write_session(",
    );
    assert!(
        !writer.contains("_wire_session_") && !writer.contains("_TRACE_PORT"),
        "the post writes no JSON of a row it keeps as its record:\n{writer}"
    );
    for event in ["session_greeting", "session_item", "session_frame"] {
        let wire = format!(
            "SCE_SM_FN static SCE_C_UNUSED bool link_events_sessions_wire_{event}(\
             const link_events_sessions_{event}_payload_t *payload, char *out, size_t cap) {{"
        );
        assert!(c11.contains(&wire), "the C11 machine writes {wire}:\n{c11}");
    }
}

/// The line of the C11 machine `c11` that says how `event` is an input of its
/// slot of `_event.data`.
fn slot_input<'c>(c11: &'c str, event: &str) -> &'c str {
    let opening = format!("`{event}` (");
    c11.lines()
        .find(|line| line.trim_start().starts_with(&opening))
        .unwrap_or_else(|| panic!("{event} is an input of the slot:\n{c11}"))
}

/// The bytes the line `line` of a C11 machine's header ([`slot_input`]) says
/// its input carries.
fn slot_bytes(line: &str) -> u64 {
    let (_, counted) = line
        .rsplit_once(": ")
        .unwrap_or_else(|| panic!("the line says a size: {line}"));
    let (bytes, _) = counted
        .split_once(" bytes")
        .unwrap_or_else(|| panic!("the line counts bytes: {line}"));
    bytes
        .parse()
        .unwrap_or_else(|_| panic!("the size is a number: {line}"))
}

/// docs/adr/0086, section 8, item 8: the text of a row's data is written where
/// it is read. The run trace says the data of each row of the committed
/// document (docs/adr/0156, D17), so a build with the trace port writes it
/// where it opens the step that takes the event, internal or external, from
/// the record every reader reads the event's data through, a record a post
/// kept and one the drive lent alike, into one buffer the machine holds for
/// it, as large as the longest of those texts. No entry of a queue holds the
/// text, so the lend queues none either.
///
/// Red if a row's case is missing from the trace port's writer or reads the
/// entry's text, if the writer is not asked where a step is opened, if the
/// buffer is smaller than the longest row's text with its NUL, or if the lend
/// writes the row's JSON into the scratch to queue it.
#[test]
fn the_c11_trace_port_writes_the_text_of_a_row_from_its_record() {
    let m = sessions();
    let said = sce_build::formal::document_model::events_with_data(&m);
    for event in EVENTS {
        assert!(
            said.iter().any(|held| held == event),
            "the run trace says the data of {event}: {said:?}"
        );
    }
    let c11 = c11_of(m);
    let told = c11_function(
        &c11,
        "SCE_SM_FN static SCE_C_UNUSED const char *trace_port_event_data(link_events_sessions_t *sm, \
         const link_events_sessions_event_with_meta_t *evt) {",
    );
    assert!(
        told.contains(
            "    const char *const coupled = trace_port_coupled_data(sm);\n    \
             if (coupled != NULL) {\n        return coupled;\n    }\n"
        ),
        "the data a step says is asked of the coupling first:\n{told}"
    );
    let asked = c11
        .matches("sce_trace_data(&sm->trace, trace_port_event_data(sm, &evt));")
        .count();
    assert!(
        asked >= 2 && asked == c11.matches("sce_trace_data(").count(),
        "it is asked wherever a step that takes an event is opened, off either queue:\n{c11}"
    );
    let head = "SCE_SM_FN static const char *trace_port_coupled_data(link_events_sessions_t *sm) {";
    let written = c11_function(&c11, head);
    assert!(
        written.contains("    switch (sm->event_data.tag) {\n"),
        "the writer reads what every reader reads the data through:\n{written}"
    );
    for event in ["session_greeting", "session_item", "session_frame"] {
        let case = format!(
            "    case LINK_EVENTS_SESSIONS_PAYLOAD_{}:\n        \
             if (!link_events_sessions_wire_{event}(sm->event_data.as.{event}, sm->trace_data,\n                \
             sizeof(sm->trace_data))) {{\n            return NULL;\n        }}\n        \
             return sm->trace_data;\n",
            event.to_uppercase()
        );
        assert!(
            written.contains(&case),
            "the writer writes {case}:\n{written}"
        );
    }
    assert!(
        !written.contains("evt"),
        "no entry holds the text of a row:\n{written}"
    );
    // The writer is the trace port's: a build without it holds neither the
    // function nor the buffer.
    let defined = c11.find(head).expect("the writer is defined");
    let port = c11[..defined]
        .rfind("\n#if LINK_EVENTS_SESSIONS_TRACE_PORT\n")
        .expect("the trace port's code comes before the writer");
    assert!(
        !c11[port..defined].contains("\n#endif"),
        "the writer is written where the machine has its trace port:\n{}",
        &c11[port..defined]
    );
    let longest = c11
        .lines()
        .filter(|line| line.ends_with(" bytes of text, which no entry holds"))
        .map(slot_bytes)
        .max()
        .unwrap_or_else(|| panic!("the header says the text of each row:\n{c11}"));
    assert!(
        c11.contains(&format!(
            "#define LINK_EVENTS_SESSIONS_TRACE_DATA_LEN {}u\n",
            longest + 1
        )),
        "the buffer holds the longest text, {longest} bytes, and its NUL:\n{c11}"
    );
    assert!(
        c11.contains("    char trace_data[LINK_EVENTS_SESSIONS_TRACE_DATA_LEN];\n"),
        "the machine holds the buffer:\n{c11}"
    );
    let lend = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_sessions_lend_session_greeting(",
    );
    assert!(
        lend.contains("    link_events_sessions_raise_external(sm, &evt);\n")
            && !lend.contains("_TRACE_PORT")
            && !lend.contains("scratch.seam"),
        "the lend queues the event and no JSON of its data:\n{lend}"
    );
}

/// docs/adr/0086, section 8, item 8: a save leaves out an entry of the external
/// queue that holds the record of an event the coupling of a link raised, in
/// both lanes that couple one. The record names the instance it came from by a
/// handle and a restore closes every instance, so a restored machine could
/// only discard the event. The C11 save tells such an entry by the tag of its
/// payload, which is one of the tags the take holds to the link's table, and
/// steps over it; an entry of that name that holds no record is written as
/// every entry is. The Rust save asks the machine for the row of each payload
/// its queue carries, which the machine answers by the reader the engine holds
/// a row it takes to.
///
/// Red if the C11 save tells an entry by other tags than the take holds to
/// the table, if it writes the entry it told, or if the Rust machine does not
/// answer the row of a payload a queue holds.
#[test]
fn a_save_leaves_out_an_entry_that_holds_the_record_of_a_row() {
    let c11 = c11_of(sessions());
    let holds = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_sessions_saved_holds_link_record(\
         const link_events_sessions_queued_event_t *queued) {\n",
    );
    assert!(
        holds.contains("    switch (queued->payload.tag) {\n"),
        "the entry is told by the record it holds, not by its name:\n{holds}"
    );
    for event in ["SESSION_GREETING", "SESSION_ITEM", "SESSION_FRAME"] {
        let case = format!("    case LINK_EVENTS_SESSIONS_PAYLOAD_{event}:\n");
        assert!(holds.contains(&case), "the save tells {case}:\n{holds}");
    }
    assert!(
        holds.ends_with("        return true;\n    default:\n        return false;\n    }\n"),
        "an entry that holds the record of a row is told, and no other:\n{holds}"
    );
    let cases = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with("    case "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let held = c11_function(
        &c11,
        "SCE_SM_FN static bool link_events_sessions_row_held(const link_events_sessions_t *sm) {\n",
    );
    assert_eq!(
        cases(holds),
        cases(held),
        "the save leaves out what the take holds to the link's table:\n{holds}\n{held}"
    );
    assert!(
        c11.contains(
            "            at = (uint16_t)((at + 1u) % (uint16_t)LINK_EVENTS_SESSIONS_EVENT_QUEUE_DEPTH);\n            \
             if (link_events_sessions_saved_holds_link_record(queued)) {\n                \
             continue;\n            }\n            \
             memset(&event, 0, sizeof(event));\n"
        ),
        "the save steps over the entry before it writes anything of it:\n{c11}"
    );

    let rust = rust_machine();
    for written in [
        "fn queued_link_row(",
        "payload: &Self::Payload,",
        "Self::link_row(payload.data())",
    ] {
        assert!(rust.contains(written), "the Rust machine writes {written}");
    }
}

/// docs/adr/0086, section 8, items 7 and 8, and docs/adr/0111, D2: an event a
/// row of a link raises is the coupling's input of the slot of `_event.data`,
/// whether or not a transition takes it, since the coupling is its one
/// producer. The record of each row of the committed document holds no byte
/// string lent, so an entry holds it as its record and no entry holds its
/// text, and the header says so.
///
/// Red if a row a transition takes is sized as an event any host hands the
/// machine as text (`which a transition takes`), if a row no transition takes
/// is left out, or if the text of a row is said to be held by an entry.
#[test]
fn the_c11_slot_of_event_data_holds_a_row_as_its_coupling_s_input() {
    let committed = sessions_text();
    let c11 = c11_of(sessions());
    for event in EVENTS {
        let line = slot_input(&c11, event);
        assert!(
            line.contains("), which a row of a link raises: ")
                && line.ends_with(" bytes of text, which no entry holds"),
            "{line}"
        );
    }
    assert_eq!(
        c11.matches("#define LINK_EVENTS_SESSIONS_DATA_LEN_DECLARED ")
            .count(),
        1,
        "so the slot is one size in every build:\n{c11}"
    );

    let untaken = committed.replace(
        "    <transition event=\"session.frame\">\n      \
         <assign location=\"frames\" expr=\"frames + 1\"/>\n      \
         <assign location=\"last_msg\" expr=\"_event.data.msg_id\"/>\n    \
         </transition>\n",
        "",
    );
    assert_ne!(untaken, committed, "the copy takes no frame");
    let c11 = c11_of(
        read_beside(&untaken, &[])
            .unwrap_or_else(|refused| panic!("the copy that takes no frame is read: {refused:?}")),
    );
    let line = slot_input(&c11, "session.frame");
    assert!(
        line.contains("), which a row of a link raises: ")
            && line.ends_with(" bytes of text, which no entry holds"),
        "{line}"
    );
}

/// The committed document `link_events_notes.scxml` beside copies of its link
/// and of the codec of its note, the codec edited by `note` and the document
/// by `machine`.
fn notes_of(note: impl Fn(&str) -> String, machine: impl Fn(&str) -> String) -> SCXMLModel {
    let read = |name: &str| {
        std::fs::read_to_string(fixtures().join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"))
    };
    let codec = read("link_events_note.scxml");
    let edited_codec = note(&codec);
    assert_ne!(edited_codec, codec, "the copy of the codec is edited");
    let committed = read("link_events_notes.scxml");
    let edited = machine(&committed);
    assert_ne!(edited, committed, "the copy of the document is edited");
    read_beside_as(
        "link_events_notes.scxml",
        &edited,
        &[
            ("link_events_noted.scxml", &read("link_events_noted.scxml")),
            ("link_events_note.scxml", &edited_codec),
        ],
    )
    .unwrap_or_else(|refused| panic!("the copy is read: {refused:?}"))
}

/// docs/adr/0086, section 8, items 7 and 8: which builds write data of a
/// row's event into the slot is read off the machine. One whose own readers
/// read an event's typed data alone has the bytes of a row it is lent kept by
/// a post, as many as the bounds of the byte strings its record lends, and no
/// data of a row it copies by any build; one whose own readers read the text
/// of every event has that text written in every build, and its slot is one
/// size and its trace port reads the text out of the entry.
///
/// Red if a row is an input of every build of a machine that reads typed data
/// alone, or of some builds only of a machine that reads the text, or if a
/// build is said to keep bytes of a row whose text it writes.
#[test]
fn the_builds_that_write_a_row_s_text_are_read_off_the_machine_s_readers() {
    use sce_build::forge::generator::{c11_data_slot, C11DataArrival, C11DataWritten};
    let note = |m: &SCXMLModel| {
        let slot = c11_data_slot(m, "")
            .unwrap_or_else(|refused| panic!("the slot is computed: {refused:?}"));
        let input = slot
            .inputs
            .iter()
            .find(|input| input.event == "noted.note")
            .unwrap_or_else(|| panic!("the note is an input: {:?}", slot.inputs));
        (
            input.arrival,
            input.written,
            slot.declared == slot.posted && slot.trace_data == 0,
            input.lent_max_len,
        )
    };
    let mut m = notes();
    let (arrival, written, _, lent) = note(&m);
    assert_eq!(
        arrival,
        C11DataArrival::LinkRow,
        "though a transition takes it"
    );
    assert_eq!(
        written,
        C11DataWritten::Posted,
        "its record holds a byte string lent"
    );
    assert_eq!(lent, 4, "an entry keeps the tag, of at most four bytes");
    let copied = c11_data_slot(&sessions(), "")
        .unwrap_or_else(|refused| panic!("the slot is computed: {refused:?}"));
    for event in EVENTS {
        let input = copied
            .inputs
            .iter()
            .find(|input| input.event == event)
            .unwrap_or_else(|| panic!("{event} is an input: {:?}", copied.inputs));
        assert_eq!(
            (input.arrival, input.written),
            (C11DataArrival::LinkRow, C11DataWritten::Never),
            "{event}: its record holds no byte string lent"
        );
    }
    m.needs_script_engine = true;
    let (arrival, written, one_size, lent) = note(&m);
    assert_eq!(arrival, C11DataArrival::LinkRow);
    assert_eq!(
        written,
        C11DataWritten::Always,
        "its own readers read the text"
    );
    assert!(
        one_size,
        "so every build holds it, and no buffer of the trace port's does"
    );
    assert_eq!(lent, 0, "and no entry keeps bytes beside that text");
}

/// The slot the header of the C11 machine `c11` declares for a build that
/// takes neither branch of the choice `chosen` opens: the number of the
/// `#else` that follows it.
fn slot_of_the_build_that_writes_no_row(c11: &str, chosen: &str) -> u64 {
    let at = c11
        .find(chosen)
        .unwrap_or_else(|| panic!("the header chooses by {chosen}:\n{c11}"));
    let rest = &c11[at + chosen.len()..];
    let otherwise = "#else\n#define LINK_EVENTS_NOTES_DATA_LEN_DECLARED ";
    let number = rest
        .strip_prefix(otherwise)
        .unwrap_or_else(|| panic!("any other build is declared next:\n{c11}"));
    let end = number
        .find("u\n#endif\n")
        .unwrap_or_else(|| panic!("the choice ends:\n{c11}"));
    number[..end]
        .parse()
        .unwrap_or_else(|_| panic!("the slot is a number: {}", &number[..end]))
}

/// docs/adr/0086, section 8, items 7 and 8: the slot of `_event.data` holds
/// what can enter it. A row whose record holds a byte string lent is lent
/// under the drive, where the queue's entry holds no data of it, and is kept
/// by a post alone (docs/adr/0111, D2), as its record with the bytes
/// themselves in the entry's slot: one byte for each byte of the string, where
/// the record's JSON took six. So the bound of the byte string is an input of
/// a build with an inbox and of no other: the header declares the slot of
/// each, and a machine that is only driven holds none of it, with its trace
/// port or without. The run trace says the data of the note, whose byte string
/// the model holds as the sequence of its bytes (docs/adr/0156, D17, as
/// amended 2026-12-07), so a build with the trace port writes the record's
/// text into the port's own buffer, sized for the tag's bound and held in that
/// build alone (section 8, item 8), and no slot. The copies give the note's
/// tag a bound of 32768 and of 65536 bytes.
///
/// Red if the row is an input of every build (one `#define`), if the trace
/// port is asked or the inbox is not, if the slot of a build with an inbox
/// holds the row's text and not its bytes, if the slot of the build that is
/// only driven grows with the bound of the byte string, or if the trace port
/// says no data of the note or holds its text where a build without it holds
/// it too.
#[test]
fn a_c11_machine_that_is_only_driven_holds_no_bytes_of_a_row_it_is_lent() {
    let driven = |bound: u32| -> u64 {
        let copy = notes_of(
            |codec| {
                codec.replace(
                    "sce:bit-size=\"tail\" sce:max-size=\"4\"/>",
                    &format!("sce:bit-size=\"tail\" sce:max-size=\"{bound}\"/>"),
                )
            },
            |document| {
                document.replace(
                    "      <assign location=\"tag\" expr=\"_event.data.tag\"/>\n",
                    "",
                )
            },
        );
        let said = sce_build::formal::document_model::events_with_data(&copy);
        assert!(
            said.iter().any(|held| held == "noted.note"),
            "the run trace says the data of a note whose byte string is bounded: {said:?}"
        );
        let c11 = c11_of(copy);
        let line = slot_input(&c11, "noted.note");
        assert!(
            line.contains("), which a row of a link raises: ")
                && line.ends_with(
                    " bytes of the byte strings its record lends, in a build with an inbox"
                ),
            "{line}"
        );
        assert_eq!(
            slot_bytes(line),
            u64::from(bound),
            "an entry keeps each byte of the tag as one byte: {line}"
        );
        let chosen = format!(
            "#if SCE_MAX_INBOX > 0\n#define LINK_EVENTS_NOTES_DATA_LEN_DECLARED {}u\n",
            u64::from(bound) + 1
        );
        let driven = slot_of_the_build_that_writes_no_row(&c11, &chosen);
        assert_eq!(
            c11.matches("#define LINK_EVENTS_NOTES_DATA_LEN_DECLARED ")
                .count(),
            2,
            "the header declares the slot of the two builds and of no third:\n{c11}"
        );
        assert!(
            c11.contains("The coupling is the event's one producer: data"),
            "the header says why the row is no input of every build:\n{c11}"
        );
        assert!(
            c11.contains(&format!(
                "SCE_STATIC_ASSERT((size_t)LINK_EVENTS_NOTES_DATA_LEN > (size_t){bound}u,\n"
            )),
            "the build holds the slot of a build with an inbox to the tag's bound:\n{c11}"
        );
        let traced = c11
            .split_once("#define LINK_EVENTS_NOTES_TRACE_DATA_LEN ")
            .and_then(|(_, rest)| rest.split_once("u\n"))
            .and_then(|(number, _)| number.parse::<u64>().ok())
            .unwrap_or_else(|| panic!("the trace port's buffer has a size:\n{c11}"));
        assert!(
            traced > 6 * u64::from(bound),
            "the trace port's buffer holds the record's text, each byte of the tag as up \
             to six of text, and its NUL: {traced}"
        );
        let member = "    char trace_data[LINK_EVENTS_NOTES_TRACE_DATA_LEN];\n";
        let (ahead, _) = c11
            .split_once(member)
            .unwrap_or_else(|| panic!("the machine holds the buffer:\n{c11}"));
        assert!(
            ahead.rfind("#if LINK_EVENTS_NOTES_TRACE_PORT\n") > ahead.rfind("#endif"),
            "a build with the trace port alone holds the buffer:\n{c11}"
        );
        assert!(
            c11.contains("SCE_SM_FN static const char *trace_port_coupled_data("),
            "the trace port writes the note's text from its record:\n{c11}"
        );
        driven
    };
    let smaller = driven(32768);
    let larger = driven(65536);
    assert!(
        smaller <= 32768,
        "the slot of a machine that is only driven holds no byte of the tag: {smaller}"
    );
    assert_eq!(larger, smaller, "and does not grow with the tag's bound");
}

/// docs/adr/0086, section 8, item 8: a row whose record holds no byte string
/// lent is held by an entry as its typed record, one a post keeps and one the
/// drive lends alike, so its text sizes the slot of no build, with an inbox or
/// with none, with the trace port or without: the header declares one slot.
/// The text is written for the run trace alone, into the trace port's buffer,
/// which is sized for it. The copy takes the tag out of the note and gives its
/// name a bound of 250 bytes, which the record copies.
///
/// Red if the row's text sizes the slot of some build (a choice of slots, or
/// a slot that holds the name's JSON), or if the trace port's buffer is not as
/// large as the row's text with its NUL.
#[test]
fn a_c11_machine_holds_the_text_of_a_row_it_copies_in_its_trace_port_alone() {
    let copy = notes_of(
        |codec| {
            codec
                .replace(
                    "    <sce:field id=\"tag\" sce:type=\"bytes\" sce:byte=\"2\" \
                     sce:bit-size=\"tail\" sce:max-size=\"4\"/>\n",
                    "",
                )
                .replace(
                    "sce:length-field=\"name_len\" sce:max-size=\"8\"/>",
                    "sce:length-field=\"name_len\" sce:max-size=\"250\"/>",
                )
        },
        |document| {
            document
                .replace(
                    "      <assign location=\"tag\" expr=\"_event.data.tag\"/>\n",
                    "",
                )
                .replace(
                    "<data id=\"who\" sce:type=\"string[8]\"",
                    "<data id=\"who\" sce:type=\"string[250]\"",
                )
        },
    );
    let said = sce_build::formal::document_model::events_with_data(&copy);
    assert!(
        said.iter().any(|held| held == "noted.note"),
        "the run trace says the data of a note whose text is bounded: {said:?}"
    );
    let c11 = c11_of(copy);
    assert!(
        c11.contains("    sce_static_string_250_t name;\n")
            && !c11.contains("lifted_noted_note_tag"),
        "the record copies its name and holds no byte string:\n{c11}"
    );
    let line = slot_input(&c11, "noted.note");
    assert!(
        line.contains("), which a row of a link raises: ")
            && line.ends_with(" bytes of text, which no entry holds"),
        "{line}"
    );
    let row = slot_bytes(line);
    assert!(
        row > 6 * 250,
        "the row's JSON holds each byte of the name as up to six of text: {line}"
    );
    let declares = "#define LINK_EVENTS_NOTES_DATA_LEN_DECLARED ";
    assert_eq!(
        c11.matches(declares).count(),
        1,
        "the header declares one slot, of every build:\n{c11}"
    );
    let declared = c11
        .split_once(declares)
        .and_then(|(_, rest)| rest.split_once("u\n"))
        .and_then(|(number, _)| number.parse::<u64>().ok())
        .unwrap_or_else(|| panic!("the slot is a number:\n{c11}"));
    assert!(
        declared <= 6 * 250,
        "the slot of no build holds the JSON of the name: {declared}"
    );
    assert!(
        c11.contains(&format!(
            "#define LINK_EVENTS_NOTES_TRACE_DATA_LEN {}u\n",
            row + 1
        )),
        "the trace port's buffer holds the row's text, {row} bytes, and its NUL:\n{c11}"
    );
    assert!(
        c11.contains("    char trace_data[LINK_EVENTS_NOTES_TRACE_DATA_LEN];\n"),
        "the machine holds the buffer:\n{c11}"
    );
}
