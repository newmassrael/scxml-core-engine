// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine that keeps each instance of its link alive (docs/adr/0111,
// amendment of 2026-12-14), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_keepalive.rs`).
//
// `link_events_keepalive` imports the stream `link_events_kept` as `kept`, whose
// host accepts instances on two listeners, and the schema of its timer,
// `keepalive.due`, whose field `link` holds a handle of that link. The open of
// an instance arms its timer, sent to the machine itself after a minute with
// the instance's handle; a timer that comes due sends the instance a keepalive
// over the link and arms itself again; a send over an instance the host has
// closed fails the table's check, raises `error.communication` and arms
// nothing. Every request an instance receives is counted by the listener it
// came in on, which the record of each event of the link holds after the
// handle: under the drive the machine reads it of its table, and a post reads
// it of the listening word of the instance's entry (sce/link_latch.h), so a
// post of an instance whose entry was opened for another since is answered
// `SCE_LINK_POST_STALE` and posts nothing. A failed send asks the host to close
// its instance at once, and a request of message id 3 asks it to close every
// instance (`<sce:link-close>`, D3, as amended 2026-12-14): the dialer the host
// registers is handed SCE_LINK_DIALER_ASK, and the host's close completes the
// ask, its `closed` carrying the machine's reason.
//
// The host here accepts the instances, registers a sender of the link that
// records the handle each send names and refuses each send while it is told
// to, and a dialer that records each ask, hands the link one frame at a time
// (`link_events_kept_deliver`), and moves the machine's clock.
//
// Fixtures: tests/forge/conformance/link_events/link_events_keepalive.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports and the codec
// that frames it, generated as one set, with an inbox of sixteen inputs. It
// runs on a manual clock, so it links `integration/no_wall_clock.c` in place of
// the runtime's clock.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_keepalive_sm.h"

typedef link_events_keepalive_t sm_t;

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of the stream the host accepts. */
static const sce_link_opened_t STREAM = {64u, 60u, true, true};

/* The minute a timer waits, in milliseconds. */
#define MINUTE_MS 60000u

/* A frame of message id 2 and a length of none, the framer's three bytes: a
   request, as every frame the link receives is. */
static const uint8_t REQUEST[] = {2u, 0u, 0u};

/* A frame of message id 3: the request that asks every instance closed. */
static const uint8_t SHUTDOWN[] = {3u, 0u, 0u};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The handles each send over the link named, in order. */
enum { SENT_CAP = 16 };

static struct {
    sce_slot_index_t handles[SENT_CAP];
    unsigned count;
} sent;

/* The sender refuses each send while this says so, as a driver under
   backpressure does. */
static bool refusing;

static link_events_kept_send_result_t send_kept(void *user_data, sce_slot_index_t instance,
                                                const link_events_kept_sent_t *value) {
    link_events_kept_send_result_t result;
    (void)user_data;
    (void)value;
    if (sent.count < SENT_CAP) {
        sent.handles[sent.count] = instance;
    }
    ++sent.count;
    result.codec_status = SCE_FORGE_CODEC_OK;
    result.link_status = refusing ? SCE_FORGE_LINK_ERR_BACKPRESSURE : SCE_FORGE_LINK_OK;
    return result;
}

/* Each ask the dialer of the link was handed, in order, and every other event
   it was handed, counted. */
enum { TOLD_CAP = 8 };

static struct {
    sce_slot_index_t handles[TOLD_CAP];
    sce_link_close_reason_t reasons[TOLD_CAP];
    unsigned asks;
    unsigned other;
} told;

static void dial_kept(void *user_data, const sce_link_dialer_event_t *event) {
    (void)user_data;
    if (event->kind != SCE_LINK_DIALER_ASK) {
        ++told.other;
        return;
    }
    if (told.asks < TOLD_CAP) {
        told.handles[told.asks] = event->handle;
        told.reasons[told.asks] = event->reason;
    }
    ++told.asks;
}

/* Whether the ask at `at` named `handle` for `reason`. */
static bool asked(unsigned at, sce_slot_index_t handle, sce_link_close_reason_t reason) {
    return at < told.asks && at < TOLD_CAP && sce_slot_index_equal(told.handles[at], handle) &&
           told.reasons[at] == reason;
}

/* Whether the sends since the last asking named `first`, then `second` where
   it is not none, and no other; the record is emptied. */
static bool sent_to(sce_slot_index_t first, sce_slot_index_t second) {
    const bool two = !sce_slot_index_equal(second, sce_slot_index_none());
    const bool named = sent.count == (two ? 2u : 1u) && sce_slot_index_equal(sent.handles[0], first) &&
                       (!two || sce_slot_index_equal(sent.handles[1], second));
    sent.count = 0u;
    return named;
}

