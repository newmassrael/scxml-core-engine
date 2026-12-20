// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A link's host opens instances on its own and posts the event
//! `<sce:opened>` names for each (docs/adr/0111, D1). The open is the handle
//! event of the instance, and a handle event no transition takes closes its
//! instance as unclaimed, so a machine that imports such a link with no
//! transition able to take the event closes every instance the moment it
//! opens. The document is refused where it is read, at the link's import, as
//! `validation/link-opened-untaken`, by every route that reads a document,
//! generation among them.
//!
//! The committed machine is
//! `tests/forge/conformance/link_events/stream_peer_server.scxml`, which
//! claims each instance of `stream_peer_link.scxml`. Each other document is
//! written beside copies of that link and its codecs.

use std::path::{Path, PathBuf};

use sce_build::event_descriptor::attribute_matches;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::generator::Language;
use sce_build::model::SCXMLModel;
use sce_build::parser::SCXMLParser;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};
use tempfile::tempdir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// The link the documents here import and the codecs it reads.
const LINK: &[&str] = &[
    "stream_peer_link.scxml",
    "stream_peer_header.scxml",
    "stream_peer_short.scxml",
    "stream_peer_bulk.scxml",
];

/// The event the link's host posts for each instance it opens.
const OPENED: &str = "peer.opened";

/// A `sce-static` document that imports the committed link as `peer` on its
/// third line, whose state `serving` holds `body`.
fn document(body: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="server" initial="serving">
  <sce:import kind="link" src="stream_peer_link.scxml" as="peer"/>
  <state id="serving">{body}</state>
</scxml>"#
    )
}

/// The line `document` writes the link's import on.
const IMPORT_LINE: u32 = 3;

/// `text` written to a file of its own beside copies of the committed link
/// and its codecs, and the path it was written to, in the directory the
/// caller holds.
fn beside(dir: &Path, text: &str) -> PathBuf {
    for name in LINK {
        std::fs::copy(fixtures().join(name), dir.join(name)).expect("copy a document");
    }
    let path = dir.join("server.scxml");
    std::fs::write(&path, text).expect("write the document");
    path
}

/// `text` parsed from a file of its own beside the committed link.
fn read(text: &str) -> Result<SCXMLModel, Located<ForgeError>> {
    let dir = tempdir().expect("a scratch directory");
    let path = beside(dir.path(), text);
    SCXMLParser::new().parse_file(path.to_str().expect("a utf-8 path"))
}

/// The refusal of `text`, which must be the open no transition takes: the
/// import it names, the event, the link, and the line it is placed on.
fn untaken(refused: Located<ForgeError>) -> (String, String, String, Option<u32>) {
    let line = refused.location.line;
    match refused.error {
        ForgeError::Validation(why) => match *why {
            ValidationError::LinkOpenedUntaken {
                construct,
                event,
                link,
            } => (construct, event, link, line),
            other => panic!("refused, but not for an open no transition takes: {other:?}"),
        },
        other => panic!("refused by something other than validation: {other:?}"),
    }
}

/// The committed machine claims each instance its host opens, and is read.
/// Red if the rule reads a transition that takes the open as none.
#[test]
fn the_committed_server_claims_every_instance_its_host_opens() {
    let path = fixtures().join("stream_peer_server.scxml");
    let model = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|refused| panic!("the server is read: {:?}", refused.error));
    let kinds: Vec<(&str, Option<&str>)> = model
        .link_kinds
        .iter()
        .map(|kind| (kind.alias.as_str(), kind.opened.as_deref()))
        .collect();
    assert_eq!(kinds, vec![("peer", Some(OPENED))]);
}

