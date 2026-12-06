/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * A link that carries the events it declares (docs/adr/0106, #142), compiled
 * and run.
 *
 * sce-build's link_event_paths reads the text the generator writes for a link's
 * pump and send; nothing there shows that the framer's decode, a codec's
 * encode_to_buf and the transmit pool's slot functions it calls are the ones
 * those documents generate. Here the headers CMakeLists.txt generates from
 * tests/forge/conformance/link_events/ are compiled under -Werror, and the
 * links are driven over a driver whose wire loops back: what a send hands the
 * driver is what the next pump reads.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "link_events_batching_over.h"
#include "link_events_direct.h"
#include "link_events_pooled.h"
#include "link_events_session.h"
#include "seams/link_lend_loopback.h"

/* The seam link_lend's world calls, over the runtime's adapter to a stack. */
SCE_LINK_LEND_WORLD_CALLS

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The wire a loopback driver stands on: the frames waiting to be read, every
 * frame sent, and the deadline of the last tick. */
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
    frame_t sent[WIRE_FRAMES];
    size_t sent_count;
    frame_t current;
    uint32_t last_deadline;
} wire_t;

static void wire_push(wire_t *wire, const uint8_t *bytes, size_t len) {
    frame_t *frame = &wire->pending[wire->tail % WIRE_FRAMES];
    memcpy(frame->bytes, bytes, len);
    frame->len = len;
    ++wire->tail;
}

