// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a link declares of the table a machine keeps of its instances
//! (docs/adr/0111, D1, as amended 2026-12-06): `<sce:instances capacity>`, the
//! table's bound, `<sce:opened event>`, the event the host's own open of
//! an instance posts, and `<sce:refused event>`, the event each frame an
//! instance refuses is posted as (D2).

use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::parser::parse_forge;
use sce_build::DocumentLabel;

/// A link of the class `tcp` named `dialed`, with `extra` among its children.
fn link(extra: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="dialed" version="1.0">
  <sce:import as="frame" src="frame.scxml" kind="codec"/>
  <sce:link-class>tcp</sce:link-class>
  <sce:framer ref="frame"/>
  <sce:backpressure>drop</sce:backpressure>
{extra}</scxml>
"##
    )
}

fn parse(text: &str) -> Result<Option<ForgeDocument>, ForgeError> {
    parse_forge(text, DocumentLabel::symmetric("dialed")).map_err(|located| located.error)
}

#[test]
fn a_link_reads_its_bound_and_the_event_its_host_open_posts() {
    let text = link(
        r#"  <sce:instances capacity="3"/>
  <sce:opened event="dialed.opened"/>
"#,
    );
    let Some(ForgeDocument::Link(m)) = parse(&text).expect("the link parses") else {
        panic!("the document is read as a link");
    };
    assert_eq!(m.instances.capacity, Some(3));
    assert_eq!(m.instances.opened.as_deref(), Some("dialed.opened"));
}

/// One row, which raises `dialed.frame` for every frame the framer decodes.
const ROW: &str = r#"  <sce:events>
    <sce:inbound event="dialed.frame"/>
  </sce:events>
"#;

#[test]
fn a_link_reads_the_event_its_refusals_are_posted_as() {
    let text = link(&format!(
        "{ROW}  <sce:instances capacity=\"1\"/>\n  <sce:refused event=\"dialed.refused\"/>\n"
    ));
    let Some(ForgeDocument::Link(m)) = parse(&text).expect("the link parses") else {
        panic!("the document is read as a link");
    };
    assert_eq!(m.instances.refused.as_deref(), Some("dialed.refused"));
    assert!(!m.instances.is_empty());
}

#[test]
fn a_refused_event_of_a_link_that_decodes_no_frame_is_refused() {
    let text = link("  <sce:refused event=\"dialed.refused\"/>\n");
    match parse(&text) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                ..
            } => {
                assert_eq!(element, "<sce:refused>");
                assert_eq!(attr, "event");
                assert_eq!(value, "dialed.refused");
            }
            other => panic!("refused, but not for the event: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("a refusal of a link that decodes nothing is read"),
    }
}

/// The refusal of a link whose `<sce:refused>` names `event`, with `extra`
/// among its children beside the row.
fn refused_twice(event: &str, extra: &str) -> String {
    let text = link(&format!("{ROW}{extra}  <sce:refused event=\"{event}\"/>\n"));
    match parse(&text) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::DuplicateId { what, id, .. } => {
                assert_eq!(id, event);
                what
            }
            other => panic!("refused, but not as an event named twice: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("an event of two records is read"),
    }
}

#[test]
fn a_refused_event_is_no_event_a_row_raises() {
    let what = refused_twice("dialed.frame", "");
    assert!(what.contains("an <sce:inbound> row raises"), "{what}");
}

#[test]
fn a_refused_event_is_neither_the_opened_nor_the_closed_event() {
    let opened = refused_twice("dialed.opened", "  <sce:opened event=\"dialed.opened\"/>\n");
    assert!(opened.contains("<sce:opened> names"), "{opened}");
    let closed = refused_twice("dialed.closed", "  <sce:closed event=\"dialed.closed\"/>\n");
    assert!(closed.contains("<sce:closed> names"), "{closed}");
}

#[test]
fn a_link_that_declares_neither_keeps_no_table_facts() {
    let Some(ForgeDocument::Link(m)) = parse(&link("")).expect("the link parses") else {
        panic!("the document is read as a link");
    };
    assert!(m.instances.is_empty());
}

#[test]
fn a_bound_of_no_instance_is_refused() {
    let text = link("  <sce:instances capacity=\"0\"/>\n");
    match parse(&text) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::AttributeRuleViolated { attr, value, .. } => {
                assert_eq!(attr, "capacity");
                assert_eq!(value, "0");
            }
            other => panic!("refused, but not for the bound: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("a table of no entry is read"),
    }
}
