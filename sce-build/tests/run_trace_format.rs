// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The run trace form (docs/adr/0115, D4 and D8), held from both sides as the
//! inbox history's is: the schema that documents the form accepts exactly the
//! runs the reader accepts, every recorded run this repository judges is one,
//! and a run written by the reader's own writer reads back the same.

use std::path::{Path, PathBuf};

use sce_build::run_trace::{
    Called, DialEnded, DoorStep, EndEvent, EndHow, Fired, Given, HandleEnd, HandleIndex, HandleOp,
    HandleStep, HostCloseCause, Input, InputKind, LinkOp, Microstep, RunTrace, Said, Sampled, Step,
    KINDS, TRACE_FORMAT_VERSION,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

fn validator() -> jsonschema::JSONSchema {
    let schema: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo_root().join("tests/forge/conformance/run_trace.schema.json"))
            .expect("read the schema"),
    )
    .expect("the schema is JSON");
    jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles")
}

/// Every recorded run under `docs/formal/traces`.
fn recorded() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo_root().join("docs/formal/traces"))
        .expect("the recorded runs exist")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
}

#[test]
fn every_recorded_run_is_a_run_trace() {
    let files = recorded();
    assert!(
        files.len() >= 3,
        "one recorded run per hand-written instance of AppendixD; {} here",
        files.len()
    );
    let validator = validator();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("read the run");
        let run = RunTrace::from_json(&text)
            .unwrap_or_else(|e| panic!("{} is no run trace: {e}", file.display()));
        assert!(!run.steps.is_empty() || !run.handles.is_empty());
        let document: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert!(
            validator.validate(&document).is_ok(),
            "{} is refused by the schema",
            file.display()
        );
    }
}

/// What a step of a run that writes no saved form says of the data.
const NO_DATA: &str = r#""datamodel": null, "called": []"#;

const START: &str = r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": []}"#;

