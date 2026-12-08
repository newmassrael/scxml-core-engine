// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine hands its host what a row of the link it imports carries
// (docs/adr/0124, amendment of 2026-12-08, "a host action's argument reads the
// record its event carries"), as the Rust machine does
// (`backends/rust/forge-conformance/tests/forge_link_events.rs`).
//
// `link_events_relay` imports the link `link_events_session` and calls `heard`
// with an item's sequence number and the message id of the frame the item came
// in, a field of the framer's view the row's record holds as `header`.
// `link_events_teller` imports `link_events_noted` and calls `told` with a
// note's name and tag and the two values of the handle the note came in on. A
// text is handed as a `const char *` into the record the machine was lent for
// the event (`sm->event_data`), and a byte string as the pointer and the
// length of the view that record holds: of the bytes the note was decoded in
// under the drive, and of a buffer of the machine's own off it
// (docs/adr/0111, amendment of 2026-12-08, "a C11 machine is lent a row's byte
// string"). Each is the caller's for the call and no longer: the host here
// copies what it keeps before it returns, and the note read after it leaves
// that copy as it was.
//
// Fixtures: tests/forge/conformance/link_events/link_events_relay.scxml and
// link_events_teller.scxml, generated at build time by
// `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the links they import and the
// codecs those read, with an inbox of sixteen inputs.

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_relay_sm.h"
#include "link_events_teller_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of either link as its host opens it: a datagram
   link. */
static const sce_link_opened_t DATAGRAM = {64u, 60u, false, false};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machines, in static storage, since each holds its inbox. */
static link_events_relay_t relay;
static link_events_teller_t teller;

/* What the host of `link_events_relay` was handed, call by call. */
typedef struct {
    uint16_t seq[4];
    uint8_t msg_id[4];
    unsigned count;
} heard_calls_t;

static void on_heard(void *user_data, uint16_t seq, uint8_t msg_id) {
    heard_calls_t *calls = (heard_calls_t *)user_data;
    if (calls->count < 4u) {
        calls->seq[calls->count] = seq;
        calls->msg_id[calls->count] = msg_id;
    }
    ++calls->count;
}

/* What the rows of `link_events_session` were handed to. */
typedef struct {
    link_events_relay_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned refused;
} relayed_t;

static void receive_session(void *ctx, const link_events_session_received_t *received,
                            const link_events_frame_t *header) {
    relayed_t *relayed = (relayed_t *)ctx;
    if (link_events_relay_receive_session(relayed->sm, relayed->instance, received, header)) {
        ++relayed->processed;
    }
}

static void refused_session(void *ctx, const link_events_session_refusal_t *refusal) {
    (void)refusal;
    ++((relayed_t *)ctx)->refused;
}

/* A host action's argument reads the record of the row its transition is on:
   of a greeting and a list of two items the machine's one transition takes the
   two items, and its host is handed each item's sequence number and the message
   id of the frame that carried it. The machine states a duty and this host
   records, so it says it simulates and is started as one, by name
   (docs/adr/0038). */
static void a_host_is_handed_a_row_s_number_and_a_field_of_its_header(void) {
    static const uint8_t NARROW[] = {0x01, 0x01, 0x00, 0x2A};
    static const uint8_t ITEMS[] = {0x03, 0x05, 0x00, 0x02, 0x01, 0x00, 0x02, 0x00};
    heard_calls_t calls;
    link_events_relay_actions_t host;
    relayed_t relayed;
    size_t raised = 0u;
    memset(&calls, 0, sizeof(calls));
    memset(&host, 0, sizeof(host));
    memset(&relayed, 0, sizeof(relayed));
    memset(reports, 0, sizeof(reports));
    host.realization = SCE_ACTION_SIMULATES;
    host.heard = on_heard;
    host.user_data = &calls;

    REQUIRE_STARTED(link_events_relay_init_with_simulated_actions(&relay, &host), LINK_EVENTS_RELAY_START_OK);
    link_events_relay_run(&relay);
    relayed.sm = &relay;
    relayed.instance = sce_slot_index_none();
    CHECK(link_events_relay_open_link_session(&relay, &DATAGRAM, &relayed.instance) == SCE_LINK_OPENED,
          "the table holds a first instance");

    raised += link_events_session_deliver(NARROW, sizeof(NARROW), receive_session, refused_session, &relayed);
    raised += link_events_session_deliver(ITEMS, sizeof(ITEMS), receive_session, refused_session, &relayed);
    CHECK(raised == 5u, "a greeting, two items, and the frame of each of the two");
    CHECK(relayed.processed == 5u && relayed.refused == 0u, "the machine processed each");
    CHECK(calls.count == 2u, "one call for each item");
    CHECK(calls.seq[0] == 1u && calls.seq[1] == 2u, "each item's sequence number");
    CHECK(calls.msg_id[0] == 0x03u && calls.msg_id[1] == 0x03u, "the message id of the frame that carried it");
    link_events_relay_destroy(&relay);
}

/* What the host of `link_events_teller` keeps of each call: its own copy of
   the name and of the tag, made before it returns, the length it was handed
   beside the tag, and the two values of the handle. */
typedef struct {
    char name[4][8];
    uint8_t tag[4][4];
    size_t tag_len[4];
    uint32_t slot[4];
    uint64_t generation[4];
    unsigned count;
} told_calls_t;

static void on_told(void *user_data, const char *name, const uint8_t *tag, size_t tag_len, uint32_t slot,
                    uint64_t generation) {
    told_calls_t *calls = (told_calls_t *)user_data;
    if (calls->count < 4u) {
        (void)snprintf(calls->name[calls->count], sizeof(calls->name[0]), "%s", name);
        if (tag_len <= sizeof(calls->tag[0])) {
            memcpy(calls->tag[calls->count], tag, tag_len);
        }
        calls->tag_len[calls->count] = tag_len;
        calls->slot[calls->count] = slot;
        calls->generation[calls->count] = generation;
    }
    ++calls->count;
}

