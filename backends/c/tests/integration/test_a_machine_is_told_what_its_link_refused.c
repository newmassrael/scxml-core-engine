// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine is told what the link it imports refused (docs/adr/0111, D2,
// as amended 2026-12-08), as the Rust machine is
// (`backends/rust/forge-conformance/tests/forge_link_events.rs`).
//
// `link_events_auditor` imports the link `link_events_audited`, which names the
// event its refusals are posted as, `audited.refused`. The host here hands the
// link one whole frame at a time (`link_events_audited_deliver`), and the link
// hands each frame, or value of one, its framer, a row's codec or every row
// refused to the machine: under the drive through
// `link_events_auditor_refused_audited`, which processes the event within the
// call, its record made in the machine's own storage and lent; off it through
// `link_events_auditor_post_refused_audited`, which makes the record in the
// slot of the machine's inbox. The record says where the frame was refused and
// why in the machine's own enums, which its guards compare, and holds the
// framer's value where the framer read it. A refusal of an instance the link's
// table no longer holds is discarded where the machine takes it, and a refusal
// whose path the link does not declare is no refusal of the link.
//
// A refusal is never lost. One the inbox has no room for is held in the latch
// of its instance (sce/link_latch.h) and posted by the machine once a drain
// made room, before any later event of the instance; the refusals that come
// while it is held are counted into it, and its record's `untold` tells the
// machine how many. The latch stands for the instance its entry holds: a
// refusal of an instance the machine has closed takes no latch of the one
// opened after it, and one a latch still holds for a closed instance is let go
// where the next is opened.
//
// Fixture: tests/forge/conformance/link_events/link_events_auditor.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports and the codecs
// that reads, generated as one set, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_auditor_sm.h"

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
static link_events_auditor_t auditor;

/* A narrow greeting, then four frames the link refuses, each another way: one
   byte, which the three-byte framer refuses; a list that says two items and
   holds one, which its codec refuses; a frame of message id 7, which no row
   holds for; and a wide greeting with no version, which its codec refuses. */
static const uint8_t GREETING[] = {0x01, 0x01, 0x00, 0x2A};
static const uint8_t ONE_BYTE[] = {0x01};
static const uint8_t SHORT_LIST[] = {0x03, 0x03, 0x00, 0x02, 0x07, 0x00};
static const uint8_t NO_ROW[] = {0x07, 0x00, 0x00};
static const uint8_t SHORT_GREETING[] = {0x11, 0x01, 0x00, 0x2B};

/* What `link_events_auditor` keeps of what it heard and of the refusals it was
   told, as its outputs say it. */
typedef struct {
    uint32_t greetings;
    uint32_t items;
    uint32_t refusals;
    uint32_t closing;
    uint32_t unmatched;
    uint32_t unframed;
    uint32_t short_lists;
    uint32_t short_greetings;
    uint32_t others;
    uint8_t last_msg;
    uint32_t last_offset;
    uint32_t untold;
} kept_t;

static kept_t kept(const link_events_auditor_t *sm) {
    kept_t now;
    now.greetings = link_events_auditor_get_greetings(sm);
    now.items = link_events_auditor_get_items(sm);
    now.refusals = link_events_auditor_get_refusals(sm);
    now.closing = link_events_auditor_get_closing(sm);
    now.unmatched = link_events_auditor_get_unmatched(sm);
    now.unframed = link_events_auditor_get_unframed(sm);
    now.short_lists = link_events_auditor_get_short_lists(sm);
    now.short_greetings = link_events_auditor_get_short_greetings(sm);
    now.others = link_events_auditor_get_others(sm);
    now.last_msg = link_events_auditor_get_last_msg(sm);
    now.last_offset = link_events_auditor_get_last_offset(sm);
    now.untold = link_events_auditor_get_untold(sm);
    return now;
}

static bool kept_is(const link_events_auditor_t *sm, kept_t want) {
    const kept_t now = kept(sm);
    return now.greetings == want.greetings && now.items == want.items && now.refusals == want.refusals &&
           now.closing == want.closing && now.unmatched == want.unmatched && now.unframed == want.unframed &&
           now.short_lists == want.short_lists && now.short_greetings == want.short_greetings &&
           now.others == want.others && now.last_msg == want.last_msg && now.last_offset == want.last_offset &&
           now.untold == want.untold;
}

