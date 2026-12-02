// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine printed as its own transitions runs as the machine over its tables
// does (docs/adr/0168, decision 6 and step 8) - C11 AOT.
//
// A document of the compiled class is printed twice in its `_sm.c`: the
// general interpreter over its tables (`<machine>_t`), and a function per
// effect the plan of its effects names (`<machine>_compiled_t`), which a host
// reaches through `<machine>_machine_t` because `<MACHINE>_FORM` is
// `SCE_MACHINE_FORM_COMPILED`. This drives both forms of each document side by
// side, the tables' machine as the oracle: from every configuration the
// tables' machine reaches, by the shortest path of events that reaches it, every
// event; then eight seeded runs of events, stops and new starts. After every
// call it holds the two to the same host calls, in order, the same transitions
// told to the observer, the same active states, the same top-level final and
// the same counts of discarded and unseen events, each with its last event.
//
// The C11 twin of backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs.
//
// Fixtures: tests/integration/static_class/reactive_session.scxml, whose
// content is `<sce:action>` calls, and the content-free
// integration_resources/flat_lifecycle and nested_lifecycle, which reach a
// wildcard, a prefix descriptor and an internal transition.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "flat_lifecycle_sm.h"
#include "nested_lifecycle_sm.h"
#include "reactive_session_sm.h"

// ── What one call of a form did ────────────────────────────────────────────

#define MAX_RECORDS 64

// The host calls a form made, by the name of the act, in order.
typedef struct {
    const char *act[MAX_RECORDS];
    size_t count;
    bool overflow;
} calls_t;

// The transitions a form told its observer of, by their row.
typedef struct {
    int source[MAX_RECORDS];
    uint32_t index[MAX_RECORDS];
    size_t count;
    bool overflow;
} observed_t;

static calls_t table_calls;
static calls_t compiled_calls;
static observed_t table_observed;
static observed_t compiled_observed;

static void call_made(calls_t *calls, const char *act) {
    if (calls->count == MAX_RECORDS) {
        calls->overflow = true;
        return;
    }
    calls->act[calls->count++] = act;
}

static void transition_told(observed_t *observed, int source, uint32_t index) {
    if (observed->count == MAX_RECORDS) {
        observed->overflow = true;
        return;
    }
    observed->source[observed->count] = source;
    observed->index[observed->count] = index;
    observed->count++;
}

static void forget_the_call(void) {
    memset(&table_calls, 0, sizeof table_calls);
    memset(&compiled_calls, 0, sizeof compiled_calls);
    memset(&table_observed, 0, sizeof table_observed);
    memset(&compiled_observed, 0, sizeof compiled_observed);
}

// ── A document's two forms, behind one shape ───────────────────────────────

typedef struct {
    bool (*start)(void);
    void (*deliver)(int event);
    void (*stop)(void);
    void (*destroy)(void);
    bool (*in_state)(int state);
    bool (*is_in_final_state)(void);
    bool (*terminal_state)(int *out);
    uint32_t (*discarded)(void);
    bool (*last_discarded)(int *out);
    uint32_t (*unseen)(void);
    bool (*last_unseen)(int *out);
} form_t;

typedef struct {
    const char *name;
    int form;
    int state_count;
    const char *(*state_name)(int state);
    bool (*resolve)(const char *name, int *out);
    const char *const *events;
    size_t event_count;
    form_t tables;
    form_t compiled;
} document_t;

