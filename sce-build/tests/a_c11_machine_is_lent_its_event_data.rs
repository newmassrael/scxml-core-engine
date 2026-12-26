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

/// What the generator writes for `fixture`, into a directory of this call's
/// own: the tests of this file run at once and more than one generates the same
/// document, so in a directory they shared one would read a file another had
/// just begun to write again.
fn generate(fixture: &str) -> String {
    let out_dir = tempfile::TempDir::new().expect("create scratch dir");
    let status = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("generate")
        .arg(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/event_schema")
                .join(format!("{fixture}.scxml")),
        )
        .arg("-o")
        .arg(out_dir.path())
        .arg("-l")
        .arg("c11")
        .status()
        .expect("run sce-codegen");
    assert!(
        status.success(),
        "sce-codegen generate failed for {fixture}"
    );
    let mut combined = String::new();
    for entry in std::fs::read_dir(out_dir.path()).expect("read scratch dir") {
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
    // taken, off either queue: in the hooks the engine's main event loop takes
    // an event through, a refused delivery settling the take (docs/adr/0224).
    at(
        &code,
        "    sm->event_data = statechart_cross_state_guard_event_data_of(&sm->pending_payload);\n    \
         if (_door == STATECHART_CROSS_STATE_GUARD_DOOR_REFUSED) {\n        \
         return SCE_LOOP_TAKE_SETTLED;",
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

/// docs/adr/0175, D11: no event handed on holds a payload's struct by value. The
/// event handed in carries a view of its payload, the tag and a pointer to its
/// struct, and the entry that owns the event holds the struct, copied through
/// the view; the inject seam hands on a view of the caller's struct, and the
/// lift reads a delivery into the payload the machine holds, where it stands.
#[test]
fn an_event_handed_on_carries_a_view_of_its_payload_and_its_holder_the_struct() {
    let code = generate("statechart_minimal");
    let handed = at(&code, "typedef struct statechart_minimal_event_with_meta {");
    let handed_end = at(&code, "} statechart_minimal_event_with_meta_t;");
    assert!(
        code[handed..handed_end].contains("\n    statechart_minimal_event_data_t payload;\n")
            && !code[handed..handed_end].contains("statechart_minimal_payload_t payload;"),
        "the event handed in carries a view of its payload:\n{}",
        &code[handed..handed_end]
    );
    let owned = at(&code, "typedef struct statechart_minimal_queued_event {");
    let owned_end = at(&code, "} statechart_minimal_queued_event_t;");
    assert!(
        code[owned..owned_end].contains("\n    statechart_minimal_payload_t payload;\n"),
        "the entry that owns the event holds its payload:\n{}",
        &code[owned..owned_end]
    );
    // The copy through a view, a struct per event.
    at(
        &code,
        "static void statechart_minimal_payload_keep(statechart_minimal_payload_t *dst, \
         const statechart_minimal_event_data_t *src) {\n    \
         dst->tag = src->tag;\n    \
         switch (src->tag) {\n    \
         case STATECHART_MINIMAL_PAYLOAD_JOB_COMPLETED:\n        \
         if (src->as.job_completed == NULL) {\n            \
         dst->tag = STATECHART_MINIMAL_PAYLOAD_NONE;\n        } else {\n            \
         dst->as.job_completed = *src->as.job_completed;\n        }\n        break;\n",
    );
    at(
        &code,
        "    statechart_minimal_payload_keep(&dst->payload, &src->payload);\n",
    );
    // Each queue's event is taken in a hook of the engine's main event loop
    // (docs/adr/0224), one per queue.
    assert_eq!(
        code.matches(
            "\n    statechart_minimal_payload_keep(&sm->pending_payload, &evt.payload);\n"
        )
        .count(),
        2,
        "the event taken off either queue is held through its view:\n{code}"
    );
    at(
        &code,
        "    view.payload = statechart_minimal_event_data_of(&src->payload);\n",
    );
    // The mark of the event a call lent its data to rides in the view's tag.
    at(
        &code,
        "    case STATECHART_MINIMAL_PAYLOAD_LENT:\n        break;\n    default:\n        \
         data.tag = STATECHART_MINIMAL_PAYLOAD_NONE;",
    );
    // The inject seam hands on the caller's struct, or one that is no frame's.
    let seam = at(
        &code,
        "SCE_SM_FN bool statechart_minimal_raise_job_completed_typed(",
    );
    let zero = at(
        &code,
        "    static const statechart_minimal_job_completed_payload_t _zero = {0};\n",
    );
    let viewed = at(&code, "    evt.payload.as.job_completed = payload;\n");
    assert!(seam < zero && zero < viewed, "{code}");
    assert!(
        !code.contains("evt.payload.as.job_completed = *payload;"),
        "no event holds a copy of the struct:\n{code}"
    );
    // The lift reads the delivery where the machine holds it.
    at(
        &code,
        "        memset(&sm->pending_payload.as.job_completed, 0, sizeof(sm->pending_payload.as.job_completed));\n        \
         if (!statechart_minimal_lift_job_completed(sm, evt->data, &sm->pending_payload.as.job_completed, _message,",
    );
    assert!(
        !code.contains("statechart_minimal_job_completed_payload_t _payload;"),
        "no frame of the lift holds the struct:\n{code}"
    );
}
