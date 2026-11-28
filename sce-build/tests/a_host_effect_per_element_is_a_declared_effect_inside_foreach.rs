// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host effect per element is a declared effect inside `<foreach>` (docs/adr/0167,
//! D3 and D6): under `datamodel="sce-static"` a `<sce:action>` stands wherever
//! executable content stands, inside `<foreach>` and `<if>` at any depth, its
//! arguments typed over the scope it stands in, a loop's `item`, `index` and
//! `sce:key` among them, and its signature registered as a direct call's is. Under
//! any other data model the placement stays refused, a `released-by` stays on a
//! direct child of an `<onentry>`, a record is no argument, and a loop's call is
//! held to the one signature of its name.
//!
//! A backend that lowers no call inside a loop or a branch yet refuses the document
//! by name (D5); the Interpreter, which runs the document's own content, lowers it.
//!
//! # What was wrong
//!
//! Measured in the code on 2026-11-29: `check_placement` refused every
//! `<sce:action>` nested in an `<if>` or a `<foreach>` as
//! `validation/native-action-placement` under every data model, because "its call
//! site is conditional or iterated, which v1 does not lower", though under
//! `sce-static` an argument is any typed expression over the scope.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::model::ForgeKind;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The record a loop over `lines` holds: `count` (`uint32`) and `sum` (`int32`).
const RECORD: &str = "schema_total.scxml";

/// What one run of `sce-codegen` answered.
struct Run {
    ok: bool,
    stdout: String,
    /// stderr, then stdout.
    out: String,
}

/// `sce-codegen <args…> probe.scxml` in a directory that holds `document` as
/// `probe.scxml` and the record it imports.
fn run(args: &[&str], document: &str) -> Run {
    let dir = tempdir().expect("tempdir");
    std::fs::copy(
        repo_root()
            .join("sce-build/tests/fixtures/static_datamodel")
            .join(RECORD),
        dir.path().join(RECORD),
    )
    .expect("copy the record");
    let probe = dir.path().join("probe.scxml");
    std::fs::write(&probe, document).expect("write the probe");
    let out_dir = tempdir().expect("tempdir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&probe);
    if matches!(args.first(), Some(&"generate") | Some(&"lower")) {
        command.arg("-o").arg(out_dir.path());
    }
    let output = command.output().expect("invoke sce-codegen");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    Run {
        ok: output.status.success(),
        out: String::from_utf8_lossy(&output.stderr).into_owned() + &stdout,
        stdout,
    }
}

/// A `sce-static` statechart whose one state, `idle`, holds `body`, over
/// `lines` (records of [`RECORD`]), `marks` (numbers), `totals` (a map of
/// numbers) and `pending`, a number.
fn static_statechart(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="host_each_probe">
  <sce:import kind="event-schema" src="schema_total.scxml" as="Total"/>
  <datamodel>
    <data id="lines" sce:type="list&lt;record:Total&gt;[4]"/>
    <data id="marks" sce:type="list&lt;uint8&gt;[4]"/>
    <data id="totals" sce:type="map&lt;uint8, int32&gt;[4]"/>
    <data id="pending" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    {body}
  </state>
</scxml>
"#
    )
}

/// A call per staged record, with a field of each and its position, then the
/// final call once (docs/adr/0167, D3's example).
const OVER_RECORDS: &str = r#"<transition event="drain">
      <foreach array="lines" item="line" index="i">
        <sce:action name="send_reply" effect="duty">
          <sce:arg name="count" expr="line.count"/>
          <sce:arg name="sum" expr="line.sum"/>
          <sce:arg name="position" expr="i"/>
        </sce:action>
      </foreach>
      <sce:action name="send_final" effect="duty"/>
    </transition>"#;

/// A call per entry of a map, with its key and its value.
const OVER_A_MAP: &str = r#"<transition event="tell">
      <foreach array="totals" item="value" sce:key="key">
        <sce:action name="tell_total" effect="notice">
          <sce:arg name="key" expr="key"/>
          <sce:arg name="value" expr="value"/>
        </sce:action>
      </foreach>
    </transition>"#;

