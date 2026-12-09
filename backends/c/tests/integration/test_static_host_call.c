// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) under generated C:
// a host action whose arguments are typed expressions of the machine's own
// variables, called through the vtable the machine is initialised with, and what
// a failing computation costs.
//
// The two documents are the ones the C++ suite drives
// (`tests/integration/AStaticHostIsHandedTypedValuesTest.cpp`), and the
// expected calls are the ones it states:
//
//   * `static_host_call`: each argument is read when the call is made — one call
//     per entry of `idle`, with the datamodel as it stood.
//   * `static_host_call_arguments`: an argument that overflows is a failure, not
//     a wrapped value (SCE_FORGE.md §3.4.1), so the host is NOT called with it,
//     `error.execution` is raised in the call's place (SCE Accepted Subset
//     §2.15, E12 D5), and the block the call stands in ends (docs/adr/0167, D4).
//   * `static_host_bytes`: a byte string is handed as the pointer and the length
//     of its view, whichever expression gives it, and a text as its C string.
//
// Linked WITHOUT `sce_c_scripting` and `lua54`: the machines have no script
// engine, so the link is the proof.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "static_host_bytes_sm.h"
#include "static_host_call_arguments_sm.h"
#include "static_host_call_sm.h"

// What a host recorded of the calls a machine made, as text.
typedef struct {
    char calls[8][32];
    int count;
} recorder_t;

static void record(recorder_t *r, const char *text) {
    if (r->count < 8) {
        (void)snprintf(r->calls[r->count], sizeof(r->calls[0]), "%s", text);
    }
    r->count++;
}

static void on_show_attempts(void *user_data, uint32_t count, bool exhausted) {
    char text[32];
    (void)snprintf(text, sizeof(text), "%u,%s", (unsigned)count, exhausted ? "true" : "false");
    record((recorder_t *)user_data, text);
}

// An argument that may be absent is the struct `sce/c/forge/optional.h` declares for its
// element (docs/adr/0055, step 10): recorded as `none` when it is not present and as its
// value when it is, so a present `false` is told from an absent flag.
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
    record((recorder_t *)user_data, text);
}

static void on_report(void *user_data, uint8_t next) {
    char text[32];
    (void)snprintf(text, sizeof(text), "%u", (unsigned)next);
    record((recorder_t *)user_data, text);
}

// A byte string is its pointer and its length, and is no C string: recorded as
// the bytes the length counts, after the number it is sent with.
static void on_tx_frame(void *user_data, uint16_t can_id, const uint8_t *frame, size_t frame_len) {
    char text[32];
    (void)snprintf(text, sizeof(text), "%u,%.*s", (unsigned)can_id, (int)frame_len, (const char *)frame);
    record((recorder_t *)user_data, text);
}

static void on_show_label(void *user_data, const char *label) {
    record((recorder_t *)user_data, label);
}

// The calls a recorder holds, against the calls expected, in order.
static int calls_are(const char *scenario, const recorder_t *r, const char *const *want, int want_count) {
    int bad = 0;
    if (r->count != want_count) {
        (void)fprintf(stderr, "static_host_call: FAIL [%s] - %d calls, want %d\n", scenario, r->count, want_count);
        bad = 1;
    }
    for (int i = 0; i < want_count && i < r->count && i < 8; ++i) {
        if (strcmp(r->calls[i], want[i]) != 0) {
            (void)fprintf(stderr, "static_host_call: FAIL [%s] - call %d is \"%s\", want \"%s\"\n", scenario, i,
                          r->calls[i], want[i]);
            bad = 1;
        }
    }
    return bad;
}

// A host action takes the machine's variables as typed arguments, each read when
// the call is made: one call per entry of `idle`. The fourth retry finds
// `attempts < 3` false and re-enters nothing.
static int a_host_action_takes_typed_datamodel_arguments(void) {
    recorder_t r;
    memset(&r, 0, sizeof(r));
    static_host_call_actions_t host;
    memset(&host, 0, sizeof(host));
    host.show_attempts = on_show_attempts;
    host.show_due = on_show_due;
    host.user_data = &r;

    static_host_call_t sm;
    if (static_host_call_init_with_actions(&sm, &host) != STATIC_HOST_CALL_START_OK) {
        (void)fprintf(stderr, "static_host_call: FAIL - a complete vtable was refused\n");
        return 1;
    }
    for (int i = 0; i < 4; ++i) {
        static_host_call_event_with_meta_t meta;
        memset(&meta, 0, sizeof(meta));
        meta.event = STATIC_HOST_CALL_EVENT_RETRY;
        static_host_call_raise_external(&sm, &meta);
        static_host_call_step(&sm);
    }
    const char *const want[] = {"0,false", "1,false", "2,false", "3,true"};
    return calls_are("typed arguments", &r, want, 4);
}

// A host action takes an argument that may be absent in the struct of its element:
// `plan` gives `due` a day and leaves `urgent` absent, `escalate` gives `urgent` a
// value, and `unplan` makes `due` absent and `urgent` false, which is a value and not
// an absent flag.
static int a_host_action_takes_an_argument_that_may_be_absent(void) {
    recorder_t r;
    memset(&r, 0, sizeof(r));
    static_host_call_actions_t host;
    memset(&host, 0, sizeof(host));
    host.show_attempts = on_show_attempts;
    host.show_due = on_show_due;
    host.user_data = &r;

    static_host_call_t sm;
    if (static_host_call_init_with_actions(&sm, &host) != STATIC_HOST_CALL_START_OK) {
        (void)fprintf(stderr, "static_host_call: FAIL - a complete vtable was refused\n");
        return 1;
    }
    static const static_host_call_event_t events[] = {
        STATIC_HOST_CALL_EVENT_PLAN,
        STATIC_HOST_CALL_EVENT_ESCALATE,
        STATIC_HOST_CALL_EVENT_UNPLAN,
    };
    for (size_t i = 0; i < sizeof(events) / sizeof(events[0]); ++i) {
        static_host_call_event_with_meta_t meta;
        memset(&meta, 0, sizeof(meta));
        meta.event = events[i];
        static_host_call_raise_external(&sm, &meta);
        static_host_call_step(&sm);
    }
    const char *const want[] = {"0,false", "7,none", "7,true", "none,false"};
    return calls_are("an argument that may be absent", &r, want, 4);
}

