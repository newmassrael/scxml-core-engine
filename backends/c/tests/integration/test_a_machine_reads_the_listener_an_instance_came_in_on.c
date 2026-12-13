// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine whose link names the listeners its host accepts instances on
// (docs/adr/0111, D1, as amended 2026-12-08), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_dials.rs`).
//
// `link_events_server` imports the stream `link_events_served`, which names
// two listeners, `current` and `legacy`: both endpoints carry the same link,
// and the machine accepts another version of the protocol on each. The host
// here accepts an instance on each, naming the listener by the enum the
// machine's header declares, and the machine reads it from the event of the
// open: it counts the opens of each listener apart and keeps the version it
// accepts of the instance just opened. A value the link names no listener by
// opens nothing. An instance the machine dialed came in on none: the
// completion of its dial carries the record of an open alone.
//
// Fixture: tests/forge/conformance/link_events/link_events_server.scxml, beside
// the link it imports and the codec that carries, generated at build time by
// `sce_generate_static_integration_c_test(link_events_server ...)` in
// `backends/c/tests/CMakeLists.txt`. The machine delays no send and arms no
// deadline, so it holds no clock: it is started by its plain `_init`, which is
// the one start its header declares.

// `snprintf` is C99; the build asks for strict C11.
#define _POSIX_C_SOURCE 200809L

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_server_sm.h"

typedef link_events_server_t sm_t;

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of the stream the host opens. */
static const sce_link_opened_t STREAM = {64u, 60u, true, true};

/* The facts whose record is the longest an open writes. */
static const sce_link_opened_t WIDEST = {UINT32_MAX, UINT32_MAX, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The last dial the dialer of the link was handed. */
static struct {
    bool handed;
    uint64_t token;
    char locator[64];
} dial;

static void served_dialer(void *user_data, const sce_link_dialer_event_t *event) {
    (void)user_data;
    if (event->kind != SCE_LINK_DIALER_DIAL) {
        return;
    }
    dial.handed = true;
    dial.token = event->token;
    (void)snprintf(dial.locator, sizeof(dial.locator), "%s", event->locator != NULL ? event->locator : "");
}

static sm_t machine;

/* The machine, started, with a dialer of its link. */
static sm_t *started(void) {
    memset(reports, 0, sizeof(reports));
    memset(&dial, 0, sizeof(dial));
    REQUIRE_STARTED(link_events_server_init(&machine), LINK_EVENTS_SERVER_START_OK);
    link_events_server_register_link_dialer_served(&machine, served_dialer, NULL);
    link_events_server_run(&machine);
    return &machine;
}

/* Raise `event`, which carries no data, and run what it does. */
static void raise_event(sm_t *sm, link_events_server_event_t event) {
    link_events_server_event_with_meta_t evt;
    memset(&evt, 0, sizeof(evt));
    evt.event = event;
    link_events_server_raise_external(sm, &evt);
    link_events_server_run(sm);
}

/* What the machine counted, each against what it should be. */
static void expect_counted(const sm_t *sm, uint8_t accepted, uint32_t current, uint32_t legacy, uint32_t dialed,
                           uint32_t closes) {
    CHECK(link_events_server_get_accepted(sm) == accepted, "accepted");
    CHECK(link_events_server_get_current_opens(sm) == current, "current_opens");
    CHECK(link_events_server_get_legacy_opens(sm) == legacy, "legacy_opens");
    CHECK(link_events_server_get_dialed(sm) == dialed, "dialed");
    CHECK(link_events_server_get_closes(sm) == closes, "closes");
}

static bool at(sce_slot_index_t handle, uint32_t slot, uint64_t generation) {
    return handle.slot == slot && handle.generation == generation;
}

/* The host accepts an instance on one of the listeners the link names, and the
   machine reads which from the event of the open: it counts the opens of each
   listener apart and keeps the version it accepts on the one the instance came
   in on. A full table takes no more, and a close is told as any link's is. */
static void an_instance_the_host_accepts_tells_the_machine_the_listener_it_came_in_on(void) {
    sm_t *sm = started();
    sce_slot_index_t legacy = sce_slot_index_none();
    sce_slot_index_t current = sce_slot_index_none();
    sce_slot_index_t third = sce_slot_index_none();
    CHECK(link_events_server_open_link_served(sm, &STREAM, LISTENER_OF_LINK_EVENTS_SERVED_LEGACY, &legacy) ==
              SCE_LINK_OPENED,
          "an empty table takes one");
    link_events_server_run(sm);
    expect_counted(sm, 2u, 0u, 1u, 0u, 0u);
    CHECK(link_events_server_open_link_served(sm, &STREAM, LISTENER_OF_LINK_EVENTS_SERVED_CURRENT, &current) ==
              SCE_LINK_OPENED,
          "a table of two takes two");
    link_events_server_run(sm);
    expect_counted(sm, 3u, 1u, 1u, 0u, 0u);
    CHECK(at(legacy, 0u, 0u) && at(current, 1u, 0u), "each in its entry");
    CHECK(reports[SCE_CONTRACT_LINK_UNCLAIMED] == 0u, "a transition took the handle of each open");
    CHECK(link_events_server_open_link_served(sm, &STREAM, LISTENER_OF_LINK_EVENTS_SERVED_CURRENT, &third) ==
              SCE_LINK_FULL,
          "a full table takes no third");

    CHECK(link_events_server_close_link_served(sm, legacy, SCE_LINK_HOST_PEER), "the host closes the first");
    link_events_server_run(sm);
    CHECK(link_events_server_get_closes(sm) == 1u, "the close is told");
    CHECK(link_events_server_open_link_served(sm, &STREAM, LISTENER_OF_LINK_EVENTS_SERVED_CURRENT, &third) ==
              SCE_LINK_OPENED,
          "the closed entry is free");
    link_events_server_run(sm);
    CHECK(at(third, 0u, 1u), "at the next generation");
    expect_counted(sm, 3u, 2u, 1u, 0u, 1u);
    link_events_server_destroy(sm);
}

/* A value the link names no listener by opens nothing: no entry is taken and
   no event is posted. */
static void a_listener_the_link_does_not_name_opens_nothing(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_server_open_link_served(sm, &STREAM, (listener_of_link_events_served_enum_t)2, &handle) ==
              SCE_LINK_STALE,
          "the link names two listeners, and a third opens nothing");
    CHECK(sce_slot_index_equal(handle, sce_slot_index_none()), "no handle is minted");
    link_events_server_run(sm);
    expect_counted(sm, 0u, 0u, 0u, 0u, 0u);
    CHECK(link_events_server_open_link_served(sm, &STREAM, LISTENER_OF_LINK_EVENTS_SERVED_CURRENT, &handle) ==
                  SCE_LINK_OPENED &&
              at(handle, 0u, 0u),
          "the first entry is still free");
    link_events_server_destroy(sm);
}

