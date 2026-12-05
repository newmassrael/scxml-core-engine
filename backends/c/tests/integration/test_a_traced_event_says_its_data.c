// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the trace port of a `sce-static` machine says of the data an event
// carried (docs/adr/0156, D17) -- C11 AOT. `trace_port_event_data`
// (tools/codegen/templates/c/microstep.jinja2) hands the recorder the text an
// event was delivered with for an event whose data the document's model gives a
// type, and none for any other; the writer says it as the one compact JSON value
// it is. It holds:
//
//   * an event of a schema says the data its delivery carried, written again
//     compactly, member by member in the order it came;
//   * an event of no schema, `error.execution` raised by a failing assignment,
//     says none;
//   * each step's variables are the ones the event's data left.
//
// This target builds `static_payload` with `SCE_TRACE_PORT=1`.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_payload.scxml

#include <stdio.h>
#include <string.h>

#include <sce/trace_json.h>
#include <sce/trace_port.h>

#include "static_payload_saved.h"
#include "static_payload_sm.h"

#if !STATIC_PAYLOAD_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

#define TOLD_MAX 8u
#define STEP_CAP 1024u

static char told[TOLD_MAX][STEP_CAP];
static size_t told_count;
static int told_unwritten;

void static_payload_trace_step(const static_payload_t *sm, const sce_trace_step_t *step) {
    if (told_count < TOLD_MAX) {
        sce_jw_t w;
        sce_jw_init(&w, told[told_count], STEP_CAP);
        if (!sce_trace_json_step_of(&w, step, static_payload_trace_datamodel, sm) || !sce_jw_finish(&w)) {
            told_unwritten = 1;
        }
    }
    ++told_count;
}

// Deliver `day.picked` carrying `data` and take the steps it leads to.
static int pick(static_payload_t *sm, const char *data) {
    static_payload_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    if (!static_payload_resolve_event_by_name("day.picked", &meta.event)) {
        return 0;
    }
    meta.data = data;
    static_payload_raise_external(sm, &meta);
    static_payload_step(sm);
    return 1;
}

int main(void) {
    static_payload_t sm;
    if (static_payload_init(&sm) != STATIC_PAYLOAD_START_OK) {
        (void)fprintf(stderr, "traced event data: FAIL - the machine did not start\n");
        return 1;
    }
    // Written with spaces, which the step does not keep: it says the value.
    // The second day is before 2000, so `year - 2000` fails and raises
    // error.execution, which carries no data.
    if (!pick(&sm, "{ \"year\": 2026, \"month\": 9, \"dayOfMonth\": 30 }") ||
        !pick(&sm, "{\"year\":1999,\"month\":1,\"dayOfMonth\":2}")) {
        (void)fprintf(stderr, "traced event data: FAIL - the machine has no day.picked\n");
        static_payload_destroy(&sm);
        return 1;
    }
    static_payload_destroy(&sm);

    int bad = 0;
    if (told_unwritten) {
        (void)fprintf(stderr, "traced event data: FAIL - a step was lost, or is past %u bytes\n", STEP_CAP);
        bad = 1;
    }
    static const char *const expected[] = {
        "{\"kind\": \"start\", \"entered\": [\"waiting\"], \"configuration\": [\"waiting\"], "
        "\"datamodel\": {\"day\":0,\"late\":false,\"sinceEpoch\":0,\"refusals\":0}, \"called\": []}",
        "{\"kind\": \"external\", \"event\": \"day.picked\", "
        "\"data\": {\"year\":2026,\"month\":9,\"dayOfMonth\":30}, "
        "\"fired\": [{\"source\": \"waiting\", \"index\": 0}], \"exited\": [], \"entered\": [], "
        "\"configuration\": [\"waiting\"], "
        "\"datamodel\": {\"day\":30,\"late\":true,\"sinceEpoch\":26,\"refusals\":0}, \"called\": []}",
        "{\"kind\": \"external\", \"event\": \"day.picked\", "
        "\"data\": {\"year\":1999,\"month\":1,\"dayOfMonth\":2}, "
        "\"fired\": [{\"source\": \"waiting\", \"index\": 1}], \"exited\": [], \"entered\": [], "
        "\"configuration\": [\"waiting\"], "
        "\"datamodel\": {\"day\":2,\"late\":false,\"sinceEpoch\":26,\"refusals\":0}, \"called\": []}",
        "{\"kind\": \"internal\", \"event\": \"error.execution\", \"data\": null, "
        "\"fired\": [{\"source\": \"waiting\", \"index\": 2}], \"exited\": [], \"entered\": [], "
        "\"configuration\": [\"waiting\"], "
        "\"datamodel\": {\"day\":2,\"late\":false,\"sinceEpoch\":26,\"refusals\":1}, \"called\": []}",
    };
    const size_t expected_count = sizeof(expected) / sizeof(expected[0]);
    if (told_count != expected_count) {
        (void)fprintf(stderr, "traced event data: FAIL - the port was told %zu steps, not %zu\n", told_count,
                      expected_count);
        bad = 1;
    }
    for (size_t i = 0u; i < expected_count && i < told_count && i < TOLD_MAX; ++i) {
        if (strcmp(told[i], expected[i]) != 0) {
            (void)fprintf(stderr, "traced event data: FAIL - step %zu is\n%s\nnot\n%s\n", i, told[i], expected[i]);
            bad = 1;
        }
    }
    if (bad != 0) {
        return 1;
    }
    (void)printf("traced event data: ok\n");
    return 0;
}
