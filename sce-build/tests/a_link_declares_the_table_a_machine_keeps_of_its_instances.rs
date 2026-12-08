// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a link declares of the table a machine keeps of its instances
//! (docs/adr/0111, D1, as amended 2026-12-06): `<sce:instances capacity>`, the
//! table's bound, `<sce:opened event>`, the event the host's own open of
//! an instance posts, `<sce:refused event>`, the event each frame an
//! instance refuses is posted as (D2), and `<sce:backpressure event>`, the
//! event the policy `signal-event` tells the events an inbox had no room for
//! by (D2, as amended 2026-12-08).

use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{BackpressurePolicy, ForgeDocument};
use sce_build::forge::parser::parse_forge;
use sce_build::DocumentLabel;

/// A link of the class `tcp` named `dialed` that drops, with `extra` among
/// its children.
fn link(extra: &str) -> String {
    link_with("<sce:backpressure>drop</sce:backpressure>", extra)
}

/// A link of the class `tcp` named `dialed` whose policy is the element
/// `backpressure`, with `extra` among its children.
fn link_with(backpressure: &str, extra: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="dialed" version="1.0">
  <sce:import as="frame" src="frame.scxml" kind="codec"/>
  <sce:link-class>tcp</sce:link-class>
  <sce:framer ref="frame"/>
  {backpressure}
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

/// The policy `signal-event`, which posts `dialed.lost`.
const SIGNALS: &str = r#"<sce:backpressure event="dialed.lost">signal-event</sce:backpressure>"#;

/// Red if the attribute is not read, or is read into another field.
#[test]
fn a_link_reads_the_event_its_signal_event_policy_posts() {
    let text = link_with(SIGNALS, ROW);
    let Some(ForgeDocument::Link(m)) = parse(&text).expect("the link parses") else {
        panic!("the document is read as a link");
    };
    assert_eq!(m.backpressure, BackpressurePolicy::SignalEvent);
    assert_eq!(
        m.instances.backpressure_event.as_deref(),
        Some("dialed.lost")
    );
    assert!(!m.instances.is_empty());
}

/// A link that raises events and signals names the event it signals by: a
/// signal with no event is the policy `drop` under another name. Red if the
/// event is optional under `signal-event`.
#[test]
fn a_link_with_a_row_that_signals_names_its_event() {
    let text = link_with("<sce:backpressure>signal-event</sce:backpressure>", ROW);
    match parse(&text) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::MissingAttribute { element, attr } => {
                assert_eq!(element, "<sce:backpressure>");
                assert_eq!(attr, "event");
            }
            other => panic!("refused, but not for the event it does not name: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("a signal with no event is read"),
    }
}

/// The rule the refusal of `<sce:backpressure event>` of the link `text`
/// states, with the value it refused.
fn backpressure_event_rule(text: &str) -> (String, String) {
    match parse(text) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                rule,
            } => {
                assert_eq!(element, "<sce:backpressure>");
                assert_eq!(attr, "event");
                (rule, value)
            }
            other => panic!("refused, but not for the event: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("the event is read"),
    }
}

/// No other policy posts an event. Red if `drop` or `block` reads one.
#[test]
fn an_event_written_with_another_policy_is_refused() {
    for policy in ["drop", "block"] {
        let element =
            format!("<sce:backpressure event=\"dialed.lost\">{policy}</sce:backpressure>");
        let (rule, value) = backpressure_event_rule(&link_with(&element, ROW));
        assert_eq!(value, "dialed.lost");
        assert!(rule.contains("`signal-event` alone"), "{policy}: {rule}");
    }
}

/// A link with no row raises no event an inbox could have no room for: its
/// policy governs nothing, so it names no event, and `signal-event` with none
/// is read as any policy of such a link is. Red if the event of a link that
/// raises none is read, or if such a link must name one.
#[test]
fn a_link_that_raises_no_event_names_no_event_to_signal_by() {
    let (rule, value) = backpressure_event_rule(&link_with(SIGNALS, ""));
    assert_eq!(value, "dialed.lost");
    assert!(rule.contains("declares an <sce:inbound> row"), "{rule}");

    let unnamed = link_with("<sce:backpressure>signal-event</sce:backpressure>", "");
    let Some(ForgeDocument::Link(m)) = parse(&unnamed).expect("the link parses") else {
        panic!("the document is read as a link");
    };
    assert_eq!(m.backpressure, BackpressurePolicy::SignalEvent);
    assert_eq!(m.instances.backpressure_event, None);
}

/// What the refusal of a link that signals by `event`, with `extra` among its
/// children beside the row, says the event is named by too.
fn signalled_twice(event: &str, extra: &str) -> String {
    let element = format!("<sce:backpressure event=\"{event}\">signal-event</sce:backpressure>");
    match parse(&link_with(&element, &format!("{ROW}{extra}"))) {
        Err(ForgeError::Validation(refusal)) => match *refusal {
            ValidationError::DuplicateId { what, id, .. } => {
                assert_eq!(id, event);
                assert!(what.contains("event of <sce:backpressure>"), "{what}");
                what
            }
            other => panic!("refused, but not as an event named twice: {other:?}"),
        },
        Err(other) => panic!("refused, but not by validation: {other:?}"),
        Ok(_) => panic!("an event of two records is read"),
    }
}

/// An event carries one record, so the event a link signals by is no row's
/// and none its table posts. Red if one of the four is not held.
#[test]
fn the_event_a_link_signals_by_is_no_other_event_of_the_link() {
    let row = signalled_twice("dialed.frame", "");
    assert!(row.contains("an <sce:inbound> row raises"), "{row}");
    let opened = signalled_twice("dialed.opened", "  <sce:opened event=\"dialed.opened\"/>\n");
    assert!(opened.contains("<sce:opened> names"), "{opened}");
    let closed = signalled_twice("dialed.closed", "  <sce:closed event=\"dialed.closed\"/>\n");
    assert!(closed.contains("<sce:closed> names"), "{closed}");
    let refused = signalled_twice(
        "dialed.refused",
        "  <sce:refused event=\"dialed.refused\"/>\n",
    );
    assert!(refused.contains("<sce:refused> names"), "{refused}");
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