/* The longest record an open writes, the widest facts on the listener of the
   longest name, is held by the slot of the event's data: the machine takes
   the event. */
static void the_longest_record_of_an_open_reaches_the_machine(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_server_open_link_served(sm, &WIDEST, LISTENER_OF_LINK_EVENTS_SERVED_CURRENT, &handle) ==
              SCE_LINK_OPENED,
          "the open is taken");
    link_events_server_run(sm);
    expect_counted(sm, 3u, 1u, 0u, 0u, 0u);
    CHECK(reports[SCE_CONTRACT_LINK_UNCLAIMED] == 0u, "its handle is taken");
    link_events_server_destroy(sm);
}

/* An instance the machine dialed came in on no listener: the completion of its
   dial carries the record of an open alone, so the machine takes its handle
   and counts no open of either listener. */
static void an_instance_the_machine_dialed_came_in_on_no_listener(void) {
    sm_t *sm = started();
    sce_slot_index_t handle = sce_slot_index_none();
    raise_event(sm, LINK_EVENTS_SERVER_EVENT_REACH);
    CHECK(dial.handed && strcmp(dial.locator, "tcp/127.0.0.1:7450") == 0, "the locator is handed on");
    CHECK(link_events_server_complete_link_dial_served(sm, dial.token, &STREAM, &handle) == SCE_LINK_OPENED,
          "a running dial takes its instance");
    CHECK(at(handle, 0u, 0u), "the first free entry");
    link_events_server_run(sm);
    expect_counted(sm, 0u, 0u, 0u, 1u, 0u);
    CHECK(reports[SCE_CONTRACT_LINK_UNCLAIMED] == 0u, "its handle is taken");
    link_events_server_destroy(sm);
}

/* The record of an open that names its listener is written as the Rust
   runtime writes it (`link_table::accepted_json`), and a buffer the record
   does not fit is said so. */
static void the_record_of_an_open_carries_the_listener_after_its_fields(void) {
    static const sce_link_opened_t facts = {64u, 32u, false, true};
    char data[SCE_LINK_RECORD_CAP + SCE_LINK_LISTENER_ROOM + sizeof("legacy")];
    char narrow[16];
    CHECK(sce_link_accepted_json(sce_slot_index(0u, 2u), &facts, "legacy", data, sizeof(data)), "the record fits");
    CHECK(strcmp(data, "{\"link\":{\"slot\":0,\"generation\":\"2\"},\"slot_length\":64,\"frame_limit\":32,"
                       "\"streamed\":false,\"reliable\":true,\"listener\":\"legacy\"}") == 0,
          "the listener follows the fields of the record of an open");
    CHECK(!sce_link_accepted_json(sce_slot_index(0u, 2u), &facts, "legacy", narrow, sizeof(narrow)),
          "a buffer the record does not fit is said so");
}

int main(void) {
    an_instance_the_host_accepts_tells_the_machine_the_listener_it_came_in_on();
    a_listener_the_link_does_not_name_opens_nothing();
    the_longest_record_of_an_open_reaches_the_machine();
    an_instance_the_machine_dialed_came_in_on_no_listener();
    the_record_of_an_open_carries_the_listener_after_its_fields();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine reads the listener an instance came in on: every check passed\n");
    return 0;
}
