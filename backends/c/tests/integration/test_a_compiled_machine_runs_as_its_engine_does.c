// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine printed as its own transitions runs as the machine over its tables
// does (docs/adr/0168, decision 6 and step 8) - C11 AOT.
//
// A document of the compiled class is printed twice in its `_sm.c`: the
// general interpreter over its tables (`<machine>_t`), and its own
// transitions (`<machine>_compiled_t`), which a host reaches through
// `<machine>_machine_t` because `<MACHINE>_FORM` is
// `SCE_MACHINE_FORM_COMPILED`. The printed form is a machine of its own, a
// function per effect the plan of its effects names, for a document of the
// reactive class, and otherwise a walk of the transitions its plan names over
// the struct and inside the main event loop of the tables' machine: a plan of
// rows (raised events, eventless transitions, done events) or a plan of a
// configuration (a <parallel>, a <history>). This drives both forms of each document side by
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
// wildcard, a prefix descriptor and an internal transition, all three printed
// as machines of their own; and, printed as walks, the documents of
// tests/integration/static_class whose content is `<sce:action>` calls,
// `<raise>`, an internal `<send>` and an `<assign>` of a typed variable:
// eventless chains and their budget, events raised in turn and at the end,
// done events in order and in a chain, regions that step together and one
// that preempts a transition leaving its `<parallel>`, a `<parallel>` that
// completes, a shallow and deep `<history>`, one of them in a region, the
// `<donedata>` of a top-level and a nested `<final>`, guards that read a typed
// payload and a delivery whose payload the door refuses, and, on a clock the
// host owns, delayed sends and their cancels and two leases, which read the
// instant and an input their host holds as each turn opens; and parents that
// start, hear, cancel and are told the end of the children they invoke.

#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "done_chain_sm.h"
#include "done_in_order_sm.h"
#include "done_nested_data_sm.h"
#include "done_top_data_sm.h"
#include "eventless_after_raise_sm.h"
#include "eventless_budget_sm.h"
#include "eventless_chain_sm.h"
#include "eventless_raise_sm.h"
#include "flat_lifecycle_sm.h"
#include "fragment_slot_sm.h"
#include "history_in_region_sm.h"
#include "history_restores_sm.h"
#include "invoke_cancel_sm.h"
#include "invoke_done_sm.h"
#include "invoke_order_sm.h"
#include "keep_alive_sm.h"
#include "lease_keeper_sm.h"
#include "lease_ranged_sm.h"
#include "nested_lifecycle_sm.h"
#include "parallel_completes_sm.h"
#include "payload_scout_answered_sm.h"
#include "payload_scout_sm.h"
#include "raise_at_end_sm.h"
#include "raise_in_turn_sm.h"
#include "reactive_session_sm.h"
#include "region_preempts_leaving_sm.h"
#include "regions_step_together_sm.h"
#include "settle_timer_sm.h"

// ── What one call of a form did ────────────────────────────────────────────

#define MAX_RECORDS 64

// The transitions one call can tell the observer: a macrostep stopped at its
// budget takes SCE_MAX_MACROSTEP_MICROSTEPS microsteps past the event's own,
// each telling its transitions, so the log holds such a macrostep and the
// transitions around it.
#define MAX_TOLD (SCE_MAX_MACROSTEP_MICROSTEPS + MAX_RECORDS)

// The host calls a form made, by the name of the act, in order.
typedef struct {
    const char *act[MAX_RECORDS];
    size_t count;
    bool overflow;
} calls_t;

// The transitions a form told its observer of, by their row.
typedef struct {
    int source[MAX_TOLD];
    uint32_t index[MAX_TOLD];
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
    if (observed->count == MAX_TOLD) {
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
    // `event` delivered with `data`; NULL for a document whose deliveries carry none.
    void (*deliver_data)(int event, const char *data);
    // The word the host's row holds for the machine's input set to `word`, which
    // the machine reads as its next turn opens; NULL for a machine with no input.
    void (*hold)(uint64_t word);
    // Host-owned time moved on by `ms`; NULL for a machine that keeps no time.
    void (*advance)(uint64_t ms);
    // The events due at the host's instant taken, the clock not moved; NULL for
    // a machine that keeps no time.
    void (*tick)(void);
    // How many macrosteps the machine stopped at the budget of microsteps, and
    // the state it stood in when it last stopped one; NULL for a document whose
    // budget the test does not read.
    uint32_t (*truncated_macrosteps)(void);
    bool (*last_truncated_macrostep)(int *out);
} form_t;

// An event delivered with data, a typed payload as JSON.
typedef struct {
    const char *event;
    const char *data;
} delivery_t;

typedef struct {
    const char *name;
    int form;
    int state_count;
    const char *(*state_name)(int state);
    bool (*resolve)(const char *name, int *out);
    const char *const *events;
    size_t event_count;
    const delivery_t *deliveries;
    size_t delivery_count;
    const uint64_t *holds;
    size_t hold_count;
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
        transition_told(sm == &P##_tables_sm ? &table_observed : &compiled_observed, (int)source, index);              \
    }

// The observer a machine of its own tells. A walk runs over the struct of the
// tables' machine and tells its observer, which tells the two forms apart by
// the machine it is handed.
#define PRINTED_MACHINE_OBSERVER(P)                                                                                    \
    void P##_compiled_observe_transition(const P##_compiled_t *sm, P##_state_t source, uint32_t index) {               \
        (void)sm;                                                                                                      \
        transition_told(&compiled_observed, (int)source, index);                                                       \
    }

#define DOCUMENT_WITH(P, UPPER, EVENTS, DELIVERIES, DELIVERY_COUNT, HOLDS, HOLD_COUNT, DATA_VIA, HOLD_VIA,             \
                      ADVANCE_VIA, TICK_VIA, BUDGET_VIA)                                                               \
    {                                                                                                                  \
        .name = #P,                                                                                                    \
        .form = UPPER##_FORM,                                                                                          \
        .state_count = (int)UPPER##_STATE_COUNT,                                                                       \
        .state_name = P##_state_label,                                                                                 \
        .resolve = P##_resolve,                                                                                        \
        .events = EVENTS,                                                                                              \
        .event_count = sizeof(EVENTS) / sizeof(EVENTS[0]),                                                             \
        .deliveries = DELIVERIES,                                                                                      \
        .delivery_count = DELIVERY_COUNT,                                                                              \
        .holds = HOLDS,                                                                                                \
        .hold_count = HOLD_COUNT,                                                                                      \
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
                .deliver_data = DATA_VIA(P, tables),                                                                   \
                .hold = HOLD_VIA(P, tables),                                                                           \
                .advance = ADVANCE_VIA(P, tables),                                                                     \
                .tick = TICK_VIA(P, tables),                                                                           \
                .truncated_macrosteps = BUDGET_VIA(P, tables, truncated_macrosteps),                                   \
                .last_truncated_macrostep = BUDGET_VIA(P, tables, last_truncated_macrostep),                           \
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
                .deliver_data = DATA_VIA(P, compiled),                                                                 \
                .hold = HOLD_VIA(P, compiled),                                                                         \
                .advance = ADVANCE_VIA(P, compiled),                                                                   \
                .tick = TICK_VIA(P, compiled),                                                                         \
                .truncated_macrosteps = BUDGET_VIA(P, compiled, truncated_macrosteps),                                 \
                .last_truncated_macrostep = BUDGET_VIA(P, compiled, last_truncated_macrostep),                         \
            },                                                                                                         \
    }

