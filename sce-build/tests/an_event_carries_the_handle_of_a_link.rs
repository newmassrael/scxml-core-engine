// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An event that carries the handle of a link (docs/adr/0111, amendment of
//! 2026-12-14): a field of an event schema typed `link:<alias>` holds a handle
//! of the link the schema imports as `alias`, held as the record
//! `sce:std/collection/slot_index.scxml`. A statechart that imports the schema
//! and the same link reads the field as a place a handle is read from: the
//! instance a send over the link names, a variable of the link's handle type,
//! and the `<param>` a send of the event gives the field by.
//!
//! The committed documents are
//! `tests/forge/conformance/link_events/link_events_keepalive.scxml`, the link
//! it imports, `link_events_kept.scxml`, and the schema of its timer,
//! `link_events_keepalive_due.scxml`. Each refusal is a document of its own,
//! written beside copies of them, so the refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use sce_build::forge::link_handle::WHOLE_FIELD_RULE;
use sce_build::forge::model::{ForgeDocument, ForgeKind};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::pseudo::render;
use sce_build::forge::unpseudo;
use sce_build::forge::value_type::ValueType;
use sce_build::model::{Action, SCXMLModel, SLOT_INDEX_SRC};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;
use sce_build::DocumentLabel;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The committed machine that keeps each instance of its link alive, parsed
/// from its file so its imports resolve.
fn keepalive() -> SCXMLModel {
    let path = fixtures().join("link_events_keepalive.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The documents a document here imports, and what they read.
const BESIDE: &[&str] = &[
    "link_events_kept.scxml",
    "link_events_frame.scxml",
    "link_events_keepalive_due.scxml",
    "link_events_spoken.scxml",
    "link_events_query.scxml",
];

/// A `sce-static` document that imports the committed link as `kept` and the
/// committed schema of its timer as `Due`, with a handle variable `peer` and
/// a `uint32` `count`, whose root carries `root` and whose one state `s0`
/// carries `state`, then the transitions that claim each instance the host
/// opens and take each request.
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="keeper" initial="s0">
  <sce:import kind="link" src="link_events_kept.scxml" as="kept"/>
  <sce:import kind="event-schema" src="link_events_keepalive_due.scxml" as="Due"/>
  {root}
  <datamodel>
    <data id="peer" sce:type="link:kept"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}<transition event="kept.opened"/><transition event="kept.request"/></state>
</scxml>"#
    )
}

/// `content` as the content of a transition `s0` takes on `events`.
fn on(events: &str, content: &str) -> String {
    format!(r#"<transition event="{events}">{content}</transition>"#)
}

/// A send of the timer, whose start tag carries `attributes` beside its event
/// and whose children are `children`.
fn due(attributes: &str, children: &str) -> String {
    format!(r#"<send event="keepalive.due" {attributes}>{children}</send>"#)
}

/// `text` parsed from a file of its own beside copies of the committed
/// documents, so its imports resolve.
fn read_beside(text: &str) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    let path = dir.path().join("keeper.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// What a refusal of the static data model says: the construct, the rule and
/// what the document wrote.
struct Rule {
    construct: String,
    rule: String,
    observed: String,
}

/// The `scxml/static-datamodel-rule` the document `text` is refused by.
fn refused_text(text: &str) -> Rule {
    let error = match read_beside(text) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(error) => error,
    };
    match error {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct,
                rule,
                observed,
                ..
            } => Rule {
                construct,
                rule,
                observed: observed.unwrap_or_default(),
            },
            other => panic!("refused as something other than a static rule: {other:?}"),
        },
        other => panic!("refused by something other than the static data model: {other:?}"),
    }
}

/// The rule the document whose state carries `state` is refused by.
fn refused(state: &str) -> Rule {
    refused_text(&document("", state))
}

/// Every action of `m` of the type `action_type`, in the order the document
/// writes them.
fn actions<'m>(m: &'m SCXMLModel, action_type: &str) -> Vec<&'m Action> {
    let mut found = Vec::new();
    for block in m.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == action_type {
                    found.push(action);
                }
            });
        }
    }
    found
}

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// An event schema whose root holds `declarations` and whose one field is
/// `link` of the type `written`.
fn schema(declarations: &str, written: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe" sce:event-name="probe.due">
{declarations}
  <datamodel>
    <data id="link" sce:type="{written}" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// The import of the committed link a schema here writes.
const IMPORTS_KEPT: &str = r#"  <sce:import kind="link" src="link_events_kept.scxml" as="kept"/>"#;

/// The rule the schema `text` is refused by on the attribute it names, with
/// the attribute and its value.
fn schema_refused(text: &str) -> (String, String, String) {
    let error: Located<ForgeError> = match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("the schema is refused:\n{text}"),
        Err(error) => error,
    };
    match error.error {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::AttributeRuleViolated {
                attr, value, rule, ..
            } => (attr, value, rule),
            other => panic!("refused by something other than an attribute's rule: {other:?}"),
        },
        other => panic!("refused by something other than an attribute's rule: {other:?}"),
    }
}

