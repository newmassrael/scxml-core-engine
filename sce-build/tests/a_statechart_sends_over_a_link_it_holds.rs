// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart that sends over a link it imports (docs/adr/0111, D3, as
//! amended 2026-12-08): `<send type="sce:link" targetexpr="H" event="E">` hands
//! the instance the handle `H` names one value of the row `E` its link's
//! `<sce:outbound>` declares, each field of the value given by a `<param>`
//! that names it.
//!
//! The statement is written as a `<send>` and is no send of an Event I/O
//! Processor, so the document's readers hold it as a statement of its own,
//! `sce_link_send`. Its shape is held where it is written, its link, its row
//! and its fields where the document's imports are resolved, and the value of
//! each field with the document's other typed expressions; each refusal is
//! `scxml/static-datamodel-rule`.
//!
//! The committed document is
//! `tests/forge/conformance/link_events/link_events_speaker.scxml`, with the
//! links it imports, `link_events_spoken.scxml` and
//! `link_events_spoken_pooled.scxml`. Each refusal is a document of its own,
//! written beside copies of the links and the codecs they import, so the
//! refusal is the one rule it breaks.

use std::path::{Path, PathBuf};

use sce_build::forge::error::{ForgeError, GenerateError, ValidationError};
use sce_build::forge::link_send::{construct, ACTION_TYPE, SEND_TYPE, UNWRITTEN_ATTRIBUTES};
use sce_build::forge::model::SceType;
use sce_build::model::{Action, SCXMLModel};
use sce_build::parser::SCXMLParser;
use sce_build::scxml_semantic::ScxmlSemanticError;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The committed machine that sends over the links it imports, parsed from
/// its file so its imports resolve.
fn speaker() -> SCXMLModel {
    let path = fixtures().join("link_events_speaker.scxml");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The links a document here imports, and what they read.
const BESIDE: &[&str] = &[
    "link_events_spoken.scxml",
    "link_events_spoken_pooled.scxml",
    "link_events_batching.scxml",
    "link_events_frame.scxml",
    "link_events_query.scxml",
    "link_events_greeting.scxml",
    "link_events_batch.scxml",
    "link_events_item.scxml",
    "link_events_tx_pool.scxml",
];

/// The row of the link `spoken` the documents here send.
const QUERY: &str = "spoken.query.send";

/// A `sce-static` document that imports the committed links as `spoken` and
/// `pooled`, with a handle of each, a `uint8` and a `uint32`, whose root
/// carries `root` and whose one state `s0` carries `state`, then the
/// transitions that claim each instance the host opens of either
/// (`validation/link-opened-untaken` refuses a machine without them).
fn document(root: &str, state: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="speaker" initial="s0">
  <sce:import kind="link" src="link_events_spoken.scxml" as="spoken"/>
  <sce:import kind="link" src="link_events_spoken_pooled.scxml" as="pooled"/>
  {root}
  <datamodel>
    <data id="peer" sce:type="link:spoken"/>
    <data id="lane" sce:type="link:pooled"/>
    <data id="window" sce:type="uint8" expr="4"/>
    <data id="wide" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s0">{state}<transition event="spoken.opened"/><transition event="pooled.opened"/></state>
</scxml>"#
    )
}

/// A send over a link whose start tag carries `attributes` beside its type
/// and whose children are `children`.
fn send(attributes: &str, children: &str) -> String {
    format!(r#"<send type="sce:link" {attributes}>{children}</send>"#)
}

/// The two fields of a query, each given once.
const WHOLE: &str = r#"<param name="query_id" expr="7"/><param name="window" expr="window"/>"#;

/// A query over `peer` whose start tag carries `more` too.
fn query(more: &str) -> String {
    send(
        &format!(r#"targetexpr="peer" event="{QUERY}" {more}"#),
        WHOLE,
    )
}

/// `content` as the content of a transition `s0` takes on `events`.
fn on(events: &str, content: &str) -> String {
    format!(r#"<transition event="{events}">{content}</transition>"#)
}

/// `text` parsed from a file of its own beside copies of the committed links
/// and what they read (`extra` written beside them too, a committed one's
/// place taken by the copy of its name), so its imports resolve.
fn read_beside(text: &str, extra: &[(&str, &str)]) -> Result<SCXMLModel, ForgeError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in BESIDE {
        let committed = std::fs::read_to_string(fixtures().join(name)).expect("read a document");
        std::fs::write(dir.path().join(name), committed).expect("copy a document");
    }
    for (name, written) in extra {
        std::fs::write(dir.path().join(name), written).expect("write a document");
    }
    let path = dir.path().join("speaker.scxml");
    std::fs::write(&path, text).expect("write the document");
    SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| e.error)
}

/// What a refusal of the static data model says: the construct, the data
/// model, the rule and what the document wrote.
struct Rule {
    construct: String,
    datamodel: String,
    rule: String,
    observed: String,
}

/// The `scxml/static-datamodel-rule` the document `text` is refused by, read
/// beside `extra`.
fn refused_beside(text: &str, extra: &[(&str, &str)]) -> Rule {
    let error = match read_beside(text, extra) {
        Ok(_) => panic!("the document is refused:\n{text}"),
        Err(error) => error,
    };
    match error {
        ForgeError::Scxml(refused) => match *refused {
            ScxmlSemanticError::StaticDatamodelRule {
                construct,
                datamodel,
                rule,
                observed,
                ..
            } => Rule {
                construct,
                datamodel,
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
    refused_beside(&document("", state), &[])
}

/// Every send over a link `m` writes, by the row it names.
fn sends(m: &SCXMLModel) -> Vec<&Action> {
    let mut found = Vec::new();
    for block in m.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| {
                if action.action_type == ACTION_TYPE {
                    found.push(action);
                }
            });
        }
    }
    found
}

/// The send of `m` that names the row `event`.
fn send_of<'m>(m: &'m SCXMLModel, event: &str) -> &'m Action {
    sends(m)
        .into_iter()
        .find(|action| action.event == event)
        .unwrap_or_else(|| panic!("the document sends {event}"))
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