/* A machine that heard nothing. */
static const kept_t NOTHING = {0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};

/* What the machine keeps of the five frames: the greeting, and each refusal
   taken by the transition of its own path and reason. The frame no row holds
   for was read to the end of its three-byte header, and the last header a
   refusal held is the wide greeting's. The inbox took each refusal, so none
   was counted into another. */
static const kept_t FOUR_REFUSED = {1u, 0u, 4u, 0u, 1u, 1u, 1u, 1u, 0u, 0x11u, 3u, 0u};

/* What the link's rows and refusals were handed to: the machine and the handle
   of the instance, what the machine answered each, and where and why the link
   itself said it refused each frame. */
typedef struct {
    link_events_auditor_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned held;
    unsigned told;
    link_events_audited_refusal_path_t paths[4];
    link_events_audited_refusal_reason_t reasons[4];
    sce_forge_codec_status_t statuses[4];
    bool with_header[4];
    bool first_seen;
    uint32_t unframed_after_first;
} heard_t;

static heard_t hearing(link_events_auditor_t *sm, sce_slot_index_t instance) {
    heard_t heard;
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = instance;
    return heard;
}

/* Note where and why the link says it refused, for the first four. */
static void note(heard_t *heard, const link_events_audited_refusal_t *refusal) {
    if (heard->told < 4u) {
        heard->paths[heard->told] = refusal->path;
        heard->reasons[heard->told] = refusal->reason;
        heard->statuses[heard->told] = refusal->status;
        heard->with_header[heard->told] = refusal->header != NULL;
    }
    ++heard->told;
}

/* Under the drive: the event is processed within the call. */
static void receive_audited(void *ctx, const link_events_audited_received_t *received,
                            const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_auditor_receive_audited(heard->sm, heard->instance, received, header)) {
        ++heard->processed;
    } else {
        ++heard->unprocessed;
    }
}

static void refused_audited(void *ctx, const link_events_audited_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    note(heard, refusal);
    if (link_events_auditor_refused_audited(heard->sm, heard->instance, refusal)) {
        ++heard->processed;
    } else {
        ++heard->unprocessed;
    }
    if (!heard->first_seen) {
        heard->first_seen = true;
        heard->unframed_after_first = link_events_auditor_get_unframed(heard->sm);
    }
}

/* Off the drive: the event is posted with its record. */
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

static void post_audited(void *ctx, const link_events_audited_received_t *received, const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    count_post(heard, link_events_auditor_post_audited(heard->sm, heard->instance, received, header));
}

static void post_refused_audited(void *ctx, const link_events_audited_refusal_t *refusal) {
    heard_t *heard = (heard_t *)ctx;
    note(heard, refusal);
    count_post(heard, link_events_auditor_post_refused_audited(heard->sm, heard->instance, refusal));
}

/* Hand the link the five frames, each event of theirs to `inject` and each
   refusal to `refused`; how many events the link's rows raised. */
static size_t five_frames(link_events_audited_inject_fn inject, link_events_audited_refused_fn refused,
                          heard_t *heard) {
    size_t raised = 0u;
    raised += link_events_audited_deliver(GREETING, sizeof(GREETING), inject, refused, heard);
    raised += link_events_audited_deliver(ONE_BYTE, sizeof(ONE_BYTE), inject, refused, heard);
    raised += link_events_audited_deliver(SHORT_LIST, sizeof(SHORT_LIST), inject, refused, heard);
    raised += link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), inject, refused, heard);
    raised += link_events_audited_deliver(SHORT_GREETING, sizeof(SHORT_GREETING), inject, refused, heard);
    return raised;
}

