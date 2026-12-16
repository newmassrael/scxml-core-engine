// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that imports links and dials them (docs/adr/0111, D1, as
//! amended 2026-12-06): the table each kind keeps, the type `link:<alias>`,
//! `<invoke type="sce:link-dial">`, the records the table's events carry, and
//! what a statement may do with a handle.
//!
//! The committed document is
//! `tests/forge/conformance/link_events/link_events_dialer.scxml`, read with
//! its imports. Each refusal is a document of its own, written beside copies
//! of the links it imports, so the refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_dial::table_context;
use sce_build::model::{
    SCXMLModel, LINK_CLOSED_SRC, LINK_DIAL_FAILED_SRC, LINK_OPENED_SRC, SLOT_INDEX_SRC,
};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// The committed document, parsed from its file so its imports resolve.
fn dialer() -> SCXMLModel {
    let path = fixtures().join("link_events_dialer.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The links the committed document imports and the codec they frame by.
const LINKS: &[&str] = &[
    "link_events_dialed.scxml",
    "link_events_datagram.scxml",
    "link_events_frame.scxml",
];

/// A `sce-static` document importing the two committed links as `dialed` and
/// `datagram`, with `peer` a handle of the first and `spare` of the second,
/// whose root carries `root` and whose one state `s0` carries `state`, then a
/// transition that claims each instance the host opens of `dialed`
/// (`validation/link-opened-untaken` refuses a machine with none).
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="dials" initial="s0">
  <sce:import kind="link" src="link_events_dialed.scxml" as="dialed"/>
  <sce:import kind="link" src="link_events_datagram.scxml" as="datagram"/>
  {root}
  <datamodel>
    <data id="peer" sce:type="link:dialed"/>
    <data id="spare" sce:type="link:datagram"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}<transition event="dialed.opened"/></state>
</scxml>"#
    )
}

/// A dial of `dialed` with the id `dial`, whose completion runs `done`.
fn dial(done: &str) -> String {
    format!(
        r#"<invoke type="sce:link-dial" id="dial" sce:link="dialed">
      <param name="locator" expr="'tcp/127.0.0.1:7447'"/>
    </invoke>
    <transition event="done.invoke.dial">{done}</transition>"#
    )
}

/// `text` parsed from a file of its own beside copies of the committed links
/// (`extra` written beside them too), so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in LINKS {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a link");
        std::fs::write(dir.path().join(name), committed).expect("copy a link");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("dials.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// A kind as the model reads it: its alias, the link it imports, the bound of
/// its table, and the events the table posts on the host's open and on a close.
type KindRead<'a> = (&'a str, &'a str, u32, Option<&'a str>, Option<&'a str>);

/// A kind as a lane writes it: its alias, its index, the bound of its table,
/// the events it posts on the host's open and on a close, and its name.
type KindWritten<'a> = (
    &'a str,
    usize,
    u32,
    Option<&'a str>,
    Option<&'a str>,
    &'a str,
);

fn refusal(text: &str) -> ForgeError {
    match read_beside(text, &[]) {
        Ok(_) => panic!("the document is refused"),
        Err(error) => error,
    }
}

