// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine that dials the links it imports (docs/adr/0111, D1, as amended
// 2026-12-06), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_dials.rs`).
//
// `link_events_dialer` imports the stream `link_events_dialed` and the datagram
// link `link_events_datagram` and asks for instances of both with
// `<invoke type="sce:link-dial">`. The host here registers a dialer of each link
// that records what it is handed, and answers each dial as a case asks: it
// completes the dial with the facts of an instance, which enters the machine's
// table under a handle the completion's `done.invoke` carries; fails it with
// the record `dial_failed`; lets its deadline pass; or the machine cancels it
// by leaving its state. A completion the dial no longer waits for, and one the
// table has no room for, mint nothing. The host may also open an instance on
// its own and close one, and an instance whose handle no transition takes is
// closed by the machine as unclaimed. A save holds the table's generations and
// the dials running; a restore starts each dial again and closes every
// instance the save held open.
//
// The C11 machine writes no step of the table into a run trace: the run the
// model of the link judges is the Rust machine's.
//
// Fixture: tests/forge/conformance/link_events/link_events_dialer.scxml, beside
// the links it imports and the codec they carry, generated at build time by
// `sce_generate_static_integration_c_test(link_events_dialer ...)` in
// `backends/c/tests/CMakeLists.txt`. Driven entirely on the machine's manual
// clock.

// `strstr` and `snprintf` are C99; the build asks for strict C11.
#define _POSIX_C_SOURCE 200809L

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_dialer_saved.h"
#include "link_events_dialer_sm.h"

typedef link_events_dialer_t sm_t;

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The wall-clock moment a machine is saved and restored at. */
#define WALL_MS INT64_C(1700000000000)

/* The facts of an instance of the stream the host opens. */
static const sce_link_opened_t STREAM = {64u, 60u, true, true};

/* The facts of an instance of the datagram link the host opens. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

enum { LOG_CAP = 32 };

/* One thing a dialer was handed, with the link whose dialer it was. */
typedef struct {
    const char *link;
    sce_link_dialer_kind_t kind;
    char invoke_id[32];
    uint64_t token;
    char locator[64];
    bool restarted;
    sce_slot_index_t handle;
    sce_link_close_reason_t reason;
} told_t;

static told_t told[LOG_CAP];
static int told_count = 0;

static void tell(const char *link, const sce_link_dialer_event_t *event) {
    told_t *entry;
    if (told_count >= LOG_CAP) {
        return;
    }
    entry = &told[told_count++];
    memset(entry, 0, sizeof(*entry));
    entry->link = link;
    entry->kind = event->kind;
    entry->token = event->token;
    entry->restarted = event->restarted;
    entry->handle = event->handle;
    entry->reason = event->reason;
    (void)snprintf(entry->invoke_id, sizeof(entry->invoke_id), "%s", event->invoke_id != NULL ? event->invoke_id : "");
    (void)snprintf(entry->locator, sizeof(entry->locator), "%s", event->locator != NULL ? event->locator : "");
}

static void dialed_dialer(void *user_data, const sce_link_dialer_event_t *event) {
    (void)user_data;
    tell("dialed", event);
}

static void datagram_dialer(void *user_data, const sce_link_dialer_event_t *event) {
    (void)user_data;
    tell("datagram", event);
}

/* The last dial `id` the dialer of `link` was handed, or NULL. */
static const told_t *dialed(const char *link, const char *id) {
    for (int i = told_count - 1; i >= 0; --i) {
        if (told[i].kind == SCE_LINK_DIALER_DIAL && strcmp(told[i].link, link) == 0 &&
            strcmp(told[i].invoke_id, id) == 0) {
            return &told[i];
        }
    }
    return NULL;
}

/* The token of the last dial `id` the dialer of `link` was handed; a check
   fails, and the answer is a token no dial has, when there was none. */
static uint64_t token_of(const char *link, const char *id) {
    const told_t *dial = dialed(link, id);
    CHECK(dial != NULL, "the dialer was handed the dial");
    return dial != NULL ? dial->token : UINT64_MAX;
}