static bool loopback_rx(void *self, sce_forge_link_rx_frame_t *out) {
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

static sce_forge_link_status_t loopback_tx(void *self, sce_forge_link_tx_frame_t frame) {
    wire_t *wire = (wire_t *)self;
    frame_t *sent = &wire->sent[wire->sent_count % WIRE_FRAMES];
    memcpy(sent->bytes, frame.data, frame.len);
    sent->len = frame.len;
    ++wire->sent_count;
    wire_push(wire, frame.data, frame.len);
    return SCE_FORGE_LINK_OK;
}

static void loopback_poll(void *self, uint32_t deadline_us) {
    ((wire_t *)self)->last_deadline = deadline_us;
}

static const sce_forge_link_ops_t LOOPBACK_OPS = {loopback_rx, loopback_tx, loopback_poll};

static sce_forge_link_t loopback_on(wire_t *wire) {
    sce_forge_link_t driver;
    driver.ops = &LOOPBACK_OPS;
    driver.self = wire;
    return driver;
}

static bool sent_is(const wire_t *wire, size_t index, const uint8_t *bytes, size_t len) {
    return index < wire->sent_count && wire->sent[index].len == len && memcmp(wire->sent[index].bytes, bytes, len) == 0;
}

/* What a pump injected, each event with the frame's fields, and how many frames
 * the framer refused. */
typedef struct {
    int events[WIRE_FRAMES];
    uint8_t msg_ids[WIRE_FRAMES];
    uint16_t lengths[WIRE_FRAMES];
    size_t count;
    size_t refused;
} heard_t;

static void heard_pooled(void *ctx, const link_events_pooled_received_t *received, const link_events_frame_t *decoded) {
    heard_t *heard = (heard_t *)ctx;
    heard->events[heard->count] = (int)received->event;
    heard->msg_ids[heard->count] = decoded->msg_id;
    heard->lengths[heard->count] = decoded->payload_len;
    ++heard->count;
}

static void heard_direct(void *ctx, const link_events_direct_received_t *received, const link_events_frame_t *decoded) {
    heard_t *heard = (heard_t *)ctx;
    heard->events[heard->count] = (int)received->event;
    heard->msg_ids[heard->count] = decoded->msg_id;
    heard->lengths[heard->count] = decoded->payload_len;
    ++heard->count;
}

static void refused(void *ctx, sce_forge_codec_status_t status) {
    (void)status;
    ++((heard_t *)ctx)->refused;
}

/* Each row is a rule of its own, in document order: the guarded row raises its
 * event for the hello only, the unguarded one for every frame; a frame the
 * framer refuses raises no event. */
static void a_pump_injects_every_row_that_holds(void) {
    static const uint8_t hello[] = {0x02, 0x05, 0x00};
    static const uint8_t other[] = {0x07, 0x00, 0x01};
    static const uint8_t short_frame[] = {0x02, 0x05};
    wire_t wire;
    link_events_pooled_link_t link;
    heard_t heard;
    size_t injected;
    memset(&wire, 0, sizeof wire);
    memset(&heard, 0, sizeof heard);
    wire_push(&wire, hello, sizeof hello);
    wire_push(&wire, other, sizeof other);
    wire_push(&wire, short_frame, sizeof short_frame);
    link_events_pooled_link_init(&link, loopback_on(&wire));

    injected = link_events_pooled_link_pump(&link, 250, heard_pooled, refused, &heard);

    CHECK(wire.last_deadline == 250, "the pump gives the driver its tick");
    CHECK(injected == 3 && heard.count == 3, "two rows hold for the hello, one for the other frame");
    CHECK(heard.events[0] == LINK_EVENTS_POOLED_INBOUND_SCOUT_HELLO_RECEIVED && heard.msg_ids[0] == 2 &&
              heard.lengths[0] == 5,
          "the guarded row raises the hello first");
    CHECK(heard.events[1] == LINK_EVENTS_POOLED_INBOUND_SCOUT_ANY_RECEIVED && heard.msg_ids[1] == 2,
          "the unguarded row raises its event for the hello too");
    CHECK(heard.events[2] == LINK_EVENTS_POOLED_INBOUND_SCOUT_ANY_RECEIVED && heard.msg_ids[2] == 7 &&
              heard.lengths[2] == 0x0100,
          "the unguarded row raises its event for the other frame, little-endian");
    CHECK(heard.refused == 1, "the two-byte frame is refused by the framer");
    CHECK(strcmp(link_events_pooled_inbound_name(LINK_EVENTS_POOLED_INBOUND_SCOUT_HELLO_RECEIVED),
                 "scout.hello.received") == 0,
          "the event keeps the name its row declares");
}

/* A send encodes by the codec its row names into a slot of the transmit pool,
 * returns the slot, and the frame sent is the one the next pump reads. */
static void a_send_through_the_pool_is_the_frame_the_next_pump_reads(void) {
    static const uint8_t hello_bytes[] = {0x02, 0x02, 0x01};
    static const uint8_t query_bytes[] = {0x09, 0x04};
    wire_t wire;
    link_events_pooled_link_t link;
    link_events_frame_t hello;
    link_events_query_t query;
    link_events_pooled_send_result_t result;
    heard_t heard;
    size_t injected;
    memset(&wire, 0, sizeof wire);
    memset(&heard, 0, sizeof heard);
    memset(&hello, 0, sizeof hello);
    memset(&query, 0, sizeof query);
    link_events_pooled_link_init(&link, loopback_on(&wire));
    hello.msg_id = 2;
    hello.payload_len = 0x0102;
    query.query_id = 9;
    query.window = 4;

    result = link_events_pooled_link_send_scout_frame_send(&link, &hello);
    CHECK(!result.pool_exhausted && result.codec_status == SCE_FORGE_CODEC_OK &&
              result.link_status == SCE_FORGE_LINK_OK,
          "the framer encodes the hello into a slot");
    result = link_events_pooled_link_send_scout_query_send(&link, &query);
    CHECK(!result.pool_exhausted && result.codec_status == SCE_FORGE_CODEC_OK &&
              result.link_status == SCE_FORGE_LINK_OK,
          "the query codec encodes the query into a slot");
    CHECK(sent_is(&wire, 0, hello_bytes, sizeof hello_bytes), "the hello is the framer's three bytes");
    CHECK(sent_is(&wire, 1, query_bytes, sizeof query_bytes), "the query is its codec's two bytes");
    CHECK(link_events_tx_pool_free_count() == LINK_EVENTS_TX_POOL_SLOT_COUNT,
          "every slot is returned once the driver has copied its bytes");

    injected = link_events_pooled_link_pump(&link, 0, heard_pooled, refused, &heard);
    CHECK(injected == 2 && heard.count == 2, "the hello read back raises both rows");
    CHECK(heard.msg_ids[0] == 2 && heard.lengths[0] == 0x0102, "the hello sent is the hello read back");
    CHECK(heard.refused == 1, "the two-byte query is no frame of the framer");
}

/* With no transmit pool, a send encodes into a buffer of the largest encoding
 * its rows write. */
static void a_send_without_a_pool_encodes_into_a_buffer(void) {
    static const uint8_t hello_bytes[] = {0x02, 0x07, 0x00};
    wire_t wire;
    link_events_direct_link_t link;
    link_events_frame_t hello;
    link_events_direct_send_result_t result;
    heard_t heard;
    memset(&wire, 0, sizeof wire);
    memset(&heard, 0, sizeof heard);
    memset(&hello, 0, sizeof hello);
    link_events_direct_link_init(&link, loopback_on(&wire));
    hello.msg_id = 2;
    hello.payload_len = 7;

    result = link_events_direct_link_send_scout_frame_send(&link, &hello);
    CHECK(result.codec_status == SCE_FORGE_CODEC_OK && result.link_status == SCE_FORGE_LINK_OK,
          "the framer's three bytes fit the buffer");
    CHECK(sent_is(&wire, 0, hello_bytes, sizeof hello_bytes), "the hello is sent as encoded");
    CHECK(link_events_direct_link_pump(&link, 0, heard_direct, refused, &heard) == 1,
          "the one guarded row raises the hello");
    CHECK(heard.events[0] == LINK_EVENTS_DIRECT_INBOUND_SCOUT_HELLO_RECEIVED && heard.lengths[0] == 7,
          "the hello sent is the hello read back");
}

/* What a pump of link_events_session injected: each event, with what the value
 * its row carries says. */
#define SESSION_HEARD 12

typedef struct {
    link_events_session_inbound_t events[SESSION_HEARD];
    uint8_t peers[SESSION_HEARD];
    int versions[SESSION_HEARD]; /* -1 where a greeting holds none */
    uint16_t seqs[SESSION_HEARD];
    uint8_t msg_ids[SESSION_HEARD];
    size_t count;
    size_t refused;
} session_heard_t;

static void heard_session(void *ctx, const link_events_session_received_t *received,
                          const link_events_frame_t *decoded) {
    session_heard_t *heard = (session_heard_t *)ctx;
    size_t at = heard->count;
    (void)decoded;
    if (at >= SESSION_HEARD) {
        return;
    }
    heard->events[at] = received->event;
    if (received->event == LINK_EVENTS_SESSION_INBOUND_SESSION_GREETING) {
        const link_events_greeting_t *greeting = received->value.ev_session_greeting;
        heard->peers[at] = greeting->peer;
        heard->versions[at] = greeting->version.present ? (int)greeting->version.value : -1;
    } else if (received->event == LINK_EVENTS_SESSION_INBOUND_SESSION_ITEM) {
        heard->seqs[at] = received->value.ev_session_item->seq;
    } else {
        heard->msg_ids[at] = received->value.ev_session_frame->msg_id;
    }
    ++heard->count;
}

static void session_refused(void *ctx, sce_forge_codec_status_t status) {
    (void)status;
    ++((session_heard_t *)ctx)->refused;
}

/* docs/adr/0111, D1: a row's value is decoded by the codec it names from the
 * bytes after the framer's, with the flag input it binds from the frame; each
 * entry of the list a row names is an event of its own; and a value its codec
 * refuses is handed to `refused` and raises no event of that row, while the
 * other rows still hold for the frame. */
static void a_row_decodes_its_value_behind_the_framer_and_each_entry_of_its_list_is_an_event(void) {
    static const uint8_t narrow[] = {0x01, 0x01, 0x00, 0x2A};
    static const uint8_t wide[] = {0x11, 0x03, 0x00, 0x2B, 0x34, 0x12};
    static const uint8_t items[] = {0x03, 0x05, 0x00, 0x02, 0x01, 0x00, 0x02, 0x00};
    static const uint8_t short_list[] = {0x03, 0x03, 0x00, 0x02, 0x07, 0x00};
    wire_t wire;
    link_events_session_link_t link;
    session_heard_t heard;
    size_t injected;
    memset(&wire, 0, sizeof wire);
    memset(&heard, 0, sizeof heard);
    wire_push(&wire, narrow, sizeof narrow);
    wire_push(&wire, wide, sizeof wide);
    wire_push(&wire, items, sizeof items);
    wire_push(&wire, short_list, sizeof short_list);
    link_events_session_link_init(&link, loopback_on(&wire));

    injected = link_events_session_link_pump(&link, 0, heard_session, session_refused, &heard);

    CHECK(injected == 8 && heard.count == 8, "two events for each greeting, three for the list, one for the short");
    CHECK(heard.events[0] == LINK_EVENTS_SESSION_INBOUND_SESSION_GREETING && heard.peers[0] == 0x2A &&
              heard.versions[0] == -1,
          "the narrow greeting holds its peer alone");
    CHECK(heard.events[1] == LINK_EVENTS_SESSION_INBOUND_SESSION_FRAME && heard.msg_ids[1] == 0x01,
          "the frame row raises its event for the narrow greeting");
    CHECK(heard.events[2] == LINK_EVENTS_SESSION_INBOUND_SESSION_GREETING && heard.peers[2] == 0x2B &&
              heard.versions[2] == 0x1234,
          "the wide greeting holds its version, little-endian");
    CHECK(heard.events[3] == LINK_EVENTS_SESSION_INBOUND_SESSION_FRAME && heard.msg_ids[3] == 0x11,
          "the frame row raises its event for the wide greeting");
    CHECK(heard.events[4] == LINK_EVENTS_SESSION_INBOUND_SESSION_ITEM && heard.seqs[4] == 1 &&
              heard.events[5] == LINK_EVENTS_SESSION_INBOUND_SESSION_ITEM && heard.seqs[5] == 2,
          "each entry of the list is an event, in the order of the list");
    CHECK(heard.events[6] == LINK_EVENTS_SESSION_INBOUND_SESSION_FRAME && heard.msg_ids[6] == 0x03,
          "the frame row raises its event for the list");
    CHECK(heard.events[7] == LINK_EVENTS_SESSION_INBOUND_SESSION_FRAME && heard.msg_ids[7] == 0x03,
          "the frame row still holds for the short list");
    CHECK(heard.refused == 1, "the short list is refused by its codec alone");
}

/* ── A batching link (docs/adr/0111, D3 and D4) ───────────────────────── */

/* A lending stack: each range it is lent goes onto its record as it lies in
 * its slot, and the stack holds the slot until the test says the medium is
 * done with it. */
typedef struct {
    frame_t sent[WIRE_FRAMES];
    size_t sent_count;
    sce_slot_handle_t held[WIRE_FRAMES];
    size_t held_count;
    sce_slot_handle_t done[WIRE_FRAMES];
    size_t done_count;
} lender_t;

static bool lender_accepts(void *self) {
    (void)self;
    return true;
}

static LendOutcome_t lender_send(void *self, sce_slot_handle_t index, sce_forge_link_tx_frame_t range) {
    lender_t *lender = (lender_t *)self;
    frame_t *sent = &lender->sent[lender->sent_count % WIRE_FRAMES];
    memcpy(sent->bytes, range.data, range.len);
    sent->len = range.len;
    ++lender->sent_count;
    lender->held[lender->held_count % WIRE_FRAMES] = index;
    ++lender->held_count;
    return LEND_OUTCOME_HELD;
}

static LendOutcome_t lender_finished(void *self, sce_slot_handle_t index) {
    lender_t *lender = (lender_t *)self;
    for (size_t at = 0; at < lender->done_count; ++at) {
        if (lender->done[at].idx == index.idx) {
            return LEND_OUTCOME_DONE;
        }
    }
    return LEND_OUTCOME_HELD;
}

static const sce_link_stack_ops_t LENDER_OPS = {lender_accepts, lender_send, lender_finished};

/* The medium is done with every frame the world holds. */
static void lender_finish(lender_t *lender) {
    for (size_t at = 0; at < lender->held_count; ++at) {
        lender->done[at] = lender->held[at];
    }
    lender->done_count = lender->held_count;
    lender->held_count = 0u;
}

static bool lent_is(const lender_t *lender, size_t index, const uint8_t *bytes, size_t len) {
    return index < lender->sent_count && lender->sent[index].len == len &&
           memcmp(lender->sent[index].bytes, bytes, len) == 0;
}

/* A streamed instance whose frames are at most 32 bytes, in slots of 64. */
static sce_link_opened_t streamed(void) {
    sce_link_opened_t opened;
    opened.slot_len = 64u;
    opened.frame_limit = 32u;
    opened.streamed = true;
    return opened;
}

/* The channel of the batching link: its pool of two slots of 64 bytes over
 * storage the test holds, and room for two instances. */
typedef struct {
    _Alignas(32) uint8_t arena[128];
    link_events_tx_pool_over_t pool;
    sce_link_place_t places[2];
    sce_link_batch_t batches[LINK_EVENTS_BATCHING_BATCHES(2)];
    sce_link_armed_t armed[LINK_EVENTS_BATCHING_ARMED(2)];
    sce_link_channel_t channel;
} batching_t;

static bool batching_init(batching_t *batching) {
    memset(batching, 0, sizeof *batching);
    if (!link_events_tx_pool_init_over(&batching->pool, batching->arena, sizeof batching->arena, 2u, 64u)) {
        return false;
    }
    link_events_batching_channel_init(&batching->channel, &batching->pool, batching->places, 2u, batching->batches,
                                      batching->armed);
    return true;
}

/* The fixture that ends explicitly: an instance's batches, built in slots the
 * pool lends, are taken by a lending world in strict priority of their stage
 * with the stream's length in front, the slots return when the world is done,
 * and the close the machine asked is completed by the host's. */
static void a_batching_instance_sends_its_batches_and_ends_by_the_host_s_close(void) {
    static const uint8_t lower[] = {3, 0, 1, 2, 0};
    static const uint8_t higher[] = {5, 0, 1, 2, 0, 9, 4};
    static batching_t batching;
    lender_t lender;
    link_lend_t lend;
    link_lend_world_t world;
    link_events_frame_t header;
    link_events_query_t query;
    sce_link_instance_t instance;
    sce_link_pumped_t pumped;
    sce_link_key_t key;
    sce_link_event_t event;
    memset(&lender, 0, sizeof lender);
    memset(&header, 0, sizeof header);
    memset(&query, 0, sizeof query);
    header.msg_id = 1;
    header.payload_len = 2;
    query.query_id = 9;
    query.window = 4;
    CHECK(batching_init(&batching), "the pool is made over two slots of 64 bytes");
    CHECK(sce_link_open(&batching.channel, streamed(), &instance), "a place");

    CHECK(sce_link_open_batch(&batching.channel, instance.key, 1,
                              link_events_batching_message_scout_frame_send(&header)) == SCE_LINK_TX_OK,
          "the second stage opens its batch with the header");
    CHECK(sce_link_append(&batching.channel, instance.key, 1, link_events_batching_message_scout_query_send(&query)) ==
              SCE_LINK_TX_OK,
          "the query is appended");
    CHECK(sce_link_arm(&batching.channel, instance.key, 1) == SCE_LINK_TX_OK, "the second stage arms");
    CHECK(sce_link_open_batch(&batching.channel, instance.key, 0,
                              link_events_batching_message_scout_frame_send(&header)) == SCE_LINK_TX_OK,
          "the first stage opens its batch");
    CHECK(sce_link_arm(&batching.channel, instance.key, 0) == SCE_LINK_TX_OK, "the first stage arms");
    CHECK(link_events_tx_pool_over_free_count(&batching.pool) == 0u, "both slots are armed");

    sce_link_lend_world_init(&world, &LENDER_OPS, &lender);
    CHECK(link_lend_init(&lend, &world) == INIT_OUTCOME_READY, "the lending body's init is never refused");
    pumped = sce_link_pump(&instance, &lend, &world);
    CHECK(pumped.taken == 2u && pumped.completed == 0u, "both frames are lent and held");
    CHECK(lent_is(&lender, 0, lower, sizeof lower), "the lower stage first, behind its length");
    CHECK(lent_is(&lender, 1, higher, sizeof higher), "then the higher, behind its length");
    CHECK(link_events_tx_pool_over_free_count(&batching.pool) == 0u, "a held frame keeps its slot");
    lender_finish(&lender);
    CHECK(sce_link_pump(&instance, &lend, &world).completed == 2u, "the world is done with both");
    CHECK(link_events_tx_pool_over_free_count(&batching.pool) == 2u, "both slots are free again");

    CHECK(!sce_link_close_due(&instance), "nothing asked the close yet");
    CHECK(sce_link_ask_close(&batching.channel, instance.key, false) == SCE_LINK_TX_OK, "the machine asks the close");
    CHECK(sce_link_arm(&batching.channel, instance.key, 0) == SCE_LINK_TX_STALE_LINK,
          "an asked instance answers staleLink");
    CHECK(sce_link_close_due(&instance), "nothing is armed, so the close is due");
    link_events_batching_close(&instance, SCE_LINK_CAUSE_HOST);
    CHECK(instance.channel == NULL, "a closed instance names no channel");

    CHECK(sce_link_next_event(&batching.channel, &key, &event), "the closed record is posted");
    CHECK(event.kind == SCE_LINK_EVENT_CLOSED && event.closed.reason == SCE_LINK_CLOSE_ASKED &&
              event.closed.unsent == 0u,
          "the reason is the machine's, and nothing went unsent");
    CHECK(strcmp(link_events_batching_event_name(&event), "link.closed") == 0, "the closed event keeps its name");
    CHECK(!sce_link_next_event(&batching.channel, &key, &event), "the closed record is the last event");
    CHECK(sce_link_open_batch(&batching.channel, instance.key, 0,
                              link_events_batching_message_scout_frame_send(&header)) == SCE_LINK_TX_STALE_LINK,
          "the key of an ended instance is stale");
    CHECK(link_events_tx_pool_over_ownership_violations(&batching.pool) == 0u, "no slot was misused");
}

/* The copying driver lends as it sends: a frame is done when its tx returns.
 * Its slot's return tells the instance whose open found the pool exhausted,
 * and the instance whose armed slots were all taken while it holds an open
 * batch is told it is idle; the machine's discarding close returns what was
 * armed unsent. */
static void a_returned_slot_tells_the_exhausted_instance_and_a_drained_one_is_idle(void) {
    static const uint8_t lower[] = {3, 0, 1, 2, 0};
    static batching_t batching;
    wire_t wire;
    sce_forge_link_t driver;
    link_lend_t lend;
    link_lend_world_t world;
    link_events_frame_t header;
    sce_link_instance_t busy;
    sce_link_instance_t waiting;
    sce_link_pumped_t pumped;
    sce_link_key_t key;
    sce_link_event_t event;
    memset(&wire, 0, sizeof wire);
    memset(&header, 0, sizeof header);
    header.msg_id = 1;
    header.payload_len = 2;
    driver = loopback_on(&wire);
    CHECK(batching_init(&batching), "the pool is made over two slots of 64 bytes");
    CHECK(sce_link_open(&batching.channel, streamed(), &busy), "a place");
    CHECK(sce_link_open(&batching.channel, streamed(), &waiting), "another place");

    CHECK(sce_link_open_batch(&batching.channel, busy.key, 0, link_events_batching_message_scout_frame_send(&header)) ==
              SCE_LINK_TX_OK,
          "the first stage opens");
    CHECK(sce_link_open_batch(&batching.channel, busy.key, 1, link_events_batching_message_scout_frame_send(&header)) ==
              SCE_LINK_TX_OK,
          "the second stage opens");
    CHECK(sce_link_open_batch(&batching.channel, waiting.key, 0,
                              link_events_batching_message_scout_frame_send(&header)) == SCE_LINK_TX_POOL_EXHAUSTED,
          "no slot is left for the other instance");
    CHECK(sce_link_open_batch(&batching.channel, busy.key, 2, link_events_batching_message_scout_frame_send(&header)) ==
              SCE_LINK_TX_NO_OPEN_BATCH,
          "a stage past the link's count opens no batch");
    CHECK(sce_link_arm(&batching.channel, busy.key, 0) == SCE_LINK_TX_OK, "the first stage arms");

    sce_link_copying_world(&world, &driver);
    CHECK(link_lend_init(&lend, &world) == INIT_OUTCOME_READY, "the lending body's init is never refused");
    pumped = sce_link_pump(&busy, &lend, &world);
    CHECK(pumped.taken == 1u && pumped.completed == 1u, "the copying driver is done at once");
    CHECK(sent_is(&wire, 0, lower, sizeof lower), "the frame is on the wire behind its length");

    CHECK(sce_link_next_event(&batching.channel, &key, &event) && sce_link_key_eq(key, busy.key) &&
              event.kind == SCE_LINK_EVENT_IDLE,
          "the drained instance with an open batch is idle");
    CHECK(strcmp(link_events_batching_event_name(&event), "link.idle") == 0, "the idle event keeps its name");
    CHECK(sce_link_next_event(&batching.channel, &key, &event) && sce_link_key_eq(key, waiting.key) &&
              event.kind == SCE_LINK_EVENT_ROOM,
          "the exhausted instance is told of the room");
    CHECK(strcmp(link_events_batching_event_name(&event), "link.room") == 0, "the room event keeps its name");
    CHECK(!sce_link_next_event(&batching.channel, &key, &event), "nothing else is posted");

    CHECK(sce_link_arm(&batching.channel, busy.key, 1) == SCE_LINK_TX_OK, "the second stage arms");
    CHECK(sce_link_ask_close(&batching.channel, busy.key, true) == SCE_LINK_TX_OK, "the machine discards");
    CHECK(sce_link_close_due(&busy), "a discarding close is due at once");
    CHECK(link_events_tx_pool_over_free_count(&batching.pool) == 2u, "what was armed is back in the pool");
    link_events_batching_close(&busy, SCE_LINK_CAUSE_HOST);
    link_events_batching_close(&waiting, SCE_LINK_CAUSE_PEER);
    CHECK(sce_link_next_event(&batching.channel, &key, &event) && sce_link_key_eq(key, busy.key) &&
              event.kind == SCE_LINK_EVENT_CLOSED && event.closed.reason == SCE_LINK_CLOSE_DISCARDED &&
              event.closed.unsent == 1u,
          "the discarded instance counts its armed slot unsent");
    CHECK(sce_link_next_event(&batching.channel, &key, &event) && sce_link_key_eq(key, waiting.key) &&
              event.kind == SCE_LINK_EVENT_CLOSED && event.closed.reason == SCE_LINK_CLOSE_PEER &&
              event.closed.unsent == 0u,
          "the host's own close names its cause");
}

int main(void) {
    a_pump_injects_every_row_that_holds();
    a_send_through_the_pool_is_the_frame_the_next_pump_reads();
    a_send_without_a_pool_encodes_into_a_buffer();
    a_row_decodes_its_value_behind_the_framer_and_each_entry_of_its_list_is_an_event();
    a_batching_instance_sends_its_batches_and_ends_by_the_host_s_close();
    a_returned_slot_tells_the_exhausted_instance_and_a_drained_one_is_idle();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    return 0;
}
