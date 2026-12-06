// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The kinds of handle a host holds of what a machine keeps for it
//! (docs/adr/0111, D3) are declared on the document root, one
//! `<sce:host-handle>` each, and reach the model, the page and the page's
//! reader whole; a declaration that no table could be made from is refused
//! where it is written.

use sce_build::forge::error::{ForgeError, ValidationError, XmlError};
use sce_build::forge::model::ForgeDocument;
use sce_build::model::SCXMLModel;
use sce_build::parser::SCXMLParser;

/// A document whose root carries `declarations`, under the one data model a
/// kind is declared in (`a_host_handle_is_held_by_a_variable_of_its_kind`
/// holds the refusal of any other).
fn document(declarations: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" initial="s0">
  {declarations}
  <state id="s0"/>
</scxml>"#
    )
}

const KINDS: &str = r#"<sce:host-handle kind="session" capacity="4" released="session.released"/>
  <sce:host-handle kind="subscriber" capacity="64" scope="session"
                   released="subscriber.released" delivery-ended="subscriber.delivery-ended"/>
  <sce:host-handle kind="query" capacity="16" scope="session" released="query.released"/>"#;

fn parsed(declarations: &str) -> SCXMLModel {
    SCXMLParser::new()
        .parse_string(&document(declarations), "handles")
        .unwrap_or_else(|e| panic!("the document parses: {:?}", e.error))
}

/// The refusal of a document whose root carries `declarations`.
fn refusal(declarations: &str) -> ForgeError {
    SCXMLParser::new()
        .parse_string(&document(declarations), "handles")
        .expect_err("the declarations are refused")
        .error
}

