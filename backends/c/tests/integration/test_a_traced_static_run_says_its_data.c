// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the trace port of a `sce-static` machine says of the data at each step
// (docs/adr/0156, D17) -- C11 AOT. The twin of the Rust lane's
// `the_trace_port_says_the_datamodel_and_the_calls_of_each_step`
// (backends/rust/tests/tests/static_datamodel.rs), on the same document and the
// same events, so the two lanes are held to one text of each step.
//
// This target builds `static_host_call` with `SCE_TRACE_PORT=1`, so the machine
// tells each call of its host to the step that makes it, through the table it
// calls in place of its host's, and the hook below writes each step with the
// variables the machine's saved unit writes once the step is over. It holds:
//
//   * each step's variables, in the form a saved state writes them, an absent
//     optional as null;
//   * each step's calls, each act by its name with its arguments in that form,
//     told once and of the step that made it;
//   * every call still reaches the host, with the host's own `user_data`, and
//     with the arguments the machine computed.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_host_call.scxml

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include <sce/trace_json.h>
#include <sce/trace_port.h>

#include "static_host_call_saved.h"
#include "static_host_call_sm.h"

#if !STATIC_HOST_CALL_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

#define TOLD_MAX 8u
#define STEP_CAP 1024u

static char told[TOLD_MAX][STEP_CAP];
static size_t told_count;
static int told_unwritten;
static const static_host_call_t *traced_machine;
static int told_another_machine;

void static_host_call_trace_step(const static_host_call_t *sm, const sce_trace_step_t *step) {
    if (sm != traced_machine) {
        told_another_machine = 1;
    }
    if (told_count < TOLD_MAX) {
        sce_jw_t w;
        sce_jw_init(&w, told[told_count], STEP_CAP);
        if (!sce_trace_json_step_of(&w, step, static_host_call_trace_datamodel, sm) || !sce_jw_finish(&w)) {
            told_unwritten = 1;
        }
    }
    ++told_count;
}

// What the host was handed, as text, and the `user_data` it was handed it with.
static char host_calls[TOLD_MAX][32];
static int host_count;
static int host_handed_another;
static int host_token;

static void host_record(void *user_data, const char *text) {
    if (user_data != &host_token) {
        host_handed_another = 1;
    }
    if (host_count < (int)TOLD_MAX) {
        (void)snprintf(host_calls[host_count], sizeof(host_calls[0]), "%s", text);
    }
    ++host_count;
}

static void on_show_attempts(void *user_data, uint32_t count, bool exhausted) {
    char text[32];
    (void)snprintf(text, sizeof(text), "%u,%s", (unsigned)count, exhausted ? "true" : "false");
    host_record(user_data, text);
}

static void on_show_due(void *user_data, sce_optional_int32_t day, sce_optional_bool_t urgent) {
    char text[32];
    char day_text[16];
    if (day.present) {
        (void)snprintf(day_text, sizeof(day_text), "%d", (int)day.value);
    } else {
        (void)snprintf(day_text, sizeof(day_text), "none");
    }
    const char *urgent_text = !urgent.present ? "none" : (urgent.value ? "true" : "false");
    (void)snprintf(text, sizeof(text), "%s,%s", day_text, urgent_text);
    host_record(user_data, text);
}

int main(void) {
    static_host_call_actions_t host;
    memset(&host, 0, sizeof(host));
    host.show_attempts = on_show_attempts;
    host.show_due = on_show_due;
    host.user_data = &host_token;

    static_host_call_t sm;
    traced_machine = &sm;
    if (static_host_call_init_with_actions(&sm, &host) != STATIC_HOST_CALL_START_OK) {
        (void)fprintf(stderr, "traced static run: FAIL - a complete vtable was refused\n");
        return 1;
    }
    static const static_host_call_event_t events[] = {
        STATIC_HOST_CALL_EVENT_PLAN,
        STATIC_HOST_CALL_EVENT_RETRY,
    };
    for (size_t i = 0; i < sizeof(events) / sizeof(events[0]); ++i) {
        static_host_call_event_with_meta_t meta;
        memset(&meta, 0, sizeof(meta));
        meta.event = events[i];
        static_host_call_raise_external(&sm, &meta);
        static_host_call_step(&sm);
    }

    int bad = 0;
    if (told_another_machine) {
        (void)fprintf(stderr, "traced static run: FAIL - the hook was handed another machine than the one run\n");
        bad = 1;
    }
    if (told_unwritten) {
        (void)fprintf(stderr, "traced static run: FAIL - a step was lost, or is past %u bytes\n", STEP_CAP);
        bad = 1;
    }
    static const char *const expected[] = {
        "{\"kind\": \"start\", \"entered\": [\"idle\"], \"configuration\": [\"idle\"], "
        "\"datamodel\": {\"attempts\":0,\"due\":null,\"urgent\":null}, "
        "\"called\": [{\"name\": \"showAttempts\", "
        "\"arguments\": {\"count\":0,\"exhausted\":false}}]}",
        "{\"kind\": \"external\", \"event\": \"plan\", \"data\": null, \"fired\": [{\"source\": \"idle\", "
        "\"index\": 1}], \"exited\": [], \"entered\": [], \"configuration\": [\"idle\"], "
        "\"datamodel\": {\"attempts\":0,\"due\":7,\"urgent\":null}, \"called\": [{\"name\": \"showDue\", "
        "\"arguments\": {\"day\":7,\"urgent\":null}}]}",
        "{\"kind\": \"external\", \"event\": \"retry\", \"data\": null, \"fired\": [{\"source\": \"idle\", "
        "\"index\": 0}], \"exited\": [\"idle\"], \"entered\": [\"idle\"], \"configuration\": [\"idle\"], "
        "\"datamodel\": {\"attempts\":1,\"due\":7,\"urgent\":null}, "
        "\"called\": [{\"name\": \"showAttempts\", "
        "\"arguments\": {\"count\":1,\"exhausted\":false}}]}",
    };
    const size_t expected_count = sizeof(expected) / sizeof(expected[0]);
    if (told_count != expected_count) {
        (void)fprintf(stderr, "traced static run: FAIL - the port was told %zu steps, not %zu\n", told_count,
                      expected_count);
        bad = 1;
    }
    for (size_t i = 0u; i < expected_count && i < told_count && i < TOLD_MAX; ++i) {
        if (strcmp(told[i], expected[i]) != 0) {
            (void)fprintf(stderr, "traced static run: FAIL - step %zu is\n%s\nnot\n%s\n", i, told[i], expected[i]);
            bad = 1;
        }
    }

    // The table the machine calls in place of the host's hands every call on.
    static const char *const handed[] = {"0,false", "7,none", "1,false"};
    const int handed_count = (int)(sizeof(handed) / sizeof(handed[0]));
    if (host_count != handed_count || host_handed_another) {
        (void)fprintf(stderr, "traced static run: FAIL - the host was handed %d calls, not %d, or another user_data\n",
                      host_count, handed_count);
        bad = 1;
    }
    for (int i = 0; i < handed_count && i < host_count && i < (int)TOLD_MAX; ++i) {
        if (strcmp(host_calls[i], handed[i]) != 0) {
            (void)fprintf(stderr, "traced static run: FAIL - call %d is \"%s\", not \"%s\"\n", i, host_calls[i],
                          handed[i]);
            bad = 1;
        }
    }
    if (bad != 0) {
        return 1;
    }
    (void)printf("traced static run: ok\n");
    return 0;
}