/// A field typed `link:<alias>` holds the record of a handle under the alias
/// the schema holds it by, which a schema that imports a link and not the
/// record holds as `slot_index`, an import its text does not write. Red if the
/// parser reads the type as any other, drops the alias, or does not derive the
/// record's import.
#[test]
fn a_schema_field_of_a_link_s_handle_type_holds_the_record_of_a_handle() {
    let text = schema(IMPORTS_KEPT, "link:kept");
    let parsed = parse_forge_with_imports(&text, LABEL)
        .unwrap_or_else(|e| panic!("the schema parses: {e:?}"))
        .expect("a forge document");
    let ForgeDocument::EventSchema(model) = &parsed.document else {
        panic!("an event schema");
    };
    let field = &model.fields[0];
    assert_eq!(field.link.as_deref(), Some("kept"));
    assert_eq!(
        field.sce_type,
        ValueType::Record {
            alias: "slot_index".to_string()
        }
    );
    assert!(
        parsed
            .imports
            .iter()
            .any(|import| import.kind == ForgeKind::EventSchema
                && import.src == SLOT_INDEX_SRC
                && import.alias == "slot_index"),
        "the record of a handle is imported: {:?}",
        parsed.imports
    );
}

/// A schema that imports the record of a handle itself holds its link field
/// in it, under the alias it writes. Red if the field's record is named
/// `slot_index` whatever the schema imports.
#[test]
fn a_schema_that_imports_the_record_of_a_handle_holds_its_field_by_its_own_alias() {
    let text = schema(
        &format!(
            r#"{IMPORTS_KEPT}
  <sce:import kind="event-schema" src="{SLOT_INDEX_SRC}" as="Handle"/>"#
        ),
        "link:kept",
    );
    let parsed = parse_forge_with_imports(&text, LABEL)
        .unwrap_or_else(|e| panic!("the schema parses: {e:?}"))
        .expect("a forge document");
    let ForgeDocument::EventSchema(model) = &parsed.document else {
        panic!("an event schema");
    };
    assert_eq!(
        model.fields[0].sce_type,
        ValueType::Record {
            alias: "Handle".to_string()
        }
    );
    assert_eq!(
        parsed
            .imports
            .iter()
            .filter(|import| import.src == SLOT_INDEX_SRC)
            .count(),
        1,
        "no second import of the record is derived"
    );
}

/// `link:<alias>` names a link the schema imports: an alias it does not is
/// refused on the field's type, naming the links it does. Red if the parser
/// takes the alias on trust.
#[test]
fn a_handle_of_a_link_the_schema_does_not_import_is_refused() {
    let (attr, value, rule) = schema_refused(&schema(IMPORTS_KEPT, "link:nowhere"));
    assert_eq!(attr, "sce:type");
    assert_eq!(value, "link:nowhere");
    assert!(rule.contains("'nowhere' names none"), "{rule}");
    assert!(rule.contains("it imports kept"), "{rule}");
}

/// A handle is a whole field's type: one inside an optional or a list is
/// refused on the field's type by the rule that says why. Red if the parser
/// reads `link:` only where it begins the type.
#[test]
fn a_handle_inside_another_type_is_refused() {
    for written in ["optional<link:kept>", "list<link:kept>[2]"] {
        let text = schema(
            IMPORTS_KEPT,
            &written.replace('<', "&lt;").replace('>', "&gt;"),
        );
        let (attr, value, rule) = schema_refused(&text);
        assert_eq!(attr, "sce:type");
        assert_eq!(value, written);
        assert_eq!(rule, WHOLE_FIELD_RULE);
    }
}

