// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A link that names its listeners (docs/adr/0111, D1, as amended
//! 2026-12-08): `<sce:listeners>` gives a name to each endpoint the host
//! accepts instances of the link on. A deployment binds each name to its
//! endpoint, the host's accept of an instance names the one it came in on,
//! and the event `<sce:opened>` names carries it as `listener`, a value of an
//! enum of the link's own, after the fields of `sce:std/link/opened.scxml`.
//! An instance the machine dialed came in on none: a dial's completion
//! carries the standard record alone, so it has no `listener` to read.
//!
//! The committed documents are `link_events_served.scxml` and the machine
//! that imports it, `link_events_server.scxml`, of
//! `tests/forge/conformance/link_events`. Each refusal is a document of its
//! own, so the refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_rows::{
    is_listener_name, judge_listeners, listener_alias, listener_enum, row_alias, ListenersRefused,
    LISTENERS_MAX, LISTENER_FIELD,
};
use sce_build::forge::model::{EnumRef, ForgeDocument, LinkModel, SceType};
use sce_build::forge::parser::parse_forge;
use sce_build::forge::value_type::ValueType;
use sce_build::model::{SCXMLModel, LINK_OPENED_SRC};
use sce_build::parser::SCXMLParser;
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

/// The event the committed link's open is posted as.
const OPENED: &str = "served.opened";

/// The names the committed link gives its listeners, in its order.
const LISTENERS: [&str; 2] = ["current", "legacy"];

/// A link of the class `tcp` named `served`, with `extra` among its children.
fn link(extra: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="served" version="1.0">
  <sce:import as="frame" src="frame.scxml" kind="codec"/>
  <sce:link-class>tcp</sce:link-class>
  <sce:framer ref="frame"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:instances capacity="2"/>
{extra}</scxml>
"##
    )
}

/// A link that names the event its host's open posts, and `listeners`.
fn listened(listeners: &str) -> String {
    link(&format!(
        "  <sce:opened event=\"served.opened\"/>\n  {listeners}\n"
    ))
}

/// `<sce:listeners>` naming each of `names`.
fn naming(names: &[&str]) -> String {
    let each: String = names
        .iter()
        .map(|name| format!("<sce:listener name=\"{name}\"/>"))
        .collect();
    format!("<sce:listeners>{each}</sce:listeners>")
}

fn parse(text: &str) -> Result<LinkModel, ForgeError> {
    match parse_forge(text, DocumentLabel::symmetric("served")) {
        Ok(Some(ForgeDocument::Link(link))) => Ok(link),
        Ok(other) => panic!("the document is read as a link: {other:?}"),
        Err(located) => Err(located.error),
    }
}

