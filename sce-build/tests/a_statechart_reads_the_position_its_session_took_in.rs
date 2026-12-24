// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The position a session has taken in, `_x.position` (docs/adr/0116, "Amendment of
// 2026-12-25", items 9 and 10; docs/SCE_ACCEPTED_SUBSET.md §2.15): a `sce-static`
// statechart reads the greatest position of the entries of the journals its machine
// follows that its session took in, a `uint64`. The Rust machine holds it where the
// document reads it; every other lane, and the Interpreter's lowering, refuses the
// document by its own name. No statement writes it, no initial value reads it, and the
// build generated with its deployment refuses one read by a machine that follows no
// journal, or by a child its machine starts, as `mesh/codegen-journal-mismatch`.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The schema of the fact the rooms say.
const BOOKED: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="room_booked" sce:event-name="room.booked">
  <datamodel>
    <data id="room" sce:type="string[16]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The document of `rooms`, whose sessions say `room.booked` on `book`.
const ROOMS: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="rooms">
  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
  <state id="s">
    <transition event="book" type="internal">
      <send type="sce:journal" event="room.booked">
        <param name="room" expr="'east'"/>
        <param name="at" expr="1700000000000"/>
      </send>
    </transition>
  </state>
</scxml>
"#;

/// A statechart named `name` that takes `room.booked` in its state `s`, whose
/// variable `read`, of the type `ty`, starts at `start`; `body` stands in the
/// transition, on the line of [`line_of`] of its first row, and `more` in the state.
fn statechart(name: &str, ty: &str, start: &str, body: &str, more: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="{name}">
  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
  <datamodel>
    <data id="read" sce:type="{ty}" expr="{start}"/>
  </datamodel>
  <state id="s">
    <transition event="room.booked" type="internal">
      {body}
    </transition>
    {more}
  </state>
</scxml>
"#
    )
}

/// What a session does with the position: keeps it.
const KEEP: &str = r#"<assign location="read" expr="_x.position"/>"#;

/// The probe that keeps the position it reads.
fn probe() -> String {
    statechart("probe", "uint64", "0", KEEP, "")
}

/// The line of `doc` whose row holds `written`.
fn line_of(doc: &str, written: &str) -> usize {
    doc.lines()
        .position(|row| row.contains(written))
        .unwrap_or_else(|| panic!("`{written}` is written in:\n{doc}"))
        + 1
}

/// A deployment whose keyed pool `probe` holds `follows`, a `follows:` row or
/// nothing, beside a pool `rooms` that keeps a journal.
fn deployment(follows: &str) -> String {
    format!(
        r#"version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 1000 }}
        journal: true
      probe:
        source: probe.scxml
        sessions: {{ key_from: data.room, idle_ms: 1000 }}
{follows}"#
    )
}

/// The row by which the probe follows the rooms.
const FOLLOWS: &str = "        follows: [rooms]\n";

/// The text of every file under `dir`, at any depth.
fn written_under(dir: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).expect("read out").flatten() {
        let path = entry.path();
        if path.is_dir() {
            text.push_str(&written_under(&path));
        } else if let Ok(read) = std::fs::read_to_string(&path) {
            text.push_str(&read);
        }
    }
    text
}

/// Run `sce-codegen <command>` on `doc` as `probe.scxml`, beside the rooms,
/// their schema and `others`, with `deploy` as its deployment when one is given;
/// `(ok, output, every file written, joined)`.
fn run(
    command: &[&str],
    doc: &str,
    others: &[(&str, &str)],
    deploy: Option<&str>,
) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let beside = [("room_booked.scxml", BOOKED), ("rooms.scxml", ROOMS)];
    for (name, text) in beside.iter().chain(others) {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write the probe");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let mut codegen = Command::new(sce_codegen_bin());
    codegen
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(command);
    if command[0] == "generate" {
        codegen.arg("-o").arg(&out_dir);
    }
    if let Some(deploy) = deploy {
        let deploy_path = dir.path().join("deploy.yaml");
        std::fs::write(&deploy_path, deploy).expect("write deploy");
        codegen.arg("--deploy").arg(&deploy_path);
    }
    let output = codegen.arg(&path).output().expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written_under(&out_dir),
    )
}