/* The machine, in static storage, since it holds its inbox. */
static sm_t machine;

/* The machine on a manual clock, with a sender of its link. */
static sm_t *started(void) {
    memset(reports, 0, sizeof(reports));
    memset(&sent, 0, sizeof(sent));
    memset(&told, 0, sizeof(told));
    refusing = false;
    REQUIRE_STARTED(link_events_keepalive_init_with_clock(&machine, sce_clock_manual(0u)),
                    LINK_EVENTS_KEEPALIVE_START_OK);
    link_events_keepalive_register_link_sender_kept(&machine, send_kept, NULL);
    link_events_keepalive_run(&machine);
    return &machine;
}

/* The host accepts an instance on `listener`, and the machine takes its
   handle. */
static sce_slot_index_t accept(sm_t *sm, listener_of_link_events_kept_enum_t listener) {
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(link_events_keepalive_open_link_kept(sm, &STREAM, listener, &handle) == SCE_LINK_OPENED,
          "the table of four takes the instance");
    link_events_keepalive_run(sm);
    return handle;
}

/* What an instance's rows were handed to: the machine and the handle of the
   instance, and what the machine answered each event. */
typedef struct {
    sm_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned stale;
    unsigned other;
} heard_t;

static heard_t hearing(sm_t *sm, sce_slot_index_t instance) {
    heard_t heard;
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = instance;
    return heard;
}

/* Under the drive: the event is processed within the call. */
static void receive_kept(void *ctx, const link_events_kept_received_t *received, const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_keepalive_receive_kept(heard->sm, heard->instance, received, header)) {
        ++heard->processed;
    } else {
        ++heard->unprocessed;
    }
}

/* Off the drive: the event is posted with its record. */
static void post_kept(void *ctx, const link_events_kept_received_t *received, const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    switch (link_events_keepalive_post_kept(heard->sm, heard->instance, received, header)) {
    case SCE_LINK_POST_TAKEN:
        ++heard->taken;
        break;
    case SCE_LINK_POST_STALE:
        ++heard->stale;
        break;
    default:
        ++heard->other;
        break;
    }
}

static void refused_kept(void *ctx, const link_events_kept_refusal_t *refusal) {
    (void)ctx;
    (void)refusal;
    CHECK(false, "every frame here holds a request");
}

/* The link hands one request of `instance` to `inject`; what was answered. */
static heard_t one_request(sm_t *sm, sce_slot_index_t instance, link_events_kept_inject_fn inject) {
    heard_t heard = hearing(sm, instance);
    CHECK(link_events_kept_deliver(REQUEST, sizeof(REQUEST), inject, refused_kept, &heard) == 1u,
          "the frame raises one request");
    return heard;
}

/* The machine as `started` makes it, with a dialer of its link that records
   each ask. */
static sm_t *started_with_dialer(void) {
    sm_t *sm = started();
    link_events_keepalive_register_link_dialer_kept(sm, dial_kept, NULL);
    return sm;
}

/* The link hands the request that asks every instance closed, of `instance`,
   to the machine under the drive. */
static void shut_down(sm_t *sm, sce_slot_index_t instance) {
    heard_t heard = hearing(sm, instance);
    CHECK(link_events_kept_deliver(SHUTDOWN, sizeof(SHUTDOWN), receive_kept, refused_kept, &heard) == 1u,
          "the frame raises one request");
    CHECK(heard.processed == 1u, "the request is processed in the call");
}

/* The requests the machine counted on each listener. */
static bool requests_are(const sm_t *sm, uint32_t primary, uint32_t secondary) {
    return link_events_keepalive_get_primary_requests(sm) == primary &&
           link_events_keepalive_get_secondary_requests(sm) == secondary;
}

/* The timer an open arms comes due a minute later with the handle of the
   instance it was armed for, and its send over the link names that instance;
   each arms itself again. Red if the timer's data does not carry the handle
   it was sent with, or the send over the link reads another. */
static void each_timer_sends_its_own_instance_a_keepalive_every_minute(void) {
    sm_t *sm = started();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    const sce_slot_index_t secondary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_SECONDARY);
    CHECK(!sce_slot_index_equal(primary, secondary), "two instances");
    CHECK(reports[SCE_CONTRACT_LINK_UNCLAIMED] == 0u, "a transition took the handle of each open");

    link_events_keepalive_advance_time_ms(sm, MINUTE_MS - 1u);
    link_events_keepalive_run(sm);
    CHECK(sent.count == 0u, "no timer is due before its minute");
    link_events_keepalive_advance_time_ms(sm, 1u);
    link_events_keepalive_run(sm);
    CHECK(sent_to(primary, secondary), "each timer named its own instance");
    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent_to(primary, secondary), "and armed itself again");
    CHECK(link_events_keepalive_get_pings(sm) == 4u, "four keepalives");
    CHECK(link_events_keepalive_get_failed(sm) == 0u, "none failed");
    link_events_keepalive_destroy(sm);
}

