// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine keeps the handles its host holds of what it keeps for it, in a
// door of its own (docs/adr/0111, D3, as amended 2026-12-05), as the Rust
// machine does (`backends/rust/forge-conformance/tests/forge_link_events.rs`).
//
// The host takes a handle of a peer from the machine's door, and of each
// subscriber in its peer's handle, tells the machine of the subscriber, and runs
// each output for it only while its delivery has not ended. Each end the host
// says is posted into the machine's inbox as the kind's event, and the machine
// counts it: a subscriber's delivery end and release, and a peer's release,
// which ends every subscriber taken in it and counts them. The machine's own
// end (`<sce:handle-end>`) and the end of its run end a handle with nothing
// posted, and the host's value answers ended from then on. C11 has no
// destructor, so no handle here is ended by its drop: each end is the host's
// call.
//
// Fixture: tests/forge/conformance/link_events/link_events_subscribers.scxml,
// beside the schema it imports (link_events_subscribed.scxml), generated at
// build time by `sce_generate_static_integration_c_test(link_events_subscribers
// ...)` in `backends/c/tests/CMakeLists.txt`, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_subscribers_sm.h"

typedef link_events_subscribers_t sm_t;

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The frames the host sent for the machine's outputs. */
static unsigned frames_sent = 0;

/* The machine, started: static storage, since it holds its inbox and its
   door. */
static sm_t machine;

static sm_t *started(void) {
    memset(reports, 0, sizeof(reports));
    frames_sent = 0u;
    REQUIRE_STARTED(link_events_subscribers_init(&machine), LINK_EVENTS_SUBSCRIBERS_START_OK);
    link_events_subscribers_run(&machine);
    return &machine;
}

/* Raise `event` with `data`, and run what it does and what the door posted. */
static void raise_event(sm_t *sm, link_events_subscribers_event_t event, const char *data) {
    link_events_subscribers_event_with_meta_t evt;
    memset(&evt, 0, sizeof(evt));
    evt.event = event;
    evt.data = data;
    link_events_subscribers_raise_external(sm, &evt);
    link_events_subscribers_run(sm);
}

/* Tell the machine of the subscriber whose handle is `sub`. */
static void subscribe(sm_t *sm, sce_slot_index_t sub) {
    char data[96];
    (void)snprintf(data, sizeof(data), "{\"sub\":{\"slot\":%u,\"generation\":%llu}}", (unsigned)sub.slot,
                   (unsigned long long)sub.generation);
    raise_event(sm, LINK_EVENTS_SUBSCRIBERS_EVENT_SUBSCRIBE, data);
}

/* Run one output of the machine for the subscriber `handle`: a frame sent while
   the run the handle started is in progress. An output whose delivery has ended
   starts no run and sends nothing. */
static sce_host_handle_run_t deliver(sce_host_handle_table_t *table, sce_slot_index_t handle) {
    const sce_host_handle_run_t run = sce_host_handle_start_run(table, handle);
    if (run == SCE_HOST_HANDLE_RUN_STARTED) {
        ++frames_sent;
        sce_host_handle_finish_run(table, handle);
    }
    return run;
}

/* What the machine counted, each against what it should be. */
static void expect_counted(sm_t *sm, uint32_t explicit_ends, uint32_t delivery_ends, uint32_t peer_ends,
                           uint32_t scoped_ends) {
    CHECK(link_events_subscribers_get_explicit_ends(sm) == explicit_ends, "explicit_ends");
    CHECK(link_events_subscribers_get_dropped_ends(sm) == 0u, "dropped_ends: no end here is a drop");
    CHECK(link_events_subscribers_get_delivery_ends(sm) == delivery_ends, "delivery_ends");
    CHECK(link_events_subscribers_get_peer_ends(sm) == peer_ends, "peer_ends");
    CHECK(link_events_subscribers_get_scoped_ends(sm) == scoped_ends, "scoped_ends");
}

/* The host runs a subscriber's output, ends its delivery, whereupon an output
   for it is not run and is reported, and releases it; the machine is told each
   end once and lets go of the handle when it takes the release. */
static void a_subscriber_ended_by_its_host_is_told_once(void) {
    sm_t *sm = started();
    sce_host_handle_table_t *peers = link_events_subscribers_host_handles_peer(sm);
    sce_host_handle_table_t *subscribers = link_events_subscribers_host_handles_subscriber(sm);
    sce_slot_index_t peer;
    sce_slot_index_t sub;
    CHECK(sce_host_handle_take(peers, &peer) == SCE_HOST_HANDLE_TAKEN, "a peer's handle");
    CHECK(sce_host_handle_take_in(subscribers, peers, peer, &sub) == SCE_HOST_HANDLE_TAKEN,
          "a subscriber's handle in the peer's");
    subscribe(sm, sub);

    CHECK(deliver(subscribers, sub) == SCE_HOST_HANDLE_RUN_STARTED, "an output runs while the delivery is open");
    CHECK(frames_sent == 1u, "the output sent its frame");

    CHECK(sce_host_handle_end_delivery(subscribers, sub) == SCE_HOST_HANDLE_POSTED, "the delivery end is posted");
    link_events_subscribers_run(sm);
    CHECK(deliver(subscribers, sub) == SCE_HOST_HANDLE_RUN_DELIVERY_ENDED, "no run starts after the delivery ended");
    CHECK(frames_sent == 1u, "the refused output sent nothing");
    CHECK(reports[SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END] == 1u, "the refused output is reported");

    CHECK(sce_host_handle_release(subscribers, sub) == SCE_HOST_HANDLE_POSTED, "the release is posted");
    link_events_subscribers_run(sm);
    CHECK(!sce_host_handle_holds(subscribers, sub), "the machine let go of the handle when it took the release");
    CHECK(sce_host_handle_release(peers, peer) == SCE_HOST_HANDLE_POSTED, "the peer's release is posted");
    link_events_subscribers_run(sm);
    expect_counted(sm, 1u, 1u, 1u, 0u);
    link_events_subscribers_destroy(sm);
}