/// The record of `code` in `out`, placed on `line`.
fn refused_at(out: &str, code: &str, line: usize) -> String {
    let record = out
        .lines()
        .find(|row| row.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("refused as {code}:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} stands on line {line}: {record}"
    );
    record.to_string()
}

/// Item 9: the judge reads the position as a `uint64`, in a statement and in a
/// guard, and a place of another type does not take it. Red if it is typed as
/// anything else.
#[test]
fn the_position_is_read_as_a_uint64() {
    let guarded = statechart(
        "probe",
        "uint64",
        "0",
        r#"<if cond="_x.position &gt; read"><assign location="read" expr="_x.position + 1"/></if>"#,
        "",
    );
    for doc in [probe(), guarded] {
        let (ok, out, _) = run(&["check"], &doc, &[], None);
        assert!(ok, "the judge reads the position:\n{out}");
    }
    let (ok, out, _) = run(
        &["check"],
        &statechart("probe", "bool", "false", KEEP, ""),
        &[],
        None,
    );
    assert!(!ok, "a `bool` takes no position:\n{out}");
}

/// Item 9: the Rust machine holds the greatest position it was told where its
/// document reads it, and nothing where it reads none. Red if the policy drops
/// the seam the host tells it by, or a machine that reads none holds a position.
#[test]
fn a_rust_machine_holds_the_position_its_document_reads() {
    let (ok, out, rust) = run(&["generate", "-l", "rust"], &probe(), &[], None);
    assert!(ok, "Rust generates the machine:\n{out}");
    for held in [
        "    sce_position: u64,\n",
        "fn took_position(&mut self, position: u64) {",
        "self.sce_position = self.sce_position.max(position);",
    ] {
        assert!(rust.contains(held), "no `{held}` in:\n{rust}");
    }
    assert!(!rust.contains("sce_now_ms"), "it reads no instant:\n{rust}");

    let reads_none = statechart(
        "probe",
        "uint64",
        "0",
        r#"<assign location="read" expr="read + 1"/>"#,
        "",
    );
    let (ok, out, rust) = run(&["generate", "-l", "rust"], &reads_none, &[], None);
    assert!(ok, "Rust generates the machine:\n{out}");
    for absent in ["sce_position", "took_position"] {
        assert!(!rust.contains(absent), "`{absent}` in:\n{rust}");
    }
}

/// Item 10: every other lane refuses the document by its own name, at the read;
/// so does the Interpreter's lowering. Red if a lane takes the
/// read: its machine would name a value nobody tells it.
#[test]
fn every_lane_but_rust_refuses_a_read_of_the_position() {
    let doc = probe();
    let line = line_of(&doc, "_x.position");
    for &language in Language::ALL {
        if language == Language::Rust {
            continue;
        }
        let lane = language.canonical_name();
        let mut command = vec!["generate", "-l", lane];
        if language == Language::Go {
            command.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (ok, out, _) = run(&command, &doc, &[], None);
        assert!(!ok, "{lane} is told no position:\n{out}");
        let record = refused_at(&out, "generate/unsupported-feature", line);
        assert!(
            record.contains("`_x.position` in 'probe'") && record.contains("--lang rust"),
            "{lane}: {record}"
        );
    }
    let bare = doc.replace(
        r#"  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
"#,
        "",
    );
    let refused = sce_build::forge::static_js::lower_source(&bare, "probe")
        .expect_err("the Interpreter is told no position");
    assert!(
        format!("{refused:?}").contains("`_x.position` in 'probe'"),
        "{refused:?}"
    );
}

/// Item 10: the position is the platform's, so no statement writes it, and a
/// variable's initial value, computed before the session took anything in, reads
/// none. Red if either is taken.
#[test]
fn no_statement_writes_the_position_and_no_initial_value_reads_it() {
    let written = statechart(
        "probe",
        "uint64",
        "0",
        r#"<assign location="_x.position" expr="1"/>"#,
        "",
    );
    let (ok, out, _) = run(&["check"], &written, &[], None);
    assert!(!ok, "{out}");
    let line = line_of(&written, r#"location="_x.position""#);
    refused_at(&out, "scxml/static-datamodel-rule", line);

    let started = statechart("probe", "uint64", "_x.position", KEEP, "");
    let (ok, out, _) = run(&["check"], &started, &[], None);
    assert!(!ok, "{out}");
    let line = line_of(&started, r#"<data id="read""#);
    let record = refused_at(&out, "scxml/static-datamodel-rule", line);
    assert!(record.contains("initial value"), "{record}");
}

/// Item 10: a machine that follows a journal reads the position its session took
/// in, and one the deployment gives no journal to follow is refused at the read,
/// since it would read `0` for ever. Red if the deployment is not read for it, or
/// the refusal carries no place.
#[test]
fn a_machine_that_follows_no_journal_reads_no_position() {
    let doc = probe();
    let (ok, out, rust) = run(
        &["generate", "-l", "rust"],
        &doc,
        &[],
        Some(&deployment(FOLLOWS)),
    );
    assert!(ok, "a follower reads the position:\n{out}");
    assert!(rust.contains("sce_position"), "{rust}");

    let (ok, out, _) = run(
        &["generate", "-l", "rust"],
        &doc,
        &[],
        Some(&deployment("")),
    );
    assert!(!ok, "{out}");
    let line = line_of(&doc, "_x.position");
    let record = refused_at(&out, "mesh/codegen-journal-mismatch", line);
    assert!(record.contains("follows no journal"), "{record}");
}

/// Item 10: the entries a session takes in are its own machine's, so a child that
/// machine starts, or a child of that child, would read `0` for ever: the
/// follower is refused on the `<invoke>` that starts it, naming the child. With no
/// deployment the parent is generated. Red if the read of a child is not recorded
/// on its `<invoke>`, is dropped a level down, or is not asked of.
#[test]
fn a_child_that_reads_the_position_is_refused_on_its_invoke() {
    let starting = |name: &str, child: &str| {
        statechart(
            name,
            "uint64",
            "0",
            r#"<assign location="read" expr="read + 1"/>"#,
            &format!(r#"<invoke type="scxml" id="job" src="{child}.scxml"/>"#),
        )
    };
    let reads = |name: &str| statechart(name, "uint64", "0", KEEP, "");
    let parent = starting("probe", "kid");
    let line = line_of(&parent, "<invoke");
    let (reading, between) = (reads("kid"), starting("kid", "grandkid"));
    let below = reads("grandkid");
    for others in [
        &[("kid.scxml", reading.as_str())][..],
        &[
            ("kid.scxml", between.as_str()),
            ("grandkid.scxml", below.as_str()),
        ][..],
    ] {
        let (ok, out, _) = run(
            &["generate", "-l", "rust"],
            &parent,
            others,
            Some(&deployment(FOLLOWS)),
        );
        assert!(!ok, "{out}");
        let record = refused_at(&out, "mesh/codegen-journal-mismatch", line);
        assert!(record.contains("the child 'kid'"), "{record}");
        assert!(record.contains("<param>"), "{record}");

        let (ok, out, _) = run(&["generate", "-l", "rust"], &parent, others, None);
        assert!(ok, "no deployment says what it follows:\n{out}");
    }
}
