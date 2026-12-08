// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine takes every event of a link that blocks, through an inbox
// smaller than what the wire holds (docs/adr/0111, D2, as amended 2026-12-08).
//
// `link_events_blocker` imports the link `link_events_blocking`, whose
// `<sce:backpressure>` is `block`. The host here pumps the link over a driver
// whose wire holds more events than the machine's inbox of sixteen, and hands
// each event on through `link_events_blocker_post_blocking`. The answer of the
// post is the answer of the link's `inject`: an event the inbox has no room
// for (`SCE_LINK_POST_FULL`) is one the consumer did not take, so the pump
// stops, keeps the frame, and hands the same event on again at its next pump;
// any other answer lets the pump go on. Nothing is lost and nothing is handed
// on twice: the machine hears every item once, in the wire's order, and the
// event of a frame after its items. An event the pump keeps is no post the
// inbox refused, and `_refused_inbox_posts` counts none.
//
// A refusal the inbox has no room for is held in the latch of its instance
// (sce/link_latch.h), and no later event of the instance passes it: the post
// of the event behind it answers that the inbox is full, so the pump keeps
// that event too, and the machine is told the refusal before it.
//
// Under the drive the machine processes each event within the pump's call, so
// the path never stops.
//
// Fixture: tests/forge/conformance/link_events/link_events_blocker.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports and the codecs
// that reads, generated as one set, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_blocker_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of the link as its host opens it: a datagram
   link. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machine, in static storage, since it holds its inbox. */
static link_events_blocker_t blocker;

/* The wire a driver stands on: the frames waiting to be read, how many the
   driver handed over, the one it handed over last, whose bytes it holds until
   it is asked for the next, and how many ticks it was given. */
#define WIRE_FRAMES 8
#define WIRE_BYTES 16

typedef struct {
    uint8_t bytes[WIRE_BYTES];
    size_t len;
} frame_t;

typedef struct {
    frame_t pending[WIRE_FRAMES];
    size_t head;
    size_t tail;
    frame_t current;
    unsigned ticks;
} wire_t;

static void wire_push(wire_t *wire, const uint8_t *bytes, size_t len) {
    frame_t *frame = &wire->pending[wire->tail % WIRE_FRAMES];
    memcpy(frame->bytes, bytes, len);
    frame->len = len;
    ++wire->tail;
}

static bool wire_rx(void *self, sce_forge_link_rx_frame_t *out) {
    wire_t *wire = (wire_t *)self;
    if (wire->head == wire->tail) {
        return false;
    }
    wire->current = wire->pending[wire->head % WIRE_FRAMES];
    ++wire->head;
    out->data = wire->current.bytes;
    out->len = wire->current.len;
    return true;
}

static sce_forge_link_status_t wire_tx(void *self, sce_forge_link_tx_frame_t frame) {
    (void)self;
    (void)frame;
    return SCE_FORGE_LINK_OK;
}

static void wire_poll(void *self, uint32_t deadline_us) {
    (void)deadline_us;
    ++((wire_t *)self)->ticks;
}

static const sce_forge_link_ops_t WIRE_OPS = {wire_rx, wire_tx, wire_poll};

static sce_forge_link_t driver_on(wire_t *wire) {
    sce_forge_link_t driver;
    driver.ops = &WIRE_OPS;
    driver.self = wire;
    return driver;
}

/* A frame of a list of four items numbered from `first`: message id 3, the
   length of its body, the count, and each number, little-endian. The link
   raises an event for each item and one after them, five in all. */
static void push_list(wire_t *wire, uint16_t first) {
    uint8_t bytes[12];
    bytes[0] = 0x03;
    bytes[1] = 0x09;
    bytes[2] = 0x00;
    bytes[3] = 0x04;
    for (unsigned entry = 0u; entry < 4u; ++entry) {
        const uint16_t seq = (uint16_t)(first + entry);
        bytes[4u + 2u * entry] = (uint8_t)seq;
        bytes[5u + 2u * entry] = (uint8_t)(seq >> 8);
    }
    wire_push(wire, bytes, sizeof(bytes));
}