/* A timer of an instance the host has closed carries a handle the table no
   longer holds: its send fails the table's check without reaching the sender,
   raises `error.communication` and ends its block, so the timer is not armed
   again, and the other instance's timer goes on. Red if a send over a stale
   handle reaches the sender or its failure lets the block go on. */
static void the_timer_of_a_closed_instance_fails_its_send_and_is_not_armed_again(void) {
    sm_t *sm = started();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    const sce_slot_index_t secondary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_SECONDARY);
    CHECK(link_events_keepalive_close_link_kept(sm, primary, SCE_LINK_HOST_PEER), "the host closes the first");
    link_events_keepalive_run(sm);

    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent_to(secondary, sce_slot_index_none()), "the stale handle reached no sender");
    CHECK(link_events_keepalive_get_failed(sm) == 1u, "its send failed");
    CHECK(link_events_keepalive_get_closes(sm) == 1u, "the close was told");
    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent_to(secondary, sce_slot_index_none()), "the closed instance's timer was not armed again");
    CHECK(link_events_keepalive_get_pings(sm) == 2u && link_events_keepalive_get_failed(sm) == 1u,
          "the other went on alone");
    link_events_keepalive_destroy(sm);
}

/* The record of each request holds the listener its instance came in on, under
   the drive and off it, so the machine counts the requests of each listener
   apart. Red if the drive or the post writes the listener of another instance
   or none, or the make functions drop `came_in_on`. */
static void each_request_is_counted_by_the_listener_its_instance_came_in_on(void) {
    sm_t *sm = started();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    const sce_slot_index_t secondary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_SECONDARY);
    heard_t heard;

    heard = one_request(sm, secondary, receive_kept);
    CHECK(heard.processed == 1u, "the secondary's request is processed in the call");
    CHECK(requests_are(sm, 0u, 1u), "on the secondary listener");
    heard = one_request(sm, primary, receive_kept);
    CHECK(heard.processed == 1u, "the primary's request is processed in the call");
    CHECK(requests_are(sm, 1u, 1u), "on the primary listener");

    heard = one_request(sm, primary, post_kept);
    CHECK(heard.taken == 1u, "the inbox takes the primary's post");
    heard = one_request(sm, primary, post_kept);
    CHECK(heard.taken == 1u, "and another");
    heard = one_request(sm, secondary, post_kept);
    CHECK(heard.taken == 1u, "and the secondary's");
    CHECK(requests_are(sm, 1u, 1u), "nothing is taken before the step");
    link_events_keepalive_step(sm);
    CHECK(requests_are(sm, 3u, 2u), "the step took each on the listener its instance came in on");
    CHECK(link_events_keepalive_discarded_external_events(sm) == 0u, "a transition took each request");
    link_events_keepalive_destroy(sm);
}

/* A post of an instance whose entry was opened for another since names an
   instance the listening word no longer names: it is answered stale and posts
   nothing, and the drive discards it, while the instance opened in the entry
   after it is heard on the listener it came in on. Red if the post reads the
   word of the entry without its generation, or posts the stale instance's
   request with the listener of the instance after it. */
static void a_request_of_a_closed_instance_is_stale_and_counted_on_no_listener(void) {
    sm_t *sm = started();
    const sce_slot_index_t first = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    sce_slot_index_t second;
    heard_t heard;
    CHECK(link_events_keepalive_close_link_kept(sm, first, SCE_LINK_HOST_HOST), "the host closes it");
    link_events_keepalive_run(sm);
    second = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_SECONDARY);
    CHECK(second.slot == first.slot && second.generation != first.generation, "the entry is taken again");

    heard = one_request(sm, first, post_kept);
    CHECK(heard.stale == 1u && heard.taken == 0u && heard.other == 0u, "the closed instance's post is stale");
    heard = one_request(sm, first, receive_kept);
    CHECK(heard.unprocessed == 1u && heard.processed == 0u, "and the drive discards it");
    heard = one_request(sm, second, post_kept);
    CHECK(heard.taken == 1u, "the instance after it is posted");
    link_events_keepalive_step(sm);
    CHECK(requests_are(sm, 0u, 1u), "on its own listener alone");
    CHECK(link_events_keepalive_refused_inbox_posts(sm) == 0u, "the stale post is no refusal of the inbox");
    link_events_keepalive_destroy(sm);
}