/// A call in each branch of an `<if>`.
const IN_A_BRANCH: &str = r#"<transition event="maybe">
      <if cond="pending &gt; 0">
        <sce:action name="tell_pending" effect="notice">
          <sce:arg name="pending" expr="pending"/>
        </sce:action>
      <else/>
        <sce:action name="tell_none" effect="notice"/>
      </if>
    </transition>"#;

/// A call two loops deep, reading both loops' variables.
const TWO_LOOPS_DEEP: &str = r#"<transition event="cross">
      <foreach array="lines" item="line">
        <foreach array="marks" item="mark" index="j">
          <sce:action name="tell_mark" effect="notice">
            <sce:arg name="sum" expr="line.sum"/>
            <sce:arg name="mark" expr="mark"/>
            <sce:arg name="position" expr="j"/>
          </sce:action>
        </foreach>
      </foreach>
    </transition>"#;

/// A call per element in an `<onentry>`, where no event is in scope.
const ON_ENTRY: &str = r#"<onentry>
      <foreach array="marks" item="mark">
        <sce:action name="note_mark" effect="notice">
          <sce:arg name="mark" expr="mark"/>
        </sce:action>
      </foreach>
    </onentry>"#;

/// Every accepted placement in one document.
fn every_placement() -> String {
    static_statechart(
        &[
            ON_ENTRY,
            OVER_RECORDS,
            OVER_A_MAP,
            IN_A_BRANCH,
            TWO_LOOPS_DEEP,
        ]
        .join("\n    "),
    )
}

/// `run` refused `document` with `code`, saying each of `fragments`.
fn assert_refused(run: &Run, code: &str, fragments: &[&str]) {
    assert!(!run.ok, "the document is refused as {code}:\n{}", run.out);
    assert!(run.out.contains(code), "refused as {code}:\n{}", run.out);
    for fragment in fragments {
        assert!(
            run.out.contains(fragment),
            "the refusal says `{fragment}`:\n{}",
            run.out
        );
    }
}

/// Each placement on its own and all of them together are accepted: a call inside
/// a loop over records, reading a field of the item and the index; over a map,
/// reading the key and the value; in each branch of an `<if>`; two loops deep; and
/// in an `<onentry>`, reading the item.
#[test]
fn a_host_action_stands_inside_a_loop_and_a_branch_under_the_static_data_model() {
    for (label, body) in [
        ("a loop over records", OVER_RECORDS),
        ("a loop over a map", OVER_A_MAP),
        ("an <if>", IN_A_BRANCH),
        ("two loops deep", TWO_LOOPS_DEEP),
        ("a loop in an <onentry>", ON_ENTRY),
    ] {
        let checked = run(&["check"], &static_statechart(body));
        assert!(
            checked.ok,
            "a host action inside {label} is admitted:\n{}",
            checked.out
        );
        assert!(
            !checked.out.contains("validation/native-action-placement"),
            "a host action inside {label} is no placement refusal:\n{}",
            checked.out
        );
    }
    let checked = run(&["check"], &every_placement());
    assert!(
        checked.ok,
        "every placement together is admitted:\n{}",
        checked.out
    );
}

/// A duty inside a loop is a duty per call (docs/adr/0167, D4): the manifest
/// states it where the block that holds it sits, beside the final one.
#[test]
fn a_duty_inside_a_loop_is_stated_in_the_manifest() {
    let checked = run(&["check"], &static_statechart(OVER_RECORDS));
    assert!(checked.ok, "the drain is admitted:\n{}", checked.out);
    let manifest: serde_json::Value = serde_json::from_str(checked.stdout.trim())
        .unwrap_or_else(|e| panic!("the manifest is one JSON line ({e}):\n{}", checked.out));
    let duties = manifest["host_duties"]
        .as_array()
        .expect("a machine that states a duty publishes host_duties");
    let sites: Vec<(&str, &str, &str)> = duties
        .iter()
        .map(|d| {
            (
                d["action"].as_str().expect("action"),
                d["state"].as_str().expect("state"),
                d["on"].as_str().expect("on"),
            )
        })
        .collect();
    assert_eq!(
        sites,
        vec![
            ("send_reply", "idle", "transition"),
            ("send_final", "idle", "transition")
        ],
        "the duty inside the loop is stated, in the order the content is written"
    );
}

