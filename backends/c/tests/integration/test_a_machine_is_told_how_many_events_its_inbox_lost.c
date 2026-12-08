// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine is told how many events of a link its inbox lost
// (docs/adr/0111, D2, as amended 2026-12-08).
//
// `link_events_signalled` imports the link `link_events_signalling`, whose
// `<sce:backpressure>` is `signal-event` and names `signalling.lost`. The host
// here hands the link more events than the machine's inbox of sixteen holds,
// each through `link_events_signalled_post_signalling`. An event the inbox has
// no room for (`SCE_LINK_POST_FULL`) is lost, and counted in the tally of its
// instance (sce/link_latch.h) and by nothing else: `_refused_inbox_posts`
// counts none of it. The first of a run wakes the machine, whose next drain
// posts `signalling.lost` behind what it applied, with how many events the
// run was, so the machine hears the signal where the run was in the order of
// the instance's events.
//
// A refusal the inbox has no room for is held in the latch of its instance,
// and an event behind it does not pass it: that event is lost too, and counted
// into the run. Each instance of the link is counted apart, and what was
// counted of an instance the machine closed is told no one.
//
// Under the drive the machine processes each event within the link's call, so
// none is lost.
//
// Fixture: tests/forge/conformance/link_events/link_events_signalled.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports and the codecs
// that reads, generated as one set, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_signalled_sm.h"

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
static link_events_signalled_t signalled;

/* How often the machine's waker was called. */
static unsigned wakes;

static void woken(void *context) {
    ++*(unsigned *)context;
}

/* A greeting, a frame no row holds for, and a list that says two items and
   holds one, which its codec refuses and whose event after the items is
   raised all the same. */
static const uint8_t GREETING[] = {0x01, 0x01, 0x00, 0x2A};
static const uint8_t NO_ROW[] = {0x07, 0x00, 0x00};
static const uint8_t SHORT_LIST[] = {0x03, 0x03, 0x00, 0x02, 0x07, 0x00};

/* What `link_events_signalled` keeps of what it heard, as its outputs say
   it. */
typedef struct {
    uint32_t greetings;
    uint32_t items;
    uint16_t last_seq;
    uint32_t unordered;
    uint32_t lists;
    uint32_t refusals;
    uint32_t untold;
    uint32_t signals;
    uint32_t lost;
    uint32_t last_lost;
    uint32_t items_at_signal;
    uint32_t lists_at_signal;
    uint32_t refusals_at_signal;
} kept_t;

static bool kept_is(const link_events_signalled_t *sm, kept_t want) {
    return link_events_signalled_get_greetings(sm) == want.greetings &&
           link_events_signalled_get_items(sm) == want.items &&
           link_events_signalled_get_last_seq(sm) == want.last_seq &&
           link_events_signalled_get_unordered(sm) == want.unordered &&
           link_events_signalled_get_lists(sm) == want.lists &&
           link_events_signalled_get_refusals(sm) == want.refusals &&
           link_events_signalled_get_untold(sm) == want.untold &&
           link_events_signalled_get_signals(sm) == want.signals && link_events_signalled_get_lost(sm) == want.lost &&
           link_events_signalled_get_last_lost(sm) == want.last_lost &&
           link_events_signalled_get_items_at_signal(sm) == want.items_at_signal &&
           link_events_signalled_get_lists_at_signal(sm) == want.lists_at_signal &&
           link_events_signalled_get_refusals_at_signal(sm) == want.refusals_at_signal;
}

/* A machine that heard nothing. */
static const kept_t NOTHING = {0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};

/* What the link's events and refusals were handed to: the machine and the
   handle of the instance, what the machine answered each, and how many
   refusals the link handed on. */
typedef struct {
    link_events_signalled_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned held;
    unsigned told;
} heard_t;

static heard_t hearing(link_events_signalled_t *sm, sce_slot_index_t instance) {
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

/* Off the drive: the event is posted with its record, and the link goes on
   whatever the post answers. */
static void post_signalling(void *ctx, const link_events_signalling_received_t *received,
                            const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    count_post(heard, link_events_signalled_post_signalling(heard->sm, heard->instance, received, header));
}

static void post_refused_signalling(void *ctx, const link_events_signalling_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    ++heard->told;
    count_post(heard, link_events_signalled_post_refused_signalling(heard->sm, heard->instance, refusal));
}

/* Under the drive: the event is processed within the call. */
static void receive_signalling(void *ctx, const link_events_signalling_received_t *received,
                               const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_signalled_receive_signalling(heard->sm, heard->instance, received, header)) {
        ++heard->processed;
    }
}

