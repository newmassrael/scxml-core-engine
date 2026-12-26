// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The simulation schedule's wire schema (`schemas/sce-sim-schedule.v1.schema.json`;
//! docs/SCE_SIM_HOST.md section 7; docs/adr/0178, D3), held to the schedules
//! the hosts' conformance kit holds (`tests/forge/conformance/sim_host/kit.json`):
//! every schedule a run of the kit must write and every script it replays, and
//! the steps each machine of a run must be told, held to the run trace format
//! (`tests/forge/conformance/run_trace.schema.json`). The negative half changes
//! one member of a schedule the kit holds at a time, and the schema refuses each.
//!
//! Whether a host writes those schedules is the host's own test's to say (the
//! C11 host's: `c11_a_simulation_host_runs_a_deployment_from_a_seed_or_a_script`;
//! the Rust host's, which alone runs the kit's world calls and host
//! invocations: `a_simulation_host_runs_a_deployment_from_a_seed_or_a_script` of
//! `sce-rust-world`).

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent dir")
        .to_path_buf()
}

const KIT_DIR: &str = "tests/forge/conformance/sim_host";

fn read_json(path: &Path) -> Value {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()))
}

fn schema() -> Value {
    serde_json::from_str(include_str!(
        "../../schemas/sce-sim-schedule.v1.schema.json"
    ))
    .expect("the schedule's schema is JSON")
}

fn violations(schema: &Value, instance: &Value) -> Vec<String> {
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(schema)
        .expect("the schema compiles");
    let outcome = validator.validate(instance);
    match outcome {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    }
}

fn kit_runs() -> Vec<Value> {
    let kit = read_json(&repo_root().join(KIT_DIR).join("kit.json"));
    kit["runs"]
        .as_array()
        .expect("the kit lists its runs")
        .clone()
}

/// Every schedule file a run of the kit names, its expected schedule and its
/// script, relative to the kit's directory.
fn schedules_the_kit_names() -> Vec<String> {
    let mut named = Vec::new();
    for run in kit_runs() {
        for key in ["schedule", "script"] {
            if let Some(file) = run.get(key).and_then(Value::as_str) {
                named.push(file.to_string());
            }
        }
    }
    named
}

/// Every steps file a run of the kit names, relative to the kit's directory.
fn steps_the_kit_names() -> Vec<String> {
    let mut named = Vec::new();
    for run in kit_runs() {
        for trace in run["traces"]
            .as_array()
            .expect("a run lists its machines' traces")
        {
            named.push(
                trace["steps"]
                    .as_str()
                    .expect("a trace names its steps file")
                    .to_string(),
            );
        }
    }
    named
}

/// The files under the kit's `fixtures/` whose names end with one of `suffixes`.
fn fixtures_ending_with(suffixes: &[&str]) -> Vec<String> {
    let fixtures = repo_root().join(KIT_DIR).join("fixtures");
    let mut found = Vec::new();
    for entry in
        std::fs::read_dir(&fixtures).unwrap_or_else(|e| panic!("read {}: {e}", fixtures.display()))
    {
        let name = entry
            .expect("a directory entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        if suffixes.iter().any(|suffix| name.ends_with(suffix)) {
            found.push(format!("fixtures/{name}"));
        }
    }
    found
}

#[test]
fn every_schedule_the_kit_holds_validates_against_the_wire_schema() {
    let schema = schema();
    let dir = repo_root().join(KIT_DIR);
    let named = schedules_the_kit_names();
    for file in &named {
        let schedule = read_json(&dir.join(file));
        let problems = violations(&schema, &schedule);
        assert!(
            problems.is_empty(),
            "{KIT_DIR}/{file} is not a schedule the wire schema admits:\n  {}",
            problems.join("\n  "),
        );
    }
    // Sixteen runs at the kit's first entries, seven of them from a script: a
    // walk that found fewer stopped reading the kit.
    assert!(
        named.len() >= 23,
        "the kit named only {} schedule file(s)",
        named.len()
    );

    // And no schedule lies in the kit that no run names, which no host would
    // ever be held to.
    for file in fixtures_ending_with(&[".schedule.json", ".script.json"]) {
        assert!(
            named.contains(&file),
            "{KIT_DIR}/{file} is named by no run of the kit"
        );
    }
}