/// The Interpreter runs the document's own content, so it lowers a call where it
/// stands, inside a loop and a branch alike.
#[test]
fn the_interpreter_lowers_a_host_action_inside_a_loop() {
    let lowered = run(&["lower"], &every_placement());
    assert!(
        lowered.ok,
        "the Interpreter's lowering admits every placement:\n{}",
        lowered.out
    );
}

/// A backend that renders each call into its host interface lowers none inside a
/// loop or a branch yet, and refuses the document naming the record that admits
/// it (docs/adr/0167, D5) rather than leave the call out of the machine.
#[test]
fn a_backend_with_no_lowering_of_a_loops_call_refuses_it_by_name() {
    // Nothing else in the document asks a backend for more than a number and a
    // branch, so the refusal each one answers is this one.
    let probe = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="host_branch_probe">
  <datamodel>
    <data id="pending" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    {IN_A_BRANCH}
  </state>
</scxml>
"#
    );
    for language in emitting(ForgeKind::Statechart).map(|language| language.canonical_name()) {
        let mut args = vec!["generate", "-l", language, "--no-format"];
        if language == "go" {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let generated = run(&args, &probe);
        assert!(
            !generated.ok,
            "{language} writes no machine that leaves the call out:\n{}",
            generated.out
        );
        assert!(
            generated.out.contains("generate/unsupported-feature")
                && generated.out.contains("docs/adr/0167"),
            "{language} refuses the call inside the branch by name:\n{}",
            generated.out
        );
    }
}

/// Under a script data model the placement rule stands: an argument there names a
/// field of the triggering event's payload, and a loop is its engine's.
#[test]
fn a_host_action_inside_a_loop_is_refused_under_a_script_data_model() {
    let script = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="ecmascript" name="host_each_script">
  <datamodel>
    <data id="lines" expr="[1, 2]"/>
  </datamodel>
  <state id="idle">
    <transition event="drain">
      <foreach array="lines" item="line">
        <sce:action name="send_reply" effect="duty"/>
      </foreach>
    </transition>
  </state>
</scxml>
"#;
    assert_refused(
        &run(&["check"], script),
        "validation/native-action-placement",
        &["send_reply", "data model other than sce-static"],
    );
}

/// A release is performed once, on the state's exit, and could not name which of a
/// loop's calls it gives back: `released-by` stays on a direct child of an
/// `<onentry>`.
#[test]
fn a_released_by_inside_a_loop_is_refused() {
    let probe = static_statechart(
        r#"<onentry>
      <foreach array="marks" item="mark">
        <sce:action name="take" effect="duty" released-by="give"/>
      </foreach>
    </onentry>
    <onexit>
      <sce:action name="give" effect="duty"/>
    </onexit>"#,
    );
    assert_refused(
        &run(&["check"], &probe),
        "validation/native-action-release",
        &["a direct child of an <onentry>"],
    );
}

/// A record is no host argument, a loop's record item among them: the call takes
/// the values of its fields.
#[test]
fn a_record_item_is_no_host_argument() {
    let probe = static_statechart(
        r#"<transition event="drain">
      <foreach array="lines" item="line">
        <sce:action name="send_line" effect="notice">
          <sce:arg name="line" expr="line"/>
        </sce:action>
      </foreach>
    </transition>"#,
    );
    assert_refused(
        &run(&["check"], &probe),
        "validation/native-action-argument",
        &["a host method takes no record"],
    );
}

/// One name is one host method: a call inside a loop whose argument types differ
/// from a direct call of the same name is the signature conflict any two calls make.
#[test]
fn a_loops_call_is_held_to_the_signature_of_its_name() {
    let probe = static_statechart(&format!(
        r#"<transition event="once">
      <sce:action name="tell_total" effect="notice">
        <sce:arg name="key" expr="pending"/>
        <sce:arg name="value" expr="pending"/>
      </sce:action>
    </transition>
    {OVER_A_MAP}"#
    ));
    assert_refused(
        &run(&["check"], &probe),
        "validation/native-action-signature-conflict",
        &["(uint8, int32) here disagree with (uint8, uint8)"],
    );
}