/// The `validation/link-dial-invoke` refusal `error` is: what was observed and
/// why it was refused.
fn dial_refusal(error: ForgeError) -> (String, String) {
    match error {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::LinkDialInvoke {
                observed, detail, ..
            } => (observed, detail),
            other => panic!("refused, but not as a dial: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The `scxml/static-datamodel-rule` refusal `text` meets: its construct and
/// its rule.
fn static_refusal(text: &str) -> (String, String) {
    match refusal(text) {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct, rule, ..
            } => (construct, rule),
            other => panic!("refused as something other than a static rule: {other:?}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}"),
    }
}

#[test]
fn each_imported_link_is_a_kind_with_its_table_and_its_events() {
    let m = dialer();
    let kinds: Vec<KindRead<'_>> = m
        .link_kinds
        .iter()
        .map(|kind| {
            (
                kind.alias.as_str(),
                kind.link.as_str(),
                kind.capacity,
                kind.opened.as_deref(),
                kind.closed.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (
                "dialed",
                "link_events_dialed",
                2,
                Some("dialed.opened"),
                Some("dialed.closed")
            ),
            (
                "datagram",
                "link_events_datagram",
                1,
                None,
                Some("datagram.closed")
            ),
        ]
    );
    for posted in ["dialed.opened", "dialed.closed", "datagram.closed"] {
        assert!(
            m.events.contains(posted),
            "{posted} is an event of the machine"
        );
        assert!(m.is_link_table_event(posted), "{posted} is the table's");
    }
    assert!(!m.is_link_table_event("dial"));
}

#[test]
fn each_dial_names_the_kind_it_reaches() {
    let m = dialer();
    let dials: Vec<(&str, &str)> = m
        .link_dials()
        .map(|(info, dial)| (info.base.invoke_id.as_str(), dial.link.as_str()))
        .collect();
    assert_eq!(
        dials,
        vec![
            ("dial", "dialed"),
            ("first", "datagram"),
            ("second", "dialed"),
            ("unheeded", "dialed"),
        ]
    );
    for (event, kind) in [
        ("done.invoke.dial", Some(0)),
        ("done.invoke.first", Some(1)),
        ("dialed.opened", Some(0)),
        ("error.invoke.dial", None),
        ("dialed.closed", None),
    ] {
        assert_eq!(m.link_opened_by(event), kind, "{event}");
    }
    assert!(m.is_link_table_event("error.invoke.unheeded"));
}

#[test]
fn a_handle_variable_holds_the_index_record_and_starts_naming_no_entry() {
    let m = dialer();
    let peer = m
        .variables
        .iter()
        .find(|v| v.id == "peer")
        .expect("the variable peer");
    assert_eq!(peer.link.as_deref(), Some("dialed"));
    assert_eq!(peer.host_handle, None);
    assert_eq!(
        peer.value_type.as_ref().and_then(|ty| ty.record_alias()),
        m.host_handle_record(SLOT_INDEX_SRC),
    );
    let fields: Vec<(&str, &str)> = peer
        .record_fields
        .iter()
        .map(|f| (f.name.as_str(), f.expr.as_str()))
        .collect();
    assert_eq!(
        fields,
        vec![("slot", "0"), ("generation", "18446744073709551615")]
    );
    let held: Vec<(&str, &str)> = m
        .link_variables()
        .map(|(var, alias)| (var.id.as_str(), alias))
        .collect();
    assert_eq!(held, vec![("peer", "dialed"), ("spare", "datagram")]);
}

#[test]
fn each_event_of_the_table_carries_its_record() {
    let m = dialer();
    for (event, src) in [
        ("done.invoke.dial", LINK_OPENED_SRC),
        ("done.invoke.second", LINK_OPENED_SRC),
        ("dialed.opened", LINK_OPENED_SRC),
        ("error.invoke.dial", LINK_DIAL_FAILED_SRC),
        ("error.invoke.unheeded", LINK_DIAL_FAILED_SRC),
        ("dialed.closed", LINK_CLOSED_SRC),
        ("datagram.closed", LINK_CLOSED_SRC),
    ] {
        let record = m
            .host_handle_record(src)
            .and_then(|alias| m.imported_records.get(alias))
            .unwrap_or_else(|| panic!("{src} is imported"));
        let schema = m
            .imported_event_schemas
            .get(event)
            .unwrap_or_else(|| panic!("{event} is typed"));
        assert_eq!(schema.name, record.name, "{event} carries {src}");
        assert_eq!(schema.event_name, event);
    }
}

/// The name of a listener, as a lane is asked it of a document none of whose
/// links names one: it is never asked.
fn no_listener(document: &str) -> String {
    panic!("no link here names a listener, and the name of one of {document} was asked for")
}

/// What a lane names the types of a link by, as it is asked of a document that
/// sends over none: it is never asked.
fn no_send(link: &str) -> String {
    panic!("no document here sends over a link, and the types of {link} were asked for")
}

#[test]
fn a_lane_writes_each_link_by_its_name_and_each_dial_by_its_link() {
    let m = dialer();
    let table = table_context(
        &m,
        "Rust",
        &[],
        |alias| format!("Link{}", alias.len()),
        no_listener,
        no_send,
    )
    .expect("two links named apart")
    .expect("the document imports links");
    let kinds: Vec<KindWritten<'_>> = table
        .kinds
        .iter()
        .map(|kind| {
            (
                kind.alias.as_str(),
                kind.index,
                kind.capacity,
                kind.opened.as_deref(),
                kind.closed.as_deref(),
                kind.name.as_str(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (
                "dialed",
                0,
                2,
                Some("dialed.opened"),
                Some("dialed.closed"),
                "Link6"
            ),
            ("datagram", 1, 1, None, Some("datagram.closed"), "Link8"),
        ]
    );
    let dials: Vec<(&str, usize)> = table
        .dials
        .iter()
        .map(|dial| (dial.id.as_str(), dial.kind))
        .collect();
    assert_eq!(
        dials,
        vec![("dial", 0), ("first", 1), ("second", 0), ("unheeded", 0)]
    );
}

#[test]
fn two_links_a_lane_names_alike_are_refused() {
    let m = dialer();
    match table_context(
        &m,
        "Rust",
        &[],
        |_| "Same".to_string(),
        no_listener,
        no_send,
    ) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => {
            assert!(
                detail.contains("as=\"dialed\"") && detail.contains("as=\"datagram\""),
                "the refusal names both links: {detail}"
            );
            assert!(detail.contains("names both links Same"), "{detail}");
        }
        Err(other) => panic!("refused as something other than unsupported: {other:?}"),
        Ok(_) => panic!("two links named alike are refused"),
    }
}

#[test]
fn a_document_that_imports_no_link_imports_none_of_its_records() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  <state id="s0"/>
</scxml>"#;
    let m = read_beside(text, &[]).unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    assert!(m.link_kinds.is_empty());
    assert_eq!(m.host_handle_record(LINK_OPENED_SRC), None);
    assert!(table_context(
        &m,
        "Rust",
        &[],
        |alias| alias.to_string(),
        no_listener,
        no_send
    )
    .expect("no link to name")
    .is_none());
}

#[test]
fn a_dial_of_a_link_the_document_does_not_import_is_refused() {
    let state = dial("").replace("sce:link=\"dialed\"", "sce:link=\"dialled\"");
    let (observed, detail) = dial_refusal(refusal(&document("", &state)));
    assert_eq!(observed, "dialled");
    assert!(detail.contains("it imports dialed, datagram"), "{detail}");
}

#[test]
fn a_link_named_on_an_invoke_of_another_type_is_refused() {
    let state = r#"<invoke type="http://www.w3.org/TR/scxml/" id="dial" sce:link="dialed"/>"#;
    let (observed, detail) = dial_refusal(refusal(&document("", state)));
    assert_eq!(observed, "dialed");
    assert!(detail.contains("write type=\"sce:link-dial\""), "{detail}");
}

#[test]
fn a_dial_that_names_no_link_is_refused() {
    let state = dial("").replace(" sce:link=\"dialed\"", "");
    let (observed, _) = dial_refusal(refusal(&document("", &state)));
    assert_eq!(observed, "sce:link-dial");
}

#[test]
fn a_dial_with_no_id_is_refused() {
    let state = dial("").replace(" id=\"dial\"", "");
    let (_, detail) = dial_refusal(refusal(&document("", &state)));
    assert!(detail.contains("error.invoke.<id>"), "{detail}");
}

#[test]
fn a_dial_that_hands_no_locator_or_two_is_refused() {
    let none = dial("").replace("name=\"locator\"", "name=\"where\"");
    let (_, detail) = dial_refusal(refusal(&document("", &none)));
    assert!(detail.contains("handed none"), "{detail}");
    let locator = r#"<param name="locator" expr="'tcp/127.0.0.1:7447'"/>"#;
    let two = dial("").replace(locator, &format!("{locator}{locator}"));
    let (observed, detail) = dial_refusal(refusal(&document("", &two)));
    assert_eq!(observed, "locator");
    assert!(detail.contains("handed two"), "{detail}");
}

#[test]
fn a_dial_that_writes_what_a_dial_is_not_is_refused() {
    for (written, observed) in [
        (r#" src="peer.scxml""#, "src"),
        (r#" autoforward="true""#, "autoforward"),
        (r#" sce:result="answer""#, "sce:result"),
    ] {
        let state = dial("").replace(" sce:link=", &format!("{written} sce:link="));
        let (seen, _) = dial_refusal(refusal(&document("", &state)));
        assert_eq!(seen, observed, "{written}");
    }
    let finalize = dial("").replace("</invoke>", "<finalize/></invoke>");
    let (observed, _) = dial_refusal(refusal(&document("", &finalize)));
    assert_eq!(observed, "finalize");
}

#[test]
fn a_dials_completion_is_stored_in_a_handle_of_its_link() {
    let text = document(
        "",
        &dial(r#"<assign location="peer" expr="_event.data.link"/>"#),
    );
    let m = read_beside(&text, &[]).unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    assert_eq!(m.link_dials().count(), 1);
}

#[test]
fn a_dials_completion_stored_in_a_handle_of_another_link_is_refused() {
    let text = document(
        "",
        &dial(r#"<assign location="spare" expr="_event.data.link"/>"#),
    );
    let (construct, rule) = static_refusal(&text);
    assert_eq!(construct, "<assign location=\"spare\">");
    assert!(
        rule.contains("carries a handle of the link dialed"),
        "{rule}"
    );
}

#[test]
fn a_dials_completion_stored_where_no_handle_is_held_is_refused() {
    let text = document(
        "",
        &dial(r#"<assign location="count" expr="_event.data.link"/>"#),
    );
    let (construct, rule) = static_refusal(&text);
    assert_eq!(construct, "<assign location=\"count\">");
    assert!(rule.contains("link:dialed"), "{rule}");
}

#[test]
fn a_handle_copied_from_a_handle_of_another_link_is_refused() {
    let state = r#"<transition event="go"><assign location="peer" expr="spare"/></transition>"#;
    let (_, rule) = static_refusal(&document("", state));
    assert!(rule.contains("the link datagram"), "{rule}");
}

#[test]
fn a_handle_written_from_anything_but_a_handle_is_refused() {
    let state = r#"<transition event="go"><assign location="peer" expr="count"/></transition>"#;
    let (_, rule) = static_refusal(&document("", state));
    assert!(rule.contains("mints every handle"), "{rule}");
}

#[test]
fn a_field_of_a_handle_variable_is_never_written() {
    let state = r#"<transition event="go"><assign location="peer.slot" expr="1"/></transition>"#;
    let (construct, _) = static_refusal(&document("", state));
    assert_eq!(construct, "<assign location=\"peer.slot\">");
}

#[test]
fn a_handle_of_a_link_the_document_does_not_import_is_refused() {
    let text = document("", "").replace("link:datagram", "link:stream");
    let (_, rule) = static_refusal(&text);
    assert!(rule.contains("stream"), "{rule}");
}

#[test]
fn a_link_under_another_data_model_is_refused() {
    let text = document("", "")
        .replace("datamodel=\"sce-static\"", "datamodel=\"ecmascript\"")
        .replace(" sce:type=\"link:dialed\"", "")
        .replace(" sce:type=\"link:datagram\"", "")
        .replace(" sce:type=\"uint32\"", "");
    let (construct, _) = static_refusal(&text);
    assert_eq!(construct, "<sce:import kind=\"link\" as=\"dialed\">");
}

#[test]
fn a_link_that_declares_no_table_is_refused() {
    let committed =
        std::fs::read_to_string(fixtures().join("link_events_datagram.scxml")).expect("read");
    let unbounded = committed.replace("  <sce:instances capacity=\"1\"/>\n", "");
    assert_ne!(unbounded, committed, "the copy drops the bound");
    let text = document("", "").replace("link_events_datagram.scxml", "unbounded.scxml");
    match read_beside(&text, &[("unbounded.scxml", &unbounded)]) {
        Err(ForgeError::Validation(refused)) => match *refused {
            ValidationError::MissingElement { element, .. } => {
                assert_eq!(element, "sce:instances")
            }
            other => panic!("refused, but not for the bound: {other:?}"),
        },
        other => panic!("a link with no bound is refused, not {other:?}"),
    }
}

#[test]
fn an_event_two_kinds_post_is_refused() {
    let committed =
        std::fs::read_to_string(fixtures().join("link_events_datagram.scxml")).expect("read");
    let twin = committed.replace("datagram.closed", "dialed.closed");
    let text = document("", "").replace("link_events_datagram.scxml", "twin.scxml");
    match read_beside(&text, &[("twin.scxml", &twin)]) {
        Err(ForgeError::Validation(refused)) => match *refused {
            ValidationError::DuplicateId { id, .. } => assert_eq!(id, "dialed.closed"),
            other => panic!("refused, but not for the event: {other:?}"),
        },
        other => panic!("an event two kinds post is refused, not {other:?}"),
    }
}

/// The templates every generator reads.
fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tools/codegen/templates")
}

/// A lane whose machine keeps no table of a link's instances refuses a
/// document that imports a link, by its alias, at the generator; Rust, C++ and
/// C11 keep one (docs/adr/0233, D4).
#[test]
fn a_lane_whose_machine_keeps_no_link_table_refuses_the_import_by_name() {
    use sce_build::forge::error::GenerateError;
    use sce_build::generator::{serves_links, Language};
    let m = dialer();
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
                detail.contains("keeps no such table")
                    && detail.contains("<sce:import kind=\"link\" as=\"dialed\">"),
                "{lane}: {detail}"
            ),
            other => panic!("{lane} refuses the link by name, not {other:?}"),
        }
    }
    let serving: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|&language| serves_links(language))
        .collect();
    assert_eq!(serving, vec![Language::Rust, Language::Cpp, Language::C11]);
}

/// A lane that keeps the table refuses a dial no entry point declared served,
/// by its id: written as it stands, the machine would start no dial and hand
/// its dialer nothing. Declaring the host surfaces, with nothing of the host's
/// own, serves every dial the document asks for.
#[test]
fn a_dial_the_host_surfaces_do_not_serve_is_refused_by_its_id() {
    use sce_build::forge::error::GenerateError;
    let mut m = dialer();
    let templates = templates();
    for (lane, refused) in [
        (
            "rust",
            sce_build::generator::generate(&m, &templates, false).err(),
        ),
        (
            "c11",
            sce_build::generator::generate_c11(&m, &templates, "link_events_dialer", None).err(),
        ),
    ] {
        match refused {
            Some(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
                detail.contains("id=\"dial\"") && detail.contains("a dial no host serves"),
                "{lane}: {detail}"
            ),
            other => panic!("{lane} refuses the dial no host serves, not {other:?}"),
        }
    }
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let served: Vec<(&str, bool)> = m
        .link_dials()
        .map(|(info, _)| (info.base.invoke_id.as_str(), info.host_served))
        .collect();
    assert_eq!(
        served,
        vec![
            ("dial", true),
            ("first", true),
            ("second", true),
            ("unheeded", true)
        ]
    );
}