/* A subscriber the machine ends from its side: the host's value answers ended,
   so an output for it is not run, and its release posts nothing. */
static void a_subscriber_the_machine_ended_answers_ended(void) {
    sm_t *sm = started();
    sce_host_handle_table_t *peers = link_events_subscribers_host_handles_peer(sm);
    sce_host_handle_table_t *subscribers = link_events_subscribers_host_handles_subscriber(sm);
    sce_slot_index_t peer;
    sce_slot_index_t sub;
    CHECK(sce_host_handle_take(peers, &peer) == SCE_HOST_HANDLE_TAKEN, "a peer's handle");
    CHECK(sce_host_handle_take_in(subscribers, peers, peer, &sub) == SCE_HOST_HANDLE_TAKEN, "a subscriber's handle");
    subscribe(sm, sub);

    raise_event(sm, LINK_EVENTS_SUBSCRIBERS_EVENT_UNSUBSCRIBE, NULL);
    CHECK(!sce_host_handle_holds(subscribers, sub), "the machine ended the handle");
    CHECK(deliver(subscribers, sub) == SCE_HOST_HANDLE_RUN_DELIVERY_ENDED, "no output runs for a handle that ended");
    CHECK(frames_sent == 0u, "nothing was sent");
    CHECK(sce_host_handle_release(subscribers, sub) == SCE_HOST_HANDLE_ENDED, "the release finds the end made");
    CHECK(sce_host_handle_release(peers, peer) == SCE_HOST_HANDLE_POSTED, "the peer's release is posted");
    link_events_subscribers_run(sm);
    expect_counted(sm, 0u, 0u, 1u, 0u);
    link_events_subscribers_destroy(sm);
}

/* A peer's release ends every subscriber taken in it at once, told by the
   peer's own end, which counts them; each subscriber's handle answers ended. */
static void a_peer_s_release_ends_its_subscribers_with_it(void) {
    sm_t *sm = started();
    sce_host_handle_table_t *peers = link_events_subscribers_host_handles_peer(sm);
    sce_host_handle_table_t *subscribers = link_events_subscribers_host_handles_subscriber(sm);
    sce_slot_index_t peer;
    sce_slot_index_t first;
    sce_slot_index_t second;
    CHECK(sce_host_handle_take(peers, &peer) == SCE_HOST_HANDLE_TAKEN, "a peer's handle");
    CHECK(sce_host_handle_take_in(subscribers, peers, peer, &first) == SCE_HOST_HANDLE_TAKEN, "a subscriber");
    CHECK(sce_host_handle_take_in(subscribers, peers, peer, &second) == SCE_HOST_HANDLE_TAKEN, "another subscriber");
    subscribe(sm, first);
    subscribe(sm, second);

    CHECK(sce_host_handle_release(peers, peer) == SCE_HOST_HANDLE_POSTED, "the peer's release is posted");
    link_events_subscribers_run(sm);
    CHECK(sce_host_handle_release(subscribers, first) == SCE_HOST_HANDLE_ENDED, "the first ended with its peer");
    CHECK(sce_host_handle_release(subscribers, second) == SCE_HOST_HANDLE_ENDED, "the second ended with its peer");
    expect_counted(sm, 0u, 0u, 1u, 2u);
    link_events_subscribers_destroy(sm);
}

/* The run's end ends every handle the machine holds: each handle the host holds
   answers ended, and its release posts nothing. */
static void the_end_of_the_run_ends_every_handle_it_holds(void) {
    sm_t *sm = started();
    sce_host_handle_table_t *peers = link_events_subscribers_host_handles_peer(sm);
    sce_host_handle_table_t *subscribers = link_events_subscribers_host_handles_subscriber(sm);
    sce_slot_index_t peer;
    sce_slot_index_t sub;
    CHECK(sce_host_handle_take(peers, &peer) == SCE_HOST_HANDLE_TAKEN, "a peer's handle");
    CHECK(sce_host_handle_take_in(subscribers, peers, peer, &sub) == SCE_HOST_HANDLE_TAKEN, "a subscriber");
    subscribe(sm, sub);

    raise_event(sm, LINK_EVENTS_SUBSCRIBERS_EVENT_STOP, NULL);
    CHECK(!sce_host_handle_holds(subscribers, sub), "the run's end ended the subscriber");
    CHECK(sce_host_handle_release(subscribers, sub) == SCE_HOST_HANDLE_ENDED, "the subscriber answers ended");
    CHECK(sce_host_handle_release(peers, peer) == SCE_HOST_HANDLE_ENDED, "the peer answers ended");
    link_events_subscribers_destroy(sm);
}

int main(void) {
    a_subscriber_ended_by_its_host_is_told_once();
    a_subscriber_the_machine_ended_answers_ended();
    a_peer_s_release_ends_its_subscribers_with_it();
    the_end_of_the_run_ends_every_handle_it_holds();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a host handle ends by saying so: every check passed\n");
    return 0;
}