// A form's door that the document has, and one it has not.
#define VIA_DATA(P, FORM) P##_via_##FORM##_deliver_data
#define VIA_ADVANCE(P, FORM) P##_via_##FORM##_advance
#define VIA_TICK(P, FORM) P##_via_##FORM##_tick
#define VIA_LEASE_ROW(P, FORM) lease_##FORM##_hold
#define VIA_NONE(P, FORM) NULL
#define VIA_BUDGET(P, FORM, READER) P##_via_##FORM##_##READER
#define VIA_NO_BUDGET(P, FORM, READER) NULL

// A document whose events carry no data and whose machine keeps no time; one
// whose loop no stable configuration ends, which the machine stops at its
// budget of microsteps; one whose host owns its time; one some of whose
// deliveries carry a payload; and a lease, whose host owns its time and holds
// the instant its peer was last heard in its row, which the machine reads as
// each turn opens.
#define DOCUMENT(P, UPPER, EVENTS)                                                                                     \
    DOCUMENT_WITH(P, UPPER, EVENTS, NULL, 0u, NULL, 0u, VIA_NONE, VIA_NONE, VIA_NONE, VIA_NONE, VIA_NO_BUDGET)
#define BUDGET_DOCUMENT(P, UPPER, EVENTS)                                                                              \
    DOCUMENT_WITH(P, UPPER, EVENTS, NULL, 0u, NULL, 0u, VIA_NONE, VIA_NONE, VIA_NONE, VIA_NONE, VIA_BUDGET)
#define TIMED_DOCUMENT(P, UPPER, EVENTS)                                                                               \
    DOCUMENT_WITH(P, UPPER, EVENTS, NULL, 0u, NULL, 0u, VIA_NONE, VIA_NONE, VIA_ADVANCE, VIA_TICK, VIA_NO_BUDGET)
#define PAYLOAD_DOCUMENT(P, UPPER, EVENTS, DELIVERIES)                                                                 \
    DOCUMENT_WITH(P, UPPER, EVENTS, DELIVERIES, sizeof(DELIVERIES) / sizeof(DELIVERIES[0]), NULL, 0u, VIA_DATA,        \
                  VIA_NONE, VIA_NONE, VIA_NONE, VIA_NO_BUDGET)
#define LEASE_DOCUMENT(P, UPPER, EVENTS)                                                                               \
    DOCUMENT_WITH(P, UPPER, EVENTS, NULL, 0u, lease_words, sizeof(lease_words) / sizeof(lease_words[0]), VIA_NONE,     \
                  VIA_LEASE_ROW, VIA_ADVANCE, VIA_TICK, VIA_NO_BUDGET)

// ── The documents ──────────────────────────────────────────────────────────

DOCUMENT_FORMS(flat_lifecycle)
DOCUMENT_FORMS(nested_lifecycle)
DOCUMENT_FORMS(reactive_session)
DOCUMENT_FORMS(eventless_chain)
DOCUMENT_FORMS(eventless_raise)
DOCUMENT_FORMS(eventless_after_raise)
DOCUMENT_FORMS(eventless_budget)
DOCUMENT_FORMS(raise_in_turn)
DOCUMENT_FORMS(raise_at_end)
DOCUMENT_FORMS(done_chain)
DOCUMENT_FORMS(done_in_order)
DOCUMENT_FORMS(regions_step_together)
DOCUMENT_FORMS(region_preempts_leaving)
DOCUMENT_FORMS(parallel_completes)
DOCUMENT_FORMS(history_restores)
DOCUMENT_FORMS(history_in_region)
DOCUMENT_FORMS(done_top_data)
DOCUMENT_FORMS(done_nested_data)
DOCUMENT_FORMS(fragment_slot)
DOCUMENT_FORMS(keep_alive)
DOCUMENT_FORMS(settle_timer)
DOCUMENT_FORMS(payload_scout)
DOCUMENT_FORMS(payload_scout_answered)
DOCUMENT_FORMS(lease_keeper)
DOCUMENT_FORMS(lease_ranged)
DOCUMENT_FORMS(invoke_done)
DOCUMENT_FORMS(invoke_order)
DOCUMENT_FORMS(invoke_cancel)
PRINTED_MACHINE_OBSERVER(flat_lifecycle)
PRINTED_MACHINE_OBSERVER(nested_lifecycle)
PRINTED_MACHINE_OBSERVER(reactive_session)

// The starts of a document with no host: each form started bare.
#define BARE_STARTS(P, UPPER)                                                                                          \
    static bool P##_via_tables_start(void) {                                                                           \
        return P##_init(&P##_tables_sm) == UPPER##_START_OK;                                                           \
    }                                                                                                                  \
    static bool P##_via_compiled_start(void) {                                                                         \
        return P##_machine_init(&P##_compiled_sm) == UPPER##_START_OK;                                                 \
    }

