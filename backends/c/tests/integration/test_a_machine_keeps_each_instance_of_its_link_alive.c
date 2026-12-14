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
// `SCE_LINK_POST_STALE` and posts nothing.
//
// The host here accepts the instances, registers a sender of the link that
// records the handle each send names, hands the link one frame at a time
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
    result.link_status = SCE_FORGE_LINK_OK;
    return result;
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

int main(void) {
    each_timer_sends_its_own_instance_a_keepalive_every_minute();
    the_timer_of_a_closed_instance_fails_its_send_and_is_not_armed_again();
    each_request_is_counted_by_the_listener_its_instance_came_in_on();
    a_request_of_a_closed_instance_is_stale_and_counted_on_no_listener();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine keeps each instance of its link alive: every check passed\n");
    return 0;
}