/* A frame no row holds for, and a list that says two items and holds one,
   which its codec refuses and whose event after the items is raised all the
   same. */
static const uint8_t NO_ROW[] = {0x07, 0x00, 0x00};
static const uint8_t SHORT_LIST[] = {0x03, 0x03, 0x00, 0x02, 0x07, 0x00};

/* What `link_events_blocker` keeps of what it heard, as its outputs say
   it. */
typedef struct {
    uint32_t greetings;
    uint32_t items;
    uint16_t last_seq;
    uint32_t unordered;
    uint32_t lists;
    uint32_t items_at_list;
    uint32_t refusals_at_list;
    uint32_t refusals;
    uint32_t untold;
} kept_t;

static bool kept_is(const link_events_blocker_t *sm, kept_t want) {
    return link_events_blocker_get_greetings(sm) == want.greetings && link_events_blocker_get_items(sm) == want.items &&
           link_events_blocker_get_last_seq(sm) == want.last_seq &&
           link_events_blocker_get_unordered(sm) == want.unordered && link_events_blocker_get_lists(sm) == want.lists &&
           link_events_blocker_get_items_at_list(sm) == want.items_at_list &&
           link_events_blocker_get_refusals_at_list(sm) == want.refusals_at_list &&
           link_events_blocker_get_refusals(sm) == want.refusals && link_events_blocker_get_untold(sm) == want.untold;
}

/* A machine that heard nothing. */
static const kept_t NOTHING = {0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};

/* What the link's events and refusals were handed to: the machine and the
   handle of the instance, what the machine answered each, and how many
   refusals the link handed on. */
typedef struct {
    link_events_blocker_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned held;
    unsigned told;
} heard_t;

static heard_t hearing(link_events_blocker_t *sm, sce_slot_index_t instance) {
    heard_t heard;
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = instance;
    return heard;
}

static void count_post(heard_t *heard, sce_link_post_t answered) {
    switch (answered) {
    case SCE_LINK_POST_TAKEN:
        ++heard->taken;
        break;
    case SCE_LINK_POST_FULL:
        ++heard->full;
        break;
    case SCE_LINK_POST_HELD:
        ++heard->held;
        break;
    default:
        ++heard->unfit;
        break;
    }
}

/* Off the drive: the event is posted with its record, and the post's answer
   is the link's. An event the inbox has no room for is one the consumer did
   not take, which the link keeps and hands on again; an event no record
   holds will never be taken, and is let go. */
static bool post_blocking(void *ctx, const link_events_blocking_received_t *received,
                          const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    const sce_link_post_t answered = link_events_blocker_post_blocking(heard->sm, heard->instance, received, header);
    count_post(heard, answered);
    return answered != SCE_LINK_POST_FULL;
}

static void post_refused_blocking(void *ctx, const link_events_blocking_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    ++heard->told;
    count_post(heard, link_events_blocker_post_refused_blocking(heard->sm, heard->instance, refusal));
}

/* Under the drive: the event is processed within the call, so the consumer
   took it whatever the machine made of it. */
static bool receive_blocking(void *ctx, const link_events_blocking_received_t *received,
                             const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_blocker_receive_blocking(heard->sm, heard->instance, received, header)) {
        ++heard->processed;
    }
    return true;
}

static void refused_blocking(void *ctx, const link_events_blocking_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    ++heard->told;
    if (link_events_blocker_refused_blocking(heard->sm, heard->instance, refusal)) {
        ++heard->processed;
    }
}

/* The machine `link_events_blocker`, started, with the handle of an instance
   of the link it imports, which its host opened, in `*instance`. */