#[test]
fn every_machine_step_the_kit_holds_is_a_step_of_the_run_trace_format() {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(repo_root().join("tests/forge/conformance/run_trace.schema.json"))
            .expect("read the run trace format's schema"),
    )
    .expect("the run trace format's schema is JSON");
    let dir = repo_root().join(KIT_DIR);
    let named = steps_the_kit_names();
    for file in &named {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        assert!(
            text.ends_with('\n') && !text.contains("\n\n"),
            "{KIT_DIR}/{file} is not one step to a line, each line ended",
        );
        let steps: Vec<Value> = text
            .lines()
            .enumerate()
            .map(|(at, line)| {
                serde_json::from_str(line)
                    .unwrap_or_else(|e| panic!("{KIT_DIR}/{file}, line {}: not JSON: {e}", at + 1))
            })
            .collect();
        // The steps as the run trace a lane writes would hold them; the lane is
        // the kit's own name for no lane.
        let trace = json!({"version": 3, "lane": "kit", "steps": steps});
        let problems = violations(&schema, &trace);
        assert!(
            problems.is_empty(),
            "{KIT_DIR}/{file} holds a step the run trace format does not admit:\n  {}",
            problems.join("\n  "),
        );
        assert_eq!(
            steps.first().map(|step| step["kind"].clone()),
            Some(json!("start")),
            "{KIT_DIR}/{file}: a machine's steps begin where it starts",
        );
    }
    // A trace of each machine of each run: twenty-seven at the kit's first
    // entries.
    assert!(
        named.len() >= 27,
        "the kit named only {} steps file(s)",
        named.len()
    );
    for file in fixtures_ending_with(&[".steps.jsonl"]) {
        assert!(
            named.contains(&file),
            "{KIT_DIR}/{file} is named by no run of the kit"
        );
    }
}

/// A schedule the kit holds, which the schema admits, with one change.
fn changed(schedule: &Value, change: impl FnOnce(&mut Value)) -> Value {
    let mut copy = schedule.clone();
    change(&mut copy);
    copy
}