/// The `validation/attribute-rule-violated` refusal of the link `text`: the
/// element, what of it breaks the rule, and the value written.
fn rule_broken(text: &str) -> (String, String, String) {
    match parse(text) {
        Err(ForgeError::Validation(refused)) => match *refused {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                ..
            } => (element, attr, value),
            other => panic!("refused, but not for a rule: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(link) => panic!("the link is refused: {:?}", link.instances),
    }
}

/// The `validation/duplicate-id` refusal `error` is: what is named twice, and
/// the name.
fn named_twice(error: ForgeError) -> (String, String) {
    match error {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::DuplicateId { what, id, .. } => (what, id),
            other => panic!("refused, but not for a name taken twice: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The names of the committed link `file`.
fn committed_listeners(file: &str) -> Vec<String> {
    let text = std::fs::read_to_string(fixtures().join(file)).expect("read the link");
    let name = file.trim_end_matches(".scxml");
    match parse_forge(&text, DocumentLabel::symmetric(name)) {
        Ok(Some(ForgeDocument::Link(link))) => link.instances.listeners,
        other => panic!("{file} parses as a link: {other:?}"),
    }
}

/// A link's listeners are read in the order it declares them, which is the
/// order of the enum a listener is a value of; a link that declares none has
/// none. Red if `parse_link_listeners` stops reading them or reorders them.
#[test]
fn a_link_reads_the_listeners_it_names_in_their_order() {
    assert_eq!(committed_listeners("link_events_served.scxml"), LISTENERS);
    assert_eq!(
        committed_listeners("stream_header_link.scxml"),
        ["primary", "secondary"]
    );
    assert!(committed_listeners("link_events_dialed.scxml").is_empty());
    let read = parse(&listened(&naming(&["b", "a", "c"]))).expect("the link parses");
    assert_eq!(read.instances.listeners, ["b", "a", "c"]);
    assert!(!read.instances.is_empty());
}

/// A name is an ASCII letter, then letters, digits and underscores: what a
/// statechart's expression writes as a variant and a deployment as a key.
/// Red if `is_listener_name` admits a name that starts with no letter, or
/// one that holds another character.
#[test]
fn a_listener_s_name_is_a_letter_then_letters_digits_and_underscores() {
    for name in ["a", "Z9", "fast_path", "port13400"] {
        assert!(is_listener_name(name), "{name}");
    }
    for name in ["", "_x", "9a", "a-b", "a.b", "a b"] {
        assert!(!is_listener_name(name), "{name}");
    }
}

/// The names are held to the enum in one pass, and the first name that breaks
/// a rule is the one refused, by its position. Red if a rule of
/// `judge_listeners` is dropped, or one is judged before another that an
/// earlier name breaks.
#[test]
fn the_names_are_judged_in_their_order() {
    let names =
        |names: &[&str]| -> Vec<String> { names.iter().map(|n| (*n).to_string()).collect() };
    assert_eq!(judge_listeners(&names(&LISTENERS)), Ok(()));
    assert_eq!(judge_listeners(&[]), Err(ListenersRefused::Empty));
    assert_eq!(
        judge_listeners(&names(&["a", "1b"])),
        Err(ListenersRefused::NotAName { at: 1 })
    );
    assert_eq!(
        judge_listeners(&names(&["a", "b", "a"])),
        Err(ListenersRefused::Twice { at: 2 })
    );
    assert_eq!(
        judge_listeners(&names(&["fast_path", "x", "fastPath"])),
        Err(ListenersRefused::Alike { first: 0, at: 2 })
    );
    assert_eq!(
        judge_listeners(&names(&["a", "a", "1b"])),
        Err(ListenersRefused::Twice { at: 1 }),
        "the earlier name is the one refused"
    );
    let many = |count: usize| -> Vec<String> { (0..count).map(|n| format!("n{n}")).collect() };
    assert_eq!(judge_listeners(&many(LISTENERS_MAX)), Ok(()));
    assert_eq!(
        judge_listeners(&many(LISTENERS_MAX + 1)),
        Err(ListenersRefused::TooMany)
    );
}

/// `<sce:listeners>` names one listener at least: a list of none says what no
/// list says, and its link's open would carry a value of an enum of no
/// variant. Red if the count is no longer judged.
#[test]
fn a_list_of_no_listener_is_refused() {
    let (element, attr, value) = rule_broken(&listened("<sce:listeners/>"));
    assert_eq!(element, "<sce:listeners>");
    assert_eq!(attr, "<sce:listener> count 0");
    assert_eq!(value, "");
}

/// A listener is a value of a `uint8`, so a link names 256 at most. Red if
/// the bound is dropped, which leaves a listener no value.
#[test]
fn more_listeners_than_a_listener_has_values_are_refused() {
    let names: Vec<String> = (0..=LISTENERS_MAX).map(|n| format!("n{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (element, attr, _) = rule_broken(&listened(&naming(&names)));
    assert_eq!(element, "<sce:listeners>");
    assert_eq!(attr, format!("<sce:listener> count {}", LISTENERS_MAX + 1));
    let read = parse(&listened(&naming(&names[..LISTENERS_MAX]))).expect("256 names are held");
    assert_eq!(read.instances.listeners.len(), LISTENERS_MAX);
}

/// A name no expression writes as a variant is refused at its listener, with
/// the name. Each of these the grammar admits, so the refusal is the
/// parser's. Red if the parser stops holding a name to `is_listener_name`.
#[test]
fn a_name_no_expression_writes_is_refused() {
    for name in ["a-b", "_x", "a.b"] {
        let (element, attr, value) = rule_broken(&listened(&naming(&["ok", name])));
        assert_eq!(element, "<sce:listener>");
        assert_eq!(attr, "name");
        assert_eq!(value, name);
    }
}

/// A listener with no name names no endpoint: the grammar requires the
/// attribute and the parser does too. Red if a listener is read with no name.
#[test]
fn a_listener_with_no_name_is_refused() {
    let listeners = "<sce:listeners><sce:listener/></sce:listeners>";
    assert!(parse(&listened(listeners)).is_err());
}

/// A name is given once: two listeners of one name would be one variant.
/// Red if a second listener of a name is read.
#[test]
fn a_name_given_twice_is_refused() {
    let refused =
        parse(&listened(&naming(&["a", "b", "a"]))).expect_err("a name given twice is refused");
    let (what, id) = named_twice(refused);
    assert_eq!(what, "name of a <sce:listener>");
    assert_eq!(id, "a");
}

/// Two names a backend spells alike would be one variant of its enum, so the
/// later is refused with the earlier named. Red if only the names as written
/// are compared.
#[test]
fn two_names_generated_code_spells_alike_are_refused() {
    let refused = parse(&listened(&naming(&["fast_path", "fastPath"])))
        .expect_err("two names spelled alike are refused");
    let (what, id) = named_twice(refused);
    assert!(
        what.contains("generated code spells as it spells 'fast_path'"),
        "{what}"
    );
    assert_eq!(id, "fastPath");
}

/// The listener an instance came in on is carried by the event `<sce:opened>`
/// names and by no other, so a link that names its listeners names that
/// event. Red if a link whose listeners no event carries is read.
#[test]
fn listeners_of_a_link_that_names_no_opened_event_are_refused() {
    let (element, attr, value) = rule_broken(&link(&format!("  {}\n", naming(&LISTENERS))));
    assert_eq!(element, "<sce:listeners>");
    assert_eq!(attr, "<sce:opened>");
    assert_eq!(value, "");
}

/// The enum of a link's listeners is the link's own: a variant for each name,
/// numbered from 0 in the order the link declares them, under the alias the
/// machine's text names it by. Red if the numbering leaves the order of the
/// names, which is the number the host's accept names a listener by.
#[test]
fn the_enum_of_the_listeners_numbers_the_names_in_their_order() {
    assert_eq!(listener_alias("served"), "ServedListener");
    assert_eq!(listener_alias("peer_link"), "PeerLinkListener");
    let names: Vec<String> = LISTENERS.iter().map(|name| (*name).to_string()).collect();
    let held = listener_enum("link_events_served", &names);
    assert_eq!(held.name, "listener_of_link_events_served");
    assert_eq!(held.underlying_type, SceType::Uint8);
    assert!(held.strict_variants, "no value past the names");
    let variants: Vec<(&str, i128)> = held
        .variants
        .iter()
        .map(|variant| (variant.name.as_str(), variant.value))
        .collect();
    assert_eq!(variants, [("current", 0), ("legacy", 1)]);
}

/// The statechart `name` of the committed documents, parsed from its file so
/// its imports resolve.
fn committed(name: &str) -> SCXMLModel {
    let path = fixtures().join(name);
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} parses: {:?}", e.error))
}

/// The committed machine whose host accepts instances on two listeners.
fn server() -> SCXMLModel {
    committed("link_events_server.scxml")
}

/// What a document here imports, and what that reads.
const BESIDE: &[&str] = &["link_events_served.scxml", "link_events_frame.scxml"];

/// A `sce-static` document that imports the committed link as `served`, with
/// a handle of it and a counter, whose root carries `root` and whose one
/// state `s0` carries `state`, then a transition that claims each instance
/// the host opens (`validation/link-opened-untaken` refuses a machine with
/// none).
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="server" initial="s0">
  <sce:import kind="link" src="link_events_served.scxml" as="served"/>
  {root}
  <datamodel>
    <data id="peer" sce:type="link:served"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}<transition event="served.opened"/></state>
</scxml>"#
    )
}

/// `text` parsed from a file of its own beside copies of the committed link
/// and its framer (`extra` written beside them too), so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("server.scxml");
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

/// A counting transition of `s0` on `event` under `cond`.
fn counting(event: &str, cond: &str) -> String {
    format!(
        r#"<transition event="{event}" cond="{cond}"><assign location="count" expr="count + 1"/></transition>"#
    )
}

/// A dial of the link, `reach`, beside the transitions of `s0`.
const DIAL: &str = r#"<invoke type="sce:link-dial" id="reach" sce:link="served"><param name="locator" expr="'tcp/127.0.0.1:7450'"/></invoke>"#;

/// The fields of the record `sce:std/link/opened.scxml` as `m` holds it.
fn standard_opened(m: &SCXMLModel) -> Vec<(String, ValueType)> {
    let alias = m
        .host_handle_record(LINK_OPENED_SRC)
        .expect("the record of an open is imported");
    m.imported_type_scope
        .records
        .get(alias)
        .expect("the record of an open is read")
        .fields
        .clone()
}

/// The open of an instance of a link that names its listeners carries the
/// fields of the standard record, the handle among them, and after them the
/// listener, a value of the link's own enum. Red if `link_opened` drops the
/// listener, moves it before the standard fields or types it otherwise, or
/// if `link_dial::resolve` binds the event to the standard record again.
#[test]
fn the_open_of_a_listened_link_carries_its_listener_after_the_standard_fields() {
    assert_eq!(LISTENER_FIELD, "listener");
    let m = server();
    let alias = row_alias(OPENED);
    let carried = &m
        .imported_type_scope
        .records
        .get(&alias)
        .unwrap_or_else(|| panic!("the record {alias} is derived"))
        .fields;
    let mut wanted = standard_opened(&m);
    assert!(
        wanted.iter().any(|(id, _)| id == "link"),
        "the standard record holds the handle"
    );
    wanted.push((
        LISTENER_FIELD.to_string(),
        ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "ServedListener".to_string(),
        })),
    ));
    assert_eq!(carried, &wanted);
    let schema = m
        .imported_event_schemas
        .get(OPENED)
        .expect("the open's event is typed");
    assert_eq!(schema.event_name, OPENED);
    let derived = m
        .imported_records
        .get(&alias)
        .unwrap_or_else(|| panic!("{alias} is a record of the machine"));
    assert_eq!(schema.name, derived.name, "{OPENED} carries {alias}");
    assert_eq!(
        schema.fields.last().map(|field| field.id.as_str()),
        Some(LISTENER_FIELD)
    );
    assert_eq!(m.link_opened_by(OPENED), Some(0), "it carries the handle");
}

