// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host action on a transition reads the data of the transition's event as
//! the transition's `cond` and its `<assign>`s read it (docs/adr/0124,
//! amendment of 2026-12-08, "a host action's argument reads the record its
//! event carries"): the record of the schema the event carries, whole. So a
//! field of the record a row of a link carries, of the framer's view it holds
//! as `header` and of the handle it holds as `link` is an argument, and so is
//! a field of an EventSchema that holds a list beside it.
//!
//! # What was wrong
//!
//! Measured on 2026-12-08: `link_events_relay.scxml`, which hands its host a
//! row's sequence number and the message id of its frame, was refused with
//! "argument '_event.data.seq' has no type a host method could declare", while
//! the same two reads in a `cond` and an `<assign>` were taken. The check of
//! a host action's arguments, and the call rendered from them, typed
//! `_event.data` by the schema's view of one entry per field, which a schema
//! that holds a composition has none of, and a row's record holds two: the
//! handle and the framer's view. Every reader of a transition now asks one
//! function what `_event.data` is (`StaticScope::event_data`).
//!
//! # What is held
//!
//! * The committed documents `link_events_relay.scxml` and
//!   `link_events_teller.scxml` are written by the Rust, the C++ and the C11
//!   lane.
//! * Each kind of argument: a number of the row's value, a field of the
//!   framer's view, a text, a byte string, and the two values of the handle.
//! * A text and a byte string are lent for the call: the Rust method takes
//!   `&str` and `&[u8]` and is handed a borrow of the record's own, the C++
//!   method a `const` reference to the record's own, the C11 member a pointer
//!   into the record the machine was lent; no machine holds a variable, and
//!   none copies.
//! * What stays refused, each by what it is: the record whole, a record it
//!   holds, the handle whole (by its two fields), and an argument on a
//!   transition whose event carries no schema.
//! * A backend whose row of `ComposedLowering` does not hold the position
//!   refuses the argument by name.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::composed_lowering::{lowering, refusing_or_skip};
use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::link_rows::row_alias;
use sce_build::forge::type_ctx::StaticScope;
use sce_build::forge::value_path::Place;
use sce_build::forge::value_type::ValueType;
use sce_build::model::SCXMLModel;
use sce_build::parser::SCXMLParser;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The documents of the links and of the machines that import them.
fn fixtures() -> PathBuf {
    repo_root().join("tests/forge/conformance/link_events")
}

/// The templates every generator reads.
fn templates() -> PathBuf {
    repo_root().join("tools/codegen/templates")
}

/// The committed document `name`, parsed from its file so its imports
/// resolve.
fn committed(name: &str) -> SCXMLModel {
    let path = fixtures().join(name);
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
}

/// `link_events_relay.scxml`: `heard(seq, msg_id)` on each item of the link
/// `link_events_session`.
fn relay() -> SCXMLModel {
    committed("link_events_relay.scxml")
}

/// `link_events_teller.scxml`: `told(name, tag, slot, generation)` on each
/// note of the link `link_events_noted`.
fn teller() -> SCXMLModel {
    committed("link_events_teller.scxml")
}

/// The statechart `m`, as the Rust lane writes it.
fn rust_of(mut m: SCXMLModel) -> String {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .unwrap_or_else(|refused| panic!("the Rust machine is written: {refused:?}"))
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

/// The statechart `m`, as the C++ lane writes it from the tree of every lane's
/// templates: each file it writes, one after the other.
fn cpp_of(mut m: SCXMLModel) -> String {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_cpp(&m, &templates(), &stem, None)
        .unwrap_or_else(|refused| panic!("the C++ machine is written: {refused:?}"));
    output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The line of `written` that holds `part`.
fn line_holding<'w>(written: &'w str, part: &str) -> &'w str {
    written
        .lines()
        .find(|line| line.contains(part))
        .unwrap_or_else(|| panic!("the machine writes {part}:\n{written}"))
}

/// The links a document written here imports, and the codecs they read.
const LINKS: &[&str] = &[
    "link_events_session.scxml",
    "link_events_audited.scxml",
    "link_events_frame.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
];