// The readers and doors of one form of machine `P`: `P##_t` driven as a host
// drives it (`_raise_external`, then `_step`), and `P##_machine_t`, the alias,
// which is the printed machine wherever the document is of the class.
#define DOCUMENT_FORM_READERS(P, FORM, T, sm)                                                                          \
    static void P##_via_##FORM##_stop(void) {                                                                          \
        T##_stop(&sm);                                                                                                 \
    }                                                                                                                  \
    static void P##_via_##FORM##_destroy(void) {                                                                       \
        T##_destroy(&sm);                                                                                              \
    }                                                                                                                  \
    static bool P##_via_##FORM##_in_state(int state) {                                                                 \
        return T##_in_state(&sm, (P##_state_t)state);                                                                  \
    }                                                                                                                  \
    static bool P##_via_##FORM##_is_in_final_state(void) {                                                             \
        return T##_is_in_final_state(&sm);                                                                             \
    }                                                                                                                  \
    static bool P##_via_##FORM##_terminal_state(int *out) {                                                            \
        P##_state_t state = (P##_state_t)0;                                                                            \
        const bool has = T##_terminal_state(&sm, &state);                                                              \
        *out = (int)state;                                                                                             \
        return has;                                                                                                    \
    }                                                                                                                  \
    static uint32_t P##_via_##FORM##_discarded(void) {                                                                 \
        return T##_discarded_external_events(&sm);                                                                     \
    }                                                                                                                  \
    static bool P##_via_##FORM##_last_discarded(int *out) {                                                            \
        P##_event_t event = (P##_event_t)0;                                                                            \
        const bool has = T##_last_discarded_event(&sm, &event);                                                        \
        *out = (int)event;                                                                                             \
        return has;                                                                                                    \
    }                                                                                                                  \
    static uint32_t P##_via_##FORM##_unseen(void) {                                                                    \
        return T##_unseen_external_events(&sm);                                                                        \
    }                                                                                                                  \
    static bool P##_via_##FORM##_last_unseen(int *out) {                                                               \
        P##_event_t event = (P##_event_t)0;                                                                            \
        const bool has = T##_last_unseen_event(&sm, &event);                                                           \
        *out = (int)event;                                                                                             \
        return has;                                                                                                    \
    }

#define DOCUMENT_FORMS(P)                                                                                              \
    static P##_t P##_tables_sm;                                                                                        \
    static P##_machine_t P##_compiled_sm;                                                                              \
    static void P##_via_tables_deliver(int event) {                                                                    \
        P##_event_with_meta_t carrier;                                                                                 \
        memset(&carrier, 0, sizeof carrier);                                                                           \
        carrier.event = (P##_event_t)event;                                                                            \
        P##_raise_external(&P##_tables_sm, &carrier);                                                                  \
        P##_step(&P##_tables_sm);                                                                                      \
    }                                                                                                                  \
    static void P##_via_compiled_deliver(int event) {                                                                  \
        P##_machine_process_event(&P##_compiled_sm, (P##_event_t)event);                                               \
    }                                                                                                                  \
    DOCUMENT_FORM_READERS(P, tables, P, P##_tables_sm)                                                                 \
    DOCUMENT_FORM_READERS(P, compiled, P##_machine, P##_compiled_sm)                                                   \
    static const char *P##_state_label(int state) {                                                                    \
        return P##_state_name((P##_state_t)state);                                                                     \
    }                                                                                                                  \
    static bool P##_resolve(const char *name, int *out) {                                                              \
        P##_event_t event = (P##_event_t)0;                                                                            \
        const bool known = P##_resolve_event_by_name(name, &event);                                                    \
        *out = (int)event;                                                                                             \
        return known;                                                                                                  \
    }                                                                                                                  \
    void P##_observe_transition(const P##_t *sm, P##_state_t source, uint32_t index) {                                 \
        (void)sm;                                                                                                      \
        transition_told(&table_observed, (int)source, index);                                                          \
    }                                                                                                                  \
    void P##_compiled_observe_transition(const P##_compiled_t *sm, P##_state_t source, uint32_t index) {               \
        (void)sm;                                                                                                      \
        transition_told(&compiled_observed, (int)source, index);                                                       \
    }

#define DOCUMENT(P, UPPER, EVENTS)                                                                                     \
    {                                                                                                                  \
        .name = #P,                                                                                                    \
        .form = UPPER##_FORM,                                                                                          \
        .state_count = (int)UPPER##_STATE_COUNT,                                                                       \
        .state_name = P##_state_label,                                                                                 \
        .resolve = P##_resolve,                                                                                        \
        .events = EVENTS,                                                                                              \
        .event_count = sizeof(EVENTS) / sizeof(EVENTS[0]),                                                             \
        .tables =                                                                                                      \
            {                                                                                                          \
                .start = P##_via_tables_start,                                                                         \
                .deliver = P##_via_tables_deliver,                                                                     \
                .stop = P##_via_tables_stop,                                                                           \
                .destroy = P##_via_tables_destroy,                                                                     \
                .in_state = P##_via_tables_in_state,                                                                   \
                .is_in_final_state = P##_via_tables_is_in_final_state,                                                 \
                .terminal_state = P##_via_tables_terminal_state,                                                       \
                .discarded = P##_via_tables_discarded,                                                                 \
                .last_discarded = P##_via_tables_last_discarded,                                                       \
                .unseen = P##_via_tables_unseen,                                                                       \
                .last_unseen = P##_via_tables_last_unseen,                                                             \
            },                                                                                                         \
        .compiled =                                                                                                    \
            {                                                                                                          \
                .start = P##_via_compiled_start,                                                                       \
                .deliver = P##_via_compiled_deliver,                                                                   \
                .stop = P##_via_compiled_stop,                                                                         \
                .destroy = P##_via_compiled_destroy,                                                                   \
                .in_state = P##_via_compiled_in_state,                                                                 \
                .is_in_final_state = P##_via_compiled_is_in_final_state,                                               \
                .terminal_state = P##_via_compiled_terminal_state,                                                     \
                .discarded = P##_via_compiled_discarded,                                                               \
                .last_discarded = P##_via_compiled_last_discarded,                                                     \
                .unseen = P##_via_compiled_unseen,                                                                     \
                .last_unseen = P##_via_compiled_last_unseen,                                                           \
            },                                                                                                         \
    }