/// A send of the type of a link is read as the statement it is and as no
/// `<send>`: it names its row and its instance, carries the id it writes and
/// its `<param>`s as expressions, and derives nothing a send of an Event I/O
/// Processor does. Red if the parser's arm for the type is taken out, which
/// leaves the statement a `send`, or if it reads a `<param>` as the literal
/// a send's is folded to.
#[test]
fn a_send_of_the_type_of_a_link_is_a_statement_of_its_own() {
    assert_eq!((SEND_TYPE, ACTION_TYPE), ("sce:link", "sce_link_send"));
    assert!(Action::TAGS.contains(&ACTION_TYPE));
    let m = speaker();
    let written = sends(&m);
    assert_eq!(
        written.len(),
        3,
        "the document writes three sends over a link"
    );
    let mut nothing_else = true;
    for block in m.content_blocks() {
        for action in block.actions() {
            action.walk(&mut |action| nothing_else &= action.action_type != "send");
        }
    }
    assert!(nothing_else, "no send over a link is held as a <send>");
    let ask = send_of(&m, QUERY);
    assert_eq!(
        (
            ask.send_type.as_str(),
            ask.targetexpr.as_str(),
            ask.id.as_str()
        ),
        (SEND_TYPE, "peer", "ask")
    );
    let given: Vec<(&str, &str, &str)> = ask
        .params
        .iter()
        .map(|param| {
            (
                param.name.as_str(),
                param.expr.as_str(),
                param.location.as_str(),
            )
        })
        .collect();
    assert_eq!(
        given,
        [("query_id", "7", ""), ("window", "", "window")],
        "each <param> is the field it names and the value it gives"
    );
    assert!(
        ask.params.iter().all(|param| !param.is_static_literal),
        "a <param> of a send over a link is an expression of the field's type"
    );
    assert!(
        ask.target.is_empty() && ask.delay.is_empty() && ask.idlocation.is_empty(),
        "nothing a send of an Event I/O Processor carries is read"
    );
    for row in [QUERY, "spoken.frame.send", "pooled.query.send"] {
        assert!(
            !m.events.contains(row),
            "the row {row} is no event of the machine: a send over a link queues none"
        );
    }
}

/// Each send is bound to the link its handle is a handle of: a variable of
/// the link's handle type, or the `_event.data.link` of a transition on an
/// event the link's table or rows post. Red if `link_send::resolve` is not
/// run where the document is read, or binds a handle to another link.
#[test]
fn each_send_is_bound_to_the_link_its_handle_names() {
    let m = speaker();
    let link_of = |event: &str| {
        let kind = send_of(&m, event)
            .link_send
            .unwrap_or_else(|| panic!("the send of {event} is bound to a link"));
        m.link_kinds[kind].alias.as_str()
    };
    assert_eq!(link_of(QUERY), "spoken", "by the variable peer");
    assert_eq!(
        link_of("pooled.query.send"),
        "pooled",
        "by the variable lane"
    );
    assert_eq!(
        link_of("spoken.frame.send"),
        "spoken",
        "by the handle the event spoken.frame carries"
    );
}

/// A link a machine imports says what a statechart sends over it: whether it
/// batches, whether it lends from a transmit pool, and the value each
/// outbound row encodes, field by field in the order the codec declares them.
/// Red if `read_kinds` stops reading the link's transmit side, or
/// `sent_value` reorders or retypes a field.
#[test]
fn a_link_says_the_value_each_outbound_row_encodes() {
    let m = speaker();
    let kind = |alias: &str| {
        let at = m
            .link_kind(alias)
            .unwrap_or_else(|| panic!("the link {alias} is imported"));
        &m.link_kinds[at]
    };
    let spoken = &kind("spoken").transmit;
    assert!(!spoken.staged && !spoken.pooled);
    let rows: Vec<&str> = spoken.rows.iter().map(|row| row.event.as_str()).collect();
    assert_eq!(rows, [QUERY, "spoken.frame.send"]);
    let value = |transmit: &sce_build::model::LinkSendSide, event: &str| {
        transmit
            .row(event)
            .unwrap_or_else(|| panic!("the row {event} is declared"))
            .value
            .clone()
            .unwrap_or_else(|why| panic!("a statechart says the value of {event}: {why}"))
    };
    let query = value(spoken, QUERY);
    assert_eq!(query.codec, "link_events_query");
    assert_eq!(
        query.fields,
        [
            ("query_id".to_string(), SceType::Uint8),
            ("window".to_string(), SceType::Uint8),
        ]
    );
    let frame = value(spoken, "spoken.frame.send");
    assert_eq!(frame.codec, "link_events_frame");
    assert_eq!(
        frame.fields,
        [
            ("msg_id".to_string(), SceType::Uint8),
            ("payload_len".to_string(), SceType::Uint16),
        ]
    );
    let pooled = &kind("pooled").transmit;
    assert!(!pooled.staged && pooled.pooled);
    assert_eq!(value(pooled, "pooled.query.send").fields, query.fields);
    assert!(spoken.row("pooled.query.send").is_none());
}

