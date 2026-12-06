// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host handle in the datamodel (docs/adr/0111, D3): the type
//! `handle:<kind>`, the record each kind's end events carry, the statement
//! `<sce:handle-end>`, and what a statement may do with a handle.
//!
//! The committed document is `fixtures/host_handle/subscriptions.scxml`, read
//! with its imports; each refusal is a document of its own, read as text, so
//! the refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::model::{SCXMLModel, HOST_HANDLE_END_SRC, SLOT_INDEX_SRC};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/host_handle")
}

/// The committed document, parsed from its file so its imports resolve.
fn subscriptions() -> SCXMLModel {
    let path = fixtures().join("subscriptions.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// A `sce-static` document whose root carries `root` and whose one state
/// `s0` carries `state`, beside the two kinds every refusal below names.
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <sce:host-handle kind="session" capacity="4" released="session.released"/>
  <sce:host-handle kind="subscriber" capacity="8" scope="session"
                   released="subscriber.released"
                   delivery-ended="subscriber.delivery-ended"/>
  {root}
  <state id="s0">{state}</state>
</scxml>"#
    )
}

fn parsed(text: &str) -> SCXMLModel {
    SCXMLParser::new()
        .parse_string(text, "handles")
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// `text` parsed from a file of its own, as a door's document is read: the
/// records a handle is typed by, which the text need not import, resolve from
/// the library the generator embeds. Text parsed with no place on disk
/// resolves no import ([`SCXMLParser::parse_string`]), so a door generated
/// from it would name a record it does not hold.
fn parsed_from_file(text: &str) -> SCXMLModel {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("handles.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

fn refusal(text: &str) -> ForgeError {
    SCXMLParser::new()
        .parse_string(text, "handles")
        .expect_err("the document is refused")
        .error
}

/// The `validation/host-handle-type` refusal `text` meets: what was written
/// and why it was refused.
fn type_refusal(text: &str) -> (String, String) {
    match refusal(text) {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::HostHandleType {
                written, detail, ..
            } => (written, detail),
            other => panic!("refused as something other than a handle's type: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The `scxml/static-datamodel-rule` refusal `text` meets: its construct.
fn static_refusal(text: &str) -> String {
    match refusal(text) {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule { construct, .. } => construct,
            other => panic!("refused as something other than a static rule: {other:?}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}"),
    }
}

const HANDLE: &str = r#"<datamodel><data id="sub" sce:type="handle:subscriber"/></datamodel>"#;

#[test]
fn a_handle_variable_holds_the_index_record_and_starts_naming_no_entry() {
    let m = subscriptions();
    let sub = m
        .variables
        .iter()
        .find(|v| v.id == "sub")
        .expect("the variable sub");
    assert_eq!(sub.host_handle.as_deref(), Some("subscriber"));
    assert_eq!(
        sub.value_type.as_ref().and_then(|ty| ty.record_alias()),
        m.host_handle_record(SLOT_INDEX_SRC),
        "the index is held in the record the document imports slot_index by"
    );
    let fields: Vec<(&str, &str)> = sub
        .record_fields
        .iter()
        .map(|f| (f.name.as_str(), f.expr.as_str()))
        .collect();
    assert_eq!(
        fields,
        vec![("slot", "0"), ("generation", "18446744073709551615")]
    );
}

#[test]
fn the_records_a_handle_is_typed_by_are_imported_though_the_text_imports_neither() {
    let m = subscriptions();
    assert_eq!(m.host_handle_record(SLOT_INDEX_SRC), Some("slot_index"));
    assert_eq!(
        m.host_handle_record(HOST_HANDLE_END_SRC),
        Some("handle_end")
    );
}

#[test]
fn an_import_the_text_writes_is_kept_under_its_own_alias() {
    let m = parsed(&document(
        r#"<sce:import kind="event-schema" src="sce:std/host/handle_end.scxml" as="ends"/>"#,
        "",
    ));
    assert_eq!(m.host_handle_record(HOST_HANDLE_END_SRC), Some("ends"));
    assert_eq!(
        m.forge_imports
            .iter()
            .filter(|i| i.src == HOST_HANDLE_END_SRC)
            .count(),
        1,
        "the record is imported once"
    );
}

#[test]
fn a_derived_import_takes_the_next_alias_no_import_holds() {
    let m = parsed(&document(
        r#"<sce:import kind="event-schema" src="slot_index.scxml" as="slot_index"/>"#,
        "",
    ));
    assert_eq!(m.host_handle_record(SLOT_INDEX_SRC), Some("slot_index_2"));
}

#[test]
fn each_end_event_is_an_event_of_the_machine_and_carries_the_end_record() {
    let m = subscriptions();
    for end in [
        "session.released",
        "subscriber.released",
        "subscriber.delivery-ended",
    ] {
        assert!(m.events.contains(end), "{end} is an event of the machine");
        let schema = m
            .imported_event_schemas
            .get(end)
            .unwrap_or_else(|| panic!("{end} carries a record"));
        assert_eq!(schema.event_name, end);
        let fields: Vec<&str> = schema.fields.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(fields, vec!["handle", "how", "scoped"], "{end}");
    }
}

#[test]
fn a_handle_end_names_the_variable_whose_handle_it_ends() {
    let m = subscriptions();
    let unsubscribe = m.states["serving"]
        .transitions
        .iter()
        .find(|t| t.event == "unsubscribe")
        .expect("the unsubscribe transition");
    let action = &unsubscribe.actions[0];
    assert_eq!(
        (action.action_type.as_str(), action.location.as_str()),
        ("sce_handle_end", "sub")
    );
}

/// A lane whose machine keeps no table of host handles refuses a document
/// that declares a kind, by its name, at the generator; Rust and C11 keep one.
#[test]
fn a_lane_whose_machine_keeps_no_table_refuses_a_kind_by_name() {
    use sce_build::forge::error::GenerateError;
    use sce_build::generator::{serves_host_handles, Language};
    let m = subscriptions();
    let templates = templates();
    for (lane, refused) in [
        (
            "go",
            sce_build::generator::generate_go(&m, &templates).err(),
        ),
        (
            "swift",
            sce_build::generator::generate_swift(&m, &templates).err(),
        ),
        (
            "python",
            sce_build::generator::generate_python(&m, &templates).err(),
        ),
    ] {
        match refused {
            Some(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
                detail.contains("keeps no table of host handles")
                    && detail.contains("<sce:host-handle kind=\"session\">"),
                "{lane}: {detail}"
            ),
            other => panic!("{lane} refuses the kind by name, not {other:?}"),
        }
    }
    let serving: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|&language| serves_host_handles(language))
        .collect();
    assert_eq!(serving, vec![Language::Rust, Language::C11]);
}

#[test]
fn a_kind_under_another_data_model_is_refused() {
    let text = document("", "").replace("datamodel=\"sce-static\"", "datamodel=\"ecmascript\"");
    assert_eq!(static_refusal(&text), "<sce:host-handle>");
}

#[test]
fn a_handle_end_under_another_data_model_is_refused() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="ecmascript" initial="s0">
  <state id="s0"><onentry><sce:handle-end handle="sub"/></onentry></state>
</scxml>"#;
    assert_eq!(static_refusal(text), "<sce:handle-end>");
}

#[test]
fn a_handle_variable_with_a_value_of_the_documents_is_refused() {
    let text = document(
        r#"<datamodel><data id="sub" sce:type="handle:subscriber" expr="x"/></datamodel>"#,
        "",
    );
    assert_eq!(static_refusal(&text), "expr=\"x\"");
}

#[test]
fn a_handle_of_a_kind_the_document_does_not_declare_is_refused() {
    let (written, detail) = type_refusal(&document(
        r#"<datamodel><data id="s" sce:type="handle:sesion"/></datamodel>"#,
        "",
    ));
    assert_eq!(written, "handle:sesion");
    assert_eq!(
        detail,
        "the type names a kind of handle this document does not declare; it declares \
         session, subscriber"
    );
}

#[test]
fn an_event_that_ends_two_kinds_is_refused() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <sce:host-handle kind="a" capacity="1" released="gone"/>
  <sce:host-handle kind="b" capacity="1" released="gone"/>
  <state id="s0"/>
</scxml>"#;
    let (written, detail) = type_refusal(text);
    assert_eq!(written, "gone");
    assert!(detail.contains("the kind a"), "{detail}");
}

#[test]
fn a_release_that_is_its_own_delivery_end_is_refused() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <sce:host-handle kind="a" capacity="1" released="gone" delivery-ended="gone"/>
  <state id="s0"/>
</scxml>"#;
    assert_eq!(type_refusal(text).0, "gone");
}

#[test]
fn a_handle_end_of_a_variable_of_no_handle_type_is_refused() {
    let (written, detail) = type_refusal(&document(
        r#"<datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>"#,
        r#"<onentry><sce:handle-end handle="n"/></onentry>"#,
    ));
    assert_eq!(written, "n");
    assert!(detail.contains("the document declares none"), "{detail}");
}

#[test]
fn a_field_of_a_handle_variable_is_never_written() {
    let (written, _) = type_refusal(&document(
        HANDLE,
        r#"<onentry><assign location="sub.slot" expr="1"/></onentry>"#,
    ));
    assert_eq!(written, "sub.slot");
}

#[test]
fn a_handle_of_one_kind_is_never_stored_where_another_kinds_is_held() {
    let (written, detail) = type_refusal(&document(
        r#"<datamodel>
    <data id="sub" sce:type="handle:subscriber"/>
    <data id="ses" sce:type="handle:session"/>
  </datamodel>"#,
        r#"<onentry><assign location="sub" expr="ses"/></onentry>"#,
    ));
    assert_eq!(written, "ses");
    assert_eq!(
        detail,
        "`ses` holds a handle of the kind session, and `sub` one of the kind subscriber"
    );
}

#[test]
fn the_handle_another_kinds_end_names_is_never_stored_in_a_handle_of_this_kind() {
    let (written, detail) = type_refusal(&document(
        HANDLE,
        r#"<transition event="session.released">
      <assign location="sub" expr="_event.data.handle"/>
    </transition>"#,
    ));
    assert_eq!(written, "_event.data.handle");
    assert_eq!(
        detail,
        "the event session.released ends a handle of the kind session, and `sub` holds one \
         of the kind subscriber"
    );
}

#[test]
fn an_end_event_another_schema_types_is_refused() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("released.scxml"),
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="released"
       sce:event-name="session.released">
  <datamodel><data id="why" sce:type="uint8" sce:direction="in"/></datamodel>
</scxml>"#,
    )
    .expect("write the schema");
    let path = dir.path().join("ends.scxml");
    std::fs::write(
        &path,
        document(
            r#"<sce:import kind="event-schema" src="released.scxml" as="released"/>"#,
            "",
        ),
    )
    .expect("write the document");
    let refused = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .expect_err("the end event is typed twice")
        .error;
    match refused {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::HostHandleType { written, .. } => {
                assert_eq!(written, "session.released")
            }
            other => panic!("refused as {other:?}"),
        },
        other => panic!("refused as {other:?}"),
    }
}

