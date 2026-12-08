// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine's posted event holds the slot of the receive pool its frame is
// in (docs/adr/0111, D2 and D4, amendments of 2026-12-08).
//
// `link_events_holder` imports the stream link `link_events_gathered`, which
// receives into `link_events_rx_pool`: the link's pump over a pool of that
// pool's lending type reads each frame into a slot and hands each event on
// with the index of the slot (`link_events_gathered_inject_over_fn`). The
// message of a frame is decoded by a codec that lends its byte string, so its
// body is a view of the slot. The host here hands each event to
// `link_events_holder_post_gathered` with that index. The post copies no byte
// of the body: the entry keeps the record, whose view stays aimed at the slot,
// and takes a hold of the slot in the pool the host registered
// (`link_events_holder_register_link_frames_gathered`), which the machine
// releases when the macrostep of the event is complete, or where the entry
// ends without one. A keepalive, which carries the framer's own value, holds
// nothing.
//
// Each test reads the pool's count of free slots, which says who holds what,
// and its count of ownership violations, which a release that follows no hold
// would move.
//
// Fixture: tests/forge/conformance/link_events/link_events_holder.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports, the codecs
// that reads and its receive pool, generated as one set, with an inbox of four
// inputs.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_gathered_over.h"
#include "link_events_holder_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of the stream link as its host opens it. */
static const sce_link_opened_t STREAM = {64u, 60u, true, true};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machine, in static storage, since it holds its inbox; the pool its link
   receives into, four slots of 64 bytes over storage the test holds. */
#define SLOTS 4u
#define SLOT_LEN 64u

static link_events_holder_t holder;
static _Alignas(32) uint8_t arena[SLOTS * SLOT_LEN];
static link_events_rx_pool_over_t pool;

/* A driver whose world hands the bytes of one stream on in pieces of `piece`
   bytes, written where the link's pump tells it. */
typedef struct {
    const uint8_t *bytes;
    size_t len;
    size_t at;
    size_t piece;
} stream_t;

static bool stream_rx(void *self, sce_forge_link_rx_frame_t *out) {
    stream_t *stream = (stream_t *)self;
    size_t left;
    if (stream->at >= stream->len) {
        return false;
    }
    left = stream->len - stream->at;
    out->data = stream->bytes + stream->at;
    out->len = left < stream->piece ? left : stream->piece;
    stream->at += out->len;
    return true;
}

static sce_forge_link_status_t stream_tx(void *self, sce_forge_link_tx_frame_t frame) {
    (void)self;
    (void)frame;
    return SCE_FORGE_LINK_OK;
}

static void stream_poll(void *self, uint32_t deadline_us) {
    (void)self;
    (void)deadline_us;
}

static const sce_forge_link_ops_t STREAM_OPS = {stream_rx, stream_tx, stream_poll};

static sce_forge_link_t stream_on(stream_t *stream) {
    sce_forge_link_t driver;
    driver.ops = &STREAM_OPS;
    driver.self = stream;
    return driver;
}

static bool stream_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    stream_t *stream = (stream_t *)self;
    size_t left = stream->len - stream->at;
    size_t taken = left < stream->piece ? left : stream->piece;
    if (left == 0u) {
        return false;
    }
    if (taken > room_len) {
        taken = room_len;
    }
    memcpy(room, stream->bytes + stream->at, taken);
    stream->at += taken;
    *len = taken;
    return true;
}

/* A keepalive of the stream's protocol into `out`: the eight bytes of its
   header, of payload type 1 and no payload. Returns its length. */
static size_t keepalive_frame(uint8_t *out) {
    static const uint8_t HEADER[8] = {0x5A, 0xA5, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00};
    memcpy(out, HEADER, sizeof(HEADER));
    return sizeof(HEADER);
}

/* A message of the stream's protocol into `out`: the eight bytes of its
   header, of payload type 2 and a payload of five bytes, then the message's
   address and the three bytes of `body`. Returns its length, thirteen bytes:
   the body lies ten bytes into the frame. */
#define BODY_AT 10u
#define BODY_LEN 3u

static size_t message_frame(uint8_t *out, uint16_t address, const uint8_t body[BODY_LEN]) {
    static const uint8_t HEADER[8] = {0x5A, 0xA5, 0x00, 0x02, 0x00, 0x00, 0x00, 0x05};
    memcpy(out, HEADER, sizeof(HEADER));
    out[8] = (uint8_t)(address >> 8);
    out[9] = (uint8_t)(address & 0xFFu);
    memcpy(&out[BODY_AT], body, BODY_LEN);
    return BODY_AT + BODY_LEN;
}