/// A field of a link's handle type says nothing a handle has no use for: a
/// bound or a quantity is refused on its attribute. Red if the parser lets the
/// attribute through.
#[test]
fn a_handle_field_that_says_a_bound_or_a_quantity_is_refused() {
    for (attribute, named) in [
        (r#"sce:max-size="4""#, "sce:max-size"),
        (r#"sce:quantity="m""#, "sce:quantity"),
    ] {
        let text = schema(IMPORTS_KEPT, "link:kept").replace(
            r#"sce:direction="in"/>"#,
            &format!(r#"sce:direction="in" {attribute}/>"#),
        );
        let (attr, _, rule) = schema_refused(&text);
        assert_eq!(attr, named);
        assert!(
            rule.contains("holds a handle the machine's link table minted"),
            "{rule}"
        );
    }
}

/// A rendering writes a field of a link's handle type as its type is written,
/// `link:<alias>`, and the reader reads it back as the same field. Red if the
/// renderer writes the record the handle is held in, or the reader drops the
/// alias.
#[test]
fn a_rendering_writes_a_handle_field_by_its_link_and_reads_it_back() {
    let document = parse_forge_with_imports(&schema(IMPORTS_KEPT, "link:kept"), LABEL)
        .unwrap_or_else(|e| panic!("the schema parses: {e:?}"))
        .expect("a forge document")
        .document;
    let rendered = render(&document).expect("the schema renders");
    assert!(rendered.contains("link: link:kept"), "{rendered}");
    let read_back = unpseudo::parse(&rendered).expect("the rendering reads back");
    assert_eq!(
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        unpseudo::ir_for_comparison(&document).expect("a model serialises")
    );
}

/// The committed machine binds the field `link` of its timer to the link it
/// imports, so the timer's `_event.data.link` names the instance its send
/// over the link sends to. Red if the schema's link fields are not bound
/// where the imports resolve, or a send's targetexpr reads only a table's
/// events.
#[test]
fn the_timer_of_the_committed_machine_carries_a_handle_of_its_link() {
    let m = keepalive();
    assert_eq!(
        m.link_fields.get("keepalive.due"),
        Some(&vec![("link".to_string(), 0)])
    );
    let sends = actions(&m, sce_build::forge::link_send::ACTION_TYPE);
    assert_eq!(sends.len(), 1, "one send over the link");
    assert_eq!(sends[0].targetexpr, "_event.data.link");
    assert_eq!(sends[0].link_send, Some(0), "bound to the link kept");
}

/// The handle a timer carries is stored only in a variable of its link's
/// handle type, as a table event's is. Red if the rule of an `<assign>` reads
/// the handles of a table's events alone.
#[test]
fn a_handle_a_timer_carries_is_stored_only_in_a_handle_variable() {
    let rule = refused(&on(
        "keepalive.due",
        r#"<assign location="count" expr="_event.data.link"/>"#,
    ));
    assert_eq!(rule.construct, r#"<assign location="count">"#);
    assert_eq!(rule.observed, "count");
    assert!(
        rule.rule
            .contains("the event keepalive.due carries a handle of the link kept"),
        "{}",
        rule.rule
    );
}

/// A transition taken on a timer and on a request of the same link reads one
/// handle of that link in `_event.data.link`, which a send over the link names
/// whole. Red if the binding reads the handle of a schema's event and of a
/// table's event as two links.
#[test]
fn a_timer_and_a_row_of_the_same_link_name_one_handle_place() {
    let text = document(
        "",
        &on(
            "keepalive.due kept.request",
            r#"<send type="sce:link" targetexpr="_event.data.link" event="kept.ping.send"><param name="msg_id" expr="9"/><param name="payload_len" expr="0"/></send>"#,
        ),
    );
    let m = read_beside(&text).unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let sends = actions(&m, sce_build::forge::link_send::ACTION_TYPE);
    assert_eq!(sends[0].link_send, Some(0));
}

/// A send of the timer gives its handle from a place that holds one of the
/// same link: a handle variable or a field of the event the transition takes.
/// A number, and the handle of another link, are refused at the send. Red if
/// the `<param>` of a link field is read as any other value.
#[test]
fn the_timer_is_given_its_handle_from_a_place_that_holds_one() {
    for given in ["_event.data.link", "peer"] {
        let accepted = document(
            "",
            &on(
                "kept.opened",
                &due(
                    r#"delay="60s""#,
                    &format!(r#"<param name="link" expr="{given}"/>"#),
                ),
            ),
        );
        read_beside(&accepted)
            .unwrap_or_else(|e| panic!("the document giving {given} parses: {e:?}"));
    }

    let rule = refused(&on(
        "kept.opened",
        &due(r#"delay="60s""#, r#"<param name="link" expr="count"/>"#),
    ));
    assert_eq!(rule.construct, r#"<send event="keepalive.due">"#);
    assert_eq!(rule.observed, "count");
    assert!(
        rule.rule.contains("and `count` is neither"),
        "{}",
        rule.rule
    );

    let other = document(
        r#"<sce:import kind="link" src="link_events_spoken.scxml" as="spoken"/>"#,
        &format!(
            r#"{}<transition event="spoken.opened"/><transition event="spoken.frame"/>"#,
            on(
                "spoken.opened",
                &due(
                    r#"delay="60s""#,
                    r#"<param name="link" expr="_event.data.link"/>"#
                ),
            )
        ),
    );
    let rule = refused_text(&other);
    assert_eq!(rule.observed, "_event.data.link");
    assert!(
        rule.rule.contains(
            "names a handle of the link spoken, and the field link holds one of the link kept"
        ),
        "{}",
        rule.rule
    );
}

/// A send of the timer gives its handle by a `<param>`, and to the machine
/// itself: one that gives none and one sent to another session are each
/// refused. Red if a send of the event is judged as a send of any other.
#[test]
fn a_send_of_the_timer_is_to_the_machine_itself_by_its_params() {
    // A handle is a field every delivery carries, so a send that gives none is
    // refused by the rule of every such field.
    let without = document("", &on("kept.opened", &due(r#"delay="60s""#, "")));
    match read_beside(&without) {
        Err(ForgeError::Validation(refused)) => match *refused {
            ValidationError::EventPayloadFieldMissing {
                event_name, fields, ..
            } => assert_eq!(
                (event_name.as_str(), fields.as_slice()),
                ("keepalive.due", ["link".to_string()].as_slice())
            ),
            other => panic!("refused as something other than the field left out: {other:?}"),
        },
        Err(other) => panic!("refused as something other than the field left out: {other:?}"),
        Ok(_) => panic!("the document is refused:\n{without}"),
    }

    let rule = refused(&on(
        "kept.opened",
        &due(
            r##"target="#_parent""##,
            r#"<param name="link" expr="_event.data.link"/>"#,
        ),
    ));
    assert_eq!(rule.observed, "#_parent");
    assert!(
        rule.rule.contains("a send of it is to the machine itself"),
        "{}",
        rule.rule
    );
}

/// A statechart that imports the schema and not its link is refused at its
/// import of the schema, naming the links it does import. Red if the binding
/// skips a field whose link the machine keeps no table of.
#[test]
fn a_schema_whose_link_the_machine_does_not_import_is_refused() {
    let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="keeper" initial="s0">
  <sce:import kind="link" src="link_events_spoken.scxml" as="spoken"/>
  <sce:import kind="event-schema" src="link_events_keepalive_due.scxml" as="Due"/>
  <state id="s0"><transition event="spoken.opened"/><transition event="spoken.frame"/></state>
</scxml>"#;
    let rule = refused_text(text);
    assert_eq!(
        rule.construct,
        r#"<sce:import kind="event-schema" as="Due">"#
    );
    assert_eq!(rule.observed, "link:kept");
    assert!(rule.rule.contains("it imports spoken"), "{}", rule.rule);
}

/// The committed machine is written by the Rust lane and the C11 lane, each
/// send over the link naming the instance by the handle the timer carries.
/// Red if a lane refuses a schema field of a link's handle type, or reads the
/// handle by anything but its two fields.
#[test]
fn both_lanes_write_the_committed_machine() {
    let rust = rust_of(keepalive()).unwrap_or_else(|e| panic!("the Rust lane writes it: {e}"));
    assert!(
        rust.contains("SlotIndex::new("),
        "the Rust machine names the instance"
    );
    let c11 = c11_of(keepalive()).unwrap_or_else(|e| panic!("the C11 lane writes it: {e}"));
    assert!(
        c11.contains("sce_slot_index("),
        "the C11 machine names the instance"
    );
}

/// The statechart `m`, as the Rust lane writes it, or its refusal.
fn rust_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    sce_build::generator::generate(
        &m,
        &sce_build::find_template_dir_for(sce_build::generator::Language::Rust),
        false,
    )
    .map_err(Box::new)
}

/// The statechart `m`, as the C11 lane writes it from the tree of every
/// lane's templates, its header and its source one after the other, or its
/// refusal.
fn c11_of(mut m: SCXMLModel) -> Result<String, Box<GenerateError>> {
    sce_build::host_processor_analyzer::declare_host_surfaces(&mut m, &[], &[])
        .expect("nothing of the host's own is declared");
    let stem = m.name.clone();
    let output = sce_build::generator::generate_c11(
        &m,
        &repository().join("tools/codegen/templates"),
        &stem,
        None,
    )?;
    Ok(output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}