static void refused_signalling(void *ctx, const link_events_signalling_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    ++heard->told;
    if (link_events_signalled_refused_signalling(heard->sm, heard->instance, refusal)) {
        ++heard->processed;
    }
}

/* Hand the link a frame of a list of four items numbered from `first`:
   message id 3, the length of its body, the count, and each number,
   little-endian. The link raises an event for each item and one after them,
   five in all; how many it raised. */
static size_t a_list(uint16_t first, link_events_signalling_inject_fn inject, link_events_signalling_refused_fn refused,
                     heard_t *heard) {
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
    return link_events_signalling_deliver(bytes, sizeof(bytes), inject, refused, heard);
}

/* Post `lists` lists of the instance `heard` posts for, numbered upward from
   `first`; how many events the link raised. */
static size_t posted_lists(heard_t *heard, uint16_t first, unsigned lists) {
    size_t raised = 0u;
    for (unsigned list = 0u; list < lists; ++list) {
        raised += a_list((uint16_t)(first + 4u * list), post_signalling, post_refused_signalling, heard);
    }
    return raised;
}

/* The machine `link_events_signalled`, started, its waker counted in `wakes`,
   with the handle of an instance of the link it imports, which its host
   opened, in `*instance`. */
static link_events_signalled_t *signalled_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    wakes = 0u;
    REQUIRE_STARTED(link_events_signalled_init(&signalled), LINK_EVENTS_SIGNALLED_START_OK);
    link_events_signalled_inbox_wake_with(&signalled, woken, &wakes);
    link_events_signalled_run(&signalled);
    *instance = sce_slot_index_none();
    CHECK(link_events_signalled_open_link_signalling(&signalled, &DATAGRAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &signalled;
}

/* Step the machine until it has taken what its inbox, its latches and its
   tallies held: a drain makes room and posts a held refusal and a signal
   behind what it applied, and the machine takes those at the same step or a
   later one. */
static void step_until_told(link_events_signalled_t *sm) {
    for (unsigned step = 0u; step < 4u; ++step) {
        link_events_signalled_step(sm);
    }
}

/* Five lists are twenty-five events, and the inbox holds sixteen: three lists
   and the first item of the fourth. The nine behind them are lost, each
   answered that the inbox is full and none counted as a post it refused; the
   first of them wakes the machine and the others do not. The machine's drain
   posts the signal behind the sixteen, with the count of the nine, and what
   comes after it is taken in its order. */
static void a_machine_is_told_how_many_events_of_an_instance_its_inbox_had_no_room_for(void) {
    static const kept_t SIXTEEN_THEN_THE_SIGNAL = {0u, 13u, 13u, 0u, 3u, 0u, 0u, 1u, 9u, 9u, 13u, 3u, 0u};
    static const kept_t AND_THE_LIST_AFTER_IT = {0u, 17u, 24u, 0u, 4u, 0u, 0u, 1u, 9u, 9u, 13u, 3u, 0u};
    sce_slot_index_t instance;
    link_events_signalled_t *sm = signalled_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(posted_lists(&heard, 1u, 5u) == 25u, "the link raises every event, whatever the inbox takes");
    CHECK(heard.taken == 16u && heard.full == 9u && heard.unfit == 0u && heard.held == 0u,
          "the inbox takes sixteen, and has no room for nine");
    CHECK(link_events_signalled_refused_inbox_posts(sm) == 0u,
          "an event the tally counts is no post the inbox refused");
    CHECK(wakes == 17u, "each event taken wakes the machine, and so does the first one lost, alone");
    CHECK(kept_is(sm, NOTHING), "nothing is taken before the step");

    step_until_told(sm);
    CHECK(kept_is(sm, SIXTEEN_THEN_THE_SIGNAL),
          "the machine took the sixteen, then the signal, which says nine were lost behind the thirteenth item");
    CHECK(link_events_signalled_discarded_external_events(sm) == 0u, "a transition took each event");

    CHECK(posted_lists(&heard, 21u, 1u) == 5u, "the link raises the events of a sixth list");
    CHECK(heard.taken == 21u && heard.full == 9u, "which the inbox takes, the run being told");
    step_until_told(sm);
    CHECK(kept_is(sm, AND_THE_LIST_AFTER_IT), "the machine hears them after the signal, and no second signal");
    CHECK(link_events_signalled_refused_inbox_posts(sm) == 0u, "the inbox refused no post");
    CHECK(link_events_signalled_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_signalled_destroy(sm);
}

/* A refusal the inbox has no room for is held in the latch of its instance,
   and no later event of the instance passes it: the event after the short
   list's items and the five of the list behind it are lost, and counted into
   one run. The machine's drain posts the held refusal and then the signal, so
   the machine is told both refusals before it is told of the six. */
static void an_event_behind_a_refusal_held_is_lost_and_counted(void) {
    static const kept_t BOTH_REFUSALS_THEN_THE_SIGNAL = {0u, 12u, 12u, 0u, 3u, 2u, 0u, 1u, 6u, 6u, 12u, 3u, 2u};
    static const kept_t AND_THE_LIST_AFTER_IT = {0u, 16u, 20u, 0u, 4u, 2u, 0u, 1u, 6u, 6u, 12u, 3u, 2u};
    sce_slot_index_t instance;
    link_events_signalled_t *sm = signalled_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(posted_lists(&heard, 1u, 3u) == 15u, "the three lists raise fifteen events");
    CHECK(link_events_signalling_deliver(NO_ROW, sizeof(NO_ROW), post_signalling, post_refused_signalling, &heard) ==
              0u,
          "no row holds for the frame");
    CHECK(heard.taken == 16u && heard.told == 1u, "the inbox takes the fifteen and the first refusal");
    CHECK(link_events_signalling_deliver(SHORT_LIST, sizeof(SHORT_LIST), post_signalling, post_refused_signalling,
                                         &heard) == 1u,
          "the list's codec refuses the short list, and the event after its items is raised");
    CHECK(heard.told == 2u && heard.held == 1u && heard.full == 1u,
          "the second refusal is held in the latch, and the event behind it does not pass it");
    CHECK(posted_lists(&heard, 13u, 1u) == 5u, "the link raises the events of a list behind them");
    CHECK(heard.taken == 16u && heard.full == 6u && heard.unfit == 0u, "each of which is lost");
    CHECK(link_events_signalled_refused_inbox_posts(sm) == 0u, "and none is a post the inbox refused");

    step_until_told(sm);
    CHECK(kept_is(sm, BOTH_REFUSALS_THEN_THE_SIGNAL),
          "the machine is told the fifteen events, both refusals, and then that six events were lost");
    CHECK(link_events_signalled_discarded_external_events(sm) == 0u, "a transition took each event");

    CHECK(posted_lists(&heard, 17u, 1u) == 5u, "the link raises the events of another list");
    CHECK(heard.taken == 21u && heard.full == 6u, "which the inbox takes");
    step_until_told(sm);
    CHECK(kept_is(sm, AND_THE_LIST_AFTER_IT), "the machine hears them after the signal");
    link_events_signalled_destroy(sm);
}

/* Each instance of the link has a tally of its own. The first loses five
   events and the second six, and the machine is told of each run by a signal
   of its own, the first entry's first. */
static void each_instance_is_told_of_its_own_events(void) {
    sce_slot_index_t first;
    sce_slot_index_t second = sce_slot_index_none();
    link_events_signalled_t *sm = signalled_with_an_instance(&first);
    heard_t of_first = hearing(sm, first);
    heard_t of_second;
    kept_t both = {1u, 12u, 12u, 0u, 3u, 0u, 0u, 2u, 11u, 0u, 12u, 3u, 0u};

    CHECK(link_events_signalled_open_link_signalling(sm, &DATAGRAM, &second) == SCE_LINK_OPENED,
          "the table holds a second instance");
    CHECK(second.slot != first.slot, "in an entry of its own");
    of_second = hearing(sm, second);

    CHECK(posted_lists(&of_first, 1u, 3u) == 15u, "the first instance's three lists raise fifteen events");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_second) == 1u,
          "the second instance's greeting");
    CHECK(of_first.taken == 15u && of_second.taken == 1u, "the inbox takes the sixteen");

    CHECK(posted_lists(&of_first, 13u, 1u) == 5u, "a list of the first instance");
    CHECK(posted_lists(&of_second, 101u, 1u) == 5u, "a list of the second");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_second) == 1u,
          "and a greeting of the second");
    CHECK(of_first.full == 5u && of_second.full == 6u, "each is lost");
    CHECK(link_events_signalled_refused_inbox_posts(sm) == 0u, "and none is a post the inbox refused");
    CHECK(wakes == 18u, "the first event each instance lost woke the machine");

    step_until_told(sm);
    /* The signals are posted in the order of the table's entries. */
    both.last_lost = first.slot < second.slot ? 6u : 5u;
    CHECK(kept_is(sm, both), "the machine is told of five events lost and of six, by a signal each");
    CHECK(link_events_signalled_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_signalled_destroy(sm);
}