/* Bodies with a zero byte in them, which a holder that counted one as a text
   would cut short. */
static const uint8_t FIRST[BODY_LEN] = {0xAA, 0x00, 0xCC};
static const uint8_t SECOND[BODY_LEN] = {0x11, 0x00, 0x33};
static const uint8_t THIRD[BODY_LEN] = {0x44, 0x00, 0x66};

/* How a host hands on the index of a frame's slot. */
typedef enum {
    HANDS_THE_INDEX,  /* as the pump handed it */
    HANDS_NO_INDEX,   /* the index no slot has, as from a pump that is handed no pool */
    HANDS_OTHER_BYTES /* the index, with a value whose body lies outside the slot */
} handing_t;

/* What the rows of `link_events_gathered` were handed to: the machine and the
   instance, how the host hands the index on, the answers of the posts, and the
   index of each message's slot in the order the link raised them. */
#define POSTED 8

typedef struct {
    link_events_holder_t *sm;
    sce_slot_index_t instance;
    handing_t handing;
    unsigned taken;
    unsigned full;
    unsigned unfit;
    unsigned refused;
    sce_slot_index_t frames[POSTED];
    unsigned messages;
} posting_t;

static posting_t posting_to(link_events_holder_t *sm, sce_slot_index_t instance) {
    posting_t posting;
    memset(&posting, 0, sizeof(posting));
    posting.sm = sm;
    posting.instance = instance;
    posting.handing = HANDS_THE_INDEX;
    return posting;
}

static void post_gathered(void *ctx, sce_slot_index_t frame, const link_events_gathered_received_t *received,
                          const stream_header_frame_t *header) {
    static const uint8_t ELSEWHERE[BODY_LEN] = {0x01, 0x02, 0x03};
    posting_t *posting = (posting_t *)ctx;
    stream_header_message_borrowed_t moved;
    link_events_gathered_received_t handed = *received;
    sce_slot_index_t index = frame;
    if (received->event == LINK_EVENTS_GATHERED_INBOUND_GATHERED_MESSAGE) {
        if (posting->messages < POSTED) {
            posting->frames[posting->messages] = frame;
        }
        ++posting->messages;
        if (posting->handing == HANDS_OTHER_BYTES) {
            moved = *received->value.ev_gathered_message;
            moved.body.data = ELSEWHERE;
            handed.value.ev_gathered_message = &moved;
        }
    }
    if (posting->handing == HANDS_NO_INDEX) {
        index = sce_slot_index_none();
    }
    switch (link_events_holder_post_gathered(posting->sm, posting->instance, index, &handed, header)) {
    case SCE_LINK_POST_TAKEN:
        ++posting->taken;
        break;
    case SCE_LINK_POST_FULL:
        ++posting->full;
        break;
    default:
        ++posting->unfit;
        break;
    }
}

static void refused_gathered(void *ctx, const link_events_gathered_refusal_t *refusal) {
    (void)refusal;
    ++((posting_t *)ctx)->refused;
}

/* Pump the `len` bytes at `bytes` through an instance of the link, over the
   pool, each event handed to `posting`. Returns how many events the link
   raised. The instance holds no frame partly read when the stream ends on a
   frame's last byte, so it holds no slot when this returns. */
static size_t pump(const uint8_t *bytes, size_t len, posting_t *posting) {
    stream_t stream;
    link_events_gathered_link_t link;
    size_t raised;
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0u;
    stream.piece = 5u;
    link_events_gathered_link_init(&link, stream_on(&stream));
    raised =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, post_gathered, refused_gathered, posting);
    CHECK(stream.at == len && !link_events_gathered_link_is_starved(&link) && !link_events_gathered_link_is_lost(&link),
          "the pump read the stream to its end");
    link_events_gathered_link_close_over(&link, &pool);
    return raised;
}

static size_t free_slots(void) {
    return link_events_rx_pool_over_free_count(&pool);
}

static uint32_t violations(void) {
    return link_events_rx_pool_over_ownership_violations(&pool);
}

/* The machine `link_events_holder`, started, with the handle of an instance of
   the link it imports, which its host opened, in `*instance`, and the pool
   emptied; `registered` says whether the host registered the pool. */