#[test]
fn the_schedule_schema_rejects_what_no_host_writes() {
    let schema = schema();
    // A run with a refusal as full the door did not give, a time step and an
    // event of a machine's own: every kind of entry a host writes now.
    let valid = read_json(
        &repo_root()
            .join(KIT_DIR)
            .join("fixtures/uniform_seed_21.schedule.json"),
    );
    assert!(
        violations(&schema, &valid).is_empty(),
        "the control is not admitted, so no refusal below says anything about the change it makes",
    );

    let door_begin = valid["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|e| e["kind"] == "door" && e["action"] == "Begin")
        .expect("a Begin");
    let refused_post = valid["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|e| e["kind"] == "door" && e["args"]["outcome"] == "refused")
        .expect("a refused Post");
    let entered = valid["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|e| e["kind"] == "machine" && e["told"].as_array().is_some_and(|t| !t.is_empty()))
        .expect("a machine step that told something");

    type Change = Box<dyn FnOnce(&mut Value)>;
    let cases: Vec<(&str, Change)> = vec![
        (
            "a schedule with no end",
            Box::new(|s: &mut Value| {
                s.as_object_mut().expect("an object").remove("end");
            }),
        ),
        (
            "a version this format is not",
            Box::new(|s: &mut Value| s["version"] = json!(2)),
        ),
        (
            "a seed of fifteen digits",
            Box::new(|s: &mut Value| {
                s["strategy"]["seed"] = json!("000000000000015");
            }),
        ),
        (
            "pct with no depth",
            Box::new(|s: &mut Value| {
                s["strategy"] = json!({"kind": "pct", "seed": "0000000000000007", "steps": 16});
            }),
        ),
        (
            "a Begin that decides its post",
            Box::new(move |s: &mut Value| {
                s["entries"][door_begin]["args"]["outcome"] = json!("taken");
            }),
        ),
        (
            "a refusal that gives no reason",
            Box::new(move |s: &mut Value| {
                s["entries"][refused_post]["args"]
                    .as_object_mut()
                    .expect("args")
                    .remove("reason");
            }),
        ),
        (
            "a refusal for a reason the promise has not",
            Box::new(move |s: &mut Value| {
                s["entries"][refused_post]["args"]["reason"] = json!("busy");
            }),
        ),
        (
            "an input entered that names no input",
            Box::new(move |s: &mut Value| {
                s["entries"][entered]["told"][0] = json!({"action": "Enter"});
            }),
        ),
        (
            "a machine step of the door's module",
            Box::new(move |s: &mut Value| {
                s["entries"][entered]["module"] = json!("InboxService");
            }),
        ),
        (
            "a step chosen among no alternative",
            Box::new(move |s: &mut Value| {
                s["entries"][entered]["offered"]["alternatives"] = json!(0);
            }),
        ),
        (
            "an end at a bound it does not name the limit of",
            Box::new(|s: &mut Value| {
                s["end"] = json!({"reason": "bound", "bound": "steps"});
            }),
        ),
        (
            "a refusal of a script that does not say why",
            Box::new(|s: &mut Value| {
                s["end"] = json!({"reason": "refused", "entry": 0});
            }),
        ),
    ];
    for (what, change) in cases {
        let broken = changed(&valid, change);
        assert!(
            !violations(&schema, &broken).is_empty(),
            "the schedule schema admits {what}, which no host writes",
        );
    }
}

/// The entry of `kind` the schedule `schedule` holds first.
fn first_entry_of(schedule: &Value, kind: &str) -> usize {
    schedule["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .position(|e| e["kind"] == kind)
        .unwrap_or_else(|| panic!("an entry of the kind {kind}"))
}

#[test]
fn the_schedule_schema_rejects_a_world_call_or_an_ending_no_host_writes() {
    let schema = schema();
    let dir = repo_root().join(KIT_DIR);
    // A run whose machine's steps call a seam's simulated world, and a run
    // whose invocation actor ends the invocation its machine runs.
    let seam =
        read_json(&dir.join("fixtures/a_seam_answered_by_its_simulated_world.schedule.json"));
    let ended = read_json(&dir.join("fixtures/a_host_invocation_ended_by_the_host.schedule.json"));
    for control in [&seam, &ended] {
        assert!(
            violations(&schema, control).is_empty(),
            "the control is not admitted, so no refusal below says anything about the change it makes",
        );
    }
    let call = first_entry_of(&seam, "world_call");
    let ending = first_entry_of(&ended, "host_invocation");

    type Change = Box<dyn FnOnce(&mut Value)>;
    let cases: Vec<(&str, &Value, Change)> = vec![
        (
            "a world call chosen among two actors",
            &seam,
            Box::new(move |s: &mut Value| {
                s["entries"][call]["offered"]["actors"] = json!(2);
            }),
        ),
        (
            "a world call that tells what the door told",
            &seam,
            Box::new(move |s: &mut Value| {
                s["entries"][call]["told"] = json!([{"action": "Own"}]);
            }),
        ),
        (
            "a world call of no module",
            &seam,
            Box::new(move |s: &mut Value| {
                s["entries"][call]["module"] = json!("");
            }),
        ),
        (
            "an ending of no session",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]["args"]
                    .as_object_mut()
                    .expect("args")
                    .remove("session");
            }),
        ),
        (
            "an ending that cancels",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]["action"] = json!("Cancel");
            }),
        ),
        (
            "an ending of the door's module",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]["module"] = json!("InboxService");
            }),
        ),
        (
            "an ending with an argument no host writes",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]["args"]["token"] = json!(1);
            }),
        ),
        (
            "an ending whose data is no text",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]["args"]["data"] = json!({});
            }),
        ),
        (
            "an ending that does not say what the door told",
            &ended,
            Box::new(move |s: &mut Value| {
                s["entries"][ending]
                    .as_object_mut()
                    .expect("an entry")
                    .remove("told");
            }),
        ),
    ];
    for (what, control, change) in cases {
        let broken = changed(control, change);
        assert!(
            !violations(&schema, &broken).is_empty(),
            "the schedule schema admits {what}, which no host writes",
        );
    }
}