/* Whether the dialer of `link` was handed a cancel of `token`. */
static bool cancelled(const char *link, uint64_t token) {
    for (int i = 0; i < told_count; ++i) {
        if (told[i].kind == SCE_LINK_DIALER_CANCEL && strcmp(told[i].link, link) == 0 && told[i].token == token) {
            return true;
        }
    }
    return false;
}

/* Whether the dialer of `link` was handed a close of `handle` for `reason`. */
static bool closed(const char *link, sce_slot_index_t handle, sce_link_close_reason_t reason) {
    for (int i = 0; i < told_count; ++i) {
        if (told[i].kind == SCE_LINK_DIALER_CLOSE && strcmp(told[i].link, link) == 0 &&
            sce_slot_index_equal(told[i].handle, handle) && told[i].reason == reason) {
            return true;
        }
    }
    return false;
}

/* The machines, in static storage: one started, and one a restore stands. */
static sm_t machine;
static sm_t restored;

/* Register a dialer of each link the machine imports. */
static void register_dialers(sm_t *sm) {
    link_events_dialer_register_link_dialer_dialed(sm, dialed_dialer, NULL);
    link_events_dialer_register_link_dialer_datagram(sm, datagram_dialer, NULL);
}

/* The machine on a manual clock, with a dialer of each link. */
static sm_t *started(void) {
    memset(reports, 0, sizeof(reports));
    told_count = 0;
    REQUIRE_STARTED(link_events_dialer_init_with_clock(&machine, sce_clock_manual(0u)), LINK_EVENTS_DIALER_START_OK);
    register_dialers(&machine);
    link_events_dialer_run(&machine);
    return &machine;
}

/* Raise `event`, which carries no data, and run what it does. */
static void raise_event(sm_t *sm, link_events_dialer_event_t event) {
    link_events_dialer_event_with_meta_t evt;
    memset(&evt, 0, sizeof(evt));
    evt.event = event;
    link_events_dialer_raise_external(sm, &evt);
    link_events_dialer_run(sm);
}

/* What the machine counted, each against what it should be. */
static void expect_counted(const sm_t *sm, uint32_t opened, uint32_t failed, uint32_t retriable, uint32_t closes,
                           uint32_t unclaimed, uint32_t restores) {
    CHECK(link_events_dialer_get_opened(sm) == opened, "opened");
    CHECK(link_events_dialer_get_failures(sm) == failed, "failures");
    CHECK(link_events_dialer_get_retriable(sm) == retriable, "retriable");
    CHECK(link_events_dialer_get_closes(sm) == closes, "closes");
    CHECK(link_events_dialer_get_unclaimed(sm) == unclaimed, "unclaimed");
    CHECK(link_events_dialer_get_restored(sm) == restores, "restored");
}

static bool at(sce_slot_index_t handle, uint32_t slot, uint64_t generation) {
    return handle.slot == slot && handle.generation == generation;
}

/* A dial the host completes: the dialer is handed the locator the document
   gives, the instance enters the table at the first free entry, and the
   machine keeps the handle its `done.invoke` carries. A second completion of
   the same dial mints nothing: the dial ended. */
static void a_dial_the_host_completes_hands_the_machine_the_handle_of_its_instance(void) {
    sm_t *sm = started();
    const told_t *request;
    sce_slot_index_t handle = sce_slot_index_none();
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    request = dialed("dialed", "dial");
    CHECK(request != NULL && strcmp(request->locator, "tcp/127.0.0.1:7447") == 0, "the locator is handed on");
    CHECK(request != NULL && !request->restarted, "a first start is not restarted");
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "dial"), &STREAM, &handle) ==
              SCE_LINK_OPENED,
          "a running dial takes its instance");
    CHECK(at(handle, 0u, 0u), "the first free entry");
    CHECK(link_events_dialer_link_holds_dialed(sm, handle), "the table holds the instance");
    link_events_dialer_run(sm);
    expect_counted(sm, 1u, 0u, 0u, 0u, 0u, 0u);
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "dial"), &STREAM, &handle) ==
              SCE_LINK_STALE,
          "a dial that ended takes no second instance");
    link_events_dialer_run(sm);
    expect_counted(sm, 1u, 0u, 0u, 0u, 0u, 0u);
    link_events_dialer_destroy(sm);
}