static link_events_holder_t *holder_with_an_instance(sce_slot_index_t *instance, bool registered) {
    memset(reports, 0, sizeof(reports));
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof(arena), SLOTS, SLOT_LEN), "four slots of 64 bytes");
    REQUIRE_STARTED(link_events_holder_init(&holder), LINK_EVENTS_HOLDER_START_OK);
    if (registered) {
        link_events_holder_register_link_frames_gathered(&holder, &pool);
    }
    link_events_holder_run(&holder);
    *instance = sce_slot_index_none();
    CHECK(link_events_holder_open_link_gathered(&holder, &STREAM, instance) == SCE_LINK_OPENED,
          "the table holds a first instance");
    return &holder;
}

/* Whether the machine keeps `address` and a copy of `body`, whole. */
static bool keeps(const link_events_holder_t *sm, uint16_t address, const uint8_t body[BODY_LEN]) {
    return link_events_holder_get_address(sm) == address && link_events_holder_get_body(sm).len == BODY_LEN &&
           memcmp(link_events_holder_get_body(sm).data, body, BODY_LEN) == 0;
}

/* Raise the host's `stop`, which ends the run. */
static void raise_stop(link_events_holder_t *sm) {
    link_events_holder_event_with_meta_t stop;
    memset(&stop, 0, sizeof(stop));
    stop.event = LINK_EVENTS_HOLDER_EVENT_STOP;
    link_events_holder_raise_external(sm, &stop);
}

/* A posted message holds its frame's slot once the pump has returned, and the
   entry keeps no byte of the body: what the slot holds when the machine takes
   the event is what the machine reads. The slot is the pool's again when the
   macrostep is complete, and the machine reads the event through no record
   then. */
static void a_posted_message_is_read_in_its_slot_and_the_slot_returns_after_its_macrostep(void) {
    static const uint8_t WRITTEN_OVER[BODY_LEN] = {0xAA, 0x00, 0xBB};
    uint8_t bytes[16];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    link_events_rx_pool_span_t slot;
    size_t len = message_frame(bytes, 0x0123u, FIRST);

    CHECK(pump(bytes, len, &posting) == 1u, "the frame raises its message");
    CHECK(posting.taken == 1u && posting.full == 0u && posting.unfit == 0u, "the inbox took it");
    CHECK(free_slots() == SLOTS - 1u, "the entry holds the slot though the pump has returned");
    CHECK(link_events_holder_get_messages(sm) == 0u, "nothing is taken before the step");

    slot = link_events_rx_pool_over_lent(&pool, posting.frames[0]);
    CHECK(slot.ptr != NULL, "the index names the slot the entry holds");
    if (slot.ptr != NULL) {
        /* The slot lies in the test's storage, which the test may write. */
        arena[(size_t)(slot.ptr - arena) + BODY_AT + 2u] = 0xBB;
    }
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 1u && keeps(sm, 0x0123u, WRITTEN_OVER),
          "the machine read the body where the slot holds it: the post copied none of it");
    CHECK(free_slots() == SLOTS, "the slot is the pool's again once the macrostep is complete");
    CHECK(!sm->current_external.framed && sm->pending_payload.tag == LINK_EVENTS_HOLDER_PAYLOAD_NONE,
          "and the machine holds no record that views it");
    memset(arena, 0xEE, sizeof(arena));
    CHECK(keeps(sm, 0x0123u, WRITTEN_OVER), "the copy the content made stands when the slot is written again");
    CHECK(link_events_holder_discarded_external_events(sm) == 0u && violations() == 0u,
          "nothing was discarded, and each hold was released once");
    link_events_holder_destroy(sm);
}

/* The hold moves with the entry: an event the machine has not reached keeps
   its slot on the external queue, and the one it took returns its own. */
static void a_queued_event_keeps_its_slot_and_a_taken_one_returns_it(void) {
    uint8_t bytes[32];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    size_t len = message_frame(bytes, 0x0123u, FIRST);
    len += message_frame(bytes + len, 0x0456u, SECOND);

    CHECK(pump(bytes, len, &posting) == 2u && posting.taken == 2u, "two messages, each taken");
    CHECK(free_slots() == SLOTS - 2u, "each entry holds its slot");
    CHECK(link_events_holder_set_max_external_events_per_call(sm, 1u), "a call takes one event");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 1u && keeps(sm, 0x0123u, FIRST), "the step took the first");
    CHECK(free_slots() == SLOTS - 1u, "its slot returned, and the second keeps its own on the queue");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 2u && keeps(sm, 0x0456u, SECOND), "the next step took the second");
    CHECK(free_slots() == SLOTS && violations() == 0u, "and every slot is back, each released once");
    link_events_holder_destroy(sm);
}