// ── The documents ──────────────────────────────────────────────────────────

DOCUMENT_FORMS(flat_lifecycle)
DOCUMENT_FORMS(nested_lifecycle)
DOCUMENT_FORMS(reactive_session)

static bool flat_lifecycle_via_tables_start(void) {
    return flat_lifecycle_init(&flat_lifecycle_tables_sm) == FLAT_LIFECYCLE_START_OK;
}

static bool flat_lifecycle_via_compiled_start(void) {
    return flat_lifecycle_machine_init(&flat_lifecycle_compiled_sm) == FLAT_LIFECYCLE_START_OK;
}

static bool nested_lifecycle_via_tables_start(void) {
    return nested_lifecycle_init(&nested_lifecycle_tables_sm) == NESTED_LIFECYCLE_START_OK;
}

static bool nested_lifecycle_via_compiled_start(void) {
    return nested_lifecycle_machine_init(&nested_lifecycle_compiled_sm) == NESTED_LIFECYCLE_START_OK;
}

// The host of reactive_session: every act records its name in the log its
// `user_data` names, one log for each form.
#define RECORDING_ACT(act)                                                                                             \
    static void record_##act(void *user_data) {                                                                        \
        call_made((calls_t *)user_data, #act);                                                                         \
    }

RECORDING_ACT(note_idle)
RECORDING_ACT(dial)
RECORDING_ACT(arm_timer)
RECORDING_ACT(disarm_timer)
RECORDING_ACT(report_timeout)
RECORDING_ACT(send_init)
RECORDING_ACT(send_open)
RECORDING_ACT(left_confirming)
RECORDING_ACT(start_lease)
RECORDING_ACT(note_established)
RECORDING_ACT(stop_lease)
RECORDING_ACT(note_ping)
RECORDING_ACT(send_close)
RECORDING_ACT(start_send)
RECORDING_ACT(stop_send)
RECORDING_ACT(note_closed)
RECORDING_ACT(release)

static reactive_session_actions_t reactive_session_host(calls_t *calls) {
    reactive_session_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_idle = record_note_idle;
    host.dial = record_dial;
    host.arm_timer = record_arm_timer;
    host.disarm_timer = record_disarm_timer;
    host.report_timeout = record_report_timeout;
    host.send_init = record_send_init;
    host.send_open = record_send_open;
    host.left_confirming = record_left_confirming;
    host.start_lease = record_start_lease;
    host.note_established = record_note_established;
    host.stop_lease = record_stop_lease;
    host.note_ping = record_note_ping;
    host.send_close = record_send_close;
    host.start_send = record_start_send;
    host.stop_send = record_stop_send;
    host.note_closed = record_note_closed;
    host.release = record_release;
    host.user_data = calls;
    return host;
}

static bool reactive_session_via_tables_start(void) {
    const reactive_session_actions_t host = reactive_session_host(&table_calls);
    return reactive_session_init_with_actions(&reactive_session_tables_sm, &host) == REACTIVE_SESSION_START_OK;
}

static bool reactive_session_via_compiled_start(void) {
    const reactive_session_actions_t host = reactive_session_host(&compiled_calls);
    return reactive_session_machine_init_with_actions(&reactive_session_compiled_sm, &host) ==
           REACTIVE_SESSION_START_OK;
}

static const char *const flat_lifecycle_events[] = {"start", "ping", "pause", "tick", "resume", "stop"};
static const char *const nested_lifecycle_events[] = {"abort",  "pause",      "reset",       "done",
                                                      "resume", "data.ready", "data.failed", "go"};