/// The machine keeps the names on the kind and holds their enum with the
/// enums it imports, under the alias its text names a listener by. Red if
/// `read_kinds` stops keeping the names or `hold_listener_enums` stops
/// holding the enum.
#[test]
fn the_machine_holds_the_enum_of_its_link_s_listeners() {
    let m = server();
    assert_eq!(m.link_kinds.len(), 1);
    assert_eq!(m.link_kinds[0].alias, "served");
    assert_eq!(m.link_kinds[0].listeners, LISTENERS);
    let held = m
        .imported_enums
        .get("ServedListener")
        .expect("the enum of the listeners is held");
    let variants: Vec<(&str, i128)> = held
        .variants
        .iter()
        .map(|variant| (variant.name.as_str(), variant.value))
        .collect();
    assert_eq!(variants, [("current", 0), ("legacy", 1)]);
    assert!(m.imported_type_scope.enums.contains_key("ServedListener"));
}

/// A statechart compares the listener with a variant its text names by the
/// link's alias, and a name the link does not give is no variant. Red if the
/// enum of the listeners is not the one the event's field is of.
#[test]
fn a_statechart_names_a_listener_as_a_variant_of_its_link_s_enum() {
    let reads = counting(OPENED, "_event.data.listener === ServedListener.legacy");
    read_beside(&document("", &reads), &[])
        .unwrap_or_else(|error| panic!("the document parses: {error:?}"));
    let unnamed = counting(OPENED, "_event.data.listener === ServedListener.unnamed");
    assert!(read_beside(&document("", &unnamed), &[]).is_err());
}