/* A keepalive carries the framer's own value, which views nothing of the
   slot: its post holds nothing, and the slot is the pool's again when the
   pump's delivery ends. */
static void a_row_that_views_nothing_of_the_slot_holds_none(void) {
    uint8_t bytes[8];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    size_t len = keepalive_frame(bytes);

    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u, "the keepalive is taken");
    CHECK(free_slots() == SLOTS, "and holds no slot");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_keepalives(sm) == 1u, "the machine counted it");
    CHECK(free_slots() == SLOTS && violations() == 0u, "and released nothing");
    link_events_holder_destroy(sm);
}

/* An entry keeps a view past the post, so a post is taken only where the pool
   the host registered names a lent slot by the index and the body lies in it.
   Before a pool is registered, with the index no slot has, and with a value
   whose body lies elsewhere, the post is unfit: nothing is posted, nothing is
   held, and the inbox counts no refusal. */
static void a_post_whose_view_no_slot_holds_is_unfit(void) {
    uint8_t bytes[16];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, false);
    posting_t posting = posting_to(sm, instance);
    size_t len = message_frame(bytes, 0x0123u, FIRST);

    CHECK(pump(bytes, len, &posting) == 1u, "the frame raises its message");
    CHECK(posting.unfit == 1u && posting.taken == 0u && free_slots() == SLOTS,
          "a post before a pool is registered is unfit, and holds nothing");
    CHECK(violations() == 0u, "the pool was asked nothing");

    link_events_holder_register_link_frames_gathered(sm, &pool);
    posting.handing = HANDS_NO_INDEX;
    CHECK(pump(bytes, len, &posting) == 1u, "the frame raises its message");
    CHECK(posting.unfit == 2u && posting.taken == 0u && free_slots() == SLOTS,
          "the index no slot has names no slot to hold");
    CHECK(violations() == 1u, "which the pool counts, as it counts every such index");

    posting.handing = HANDS_OTHER_BYTES;
    CHECK(pump(bytes, len, &posting) == 1u, "the frame raises its message");
    CHECK(posting.unfit == 3u && posting.taken == 0u && free_slots() == SLOTS,
          "a body that lies outside the slot is no view the slot's hold keeps");
    CHECK(violations() == 1u, "and the pool was asked for no hold");

    posting.handing = HANDS_THE_INDEX;
    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u && free_slots() == SLOTS - 1u,
          "the same frame, handed on as the pump hands it, is taken and holds its slot");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 1u && keeps(sm, 0x0123u, FIRST), "the machine took the one message");
    CHECK(link_events_holder_refused_inbox_posts(sm) == 0u, "a post that is unfit is no refusal of the inbox");
    CHECK(free_slots() == SLOTS, "and every slot is back");
    link_events_holder_destroy(sm);
}

/* The post takes its hold before it offers the input and releases it where
   the inbox has no room: an inbox of four takes two keepalives and two
   messages, and the third message, answered full, holds nothing once its post
   returns. */
static void a_post_the_inbox_has_no_room_for_holds_nothing(void) {
    uint8_t bytes[64];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    size_t len = keepalive_frame(bytes);
    len += keepalive_frame(bytes + len);
    len += message_frame(bytes + len, 0x0123u, FIRST);
    len += message_frame(bytes + len, 0x0456u, SECOND);
    len += message_frame(bytes + len, 0x0789u, THIRD);

    CHECK(pump(bytes, len, &posting) == 5u, "two keepalives and three messages");
    CHECK(posting.taken == 4u && posting.full == 1u && posting.unfit == 0u,
          "the inbox took its four and answered the third message that it is full");
    CHECK(free_slots() == SLOTS - 2u, "the two messages it took hold their slots, and the third holds none");
    CHECK(link_events_holder_refused_inbox_posts(sm) == 1u, "the post it had no room for is counted");

    link_events_holder_step(sm);
    CHECK(link_events_holder_get_keepalives(sm) == 2u && link_events_holder_get_messages(sm) == 2u &&
              keeps(sm, 0x0456u, SECOND),
          "the machine took the four, the second message last");
    CHECK(free_slots() == SLOTS && violations() == 0u, "and every slot is back, each released once");
    link_events_holder_destroy(sm);
}

