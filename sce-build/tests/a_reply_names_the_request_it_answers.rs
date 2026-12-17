// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `<send sce:answers="<text expr>">` (docs/adr/0240; docs/SCE_ACCEPTED_SUBSET.md §2.15): a reply
// names the request it answers by the `_event.invokeid` the document kept, the Correlation
// Identifier of SCE_MESH.md section 10.7. Before it a reply carried the invokeid of the event being
// processed and nothing else, so a request answered in a later macrostep was answered by the id
// of whatever event let the answer go.
//
// It is taken on a send whose event the target's peer table lists as a reply and refused where it
// is written on any other, under any data model but `sce-static`, and by every lane whose send does
// not print it. tests/server's a_request_is_answered_later_by_the_id_it_came_with runs the machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::standard_host::HostLane;
use sce_build::generator::Language;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A statechart under `datamodel` whose one transition makes `send`, which is on its line 12.
fn machine(datamodel: &str, send: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}">
  <datamodel>
    <data id="asked" sce:type="string[36]" expr="'kept'"/>
    <data id="n" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="n" expr="1"/>
      <!-- The send under test. -->
      {send}
    </transition>
  </state>
</scxml>
"##
    )
}

/// Whether `sce-codegen <args>` on `doc` succeeded, and what it said.
fn run(args: &[&str], doc: &str, out_dir: Option<&Path>) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args);
    if let Some(out_dir) = out_dir {
        command.arg("-o").arg(out_dir);
    }
    let out = command.arg(&path).output().expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

fn check(doc: &str) -> (bool, String) {
    run(&["check", "-l", "rust"], doc, None)
}

/// The machine `doc` generates in Rust.
fn rust(doc: &str) -> String {
    let out_dir = tempdir().expect("tempdir");
    let (ok, said) = run(&["generate", "-l", "rust"], doc, Some(out_dir.path()));
    assert!(ok, "the Rust machine is generated:\n{said}");
    std::fs::read_to_string(out_dir.path().join("probe_sm.rs")).expect("the machine is written")
}

/// A reply to a peer the document writes, and one to an instance of an open machine a computed
/// target names, are taken. Turns red if the judge refuses either.
#[test]
fn a_reply_to_a_peer_names_the_request_it_answers() {
    for send in [
        r##"<send target="#client" event="service.response.take" sce:answers="asked"/>"##,
        r##"<send targetexpr="asked" sce:targets="mesh://phone/{instance}" event="service.response.take" sce:answers="asked"/>"##,
    ] {
        let (ok, said) = check(&machine("sce-static", send));
        assert!(ok, "{send}\n{said}");
    }
}

/// The Rust send computes the request it names from the machine's fields and hands it to the host
/// as the send's invokeid; a send that names none hands over the one of the event being processed,
/// as before. Turns red if the template drops the attribute or applies it to every send.
#[test]
fn the_rust_send_carries_out_the_request_it_names() {
    let computed = "invoke_id: _send_answers.clone(),";
    let current = "invoke_id: self.pending_event_invokeid.to_string(),";
    let named = rust(&machine(
        "sce-static",
        r##"<send target="#client" event="service.response.take" sce:answers="asked"/>"##,
    ));
    assert!(named.contains(computed) && !named.contains(current));
    assert!(named.contains("let _send_answers: String ="));
    let bare = rust(&machine(
        "sce-static",
        r##"<send target="#client" event="service.response.take"/>"##,
    ));
    assert!(bare.contains(current) && !bare.contains("_send_answers"));
}

/// An operation that fails in the expression is an argument that cannot be evaluated: the Rust send
/// is not made. Turns red if the failure is dropped and the reply sent with an empty id.
#[test]
fn a_request_that_cannot_be_computed_keeps_the_reply_from_being_sent() {
    let machine = rust(&machine(
        "sce-static",
        r##"<send target="#client" event="service.response.take" sce:answers="n + 1 === 2 ? asked : ''"/>"##,
    ));
    assert!(machine.contains("<send> sce:answers could not be evaluated"));
}

/// A send that is no reply of the target's peer table has no request to answer: an event of
/// another pattern, no target, a target in the session or at its parent, an event computed when
/// the send runs, and a computed target that is no instance of an open machine. Each is refused at
/// the attribute. Turns red if the judge takes one, which would then drop the name in silence.
#[test]
fn a_send_that_is_no_reply_to_a_peer_is_refused() {
    for send in [
        r##"<send target="#client" event="reminded" sce:answers="asked"/>"##,
        r##"<send event="service.response.take" sce:answers="asked"/>"##,
        r##"<send target="#_internal" event="service.response.take" sce:answers="asked"/>"##,
        r##"<send target="#_parent" event="service.response.take" sce:answers="asked"/>"##,
        r##"<send target="#client" eventexpr="asked" sce:answers="asked"/>"##,
        r##"<send targetexpr="asked" sce:targets="#_parent" event="service.response.take" sce:answers="asked"/>"##,
    ] {
        let (ok, said) = check(&machine("sce-static", send));
        assert!(!ok, "{send} was taken:\n{said}");
        assert!(
            said.contains("scxml/static-datamodel-rule")
                && said.contains("names the request a reply answers")
                && said.contains("\"line\":12"),
            "{send}\n{said}"
        );
    }
}

/// The name of a request is a text: a number, and a value the document does not declare, are
/// refused where they are written. Turns red if the expression is not judged.
#[test]
fn a_request_named_by_no_text_is_refused() {
    for expr in ["n", "nobody"] {
        let send = format!(
            r##"<send target="#client" event="service.response.take" sce:answers="{expr}"/>"##
        );
        let (ok, said) = check(&machine("sce-static", &send));
        assert!(!ok, "{send} was taken:\n{said}");
        assert!(said.contains("\"line\":12"), "{said}");
    }
}

/// An attribute that names nothing, and one under a data model whose engine no lane hands it to,
/// are refused where they are written. Turns red if either is read as a send without it.
#[test]
fn an_empty_name_and_another_data_model_are_refused() {
    let (ok, said) = check(&machine(
        "sce-static",
        r##"<send target="#client" event="service.response.take" sce:answers=" "/>"##,
    ));
    assert!(!ok, "{said}");
    assert!(said.contains("validation/empty-value"), "{said}");

    let doc = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript">
  <state id="s">
    <transition event="go" type="internal">
      <send target="#client" event="service.response.take" sce:answers="_event.invokeid"/>
    </transition>
  </state>
</scxml>
"##;
    let (ok, said) = check(doc);
    assert!(!ok, "{said}");
    assert!(
        said.contains("scxml/static-datamodel-rule") && said.contains("sce:answers"),
        "{said}"
    );
}

/// A lane whose send carries out only the invokeid of the event being processed refuses a document
/// that names another, by its name. Turns red if a lane generates the send and drops the name.
#[test]
fn a_lane_that_does_not_print_it_refuses_it_by_name() {
    let doc = machine(
        "sce-static",
        r##"<send target="#client" event="service.response.take" sce:answers="asked"/>"##,
    );
    for language in Language::ALL.iter().filter(|l| **l != Language::Rust) {
        let lane = HostLane::Generated(*language).wire_name();
        let out_dir = tempdir().expect("tempdir");
        let (ok, said) = run(&["generate", "-l", lane], &doc, Some(out_dir.path()));
        assert!(!ok, "{lane} generated it:\n{said}");
        assert!(
            said.contains("generate/unsupported-feature") && said.contains("sce:answers"),
            "{lane}:\n{said}"
        );
    }
}
