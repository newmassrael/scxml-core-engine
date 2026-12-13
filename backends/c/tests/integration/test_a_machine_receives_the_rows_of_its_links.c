// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine receives the events the rows of the links it imports raise
// (docs/adr/0111, D2, as amended 2026-12-08), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_events.rs`).
//
// `link_events_sessions` imports the link `link_events_session`, whose rows
// carry a greeting, an item of a list and the framer's own value, and
// `link_events_notes` the link `link_events_noted`, whose row carries a text and
// a byte string. The host here hands each link one whole frame at a time
// (`<link>_deliver`), and the link hands each event a row raises to the machine:
// under the drive through `<machine>_receive_<link>`, which processes the event
// within the call, its record made in the machine's own storage and lent; off
// it through `<machine>_post_<link>`, which makes the record in the slot of the
// machine's inbox, for the machine to take at its next step. A byte string a
// row carries as a field of its own is lent and not copied by its record:
// under the drive the record views the bytes the link decoded, and holds no
// view of them once the call returns; a post keeps the bytes themselves in the
// slot of the inbox beside the record (docs/adr/0086, section 8, item 8), and
// the machine aims the record's view at them where it takes the event, so a
// byte string that holds a NUL is taken whole. An event of an
// instance the link's table no longer holds is discarded where the machine
// takes it. A post the inbox has no room for answers so and is counted, and a
// value no record holds, a text with a NUL in it, is refused before a slot is
// taken, by the drive and by the post alike. A save leaves out an event of a
// row the machine has not taken (docs/adr/0086, section 8, item 8): its record
// names an instance by a handle, and no restore reopens an instance.
//
// `link_events_reader` imports the stream link `link_events_stream`, whose
// message is decoded by a codec that lends its byte string (docs/adr/0111,
// amendment of 2026-12-08): the link hands the message on with its body a view
// of the frame where it received it, and the machine's record views the same
// bytes under the drive. The link has no receive pool, so a post keeps the body
// in the slot of the inbox, as it keeps any byte string a record lends.
//
// Fixtures: tests/forge/conformance/link_events/link_events_sessions.scxml,
// link_events_notes.scxml and link_events_reader.scxml, generated at build time by
// `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the links they import and the
// codecs those read, generated as one set, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_notes_sm.h"
#include "link_events_reader_sm.h"
#include "link_events_sessions_saved.h"
#include "link_events_sessions_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The wall-clock moment a machine is saved at. */
#define WALL_MS INT64_C(1700000000000)

/* The facts of an instance of either link as its host opens it: a datagram
   link. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The facts of an instance of the stream link as its host opens it. */
static const sce_link_opened_t STREAM = {64u, 60u, true, true};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machines, in static storage, since each holds its inbox. */
static link_events_sessions_t sessions;
static link_events_notes_t notes;
static link_events_reader_t reader;

/* A narrow greeting, a wide one and a list of two items. */
static const uint8_t NARROW[] = {0x01, 0x01, 0x00, 0x2A};
static const uint8_t WIDE[] = {0x11, 0x03, 0x00, 0x2B, 0x34, 0x12};
static const uint8_t ITEMS[] = {0x03, 0x05, 0x00, 0x02, 0x01, 0x00, 0x02, 0x00};

/* What `link_events_sessions` keeps of what it heard, as its outputs say it. */
typedef struct {
    uint32_t greetings;
    uint8_t greeter;
    uint32_t wide;
    uint16_t version;
    uint32_t items;
    uint16_t last_seq;
    uint32_t frames;
    uint8_t last_msg;
} kept_t;

static kept_t kept(const link_events_sessions_t *sm) {
    kept_t now;
    now.greetings = link_events_sessions_get_greetings(sm);
    now.greeter = link_events_sessions_get_greeter(sm);
    now.wide = link_events_sessions_get_wide(sm);
    now.version = link_events_sessions_get_version(sm);
    now.items = link_events_sessions_get_items(sm);
    now.last_seq = link_events_sessions_get_last_seq(sm);
    now.frames = link_events_sessions_get_frames(sm);
    now.last_msg = link_events_sessions_get_last_msg(sm);
    return now;
}

