// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A state that takes a journal (docs/adr/0243, D5): `sce:takes` on a state names
// the journals whose entries a follower is handed while its configuration holds
// the state. The Rust machine is generated with the table of the states each
// journal is taken in (`StatePolicy::TAKES`); the build generated with its
// deployment refuses a state that takes a journal its machine does not follow,
// as `mesh/codegen-journal-mismatch` placed on the state, and a blank
// `sce:takes` is refused where it is written.

use std::path::{Path, PathBuf};
use std::process::Command;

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

/// A follower of the rooms whose state `taking` carries `takes`, a `sce:takes`
/// attribute or nothing: a booking it takes there leaves it for `away`, which
/// takes nothing named, and `back` returns it.
fn probe(takes: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="taking" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
  <datamodel>
    <data id="booked" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="taking"{takes}>
    <transition event="room.booked" target="away">
      <assign location="booked" expr="booked + 1"/>
    </transition>
  </state>
  <state id="away">
    <transition event="back" target="taking"/>
  </state>
</scxml>
"#
    )
}

/// A deployment whose keyed pool `probe` follows `follows`, beside a pool
/// `rooms` that keeps a journal.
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
        follows: [{follows}]
"#
    )
}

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

/// Generate `doc` as `probe.scxml` for Rust, beside the rooms and their schema,
/// with `deploy` as its deployment when one is given; `(ok, output, every file
/// written, joined)`.
fn generate(doc: &str, deploy: Option<&str>) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in [("room_booked.scxml", BOOKED), ("rooms.scxml", ROOMS)] {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write the probe");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let mut command = Command::new(sce_codegen_bin());
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("generate")
        .arg("-l")
        .arg("rust")
        .arg("-o")
        .arg(&out_dir);
    if let Some(deploy) = deploy {
        let deploy_path = dir.path().join("deploy.yaml");
        std::fs::write(&deploy_path, deploy).expect("write deploy");
        command.arg("--deploy").arg(&deploy_path);
    }
    let output = command.arg(&path).output().expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written_under(&out_dir),
    )
}

/// The statement of the policy's `TAKES` in `written`, up to its end.
fn takes_of(written: &str) -> &str {
    let start = written
        .find("const TAKES")
        .unwrap_or_else(|| panic!("the policy states TAKES:\n{written}"));
    let end = written[start..].find("];").expect("the statement ends") + start;
    &written[start..end]
}

/// The line of the state `taking` in `doc`.
fn taking_line(doc: &str) -> usize {
    doc.lines()
        .position(|row| row.contains(r#"<state id="taking""#))
        .expect("written")
        + 1
}

/// docs/adr/0243, D5: a state that takes a journal its machine follows is
/// generated, and the policy lists the state under the journal, and no state
/// that names none; a document whose states name no journal states no table,
/// so every entry is taken in every configuration. Red if the build drops the
/// attribute, or lists a state that does not take the journal.
#[test]
fn a_state_that_takes_a_followed_journal_is_listed_under_it() {
    let (ok, out, written) = generate(&probe(r#" sce:takes="rooms""#), Some(&deployment("rooms")));
    assert!(
        ok,
        "a state that takes the journal its machine follows:\n{out}"
    );
    let takes = takes_of(&written);
    assert!(takes.contains("\"rooms\""), "{takes}");
    assert!(takes.contains("ProbeState::Taking"), "{takes}");
    assert!(!takes.contains("ProbeState::Away"), "{takes}");

    let (ok, out, written) = generate(&probe(""), Some(&deployment("rooms")));
    assert!(ok, "a follower whose states name no journal:\n{out}");
    assert!(
        !written.contains("const TAKES"),
        "a document whose states take no journal states no table"
    );
}

/// docs/adr/0243, D5: a state takes only a journal its machine follows, and
/// the refusal stands on the state. Red if the deployment is not read for
/// `sce:takes`, or the refusal carries no place.
#[test]
fn a_state_that_takes_a_journal_its_machine_does_not_follow_is_refused() {
    let doc = probe(r#" sce:takes="rooms lobby""#);
    let (ok, out, _) = generate(&doc, Some(&deployment("rooms")));
    assert!(!ok, "{out}");
    let record = out
        .lines()
        .find(|row| row.contains("\"code\":\"mesh/codegen-journal-mismatch\""))
        .unwrap_or_else(|| panic!("refused as mesh/codegen-journal-mismatch:\n{out}"));
    assert!(record.contains("takes the journal 'lobby'"), "{record}");
    let line = taking_line(&doc);
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "placed on the state, line {line}: {record}"
    );
}

/// docs/adr/0243, D5: a `sce:takes` that names no journal says nothing a
/// configuration could take, and is refused where it is written, with or
/// without a deployment. Red if a blank value is read as naming none.
#[test]
fn a_blank_takes_is_refused_where_it_is_written() {
    let doc = probe(r#" sce:takes="  ""#);
    for deploy in [None, Some(deployment("rooms"))] {
        let (ok, out, _) = generate(&doc, deploy.as_deref());
        assert!(
            !ok && out.contains("\"code\":\"validation/empty-value\"") && out.contains("sce:takes"),
            "refused as validation/empty-value:\n{out}"
        );
    }
}
