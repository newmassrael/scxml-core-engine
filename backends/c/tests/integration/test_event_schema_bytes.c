// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// RFC rfc-eventschema-bytes-guard.md §6 — C11 runtime-parity gate for the
// bytes-field EventSchema guard, the twin of the Rust / Python / Go bytes
// integration tests and the numeric `test_event_schema_native.c`.
//
// A transition guarded on `_event.data.raw === 'ack'` is lowered to a
// tagged-union comparison `raw_len == 3 && memcmp(raw, "ack", 3) == 0`
// against the data of the event being processed (`event_data`), with NO
// script engine. The driver fills the
// no-alloc bounded-buffer payload (`uint8_t raw[CAP]; size_t raw_len;`) and
// injects it through the per-event `..._raise_signal_received_typed` seam —
// the entry the downstream consumer calls after decoding bytes — then
// asserts the guard fires for "ack" and misses for "no".
//
// MCU-clean acceptance: the harness target links NO runtime library
// (`sce_c_integration_event_schema_bytes` in backends/c/tests/CMakeLists.txt) —
// the bounded-buffer + memcmp value path is self-contained (only `sce/types.h`
// constants + freestanding `memcmp`), so a successful link is itself the
// no-script-engine / no-Lua proof for the bare-metal target.
//
// Fixture: integration_resources/event_schema_bytes/event_schema_bytes.scxml
//          (+ schema_signal_bytes.scxml). Regenerated at CMake build time —
// the build is the §6.2.6 freshness invariant; no committed tree for c11.

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "event_schema_bytes_sm.h"