static const char *const reactive_session_events[] = {"open", "ping",      "close",   "timeout", "retry",
                                                      "ack",  "confirmed", "restart", "data",    "drained"};

static const document_t documents[] = {
    DOCUMENT(flat_lifecycle, FLAT_LIFECYCLE, flat_lifecycle_events),
    DOCUMENT(nested_lifecycle, NESTED_LIFECYCLE, nested_lifecycle_events),
    DOCUMENT(reactive_session, REACTIVE_SESSION, reactive_session_events),
};

// ── Holding the two forms to each other ────────────────────────────────────

// What the run did so far, written into every report of a difference.
static char trail[1024];

static void trail_reset(const char *first) {
    (void)snprintf(trail, sizeof trail, "%s", first);
}

static void trail_add(const char *step) {
    const size_t used = strlen(trail);
    if (used + 1u < sizeof trail) {
        (void)snprintf(trail + used, sizeof trail - used, " %s", step);
    }
}

static int differ(const document_t *d, const char *what) {
    (void)fprintf(stderr, "%s: FAIL - the two forms differ in %s after: %s\n", d->name, what, trail);
    return 1;
}

// 0 when the printed machine did and holds what the tables' machine did and holds.
static int hold(const document_t *d) {
    if (table_calls.overflow || compiled_calls.overflow || table_observed.overflow || compiled_observed.overflow) {
        return differ(d, "a log longer than the test keeps");
    }
    if (table_calls.count != compiled_calls.count) {
        return differ(d, "the number of host calls");
    }
    for (size_t k = 0; k < table_calls.count; ++k) {
        if (strcmp(table_calls.act[k], compiled_calls.act[k]) != 0) {
            (void)fprintf(stderr, "%s: call %zu was %s in the tables' form and %s in the printed one\n", d->name, k,
                          table_calls.act[k], compiled_calls.act[k]);
            return differ(d, "the host calls");
        }
    }
    if (table_observed.count != compiled_observed.count) {
        return differ(d, "the number of transitions told to the observer");
    }
    for (size_t k = 0; k < table_observed.count; ++k) {
        if (table_observed.source[k] != compiled_observed.source[k] ||
            table_observed.index[k] != compiled_observed.index[k]) {
            return differ(d, "the transitions told to the observer");
        }
    }
    for (int s = 0; s < d->state_count; ++s) {
        if (d->tables.in_state(s) != d->compiled.in_state(s)) {
            (void)fprintf(stderr, "%s: state %s is active in one form only\n", d->name, d->state_name(s));
            return differ(d, "the active states");
        }
    }
    if (d->tables.is_in_final_state() != d->compiled.is_in_final_state()) {
        return differ(d, "whether the run ended");
    }
    int table_value = -1;
    int compiled_value = -1;
    const bool table_ended = d->tables.terminal_state(&table_value);
    if (table_ended != d->compiled.terminal_state(&compiled_value) || (table_ended && table_value != compiled_value)) {
        return differ(d, "the top-level final the run ended in");
    }
    if (d->tables.discarded() != d->compiled.discarded()) {
        return differ(d, "the count of discarded events");
    }
    table_value = -1;
    compiled_value = -1;
    if (d->tables.last_discarded(&table_value) != d->compiled.last_discarded(&compiled_value) ||
        (d->tables.discarded() != 0u && table_value != compiled_value)) {
        return differ(d, "the last discarded event");
    }
    if (d->tables.unseen() != d->compiled.unseen()) {
        return differ(d, "the count of unseen events");
    }
    table_value = -1;
    compiled_value = -1;
    if (d->tables.last_unseen(&table_value) != d->compiled.last_unseen(&compiled_value) ||
        (d->tables.unseen() != 0u && table_value != compiled_value)) {
        return differ(d, "the last unseen event");
    }
    return 0;
}

static int start_both(const document_t *d) {
    forget_the_call();
    trail_reset("start");
    const bool tables_started = d->tables.start();
    const bool compiled_started = d->compiled.start();
    if (!tables_started || !compiled_started) {
        (void)fprintf(stderr, "%s: FAIL - a start was refused (tables %d, printed %d)\n", d->name, tables_started,
                      compiled_started);
        return 1;
    }
    return hold(d);
}

