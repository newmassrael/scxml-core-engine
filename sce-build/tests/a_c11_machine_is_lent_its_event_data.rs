// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0124, D4 (C11): a C11 machine is lent the data of the event it
// processes now. Every guard reads the data of the event being processed
// through one value, `sm->event_data`, a pointer to the struct of its event:
// into the payload the machine holds for a queued event, or to the struct a
// host lent `<machine>_process_<event>_with` for the call. The lent data meets
// the door a delivery meets, and the window closes when the call returns.
//
// Pure text assertions on generator output. The lend is run by
// `backends/c/tests/integration/test_event_schema_bytes.c`.

use std::path::PathBuf;
use std::process::Command;

fn generate(fixture: &str) -> String {
    let out_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_c11_machine_is_lent_its_event_data")
        .join(fixture);
    std::fs::create_dir_all(&out_dir).expect("create scratch dir");
    let status = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("generate")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/event_schema")
                .join(format!("{fixture}.scxml")),
        )
        .arg("-o")
        .arg(&out_dir)
        .arg("-l")
        .arg("c11")
        .status()
        .expect("run sce-codegen");
    assert!(
        status.success(),
        "sce-codegen generate failed for {fixture}"
    );
    let mut combined = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("read scratch dir") {
        let path = entry.expect("dir entry").path();
        if path.is_file() {
            combined.push_str(&std::fs::read_to_string(&path).expect("read generated file"));
            combined.push('\n');
        }
    }
    combined
}

fn at(code: &str, needle: &str) -> usize {
    code.find(needle)
        .unwrap_or_else(|| panic!("`{needle}` in:\n{code}"))
}

/// The data of the event being processed is one pointer per event, and every
/// guard reads its event's fields through it, held to its tag.
#[test]
fn every_guard_reads_the_data_of_the_event_being_processed_through_one_value() {
    let code = generate("statechart_cross_state_guard");
    for needle in [
        "typedef struct statechart_cross_state_guard_event_data {",
        "        const statechart_cross_state_guard_job_completed_payload_t *job_completed;",
        "} statechart_cross_state_guard_event_data_t;",
        "    statechart_cross_state_guard_event_data_t event_data;",
        "sm->event_data.tag == STATECHART_CROSS_STATE_GUARD_PAYLOAD_JOB_COMPLETED",
        "(*sm->event_data.as.job_completed).elapsed_ms == 0",
        "(*sm->event_data.as.job_completed).retried == true",
    ] {
        at(&code, needle);
    }
    assert!(
        !code.contains("sm->pending_payload.as.job_completed.elapsed_ms"),
        "no guard reads the payload the machine holds past the data of the event being \
         processed:\n{code}"
    );
    // The payload the machine holds is read as that data where each event is
    // taken, off either queue.
    at(
        &code,
        "        sm->event_data = statechart_cross_state_guard_event_data_of(&sm->pending_payload);\n        \
         if (_door == STATECHART_CROSS_STATE_GUARD_DOOR_REFUSED) {\n            continue;",
    );
    at(
        &code,
        ": statechart_cross_state_guard_event_data_of(&sm->pending_payload);",
    );
    at(
        &code,
        "        data.as.job_completed = &payload->as.job_completed;",
    );
}

/// A host lends the struct of an event for the call that processes it: the call
/// queues the event marked as the one lent to, holds the lend, runs the
/// machine and closes the window.
#[test]
fn a_host_lends_an_event_its_data_for_the_call_that_processes_it() {
    let code = generate("statechart_cross_state_guard");
    at(
        &code,
        "bool statechart_cross_state_guard_process_job_completed_with(statechart_cross_state_guard_t *sm, \
         const statechart_cross_state_guard_job_completed_payload_t *payload);",
    );
    let body = at(
        &code,
        "SCE_SM_FN bool statechart_cross_state_guard_process_job_completed_with(",
    );
    let marked = at(
        &code,
        "    evt.payload.tag = STATECHART_CROSS_STATE_GUARD_PAYLOAD_LENT;\n",
    );
    let held = at(&code, "    sm->lend.as.job_completed = payload;\n");
    let run = at(&code, "    statechart_cross_state_guard_step(sm);\n    statechart_cross_state_guard_close_lend(sm);\n");
    assert!(body < marked && marked < held && held < run, "{code}");
    // A call made while another lends, and a machine not running, take nothing.
    at(
        &code,
        "if (payload == NULL || sm->lend.tag != STATECHART_CROSS_STATE_GUARD_PAYLOAD_NONE) {",
    );
    at(
        &code,
        "note_unseen_event(sm, STATECHART_CROSS_STATE_GUARD_EVENT_JOB_COMPLETED);",
    );
    // The pop loop hands the marked event the lend, and every other its own.
    at(
        &code,
        "const bool _lent = evt.payload.tag == STATECHART_CROSS_STATE_GUARD_PAYLOAD_LENT;",
    );
    at(&code, "? statechart_cross_state_guard_admit_lent(sm, &evt)");
    at(&code, "? sm->lend\n");
    // The window closes with the call: an event its turn did not reach is no
    // longer marked, and the data read is the payload the machine holds.
    at(
        &code,
        "            _queued->payload.tag = STATECHART_CROSS_STATE_GUARD_PAYLOAD_NONE;",
    );
}

/// The lent data meets the door the lift is: a text and a byte string past the
/// bound their schema declares are refused, in the lift's words.
#[test]
fn lent_data_is_held_to_the_bounds_a_delivery_is_held_to() {
    let text = generate("statechart_cross_state_guard");
    at(
        &text,
        "static bool statechart_cross_state_guard_admit_job_completed(\
         const statechart_cross_state_guard_job_completed_payload_t *_lent, char *_message, \
         size_t _message_cap) {",
    );
    at(&text, "if (_lent->job_id == NULL) {");
    at(&text, "} else if (sce_text_length(_lent->job_id) > 64u) {");
    at(
        &text,
        "        if (!statechart_cross_state_guard_admit_job_completed(sm->lend.as.job_completed, _message, \
         SCE_SCRATCH_CAP(message))) {",
    );
    let bytes = generate("statechart_bytes");
    at(&bytes, "    if (_lent->raw_len > 8u) {\n        _refusal = SCE_PAYLOAD_REFUSE_PAST_BOUND;\n    }\n");
}