/// An instance the machine dialed came in on no listener: the completion of
/// a dial of a listened link carries the standard record, which has no
/// `listener`, so a transition on it that reads one is refused. Red if a
/// dial's completion is bound to the record of the link's open.
#[test]
fn a_dial_s_completion_carries_no_listener() {
    let m = server();
    let done = m
        .imported_event_schemas
        .get("done.invoke.reach")
        .expect("the dial's completion is typed");
    let fields: Vec<&str> = done.fields.iter().map(|field| field.id.as_str()).collect();
    let standard: Vec<String> = standard_opened(&m).into_iter().map(|(id, _)| id).collect();
    assert_eq!(fields, standard);
    assert!(!fields.contains(&LISTENER_FIELD));

    let reads = format!(
        "{DIAL}{}",
        counting(
            "done.invoke.reach",
            "_event.data.listener === ServedListener.legacy"
        )
    );
    let refused = refusal(&document("", &reads), &[]);
    assert!(refused.to_string().contains(LISTENER_FIELD), "{refused}");
}

/// A link that names no listener posts its open with the standard record, as
/// it did: the machine derives no record and holds no enum for it. Red if
/// the open of every link is typed by a record of the link's own.
#[test]
fn a_link_that_names_no_listener_posts_the_standard_record() {
    let m = committed("link_events_dialer.scxml");
    let kind = &m.link_kinds[m.link_kind("dialed").expect("the dialed link is imported")];
    assert!(kind.listeners.is_empty());
    let opened = m
        .imported_event_schemas
        .get("dialed.opened")
        .expect("the open's event is typed");
    let fields: Vec<String> = opened.fields.iter().map(|field| field.id.clone()).collect();
    let standard: Vec<String> = standard_opened(&m).into_iter().map(|(id, _)| id).collect();
    assert_eq!(fields, standard);
    assert!(!m.imported_enums.contains_key("DialedListener"));
    assert!(!m
        .imported_type_scope
        .records
        .contains_key(&row_alias("dialed.opened")));
}