static int send_both(const document_t *d, size_t which) {
    int event = 0;
    if (!d->resolve(d->events[which], &event)) {
        (void)fprintf(stderr, "%s: FAIL - the machine has no event %s\n", d->name, d->events[which]);
        return 1;
    }
    forget_the_call();
    trail_add(d->events[which]);
    d->tables.deliver(event);
    d->compiled.deliver(event);
    return hold(d);
}

static int stop_both(const document_t *d) {
    forget_the_call();
    trail_add("<stop>");
    d->tables.stop();
    d->compiled.stop();
    return hold(d);
}

static void destroy_both(const document_t *d) {
    d->tables.destroy();
    d->compiled.destroy();
}

// ── Every configuration, every event ───────────────────────────────────────

#define MAX_CONFIGURATIONS 64
#define MAX_PATH 32

typedef struct {
    uint64_t key;
    size_t path[MAX_PATH];
    size_t length;
} reached_t;

// The configuration the tables' machine holds, and whether its run ended.
static uint64_t configuration_of(const document_t *d) {
    uint64_t key = d->tables.is_in_final_state() ? (UINT64_C(1) << 32) : 0u;
    for (int s = 0; s < d->state_count; ++s) {
        if (d->tables.in_state(s)) {
            key |= UINT64_C(1) << (unsigned)s;
        }
    }
    return key;
}

static int every_configuration_every_event(const document_t *d) {
    static reached_t reached[MAX_CONFIGURATIONS];
    size_t count = 0;
    if (start_both(d) != 0) {
        return 1;
    }
    reached[count].key = configuration_of(d);
    reached[count].length = 0;
    count++;
    destroy_both(d);
    for (size_t at = 0; at < count; ++at) {
        for (size_t e = 0; e < d->event_count; ++e) {
            if (start_both(d) != 0) {
                return 1;
            }
            for (size_t k = 0; k < reached[at].length; ++k) {
                if (send_both(d, reached[at].path[k]) != 0) {
                    return 1;
                }
            }
            if (send_both(d, e) != 0) {
                return 1;
            }
            const uint64_t key = configuration_of(d);
            bool known = false;
            for (size_t k = 0; k < count; ++k) {
                known = known || reached[k].key == key;
            }
            if (!known && count < MAX_CONFIGURATIONS && reached[at].length < MAX_PATH) {
                reached[count] = reached[at];
                reached[count].key = key;
                reached[count].path[reached[count].length++] = e;
                count++;
            }
            if (stop_both(d) != 0) {
                return 1;
            }
            destroy_both(d);
        }
    }
    if (count < 2u) {
        (void)fprintf(stderr, "%s: FAIL - the walk reached %zu configuration(s), so it measured nothing\n", d->name,
                      count);
        return 1;
    }
    return 0;
}

// ── Seeded runs: events, stops and new starts ──────────────────────────────

#define SEEDS 8u
#define STEPS 96u

static int seeded_runs(const document_t *d) {
    for (uint32_t seed = 0; seed < SEEDS; ++seed) {
        uint32_t x = seed * 2654435761u + 1u;
        if (start_both(d) != 0) {
            return 1;
        }
        for (uint32_t step = 0; step < STEPS; ++step) {
            x = x * 1664525u + 1013904223u;
            const size_t pick = (size_t)((x >> 8) % (uint32_t)(d->event_count + 2u));
            int rc = 0;
            if (pick == d->event_count) {
                rc = stop_both(d);
            } else if (pick == d->event_count + 1u) {
                destroy_both(d);
                rc = start_both(d);
            } else {
                rc = send_both(d, pick);
            }
            if (rc != 0) {
                (void)fprintf(stderr, "%s: seed %u, step %u\n", d->name, (unsigned)seed, (unsigned)step);
                return 1;
            }
        }
        destroy_both(d);
    }
    return 0;
}

int main(void) {
    int rc = 0;
    for (size_t k = 0; k < sizeof documents / sizeof documents[0]; ++k) {
        const document_t *d = &documents[k];
        // docs/adr/0168, decision 1: the document's class decides the form its alias names.
        if (d->form != SCE_MACHINE_FORM_COMPILED) {
            (void)fprintf(stderr, "%s: FAIL - the alias names the tables' machine; the document is of the class\n",
                          d->name);
            rc = 1;
            continue;
        }
        rc |= every_configuration_every_event(d);
        rc |= seeded_runs(d);
    }
    if (rc == 0) {
        printf("a_compiled_machine_runs_as_its_engine_does: PASS\n");
    }
    return rc;
}