fn run(steps: &str) -> String {
    format!(r#"{{"version": 3, "lane": "rust", "steps": [{steps}]}}"#)
}

/// Documents, each with a name that says what it is: those named `run_` are
/// runs, the others are not.
fn corpus() -> Vec<(&'static str, String)> {
    let microstep = format!(
        r#""fired": [{{"source": "s0", "index": 0}}], "exited": ["s0"], "entered": ["s1"], "configuration": ["s1"], {NO_DATA}"#
    );
    let empty =
        format!(r#""fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}"#);
    vec![
        ("run_start_alone", run(START)),
        (
            "run_every_kind",
            run(&format!(
                r#"{START}, {{"kind": "eventless", {microstep}}}, {{"kind": "internal", "event": "a.b", "data": null, {microstep}}}, {{"kind": "external", "event": "go", "data": null, {microstep}}}, {{"kind": "stop", "exited": ["s1"], "outcome": "s1", {NO_DATA}}}"#
            )),
        ),
        (
            "run_an_event_that_selects_nothing",
            run(&format!(
                r#"{START}, {{"kind": "internal", "event": "e", "data": null, "fired": [], "exited": [], "entered": [], "configuration": ["s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "run_a_stop_that_ends_in_no_final_state",
            run(&format!(
                r#"{START}, {{"kind": "stop", "exited": ["s0"], "outcome": null, {NO_DATA}}}"#
            )),
        ),
        (
            "run_with_its_data",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": {"n": 0, "big": "4294967296", "kept": [{"k": "a", "v": 1}], "name": null}, "called": [{"name": "show", "arguments": {"n": 0}}, {"name": "open", "arguments": null}]}, {"kind": "external", "event": "go", "data": {"by": 2}, "fired": [], "exited": [], "entered": [], "configuration": ["s0"], "datamodel": {"n": 2, "big": "4294967296", "kept": [], "name": "x"}, "called": []}"#,
            ),
        ),
        (
            "run_with_event_data_of_one_value",
            run(&format!(
                r#"{START}, {{"kind": "external", "event": "count", "data": 3, {empty}}}, {{"kind": "external", "event": "seat", "data": "A1", {empty}}}, {{"kind": "internal", "event": "raw", "data": [0, 255], {empty}}}, {{"kind": "external", "event": "on", "data": true, {empty}}}"#
            )),
        ),
        ("not_json", "not json".to_string()),
        (
            "another_version",
            format!(r#"{{"version": 1, "lane": "rust", "steps": [{START}]}}"#),
        ),
        (
            "no_lane",
            format!(r#"{{"version": 3, "steps": [{START}]}}"#),
        ),
        (
            "an_empty_lane",
            format!(r#"{{"version": 3, "lane": "", "steps": [{START}]}}"#),
        ),
        ("no_step", run("")),
        (
            "an_unknown_field",
            format!(r#"{{"version": 3, "lane": "rust", "steps": [{START}], "note": "x"}}"#),
        ),
        ("an_unknown_kind", run(r#"{"kind": "pause"}"#)),
        (
            "a_start_without_its_configuration",
            run(&format!(
                r#"{{"kind": "start", "entered": ["s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "a_start_without_its_datamodel",
            run(r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "called": []}"#),
        ),
        (
            "a_start_without_its_calls",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null}"#,
            ),
        ),
        (
            "a_start_with_an_event",
            run(&format!(
                r#"{{"kind": "start", "event": "e", "entered": ["s0"], "configuration": ["s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "a_start_with_event_data",
            run(&format!(
                r#"{{"kind": "start", "data": null, "entered": ["s0"], "configuration": ["s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "an_eventless_step_with_an_event",
            run(&format!(
                r#"{START}, {{"kind": "eventless", "event": "e", {microstep}}}"#
            )),
        ),
        (
            "an_internal_step_without_its_event",
            run(&format!(
                r#"{START}, {{"kind": "internal", "data": null, {microstep}}}"#
            )),
        ),
        (
            "an_internal_step_without_its_event_data",
            run(&format!(
                r#"{START}, {{"kind": "internal", "event": "e", {microstep}}}"#
            )),
        ),
        (
            "an_external_step_without_what_it_exited",
            run(&format!(
                r#"{START}, {{"kind": "external", "event": "e", "data": null, "fired": [], "entered": [], "configuration": [], {NO_DATA}}}"#
            )),
        ),
        (
            "a_stop_without_its_outcome",
            run(&format!(
                r#"{START}, {{"kind": "stop", "exited": ["s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "a_stop_with_a_configuration",
            run(&format!(
                r#"{START}, {{"kind": "stop", "exited": ["s0"], "outcome": null, "configuration": [], {NO_DATA}}}"#
            )),
        ),
        (
            "an_event_name_with_an_empty_token",
            run(&format!(
                r#"{START}, {{"kind": "internal", "event": "a..b", "data": null, {microstep}}}"#
            )),
        ),
        (
            "a_configuration_that_names_a_state_twice",
            run(&format!(
                r#"{{"kind": "start", "entered": ["s0"], "configuration": ["s0", "s0"], {NO_DATA}}}"#
            )),
        ),
        (
            "a_state_of_an_empty_id",
            run(&format!(
                r#"{{"kind": "start", "entered": [""], "configuration": [], {NO_DATA}}}"#
            )),
        ),
        (
            "a_negative_index",
            run(&format!(
                r#"{START}, {{"kind": "eventless", "fired": [{{"source": "s0", "index": -1}}], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
            )),
        ),
        (
            "a_row_with_an_unknown_field",
            run(&format!(
                r#"{START}, {{"kind": "eventless", "fired": [{{"source": "s0", "index": 0, "event": "e"}}], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
            )),
        ),
        (
            "a_datamodel_that_is_no_object",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": [1], "called": []}"#,
            ),
        ),
        (
            "a_datamodel_of_an_empty_name",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": {"": 1}, "called": []}"#,
            ),
        ),
        (
            "event_data_of_an_empty_name",
            run(&format!(
                r#"{START}, {{"kind": "external", "event": "e", "data": {{"": 1}}, {empty}}}"#
            )),
        ),
        (
            "a_call_of_no_name",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": [{"name": "", "arguments": null}]}"#,
            ),
        ),
        (
            "a_call_without_its_arguments",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": [{"name": "show"}]}"#,
            ),
        ),
        (
            "a_call_with_an_unknown_field",
            run(
                r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": [{"name": "show", "arguments": null, "answer": 1}]}"#,
            ),
        ),
        (
            "run_a_scenario_with_its_inputs_and_its_cycle",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "after": 1, "event": "go", "data": {{"by": 1}}}}, {{"kind": "due", "after": 1, "event": "a.b", "data": null}}], "cycle": 0}}"#
            ),
        ),
        (
            "run_a_scenario_with_an_input_of_a_child",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "invoke": "list", "after": 1, "event": "go", "data": null}}, {{"kind": "arrive", "invoke": "list/log", "after": 1, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "an_input_of_a_child_by_an_empty_id",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "invoke": "list//log", "after": 1, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "an_input_of_no_child_said_as_null",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "invoke": null, "after": 1, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "a_send_of_a_child_come_due",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "due", "invoke": "list", "after": 1, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "an_input_before_the_start",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "after": 0, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "an_input_of_an_unknown_kind",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "sent", "after": 1, "event": "go", "data": null}}]}}"#
            ),
        ),
        (
            "an_input_with_an_unknown_field",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "after": 1, "event": "go", "data": null, "at": 1}}]}}"#
            ),
        ),
        (
            "an_input_without_its_data",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "after": 1, "event": "go"}}]}}"#
            ),
        ),
        (
            "an_input_whose_event_has_an_empty_token",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "inputs": [{{"kind": "arrive", "after": 1, "event": "a..b", "data": null}}]}}"#
            ),
        ),
        (
            "a_negative_cycle",
            format!(r#"{{"version": 3, "lane": "model", "steps": [{START}], "cycle": -1}}"#),
        ),
        (
            "run_a_scenario_with_what_its_environment_gives",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "deployed": {{"limit": 4, "frame": [2, 62]}}, "sampled": [{{"after": 0, "inputs": {{"ready": false}}}}, {{"after": 1, "inputs": {{"ready": true}}}}]}}"#
            ),
        ),
        (
            "a_deployed_value_of_an_empty_name",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "deployed": {{"": 4}}}}"#
            ),
        ),
        (
            "deployed_values_that_are_no_object",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "deployed": [4]}}"#
            ),
        ),
        (
            "a_sampled_set_without_its_inputs",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "sampled": [{{"after": 0}}]}}"#
            ),
        ),
        (
            "a_sampled_set_of_a_negative_place",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "sampled": [{{"after": -1, "inputs": {{}}}}]}}"#
            ),
        ),
        (
            "a_sampled_set_with_an_unknown_field",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "sampled": [{{"after": 0, "inputs": {{}}, "at": 1}}]}}"#
            ),
        ),
        (
            "a_sampled_input_of_an_empty_name",
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}], "sampled": [{{"after": 0, "inputs": {{"": true}}}}]}}"#
            ),
        ),
        (
            "run_with_the_steps_of_its_door",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "take", "table": "peer", "handle": {{"slot": 0, "generation": 0}}, "scope": null}}, {{"after": 1, "op": "take-end", "table": "peer", "handle": {{"slot": 0, "generation": 18446744073709551615}}, "end": "delivery-ended", "how": "dropped", "scoped": 0}}, {{"after": 1, "op": "run-end"}}]}}"#
            ),
        ),
        (
            "run_of_a_door_alone",
            r#"{"version": 3, "lane": "rust", "steps": [], "handles": [{"after": 0, "op": "start-run", "table": "sub_2", "handle": {"slot": 1, "generation": 2}}]}"#.to_string(),
        ),
        (
            "a_door_step_without_its_scope",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "take", "table": "peer", "handle": {{"slot": 0, "generation": 0}}}}]}}"#
            ),
        ),
        (
            "a_door_step_with_a_field_of_another_op",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "release", "table": "peer", "handle": {{"slot": 0, "generation": 0}}, "end": "released"}}]}}"#
            ),
        ),
        (
            "a_run_end_of_a_table",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "run-end", "table": "peer"}}]}}"#
            ),
        ),
        (
            "a_door_step_of_an_unknown_op",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "pause"}}]}}"#
            ),
        ),
        (
            "a_door_step_of_a_table_no_kind_is_named",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "drop", "table": "a-b", "handle": {{"slot": 0, "generation": 0}}}}]}}"#
            ),
        ),
        (
            "a_door_step_of_a_negative_place",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": -1, "op": "run-end"}}]}}"#
            ),
        ),
        (
            "a_door_step_of_an_unknown_end",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "flush", "table": "peer", "handle": {{"slot": 0, "generation": 0}}, "end": "closed", "how": "explicit", "scoped": 0}}]}}"#
            ),
        ),
        (
            "an_empty_door_of_no_step",
            r#"{"version": 3, "lane": "rust", "steps": [], "handles": []}"#.to_string(),
        ),
        (
            "run_with_the_steps_of_its_link_tables",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-open", "table": "dialed", "handle": {{"slot": 0, "generation": 0}}}}, {{"after": 0, "op": "claim", "table": "dialed", "handle": {{"slot": 0, "generation": 0}}}}, {{"after": 1, "op": "start-dial", "table": "dialed", "dial": "dial"}}, {{"after": 1, "op": "complete-dial", "table": "dialed", "dial": "dial", "handle": {{"slot": 1, "generation": 18446744073709551614}}}}, {{"after": 1, "op": "unclaim", "table": "dialed", "handle": {{"slot": 1, "generation": 18446744073709551614}}}}, {{"after": 1, "op": "start-dial", "table": "datagram", "dial": "first"}}, {{"after": 1, "op": "end-dial", "table": "datagram", "dial": "first", "ended": "expired"}}, {{"after": 1, "op": "host-close", "table": "dialed", "handle": {{"slot": 0, "generation": 0}}, "cause": "host"}}, {{"after": 1, "op": "host-accept", "table": "served", "handle": {{"slot": 0, "generation": 0}}, "listener": "legacy"}}]}}"#
            ),
        ),
        (
            "an_accept_on_no_listener",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-accept", "table": "served", "handle": {{"slot": 0, "generation": 0}}}}]}}"#
            ),
        ),
        (
            "an_accept_on_a_listener_of_no_name",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-accept", "table": "served", "handle": {{"slot": 0, "generation": 0}}, "listener": "a-b"}}]}}"#
            ),
        ),
        (
            "an_accept_on_a_listener_that_is_null",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-accept", "table": "served", "handle": {{"slot": 0, "generation": 0}}, "listener": null}}]}}"#
            ),
        ),
        (
            "an_open_that_names_a_listener",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-open", "table": "dialed", "handle": {{"slot": 0, "generation": 0}}, "listener": "legacy"}}]}}"#
            ),
        ),
        (
            "a_dial_step_without_its_dial",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "start-dial", "table": "dialed"}}]}}"#
            ),
        ),
        (
            "a_dial_step_of_an_empty_dial",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "start-dial", "table": "dialed", "dial": ""}}]}}"#
            ),
        ),
        (
            "a_dial_completed_at_no_handle",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "complete-dial", "table": "dialed", "dial": "dial"}}]}}"#
            ),
        ),
        (
            "a_dial_ended_in_no_way_a_dial_ends",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "end-dial", "table": "dialed", "dial": "dial", "ended": "done"}}]}}"#
            ),
        ),
        (
            "a_host_close_of_no_cause_a_host_gives",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "host-close", "table": "dialed", "handle": {{"slot": 0, "generation": 0}}, "cause": "unclaimed"}}]}}"#
            ),
        ),
        (
            "a_claim_that_names_a_dial",
            format!(
                r#"{{"version": 3, "lane": "rust", "steps": [{START}], "handles": [{{"after": 0, "op": "claim", "table": "dialed", "dial": "dial", "handle": {{"slot": 0, "generation": 0}}}}]}}"#
            ),
        ),
        (
            "an_outcome_of_an_empty_id",
            run(&format!(
                r#"{START}, {{"kind": "stop", "exited": [], "outcome": "", {NO_DATA}}}"#
            )),
        ),
    ]
}