/* A dial the host fails: `error.invoke` carries the record dial_failed, and
   whether its locator may be tried again is the host's word for a peer that
   refused and never for a locator that cannot be read. */
static void a_dial_the_host_fails_says_whether_its_locator_may_be_tried_again(void) {
    sm_t *sm = started();
    uint64_t token;
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    token = token_of("dialed", "dial");
    CHECK(link_events_dialer_fail_link_dial(sm, token, sce_link_dial_failed(SCE_LINK_DIAL_REFUSED, true)),
          "a running dial fails");
    CHECK(!link_events_dialer_fail_link_dial(sm, token, sce_link_dial_failed(SCE_LINK_DIAL_REFUSED, true)),
          "a dial that failed fails no more");
    link_events_dialer_run(sm);
    expect_counted(sm, 0u, 1u, 1u, 0u, 0u, 0u);

    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    token = token_of("dialed", "dial");
    CHECK(link_events_dialer_fail_link_dial(sm, token, sce_link_dial_failed(SCE_LINK_DIAL_INVALID_LOCATOR, true)),
          "a second dial fails");
    link_events_dialer_run(sm);
    expect_counted(sm, 0u, 2u, 1u, 0u, 0u, 0u);
    link_events_dialer_destroy(sm);
}

/* A dial whose deadline passes fails with the cause `deadline`, which may be
   tried again, its dialer is told to stop, and its completion after the
   deadline mints nothing. */
static void a_dial_whose_deadline_passes_fails_and_its_late_completion_is_stale(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    uint64_t token;
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    token = token_of("dialed", "dial");
    link_events_dialer_advance_time_ms(sm, 49u);
    link_events_dialer_run(sm);
    expect_counted(sm, 0u, 0u, 0u, 0u, 0u, 0u);
    link_events_dialer_advance_time_ms(sm, 1u);
    link_events_dialer_run(sm);
    expect_counted(sm, 0u, 1u, 1u, 0u, 0u, 0u);
    CHECK(cancelled("dialed", token), "the dialer is told to stop");
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token, &STREAM, &handle) == SCE_LINK_STALE,
          "a dial whose deadline passed takes no instance");
    link_events_dialer_destroy(sm);
}

/* A dial the machine leaves is cancelled: its dialer is told to stop, and a
   completion after the cancel mints nothing. */
static void a_dial_the_machine_leaves_is_cancelled_and_its_completion_stale(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    uint64_t token;
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    token = token_of("dialed", "dial");
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_CANCEL);
    CHECK(cancelled("dialed", token), "leaving the state cancels the dial");
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token, &STREAM, &handle) == SCE_LINK_STALE,
          "a cancelled dial takes no instance");
    link_events_dialer_run(sm);
    expect_counted(sm, 0u, 0u, 0u, 0u, 0u, 0u);
    link_events_dialer_destroy(sm);
}

/* The document walks two locators of two links: each dial is handed to the
   dialer of its own link, a completion through another link's door mints
   nothing, and each link's table mints its own handles. */
static void a_document_walks_two_locators_of_two_links(void) {
    sm_t *sm = started();
    const told_t *first;
    sce_slot_index_t handle = sce_slot_index_none();
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_WALK);
    first = dialed("datagram", "first");
    CHECK(first != NULL && strcmp(first->locator, "udp/127.0.0.1:7447") == 0, "the datagram's locator");
    CHECK(link_events_dialer_fail_link_dial(sm, token_of("datagram", "first"),
                                            sce_link_dial_failed(SCE_LINK_DIAL_UNREACHABLE, true)),
          "the datagram's dial fails");
    link_events_dialer_run(sm);
    CHECK(dialed("dialed", "second") != NULL && strcmp(dialed("dialed", "second")->locator, "tcp/127.0.0.1:7448") == 0,
          "the stream's locator");
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "second"), &STREAM, &handle) ==
              SCE_LINK_OPENED,
          "the stream's dial takes a stream");
    CHECK(at(handle, 0u, 0u), "the stream's first entry");
    link_events_dialer_run(sm);
    expect_counted(sm, 1u, 1u, 0u, 0u, 0u, 0u);

    raise_event(sm, LINK_EVENTS_DIALER_EVENT_WALK);
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("datagram", "first"), &STREAM, &handle) ==
              SCE_LINK_STALE,
          "a dial of the datagram link takes no stream");
    CHECK(link_events_dialer_complete_link_dial_datagram(sm, token_of("datagram", "first"), &DATAGRAM, &handle) ==
              SCE_LINK_OPENED,
          "the datagram's dial is still running");
    CHECK(at(handle, 0u, 0u), "each link's table mints its own handles");
    link_events_dialer_run(sm);
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "second"), &STREAM, &handle) ==
              SCE_LINK_OPENED,
          "the stream's dial takes a stream");
    CHECK(at(handle, 1u, 0u), "the first stream holds its entry");
    link_events_dialer_run(sm);
    expect_counted(sm, 3u, 1u, 0u, 0u, 0u, 0u);
    link_events_dialer_destroy(sm);
}