/* A send the link refuses raises `error.communication`, and the machine asks
   its host to close the instance it failed on at once: the dialer is handed
   the ask with the handle and `discarded`, and the host's close completes it,
   its `closed` carrying `discarded` whatever the host's cause. Red if the
   close is not lowered, the dialer is not handed the ask, or the host's close
   carries its own cause. */
static void a_failed_send_asks_its_instance_closed_at_once_and_the_host_completes_it(void) {
    sm_t *sm = started_with_dialer();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    CHECK(told.asks == 0u, "an accept asks nothing");
    refusing = true;

    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent_to(primary, sce_slot_index_none()), "the send reached the sender");
    CHECK(link_events_keepalive_get_failed(sm) == 1u, "and failed");
    CHECK(told.asks == 1u && asked(0u, primary, SCE_LINK_CLOSE_DISCARDED), "the instance is asked closed at once");

    CHECK(link_events_keepalive_close_link_kept(sm, primary, SCE_LINK_HOST_HOST), "the host closes it");
    link_events_keepalive_run(sm);
    CHECK(link_events_keepalive_get_discarded_closes(sm) == 1u && link_events_keepalive_get_asked_closes(sm) == 0u,
          "the close carries discarded");
    CHECK(link_events_keepalive_get_closes(sm) == 1u, "one close");

    refusing = false;
    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent.count == 0u, "the failed timer was not armed again");
    link_events_keepalive_destroy(sm);
}

/* The request of message id 3 asks every instance the machine holds closed.
   From the ask on, a send over an asked instance fails the table's check
   without reaching the sender, and the close its failure asks finds the
   instance asked already. The host's closes complete the asks with `asked`.
   Red if a close of every instance skips one, a send over an asked instance
   reaches the sender, or an instance is asked twice. */
static void a_request_asks_every_instance_closed_and_a_send_over_one_is_refused(void) {
    sm_t *sm = started_with_dialer();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);
    const sce_slot_index_t secondary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_SECONDARY);

    shut_down(sm, primary);
    CHECK(link_events_keepalive_get_shutdowns(sm) == 1u, "the request shuts down");
    CHECK(told.asks == 2u && asked(0u, primary, SCE_LINK_CLOSE_ASKED) && asked(1u, secondary, SCE_LINK_CLOSE_ASKED),
          "each instance is asked closed, in the order of its slot");
    CHECK(requests_are(sm, 0u, 0u), "the request that shuts down is counted on no listener");

    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent.count == 0u, "a send over an asked instance reached no sender");
    CHECK(link_events_keepalive_get_failed(sm) == 2u, "both sends failed");
    CHECK(told.asks == 2u, "no instance is asked twice");

    CHECK(link_events_keepalive_close_link_kept(sm, primary, SCE_LINK_HOST_PEER), "the host closes the first");
    CHECK(link_events_keepalive_close_link_kept(sm, secondary, SCE_LINK_HOST_HOST), "and the second");
    link_events_keepalive_run(sm);
    CHECK(link_events_keepalive_get_asked_closes(sm) == 2u && link_events_keepalive_get_discarded_closes(sm) == 0u,
          "each close carries asked");
    CHECK(link_events_keepalive_get_closes(sm) == 2u, "two closes");
    link_events_keepalive_destroy(sm);
}

/* A close of a link no host serves a dialer for asks nothing and ends its
   block: the instance stays usable, so its timer's send goes on. Red if the
   table marks an instance asked with no dialer to hand the ask to. */
static void a_close_no_host_serves_a_dialer_for_asks_nothing(void) {
    sm_t *sm = started();
    const sce_slot_index_t primary = accept(sm, LISTENER_OF_LINK_EVENTS_KEPT_PRIMARY);

    shut_down(sm, primary);
    CHECK(link_events_keepalive_get_shutdowns(sm) == 1u, "the request shuts down");

    link_events_keepalive_advance_time_ms(sm, MINUTE_MS);
    link_events_keepalive_run(sm);
    CHECK(sent_to(primary, sce_slot_index_none()), "the instance was not asked closed");
    CHECK(link_events_keepalive_get_failed(sm) == 0u, "nothing failed");
    link_events_keepalive_destroy(sm);
}

int main(void) {
    each_timer_sends_its_own_instance_a_keepalive_every_minute();
    the_timer_of_a_closed_instance_fails_its_send_and_is_not_armed_again();
    each_request_is_counted_by_the_listener_its_instance_came_in_on();
    a_request_of_a_closed_instance_is_stale_and_counted_on_no_listener();
    a_failed_send_asks_its_instance_closed_at_once_and_the_host_completes_it();
    a_request_asks_every_instance_closed_and_a_send_over_one_is_refused();
    a_close_no_host_serves_a_dialer_for_asks_nothing();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine keeps each instance of its link alive: every check passed\n");
    return 0;
}