/// The templates every generator reads.
fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tools/codegen/templates")
}

/// The templates the Rust machine generator reads, its own lane's.
fn rust_templates() -> PathBuf {
    sce_build::find_template_dir_for(sce_build::generator::Language::Rust)
}

/// The Rust machine keeps the door of its handles: the entries of every kind,
/// a table of each kind holding the tables of the kinds taken in its handles,
/// each posting as its kind; `<sce:handle-end>` ends through the engine; and
/// an end is made by the door alone, so no inject seam makes one.
#[test]
fn the_rust_machine_keeps_a_table_of_each_kind_over_storage_of_its_own() {
    let rust = sce_build::generator::generate(&subscriptions(), &rust_templates(), false)
        .unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    for written in [
        "pub struct SubscriptionsHostHandleStorage {",
        "session: [::sce_rust_runtime::host_handle::HandleEntry; 4],",
        "subscriber: [::sce_rust_runtime::host_handle::HandleEntry; 8],",
        "pub type SubscriptionsSessionTable<'a, I, O>",
        "(SubscriptionsSubscriberTable<'a, I, O>, ()),",
        "::sce_rust_runtime::host_handle::KindSink::new(inbox, 1),",
        "pub struct SubscriptionsHostHandles<",
        "::sce_rust_runtime::host_handle::HostHandleDoor for SubscriptionsHostHandles<'_, I, O>",
        "::sce_rust_runtime::host_handle::HostHandleEnds for SubscriptionsPolicy",
        "fn host_handle_end(",
        "engine.host_handle_end(1, ::sce_rust_runtime::portable::SlotIndex::new(",
    ] {
        assert!(rust.contains(written), "the machine writes {written}");
    }
    for end in [
        "session_released",
        "subscriber_released",
        "subscriber_delivery_ended",
    ] {
        assert!(
            !rust.contains(&format!("fn raise_{end}(")),
            "no inject seam makes {end}"
        );
    }
}