/* Where and why the link itself says it refused each of the four frames. */
static void the_link_said_where_and_why(const heard_t *heard) {
    CHECK(heard->told == 4u, "the link refused four frames");
    CHECK(heard->paths[0] == LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard->reasons[0] == LINK_EVENTS_AUDITED_REFUSAL_REASON_CODEC &&
              heard->statuses[0] == SCE_FORGE_CODEC_NEED_MORE_BYTES && !heard->with_header[0],
          "the framer refused the one byte, and read no header");
    CHECK(heard->paths[1] == LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_BATCH &&
              heard->reasons[1] == LINK_EVENTS_AUDITED_REFUSAL_REASON_CODEC &&
              heard->statuses[1] == SCE_FORGE_CODEC_NEED_MORE_BYTES && heard->with_header[1],
          "the list's codec refused the list short of an item");
    CHECK(heard->paths[2] == LINK_EVENTS_AUDITED_REFUSAL_PATH_NO_ROW &&
              heard->reasons[2] == LINK_EVENTS_AUDITED_REFUSAL_REASON_UNMATCHED && heard->with_header[2],
          "no row holds for the frame of message id 7");
    CHECK(heard->paths[3] == LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_GREETING &&
              heard->reasons[3] == LINK_EVENTS_AUDITED_REFUSAL_REASON_CODEC &&
              heard->statuses[3] == SCE_FORGE_CODEC_NEED_MORE_BYTES && heard->with_header[3],
          "the greeting's codec refused the wide greeting with no version");
}

/* The machine `link_events_auditor`, started, with the handle of an instance
   of the link it imports, which its host opened, in `*instance`. */
static link_events_auditor_t *auditor_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    REQUIRE_STARTED(link_events_auditor_init(&auditor), LINK_EVENTS_AUDITOR_START_OK);
    link_events_auditor_run(&auditor);
    *instance = sce_slot_index_none();
    CHECK(link_events_auditor_open_link_audited(&auditor, &DATAGRAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &auditor;
}

/* Under the drive, each refusal is processed within the link's call as the
   event the link names for it: a guard compares where and why in the machine's
   own enums and tests whether the framer read a header, and the content reads
   the header's fields and how far the frame was read. */
static void a_machine_under_the_drive_is_told_each_refusal_in_the_link_s_call(void) {
    sce_slot_index_t instance;
    link_events_auditor_t *sm = auditor_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(five_frames(receive_audited, refused_audited, &heard) == 1u, "the one greeting");
    the_link_said_where_and_why(&heard);
    CHECK(heard.processed == 5u && heard.unprocessed == 0u, "the machine processed the greeting and each refusal");
    CHECK(heard.unframed_after_first == 1u, "the first refusal was processed before the link read the next frame");
    CHECK(kept_is(sm, FOUR_REFUSED), "what the machine keeps of the five frames");
    CHECK(link_events_auditor_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_auditor_destroy(sm);
}

/* Off the drive, each refusal is posted with its record into the machine's
   inbox, and the machine takes them at its next step, in the order the link
   handed them on. */
static void a_machine_off_the_drive_takes_each_posted_refusal_at_its_next_step(void) {
    sce_slot_index_t instance;
    link_events_auditor_t *sm = auditor_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(five_frames(post_audited, post_refused_audited, &heard) == 1u, "the one greeting");
    the_link_said_where_and_why(&heard);
    CHECK(heard.taken == 5u && heard.full == 0u && heard.unfit == 0u && heard.held == 0u, "the inbox took each");
    CHECK(kept_is(sm, NOTHING), "nothing is taken before the step");

    link_events_auditor_step(sm);
    CHECK(kept_is(sm, FOUR_REFUSED), "the step took the five, in the order they were handed on");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 0u, "the inbox refused none");
    CHECK(link_events_auditor_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_auditor_destroy(sm);
}

/* Fill the inbox of sixteen with refusals of the instance `heard` posts for,
   each of a frame no row holds for. */
static void sixteen_refusals_fill_the_inbox(heard_t *heard) {
    for (unsigned round = 0u; round < 16u; ++round) {
        CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, heard) == 0u,
              "no row holds for the frame");
    }
    CHECK(heard->taken == 16u && heard->held == 0u && heard->full == 0u, "the inbox took its sixteen");
}

/* Step the machine until it has taken what its inbox and its latches held: a
   drain makes room and posts a held refusal behind what it applied, and the
   machine takes that one at the same step or the next. */
static void step_until_told(link_events_auditor_t *sm) {
    link_events_auditor_step(sm);
    link_events_auditor_step(sm);
}

