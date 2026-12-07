// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An `<sce:inbound>` row of a link (docs/adr/0111, D1): `decode` names the
//! codec its event carries the value of, `each` the list field each entry of
//! which is an event of its own, and each `<sce:input>` the value of a flag
//! input of that codec, read from the framer's decoded frame. What the names
//! name is judged where the link's codecs are read; the parse refuses an input
//! of a row that names no codec, and an input bound twice.

use sce_build::forge::error::{ForgeError, ValidationError};
use sce_build::forge::model::{ForgeDocument, LinkModel};
use sce_build::forge::parser::parse_forge;
use sce_build::DocumentLabel;

fn label(name: &str) -> DocumentLabel<'_> {
    DocumentLabel {
        identifier: name,
        diagnostic_label: name,
    }
}

/// A link framed by `header` whose `<sce:events>` holds `rows`.
fn link(rows: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="link" name="session" version="1.0">
  <sce:import as="header" src="header.scxml" kind="codec"/>
  <sce:import as="body" src="body.scxml" kind="codec"/>
  <sce:link-class>tcp</sce:link-class>
  <sce:framer ref="header"/>
  <sce:backpressure>drop</sce:backpressure>
  <sce:events>
    {rows}
  </sce:events>
</scxml>"#
    )
}

fn parsed(rows: &str) -> Result<LinkModel, ForgeError> {
    match parse_forge(&link(rows), label("session")) {
        Ok(Some(ForgeDocument::Link(m))) => Ok(m),
        Ok(other) => panic!("expected a link, got {other:?}"),
        Err(refused) => Err(refused.error),
    }
}

#[test]
fn a_row_reads_its_codec_its_list_and_its_inputs_in_order() {
    let m = parsed(
        r#"<sce:inbound event="peer.said" when="decoded.id === 2" decode="body" each="items">
      <sce:input name="wide" expr="decoded.flags &amp; 1"/>
      <sce:input name="more" expr="decoded.flags &gt;&gt; 1"/>
    </sce:inbound>
    <sce:inbound event="peer.any"/>"#,
    )
    .expect("the link parses");
    let said = &m.inbound[0];
    assert_eq!(said.event, "peer.said");
    assert_eq!(said.when.as_deref(), Some("decoded.id === 2"));
    assert_eq!(said.decode.as_deref(), Some("body"));
    assert_eq!(said.each.as_deref(), Some("items"));
    let inputs: Vec<(&str, &str)> = said
        .inputs
        .iter()
        .map(|input| (input.name.as_str(), input.expr.as_str()))
        .collect();
    assert_eq!(
        inputs,
        vec![
            ("wide", "decoded.flags & 1"),
            ("more", "decoded.flags >> 1")
        ]
    );
    let any = &m.inbound[1];
    assert_eq!(
        (any.decode.as_deref(), any.each.as_deref(), any.inputs.len()),
        (None, None, 0),
        "a row that names nothing carries the framer's value whole"
    );
}

#[test]
fn a_row_that_names_a_list_of_the_framer_names_no_codec() {
    let m = parsed(r#"<sce:inbound event="peer.item" each="items"/>"#).expect("the link parses");
    assert_eq!(m.inbound[0].each.as_deref(), Some("items"));
    assert_eq!(m.inbound[0].decode, None);
}

#[test]
fn an_input_of_a_row_that_names_no_codec_is_refused() {
    let refused = parsed(
        r#"<sce:inbound event="peer.said">
      <sce:input name="wide" expr="decoded.flags"/>
    </sce:inbound>"#,
    )
    .expect_err("an input with no codec to take it is refused");
    match refused {
        ForgeError::Validation(error) => match *error {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                rule,
                ..
            } => {
                assert_eq!(element, "<sce:inbound event=\"peer.said\">");
                assert_eq!(attr, "decode");
                assert!(rule.contains("'wide'"), "the rule names the input: {rule}");
            }
            other => panic!("refused, but not by the row's rule: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

#[test]
fn an_input_bound_twice_is_refused() {
    let refused = parsed(
        r#"<sce:inbound event="peer.said" decode="body">
      <sce:input name="wide" expr="decoded.flags"/>
      <sce:input name="wide" expr="decoded.id"/>
    </sce:inbound>"#,
    )
    .expect_err("an input bound twice is refused");
    match refused {
        ForgeError::Validation(error) => match *error {
            ValidationError::DuplicateId { what, id, .. } => {
                assert_eq!(id, "wide");
                assert_eq!(what, "<sce:input> of <sce:inbound event=\"peer.said\">");
            }
            other => panic!("refused, but not as a duplicate: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}