int main(void) {
    // Positive: raw == "ack" satisfies the native bytes guard, so the
    // signal.received transition fires waiting -> done.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: initial state is not waiting\n");
            return 1;
        }

        event_schema_bytes_signal_received_payload_t payload = {0};
        memcpy(payload.raw, "ack", 3);
        payload.raw_len = 3;
        event_schema_bytes_raise_signal_received_typed(&sm, &payload);
        event_schema_bytes_run(&sm);

        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_DONE)) {
            fprintf(stderr, "FAIL: raw==\"ack\" should fire the bytes guard to done\n");
            return 1;
        }
    }

    // Negative: raw == "no" fails the guard, so the machine stays in
    // waiting (the same event name with a payload the guard rejects).
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t payload = {0};
        memcpy(payload.raw, "no", 2);
        payload.raw_len = 2;
        event_schema_bytes_raise_signal_received_typed(&sm, &payload);
        event_schema_bytes_run(&sm);

        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: raw==\"no\" should leave the machine in waiting\n");
            return 1;
        }
    }

    // docs/adr/0124, D2: the same guard reads the struct a host lends for the
    // call that processes its event, in place, and the window closes with the
    // call: neither the data of the event being processed nor the lend points
    // at the caller's struct once it returns.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t lent = {0};
        memcpy(lent.raw, "ack", 3);
        lent.raw_len = 3;
        if (!event_schema_bytes_process_signal_received_with(&sm, &lent)) {
            fprintf(stderr, "FAIL: a running machine refused a lent event\n");
            return 1;
        }
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_DONE)) {
            fprintf(stderr, "FAIL: a lent raw==\"ack\" should fire the bytes guard to done\n");
            return 1;
        }
        if (sm.event_data.tag != EVENT_SCHEMA_BYTES_PAYLOAD_NONE || sm.lend.tag != EVENT_SCHEMA_BYTES_PAYLOAD_NONE) {
            fprintf(stderr, "FAIL: the lent struct is still held after the call returned\n");
            return 1;
        }
    }

    // A lent raw == "no" fails the guard as the queued one does.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t lent = {0};
        memcpy(lent.raw, "no", 2);
        lent.raw_len = 2;
        (void)event_schema_bytes_process_signal_received_with(&sm, &lent);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: a lent raw==\"no\" should leave the machine in waiting\n");
            return 1;
        }
    }

    // A lent byte string past its bound meets the door a delivery meets: refused
    // whole where the event is taken, and, in a document with no
    // `error.execution`, counted as a discarded external event.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t lent = {0};
        memcpy(lent.raw, "ack", 3);
        lent.raw_len = sizeof(lent.raw) + 1u;
        (void)event_schema_bytes_process_signal_received_with(&sm, &lent);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: a lent byte string past its bound was read\n");
            return 1;
        }
        if (event_schema_bytes_discarded_external_events(&sm) != 1u) {
            fprintf(stderr, "FAIL: a lent byte string past its bound was not refused at the door\n");
            return 1;
        }
    }

    // An event queued ahead of the lent one is handed its own payload, and the
    // lent one the lend: the queued "ack" fires the guard first.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t queued = {0};
        memcpy(queued.raw, "ack", 3);
        queued.raw_len = 3;
        event_schema_bytes_raise_signal_received_typed(&sm, &queued);
        event_schema_bytes_signal_received_payload_t lent = {0};
        memcpy(lent.raw, "no", 2);
        lent.raw_len = 2;
        (void)event_schema_bytes_process_signal_received_with(&sm, &lent);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_DONE)) {
            fprintf(stderr, "FAIL: the event queued ahead of the lent one was handed the lend\n");
            return 1;
        }
    }

    // A lent event the call's budget of external events does not reach stays
    // queued and is taken later as a delivery that carries no data, which the
    // door refuses (docs/adr/0124, D5). Two events are discarded, one at each
    // call: the "no" queued ahead of the lent one, which the call takes and no
    // transition takes (this document has one event, so the event ahead cannot
    // be one a transition takes without leaving `waiting`), and then the lent
    // one, refused at its door. Each call is read on its own, so the count
    // says which call discarded which.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);
        if (!event_schema_bytes_set_max_external_events_per_call(&sm, 1u)) {
            fprintf(stderr, "FAIL: the budget of one external event was refused\n");
            return 1;
        }

        event_schema_bytes_signal_received_payload_t queued = {0};
        memcpy(queued.raw, "no", 2);
        queued.raw_len = 2;
        event_schema_bytes_raise_signal_received_typed(&sm, &queued);
        event_schema_bytes_signal_received_payload_t lent = {0};
        memcpy(lent.raw, "ack", 3);
        lent.raw_len = 3;
        (void)event_schema_bytes_process_signal_received_with(&sm, &lent);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: the call took more external events than its budget\n");
            return 1;
        }
        if (event_schema_bytes_discarded_external_events(&sm) != 1u) {
            fprintf(stderr, "FAIL: the call did not take the event queued ahead of the lent one alone\n");
            return 1;
        }
        if (sm.lend.tag != EVENT_SCHEMA_BYTES_PAYLOAD_NONE) {
            fprintf(stderr, "FAIL: the lent struct is still held after the call returned\n");
            return 1;
        }
        event_schema_bytes_step(&sm);
        if (!event_schema_bytes_in_state(&sm, EVENT_SCHEMA_BYTES_STATE_WAITING)) {
            fprintf(stderr, "FAIL: a lent event taken after its call returned read the lend\n");
            return 1;
        }
        if (event_schema_bytes_discarded_external_events(&sm) != 2u) {
            fprintf(stderr, "FAIL: a lent event taken after its call returned was not refused as carrying no data\n");
            return 1;
        }
    }

    // A machine that is not running refuses the call and counts the event among
    // those it never looked at; a NULL struct is refused and counts nothing.
    {
        event_schema_bytes_t sm;
        REQUIRE_STARTED(event_schema_bytes_init(&sm), EVENT_SCHEMA_BYTES_START_OK);

        event_schema_bytes_signal_received_payload_t lent = {0};
        if (event_schema_bytes_process_signal_received_with(&sm, NULL)) {
            fprintf(stderr, "FAIL: a NULL lent struct was taken\n");
            return 1;
        }
        event_schema_bytes_stop(&sm);
        if (event_schema_bytes_process_signal_received_with(&sm, &lent)) {
            fprintf(stderr, "FAIL: a stopped machine took a lent event\n");
            return 1;
        }
        if (event_schema_bytes_unseen_external_events(&sm) != 1u) {
            fprintf(stderr, "FAIL: a stopped machine did not count the lent event it refused\n");
            return 1;
        }
    }

    printf("PASS: C11 EventSchema native bytes typed-payload guard\n");
    return 0;
}