/// The schema is as strict as the reader: a run the reader takes validates
/// against it, and one the reader refuses does not. A run that says the
/// datamodel at some steps and not at others is the one refusal the schema,
/// which reads each step alone, does not state; the reader's own test holds
/// it.
#[test]
fn the_schema_accepts_what_the_reader_accepts() {
    let validator = validator();
    for (name, text) in corpus() {
        let reader_takes_it = RunTrace::from_json(&text).is_ok();
        assert_eq!(
            reader_takes_it,
            name.starts_with("run_"),
            "{name}: the reader says {reader_takes_it}"
        );
        let Ok(document) = serde_json::from_str::<serde_json::Value>(&text) else {
            assert!(
                !reader_takes_it,
                "{name}: the reader took a text that is no JSON"
            );
            continue;
        };
        let valid = validator.validate(&document).is_ok();
        assert_eq!(
            valid, reader_takes_it,
            "{name}: the schema says {valid}, the reader says {reader_takes_it}"
        );
    }
}

/// The values of a step's data as the saved form writes them.
fn object(text: &str) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::from_str(text).expect("JSON") {
        serde_json::Value::Object(fields) => fields,
        other => panic!("{other} is no object"),
    }
}

/// What the writer writes, the reader reads back, every kind of step and an
/// index past 2^31 among it, each with its data, with the steps of a door
/// and a generation of 64 bits among them, the steps of a link table beside
/// them, a scenario's inputs and their data, and its cycle.
#[test]
fn a_written_run_reads_back_the_same() {
    let names = |listed: &[&str]| -> Vec<String> { listed.iter().map(|n| n.to_string()).collect() };
    let microstep = Microstep {
        fired: vec![Fired {
            source: "s0".to_string(),
            index: u32::MAX,
        }],
        exited: names(&["s01", "s0"]),
        entered: names(&["s1"]),
        configuration: names(&["s1"]),
    };
    let held = |n: u32| Said {
        datamodel: Some(object(&format!(
            r#"{{"n": {n}, "big": "18446744073709551615"}}"#
        ))),
        data: None,
        called: Vec::new(),
    };
    let run = RunTrace {
        lane: "c11".to_string(),
        steps: vec![
            Step::Start {
                entered: names(&["s0", "s01"]),
                configuration: names(&["s0", "s01"]),
            },
            Step::Eventless(microstep.clone()),
            Step::Internal {
                event: "done.state.s0".to_string(),
                microstep: microstep.clone(),
            },
            Step::External {
                event: "go".to_string(),
                microstep,
            },
            Step::Stop {
                exited: names(&["s1"]),
                outcome: None,
            },
        ],
        said: vec![
            Said {
                called: vec![
                    Called {
                        name: "show".to_string(),
                        arguments: Some(object(r#"{"count": 1}"#)),
                    },
                    Called {
                        name: "open".to_string(),
                        arguments: None,
                    },
                ],
                ..held(0)
            },
            held(1),
            held(2),
            Said {
                data: Some(serde_json::Value::Object(object(r#"{"by": 3}"#))),
                ..held(5)
            },
            held(5),
        ],
        handles: vec![
            HandleStep {
                after: 0,
                step: DoorStep::Handle {
                    table: "peer".to_string(),
                    handle: HandleIndex {
                        slot: 0,
                        generation: 0,
                    },
                    op: HandleOp::Take { scope: None },
                },
            },
            HandleStep {
                after: 0,
                step: DoorStep::Handle {
                    table: "subscriber".to_string(),
                    handle: HandleIndex {
                        slot: 3,
                        generation: u64::MAX,
                    },
                    op: HandleOp::Take {
                        scope: Some(HandleIndex {
                            slot: 0,
                            generation: 0,
                        }),
                    },
                },
            },
            HandleStep {
                after: 4,
                step: DoorStep::Handle {
                    table: "subscriber".to_string(),
                    handle: HandleIndex {
                        slot: 3,
                        generation: u64::MAX,
                    },
                    op: HandleOp::TakeEnd(HandleEnd {
                        event: EndEvent::DeliveryEnded,
                        how: EndHow::Dropped,
                        scoped: 0,
                    }),
                },
            },
            HandleStep {
                after: 4,
                step: DoorStep::Link {
                    table: "dialed".to_string(),
                    op: LinkOp::StartDial {
                        dial: "dial".to_string(),
                    },
                },
            },
            HandleStep {
                after: 4,
                step: DoorStep::Link {
                    table: "dialed".to_string(),
                    op: LinkOp::CompleteDial {
                        dial: "dial".to_string(),
                        handle: HandleIndex {
                            slot: 1,
                            generation: u64::MAX - 1,
                        },
                    },
                },
            },
            HandleStep {
                after: 5,
                step: DoorStep::Link {
                    table: "dialed".to_string(),
                    op: LinkOp::Claim {
                        handle: HandleIndex {
                            slot: 1,
                            generation: u64::MAX - 1,
                        },
                    },
                },
            },
            HandleStep {
                after: 5,
                step: DoorStep::Link {
                    table: "datagram".to_string(),
                    op: LinkOp::EndDial {
                        dial: "first".to_string(),
                        ended: DialEnded::Cancelled,
                    },
                },
            },
            HandleStep {
                after: 5,
                step: DoorStep::Link {
                    table: "dialed".to_string(),
                    op: LinkOp::HostClose {
                        handle: HandleIndex {
                            slot: 1,
                            generation: u64::MAX - 1,
                        },
                        cause: HostCloseCause::Peer,
                    },
                },
            },
            HandleStep {
                after: 5,
                step: DoorStep::Link {
                    table: "served".to_string(),
                    op: LinkOp::HostAccept {
                        handle: HandleIndex {
                            slot: 0,
                            generation: 0,
                        },
                        listener: "legacy".to_string(),
                    },
                },
            },
            HandleStep {
                after: 5,
                step: DoorStep::RunEnd,
            },
        ],
        inputs: vec![
            Input {
                kind: InputKind::Arrive,
                invoke: None,
                after: 1,
                event: "go".to_string(),
                data: Some(serde_json::json!(3)),
            },
            Input {
                kind: InputKind::Arrive,
                invoke: Some("list/log".to_string()),
                after: 1,
                event: "entry".to_string(),
                data: None,
            },
            Input {
                kind: InputKind::Due,
                invoke: None,
                after: 3,
                event: "late".to_string(),
                data: None,
            },
        ],
        given: Given {
            deployed: object(r#"{"limit": 4, "frame": [2, 62, 128]}"#),
            sampled: vec![
                Sampled {
                    after: 0,
                    inputs: object(r#"{"ready": false}"#),
                },
                Sampled {
                    after: 1,
                    inputs: object(r#"{"ready": true}"#),
                },
            ],
        },
        cycle: Some(2),
    };
    let written = run.to_json();
    let read = RunTrace::from_json(&written).expect("the writer's output reads");
    assert_eq!(read, run);
    assert_eq!(
        read.to_json(),
        written,
        "writing what was read gives the same text"
    );
    let kinds: Vec<&str> = read.steps.iter().map(Step::kind).collect();
    assert_eq!(kinds, KINDS, "every kind of step is written");
    let document: serde_json::Value = serde_json::from_str(&written).expect("JSON");
    assert_eq!(document["version"], TRACE_FORMAT_VERSION);
    assert!(validator().validate(&document).is_ok());
}