/// A `sce-static` document importing the link `link_events_<alias>.scxml` as
/// `alias`, whose one state carries `state`. An event of a link is named as
/// the link's document names it.
fn document(alias: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="hearer" initial="s0">
  <sce:import kind="link" src="link_events_{alias}.scxml" as="{alias}"/>
  <state id="s0">{state}</state>
</scxml>"#
    )
}

/// A transition on `event` whose host action `act` takes the one argument
/// `expr`.
fn handing(event: &str, expr: &str) -> String {
    format!(
        r#"<transition event="{event}"><sce:action name="act" effect="notice"><sce:arg name="value" expr="{expr}"/></sce:action></transition>"#
    )
}

/// `text` parsed from a file of its own beside copies of the committed links
/// and codecs, so its imports resolve.
fn read_beside(text: &str) -> Result<SCXMLModel, ForgeError> {
    let dir = tempdir().expect("a scratch directory");
    for name in LINKS {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy a document");
    }
    let path = dir.path().join("hearer.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// The argument a document is refused for and why: the
/// `validation/native-action-argument` refusal `text` is read as.
fn argument_refusal(text: &str) -> (String, String) {
    match read_beside(text) {
        Ok(_) => panic!("the document is refused"),
        Err(ForgeError::Validation(refused)) => match *refused {
            ValidationError::NativeActionArgument {
                detail, observed, ..
            } => (observed, detail),
            other => panic!("refused, but not for an argument: {other:?}"),
        },
        Err(other) => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The one answer of what `_event.data` is on a transition
/// (`StaticScope::event_data`): the record of the schema the event carries,
/// whole, though it holds the handle's record and the framer's view; and
/// nothing for an event that carries no schema, or where no event is in scope.
/// The check of a host action's arguments asked the schema's view of one entry
/// per field instead, which a row's record has none of.
#[test]
fn a_transition_s_event_data_is_the_record_of_the_schema_its_event_carries() {
    let m = relay();
    let scope = StaticScope::of(&m).expect("a sce-static document has a scope");
    let row = m
        .imported_event_schemas
        .get("session.item")
        .expect("the row's event is typed");
    assert!(
        !m.entry_event_schemas().contains_key("session.item"),
        "a row's record holds two records, so it has no view of one entry per field"
    );
    assert_eq!(
        scope.payload_schema("session.item"),
        Some(row.name.as_str())
    );
    assert_eq!(
        scope.event_data(Some("session.item")),
        [(
            "_event.data".to_string(),
            Place::of(ValueType::Record {
                alias: row_alias("session.item"),
            })
        )]
    );
    assert_eq!(scope.payload_schema("stop"), None);
    assert!(scope.event_data(Some("stop")).is_empty());
    assert!(scope.event_data(None).is_empty());
}

/// The document that was refused is written by both lanes that keep a link's
/// table. A number of the row's value and a field of the framer's view are the
/// method's parameters in the types the row's codecs give them, and the call
/// reads each off the record the typed channel binds for the event, held to the
/// event's tag as a guard that reads the record is.
#[test]
fn a_row_s_number_and_a_field_of_its_header_are_handed_to_the_host() {
    let rust = rust_of(relay());
    for written in [
        "fn heard(&mut self, seq: u16, msg_id: u8);",
        "LinkEventsRelayEventData::SessionItem(ev) => { \
         self.actions.heard(ev.seq, ev.header.msg_id); false }",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    let c11 = c11_of(relay());
    for written in [
        "void (*heard)(void *sce_user_data, uint16_t seq, uint8_t msg_id);",
        "if (sm->event_data.tag == LINK_EVENTS_RELAY_PAYLOAD_SESSION_ITEM) {",
        "sm->actions.heard(sm->actions.user_data, (*sm->event_data.as.session_item).seq, \
         (*sm->event_data.as.session_item).header.msg_id);",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
}

/// docs/adr/0124, as amended 2026-12-07: a row's text and byte string are lent
/// for the event's window, and the call borrows them for itself. The Rust
/// method declares `&str` and `&[u8]`, whose lifetime is the call's, so the host
/// cannot keep either; the machine hands it the record's own slices, sliced
/// whole, and makes no owned text or byte string of them.
#[test]
fn rust_lends_a_row_s_text_and_byte_string_for_the_call_and_copies_neither() {
    let rust = rust_of(teller());
    for written in [
        "fn told(&mut self, name: &str, tag: &[u8], slot: u32, generation: u64);",
        "pub struct LinkEventsTellerNotedNoteRef<'e> {",
        "pub name: &'e str,",
        "pub tag: &'e [u8],",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    let call = line_holding(&rust, "self.actions.told(");
    assert!(
        call.contains(
            "LinkEventsTellerEventData::NotedNote(ev) => { \
             self.actions.told(&ev.name[..], &ev.tag[..], ev.link.slot, ev.link.generation); false }"
        ),
        "the call borrows the record's text and byte string: {call}"
    );
    for copy in [
        "from_text",
        "to_owned",
        "to_string",
        "to_vec",
        "clone()",
        "String::from",
    ] {
        assert!(
            !call.contains(copy),
            "the call copies nothing ({copy}): {call}"
        );
    }
}

/// The C11 member takes the text as a `const char *` and the byte string as a
/// `const uint8_t *` and its length, and the call hands it the pointers the
/// record the machine was lent for the event holds (`sm->event_data`): the
/// text's buffer, and the view the record holds of the byte string, whose two
/// parts are the member's two parameters. The machine declares no variable,
/// and the call copies nothing into one.
#[test]
fn c11_hands_a_row_s_text_and_byte_string_as_pointers_into_the_lent_record() {
    let c11 = c11_of(teller());
    for written in [
        "void (*told)(void *sce_user_data, const char *name, const uint8_t *tag, size_t tag_len, \
         uint32_t slot, uint64_t generation);",
        "if (sm->event_data.tag == LINK_EVENTS_TELLER_PAYLOAD_NOTED_NOTE) {",
    ] {
        assert!(
            c11.contains(written),
            "the C11 machine writes {written}:\n{c11}"
        );
    }
    let call = line_holding(&c11, "sm->actions.told(sm->actions.user_data");
    let row = "(*sm->event_data.as.noted_note)";
    for held in [
        format!("sce_arg0 = {row}.name.data; "),
        format!("sce_forge_bytes_view_t sce_arg1 = (sce_forge_bytes_view_t){{ {row}.tag.data, {row}.tag.len }}; "),
        format!("uint32_t sce_arg2 = {row}.link.slot; "),
        format!("uint64_t sce_arg3 = {row}.link.generation; "),
        "sm->actions.told(sm->actions.user_data, sce_arg0, sce_arg1.data, sce_arg1.len, \
         sce_arg2, sce_arg3);"
            .to_string(),
    ] {
        assert!(call.contains(&held), "the call holds {held}: {call}");
    }
    for copy in [
        "memcpy(",
        "sm->policy.",
        "sce_static_string_",
        "sce_static_bytes_",
    ] {
        assert!(
            !call.contains(copy),
            "the call copies nothing ({copy}): {call}"
        );
    }
}

/// The C++ lane hands the host what the other two lanes do (docs/adr/0233, D9
/// step 2): the call reads each field off the record the typed channel binds
/// for the event, a number of the row's value, a field of the framer's view,
/// the row's text and byte string, and the two values of its handle.
#[test]
fn cpp_hands_a_row_s_fields_off_the_record_the_channel_binds() {
    let relay = cpp_of(relay());
    // The machine holds no variable, and still declares the records the row's
    // record names, before the record that names them: the handle and the
    // framer's view.
    let declared = |name: &str| {
        relay
            .find(&format!("struct {name} {{"))
            .unwrap_or_else(|| panic!("the C++ machine declares {name}:\n{relay}"))
    };
    let payload = declared("LinkEventsRelaySessionItemPayload");
    for record in [
        "LinkEventsRelaySlotIndexRecord",
        "LinkEventsRelayLinkEventsFrameViewRecord",
    ] {
        assert!(
            declared(record) < payload,
            "{record} is declared before the payload that names it:\n{relay}"
        );
    }
    for written in [
        "virtual void heard(uint16_t seq, uint8_t msgId) = 0;",
        "if (pendingPayloadTag_ == LinkEventsRelayPayloadTag::SessionItem) { \
         actions_->heard(pendingSessionItemPayload_.seq, \
         pendingSessionItemPayload_.header.msg_id); return false; }",
    ] {
        assert!(
            relay.contains(written),
            "the C++ machine writes {written}:\n{relay}"
        );
    }
    let teller = cpp_of(teller());
    // The text and the byte string are lent to the host as the lists the
    // record holds (`LendsItsList`, `sce/forge/bounded.h`): a `const`
    // reference to the record's own, so the call copies neither.
    assert!(
        teller.contains(
            "virtual void told(const std::string& name, const std::vector<uint8_t>& tag, \
             uint32_t slot, uint64_t generation) = 0;"
        ),
        "the C++ host takes the text and the byte string by reference:\n{teller}"
    );
    let call = line_holding(&teller, "actions_->told(");
    assert!(
        call.contains(
            "actions_->told(pendingNotedNotePayload_.name, pendingNotedNotePayload_.tag, \
             pendingNotedNotePayload_.link.slot, pendingNotedNotePayload_.link.generation);"
        ),
        "the call reads each field off the record the channel binds: {call}"
    );
    for copy in ["std::string(", "std::vector<", ".str()", "sceArg"] {
        assert!(
            !call.contains(copy),
            "the call copies nothing ({copy}): {call}"
        );
    }
}

/// docs/adr/0111, D4: a handle is a generational index, the record
/// `slot_index`, and a host method takes no record (docs/adr/0167, D3), so the
/// instance a row came in on crosses as the index's two values, of which the
/// host makes its own index. The handle whole is refused, in words that name
/// those two.
#[test]
fn the_handle_of_a_row_crosses_as_its_slot_and_its_generation() {
    let rust = rust_of(teller());
    assert!(
        line_holding(&rust, "self.actions.told(").contains("ev.link.slot, ev.link.generation);"),
        "{rust}"
    );
    let (observed, detail) = argument_refusal(&document(
        "session",
        &handing("session.item", "_event.data.link"),
    ));
    assert_eq!(observed, "_event.data.link");
    for said in [
        "the index of a slot and its generation",
        "a host method takes no record",
        "pass `_event.data.link.slot` and `_event.data.link.generation`",
    ] {
        assert!(detail.contains(said), "the refusal says {said}: {detail}");
    }
}

/// A host method takes no record: the row's record whole, and the framer's
/// view it holds, are each refused by what they are, with the field read that
/// would pass.
#[test]
fn a_row_s_record_and_a_record_it_holds_are_no_argument() {
    for expr in ["_event.data", "_event.data.header"] {
        let (observed, detail) =
            argument_refusal(&document("session", &handing("session.item", expr)));
        assert_eq!(observed, expr);
        assert!(
            detail.contains("a host method takes no record")
                && detail.contains(&format!("`{expr}.<field>`")),
            "{expr} is refused as a record: {detail}"
        );
        assert!(
            !detail.contains("the index of a slot"),
            "{expr} is no handle: {detail}"
        );
    }
}

/// An argument that reads `_event.data` where the event carries no schema is
/// refused for that, in words that name both sources of one: an EventSchema
/// the document imports, and the record of a row of a link it imports.
#[test]
fn an_argument_on_an_event_that_carries_no_schema_is_told_what_would_type_it() {
    let (observed, detail) =
        argument_refusal(&document("session", &handing("stop", "_event.data.seq")));
    assert_eq!(observed, "_event.data.seq");
    for said in [
        "`_event.data` is typed only on a transition whose event carries a schema",
        "the record of a row of a link it imports",
    ] {
        assert!(detail.contains(said), "the refusal says {said}: {detail}");
    }
}

/// A value of the event's data that is no number, `bool`, text or byte string,
/// the enum a refusal's `reason` is, stays no argument, and is refused for
/// what it is: the event's data is typed there, so the refusal does not say
/// the event carries no schema.
#[test]
fn a_value_no_host_method_takes_is_not_blamed_on_an_event_that_carries_no_schema() {
    let text = document("audited", &handing("audited.refused", "_event.data.reason"));
    let refused = match read_beside(&text) {
        Ok(_) => panic!("a value of an enum is no host argument"),
        Err(refused) => format!("{refused:?}"),
    };
    assert!(
        !refused.contains("typed only on a transition"),
        "the event carries a schema, and the refusal does not deny it: {refused}"
    );
}

/// The documents `batch.sent`'s schema imports, copied beside a reader of it.
const BATCH: [&str; 3] = [
    "enum_signal_level.scxml",
    "event_batch_item.scxml",
    "event_batch.scxml",
];

/// A machine that hands its host the note of a batch, a text of an EventSchema
/// that holds lists beside it (`event_batch.scxml`), and reads the payload
/// nowhere else.
const BATCH_TELLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="batch_teller">
  <sce:import kind="event-schema" src="event_batch.scxml" as="Batch"/>
  <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
  <sce:import kind="enum" src="enum_signal_level.scxml" as="SignalLevel"/>
  <state id="idle">
    <transition event="batch.sent" target="idle">
      <sce:action name="noted" effect="notice">
        <sce:arg name="note" expr="_event.data.note"/>
      </sce:action>
    </transition>
  </state>
</scxml>
"#;

/// [`BATCH_TELLER`] written beside the batch schemas, and the directory that
/// holds them.
fn batch_teller() -> (tempfile::TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    let schemas = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    for sibling in BATCH {
        std::fs::copy(schemas.join(sibling), dir.path().join(sibling)).expect("copy a sibling");
    }
    let path = dir.path().join("batch_teller.scxml");
    std::fs::write(&path, BATCH_TELLER).expect("write the document");
    (dir, path)
}

/// `sce-codegen check -l <language>` over [`BATCH_TELLER`]: whether it was
/// taken, with what the command said.
fn check(language: &str) -> (bool, String) {
    let (_dir, path) = batch_teller();
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", language])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The answer is no rule of a link's: a field of an EventSchema that holds a
/// composition is an argument alike. The payload is read by the host action
/// alone, so the event rides the typed channel for it: the records the payload
/// names are declared, once, and the call borrows the text of the payload the
/// channel binds.
#[test]
fn a_field_of_an_event_schema_that_holds_a_composition_is_an_argument_alike() {
    let (_dir, path) = batch_teller();
    let language = sce_build::generator::Language::Rust;
    let output = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("Rust hands a field of a composed payload: {e:?}"));
    let rust = output
        .files
        .into_iter()
        .find(|(name, _)| name == "batch_teller_sm.rs")
        .map(|(_, code)| code)
        .expect("the machine's Rust is generated");
    for written in [
        "fn noted(&mut self, note: &str);",
        "BatchTellerEventData::BatchSent(ev) => { self.actions.noted(&ev.note[..]); false }",
        "pub struct BatchTellerBatchSentPayload {",
    ] {
        assert!(
            rust.contains(written),
            "the Rust machine writes {written}:\n{rust}"
        );
    }
    assert_eq!(
        rust.matches("pub struct BatchTellerItemRecord {").count(),
        1,
        "the record the payload's list holds is declared, once:\n{rust}"
    );
}

/// Pinned by `ComposedLowering::host_arguments`
/// (`sce-build/src/forge/event_schema_check.rs`): each backend whose row holds
/// the position takes the document, and each whose row does not refuses the
/// argument by its own name, where the action is written, before its renderer
/// meets a payload it binds no record of.
#[test]
fn a_backend_takes_the_argument_where_its_row_says_and_refuses_it_by_name_elsewhere() {
    let taking = lowering(|row| row.host_arguments);
    assert_eq!(
        taking,
        ["rust", "cpp", "c11"],
        "the lanes that keep a link's table"
    );
    for language in taking {
        let (ok, out) = check(language);
        assert!(ok, "{language} hands a field of a composed payload:\n{out}");
    }
    for language in refusing_or_skip(
        |row| row.host_arguments,
        "a_backend_takes_the_argument_where_its_row_says_and_refuses_it_by_name_elsewhere",
    ) {
        let (ok, out) = check(language);
        assert!(
            !ok,
            "{language} hands no field of a composed payload yet:\n{out}"
        );
        assert!(out.contains("generate/unsupported-feature"), "{out}");
        assert!(
            out.contains(&format!(
                "a host action's argument that reads `_event.data` has no {language} lowering \
                 of its list"
            )),
            "{out}"
        );
    }
}