/// A Rust door names each kind's table by the kind in snake case, so two
/// kinds that are one name there are refused by name.
#[test]
fn two_kinds_of_one_name_in_the_rust_door_are_refused() {
    use sce_build::forge::error::GenerateError;
    let m = parsed_from_file(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <sce:host-handle kind="fooBar" capacity="1" released="a.released"/>
  <sce:host-handle kind="foo_bar" capacity="1" released="b.released"/>
  <state id="s0"/>
</scxml>"#,
    );
    match sce_build::generator::generate(&m, &rust_templates(), false) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains(
                "<sce:host-handle kind=\"fooBar\"> and <sce:host-handle kind=\"foo_bar\">"
            ) && detail.contains("`foo_bar`"),
            "{detail}"
        ),
        Err(other) => panic!("the two kinds are refused by name, not {other:?}"),
        Ok(_) => panic!("the two kinds are refused by name, and a door was written"),
    }
}

/// The C11 machine keeps the door of its handles in its own storage: the
/// entries and the table of every kind, each table posting its ends into the
/// inbox as its kind's events and holding the tables of the kinds taken in its
/// handles. The pop loop tells a table of an end it takes, the drain posts what
/// a table held, the run's exit ends what is still held, `<sce:handle-end>`
/// ends through the door, and an end is made by the door alone, so no inject
/// seam makes one.
#[test]
fn the_c11_machine_keeps_a_table_of_each_kind_in_its_own_storage() {
    let out =
        sce_build::generator::generate_c11(&subscriptions(), &templates(), "subscriptions", None)
            .unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    let file = |name: &str| {
        out.files
            .iter()
            .find(|(written, _)| written == name)
            .map(|(_, code)| code.as_str())
            .unwrap_or_else(|| panic!("the output holds {name}"))
    };
    let header = file("subscriptions_sm.h");
    let source = file("subscriptions_sm.c");
    for written in [
        "#include \"sce/host_handle.h\"",
        "#if SCE_MAX_INBOX == 0",
        "sce_host_handle_entry_t session_entries[4];",
        "sce_host_handle_entry_t subscriber_entries[8];",
        "sce_host_handle_table_t *session_scoped[1];",
        "subscriptions_host_handles_t host_handles;",
        "sce_host_handle_table_t *subscriptions_host_handles_subscriber(subscriptions_t *sm);",
        "which the door of host handles posts",
    ] {
        assert!(header.contains(written), "the header writes {written}");
    }
    for written in [
        "door->session_scoped[0] = &door->subscriber_table;",
        "subscriptions_host_handle_post_subscriber, sm,",
        "input->as.event.event = SUBSCRIPTIONS_EVENT_SUBSCRIBER_DELIVERY_ENDED;",
        "(void)subscriptions_wire_subscriber_released(&payload, input->as.event.data,",
        "case SUBSCRIPTIONS_PAYLOAD_SESSION_RELEASED:",
        "sce_host_handle_taken(&sm->host_handles.subscriber_table, &end);",
        "host_handles_taken(sm);",
        "host_handles_flush(sm);",
        "host_handles_end_run(sm);",
        "build_host_handles(sm);",
        "subscriptions_host_handle_end(sm, 1u, sce_slot_index(",
    ] {
        assert!(source.contains(written), "the source writes {written}");
    }
    // The kind that names no delivery-ended posts none.
    let session_post = source
        .split("subscriptions_host_handle_post_session(void *context")
        .nth(1)
        .expect("the source defines the sink of the session table");
    assert!(
        session_post[..session_post.find("\n}").expect("the sink ends")]
            .contains("if (end->event != SCE_HOST_HANDLE_RELEASED) {"),
        "the session table's sink posts its released alone"
    );
    for end in [
        "session_released",
        "subscriber_released",
        "subscriber_delivery_ended",
    ] {
        assert!(
            !header.contains(&format!("subscriptions_raise_{end}_typed(")),
            "no inject seam makes {end}"
        );
    }
}

/// A C11 door names each kind's members and functions by the kind as a C
/// identifier, in lower case, so two kinds that are one identifier there are
/// refused by name, though a Rust door tells them apart.
#[test]
fn two_kinds_of_one_name_in_the_c11_door_are_refused() {
    use sce_build::forge::error::GenerateError;
    let m = parsed_from_file(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <sce:host-handle kind="fooBar" capacity="1" released="a.released"/>
  <sce:host-handle kind="foobar" capacity="1" released="b.released"/>
  <state id="s0"/>
</scxml>"#,
    );
    match sce_build::generator::generate_c11(&m, &templates(), "handles", None) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains(
                "<sce:host-handle kind=\"fooBar\"> and <sce:host-handle kind=\"foobar\">"
            ) && detail.contains("a C11 door")
                && detail.contains("`foobar`"),
            "{detail}"
        ),
        Err(other) => panic!("the two kinds are refused by name, not {other:?}"),
        Ok(_) => panic!("the two kinds are refused by name, and a door was written"),
    }
}