/* What the rows of `link_events_noted` were handed to. */
typedef struct {
    link_events_teller_t *sm;
    sce_slot_index_t instance;
    unsigned processed;
    unsigned taken;
    unsigned refused;
} noted_t;

static void receive_noted(void *ctx, const link_events_noted_received_t *received, const link_events_frame_t *header) {
    noted_t *noted = (noted_t *)ctx;
    if (link_events_teller_receive_noted(noted->sm, noted->instance, received, header)) {
        ++noted->processed;
    }
}

static void post_noted(void *ctx, const link_events_noted_received_t *received, const link_events_frame_t *header) {
    noted_t *noted = (noted_t *)ctx;
    if (link_events_teller_post_noted(noted->sm, noted->instance, received, header) == SCE_LINK_POST_TAKEN) {
        ++noted->taken;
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

/* Hand the link two notes, the second decoded where the first was, each event
   of theirs to `inject`; how many events the link raised. */
static size_t two_notes(link_events_noted_inject_fn inject, noted_t *noted) {
    uint8_t frame[9];
    size_t raised = 0u;
    note(frame, "ada", 0xAB, 0xCD);
    raised += link_events_noted_deliver(frame, sizeof(frame), inject, refused_noted, noted);
    note(frame, "bob", 0x01, 0x02);
    raised += link_events_noted_deliver(frame, sizeof(frame), inject, refused_noted, noted);
    return raised;
}

/* The machine `link_events_teller`, started on a host that keeps each call in
   `calls`, with the rows of an instance its host opened handed to `*noted`. */
static void teller_with_an_instance(told_calls_t *calls, noted_t *noted) {
    link_events_teller_actions_t host;
    memset(calls, 0, sizeof(*calls));
    memset(&host, 0, sizeof(host));
    memset(noted, 0, sizeof(*noted));
    memset(reports, 0, sizeof(reports));
    host.told = on_told;
    host.user_data = calls;

    REQUIRE_STARTED(link_events_teller_init_with_actions(&teller, &host), LINK_EVENTS_TELLER_START_OK);
    link_events_teller_run(&teller);
    noted->sm = &teller;
    noted->instance = sce_slot_index_none();
    CHECK(link_events_teller_open_link_noted(&teller, &DATAGRAM, &noted->instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
}

/* What the host was told of the two notes: the name and the tag of each, as
   they were when it was called, and the handle of the instance each came in on
   as the two values a host makes its own index of. */
static void told_of_two_notes(const told_calls_t *calls, sce_slot_index_t instance) {
    CHECK(calls->count == 2u, "one call for each note");
    CHECK(strcmp(calls->name[0], "ada") == 0 && strcmp(calls->name[1], "bob") == 0,
          "the name of each note, a text that ends in a NUL");
    CHECK(calls->tag_len[0] == 2u && calls->tag[0][0] == 0xABu && calls->tag[0][1] == 0xCDu,
          "the tag of the first note, by its pointer and its length");
    CHECK(calls->tag_len[1] == 2u && calls->tag[1][0] == 0x01u && calls->tag[1][1] == 0x02u,
          "the tag of the second note");
    for (unsigned at = 0u; at < 2u; ++at) {
        const sce_slot_index_t told = sce_slot_index(calls->slot[at], calls->generation[at]);
        CHECK(told.slot == instance.slot && told.generation == instance.generation,
              "the index the host makes of the two values names the instance");
    }
}

/* Under the drive, a row's text and byte string are handed to the host within
   the link's call, each a pointer into the record the machine was lent for the
   event. The machine declares no variable, so nothing of the note is kept in
   its data model. */
static void a_host_is_handed_a_row_s_text_and_byte_string_and_the_instance_they_came_in_on(void) {
    told_calls_t calls;
    noted_t noted;
    teller_with_an_instance(&calls, &noted);

    CHECK(two_notes(receive_noted, &noted) == 2u, "one note of each frame");
    CHECK(noted.processed == 2u && noted.refused == 0u, "the machine processed each");
    told_of_two_notes(&calls, noted.instance);
    CHECK(link_events_teller_discarded_external_events(&teller) == 0u, "a transition took each note");
    link_events_teller_destroy(&teller);
}

/* Off the drive, a posted note is kept in the inbox's slot as the text of its
   record and no record: its tag is a byte string the record holds as a view,
   and the bytes it was decoded in are the pump's again when the post returns.
   The machine lifts the record out of that text where it takes the event, the
   tag into a buffer of its own, and the host is handed the text and the byte
   string of it alike. */
static void a_host_is_handed_a_posted_row_s_text_and_byte_string_alike(void) {
    told_calls_t calls;
    noted_t noted;
    teller_with_an_instance(&calls, &noted);

    CHECK(two_notes(post_noted, &noted) == 2u, "one note of each frame");
    CHECK(noted.taken == 2u, "the inbox took each");
    CHECK(calls.count == 0u, "nothing is taken before the step");
    link_events_teller_step(&teller);
    told_of_two_notes(&calls, noted.instance);
    link_events_teller_destroy(&teller);
}

int main(void) {
    a_host_is_handed_a_row_s_number_and_a_field_of_its_header();
    a_host_is_handed_a_row_s_text_and_byte_string_and_the_instance_they_came_in_on();
    a_host_is_handed_a_posted_row_s_text_and_byte_string_alike();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a host is handed what a link's row carries: every check passed\n");
    return 0;
}