/* What the tally of an entry counted of an instance the machine then closed
   is told no one, and is let go where the next instance is opened in the
   entry, whose tally counts from nothing. An event of the closed instance the
   inbox has no room for after that is no event of the entry's instance: it is
   not counted into the tally, and is a post the inbox refused. */
static void what_was_lost_of_a_closed_instance_is_told_no_one(void) {
    static const kept_t THE_SECOND_S_OWN = {1u, 12u, 12u, 0u, 3u, 0u, 0u, 1u, 1u, 1u, 12u, 3u, 0u};
    sce_slot_index_t first;
    sce_slot_index_t second = sce_slot_index_none();
    link_events_signalled_t *sm = signalled_with_an_instance(&first);
    heard_t of_first = hearing(sm, first);
    heard_t of_second;

    CHECK(posted_lists(&of_first, 1u, 3u) == 15u, "the three lists raise fifteen events");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_first) == 1u,
          "and the greeting a sixteenth");
    CHECK(posted_lists(&of_first, 13u, 1u) == 5u, "a list behind them");
    CHECK(of_first.taken == 16u && of_first.full == 5u, "is lost, and counted");
    CHECK(link_events_signalled_close_link_signalling(sm, first, SCE_LINK_HOST_PEER), "the host closes the instance");
    step_until_told(sm);
    CHECK(kept_is(sm, NOTHING), "the machine is told nothing of the closed instance, nor of what it lost");
    CHECK(link_events_signalled_discarded_external_events(sm) == 16u, "the sixteen are discarded");

    CHECK(link_events_signalled_open_link_signalling(sm, &DATAGRAM, &second) == SCE_LINK_OPENED,
          "the host opens another instance");
    CHECK(second.slot == first.slot && second.generation != first.generation,
          "in the same entry, at another generation");
    of_second = hearing(sm, second);
    of_first = hearing(sm, first);
    CHECK(posted_lists(&of_second, 1u, 3u) == 15u, "the second instance's three lists raise fifteen events");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_second) == 1u,
          "and its greeting a sixteenth");
    CHECK(of_second.taken == 16u && of_second.full == 0u, "the inbox takes the sixteen");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_first) == 1u,
          "a greeting of the closed instance");
    CHECK(of_first.full == 1u && link_events_signalled_refused_inbox_posts(sm) == 1u,
          "is no event of the entry's instance, and is a post the inbox refused");
    CHECK(link_events_signalling_deliver(GREETING, sizeof(GREETING), post_signalling, post_refused_signalling,
                                         &of_second) == 1u,
          "a greeting of the second instance");
    CHECK(of_second.full == 1u && link_events_signalled_refused_inbox_posts(sm) == 1u,
          "is lost and counted in the tally, and is no post the inbox refused");

    step_until_told(sm);
    CHECK(kept_is(sm, THE_SECOND_S_OWN), "the machine is told of the one event the second instance lost, alone");
    CHECK(link_events_signalled_discarded_external_events(sm) == 16u, "and discarded nothing more");
    link_events_signalled_destroy(sm);
}