/// The validation refusal `declarations` meet, which the grammar cannot
/// state, so no schema refusal stands before it.
fn validation_refusal(declarations: &str) -> ValidationError {
    match refusal(declarations) {
        ForgeError::Validation(refused) => *refused,
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The scope refusal `declarations` meet: the kind refused and the reason.
fn scope_refusal(declarations: &str) -> (String, String, String) {
    match validation_refusal(declarations) {
        ValidationError::HostHandleScope {
            kind,
            scope,
            detail,
        } => (kind, scope, detail),
        other => panic!("refused as something other than a scope: {other:?}"),
    }
}

#[test]
fn a_document_without_a_host_handle_declares_no_kind() {
    assert!(parsed("").host_handles.is_empty());
}

/// A kind as the document writes it: `kind`, `capacity`, `scope`,
/// `released` and `delivery-ended`, in that order.
type Written<'a> = (&'a str, u32, Option<&'a str>, &'a str, Option<&'a str>);

#[test]
fn each_kind_is_read_in_document_order_with_every_attribute() {
    let m = parsed(KINDS);
    let read: Vec<Written<'_>> = m
        .host_handles
        .iter()
        .map(|h| {
            (
                h.kind.as_str(),
                h.capacity,
                h.scope.as_deref(),
                h.released.as_str(),
                h.delivery_ended.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            ("session", 4, None, "session.released", None),
            (
                "subscriber",
                64,
                Some("session"),
                "subscriber.released",
                Some("subscriber.delivery-ended"),
            ),
            ("query", 16, Some("session"), "query.released", None),
        ]
    );
}

#[test]
fn a_kind_declared_twice_is_refused() {
    let twice = r#"<sce:host-handle kind="session" capacity="4" released="a"/>
  <sce:host-handle kind="session" capacity="8" released="b"/>"#;
    match validation_refusal(twice) {
        ValidationError::DuplicateId { what, id, .. } => {
            assert_eq!(
                (what.as_str(), id.as_str()),
                ("host-handle kind", "session")
            );
        }
        other => panic!("refused as something other than a duplicate: {other:?}"),
    }
}

#[test]
fn a_scope_that_names_no_declared_kind_is_refused() {
    let (kind, scope, detail) = scope_refusal(
        r#"<sce:host-handle kind="session" capacity="4" released="a"/>
  <sce:host-handle kind="subscriber" capacity="8" scope="sesion" released="b"/>"#,
    );
    assert_eq!((kind.as_str(), scope.as_str()), ("subscriber", "sesion"));
    assert_eq!(
        detail,
        "the scope names no kind this document declares; it declares session, subscriber"
    );
}

#[test]
fn a_kind_that_is_its_own_scope_is_refused() {
    let (kind, scope, detail) = scope_refusal(
        r#"<sce:host-handle kind="session" capacity="4" scope="session" released="a"/>"#,
    );
    assert_eq!((kind.as_str(), scope.as_str()), ("session", "session"));
    assert!(detail.contains("session -> session"), "{detail}");
}

#[test]
fn scopes_that_lead_back_are_refused_at_a_kind_on_the_cycle() {
    // `a` leads into the cycle and is not on it, so the refusal names the
    // first kind on it in document order, with the whole cycle.
    let (kind, scope, detail) = scope_refusal(
        r#"<sce:host-handle kind="a" capacity="1" scope="b" released="a.end"/>
  <sce:host-handle kind="b" capacity="1" scope="c" released="b.end"/>
  <sce:host-handle kind="c" capacity="1" scope="b" released="c.end"/>"#,
    );
    assert_eq!((kind.as_str(), scope.as_str()), ("b", "c"));
    assert_eq!(
        detail,
        "the scopes b -> c -> b form a cycle, so no handle of them could be taken first"
    );
}

#[test]
fn a_scope_further_up_that_names_no_kind_is_refused_at_its_own_declaration() {
    let (kind, scope, _) = scope_refusal(
        r#"<sce:host-handle kind="a" capacity="1" scope="b" released="a.end"/>
  <sce:host-handle kind="b" capacity="1" scope="z" released="b.end"/>"#,
    );
    assert_eq!((kind.as_str(), scope.as_str()), ("b", "z"));
}

/// A value the grammar states a rule for is refused by the schema where the
/// schema is checked, and by the parser where it is not; either way, never
/// read.
#[test]
fn a_kind_that_is_no_identifier_and_a_capacity_of_zero_are_refused() {
    for (declaration, attribute) in [
        (
            r#"<sce:host-handle kind="1st" capacity="4" released="a"/>"#,
            "kind",
        ),
        (
            r#"<sce:host-handle kind="session" capacity="0" released="a"/>"#,
            "capacity",
        ),
    ] {
        match refusal(declaration) {
            ForgeError::Validation(refused) => match *refused {
                ValidationError::AttributeRuleViolated { attr, .. } => {
                    assert_eq!(attr, attribute, "{declaration}")
                }
                other => panic!("{declaration}: refused as {other:?}"),
            },
            ForgeError::Xml(XmlError::SchemaValidation(_)) => {}
            other => panic!("{declaration}: refused as {other:?}"),
        }
    }
}

#[test]
fn every_kind_is_on_the_page_and_reads_back_whole() {
    let m = parsed(KINDS);
    let page = sce_build::forge::pseudo::render(&ForgeDocument::Statechart(Box::new(m.clone())))
        .expect("the document renders");
    let lines: Vec<&str> = page
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("host-handle "))
        .collect();
    assert_eq!(
        lines,
        vec![
            "host-handle session capacity 4 released session.released",
            "host-handle subscriber capacity 64 scope session released subscriber.released \
             delivery-ended subscriber.delivery-ended",
            "host-handle query capacity 16 scope session released query.released",
        ],
        "{page}"
    );
    let back = match sce_build::forge::unpseudo::parse(&page).expect("the page reads back") {
        ForgeDocument::Statechart(back) => *back,
        other => panic!("the page read back as {:?}", other.kind()),
    };
    assert_eq!(
        serde_json::to_value(&back.host_handles).expect("serializes"),
        serde_json::to_value(&m.host_handles).expect("serializes"),
    );
}