/* An entry that ends without a macrostep releases its slot where it ends: an
   event of an instance the table no longer holds, discarded where the machine
   takes it, and an event the run never saw, queued behind the host's `stop`. */
static void an_event_that_is_never_processed_returns_its_slot(void) {
    uint8_t bytes[16];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    size_t len = message_frame(bytes, 0x0123u, FIRST);

    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u && free_slots() == SLOTS - 1u,
          "a message, posted, holds its slot");
    CHECK(link_events_holder_close_link_gathered(sm, instance, SCE_LINK_HOST_PEER), "the host closes the instance");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 0u && link_events_holder_discarded_external_events(sm) == 1u,
          "the event of the closed instance is discarded");
    CHECK(free_slots() == SLOTS, "and its slot is the pool's again");

    CHECK(link_events_holder_open_link_gathered(sm, &STREAM, &instance) == SCE_LINK_OPENED,
          "the freed entry holds a new instance");
    posting = posting_to(sm, instance);
    raise_stop(sm);
    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u && free_slots() == SLOTS - 1u,
          "a message posted behind the host's stop holds its slot");
    link_events_holder_step(sm);
    CHECK(link_events_holder_is_in_final_state(sm) && link_events_holder_get_messages(sm) == 0u,
          "the run ended before the machine reached the message");
    CHECK(link_events_holder_unseen_external_events(sm) == 1u, "which is counted as an event the run never saw");
    CHECK(free_slots() == SLOTS && violations() == 0u, "and its slot is the pool's again, released once");
    link_events_holder_destroy(sm);
}

/* The machine's destruction releases what it still holds, in the pool, which
   outlives it: an entry of the external queue and an input the inbox holds. A
   machine made again in the same storage is registered the pool again. */
static void a_machine_destroyed_returns_the_slots_it_still_holds(void) {
    uint8_t bytes[16];
    sce_slot_index_t instance;
    link_events_holder_t *sm = holder_with_an_instance(&instance, true);
    posting_t posting = posting_to(sm, instance);
    size_t len = message_frame(bytes, 0x0123u, FIRST);

    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u, "a first message, in the inbox");
    /* The host's own event enters the external queue behind what the inbox
       holds, so the first message is on the queue now. */
    raise_stop(sm);
    len = message_frame(bytes, 0x0456u, SECOND);
    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 2u, "a second, in the inbox");
    CHECK(free_slots() == SLOTS - 2u, "each holds its slot, on the queue and in the inbox");

    link_events_holder_destroy(sm);
    CHECK(free_slots() == SLOTS && violations() == 0u, "the destruction released both, each once");
    link_events_holder_destroy(sm);
    CHECK(free_slots() == SLOTS && violations() == 0u, "a machine destroyed again holds none");

    REQUIRE_STARTED(link_events_holder_init(sm), LINK_EVENTS_HOLDER_START_OK);
    link_events_holder_register_link_frames_gathered(sm, &pool);
    link_events_holder_run(sm);
    instance = sce_slot_index_none();
    CHECK(link_events_holder_open_link_gathered(sm, &STREAM, &instance) == SCE_LINK_OPENED,
          "the machine made again holds a first instance");
    posting = posting_to(sm, instance);
    len = message_frame(bytes, 0x0789u, THIRD);
    CHECK(pump(bytes, len, &posting) == 1u && posting.taken == 1u && free_slots() == SLOTS - 1u,
          "a message posted to it holds its slot in the pool registered again");
    link_events_holder_step(sm);
    CHECK(link_events_holder_get_messages(sm) == 1u && keeps(sm, 0x0789u, THIRD) && free_slots() == SLOTS,
          "and is taken, and its slot returned");
    link_events_holder_destroy(sm);
}

int main(void) {
    a_posted_message_is_read_in_its_slot_and_the_slot_returns_after_its_macrostep();
    a_queued_event_keeps_its_slot_and_a_taken_one_returns_it();
    a_row_that_views_nothing_of_the_slot_holds_none();
    a_post_whose_view_no_slot_holds_is_unfit();
    a_post_the_inbox_has_no_room_for_holds_nothing();
    an_event_that_is_never_processed_returns_its_slot();
    a_machine_destroyed_returns_the_slots_it_still_holds();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a posted row holds the slot of its frame: every check passed\n");
    return 0;
}