/* A refusal is never lost (docs/adr/0111, D2). The seventeenth refusal finds
   the inbox of sixteen full and is held in the latch of its instance. A row's
   event of the instance does not pass it and is the inbox's refusal, and the
   two refusals after it are counted into the one held. The machine's drain
   makes room and posts the held refusal behind what it applied, so the
   machine takes it last, with the count of the two; the latch is empty again
   and the inbox takes what comes next. */
static void a_refusal_the_inbox_has_no_room_for_is_held_and_told_with_those_after_it(void) {
    static const kept_t SIXTEEN_THEN_THE_HELD = {0u, 0u, 17u, 0u, 16u, 0u, 0u, 1u, 0u, 0x11u, 3u, 2u};
    static const kept_t AND_WHAT_CAME_NEXT = {1u, 0u, 18u, 0u, 17u, 0u, 0u, 1u, 0u, 0x07u, 3u, 2u};
    sce_slot_index_t instance;
    link_events_auditor_t *sm = auditor_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    sixteen_refusals_fill_the_inbox(&heard);
    CHECK(link_events_audited_deliver(SHORT_GREETING, sizeof(SHORT_GREETING), post_audited, post_refused_audited,
                                      &heard) == 0u,
          "the greeting's codec refuses the wide greeting");
    CHECK(heard.held == 1u && heard.full == 0u, "the seventeenth is held in the latch of its instance");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 0u, "and is no post the inbox refused");

    CHECK(link_events_audited_deliver(GREETING, sizeof(GREETING), post_audited, post_refused_audited, &heard) == 1u,
          "the link reads the greeting");
    CHECK(heard.full == 1u && heard.taken == 16u, "a later event of the instance does not pass the refusal held");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 1u, "and is counted as a post the inbox refused");

    CHECK(link_events_audited_deliver(ONE_BYTE, sizeof(ONE_BYTE), post_audited, post_refused_audited, &heard) == 0u,
          "the framer refuses the one byte");
    CHECK(link_events_audited_deliver(SHORT_LIST, sizeof(SHORT_LIST), post_audited, post_refused_audited, &heard) == 0u,
          "the list's codec refuses the short list");
    CHECK(heard.held == 3u && heard.full == 1u && heard.taken == 16u && heard.unfit == 0u,
          "the two refusals after it are counted into the one held");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 1u, "and neither is a post the inbox refused");
    CHECK(kept_is(sm, NOTHING), "nothing is taken before the step");

    step_until_told(sm);
    CHECK(kept_is(sm, SIXTEEN_THEN_THE_HELD),
          "the machine took the sixteen, then the refusal held, with the count of the two after it");
    CHECK(link_events_auditor_discarded_external_events(sm) == 0u, "a transition took each event");

    CHECK(link_events_audited_deliver(GREETING, sizeof(GREETING), post_audited, post_refused_audited, &heard) == 1u,
          "the link reads the greeting");
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &heard) == 0u,
          "no row holds for the frame");
    CHECK(heard.taken == 18u && heard.held == 3u && heard.full == 1u, "the latch is empty, and the inbox took both");
    step_until_told(sm);
    CHECK(kept_is(sm, AND_WHAT_CAME_NEXT), "each told with no refusal counted into it");
    link_events_auditor_destroy(sm);
}

/* The latch of an entry stands for the instance the entry holds. A refusal of
   an instance the machine has closed that the inbox has no room for takes no
   latch of the instance opened in the entry after it, and is not counted into
   the refusal that one's latch holds: it is the inbox's refusal, which the
   machine would have discarded. */