static link_events_blocker_t *blocker_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    REQUIRE_STARTED(link_events_blocker_init(&blocker), LINK_EVENTS_BLOCKER_START_OK);
    link_events_blocker_run(&blocker);
    *instance = sce_slot_index_none();
    CHECK(link_events_blocker_open_link_blocking(&blocker, &DATAGRAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &blocker;
}

/* Step the machine until it has taken what its inbox and its latches held: a
   drain makes room and posts a held refusal behind what it applied, and the
   machine takes that one at the same step or the next. */
static void step_until_taken(link_events_blocker_t *sm) {
    link_events_blocker_step(sm);
    link_events_blocker_step(sm);
}

/* The wire holds twenty-five events, five frames of four items and the event
   after them, and the inbox sixteen. The pump stops at the seventeenth, the
   second item of the fourth frame, and keeps the frame; pumped again before
   the machine drained, it hands that item on again and asks its driver for
   nothing. Once the machine has drained, the pump goes on from that item and
   reads the frame behind. The machine hears every item once, in the wire's
   order, and no post is counted as refused. */
static void a_link_that_blocks_loses_no_event_to_an_inbox_smaller_than_the_wire(void) {
    static const kept_t THE_FIRST_SIXTEEN = {0u, 13u, 13u, 0u, 3u, 12u, 0u, 0u, 0u};
    static const kept_t ALL_TWENTY_FIVE = {0u, 20u, 20u, 0u, 5u, 20u, 0u, 0u, 0u};
    sce_slot_index_t instance;
    link_events_blocker_t *sm = blocker_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    wire_t wire;
    link_events_blocking_link_t link;
    memset(&wire, 0, sizeof(wire));
    for (uint16_t frame = 0u; frame < 5u; ++frame) {
        push_list(&wire, (uint16_t)(1u + 4u * frame));
    }
    link_events_blocking_link_init(&link, driver_on(&wire));

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 16u,
          "the inbox takes sixteen events");
    CHECK(heard.taken == 16u && heard.full == 1u && heard.unfit == 0u, "and has no room for the seventeenth");
    CHECK(link_events_blocking_link_is_blocked(&link), "the link keeps the frame it stopped at");
    CHECK(wire.head == 4u && wire.ticks == 1u, "the fifth frame stays with the driver");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "an event the link keeps is no post the inbox refused");
    CHECK(kept_is(sm, NOTHING), "nothing is taken before the step");

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 0u,
          "pumped before the machine drained, the link injects nothing");
    CHECK(heard.taken == 16u && heard.full == 2u, "the same event is handed on again, alone");
    CHECK(link_events_blocking_link_is_blocked(&link) && wire.head == 4u && wire.ticks == 1u,
          "and the driver is given no tick and asked for nothing");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "nor is that a post the inbox refused");

    step_until_taken(sm);
    CHECK(kept_is(sm, THE_FIRST_SIXTEEN), "the machine took three frames and the first item of the fourth");

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 9u,
          "the link goes on from the second item of the fourth frame, and reads the fifth");
    CHECK(heard.taken == 25u && heard.full == 2u && heard.unfit == 0u, "the inbox took each");
    CHECK(!link_events_blocking_link_is_blocked(&link) && wire.head == 5u && wire.ticks == 2u,
          "the link keeps nothing, and the driver gave every frame");

    step_until_taken(sm);
    CHECK(kept_is(sm, ALL_TWENTY_FIVE), "every item once, in the wire's order, and the event of each frame");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "the inbox refused no post");
    CHECK(link_events_blocker_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_blocker_destroy(sm);
}

/* A refusal the inbox has no room for is held in the latch of its instance,
   and no later event of the instance passes it. The short list's refusal
   finds the inbox full and is held; the event after its items is answered
   that the inbox is full, so the link keeps it, and it is no post the inbox
   refused. Pumped again, the link hands the event on again and the refusal
   before it no second time. The machine is told both refusals, and then the
   event behind them. */