/// The enum of the listeners is held under a name the document's text
/// writes, so an import of that alias is refused at the link's import. Red
/// if the alias is no longer judged against the document's own imports.
#[test]
fn an_alias_of_the_listeners_enum_the_document_imports_is_refused() {
    let root =
        r#"<sce:import kind="enum" src="sce:std/link/close_reason.scxml" as="ServedListener"/>"#;
    let (what, id) = named_twice(refusal(&document(root, ""), &[]));
    assert!(
        what.contains("alias of the enum of a link's listeners"),
        "{what}"
    );
    assert_eq!(id, "ServedListener");
}

/// The event of a listened link's open carries one record, the link's own,
/// so an imported schema that types the event too is refused at the link's
/// import. Red if the derived record replaces the schema's in silence.
#[test]
fn an_open_an_imported_schema_types_too_is_refused() {
    let schema = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_opened"
       sce:event-name="served.opened">
  <datamodel>
    <data id="port" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>"#;
    let root = r#"<sce:import kind="event-schema" src="schema_opened.scxml" as="Opened"/>"#;
    let refused = refusal(&document(root, ""), &[("schema_opened.scxml", schema)]);
    let (what, id) = named_twice(refused);
    assert!(
        what.contains("already of the imported schema schema_opened"),
        "{what}"
    );
    assert_eq!(id, OPENED);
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

/// The committed machine none of whose links names a listener.
fn dialer() -> SCXMLModel {
    committed("link_events_dialer.scxml")
}

/// A Rust machine declares each link it imports as one whose open names a
/// listener or as one whose open names none, never both: the host of the
/// committed server accepts an instance by the machine's own enum of the
/// link's listeners, and the name the record carries is the enum's own. Red
/// if the template declares a listened link `Unlistened` (its host could open
/// an instance naming none), names another type than the one a transition
/// reads the listener in, or the lowering declares no type for an enum only
/// the host's open names.
#[test]
fn a_rust_host_names_the_listener_by_the_machine_s_own_enum() {
    let server = rust_of(server()).unwrap_or_else(|e| panic!("the server is written: {e:?}"));
    assert!(
        server.contains("pub enum LinkEventsServerServedListenerEnum {"),
        "the machine declares the enum of the listeners"
    );
    assert!(
        server.contains(
            "impl ::sce_rust_runtime::link_table::Listened for LinkEventsServerLinkServed {\n    \
             type Listener = LinkEventsServerServedListenerEnum;\n"
        ),
        "the link's open names a listener of the machine's own enum"
    );
    assert!(server.contains("        listener.sce_name()\n"));
    assert!(
        !server.contains("link_table::Unlistened for"),
        "no link of the server is opened naming none"
    );

    let dialer = rust_of(dialer()).unwrap_or_else(|e| panic!("the dialer is written: {e:?}"));
    for link in ["LinkEventsDialerLinkDialed", "LinkEventsDialerLinkDatagram"] {
        assert!(
            dialer.contains(&format!(
                "impl ::sce_rust_runtime::link_table::Unlistened for {link} {{}}"
            )),
            "{link} is opened naming no listener"
        );
    }
    assert!(!dialer.contains("link_table::Listened for"));

    // A machine no transition of which reads the listener still declares the
    // type its host names one by.
    let unread = read_beside(&document("", &counting(OPENED, "count !== 9")), &[])
        .unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let unread = rust_of(unread).unwrap_or_else(|e| panic!("the machine is written: {e:?}"));
    assert!(
        unread.contains("pub enum ServerServedListenerEnum {")
            && unread.contains("type Listener = ServerServedListenerEnum;"),
        "the enum is declared for the host's open alone"
    );
}

/// A C11 machine's open of an instance of a link that names its listeners
/// takes the listener, a value of the enum the machine's header declares, and
/// answers stale for a value the link names none by; the record it writes has
/// room for the longest name; and the slot of the event's data holds that
/// record whether or not a transition takes the event. An open of a link that
/// names none is declared as it was. Red if the parameter is dropped, the
/// name is not the enum's own declared name, the buffer is the standard
/// record's, or the event of the open sizes no input of the slot.
#[test]
fn a_c11_host_names_the_listener_by_the_machine_s_own_enum() {
    // The text with each run of white space as one space, so a declaration
    // is found however its lines are broken.
    let flat = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let server = flat(c11_of(server()).unwrap_or_else(|e| panic!("the server is written: {e:?}")));
    assert!(
        server.contains(
            "sce_link_answer_t link_events_server_open_link_served(link_events_server_t *sm, \
             const sce_link_opened_t *opened, listener_of_link_events_served_enum_t listener, \
             sce_slot_index_t *handle);"
        ),
        "the open is declared with the listener"
    );
    assert!(
        server.contains(
            "const char *const came_in_on = listener_of_link_events_served_declared_name(listener);"
        ),
        "the name is the one the enum's declaration answers"
    );
    assert!(server.contains("opened == NULL || came_in_on == NULL"));
    assert!(
        server.contains("char data[SCE_LINK_RECORD_CAP + SCE_LINK_LISTENER_ROOM + 7u];"),
        "the buffer has room for `current`, the longest name"
    );
    assert!(
        server.contains("sce_link_accepted_json(minted, opened, came_in_on, data, sizeof(data))")
    );

    let dialer = flat(c11_of(dialer()).unwrap_or_else(|e| panic!("the dialer is written: {e:?}")));
    assert!(
        dialer.contains(
            "sce_link_answer_t link_events_dialer_open_link_dialed(link_events_dialer_t *sm, \
             const sce_link_opened_t *opened, sce_slot_index_t *handle);"
        ),
        "an open of a link that names no listener takes none"
    );
    assert!(!dialer.contains("came_in_on") && !dialer.contains("sce_link_accepted_json"));

    // The event of the open is an input of the slot though the transition
    // that takes it reads none of its data.
    let untaken = read_beside(&document("", ""), &[])
        .unwrap_or_else(|e| panic!("the document parses: {e:?}"));
    let untaken = flat(c11_of(untaken).unwrap_or_else(|e| panic!("the machine is written: {e:?}")));
    assert!(
        untaken.contains(
            "which the open of an instance of a link that names its listeners is posted as:"
        ),
        "the open's record sizes the slot of _event.data"
    );
}