static void a_refusal_of_a_closed_instance_takes_no_latch_of_the_one_opened_after_it(void) {
    static const kept_t THE_SECOND_S_OWN = {0u, 0u, 17u, 0u, 16u, 0u, 0u, 1u, 0u, 0x11u, 3u, 0u};
    sce_slot_index_t first;
    sce_slot_index_t second = sce_slot_index_none();
    link_events_auditor_t *sm = auditor_with_an_instance(&first);
    heard_t of_closed = hearing(sm, first);
    heard_t of_open;

    CHECK(link_events_auditor_close_link_audited(sm, first, SCE_LINK_HOST_PEER), "the host closes the first instance");
    CHECK(link_events_auditor_open_link_audited(sm, &DATAGRAM, &second) == SCE_LINK_OPENED,
          "and opens another in its entry");
    CHECK(second.slot == first.slot && second.generation != first.generation, "the same entry, at another generation");
    of_open = hearing(sm, second);

    sixteen_refusals_fill_the_inbox(&of_open);
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &of_closed) == 0u,
          "no row holds for the frame");
    CHECK(of_closed.full == 1u && of_closed.held == 0u, "the closed instance's refusal is not held");
    CHECK(link_events_audited_deliver(SHORT_GREETING, sizeof(SHORT_GREETING), post_audited, post_refused_audited,
                                      &of_open) == 0u,
          "the greeting's codec refuses the wide greeting");
    CHECK(of_open.held == 1u, "the open instance's refusal is held in the latch of its entry");
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &of_closed) == 0u,
          "no row holds for the frame");
    CHECK(of_closed.full == 2u && of_closed.held == 0u, "nor is the closed instance's counted into the one held");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 2u, "each is a post the inbox refused");

    step_until_told(sm);
    CHECK(kept_is(sm, THE_SECOND_S_OWN), "the machine is told the open instance's own, with none counted into it");
    CHECK(link_events_auditor_discarded_external_events(sm) == 0u, "and discarded nothing");
    link_events_auditor_destroy(sm);
}

/* A refusal a latch holds for an instance the machine then closes is posted
   as any other and discarded where the machine takes it. One the latch still
   holds when the next instance is opened in the entry is let go there, so the
   machine is told nothing of it as the new instance's. */
static void a_refusal_held_for_a_closed_instance_is_never_told(void) {
    static const kept_t THE_SECOND_S_REFUSAL = {0u, 0u, 1u, 0u, 0u, 0u, 0u, 1u, 0u, 0x11u, 0u, 0u};
    sce_slot_index_t first;
    sce_slot_index_t second = sce_slot_index_none();
    link_events_auditor_t *sm = auditor_with_an_instance(&first);
    heard_t heard = hearing(sm, first);

    sixteen_refusals_fill_the_inbox(&heard);
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &heard) == 0u,
          "no row holds for the frame");
    CHECK(heard.held == 1u, "the seventeenth is held");
    CHECK(link_events_auditor_close_link_audited(sm, first, SCE_LINK_HOST_PEER), "the host closes the instance");
    step_until_told(sm);
    CHECK(kept_is(sm, NOTHING), "the machine is told none of the closed instance's refusals");
    CHECK(link_events_auditor_discarded_external_events(sm) == 17u, "the sixteen and the one held are discarded");
    link_events_auditor_destroy(sm);

    sm = auditor_with_an_instance(&first);
    heard = hearing(sm, first);
    sixteen_refusals_fill_the_inbox(&heard);
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &heard) == 0u,
          "no row holds for the frame");
    CHECK(heard.held == 1u, "the seventeenth is held");
    CHECK(link_events_auditor_close_link_audited(sm, first, SCE_LINK_HOST_PEER), "the host closes the instance");
    CHECK(link_events_auditor_open_link_audited(sm, &DATAGRAM, &second) == SCE_LINK_OPENED,
          "and opens another in its entry before the machine steps");
    CHECK(second.slot == first.slot, "the same entry");
    step_until_told(sm);
    CHECK(kept_is(sm, NOTHING), "the machine is told none of the closed instance's refusals");
    CHECK(link_events_auditor_discarded_external_events(sm) == 16u,
          "the sixteen are discarded, and the one held was let go where the entry was opened again");

    heard = hearing(sm, second);
    CHECK(link_events_audited_deliver(SHORT_GREETING, sizeof(SHORT_GREETING), post_audited, post_refused_audited,
                                      &heard) == 0u,
          "the greeting's codec refuses the wide greeting");
    CHECK(heard.taken == 1u, "the inbox takes the new instance's refusal");
    step_until_told(sm);
    CHECK(kept_is(sm, THE_SECOND_S_REFUSAL), "which the machine is told, with none counted into it");
    link_events_auditor_destroy(sm);
}

/* A refusal of an instance the table no longer holds is discarded where the
   machine takes it, posted before the close or handed on after it. */