static bool kept_is(const link_events_sessions_t *sm, kept_t want) {
    const kept_t now = kept(sm);
    return now.greetings == want.greetings && now.greeter == want.greeter && now.wide == want.wide &&
           now.version == want.version && now.items == want.items && now.last_seq == want.last_seq &&
           now.frames == want.frames && now.last_msg == want.last_msg;
}

/* A machine that heard nothing. */
static const kept_t NOTHING = {0u, 0u, 0u, 0u, 0u, 0u, 0u, 0u};

/* What the machine hears of the three frames: two greetings, the wide one with
   its version, two items each behind a header of message id 3, and every
   frame. */
static const kept_t THREE_FRAMES = {2u, 0x2Bu, 1u, 0x1234u, 2u, 2u, 3u, 0x03u};

/* What a link's rows were handed to: the machine and the handle of the
   instance, and what the machine answered each event. */
typedef struct {
    link_events_sessions_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned refused;
    bool first_seen;
    uint32_t greetings_after_first;
} heard_t;

static heard_t hearing(link_events_sessions_t *sm, sce_slot_index_t instance) {
    heard_t heard;
    memset(&heard, 0, sizeof(heard));
    heard.sm = sm;
    heard.instance = instance;
    return heard;
}

/* Under the drive: the event is processed within the call. */
static void receive_session(void *ctx, const link_events_session_received_t *received,
                            const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    if (link_events_sessions_receive_session(heard->sm, heard->instance, received, header)) {
        ++heard->processed;
    } else {
        ++heard->unprocessed;
    }
    if (!heard->first_seen) {
        heard->first_seen = true;
        heard->greetings_after_first = link_events_sessions_get_greetings(heard->sm);
    }
}

/* Off the drive: the event is posted with its record. */
static void post_session(void *ctx, const link_events_session_received_t *received, const link_events_frame_t *header) {
    heard_t *heard = (heard_t *)ctx;
    switch (link_events_sessions_post_session(heard->sm, heard->instance, received, header)) {
    case SCE_LINK_POST_TAKEN:
        ++heard->taken;
        break;
    case SCE_LINK_POST_FULL:
        ++heard->full;
        break;
    default:
        ++heard->unfit;
        break;
    }
}

static void refused_session(void *ctx, const link_events_session_refusal_t *refusal) {
    (void)refusal;
    ++((heard_t *)ctx)->refused;
}

/* Hand the link the three frames, each event of theirs to `inject`; how many
   events the link raised. */
static size_t three_frames(link_events_session_inject_fn inject, heard_t *heard) {
    size_t raised = 0u;
    raised += link_events_session_deliver(NARROW, sizeof(NARROW), inject, refused_session, heard);
    raised += link_events_session_deliver(WIDE, sizeof(WIDE), inject, refused_session, heard);
    raised += link_events_session_deliver(ITEMS, sizeof(ITEMS), inject, refused_session, heard);
    return raised;
}

/* The machine `link_events_sessions`, started, with the handle of an instance
   of the link it imports, which its host opened, in `*instance`. */