// The starts of a document whose content calls its host: each form started
// with the host `P##_host` builds over that form's log of calls.
#define HOSTED_STARTS(P, UPPER)                                                                                        \
    static bool P##_via_tables_start(void) {                                                                           \
        const P##_actions_t host = P##_host(&table_calls);                                                             \
        return P##_init_with_actions(&P##_tables_sm, &host) == UPPER##_START_OK;                                       \
    }                                                                                                                  \
    static bool P##_via_compiled_start(void) {                                                                         \
        const P##_actions_t host = P##_host(&compiled_calls);                                                          \
        return P##_machine_init_with_actions(&P##_compiled_sm, &host) == UPPER##_START_OK;                             \
    }

// A document whose machine keeps time: each form started on a clock its host
// owns, from 0 ms, and moved on by the host alone.
#define TIMED_HOSTED_STARTS(P, UPPER)                                                                                  \
    static bool P##_via_tables_start(void) {                                                                           \
        const P##_actions_t host = P##_host(&table_calls);                                                             \
        return P##_init_with_clock(&P##_tables_sm, sce_clock_manual(0u), &host) == UPPER##_START_OK;                   \
    }                                                                                                                  \
    static bool P##_via_compiled_start(void) {                                                                         \
        const P##_actions_t host = P##_host(&compiled_calls);                                                          \
        return P##_machine_init_with_clock(&P##_compiled_sm, sce_clock_manual(0u), &host) == UPPER##_START_OK;         \
    }

// The doors of a machine whose host owns its time: each form's clock moved on,
// and each form ticked at the instant it stands at.
#define CLOCK_FORMS(P)                                                                                                 \
    static void P##_via_tables_advance(uint64_t ms) {                                                                  \
        P##_advance_time_ms(&P##_tables_sm, ms);                                                                       \
    }                                                                                                                  \
    static void P##_via_compiled_advance(uint64_t ms) {                                                                \
        P##_machine_advance_time_ms(&P##_compiled_sm, ms);                                                             \
    }                                                                                                                  \
    static void P##_via_tables_tick(void) {                                                                            \
        P##_tick(&P##_tables_sm);                                                                                      \
    }                                                                                                                  \
    static void P##_via_compiled_tick(void) {                                                                          \
        P##_machine_tick(&P##_compiled_sm);                                                                            \
    }

// A document some of whose deliveries carry a payload: each form handed the
// event with its data as a host hands it, then stepped.
#define PAYLOAD_FORMS(P)                                                                                               \
    static void P##_via_tables_deliver_data(int event, const char *data) {                                             \
        P##_event_with_meta_t carrier;                                                                                 \
        memset(&carrier, 0, sizeof carrier);                                                                           \
        carrier.event = (P##_event_t)event;                                                                            \
        carrier.data = data;                                                                                           \
        P##_raise_external(&P##_tables_sm, &carrier);                                                                  \
        P##_step(&P##_tables_sm);                                                                                      \
    }                                                                                                                  \
    static void P##_via_compiled_deliver_data(int event, const char *data) {                                           \
        P##_event_with_meta_t carrier;                                                                                 \
        memset(&carrier, 0, sizeof carrier);                                                                           \
        carrier.event = (P##_event_t)event;                                                                            \
        carrier.data = data;                                                                                           \
        P##_machine_raise_external(&P##_compiled_sm, &carrier);                                                        \
        P##_machine_step(&P##_compiled_sm);                                                                            \
    }

BARE_STARTS(flat_lifecycle, FLAT_LIFECYCLE)
BARE_STARTS(nested_lifecycle, NESTED_LIFECYCLE)
BARE_STARTS(eventless_budget, EVENTLESS_BUDGET)

// The readers of a machine's budget of microsteps, each form's. The walk runs
// over the struct of the tables' machine, so both are read through the tables'
// machine's readers, as a host reads them.
#define BUDGET_FORMS(P)                                                                                                \
    static uint32_t P##_via_tables_truncated_macrosteps(void) {                                                        \
        return P##_truncated_macrosteps(&P##_tables_sm);                                                               \
    }                                                                                                                  \
    static uint32_t P##_via_compiled_truncated_macrosteps(void) {                                                      \
        return P##_truncated_macrosteps(&P##_compiled_sm);                                                             \
    }                                                                                                                  \
    static bool P##_via_tables_last_truncated_macrostep(int *out) {                                                    \
        P##_state_t state = (P##_state_t)0;                                                                            \
        const bool has = P##_last_truncated_macrostep_state(&P##_tables_sm, &state);                                   \
        *out = (int)state;                                                                                             \
        return has;                                                                                                    \
    }                                                                                                                  \
    static bool P##_via_compiled_last_truncated_macrostep(int *out) {                                                  \
        P##_state_t state = (P##_state_t)0;                                                                            \
        const bool has = P##_last_truncated_macrostep_state(&P##_compiled_sm, &state);                                 \
        *out = (int)state;                                                                                             \
        return has;                                                                                                    \
    }

BUDGET_FORMS(eventless_budget)

// The host of a document whose content calls its host: every act records its
// name in the log its `user_data` names, one log for each form.
#define RECORDING_ACT(P, act)                                                                                          \
    static void P##_record_##act(void *user_data) {                                                                    \
        call_made((calls_t *)user_data, #act);                                                                         \
    }

RECORDING_ACT(reactive_session, note_idle)
RECORDING_ACT(reactive_session, dial)
RECORDING_ACT(reactive_session, arm_timer)
RECORDING_ACT(reactive_session, disarm_timer)
RECORDING_ACT(reactive_session, report_timeout)
RECORDING_ACT(reactive_session, send_init)
RECORDING_ACT(reactive_session, send_open)
RECORDING_ACT(reactive_session, left_confirming)
RECORDING_ACT(reactive_session, start_lease)
RECORDING_ACT(reactive_session, note_established)
RECORDING_ACT(reactive_session, stop_lease)
RECORDING_ACT(reactive_session, note_ping)
RECORDING_ACT(reactive_session, send_close)
RECORDING_ACT(reactive_session, start_send)
RECORDING_ACT(reactive_session, stop_send)
RECORDING_ACT(reactive_session, note_closed)
RECORDING_ACT(reactive_session, release)