/* An instance whose handle no transition takes is closed by the machine: its
   dialer is told to close it, `link/unclaimed` is reported, the machine is told
   it closed as unclaimed, and its handle is stale. */
static void an_instance_no_transition_takes_is_closed_as_unclaimed(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_CARELESS);
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "unheeded"), &STREAM, &handle) ==
              SCE_LINK_OPENED,
          "the dial takes its instance");
    link_events_dialer_run(sm);
    CHECK(reports[SCE_CONTRACT_LINK_UNCLAIMED] == 1u, "link/unclaimed is reported");
    CHECK(closed("dialed", handle, SCE_LINK_CLOSE_UNCLAIMED), "the dialer is told to close the instance");
    expect_counted(sm, 0u, 0u, 0u, 1u, 1u, 0u);
    CHECK(!link_events_dialer_link_holds_dialed(sm, handle), "the table holds it no more");
    CHECK(!link_events_dialer_close_link_dialed(sm, handle, SCE_LINK_HOST_PEER),
          "the handle of an instance closed as unclaimed is stale");
    link_events_dialer_destroy(sm);
}

/* The host's own open of an instance posts the link's `opened` and its close
   the link's `closed`; a table with no free entry takes no more, and a dial
   then fails as `resources`, which may be tried again. A closed entry is
   minted again at the next generation. */
static void a_table_with_no_free_entry_takes_no_instance_and_a_close_frees_one(void) {
    sm_t *sm = started();
    sce_slot_index_t first = sce_slot_index_none();
    sce_slot_index_t second = sce_slot_index_none();
    sce_slot_index_t third = sce_slot_index_none();
    CHECK(link_events_dialer_open_link_dialed(sm, &STREAM, &first) == SCE_LINK_OPENED, "an empty table takes one");
    link_events_dialer_run(sm);
    CHECK(link_events_dialer_open_link_dialed(sm, &STREAM, &second) == SCE_LINK_OPENED, "a table of two takes two");
    link_events_dialer_run(sm);
    CHECK(at(first, 0u, 0u) && at(second, 1u, 0u), "each in its entry");
    CHECK(link_events_dialer_open_link_dialed(sm, &STREAM, &third) == SCE_LINK_FULL, "a full table takes no third");

    raise_event(sm, LINK_EVENTS_DIALER_EVENT_DIAL);
    CHECK(link_events_dialer_complete_link_dial_dialed(sm, token_of("dialed", "dial"), &STREAM, &third) ==
              SCE_LINK_FULL,
          "a dial whose table is full takes no instance");
    link_events_dialer_run(sm);
    expect_counted(sm, 2u, 1u, 1u, 0u, 0u, 0u);

    CHECK(link_events_dialer_close_link_dialed(sm, first, SCE_LINK_HOST_PEER), "the host closes the first");
    CHECK(!link_events_dialer_close_link_dialed(sm, first, SCE_LINK_HOST_PEER), "a closed handle is stale");
    link_events_dialer_run(sm);
    CHECK(link_events_dialer_get_closes(sm) == 1u, "the close is told");
    CHECK(link_events_dialer_open_link_dialed(sm, &STREAM, &third) == SCE_LINK_OPENED, "the closed entry is free");
    CHECK(at(third, 0u, 1u), "at the next generation");
    link_events_dialer_destroy(sm);
}

