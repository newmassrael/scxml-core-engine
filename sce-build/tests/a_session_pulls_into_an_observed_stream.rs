// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A session that pulls into an observed stream (docs/adr/0243, D2 and D4): the
// deployment names the one machine whose sessions may pull into a stream
// (`streams.<name>.pull`), and the build generated with its deployment refuses a
// call whose stream names another, a page whose records are not the stream's
// schemas, and a stream whose schema marks no valid time, each as
// `mesh/codegen-journal-mismatch` placed on the call.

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

/// A seam whose operation pulls, as
/// `backends/rust/seam-conformance/documents/tracker.scxml` declares it.
const TRACKER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="tracker">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="event-schema" src="sce:std/journal/pulled.scxml" as="pulled"/>
  <sce:import kind="event-schema" src="item_changed.scxml" as="changed"/>
  <sce:import kind="event-schema" src="item_removed.scxml" as="removed"/>
  <sce:operation name="changes" result="record:pulled" waits="true" pull="true" page="changed removed">
    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
    <sce:param name="most" type="uint16"/>
    <sce:returns within="5000000us"/>
    <sce:require cond="most &gt; 0"/>
  </sce:operation>
</scxml>
"#;

/// A change of an item, which holds from the source's time of change.
const ITEM_CHANGED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_changed" sce:event-name="tracker.item_changed">
  <datamodel>
    <data id="title" sce:type="string[32]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// A move of an item, which holds from the source's time of change: a record
/// no page of [`TRACKER`] holds.
const ITEM_MOVED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_moved" sce:event-name="tracker.item_moved">
  <datamodel>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The removal of an item, its time of change marked as `marks` says.
fn item_removed(marks: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_removed" sce:event-name="tracker.item_removed">
  <datamodel>
    <data id="at" sce:type="int64" sce:direction="in"{marks}/>
  </datamodel>
</scxml>
"#
    )
}

/// The removal of an item that holds from the source's time of change.
const VALID_FROM: &str = r#" sce:valid-time="from""#;

/// A statechart that pulls the changes of `tracker` into the observed stream
/// `tickets` on `pull`.
const WATCHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="watcher">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="seam" src="tracker.scxml" as="tracker"/>
  <datamodel>
    <data id="most" sce:type="uint16" expr="8"/>
  </datamodel>
  <state id="idle">
    <transition event="pull" target="pulling"/>
  </state>
  <state id="pulling">
    <invoke type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="tickets">
      <param name="most" expr="most"/>
    </invoke>
    <transition event="done.invoke.pull" target="idle"/>
    <transition event="error.seam.contract" target="idle"/>
    <transition event="error.seam.timeout" target="idle"/>
  </state>
</scxml>
"#;

/// The deployment of `watcher`, a pool of one session, beside the observed
/// stream `tickets`, whose entry under `streams:` is `stream`.
fn deployment(stream: &str) -> String {
    format!(
        r#"version: "1.0"
topology:
  cloud:
    machines:
      watcher:
        source: watcher.scxml
        sessions: {{ key_from: none, idle_ms: 1000 }}
streams:
  tickets:
{stream}"#
    )
}

/// The stream `tickets` of both records, pulled by `watcher`.
const PULLED_BY_WATCHER: &str =
    "    schemas: [item_changed.scxml, item_removed.scxml]\n    pull: watcher\n";

/// Generate [`WATCHER`] for Rust with `deploy` as its deployment, beside the
/// seam and its records, the removal's time of change marked as `marks` says;
/// `(ok, output)`.
fn generate_deployed(deploy: &str, marks: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in [
        ("tracker.scxml", TRACKER.to_string()),
        ("item_changed.scxml", ITEM_CHANGED.to_string()),
        ("item_removed.scxml", item_removed(marks)),
        ("item_moved.scxml", ITEM_MOVED.to_string()),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("watcher.scxml");
    std::fs::write(&path, WATCHER).expect("write the watcher");
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(&deploy_path, deploy).expect("write deploy");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("generate")
        .arg("-l")
        .arg("rust")
        .arg("-o")
        .arg(&out_dir)
        .arg("--deploy")
        .arg(&deploy_path)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    )
}

/// The record of the refusal `mesh/codegen-journal-mismatch` in `out`.
fn mismatch(out: &str) -> &str {
    out.lines()
        .find(|row| row.contains("\"code\":\"mesh/codegen-journal-mismatch\""))
        .unwrap_or_else(|| panic!("refused as mesh/codegen-journal-mismatch:\n{out}"))
}

/// The line of the call in [`WATCHER`].
fn call_line() -> usize {
    WATCHER
        .lines()
        .position(|row| row.contains("sce:observes"))
        .expect("written")
        + 1
}

/// docs/adr/0243, D2: a machine pulls into a stream whose `pull:` is the
/// machine, and the refusal of one that is not stands on the call. Red if the
/// deployment is not read for the call, or the refusal carries no place.
#[test]
fn a_session_pulls_only_into_a_stream_its_machine_is_named_to_pull() {
    let (ok, out) = generate_deployed(&deployment(PULLED_BY_WATCHER), VALID_FROM);
    assert!(
        ok,
        "the stream the deployment names the watcher to pull:\n{out}"
    );

    let unnamed = deployment("    schemas: [item_changed.scxml, item_removed.scxml]\n");
    let (ok, out) = generate_deployed(&unnamed, VALID_FROM);
    assert!(!ok, "{out}");
    let record = mismatch(&out);
    assert!(record.contains("whose `pull:` is this"), "{record}");
    let line = call_line();
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "placed on the call, line {line}: {record}"
    );
}

/// docs/adr/0243, D2: the stream's schemas are the union of the page, so a
/// stream short of a record of the page is refused. Red if the build appends a
/// record the stream holds no schema of.
#[test]
fn a_page_whose_records_are_not_the_streams_schemas_is_refused() {
    let short = deployment("    schemas: [item_changed.scxml]\n    pull: watcher\n");
    let (ok, out) = generate_deployed(&short, VALID_FROM);
    assert!(!ok, "{out}");
    let record = mismatch(&out);
    assert!(
        record.contains("`tracker.item_removed`, which is no schema of the stream"),
        "{record}"
    );
}

/// docs/adr/0243, D2: a schema of the stream that no record of the page is
/// is refused, since a pull is the only writer of the stream. Red if the
/// stream may declare a schema its pull never appends.
#[test]
fn a_stream_schema_no_record_of_the_page_is_refused() {
    let wide = deployment(
        "    schemas: [item_changed.scxml, item_removed.scxml, item_moved.scxml]\n    pull: watcher\n",
    );
    let (ok, out) = generate_deployed(&wide, VALID_FROM);
    assert!(!ok, "{out}");
    let record = mismatch(&out);
    assert!(
        record.contains("`tracker.item_moved` is a schema of the stream 'tickets'"),
        "{record}"
    );
}

/// docs/adr/0243, D4: a pulled entry holds from the source's time of change,
/// so a stream whose schema marks no valid time is refused where the machine
/// that pulls into it is generated. Red if a pulled entry may hold from the
/// moment it was pulled.
#[test]
fn a_pulled_stream_whose_schema_marks_no_valid_time_is_refused() {
    let (ok, out) = generate_deployed(&deployment(PULLED_BY_WATCHER), "");
    assert!(!ok, "{out}");
    let record = mismatch(&out);
    assert!(
        record.contains("the schema of `tracker.item_removed`")
            && record.contains("marks no field"),
        "{record}"
    );
}