/* Under the drive the machine processes each event within the link's call:
   none waits for room, so none is lost and nothing is signalled. */
static void a_machine_under_the_drive_loses_no_event(void) {
    static const kept_t ALL_OF_IT = {0u, 20u, 20u, 0u, 6u, 2u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};
    sce_slot_index_t instance;
    link_events_signalled_t *sm = signalled_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    size_t raised = 0u;

    for (uint16_t list = 0u; list < 5u; ++list) {
        raised += a_list((uint16_t)(1u + 4u * list), receive_signalling, refused_signalling, &heard);
    }
    raised += link_events_signalling_deliver(NO_ROW, sizeof(NO_ROW), receive_signalling, refused_signalling, &heard);
    raised +=
        link_events_signalling_deliver(SHORT_LIST, sizeof(SHORT_LIST), receive_signalling, refused_signalling, &heard);
    CHECK(raised == 26u, "twenty-five events of the lists, and the one after the short list");
    CHECK(heard.processed == 28u && heard.told == 2u, "the machine processed each event and each refusal");
    CHECK(kept_is(sm, ALL_OF_IT), "what the machine keeps of them, with no step and no signal");
    step_until_told(sm);
    CHECK(kept_is(sm, ALL_OF_IT), "nor does a step tell it of any");
    CHECK(link_events_signalled_refused_inbox_posts(sm) == 0u, "the inbox refused no post");
    CHECK(link_events_signalled_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_signalled_destroy(sm);
}

int main(void) {
    a_machine_is_told_how_many_events_of_an_instance_its_inbox_had_no_room_for();
    an_event_behind_a_refusal_held_is_lost_and_counted();
    each_instance_is_told_of_its_own_events();
    what_was_lost_of_a_closed_instance_is_told_no_one();
    a_machine_under_the_drive_loses_no_event();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine is told how many events its inbox lost: every check passed\n");
    return 0;
}