static void a_refusal_of_an_instance_the_table_no_longer_holds_is_discarded(void) {
    sce_slot_index_t instance;
    link_events_auditor_t *sm = auditor_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), post_audited, post_refused_audited, &heard) == 0u,
          "no row holds for the frame");
    CHECK(heard.taken == 1u, "the inbox took the refusal");
    CHECK(link_events_auditor_close_link_audited(sm, instance, SCE_LINK_HOST_PEER), "the host closes the instance");
    link_events_auditor_step(sm);
    CHECK(kept_is(sm, NOTHING), "the posted refusal is discarded");
    CHECK(link_events_auditor_discarded_external_events(sm) == 1u, "and counted");

    /* Under the drive, after the close. */
    CHECK(link_events_audited_deliver(NO_ROW, sizeof(NO_ROW), receive_audited, refused_audited, &heard) == 0u,
          "no row holds for the frame");
    CHECK(kept_is(sm, NOTHING), "a refusal handed on after the close is discarded too");
    CHECK(link_events_auditor_discarded_external_events(sm) == 2u, "and counted");
    link_events_auditor_destroy(sm);
}

/* A refusal the record does not hold is no refusal of the link: one whose path
   the link does not declare, and none at all. The drive processes nothing of
   it and the post takes no slot for it, and neither counts it as a post the
   inbox refused. */
static void a_refusal_of_no_path_of_the_link_is_refused_before_a_record_is_made(void) {
    sce_slot_index_t instance;
    link_events_auditor_t *sm = auditor_with_an_instance(&instance);
    link_events_audited_refusal_t refusal;
    memset(&refusal, 0, sizeof(refusal));
    refusal.path = (link_events_audited_refusal_path_t)(LINK_EVENTS_AUDITED_REFUSAL_PATH_NO_ROW + 1);
    refusal.reason = LINK_EVENTS_AUDITED_REFUSAL_REASON_UNMATCHED;

    CHECK(!link_events_auditor_refused_audited(sm, instance, &refusal), "the drive processes nothing of it");
    CHECK(link_events_auditor_post_refused_audited(sm, instance, &refusal) == SCE_LINK_POST_UNFIT,
          "the post answers that no record holds it");
    CHECK(!link_events_auditor_refused_audited(sm, instance, NULL), "nor of no refusal");
    CHECK(link_events_auditor_post_refused_audited(sm, instance, NULL) == SCE_LINK_POST_UNFIT,
          "which no record holds either");
    CHECK(link_events_auditor_refused_inbox_posts(sm) == 0u, "none of which is a refusal of the inbox");

    link_events_auditor_step(sm);
    CHECK(kept_is(sm, NOTHING), "the machine was told no refusal");
    CHECK(link_events_auditor_discarded_external_events(sm) == 0u, "and discarded none");

    /* A codec's refusal outside the vocabulary a decode answers is the reason
       `other`, which no transition of the machine names: the last takes it. */
    refusal.path = LINK_EVENTS_AUDITED_REFUSAL_PATH_LINK_EVENTS_GREETING;
    refusal.reason = LINK_EVENTS_AUDITED_REFUSAL_REASON_CODEC;
    refusal.status = SCE_FORGE_CODEC_OK;
    CHECK(link_events_auditor_refused_audited(sm, instance, &refusal), "a refusal of a path of the link is processed");
    CHECK(link_events_auditor_get_others(sm) == 1u && link_events_auditor_get_refusals(sm) == 1u,
          "a greeting's refusal with no header is taken by the last transition");
    link_events_auditor_destroy(sm);
}

int main(void) {
    a_machine_under_the_drive_is_told_each_refusal_in_the_link_s_call();
    a_machine_off_the_drive_takes_each_posted_refusal_at_its_next_step();
    a_refusal_the_inbox_has_no_room_for_is_held_and_told_with_those_after_it();
    a_refusal_of_a_closed_instance_takes_no_latch_of_the_one_opened_after_it();
    a_refusal_held_for_a_closed_instance_is_never_told();
    a_refusal_of_an_instance_the_table_no_longer_holds_is_discarded();
    a_refusal_of_no_path_of_the_link_is_refused_before_a_record_is_made();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine is told what its link refused: every check passed\n");
    return 0;
}