static link_events_sessions_t *sessions_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    REQUIRE_STARTED(link_events_sessions_init(&sessions), LINK_EVENTS_SESSIONS_START_OK);
    link_events_sessions_run(&sessions);
    *instance = sce_slot_index_none();
    CHECK(link_events_sessions_open_link_session(&sessions, &DATAGRAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &sessions;
}

/* Under the drive, each event a row raises is processed within the link's
   call, its record lent to the machine: a guard reads a greeting's optional
   version and an item's header, and the content reads the value's fields and
   the handle. */
static void a_machine_under_the_drive_processes_each_row_s_event_in_the_link_s_call(void) {
    sce_slot_index_t instance;
    link_events_sessions_t *sm = sessions_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(three_frames(receive_session, &heard) == 7u, "two greetings, two items, and the frame of each of the three");
    CHECK(heard.processed == 7u && heard.unprocessed == 0u, "the machine processed each");
    CHECK(heard.refused == 0u, "every frame holds a row");
    CHECK(heard.greetings_after_first == 1u, "the first event was processed before the link handed on the next");
    CHECK(kept_is(sm, THREE_FRAMES), "what the machine keeps of the three frames");
    CHECK(link_events_sessions_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_sessions_destroy(sm);
}

/* Off the drive, each event is posted with its record into the machine's
   inbox, and the machine takes them at its next step, in the order the link
   raised them. */
static void a_machine_off_the_drive_takes_each_posted_row_s_event_at_its_next_step(void) {
    sce_slot_index_t instance;
    link_events_sessions_t *sm = sessions_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    CHECK(three_frames(post_session, &heard) == 7u, "the link raised seven events");
    CHECK(heard.taken == 7u && heard.full == 0u && heard.unfit == 0u, "the inbox took each");
    CHECK(kept_is(sm, NOTHING), "nothing is taken before the step");

    link_events_sessions_step(sm);
    CHECK(kept_is(sm, THREE_FRAMES), "the step took the seven, in the order they were raised");
    CHECK(link_events_sessions_refused_inbox_posts(sm) == 0u, "the inbox refused none");
    CHECK(link_events_sessions_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_sessions_destroy(sm);
}

/* An inbox of sixteen takes sixteen posts and answers the rest that it is
   full, counting each; the machine takes what was posted and nothing of what
   was not. */
static void a_post_the_inbox_has_no_room_for_answers_full_and_is_counted(void) {
    /* Two rounds of the three frames, then the greeting and the frame of a
       narrow one: the sixteen the inbox took. */
    static const kept_t SIXTEEN = {5u, 0x2Au, 2u, 0x1234u, 4u, 2u, 7u, 0x01u};
    sce_slot_index_t instance;
    link_events_sessions_t *sm = sessions_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    size_t raised = 0u;

    raised += three_frames(post_session, &heard);
    raised += three_frames(post_session, &heard);
    raised += three_frames(post_session, &heard);
    CHECK(raised == 21u, "three rounds of seven events");
    CHECK(heard.taken == 16u && heard.full == 5u && heard.unfit == 0u,
          "the inbox took its sixteen and answered the other five that it is full");
    CHECK(link_events_sessions_refused_inbox_posts(sm) == 5u, "each post it had no room for is counted");

    link_events_sessions_step(sm);
    CHECK(kept_is(sm, SIXTEEN), "the machine took the sixteen and no more");

    heard = hearing(sm, instance);
    CHECK(link_events_session_deliver(NARROW, sizeof(NARROW), post_session, refused_session, &heard) == 2u,
          "a greeting and its frame");
    CHECK(heard.taken == 2u && heard.full == 0u, "a drained inbox takes a post again");
    link_events_sessions_destroy(sm);
}

/* An event of an instance the table no longer holds is discarded where the
   machine takes it, posted before the close or handed on after it, and an
   instance opened again in the freed entry is a new one, whose events are
   taken. */
static void an_event_of_an_instance_the_table_no_longer_holds_is_discarded(void) {
    static const kept_t ONE_GREETING = {1u, 0x2Au, 0u, 0u, 0u, 0u, 1u, 0x01u};
    sce_slot_index_t instance;
    sce_slot_index_t again = sce_slot_index_none();
    link_events_sessions_t *sm = sessions_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);

    /* A narrow greeting and its frame, posted, then the instance closed. */
    CHECK(link_events_session_deliver(NARROW, sizeof(NARROW), post_session, refused_session, &heard) == 2u,
          "a greeting and its frame");
    CHECK(heard.taken == 2u, "the inbox took both");
    CHECK(link_events_sessions_close_link_session(sm, instance, SCE_LINK_HOST_PEER), "the host closes the instance");
    link_events_sessions_step(sm);
    CHECK(kept_is(sm, NOTHING), "the posted greeting and frame are discarded");
    CHECK(link_events_sessions_discarded_external_events(sm) == 2u, "and counted");

    /* Under the drive, after the close. */
    CHECK(link_events_session_deliver(NARROW, sizeof(NARROW), receive_session, refused_session, &heard) == 2u,
          "a greeting and its frame");
    CHECK(kept_is(sm, NOTHING), "an event handed on after the close is discarded too");
    CHECK(link_events_sessions_discarded_external_events(sm) == 4u, "and counted");

    /* The entry opened again names a new instance. */
    CHECK(link_events_sessions_open_link_session(sm, &DATAGRAM, &again) == SCE_LINK_OPENED,
          "the freed entry holds a new instance");
    CHECK(again.slot == instance.slot && again.generation != instance.generation, "the stale handle names no instance");
    heard = hearing(sm, again);
    CHECK(link_events_session_deliver(NARROW, sizeof(NARROW), receive_session, refused_session, &heard) == 2u,
          "a greeting and its frame");
    CHECK(kept_is(sm, ONE_GREETING), "the events of the new instance are taken");
    CHECK(link_events_sessions_discarded_external_events(sm) == 4u, "and none of them discarded");
    link_events_sessions_destroy(sm);
}

/* docs/adr/0086, section 8, item 8: a save leaves out an entry that holds the
   record of a row. The record names the instance it came from by a handle and
   a restore closes every instance, so a restored machine could only discard
   the event. An event no link raised, queued behind it, is saved as ever, and
   the machine that saved still takes the row. */
static void a_save_leaves_out_a_row_s_event_the_machine_has_not_taken(void) {
    static const kept_t THE_GREETING = {1u, 0x2Au, 0u, 0u, 0u, 0u, 0u, 0u};
    static const kept_t AND_ITS_FRAME = {1u, 0x2Au, 0u, 0u, 0u, 0u, 1u, 0x01u};
    static char text[16384];
    sce_slot_index_t instance;
    link_events_sessions_t *sm = sessions_with_an_instance(&instance);
    heard_t heard = hearing(sm, instance);
    link_events_sessions_event_with_meta_t stop;
    sce_saved_error_t err;
    size_t len = 0u;

    /* A greeting and its frame, posted, and a call that takes one event: the
       frame waits on the machine's queue, and the host's `stop` behind it. */
    CHECK(link_events_session_deliver(NARROW, sizeof(NARROW), post_session, refused_session, &heard) == 2u,
          "a greeting and its frame");
    CHECK(heard.taken == 2u, "the inbox took both");
    CHECK(link_events_sessions_set_max_external_events_per_call(sm, 1u), "a call takes one event");
    link_events_sessions_step(sm);
    CHECK(kept_is(sm, THE_GREETING), "the step took the greeting and left its frame queued");
    memset(&stop, 0, sizeof(stop));
    stop.event = LINK_EVENTS_SESSIONS_EVENT_STOP;
    link_events_sessions_raise_external(sm, &stop);

    memset(&err, 0, sizeof(err));
    CHECK(link_events_sessions_save(sm, WALL_MS, text, sizeof(text), &len, &err), err.message);
    CHECK(strstr(text, "\"external\":[{\"name\":\"stop\",") != NULL, "the save holds the host's event, first");
    CHECK(strstr(text, "\"name\":\"session.") == NULL, "and no event of a row");

    link_events_sessions_step(sm);
    CHECK(kept_is(sm, AND_ITS_FRAME), "the machine that saved still takes the frame");
    link_events_sessions_destroy(sm);
}

/* What the rows of `link_events_noted` were handed to. */
typedef struct {
    link_events_notes_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned refused;
} noted_t;

static noted_t noting(link_events_notes_t *sm, sce_slot_index_t instance) {
    noted_t noted;
    memset(&noted, 0, sizeof(noted));
    noted.sm = sm;
    noted.instance = instance;
    return noted;
}

static void receive_noted(void *ctx, const link_events_noted_received_t *received, const link_events_frame_t *header) {
    noted_t *noted = (noted_t *)ctx;
    if (link_events_notes_receive_noted(noted->sm, noted->instance, received, header)) {
        ++noted->processed;
    } else {
        ++noted->unprocessed;
    }
}

static void post_noted(void *ctx, const link_events_noted_received_t *received, const link_events_frame_t *header) {
    noted_t *noted = (noted_t *)ctx;
    switch (link_events_notes_post_noted(noted->sm, noted->instance, received, header)) {
    case SCE_LINK_POST_TAKEN:
        ++noted->taken;
        break;
    case SCE_LINK_POST_FULL:
        ++noted->full;
        break;
    default:
        ++noted->unfit;
        break;
    }
}

static void refused_noted(void *ctx, const link_events_noted_refusal_t *refusal) {
    (void)refusal;
    ++((noted_t *)ctx)->refused;
}

/* A frame of message id 1 that carries the note of the three bytes `name`
   with the tag of the two bytes `tag`, written into `frame` of nine bytes. */
static void note(uint8_t frame[9], const char name[3], uint8_t tag0, uint8_t tag1) {
    frame[0] = 0x01;
    frame[1] = 0x06;
    frame[2] = 0x00;
    frame[3] = 0x03;
    memcpy(&frame[4], name, 3u);
    frame[7] = tag0;
    frame[8] = tag1;
}

/* Hand the link a note the machine's guard takes, then one it does not, each
   event of theirs to `inject`; how many events the link raised. */
static size_t two_notes(link_events_noted_inject_fn inject, noted_t *noted) {
    uint8_t frame[9];
    size_t raised = 0u;
    note(frame, "ada", 0xAB, 0xCD);
    raised += link_events_noted_deliver(frame, sizeof(frame), inject, refused_noted, noted);
    /* The second note is decoded where the first was. */
    note(frame, "bob", 0x01, 0x02);
    raised += link_events_noted_deliver(frame, sizeof(frame), inject, refused_noted, noted);
    return raised;
}

/* The machine `link_events_notes`, started, with the handle of an instance of
   the link it imports, which its host opened, in `*instance`. */
static link_events_notes_t *notes_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    REQUIRE_STARTED(link_events_notes_init(&notes), LINK_EVENTS_NOTES_START_OK);
    link_events_notes_run(&notes);
    *instance = sce_slot_index_none();
    CHECK(link_events_notes_open_link_noted(&notes, &DATAGRAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &notes;
}

/* What `link_events_notes` keeps of the two notes: the name and the tag of the
   first, which its guard took, though the second was decoded after it. */
static void holds_the_first_note(const link_events_notes_t *sm) {
    CHECK(link_events_notes_get_named(sm) == 1u && link_events_notes_get_others(sm) == 1u,
          "the guard took the first note and not the second");
    CHECK(strcmp(link_events_notes_get_who(sm), "ada") == 0, "the name of the first note, ended in a NUL");
    CHECK(link_events_notes_get_tag(sm).len == 2u && link_events_notes_get_tag(sm).data[0] == 0xABu &&
              link_events_notes_get_tag(sm).data[1] == 0xCDu,
          "the tag of the first note");
}

/* Under the drive, a row's text is copied into the record the machine lends
   the event, and its byte string is lent as a view of the bytes the link
   decoded: a guard reads the name as a text that ends in a NUL, which the
   codec's does not, and the content keeps the name and the tag in variables of
   their own, which the note decoded after it leaves as they were. The record
   is unmade when the call returns, so the machine holds no view of bytes that
   are the link's again. */
static void a_machine_under_the_drive_reads_a_row_s_text_and_keeps_a_copy(void) {
    sce_slot_index_t instance;
    link_events_notes_t *sm = notes_with_an_instance(&instance);
    noted_t noted = noting(sm, instance);

    CHECK(two_notes(receive_noted, &noted) == 2u, "one note of each frame");
    CHECK(noted.processed == 2u && noted.unprocessed == 0u && noted.refused == 0u, "the machine processed each");
    holds_the_first_note(sm);
    CHECK(link_events_notes_discarded_external_events(sm) == 0u, "a transition took each note");
    CHECK(sm->received.noted_note.tag.data == NULL && sm->received.noted_note.tag.len == 0u,
          "no view of the link's bytes outlives the call that lent them");
    link_events_notes_destroy(sm);
}

/* Off the drive, the bytes a row's record views are the link's again before the
   machine takes the event, so the post keeps them in the slot of the inbox
   beside the record, which holds the text itself, and the machine aims the
   record's view at the bytes it holds at its step: the tag of the first note
   is the first note's, though the second was decoded where the first was
   before either was taken. */
static void a_machine_off_the_drive_reads_a_posted_row_s_text_alike(void) {
    sce_slot_index_t instance;
    link_events_notes_t *sm = notes_with_an_instance(&instance);
    noted_t noted = noting(sm, instance);

    CHECK(two_notes(post_noted, &noted) == 2u, "one note of each frame");
    CHECK(noted.taken == 2u && noted.full == 0u && noted.unfit == 0u, "the inbox took each");
    CHECK(link_events_notes_get_named(sm) == 0u && link_events_notes_get_others(sm) == 0u,
          "nothing is taken before the step");
    link_events_notes_step(sm);
    holds_the_first_note(sm);
    link_events_notes_destroy(sm);
}

/* A byte string may hold a NUL, so each holder of a posted row counts the bytes
   it keeps by the record, never as a text: a tag whose first byte is zero
   reaches the machine whole, after the frame it was decoded from is written
   over. */
static void a_posted_byte_string_that_holds_a_nul_is_kept_whole(void) {
    uint8_t frame[9];
    sce_slot_index_t instance;
    link_events_notes_t *sm = notes_with_an_instance(&instance);
    noted_t noted = noting(sm, instance);
    note(frame, "ada", 0x00, 0xCD);

    CHECK(link_events_noted_deliver(frame, sizeof(frame), post_noted, refused_noted, &noted) == 1u,
          "the codec decodes the note");
    CHECK(noted.taken == 1u && noted.full == 0u && noted.unfit == 0u, "the inbox took it");
    memset(frame, 0xEE, sizeof(frame));
    link_events_notes_step(sm);
    CHECK(link_events_notes_get_named(sm) == 1u && link_events_notes_get_others(sm) == 0u, "the guard took the note");
    CHECK(link_events_notes_get_tag(sm).len == 2u && link_events_notes_get_tag(sm).data[0] == 0x00u &&
              link_events_notes_get_tag(sm).data[1] == 0xCDu,
          "the tag: its zero byte and the byte after it");
    CHECK(link_events_notes_discarded_external_events(sm) == 0u, "and nothing was discarded");
    link_events_notes_destroy(sm);
}

/* A text that holds a NUL fits no text a C machine reads, which ends in one:
   the drive processes nothing of it and the post takes no slot for it, and
   neither counts it as a post the inbox refused. */
static void a_text_that_holds_a_nul_is_refused_before_a_record_is_made(void) {
    static const char WITH_A_NUL[3] = {'a', '\0', 'a'};
    uint8_t frame[9];
    sce_slot_index_t instance;
    link_events_notes_t *sm = notes_with_an_instance(&instance);
    noted_t noted = noting(sm, instance);
    note(frame, WITH_A_NUL, 0xAB, 0xCD);

    CHECK(link_events_noted_deliver(frame, sizeof(frame), receive_noted, refused_noted, &noted) == 1u,
          "the codec decodes the note, whose name is three bytes");
    CHECK(noted.processed == 0u && noted.unprocessed == 1u, "the drive processes nothing of it");

    CHECK(link_events_noted_deliver(frame, sizeof(frame), post_noted, refused_noted, &noted) == 1u,
          "the codec decodes it again");
    CHECK(noted.unfit == 1u && noted.taken == 0u && noted.full == 0u, "the post answers that no record holds it");
    CHECK(link_events_notes_refused_inbox_posts(sm) == 0u, "which is no refusal of the inbox");

    link_events_notes_step(sm);
    CHECK(link_events_notes_get_named(sm) == 0u && link_events_notes_get_others(sm) == 0u,
          "the machine was handed no note");
    CHECK(link_events_notes_discarded_external_events(sm) == 0u, "and discarded none");
    link_events_notes_destroy(sm);
}

/* What the rows of `link_events_stream` were handed to. `frame` is where the
   frame being delivered lies, and `viewed` how many messages the link handed on
   with a body that is a view of it, behind its header and its address. */
typedef struct {
    link_events_reader_t *sm;
    sce_slot_index_t instance;
    const uint8_t *frame;
    unsigned viewed;
    unsigned processed;
    unsigned unprocessed;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned refused;
} reading_t;

static reading_t reading_of(link_events_reader_t *sm, sce_slot_index_t instance, const uint8_t *frame) {
    reading_t reading;
    memset(&reading, 0, sizeof(reading));
    reading.sm = sm;
    reading.instance = instance;
    reading.frame = frame;
    return reading;
}

/* Count a message whose body the link lent where the frame lies. */
static void viewed_in_the_frame(reading_t *reading, const link_events_stream_received_t *received) {
    if (received->event == LINK_EVENTS_STREAM_INBOUND_STREAM_MESSAGE &&
        received->value.ev_stream_message->body.data == reading->frame + 10) {
        ++reading->viewed;
    }
}

static void receive_stream(void *ctx, const link_events_stream_received_t *received,
                           const stream_header_frame_t *header) {
    reading_t *reading = (reading_t *)ctx;
    viewed_in_the_frame(reading, received);
    if (link_events_reader_receive_stream(reading->sm, reading->instance, received, header)) {
        ++reading->processed;
    } else {
        ++reading->unprocessed;
    }
}

static void post_stream(void *ctx, const link_events_stream_received_t *received, const stream_header_frame_t *header) {
    reading_t *reading = (reading_t *)ctx;
    viewed_in_the_frame(reading, received);
    switch (link_events_reader_post_stream(reading->sm, reading->instance, received, header)) {
    case SCE_LINK_POST_TAKEN:
        ++reading->taken;
        break;
    case SCE_LINK_POST_FULL:
        ++reading->full;
        break;
    default:
        ++reading->unfit;
        break;
    }
}

static void refused_stream(void *ctx, const link_events_stream_refusal_t *refusal) {
    (void)refusal;
    ++((reading_t *)ctx)->refused;
}

/* A frame of the stream's protocol into `frame` of thirteen bytes: the eight
   bytes of its header, of payload type 2 and a payload of five bytes, then the
   message's address and the three bytes of `body`. */
static void message_frame(uint8_t frame[13], uint16_t address, const uint8_t body[3]) {
    static const uint8_t HEADER[8] = {0x5A, 0xA5, 0x00, 0x02, 0x00, 0x00, 0x00, 0x05};
    memcpy(frame, HEADER, sizeof(HEADER));
    frame[8] = (uint8_t)(address >> 8);
    frame[9] = (uint8_t)(address & 0xFFu);
    memcpy(&frame[10], body, 3u);
}

/* A body with a zero byte in it, which a holder that counted it as a text
   would cut short. */
static const uint8_t BODY[3] = {0xAA, 0x00, 0xCC};

/* The machine `link_events_reader`, started, with the handle of an instance of
   the link it imports, which its host opened, in `*instance`. */
static link_events_reader_t *reader_with_an_instance(sce_slot_index_t *instance) {
    memset(reports, 0, sizeof(reports));
    REQUIRE_STARTED(link_events_reader_init(&reader), LINK_EVENTS_READER_START_OK);
    link_events_reader_run(&reader);
    *instance = sce_slot_index_none();
    CHECK(link_events_reader_open_link_stream(&reader, &STREAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &reader;
}

/* What `link_events_reader` keeps of the one message: its address, and a copy
   of its body, whole. */
static void holds_the_message(const link_events_reader_t *sm) {
    CHECK(link_events_reader_get_messages(sm) == 1u && link_events_reader_get_address(sm) == 0x0123u,
          "the machine took the message and its address");
    CHECK(link_events_reader_get_body(sm).len == 3u &&
              memcmp(link_events_reader_get_body(sm).data, BODY, sizeof(BODY)) == 0,
          "and its body, the zero byte and the byte after it");
}

/* Under the drive, the body of a message reaches the machine as the view the
   link's decode aimed at the frame: the link copies no byte of it, and the
   record the machine lends the event views the same bytes, of which the content
   keeps a copy in a variable of its own. The record is unmade when the call
   returns, so the machine holds no view of bytes that are the link's again. A
   keepalive, which carries the framer's own value, is taken as any other
   event. */
static void a_machine_under_the_drive_reads_a_body_the_link_lent_where_the_frame_lies(void) {
    static const uint8_t KEEPALIVE[8] = {0x5A, 0xA5, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00};
    uint8_t frame[13];
    sce_slot_index_t instance;
    link_events_reader_t *sm = reader_with_an_instance(&instance);
    reading_t reading = reading_of(sm, instance, frame);
    message_frame(frame, 0x0123u, BODY);

    CHECK(link_events_stream_deliver(frame, sizeof(frame), receive_stream, refused_stream, &reading) == 1u,
          "the frame raises its message");
    CHECK(reading.viewed == 1u, "whose body the link lent where the frame lies, behind the header and the address");
    CHECK(reading.processed == 1u && reading.unprocessed == 0u && reading.refused == 0u, "the machine processed it");
    holds_the_message(sm);
    CHECK(sm->received.stream_message.body.data == NULL && sm->received.stream_message.body.len == 0u,
          "no view of the frame outlives the call that lent it");
    memset(frame, 0xEE, sizeof(frame));
    holds_the_message(sm);

    CHECK(link_events_stream_deliver(KEEPALIVE, sizeof(KEEPALIVE), receive_stream, refused_stream, &reading) == 1u,
          "a keepalive raises its event");
    CHECK(reading.processed == 2u && link_events_reader_get_keepalives(sm) == 1u, "which the machine counted");
    CHECK(link_events_reader_discarded_external_events(sm) == 0u, "a transition took each event");
    link_events_reader_destroy(sm);
}

/* Off the drive, the frame is the link's again before the machine takes the
   event, and the link has no receive pool whose slot a post could hold: the
   post keeps the bytes the view names in the slot of the inbox beside the
   record, and the machine aims the record's view at them at its step. The
   body reaches the machine whole though the frame was written over before the
   step. */
static void a_machine_off_the_drive_keeps_a_lent_body_in_the_slot_of_its_inbox(void) {
    uint8_t frame[13];
    sce_slot_index_t instance;
    link_events_reader_t *sm = reader_with_an_instance(&instance);
    reading_t reading = reading_of(sm, instance, frame);
    message_frame(frame, 0x0123u, BODY);

    CHECK(link_events_stream_deliver(frame, sizeof(frame), post_stream, refused_stream, &reading) == 1u,
          "the frame raises its message");
    CHECK(reading.viewed == 1u, "whose body the link lent where the frame lies");
    CHECK(reading.taken == 1u && reading.full == 0u && reading.unfit == 0u, "the inbox took it");
    CHECK(link_events_reader_get_messages(sm) == 0u, "nothing is taken before the step");
    memset(frame, 0xEE, sizeof(frame));
    link_events_reader_step(sm);
    holds_the_message(sm);
    CHECK(link_events_reader_discarded_external_events(sm) == 0u, "and nothing was discarded");
    link_events_reader_destroy(sm);
}

int main(void) {
    a_machine_under_the_drive_processes_each_row_s_event_in_the_link_s_call();
    a_machine_off_the_drive_takes_each_posted_row_s_event_at_its_next_step();
    a_post_the_inbox_has_no_room_for_answers_full_and_is_counted();
    an_event_of_an_instance_the_table_no_longer_holds_is_discarded();
    a_save_leaves_out_a_row_s_event_the_machine_has_not_taken();
    a_machine_under_the_drive_reads_a_row_s_text_and_keeps_a_copy();
    a_machine_off_the_drive_reads_a_posted_row_s_text_alike();
    a_posted_byte_string_that_holds_a_nul_is_kept_whole();
    a_text_that_holds_a_nul_is_refused_before_a_record_is_made();
    a_machine_under_the_drive_reads_a_body_the_link_lent_where_the_frame_lies();
    a_machine_off_the_drive_keeps_a_lent_body_in_the_slot_of_its_inbox();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a machine receives the rows of its links: every check passed\n");
    return 0;
}