/// A machine with no transition that takes the open is refused at the link's
/// import, naming the link, the event and that every instance is closed when
/// it opens. Red if `refuse_untaken_opens` is not called where a document is
/// read, or places its refusal anywhere but the import.
#[test]
fn a_machine_no_transition_of_which_takes_the_open_is_refused_at_the_import() {
    let refused = read(&document(r#"<transition event="peer.closed"/>"#))
        .expect_err("a machine that claims no instance is refused");
    let message = refused.error.to_string();
    let code = refused.error.to_diagnostics()[0].code.as_str();
    assert_eq!(code, "validation/link-opened-untaken");
    let (construct, event, link, line) = untaken(refused);
    assert_eq!(construct, r#"<sce:import kind="link" as="peer">"#);
    assert_eq!(event, OPENED);
    assert_eq!(link, "stream_peer_link");
    assert_eq!(line, Some(IMPORT_LINE));
    assert!(
        message.contains("every instance the host opens is closed as unclaimed"),
        "{message}"
    );
}

/// The committed machine with its transition on the open taken away is
/// refused the same way. Red if the fixture no longer stands for the machine
/// the rule is about.
#[test]
fn the_committed_server_without_its_open_is_refused() {
    let committed = std::fs::read_to_string(fixtures().join("stream_peer_server.scxml"))
        .expect("read the server");
    let unclaimed = committed.replace(r#"<transition event="peer.opened"/>"#, "");
    assert_ne!(unclaimed, committed, "the copy takes the transition away");
    let import_line = unclaimed
        .lines()
        .position(|line| line.contains("<sce:import kind=\"link\""))
        .map(|index| u32::try_from(index + 1).expect("a short document"));
    let (_, event, link, line) =
        untaken(read(&unclaimed).expect_err("the server that claims nothing is refused"));
    assert_eq!(
        (event.as_str(), link.as_str()),
        (OPENED, "stream_peer_link")
    );
    assert_eq!(line, import_line);
}

/// The refusal is the generator's too: a machine that claims no instance is
/// generated by no lane. It is a statechart, so generation reads it as one
/// (`compile_scxml_lang_typed`): `compile_forge_file` is the route of a
/// forge document, and refuses a statechart as the wrong pipeline before any
/// rule reads it. Red if the rule runs on a route generation does not take.
#[test]
fn generation_refuses_a_machine_that_claims_no_instance() {
    let dir = tempdir().expect("a scratch directory");
    let path = beside(dir.path(), &document(""));
    for language in [Language::Rust, Language::C11] {
        let refused = compile_scxml_lang_typed(
            path.to_str().expect("a utf-8 path"),
            &find_template_dir_for(language),
            language,
        )
        .err()
        .unwrap_or_else(|| panic!("{language:?} generates no machine that claims nothing"));
        let (_, event, _, line) = untaken(refused);
        assert_eq!(event, OPENED, "{language:?}");
        assert_eq!(line, Some(IMPORT_LINE), "{language:?}");
    }
}

/// An open is taken by any descriptor that matches it, a prefix and `*`
/// included, in any state of the machine, nested or not. Red if the rule
/// compares the event with each descriptor as text, or reads only the
/// transitions of the states at the top.
#[test]
fn an_open_taken_by_any_matching_descriptor_in_any_state_is_claimed() {
    for body in [
        r#"<transition event="peer.opened"/>"#,
        r#"<transition event="peer.closed peer.opened"/>"#,
        r#"<transition event="peer"/>"#,
        r#"<transition event="peer.*"/>"#,
        r#"<transition event="*"/>"#,
        r#"<state id="inner"><transition event="peer.opened"/></state>"#,
    ] {
        read(&document(body))
            .unwrap_or_else(|refused| panic!("{body} claims the open: {:?}", refused.error));
    }
}

/// A descriptor that names another event, or a longer one, takes no open.
/// Red if the rule takes a descriptor the event only begins with.
#[test]
fn a_descriptor_that_does_not_match_the_open_does_not_claim_it() {
    for body in [
        r#"<transition event="peer.opened.late"/>"#,
        r#"<transition event="peer.open"/>"#,
        r#"<transition event="opened"/>"#,
    ] {
        let (_, event, _, _) = untaken(
            read(&document(body)).expect_err("a transition that does not match claims nothing"),
        );
        assert_eq!(event, OPENED, "{body}");
    }
}

/// A dial's completion is the machine's own ask, made in a state of its
/// choosing, so one it lets go untaken is not refused: the committed dialer
/// asks for a dial no transition takes the completion of, and is read. Red
/// if the rule is widened to a dial's completion.
#[test]
fn a_dial_whose_completion_no_transition_takes_is_not_refused() {
    let path = fixtures().join("link_events_dialer.scxml");
    let model = SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|refused| panic!("the dialer is read: {:?}", refused.error));
    let taken = model.states.values().any(|state| {
        state
            .transitions
            .iter()
            .any(|transition| attribute_matches(&transition.event, "done.invoke.unheeded"))
    });
    assert!(!taken, "the dialer lets the dial 'unheeded' go untaken");
}