static reactive_session_actions_t reactive_session_host(calls_t *calls) {
    reactive_session_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_idle = reactive_session_record_note_idle;
    host.dial = reactive_session_record_dial;
    host.arm_timer = reactive_session_record_arm_timer;
    host.disarm_timer = reactive_session_record_disarm_timer;
    host.report_timeout = reactive_session_record_report_timeout;
    host.send_init = reactive_session_record_send_init;
    host.send_open = reactive_session_record_send_open;
    host.left_confirming = reactive_session_record_left_confirming;
    host.start_lease = reactive_session_record_start_lease;
    host.note_established = reactive_session_record_note_established;
    host.stop_lease = reactive_session_record_stop_lease;
    host.note_ping = reactive_session_record_note_ping;
    host.send_close = reactive_session_record_send_close;
    host.start_send = reactive_session_record_start_send;
    host.stop_send = reactive_session_record_stop_send;
    host.note_closed = reactive_session_record_note_closed;
    host.release = reactive_session_record_release;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(reactive_session, REACTIVE_SESSION)

RECORDING_ACT(eventless_chain, booted)
RECORDING_ACT(eventless_chain, note_go)
RECORDING_ACT(eventless_chain, enter_first)
RECORDING_ACT(eventless_chain, enter_second)
RECORDING_ACT(eventless_chain, leave_second)
RECORDING_ACT(eventless_chain, enter_rest)

static eventless_chain_actions_t eventless_chain_host(calls_t *calls) {
    eventless_chain_actions_t host;
    memset(&host, 0, sizeof host);
    host.booted = eventless_chain_record_booted;
    host.note_go = eventless_chain_record_note_go;
    host.enter_first = eventless_chain_record_enter_first;
    host.enter_second = eventless_chain_record_enter_second;
    host.leave_second = eventless_chain_record_leave_second;
    host.enter_rest = eventless_chain_record_enter_rest;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(eventless_chain, EVENTLESS_CHAIN)

RECORDING_ACT(eventless_raise, enter_busy)
RECORDING_ACT(eventless_raise, raised_note)
RECORDING_ACT(eventless_raise, enter_settled)

static eventless_raise_actions_t eventless_raise_host(calls_t *calls) {
    eventless_raise_actions_t host;
    memset(&host, 0, sizeof host);
    host.enter_busy = eventless_raise_record_enter_busy;
    host.raised_note = eventless_raise_record_raised_note;
    host.enter_settled = eventless_raise_record_enter_settled;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(eventless_raise, EVENTLESS_RAISE)

RECORDING_ACT(eventless_after_raise, enter_waiting)
RECORDING_ACT(eventless_after_raise, armed)
RECORDING_ACT(eventless_after_raise, enter_primed)

static eventless_after_raise_actions_t eventless_after_raise_host(calls_t *calls) {
    eventless_after_raise_actions_t host;
    memset(&host, 0, sizeof host);
    host.enter_waiting = eventless_after_raise_record_enter_waiting;
    host.armed = eventless_after_raise_record_armed;
    host.enter_primed = eventless_after_raise_record_enter_primed;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(eventless_after_raise, EVENTLESS_AFTER_RAISE)

RECORDING_ACT(raise_in_turn, raised_both)
RECORDING_ACT(raise_in_turn, took_first)
RECORDING_ACT(raise_in_turn, took_second_first)
RECORDING_ACT(raise_in_turn, took_second)

static raise_in_turn_actions_t raise_in_turn_host(calls_t *calls) {
    raise_in_turn_actions_t host;
    memset(&host, 0, sizeof host);
    host.raised_both = raise_in_turn_record_raised_both;
    host.took_first = raise_in_turn_record_took_first;
    host.took_second_first = raise_in_turn_record_took_second_first;
    host.took_second = raise_in_turn_record_took_second;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(raise_in_turn, RAISE_IN_TURN)

RECORDING_ACT(raise_at_end, finished)
RECORDING_ACT(raise_at_end, took_leftover)

static raise_at_end_actions_t raise_at_end_host(calls_t *calls) {
    raise_at_end_actions_t host;
    memset(&host, 0, sizeof host);
    host.finished = raise_at_end_record_finished;
    host.took_leftover = raise_at_end_record_took_leftover;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(raise_at_end, RAISE_AT_END)

RECORDING_ACT(done_chain, inner_reported)
RECORDING_ACT(done_chain, outer_reported)
RECORDING_ACT(done_chain, inner_finished)
RECORDING_ACT(done_chain, outer_finished)
RECORDING_ACT(done_chain, entered_after)

static done_chain_actions_t done_chain_host(calls_t *calls) {
    done_chain_actions_t host;
    memset(&host, 0, sizeof host);
    host.inner_reported = done_chain_record_inner_reported;
    host.outer_reported = done_chain_record_outer_reported;
    host.inner_finished = done_chain_record_inner_finished;
    host.outer_finished = done_chain_record_outer_finished;
    host.entered_after = done_chain_record_entered_after;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(done_chain, DONE_CHAIN)

RECORDING_ACT(done_in_order, took_content)
RECORDING_ACT(done_in_order, took_entry)
RECORDING_ACT(done_in_order, work_done)
RECORDING_ACT(done_in_order, finishing)
RECORDING_ACT(done_in_order, entered_finished)

static done_in_order_actions_t done_in_order_host(calls_t *calls) {
    done_in_order_actions_t host;
    memset(&host, 0, sizeof host);
    host.took_content = done_in_order_record_took_content;
    host.took_entry = done_in_order_record_took_entry;
    host.work_done = done_in_order_record_work_done;
    host.finishing = done_in_order_record_finishing;
    host.entered_finished = done_in_order_record_entered_finished;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(done_in_order, DONE_IN_ORDER)

RECORDING_ACT(regions_step_together, entered_both)
RECORDING_ACT(regions_step_together, left_both)
RECORDING_ACT(regions_step_together, heard_left)
RECORDING_ACT(regions_step_together, heard_right)
RECORDING_ACT(regions_step_together, left_a_exited)
RECORDING_ACT(regions_step_together, left_stepped)
RECORDING_ACT(regions_step_together, left_b_entered)
RECORDING_ACT(regions_step_together, right_a_exited)
RECORDING_ACT(regions_step_together, right_stepped)
RECORDING_ACT(regions_step_together, right_b_entered)

static regions_step_together_actions_t regions_step_together_host(calls_t *calls) {
    regions_step_together_actions_t host;
    memset(&host, 0, sizeof host);
    host.entered_both = regions_step_together_record_entered_both;
    host.left_both = regions_step_together_record_left_both;
    host.heard_left = regions_step_together_record_heard_left;
    host.heard_right = regions_step_together_record_heard_right;
    host.left_a_exited = regions_step_together_record_left_a_exited;
    host.left_stepped = regions_step_together_record_left_stepped;
    host.left_b_entered = regions_step_together_record_left_b_entered;
    host.right_a_exited = regions_step_together_record_right_a_exited;
    host.right_stepped = regions_step_together_record_right_stepped;
    host.right_b_entered = regions_step_together_record_right_b_entered;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(regions_step_together, REGIONS_STEP_TOGETHER)

RECORDING_ACT(region_preempts_leaving, left_both_on_split)
RECORDING_ACT(region_preempts_leaving, left_both_on_quit)
RECORDING_ACT(region_preempts_leaving, left_split)
RECORDING_ACT(region_preempts_leaving, right_quit)
RECORDING_ACT(region_preempts_leaving, entered_out)

static region_preempts_leaving_actions_t region_preempts_leaving_host(calls_t *calls) {
    region_preempts_leaving_actions_t host;
    memset(&host, 0, sizeof host);
    host.left_both_on_split = region_preempts_leaving_record_left_both_on_split;
    host.left_both_on_quit = region_preempts_leaving_record_left_both_on_quit;
    host.left_split = region_preempts_leaving_record_left_split;
    host.right_quit = region_preempts_leaving_record_right_quit;
    host.entered_out = region_preempts_leaving_record_entered_out;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(region_preempts_leaving, REGION_PREEMPTS_LEAVING)

RECORDING_ACT(parallel_completes, left_reported)
RECORDING_ACT(parallel_completes, both_reported)
RECORDING_ACT(parallel_completes, left_finished)
RECORDING_ACT(parallel_completes, right_finished)
RECORDING_ACT(parallel_completes, entered_after)
RECORDING_ACT(parallel_completes, ended)

static parallel_completes_actions_t parallel_completes_host(calls_t *calls) {
    parallel_completes_actions_t host;
    memset(&host, 0, sizeof host);
    host.left_reported = parallel_completes_record_left_reported;
    host.both_reported = parallel_completes_record_both_reported;
    host.left_finished = parallel_completes_record_left_finished;
    host.right_finished = parallel_completes_record_right_finished;
    host.entered_after = parallel_completes_record_entered_after;
    host.ended = parallel_completes_record_ended;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(parallel_completes, PARALLEL_COMPLETES)

RECORDING_ACT(history_restores, entered_one_end)
RECORDING_ACT(history_restores, entered_phase_two)
RECORDING_ACT(history_restores, entered_two_start)
RECORDING_ACT(history_restores, entered_two_end)

static history_restores_actions_t history_restores_host(calls_t *calls) {
    history_restores_actions_t host;
    memset(&host, 0, sizeof host);
    host.entered_one_end = history_restores_record_entered_one_end;
    host.entered_phase_two = history_restores_record_entered_phase_two;
    host.entered_two_start = history_restores_record_entered_two_start;
    host.entered_two_end = history_restores_record_entered_two_end;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(history_restores, HISTORY_RESTORES)

RECORDING_ACT(history_in_region, left_remembered_nothing)
RECORDING_ACT(history_in_region, entered_left_two)
RECORDING_ACT(history_in_region, entered_right)

static history_in_region_actions_t history_in_region_host(calls_t *calls) {
    history_in_region_actions_t host;
    memset(&host, 0, sizeof host);
    host.left_remembered_nothing = history_in_region_record_left_remembered_nothing;
    host.entered_left_two = history_in_region_record_entered_left_two;
    host.entered_right = history_in_region_record_entered_right;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(history_in_region, HISTORY_IN_REGION)

RECORDING_ACT(done_top_data, ticked)
RECORDING_ACT(done_top_data, entered_done)

static done_top_data_actions_t done_top_data_host(calls_t *calls) {
    done_top_data_actions_t host;
    memset(&host, 0, sizeof host);
    host.ticked = done_top_data_record_ticked;
    host.entered_done = done_top_data_record_entered_done;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(done_top_data, DONE_TOP_DATA)

RECORDING_ACT(done_nested_data, job_passed)
RECORDING_ACT(done_nested_data, job_ended)

static done_nested_data_actions_t done_nested_data_host(calls_t *calls) {
    done_nested_data_actions_t host;
    memset(&host, 0, sizeof host);
    host.job_passed = done_nested_data_record_job_passed;
    host.job_ended = done_nested_data_record_job_ended;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(done_nested_data, DONE_NESTED_DATA)

RECORDING_ACT(fragment_slot, clear_slot)
RECORDING_ACT(fragment_slot, start_message)
RECORDING_ACT(fragment_slot, deliver_single)
RECORDING_ACT(fragment_slot, append_fragment)
RECORDING_ACT(fragment_slot, restart_message)
RECORDING_ACT(fragment_slot, deliver_message)
RECORDING_ACT(fragment_slot, report_expired)

static fragment_slot_actions_t fragment_slot_host(calls_t *calls) {
    fragment_slot_actions_t host;
    memset(&host, 0, sizeof host);
    host.clear_slot = fragment_slot_record_clear_slot;
    host.start_message = fragment_slot_record_start_message;
    host.deliver_single = fragment_slot_record_deliver_single;
    host.append_fragment = fragment_slot_record_append_fragment;
    host.restart_message = fragment_slot_record_restart_message;
    host.deliver_message = fragment_slot_record_deliver_message;
    host.report_expired = fragment_slot_record_report_expired;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(fragment_slot, FRAGMENT_SLOT)

RECORDING_ACT(keep_alive, send_keepalive)

static keep_alive_actions_t keep_alive_host(calls_t *calls) {
    keep_alive_actions_t host;
    memset(&host, 0, sizeof host);
    host.send_keepalive = keep_alive_record_send_keepalive;
    host.user_data = calls;
    return host;
}

TIMED_HOSTED_STARTS(keep_alive, KEEP_ALIVE)
CLOCK_FORMS(keep_alive)

RECORDING_ACT(settle_timer, note_settled)
RECORDING_ACT(settle_timer, note_signal)
RECORDING_ACT(settle_timer, note_gave_up)
RECORDING_ACT(settle_timer, note_late_give_up)

static settle_timer_actions_t settle_timer_host(calls_t *calls) {
    settle_timer_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_settled = settle_timer_record_note_settled;
    host.note_signal = settle_timer_record_note_signal;
    host.note_gave_up = settle_timer_record_note_gave_up;
    host.note_late_give_up = settle_timer_record_note_late_give_up;
    host.user_data = calls;
    return host;
}

TIMED_HOSTED_STARTS(settle_timer, SETTLE_TIMER)
CLOCK_FORMS(settle_timer)

// The deliveries of `scout.start` with data, which the two scouts share: a
// payload each guard answers both ways on, and one whose peer is past its
// bound, which the door refuses.
static const delivery_t scout_deliveries[] = {
    {"scout.start", "{\"exit_on_first\":1,\"peer\":\"home\"}"},
    {"scout.start", "{\"exit_on_first\":0,\"peer\":\"home\"}"},
    {"scout.start", "{\"exit_on_first\":0,\"peer\":\"away\"}"},
    {"scout.start", "{\"exit_on_first\":1,\"peer\":\"far_too_long\"}"},
};

PAYLOAD_FORMS(payload_scout)

RECORDING_ACT(payload_scout, note_idle)
RECORDING_ACT(payload_scout, start_once)
RECORDING_ACT(payload_scout, start_sweep)
RECORDING_ACT(payload_scout, stop_scouting)
RECORDING_ACT(payload_scout, narrow)
RECORDING_ACT(payload_scout, note_restart)
RECORDING_ACT(payload_scout, probe_once)
RECORDING_ACT(payload_scout, released)

static payload_scout_actions_t payload_scout_host(calls_t *calls) {
    payload_scout_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_idle = payload_scout_record_note_idle;
    host.start_once = payload_scout_record_start_once;
    host.start_sweep = payload_scout_record_start_sweep;
    host.stop_scouting = payload_scout_record_stop_scouting;
    host.narrow = payload_scout_record_narrow;
    host.note_restart = payload_scout_record_note_restart;
    host.probe_once = payload_scout_record_probe_once;
    host.released = payload_scout_record_released;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(payload_scout, PAYLOAD_SCOUT)

PAYLOAD_FORMS(payload_scout_answered)

RECORDING_ACT(payload_scout_answered, start_once)
RECORDING_ACT(payload_scout_answered, start_sweep)
RECORDING_ACT(payload_scout_answered, note_refused)

static payload_scout_answered_actions_t payload_scout_answered_host(calls_t *calls) {
    payload_scout_answered_actions_t host;
    memset(&host, 0, sizeof host);
    host.start_once = payload_scout_answered_record_start_once;
    host.start_sweep = payload_scout_answered_record_start_sweep;
    host.note_refused = payload_scout_answered_record_note_refused;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(payload_scout_answered, PAYLOAD_SCOUT_ANSWERED)

RECORDING_ACT(invoke_done, heard_ready)
RECORDING_ACT(invoke_done, first_done)
RECORDING_ACT(invoke_done, later_done)

static invoke_done_actions_t invoke_done_host(calls_t *calls) {
    invoke_done_actions_t host;
    memset(&host, 0, sizeof host);
    host.heard_ready = invoke_done_record_heard_ready;
    host.first_done = invoke_done_record_first_done;
    host.later_done = invoke_done_record_later_done;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(invoke_done, INVOKE_DONE)

RECORDING_ACT(invoke_order, heard_a)
RECORDING_ACT(invoke_order, heard_b)
RECORDING_ACT(invoke_order, heard_c)
RECORDING_ACT(invoke_order, b_done)
RECORDING_ACT(invoke_order, c_done)

static invoke_order_actions_t invoke_order_host(calls_t *calls) {
    invoke_order_actions_t host;
    memset(&host, 0, sizeof host);
    host.heard_a = invoke_order_record_heard_a;
    host.heard_b = invoke_order_record_heard_b;
    host.heard_c = invoke_order_record_heard_c;
    host.b_done = invoke_order_record_b_done;
    host.c_done = invoke_order_record_c_done;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(invoke_order, INVOKE_ORDER)

RECORDING_ACT(invoke_cancel, heard_started)
RECORDING_ACT(invoke_cancel, heard_left)
RECORDING_ACT(invoke_cancel, abandoned)
RECORDING_ACT(invoke_cancel, heard_passer)
RECORDING_ACT(invoke_cancel, passed)

static invoke_cancel_actions_t invoke_cancel_host(calls_t *calls) {
    invoke_cancel_actions_t host;
    memset(&host, 0, sizeof host);
    host.heard_started = invoke_cancel_record_heard_started;
    host.heard_left = invoke_cancel_record_heard_left;
    host.abandoned = invoke_cancel_record_abandoned;
    host.heard_passer = invoke_cancel_record_heard_passer;
    host.passed = invoke_cancel_record_passed;
    host.user_data = calls;
    return host;
}

HOSTED_STARTS(invoke_cancel, INVOKE_CANCEL)

// The row a lease's host keeps, one for each form: the instant its peer was
// last heard, which a receipt moves with no call into the machine, and the log
// of the calls the machine made of it, each read of an input among them
// (docs/adr/0172, D2: one read as each turn opens).
typedef struct {
    calls_t *calls;
    uint64_t heard_ms;
} lease_row_t;

static lease_row_t lease_tables_row;
static lease_row_t lease_compiled_row;

static void lease_tables_hold(uint64_t word) {
    lease_tables_row.heard_ms = word;
}

static void lease_compiled_hold(uint64_t word) {
    lease_compiled_row.heard_ms = word;
}

// A row as the start finds it: nothing heard yet, and calls logged in `calls`.
static lease_row_t *lease_row_reset(lease_row_t *row, calls_t *calls) {
    row->calls = calls;
    row->heard_ms = 0u;
    return row;
}

static void lease_note_held(void *user_data) {
    call_made(((lease_row_t *)user_data)->calls, "note_held");
}

static void lease_expire(void *user_data) {
    call_made(((lease_row_t *)user_data)->calls, "expire");
}

static uint64_t lease_heard_ms(void *user_data) {
    lease_row_t *row = (lease_row_t *)user_data;
    call_made(row->calls, "heard_ms");
    return row->heard_ms;
}

// The ranged lease's lease, one value of its declared range (docs/adr/0172, D1a).
static lease_ranged_input_lease_ms_t lease_ranged_lease_ms(void *user_data) {
    call_made(((lease_row_t *)user_data)->calls, "lease_ms");
    const lease_ranged_input_lease_ms_t lease = {.value = 100u};
    return lease;
}

static lease_keeper_actions_t lease_keeper_host(lease_row_t *row) {
    lease_keeper_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_held = lease_note_held;
    host.expire = lease_expire;
    host.heard_ms = lease_heard_ms;
    host.user_data = row;
    return host;
}

static lease_ranged_actions_t lease_ranged_host(lease_row_t *row) {
    lease_ranged_actions_t host;
    memset(&host, 0, sizeof host);
    host.note_held = lease_note_held;
    host.expire = lease_expire;
    host.heard_ms = lease_heard_ms;
    host.lease_ms = lease_ranged_lease_ms;
    host.user_data = row;
    return host;
}

// The starts of a lease: each form on a clock its host owns, from 0 ms, with a
// row of its own.
#define LEASE_STARTS(P, UPPER)                                                                                         \
    static bool P##_via_tables_start(void) {                                                                           \
        const P##_actions_t host = P##_host(lease_row_reset(&lease_tables_row, &table_calls));                         \
        return P##_init_with_clock(&P##_tables_sm, sce_clock_manual(0u), &host) == UPPER##_START_OK;                   \
    }                                                                                                                  \
    static bool P##_via_compiled_start(void) {                                                                         \
        const P##_actions_t host = P##_host(lease_row_reset(&lease_compiled_row, &compiled_calls));                    \
        return P##_machine_init_with_clock(&P##_compiled_sm, sce_clock_manual(0u), &host) == UPPER##_START_OK;         \
    }

LEASE_STARTS(lease_keeper, LEASE_KEEPER)
CLOCK_FORMS(lease_keeper)
LEASE_STARTS(lease_ranged, LEASE_RANGED)
CLOCK_FORMS(lease_ranged)

// The instants a lease's host is told its peer was heard at: in the past, at
// the instant of a step and in the future, which the saturating elapsed time
// reads as none.
static const uint64_t lease_words[] = {0u, 60u, 500u};

static const char *const flat_lifecycle_events[] = {"start", "ping", "pause", "tick", "resume", "stop"};
static const char *const nested_lifecycle_events[] = {"abort",  "pause",      "reset",       "done",
                                                      "resume", "data.ready", "data.failed", "go"};
static const char *const reactive_session_events[] = {"open", "ping",      "close",   "timeout", "retry",
                                                      "ack",  "confirmed", "restart", "data",    "drained"};

static const char *const eventless_chain_events[] = {"go", "again", "stop"};
static const char *const eventless_raise_events[] = {"go", "stop"};
static const char *const eventless_after_raise_events[] = {"go", "arm", "stop"};
static const char *const eventless_budget_events[] = {"spin", "reset", "stop"};
static const char *const raise_in_turn_events[] = {"go", "first", "second", "stop"};
static const char *const raise_at_end_events[] = {"finish", "leftover", "back"};
static const char *const done_chain_events[] = {"go", "finish", "back"};
static const char *const done_in_order_events[] = {"go", "finish", "from_content", "from_entry", "stop"};
static const char *const regions_step_together_events[] = {"go", "step", "back", "left_moved", "right_moved", "stop"};
static const char *const region_preempts_leaving_events[] = {"split", "quit", "back"};
static const char *const parallel_completes_events[] = {"go", "finish_left", "finish_right", "quit"};
static const char *const history_restores_events[] = {"go", "next", "pause", "resume_shallow", "resume_deep"};
static const char *const history_in_region_events[] = {"go", "flip", "turn", "away", "resume"};
static const char *const done_top_data_events[] = {"tick", "finish", "finish_text", "finish_value", "abandon"};
static const char *const done_nested_data_events[] = {"tick", "go", "pass", "fail", "skip"};
static const char *const fragment_slot_events[] = {"fragment.first", "fragment.next", "fragment.last",
                                                   "slot.timeout",   "slot.reset",    "slot.release"};
static const char *const keep_alive_events[] = {"start", "traffic", "pause", "close"};
static const char *const settle_timer_events[] = {"signal", "reset"};
static const char *const payload_scout_events[] = {"scout.start", "found", "shutdown"};
static const char *const payload_scout_answered_events[] = {"scout.start", "reset"};
static const char *const lease_keeper_events[] = {"heard", "lease.check", "close"};
static const char *const lease_ranged_events[] = {"lease.check", "close"};
static const char *const invoke_done_events[] = {"go", "stop"};
static const char *const invoke_order_events[] = {"go", "reset"};
static const char *const invoke_cancel_events[] = {"go", "pass", "abandon"};

static const document_t documents[] = {
    DOCUMENT(flat_lifecycle, FLAT_LIFECYCLE, flat_lifecycle_events),
    DOCUMENT(nested_lifecycle, NESTED_LIFECYCLE, nested_lifecycle_events),
    DOCUMENT(reactive_session, REACTIVE_SESSION, reactive_session_events),
    DOCUMENT(eventless_chain, EVENTLESS_CHAIN, eventless_chain_events),
    DOCUMENT(eventless_raise, EVENTLESS_RAISE, eventless_raise_events),
    DOCUMENT(eventless_after_raise, EVENTLESS_AFTER_RAISE, eventless_after_raise_events),
    BUDGET_DOCUMENT(eventless_budget, EVENTLESS_BUDGET, eventless_budget_events),
    DOCUMENT(raise_in_turn, RAISE_IN_TURN, raise_in_turn_events),
    DOCUMENT(raise_at_end, RAISE_AT_END, raise_at_end_events),
    DOCUMENT(done_chain, DONE_CHAIN, done_chain_events),
    DOCUMENT(done_in_order, DONE_IN_ORDER, done_in_order_events),
    DOCUMENT(regions_step_together, REGIONS_STEP_TOGETHER, regions_step_together_events),
    DOCUMENT(region_preempts_leaving, REGION_PREEMPTS_LEAVING, region_preempts_leaving_events),
    DOCUMENT(parallel_completes, PARALLEL_COMPLETES, parallel_completes_events),
    DOCUMENT(history_restores, HISTORY_RESTORES, history_restores_events),
    DOCUMENT(history_in_region, HISTORY_IN_REGION, history_in_region_events),
    DOCUMENT(done_top_data, DONE_TOP_DATA, done_top_data_events),
    DOCUMENT(done_nested_data, DONE_NESTED_DATA, done_nested_data_events),
    DOCUMENT(fragment_slot, FRAGMENT_SLOT, fragment_slot_events),
    TIMED_DOCUMENT(keep_alive, KEEP_ALIVE, keep_alive_events),
    TIMED_DOCUMENT(settle_timer, SETTLE_TIMER, settle_timer_events),
    PAYLOAD_DOCUMENT(payload_scout, PAYLOAD_SCOUT, payload_scout_events, scout_deliveries),
    PAYLOAD_DOCUMENT(payload_scout_answered, PAYLOAD_SCOUT_ANSWERED, payload_scout_answered_events, scout_deliveries),
    LEASE_DOCUMENT(lease_keeper, LEASE_KEEPER, lease_keeper_events),
    LEASE_DOCUMENT(lease_ranged, LEASE_RANGED, lease_ranged_events),
    DOCUMENT(invoke_done, INVOKE_DONE, invoke_done_events),
    DOCUMENT(invoke_order, INVOKE_ORDER, invoke_order_events),
    DOCUMENT(invoke_cancel, INVOKE_CANCEL, invoke_cancel_events),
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
    if (d->tables.truncated_macrosteps != NULL) {
        if (d->tables.truncated_macrosteps() != d->compiled.truncated_macrosteps()) {
            return differ(d, "the count of macrosteps stopped at the budget");
        }
        table_value = -1;
        compiled_value = -1;
        if (d->tables.last_truncated_macrostep(&table_value) != d->compiled.last_truncated_macrostep(&compiled_value) ||
            (d->tables.truncated_macrosteps() != 0u && table_value != compiled_value)) {
            return differ(d, "the state the last macrostep stopped at the budget stood in");
        }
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

// How far the host of a machine that keeps time moves its clock, one input
// each: short of every deadline, onto one and past several at once. The walk
// extends a path only from a configuration it has not reached, so each
// deadline must be reachable by one input from where it is armed: from
// settle_timer's start, 130 ms passes its 50 ms settle and its 80 ms give-up
// together, and from a lease's, its 100 ms check.
static const uint64_t advances_ms[] = {10u, 25u, 40u, 130u};
#define ADVANCE_COUNT (sizeof advances_ms / sizeof advances_ms[0])

// The inputs a run is driven by: each event without data, then each delivery
// with data, then each word the host's row can hold, then, for a machine that
// keeps time, moving its clock on by each of `advances_ms` and a tick at the
// instant it stands at.
static size_t input_count(const document_t *d) {
    return d->event_count + d->delivery_count + d->hold_count + (d->tables.advance != NULL ? ADVANCE_COUNT + 1u : 0u);
}

static int send_both(const document_t *d, size_t which) {
    const size_t sent = d->event_count + d->delivery_count;
    if (which >= sent + d->hold_count) {
        const size_t step = which - sent - d->hold_count;
        forget_the_call();
        if (step == ADVANCE_COUNT) {
            trail_add("<tick>");
            d->tables.tick();
            d->compiled.tick();
        } else {
            char label[32];
            (void)snprintf(label, sizeof label, "<advance %" PRIu64 " ms>", advances_ms[step]);
            trail_add(label);
            d->tables.advance(advances_ms[step]);
            d->compiled.advance(advances_ms[step]);
        }
        return hold(d);
    }
    if (which >= sent) {
        // The host's row moves and neither machine is called, so there is
        // nothing to compare until the next turn reads it.
        trail_add("<hold>");
        d->tables.hold(d->holds[which - sent]);
        d->compiled.hold(d->holds[which - sent]);
        return 0;
    }
    const bool with_data = which >= d->event_count;
    const char *const name = with_data ? d->deliveries[which - d->event_count].event : d->events[which];
    int event = 0;
    if (!d->resolve(name, &event)) {
        (void)fprintf(stderr, "%s: FAIL - the machine has no event %s\n", d->name, name);
        return 1;
    }
    forget_the_call();
    if (with_data) {
        const char *const data = d->deliveries[which - d->event_count].data;
        trail_add(name);
        trail_add(data);
        d->tables.deliver_data(event, data);
        d->compiled.deliver_data(event, data);
    } else {
        trail_add(name);
        d->tables.deliver(event);
        d->compiled.deliver(event);
    }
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
        for (size_t e = 0; e < input_count(d); ++e) {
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
            const size_t inputs = input_count(d);
            const size_t pick = (size_t)((x >> 8) % (uint32_t)(inputs + 2u));
            int rc = 0;
            if (pick == inputs) {
                rc = stop_both(d);
            } else if (pick == inputs + 1u) {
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