// An argument that cannot be computed is a failure, not a wrapped value: the
// host is not called, `error.execution` is raised in the call's place, and the
// block the call stands in ends, so the element after it does not run.
static int an_argument_that_overflows_stops_the_call_and_raises_an_error(void) {
    recorder_t r;
    memset(&r, 0, sizeof(r));
    static_host_call_arguments_actions_t host;
    memset(&host, 0, sizeof(host));
    host.report = on_report;
    host.user_data = &r;

    static_host_call_arguments_t sm;
    if (static_host_call_arguments_init_with_actions(&sm, &host) != STATIC_HOST_CALL_ARGUMENTS_START_OK) {
        (void)fprintf(stderr, "static_host_call: FAIL - a complete vtable was refused\n");
        return 1;
    }
    int bad = 0;
    static_host_call_arguments_event_with_meta_t meta;

    memset(&meta, 0, sizeof(meta));
    meta.event = STATIC_HOST_CALL_ARGUMENTS_EVENT_FINE;
    static_host_call_arguments_raise_external(&sm, &meta);
    static_host_call_arguments_step(&sm);
    const char *const after_fine[] = {"251"};
    bad |= calls_are("250 + 1 fits a uint8", &r, after_fine, 1);
    if (static_host_call_arguments_get_errors(&sm) != 0) {
        (void)fprintf(stderr, "static_host_call: FAIL - an argument that fit raised an error\n");
        bad = 1;
    }
    if (static_host_call_arguments_get_followed(&sm) != 1) {
        (void)fprintf(stderr, "static_host_call: FAIL - the element after a call that was made did not run\n");
        bad = 1;
    }

    memset(&meta, 0, sizeof(meta));
    meta.event = STATIC_HOST_CALL_ARGUMENTS_EVENT_OVERFLOW;
    static_host_call_arguments_raise_external(&sm, &meta);
    static_host_call_arguments_step(&sm);
    bad |= calls_are("250 + 10 does not fit, so the host is not called with 4", &r, after_fine, 1);
    if (static_host_call_arguments_get_errors(&sm) != 1) {
        (void)fprintf(stderr, "static_host_call: FAIL - error.execution was not raised and seen: errors is %u\n",
                      (unsigned)static_host_call_arguments_get_errors(&sm));
        bad = 1;
    }
    if (static_host_call_arguments_get_followed(&sm) != 1) {
        (void)fprintf(stderr, "static_host_call: FAIL - the block went on past the refused call: followed is %u\n",
                      (unsigned)static_host_call_arguments_get_followed(&sm));
        bad = 1;
    }
    return bad;
}

// A host action takes a byte string as the pointer and the length of its view,
// whichever expression gives it: a `bytes[8]` variable, a `bytes` field of a
// record variable and a conditional of the two once `useLast` is true; and a text
// as its C string, a variable's and a literal's alike.
static int a_host_action_is_handed_a_byte_string_as_its_pointer_and_length(void) {
    recorder_t r;
    memset(&r, 0, sizeof(r));
    static_host_bytes_actions_t host;
    memset(&host, 0, sizeof(host));
    host.tx_frame = on_tx_frame;
    host.show_label = on_show_label;
    host.user_data = &r;

    static_host_bytes_t sm;
    if (static_host_bytes_init_with_actions(&sm, &host) != STATIC_HOST_BYTES_START_OK) {
        (void)fprintf(stderr, "static_host_call: FAIL - a complete vtable was refused\n");
        return 1;
    }
    static const static_host_bytes_event_t events[] = {
        STATIC_HOST_BYTES_EVENT_DATUM,  STATIC_HOST_BYTES_EVENT_FIELD,    STATIC_HOST_BYTES_EVENT_NAMED_OR,
        STATIC_HOST_BYTES_EVENT_CHOICE, STATIC_HOST_BYTES_EVENT_NAMED_OR, STATIC_HOST_BYTES_EVENT_NAMED,
    };
    for (size_t i = 0; i < sizeof(events) / sizeof(events[0]); ++i) {
        static_host_bytes_event_with_meta_t meta;
        memset(&meta, 0, sizeof(meta));
        meta.event = events[i];
        static_host_bytes_raise_external(&sm, &meta);
        static_host_bytes_step(&sm);
    }
    const char *const want[] = {"7,ab", "7,cd", "none", "7,cd", "tag", "tag"};
    return calls_are("a byte string and a text", &r, want, 6);
}

int main(void) {
    int bad = 0;
    bad |= a_host_action_is_handed_a_byte_string_as_its_pointer_and_length();
    bad |= a_host_action_takes_typed_datamodel_arguments();
    bad |= a_host_action_takes_an_argument_that_may_be_absent();
    bad |= an_argument_that_overflows_stops_the_call_and_raises_an_error();
    if (bad != 0) {
        return 1;
    }
    (void)printf("static host call: ok\n");
    return 0;
}