/// A send over a link exists only under `datamodel="sce-static"`. Red if
/// the parser reads the statement under a data model whose values are not
/// typed.
#[test]
fn a_send_over_a_link_under_another_data_model_is_refused() {
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="speaker" initial="s0">
  <state id="s0"><onentry>{}</onentry></state>
</scxml>"#,
        query("")
    );
    let rule = refused_beside(&text, &[]);
    assert_eq!(rule.construct, construct(QUERY));
    assert_eq!(rule.datamodel, "ecmascript");
    assert_eq!(rule.observed, SEND_TYPE);
    assert!(
        rule.rule.contains("only under datamodel=\"sce-static\""),
        "{}",
        rule.rule
    );
}

/// Each attribute of a `<send>` a send over a link does not write is
/// refused where it is written, with why. Red if an attribute is taken out of
/// `UNWRITTEN_ATTRIBUTES`, which then reads the statement and drops what the
/// attribute said.
#[test]
fn an_attribute_a_send_over_a_link_does_not_write_is_refused() {
    let unwritten: Vec<&str> = UNWRITTEN_ATTRIBUTES.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        unwritten,
        [
            "target",
            "eventexpr",
            "typeexpr",
            "delay",
            "delayexpr",
            "idlocation",
            "namelist"
        ]
    );
    for (attribute, why) in UNWRITTEN_ATTRIBUTES {
        let rule = refused(&on("ask", &query(&format!(r#"{attribute}="window""#))));
        assert_eq!(rule.construct, construct(QUERY), "{attribute}");
        assert_eq!(rule.datamodel, "sce-static", "{attribute}");
        assert_eq!(rule.observed, *attribute);
        assert!(
            rule.rule.contains(&format!("`{attribute}` is written")) && rule.rule.contains(why),
            "{attribute}: {}",
            rule.rule
        );
    }
}

/// The lists of what an expression of a send may name are those of a send of
/// an Event I/O Processor, the request a reply answers (docs/adr/0240) is one of
/// a Mesh peer, and the thing and the version an observation is of (docs/adr/0238,
/// step 8) are those of an entry of a stream: a send over a link takes none of
/// them. Red if the parser stops asking for one of the five on the statement.
#[test]
fn what_only_a_send_of_an_event_processor_takes_is_refused() {
    for attribute in [
        "sce:targets",
        "sce:types",
        "sce:answers",
        "sce:origin",
        "sce:version",
    ] {
        let rule = refused(&on("ask", &query(&format!(r#"{attribute}="peer""#))));
        assert_eq!(rule.construct, construct(QUERY), "{attribute}");
        assert_eq!(rule.observed, attribute);
        assert!(
            rule.rule.contains(&format!("`{attribute}` is written")),
            "{attribute}: {}",
            rule.rule
        );
    }
}

/// An attribute removed from every `<send>` is refused on a send over a link
/// as on any other (`validation/removed-attribute`). Red if the statement's
/// reader stops asking, which then reads past the attribute.
#[test]
fn an_attribute_removed_from_every_send_is_refused_on_a_send_over_a_link() {
    let text = document("", &on("ask", &query(r#"sce:qos="reliable""#)));
    let error = match read_beside(&text, &[]) {
        Ok(_) => panic!("the document is refused"),
        Err(error) => error,
    };
    match error {
        ForgeError::Validation(refused) => match *refused {
            ValidationError::RemovedAttribute { attribute, event } => {
                assert_eq!(attribute, "sce:qos");
                assert_eq!(event.as_deref(), Some(QUERY));
            }
            other => panic!("refused, but not for the removed attribute: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// A send over a link gives its value field by field and has no `<content>`.
/// Red if the parser stops refusing the child, which then leaves the
/// statement.
#[test]
fn a_content_of_a_send_over_a_link_is_refused() {
    let with_content = send(
        &format!(r#"targetexpr="peer" event="{QUERY}""#),
        "<content>7</content>",
    );
    let rule = refused(&on("ask", &with_content));
    assert_eq!(rule.construct, construct(QUERY));
    assert_eq!(rule.observed, "content");
    assert!(rule.rule.contains("has no <content>"), "{}", rule.rule);
}

/// The row is named by `event` and the instance by `targetexpr`, and a send
/// that names either by nothing is refused. Red if the parser reads a
/// statement that names no row or no instance.
#[test]
fn a_send_that_names_no_row_or_no_instance_is_refused() {
    let no_row = refused(&on("ask", &send(r#"targetexpr="peer""#, WHOLE)));
    assert_eq!(no_row.construct, construct(""));
    assert_eq!(no_row.observed, SEND_TYPE);
    assert!(
        no_row
            .rule
            .contains("names the row of the link it encodes by event"),
        "{}",
        no_row.rule
    );
    let no_instance = refused(&on("ask", &send(&format!(r#"event="{QUERY}""#), WHOLE)));
    assert_eq!(no_instance.construct, construct(QUERY));
    assert_eq!(no_instance.observed, SEND_TYPE);
    assert!(
        no_instance
            .rule
            .contains("names the instance it sends over by targetexpr"),
        "{}",
        no_instance.rule
    );
}

/// The handle is a variable of a link's handle type, and any other name is
/// refused with the handles the document holds. Red if `Handles::named` takes
/// a variable of another type for a handle.
#[test]
fn a_handle_that_is_no_handle_of_a_link_is_refused() {
    let rule = refused(&on(
        "ask",
        &send(&format!(r#"targetexpr="window" event="{QUERY}""#), WHOLE),
    ));
    assert_eq!(rule.construct, construct(QUERY));
    assert_eq!(rule.observed, "window");
    assert!(
        rule.rule.contains("`window` is neither")
            && rule.rule.contains("the document holds lane, peer"),
        "{}",
        rule.rule
    );
}

/// `_event.data.link` names an instance only in a transition every event of
/// which carries a handle of one link: not in content run for no event, not
/// on an event that carries none, and not on events of two links. Red if
/// `Handles::named` binds the event's handle without holding every event of
/// the transition to one link.
#[test]
fn the_handle_of_an_event_names_an_instance_only_where_every_event_carries_one() {
    let by_the_event = send(
        &format!(r#"targetexpr="_event.data.link" event="{QUERY}""#),
        WHOLE,
    );
    let for_no_event = refused(&format!("<onentry>{by_the_event}</onentry>"));
    assert_eq!(for_no_event.observed, "_event.data.link");
    assert!(
        for_no_event
            .rule
            .contains("this content is run for no event"),
        "{}",
        for_no_event.rule
    );
    let on_a_bare_event = refused(&on("ask", &by_the_event));
    assert!(
        on_a_bare_event
            .rule
            .contains("the event ask carries no handle of a link"),
        "{}",
        on_a_bare_event.rule
    );
    let beside_a_bare_event = refused(&on("spoken.opened ask", &by_the_event));
    assert!(
        beside_a_bare_event
            .rule
            .contains("the event ask carries no handle of a link"),
        "{}",
        beside_a_bare_event.rule
    );
    let of_two_links = refused(&on("spoken.opened pooled.opened", &by_the_event));
    assert!(
        of_two_links.rule.contains(
            "the event spoken.opened carries a handle of the link spoken, and the event \
             pooled.opened one of the link pooled"
        ),
        "{}",
        of_two_links.rule
    );
}

/// A link that batches builds each frame on a stage, and a send, one message
/// as one frame, is refused over it. Red if `row_value` stops asking whether
/// the link declares `<sce:stages>`.
#[test]
fn a_send_over_a_link_that_batches_is_refused() {
    let committed = std::fs::read_to_string(fixtures().join("link_events_batching.scxml"))
        .expect("read the link");
    let kept = committed.replace(
        "<sce:stages count=\"2\"/>",
        "<sce:stages count=\"2\"/>\n  <sce:instances capacity=\"1\"/>",
    );
    assert_ne!(kept, committed, "the copy declares a table of instances");
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="speaker" initial="s0">
  <sce:import kind="link" src="link_events_batching.scxml" as="staged"/>
  <datamodel>
    <data id="batch" sce:type="link:staged"/>
  </datamodel>
  <state id="s0">{}</state>
</scxml>"#,
        on(
            "ask",
            &send(
                r#"targetexpr="batch" event="scout.query.send""#,
                r#"<param name="query_id" expr="7"/><param name="window" expr="4"/>"#
            )
        )
    );
    let rule = refused_beside(&text, &[("link_events_batching.scxml", &kept)]);
    assert_eq!(rule.construct, construct("scout.query.send"));
    assert_eq!(rule.observed, "scout.query.send");
    assert!(
        rule.rule.contains("the link staged batches (<sce:stages>)"),
        "{}",
        rule.rule
    );
}

/// The row is one the link of the handle declares: a name it does not declare
/// is refused with the rows it does, and so is a row of another link. Red if
/// `row_value` looks the row up among every link the document imports.
#[test]
fn a_row_the_link_of_the_handle_does_not_declare_is_refused() {
    let unknown = refused(&on(
        "ask",
        &send(r#"targetexpr="peer" event="spoken.none.send""#, WHOLE),
    ));
    assert_eq!(unknown.construct, construct("spoken.none.send"));
    assert_eq!(unknown.observed, "spoken.none.send");
    assert!(
        unknown.rule.contains(
            "the link spoken declares no <sce:outbound event=\"spoken.none.send\"> row; it \
             declares spoken.query.send, spoken.frame.send"
        ),
        "{}",
        unknown.rule
    );
    let of_another = refused(&on(
        "ask",
        &send(&format!(r#"targetexpr="lane" event="{QUERY}""#), WHOLE),
    ));
    assert!(
        of_another.rule.contains(&format!(
            "the link pooled declares no <sce:outbound event=\"{QUERY}\"> row; it declares \
             pooled.query.send"
        )),
        "{}",
        of_another.rule
    );
}

/// A row whose value a statechart cannot say is refused where a send names
/// it, in the words the link's import kept: a codec that takes a flag input
/// from its caller, and one that holds a list. The link is imported all the
/// same, since its host sends the row. Red if `sent_value` admits either
/// codec, or if `read_kinds` refuses the import of the link for it.
#[test]
fn a_row_whose_value_a_statechart_cannot_say_is_refused_where_it_is_sent() {
    let committed = std::fs::read_to_string(fixtures().join("link_events_spoken.scxml"))
        .expect("read the link");
    for (codec, said) in [
        ("link_events_greeting", Some("takes the flag input 'wide'")),
        ("link_events_batch", None),
    ] {
        let unsaid = committed.replace("link_events_query", codec);
        assert_ne!(unsaid, committed, "the copy's row encodes {codec}");
        let beside = [("link_events_spoken.scxml", unsaid.as_str())];
        read_beside(&document("", ""), &beside)
            .unwrap_or_else(|refused| panic!("the link is imported with {codec}: {refused:?}"));
        let rule = refused_beside(
            &document(
                "",
                &on(
                    "ask",
                    &send(&format!(r#"targetexpr="peer" event="{QUERY}""#), ""),
                ),
            ),
            &beside,
        );
        assert_eq!(rule.construct, construct(QUERY), "{codec}");
        assert_eq!(rule.observed, QUERY, "{codec}");
        assert!(
            rule.rule.contains(&format!(
                "a statechart says no value of the row {QUERY} of the link spoken"
            )),
            "{codec}: {}",
            rule.rule
        );
        if let Some(said) = said {
            assert!(rule.rule.contains(said), "{codec}: {}", rule.rule);
        }
    }
}

/// The `<param>`s give every field of the row's value once: one that names no
/// field, a field given twice, a field given no value and a field no
/// `<param>` gives are each refused. Red if `link_send::judge` lets a send
/// through that says part of a value, or more than one.
#[test]
fn the_params_give_every_field_of_the_value_once() {
    let over_peer = |children: &str| {
        refused(&on(
            "ask",
            &send(&format!(r#"targetexpr="peer" event="{QUERY}""#), children),
        ))
    };
    let unknown = over_peer(&format!(r#"{WHOLE}<param name="depth" expr="1"/>"#));
    assert_eq!(unknown.construct, construct(QUERY));
    assert_eq!(unknown.observed, "depth");
    assert!(
        unknown.rule.contains(
            "<param name=\"depth\"> names no field of the value the row spoken.query.send \
             encodes, the codec link_events_query, whose fields are query_id, window"
        ),
        "{}",
        unknown.rule
    );
    let twice = over_peer(&format!(r#"{WHOLE}<param name="query_id" expr="8"/>"#));
    assert_eq!(twice.observed, "query_id");
    assert!(
        twice.rule.contains("the field query_id") && twice.rule.contains("is given twice"),
        "{}",
        twice.rule
    );
    let empty = over_peer(r#"<param name="query_id" expr=""/><param name="window" expr="4"/>"#);
    assert_eq!(empty.observed, "query_id");
    assert!(
        empty
            .rule
            .contains("<param name=\"query_id\"> gives the field no value"),
        "{}",
        empty.rule
    );
    let missing = over_peer(r#"<param name="query_id" expr="7"/>"#);
    assert_eq!(missing.observed, QUERY);
    assert!(
        missing.rule.contains("no <param> gives the field window"),
        "{}",
        missing.rule
    );
}

/// The value of each `<param>` is held to the field it names, as the codec
/// writes it: a value the field's type does not hold whole is refused, never
/// narrowed, and so is a text where the field is a number. Red if the judge's
/// arm for the statement is taken out, which leaves the values unjudged.
#[test]
fn a_value_the_field_does_not_hold_whole_is_refused() {
    let with_query_id = |expr: &str| {
        refused(&on(
            "ask",
            &send(
                &format!(r#"targetexpr="peer" event="{QUERY}""#),
                &format!(
                    r#"<param name="query_id" expr="{expr}"/><param name="window" expr="window"/>"#
                ),
            ),
        ))
    };
    let narrowed = with_query_id("wide");
    assert_eq!(
        narrowed.construct,
        format!("<param name=\"query_id\"> of {}", construct(QUERY))
    );
    assert_eq!(narrowed.observed, "wide");
    assert!(
        narrowed
            .rule
            .contains("a send over a link says the value its row encodes field by field")
            && narrowed.rule.contains("does not hold whole"),
        "{}",
        narrowed.rule
    );
    let a_text = with_query_id("'seven'");
    assert_eq!(
        a_text.construct,
        format!("<param name=\"query_id\"> of {}", construct(QUERY))
    );
    assert!(
        a_text
            .rule
            .contains("a send over a link says the value its row encodes field by field"),
        "{}",
        a_text.rule
    );
}

/// The Rust lane lowers each send to a call of the `send` the machine's type
/// of the link declares: the engine, the id the statement writes or none, the
/// handle read field by field from the variable or from the event, and the
/// row's variant of the link's own `Outbound` over the value its codec
/// declares, each field named. Red if the lowering names another link's type,
/// drops the id, or hands the sender another row.
#[test]
fn the_rust_lane_hands_each_send_to_the_machine_s_type_of_its_link() {
    let rust = rust_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    for written in [
        // `ask`, over the variable `peer`, under the id it writes.
        "LinkEventsSpeakerLinkSpoken::send(engine, ::core::option::Option::Some(\"ask\"), \
         ::sce_rust_runtime::portable::SlotIndex::new(",
        "&super::link_events_spoken::LinkEventsSpokenOutbound::SpokenQuerySend(\
         super::link_events_query::LinkEventsQuery { query_id: ",
        // The answer to a frame, over the handle the event carries, with no id.
        "LinkEventsSpeakerLinkSpoken::send(engine, ::core::option::Option::None, \
         ::sce_rust_runtime::portable::SlotIndex::new(",
        "&super::link_events_spoken::LinkEventsSpokenOutbound::SpokenFrameSend(\
         super::link_events_frame::LinkEventsFrame { msg_id: ",
        // `tell`, over the variable `lane`, of the other link.
        "LinkEventsSpeakerLinkPooled::send(engine, ::core::option::Option::Some(\"tell\"), \
         ::sce_rust_runtime::portable::SlotIndex::new(",
        "// docs/adr/0111, D3: <send type=\"sce:link\" event=\"spoken.query.send\">",
    ] {
        assert!(rust.contains(written), "the machine writes {written}");
    }
}

/// A field's value that can fail as it is evaluated, the window `tell` gives
/// as one more than a `uint8`, is evaluated before the sender is asked: the
/// value is made where its failure is received, and the send is made of the
/// value only where it was. Red if the lowering hands the sender a value whose
/// evaluation it has not received, or sends where the value failed.
#[test]
fn a_value_that_can_fail_is_made_before_the_send_is_handed_it() {
    let rust = rust_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    let made = rust
        .find("Ok(super::link_events_query::LinkEventsQuery { query_id: ")
        .expect("the value of the fallible send is made in a closure that is a Result");
    let handed = rust
        .find(
            "Ok(sce_value) => LinkEventsSpeakerLinkPooled::send(engine, \
             ::core::option::Option::Some(\"tell\"), ",
        )
        .expect("the send is made of the value where the value was made");
    assert!(made < handed, "the value is made first");
    assert!(
        rust[handed..].contains(
            "&super::link_events_spoken_pooled::LinkEventsSpokenPooledOutbound::PooledQuerySend(\
             sce_value)),"
        ),
        "the row's variant holds the value that was made"
    );
    let failed = &rust[handed..];
    let arm = failed
        .find("Err(_) => {")
        .expect("a value that failed is received");
    assert!(
        failed[arm..].contains("::sce_rust_runtime::ErrorReason::ExpressionFailed")
            && failed[arm..].contains(
                "event=\\\"pooled.query.send\\\">: an integer operation overflowed or failed"
            ),
        "the failure of the value raises error.execution, naming the statement"
    );
    // A send whose values cannot fail is made where it stands.
    assert!(
        !rust.contains("Ok(sce_value) => LinkEventsSpeakerLinkSpoken::send("),
        "no closure is written for a value that cannot fail"
    );
}

/// The machine's type of each link it sends over says, in the link's own
/// types, what a sender is handed and what it answers, and names what each
/// failure of a send raises: `error.communication` with the reason the
/// outcome is, the pool's only for a link that names one, and
/// `error.execution` for a send no host serves, each under the id the
/// statement writes. Red if a reason is dropped or given to another outcome,
/// or a link with no pool names the pool's refusal.
#[test]
fn the_rust_machine_names_what_each_failure_of_a_send_raises() {
    let rust = rust_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    for written in [
        "impl ::sce_rust_runtime::link_table::LinkSends for LinkEventsSpeakerLinkSpoken {",
        "type Sent = super::link_events_spoken::LinkEventsSpokenSent;",
        "type Refused = super::link_events_spoken::LinkEventsSpokenSendError;",
        "impl ::sce_rust_runtime::link_table::LinkSends for LinkEventsSpeakerLinkPooled {",
        "type Sent = super::link_events_spoken_pooled::LinkEventsSpokenPooledSent;",
        "type Refused = super::link_events_spoken_pooled::LinkEventsSpokenPooledSendError;",
        "engine.send_link::<Self>(link, value)",
        "::sce_rust_runtime::link_table::LinkSendFailure::Unserved => ::core::option::Option::None,",
        "::sce_rust_runtime::ErrorReason::StaleLink,",
        "super::link_events_spoken_pooled::LinkEventsSpokenPooledSendError::PoolExhausted => (",
        "::sce_rust_runtime::ErrorReason::PoolExhausted,",
        "::sce_rust_runtime::ErrorReason::EncodeRefused,",
        "SendError::Link(::sce_link_runtime::LinkError::Backpressure) => (",
        "::sce_rust_runtime::ErrorReason::BackpressureDrop,",
        "SendError::Link(::sce_link_runtime::LinkError::Oversize) => (",
        "::sce_rust_runtime::ErrorReason::PastLimit,",
        "::sce_rust_runtime::ErrorReason::SendFailed,",
        "::core::option::Option::Some(id) => engine.raise_platform_error_for_send(id, \
         LinkEventsSpeakerEvent::ErrorCommunication, reason, &detail),",
        "LinkEventsSpeakerEvent::ErrorExecution, \
         ::sce_rust_runtime::ErrorReason::ProcessorUnregistered, &detail),",
        "no host serves a sender for the link spoken",
    ] {
        assert!(rust.contains(written), "the machine writes {written}");
    }
    assert!(
        !rust.contains("super::link_events_spoken::LinkEventsSpokenSendError::PoolExhausted"),
        "a link that names no transmit pool has no refusal of one"
    );
    assert_eq!(
        rust.matches("::sce_rust_runtime::ErrorReason::PoolExhausted,")
            .count(),
        1,
        "the pool's refusal is named by the one link that names a pool"
    );
}

/// A machine that sends over none of the links it imports declares no sender
/// of one. Red if the machine's type of a link is given the send of a link
/// some other document sends over.
#[test]
fn a_machine_that_sends_over_no_link_declares_no_sender() {
    let path = fixtures().join("link_events_sessions.scxml");
    let sessions = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error));
    let rust = rust_of(sessions).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    assert!(rust.contains("pub struct LinkEventsSessionsLinkSession"));
    assert!(
        !rust.contains("link_table::LinkSends") && !rust.contains("send_link::<"),
        "a link nothing is sent over has no sender to register"
    );
}

/// The C11 lane hands each send to the machine's function of its row: the
/// id the statement writes, or the empty text where it writes none, the
/// handle read field by field from the variable or from the event, and the
/// value its row's codec declares, each field named, made before the function
/// is called. A send that was not made ends its block. Red if the lowering
/// names another row's function, drops the id, or lets the block go on after
/// a send that failed.
#[test]
fn the_c11_lane_hands_each_send_to_the_machine_s_function_of_its_row() {
    let c11 = c11_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    for written in [
        // `ask`, over the variable `peer`, under the id it writes.
        "{ const link_events_query_t sce_value = { .query_id = ",
        "if (!link_events_speaker_link_send_spoken_spoken_query_send(sm, \"ask\", sce_slot_index(",
        // The answer to a frame, over the handle the event carries, with no id.
        "{ const link_events_frame_t sce_value = { .msg_id = ",
        "if (!link_events_speaker_link_send_spoken_spoken_frame_send(sm, \"\", sce_slot_index(",
        // `tell`, over the variable `lane`, of the other link.
        "if (!link_events_speaker_link_send_pooled_pooled_query_send(sm, \"tell\", sce_slot_index(",
        ", &sce_value)) { return; } }",
    ] {
        assert!(c11.contains(written), "the machine writes {written}");
    }
    assert!(
        !c11.contains("lowering yet"),
        "the lane lowers the statement and refuses nothing of it"
    );
}

/// In C11 a field's value that can fail, the window `tell` gives as one more
/// than a `uint8`, is evaluated before the machine's function is called, and
/// its failure is read before the call: the statement raises
/// `error.execution`, naming itself, and ends its block with nothing sent. Red
/// if the value is made after the call, or a value that failed is sent as the
/// zero the failed operation left.
#[test]
fn a_c11_value_that_can_fail_is_read_before_the_send_is_handed_it() {
    let c11 = c11_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    let made = c11
        .find(
            "{ sce_forge_algorithm_failure_t sce_failure_ = {0}; const link_events_query_t \
             sce_value = { .query_id = ",
        )
        .expect("the value of the fallible send is made where its failure is recorded");
    let statement = &c11[made..];
    let read = statement
        .find("if (sce_failure_.failed) { ")
        .expect("the failure of the value is read");
    let handed = statement
        .find("if (!link_events_speaker_link_send_pooled_pooled_query_send(sm, \"tell\", ")
        .expect("the send is made of the value");
    assert!(read < handed, "the failure is read before the send is made");
    assert!(
        statement[read..handed].contains("ERROR_REASON_EXPRESSION_FAILED")
            && statement[read..handed].contains(
                "event=\\\"pooled.query.send\\\">: an integer operation overflowed or failed"
            )
            && statement[read..handed].contains(" return; }"),
        "the failure of the value raises error.execution, naming the statement, and ends the \
         block: {}",
        &statement[read..handed]
    );
    // A send whose values cannot fail records no failure.
    assert_eq!(
        c11.matches("sce_failure_ = {0}; const link_events_query_t sce_value")
            .count(),
        1,
        "only the send whose value can fail reads a failure"
    );
}

/// The C11 machine declares, for each link it sends over, the sender its host
/// registers, in the link's own types, and each row's function asks the
/// machine's table before the sender and names what each failure raises:
/// `error.communication` with the reason the outcome is, the pool's only for
/// a link that names one, and `error.execution` for a send no host serves,
/// each under the id the statement writes. Red if the sender is asked before
/// the table, a reason is dropped or given to another outcome, or a link with
/// no pool names the pool's refusal.
#[test]
fn the_c11_machine_names_what_each_failure_of_a_send_raises() {
    let c11 = c11_of(speaker()).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    for written in [
        "typedef link_events_spoken_send_result_t (*link_events_speaker_link_sender_spoken_fn)(void \
         *user_data, sce_slot_index_t instance,",
        "const link_events_spoken_sent_t *sent);",
        "typedef link_events_spoken_pooled_send_result_t \
         (*link_events_speaker_link_sender_pooled_fn)(void *user_data, sce_slot_index_t instance,",
        "    link_events_speaker_link_sender_spoken_fn spoken_sender;\n    void *spoken_sender_data;",
        "    link_events_speaker_link_sender_pooled_fn pooled_sender;\n    void *pooled_sender_data;",
        "void link_events_speaker_register_link_sender_spoken(link_events_speaker_t *sm,",
        "void link_events_speaker_register_link_sender_pooled(link_events_speaker_t *sm,",
        "    sm->links.spoken_sender = sender;\n    sm->links.spoken_sender_data = user_data;",
        "ERROR_REASON_STALE_LINK,",
        "ERROR_REASON_PROCESSOR_UNREGISTERED,",
        "ERROR_REASON_ENCODE_REFUSED,",
        "ERROR_REASON_BACKPRESSURE_DROP,",
        "ERROR_REASON_SEND_FAILED,",
        "    sent.event = LINK_EVENTS_SPOKEN_OUTBOUND_SPOKEN_QUERY_SEND;\n    \
         sent.value.ev_spoken_query_send = value;",
        "    sent.event = LINK_EVENTS_SPOKEN_OUTBOUND_SPOKEN_FRAME_SEND;\n    \
         sent.value.ev_spoken_frame_send = value;",
        "    sent.event = LINK_EVENTS_SPOKEN_POOLED_OUTBOUND_POOLED_QUERY_SEND;\n    \
         sent.value.ev_pooled_query_send = value;",
        "sm, LINK_EVENTS_SPEAKER_EVENT_ERROR_COMMUNICATION, ERROR_REASON_STALE_LINK,",
        "sm, LINK_EVENTS_SPEAKER_EVENT_ERROR_EXECUTION, ERROR_REASON_PROCESSOR_UNREGISTERED,",
        "\"<send type=\\\"sce:link\\\" event=\\\"spoken.query.send\\\">: no host serves a sender for the \
         link spoken\", send_id);",
        "\"<send type=\\\"sce:link\\\" event=\\\"pooled.query.send\\\">: every slot of the link's \
         transmit pool is in use\", send_id);",
    ] {
        assert!(c11.contains(written), "the machine writes {written}");
    }
    // The function of a row: the table, then the sender, then the value.
    let function = c11
        .find("const link_events_query_t *value) {")
        .map(|at| &c11[at..])
        .expect("the function of the first row the machine sends is defined");
    let table = function
        .find("if (!sce_link_holds(sm->links.spoken_entries, 2u, instance)) {")
        .expect("the table of the link is asked");
    let unserved = function
        .find("if (sm->links.spoken_sender == NULL) {")
        .expect("a link with no sender is unserved");
    let handed = function
        .find("result = sm->links.spoken_sender(sm->links.spoken_sender_data, instance, &sent);")
        .expect("the sender is handed the value");
    assert!(
        table < unserved && unserved < handed,
        "the table is asked before it is known whether a sender is registered, and both before \
         the sender"
    );
    assert_eq!(
        c11.matches("if (result.pool_exhausted) {").count(),
        1,
        "the pool's refusal is read of the one row of the one link that names a pool"
    );
    assert_eq!(
        c11.matches("ERROR_REASON_POOL_EXHAUSTED,").count(),
        1,
        "and raised for it alone"
    );
}

/// A C11 machine that sends over none of the links it imports declares no
/// sender of one. Red if a machine is given the sender of a link some other
/// document sends over.
#[test]
fn a_c11_machine_that_sends_over_no_link_declares_no_sender() {
    let path = fixtures().join("link_events_sessions.scxml");
    let sessions = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error));
    let c11 = c11_of(sessions).unwrap_or_else(|e| panic!("the machine generates: {e:?}"));
    assert!(c11.contains("link_events_sessions_open_link_session("));
    assert!(
        !c11.contains("_link_sender_") && !c11.contains("_link_send_"),
        "a link nothing is sent over has no sender to register"
    );
}

/// A C11 machine names the function of a row by the alias of its link and the
/// row's event, so two sends whose names spell one function are refused by
/// name, with the function, before a machine that defines it twice is written:
/// the row `spoken.query.send` of the link `a`, and the row `query.send` of
/// the link `a_spoken`. Red if `c11_senders` stops holding each function's
/// name against the ones before it.
#[test]
fn two_sends_a_c11_machine_would_name_alike_are_refused() {
    let committed = std::fs::read_to_string(fixtures().join("link_events_spoken.scxml"))
        .expect("read the link");
    let tail = committed
        .replace("name=\"link_events_spoken\"", "name=\"link_events_tail\"")
        .replace("spoken.query.send", "query.send")
        .replace("spoken.frame.send", "frame.send")
        .replace("\"spoken.frame\"", "\"tail.frame\"")
        .replace("\"spoken.opened\"", "\"tail.opened\"");
    assert!(
        tail.contains("<sce:outbound event=\"query.send\"") && !tail.contains("\"spoken."),
        "the copy declares rows and events of its own:\n{tail}"
    );
    let value = r#"<param name="query_id" expr="7"/><param name="window" expr="4"/>"#;
    let text = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="speaker" initial="s0">
  <sce:import kind="link" src="link_events_spoken.scxml" as="a"/>
  <sce:import kind="link" src="link_events_tail.scxml" as="a_spoken"/>
  <datamodel>
    <data id="near" sce:type="link:a"/>
    <data id="far" sce:type="link:a_spoken"/>
  </datamodel>
  <state id="s0">{}{}<transition event="spoken.opened"/><transition event="tail.opened"/></state>
</scxml>"#,
        on(
            "ask",
            &send(r#"targetexpr="near" event="spoken.query.send""#, value)
        ),
        on(
            "tell",
            &send(r#"targetexpr="far" event="query.send""#, value)
        ),
    );
    let read = read_beside(&text, &[("link_events_tail.scxml", &tail)])
        .unwrap_or_else(|refused| panic!("the document is read: {refused:?}"));
    match c11_of(read).map_err(|refused| *refused) {
        Err(GenerateError::UnsupportedFeature { detail, .. }) => assert!(
            detail.contains(
                "<send type=\"sce:link\" event=\"spoken.query.send\"> over the link a and <send \
                 type=\"sce:link\" event=\"query.send\"> over the link a_spoken: a C11 machine \
                 names the function of both speaker_link_send_a_spoken_query_send"
            ),
            "{detail}"
        ),
        Err(other) => panic!("refused, but not for the two sends: {other:?}"),
        Ok(_) => panic!("a machine that defines one function twice is refused"),
    }
}