/* A dial of a link the host registered no dialer for starts nothing. */
static void a_dial_of_a_link_with_no_dialer_starts_nothing(void) {
    told_count = 0;
    REQUIRE_STARTED(link_events_dialer_init_with_clock(&machine, sce_clock_manual(0u)), LINK_EVENTS_DIALER_START_OK);
    link_events_dialer_register_link_dialer_dialed(&machine, dialed_dialer, NULL);
    link_events_dialer_run(&machine);
    raise_event(&machine, LINK_EVENTS_DIALER_EVENT_WALK);
    CHECK(told_count == 0, "no dialer was handed the dial");
    link_events_dialer_destroy(&machine);
}

/* A save holds the table's generations, which entries are open and the dials
   running; a restore closes every instance the save held open as `restored`,
   advancing its generation, and starts each dial again, restarted. */
static void a_restore_closes_what_was_open_and_starts_each_dial_again(void) {
    static char text[16384];
    sm_t *sm = started();
    sce_slot_index_t own = sce_slot_index_none();
    sce_slot_index_t handle = sce_slot_index_none();
    link_events_dialer_restore_args_t args;
    sce_saved_error_t err;
    const told_t *again;
    size_t len = 0u;
    CHECK(link_events_dialer_open_link_dialed(sm, &STREAM, &own) == SCE_LINK_OPENED, "an empty table takes one");
    link_events_dialer_run(sm);
    raise_event(sm, LINK_EVENTS_DIALER_EVENT_WALK);
    CHECK(dialed("datagram", "first") != NULL, "the walk's first dial runs");

    memset(&err, 0, sizeof(err));
    CHECK(link_events_dialer_save(sm, WALL_MS, text, sizeof(text), &len, &err), err.message);
    CHECK(strstr(text,
                 "\"links\":{\"dialed\":[{\"generation\":\"0\",\"open\":true},{\"generation\":\"0\",\"open\":false}],"
                 "\"datagram\":[{\"generation\":\"0\",\"open\":false}]}") != NULL,
          "the save holds each table");
    link_events_dialer_destroy(sm);

    told_count = 0;
    memset(&args, 0, sizeof(args));
    args.clock = sce_clock_manual(0u);
    CHECK(link_events_dialer_restore(&restored, text, len, WALL_MS, &args, &err), err.message);
    register_dialers(&restored);
    link_events_dialer_run(&restored);
    again = dialed("datagram", "first");
    CHECK(again != NULL && again->restarted, "the dial running at the save starts again, restarted");
    expect_counted(&restored, 1u, 0u, 0u, 1u, 0u, 1u);
    CHECK(!link_events_dialer_close_link_dialed(&restored, own, SCE_LINK_HOST_PEER),
          "no instance survives the process that saved it");
    CHECK(link_events_dialer_complete_link_dial_datagram(&restored, token_of("datagram", "first"), &DATAGRAM,
                                                         &handle) == SCE_LINK_OPENED,
          "the dial started again takes its instance");
    link_events_dialer_run(&restored);
    CHECK(link_events_dialer_get_opened(&restored) == 2u, "its completion is taken");
    CHECK(link_events_dialer_open_link_dialed(&restored, &STREAM, &handle) == SCE_LINK_OPENED,
          "the entry closed by the restore is free");
    CHECK(at(handle, 0u, 1u), "at the next generation");
    link_events_dialer_destroy(&restored);
}

int main(void) {
    a_dial_the_host_completes_hands_the_machine_the_handle_of_its_instance();
    a_dial_the_host_fails_says_whether_its_locator_may_be_tried_again();
    a_dial_whose_deadline_passes_fails_and_its_late_completion_is_stale();
    a_dial_the_machine_leaves_is_cancelled_and_its_completion_stale();
    a_document_walks_two_locators_of_two_links();
    an_instance_no_transition_takes_is_closed_as_unclaimed();
    a_table_with_no_free_entry_takes_no_instance_and_a_close_frees_one();
    a_dial_of_a_link_with_no_dialer_starts_nothing();
    a_restore_closes_what_was_open_and_starts_each_dial_again();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine dials the links it imports: every check passed\n");
    return 0;
}