static void an_event_behind_a_refusal_held_waits_until_the_machine_is_told(void) {
    static const kept_t FIFTEEN_AND_TWO_REFUSALS = {0u, 12u, 12u, 0u, 3u, 12u, 0u, 2u, 0u};
    static const kept_t AND_THE_EVENT_BEHIND_THEM = {0u, 12u, 12u, 0u, 4u, 12u, 2u, 2u, 0u};
    sce_slot_index_t instance;
    link_events_blocker_t *sm = blocker_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    wire_t wire;
    link_events_blocking_link_t link;
    memset(&wire, 0, sizeof(wire));
    for (uint16_t frame = 0u; frame < 3u; ++frame) {
        push_list(&wire, (uint16_t)(1u + 4u * frame));
    }
    wire_push(&wire, NO_ROW, sizeof(NO_ROW));
    wire_push(&wire, SHORT_LIST, sizeof(SHORT_LIST));
    link_events_blocking_link_init(&link, driver_on(&wire));

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 15u,
          "the three lists raise fifteen events");
    CHECK(heard.told == 2u && heard.taken == 16u && heard.held == 1u,
          "the inbox takes them and the first refusal, and the second is held in the latch");
    CHECK(heard.full == 1u && link_events_blocking_link_is_blocked(&link),
          "the event behind the refusal held does not pass it, and the link keeps it");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "which is no post the inbox refused");

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 0u,
          "pumped before the machine drained, the link injects nothing");
    CHECK(heard.told == 2u && heard.held == 1u && heard.full == 2u,
          "the event is handed on again, and the refusal before it no second time");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "nor is that a post the inbox refused");

    step_until_taken(sm);
    CHECK(kept_is(sm, FIFTEEN_AND_TWO_REFUSALS), "the machine is told the fifteen events and both refusals");

    CHECK(link_events_blocking_link_pump(&link, 0u, post_blocking, post_refused_blocking, &heard) == 1u,
          "the link hands on the event it kept");
    CHECK(heard.taken == 17u && heard.told == 2u && !link_events_blocking_link_is_blocked(&link),
          "which the inbox takes");
    step_until_taken(sm);
    CHECK(kept_is(sm, AND_THE_EVENT_BEHIND_THEM), "the machine hears it after both refusals");
    CHECK(link_events_blocker_refused_inbox_posts(sm) == 0u, "the inbox refused no post");
    CHECK(link_events_blocker_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_blocker_destroy(sm);
}

/* Under the drive the machine processes each event within the pump's call:
   the consumer takes every one, so the path never stops, whatever the wire
   holds. */
static void a_machine_under_the_drive_takes_every_event_in_the_pump_s_call(void) {
    static const kept_t ALL_OF_IT = {0u, 20u, 20u, 0u, 6u, 20u, 2u, 2u, 0u};
    sce_slot_index_t instance;
    link_events_blocker_t *sm = blocker_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    wire_t wire;
    link_events_blocking_link_t link;
    memset(&wire, 0, sizeof(wire));
    for (uint16_t frame = 0u; frame < 5u; ++frame) {
        push_list(&wire, (uint16_t)(1u + 4u * frame));
    }
    wire_push(&wire, NO_ROW, sizeof(NO_ROW));
    wire_push(&wire, SHORT_LIST, sizeof(SHORT_LIST));
    link_events_blocking_link_init(&link, driver_on(&wire));

    CHECK(link_events_blocking_link_pump(&link, 0u, receive_blocking, refused_blocking, &heard) == 26u,
          "twenty-five events of the lists, and the one after the short list");
    CHECK(heard.processed == 28u && heard.told == 2u, "the machine processed each event and each refusal");
    CHECK(!link_events_blocking_link_is_blocked(&link) && wire.head == 7u, "the link read every frame and keeps none");
    CHECK(kept_is(sm, ALL_OF_IT), "what the machine keeps of them, with no step");
    CHECK(link_events_blocker_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_blocker_destroy(sm);
}

int main(void) {
    a_link_that_blocks_loses_no_event_to_an_inbox_smaller_than_the_wire();
    an_event_behind_a_refusal_held_waits_until_the_machine_is_told();
    a_machine_under_the_drive_takes_every_event_in_the_pump_s_call();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine takes every event of a link that blocks: every check passed\n");
    return 0;
}
