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
 * driver is what the next pump reads. The links that receive into a receive
 * pool (docs/adr/0111, D2 and D4, amendment of 2026-12-08) are pumped over a
 * pool of the pool's lending type, over storage the test holds, and a world
 * that writes where it is told.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "link_events_batching_over.h"
#include "link_events_blocking.h"
#include "link_events_counted.h"
#include "link_events_direct.h"
#include "link_events_gathered_blocking_over.h"
#include "link_events_gathered_datagram_over.h"
#include "link_events_gathered_over.h"
#include "link_events_header.h"
#include "link_events_judged.h"
#include "link_events_pooled.h"
#include "link_events_session.h"
#include "link_events_stream.h"
#include "link_events_stream_blocking.h"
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

static void refused_pooled(void *ctx, const link_events_pooled_refusal_t *refusal) {
    (void)refusal;
    ++((heard_t *)ctx)->refused;
}

static void refused_direct(void *ctx, const link_events_direct_refusal_t *refusal) {
    (void)refusal;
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

    injected = link_events_pooled_link_pump(&link, 250, heard_pooled, refused_pooled, &heard);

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

    injected = link_events_pooled_link_pump(&link, 0, heard_pooled, refused_pooled, &heard);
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
    CHECK(link_events_direct_link_pump(&link, 0, heard_direct, refused_direct, &heard) == 1,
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

static void session_refused(void *ctx, const link_events_session_refusal_t *refusal) {
    (void)refusal;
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

/* ── A stream its framer's header frames (docs/adr/0111, amendment of
 * 2026-12-07) ─────────────────────────────────────────────────────────── */

/* A driver whose receive side hands the bytes of one stream in pieces of
 * `piece` bytes, which split frames and headers where they fall. */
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

/* What a pump of a stream link read, in the order it read it: each event, or
 * each refusal with its path, reason, codec status, the framer's value of its
 * header where it read it (`header` -1 otherwise), how many bytes it had read
 * and, for a link whose header can be refused, whether it closes.
 * `room` is where the pump reads its frames, where a test says it: a message's
 * body is then looked for in it, and `viewed` says it lies there, `bodies`
 * where, `body_lens` how long it is and `edges` its first byte and its
 * last. */
#define STREAM_HEARD 8

typedef struct {
    const uint8_t *room;
    size_t room_len;
    char kinds[STREAM_HEARD]; /* 'e' an event, 'r' a refusal */
    int values[STREAM_HEARD]; /* an event's value; a refusal's header */
    bool viewed[STREAM_HEARD];
    size_t bodies[STREAM_HEARD];
    size_t body_lens[STREAM_HEARD];
    int edges[STREAM_HEARD]; /* a body's first byte, then its last */
    int paths[STREAM_HEARD];
    int reasons[STREAM_HEARD];
    sce_forge_codec_status_t statuses[STREAM_HEARD];
    size_t offsets[STREAM_HEARD];
    bool closes[STREAM_HEARD];
    size_t count;
} stream_heard_t;

static size_t stream_heard_next(stream_heard_t *heard) {
    return heard->count < STREAM_HEARD ? heard->count++ : STREAM_HEARD - 1u;
}

static void heard_stream(void *ctx, const link_events_stream_received_t *received,
                         const stream_header_frame_t *decoded) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    (void)decoded;
    heard->kinds[at] = 'e';
    heard->values[at] = -2;
    if (received->event == LINK_EVENTS_STREAM_INBOUND_STREAM_MESSAGE) {
        /* docs/adr/0111, amendment of 2026-12-08: the message's body is a view
         * of the frame, where the link received it. */
        const sce_forge_bytes_view_t body = received->value.ev_stream_message->body;
        const uintptr_t start = (uintptr_t)(const void *)heard->room;
        const uintptr_t where = (uintptr_t)(const void *)body.data;
        heard->values[at] = (int)received->value.ev_stream_message->address;
        heard->viewed[at] =
            heard->room != NULL && body.data != NULL && where >= start && where - start < heard->room_len;
        heard->bodies[at] = heard->viewed[at] ? (size_t)(where - start) : 0u;
        heard->body_lens[at] = body.len;
        heard->edges[at] = body.len != 0u ? ((int)body.data[0] << 8) | (int)body.data[body.len - 1u] : -1;
    }
}

static void refused_stream(void *ctx, const link_events_stream_refusal_t *refusal) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    heard->kinds[at] = 'r';
    heard->values[at] = refusal->header != NULL ? (int)refusal->header->payload_type : -1;
    heard->paths[at] = (int)refusal->path;
    heard->reasons[at] = (int)refusal->reason;
    heard->statuses[at] = refusal->status;
}

/* A frame of the consumer's protocol into `out`: version, its inverse, the
 * type, the length of the payload after the header, big-endian, and `len`
 * bytes of `fill`. Returns its length. */
static size_t header_frame(uint8_t *out, uint16_t payload_type, uint8_t fill, size_t len) {
    out[0] = 0x5A;
    out[1] = 0xA5;
    out[2] = (uint8_t)(payload_type >> 8);
    out[3] = (uint8_t)payload_type;
    out[4] = (uint8_t)(len >> 24);
    out[5] = (uint8_t)(len >> 16);
    out[6] = (uint8_t)(len >> 8);
    out[7] = (uint8_t)len;
    memset(out + 8, fill, len);
    return 8u + len;
}

/* A stream its framer's header frames is read by the length the header
 * states, in whatever pieces it comes. A frame whose header states a length
 * past the slot is read past without being stored and refused as oversize,
 * and the frames after it decode as any other; a frame no row holds for and a
 * value a row's codec refuses are each consumed whole. The consumer's framer
 * reads its payload too, so no header alone is refused: the link has no path
 * for a lost boundary, and its refusal says nothing of closing. */
static void a_stream_is_read_by_the_length_its_framer_s_header_states(void) {
    static const uint8_t message[] = {0x01, 0x23, 0xAA, 0xBB, 0xCC, 0xDD};
    uint8_t bytes[128];
    size_t len = 0;
    stream_t stream;
    link_events_stream_link_t link;
    stream_heard_t heard;
    uint8_t slot[32];
    size_t injected;
    len += header_frame(bytes + len, 1, 0, 0);
    len += header_frame(bytes + len, 2, 0, sizeof message);
    memcpy(bytes + len - sizeof message, message, sizeof message);
    len += header_frame(bytes + len, 2, 0x77, 40); /* past the 32-byte slot */
    len += header_frame(bytes + len, 3, 0xEE, 1);  /* a type no row reads */
    len += header_frame(bytes + len, 2, 0x01, 1);  /* too short for its address */
    len += header_frame(bytes + len, 1, 0, 0);
    memset(&heard, 0, sizeof heard);
    heard.room = slot;
    heard.room_len = sizeof slot;
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = 5;
    link_events_stream_link_init(&link, stream_on(&stream));

    injected = link_events_stream_link_pump(&link, slot, sizeof slot, 0, heard_stream, refused_stream, &heard);

    CHECK(injected == 3 && heard.count == 6, "three events and three refusals, in the stream's order");
    CHECK(heard.kinds[0] == 'e' && heard.values[0] == -2, "the keepalive first");
    CHECK(heard.kinds[1] == 'e' && heard.values[1] == 0x0123, "the message, decoded behind the header");
    CHECK(heard.viewed[1] && heard.bodies[1] == 10u && heard.body_lens[1] == 4u && heard.edges[1] == 0xAADD,
          "its body is lent where the frame was read, behind the header and the address, and copied nowhere");
    CHECK(heard.kinds[2] == 'r' && heard.paths[2] == LINK_EVENTS_STREAM_REFUSAL_PATH_STREAM_HEADER_FRAME &&
              heard.reasons[2] == LINK_EVENTS_STREAM_REFUSAL_REASON_OVERSIZE && heard.values[2] == -1,
          "the oversize frame is read past, and the instance stays open");
    CHECK(heard.kinds[3] == 'r' && heard.paths[3] == LINK_EVENTS_STREAM_REFUSAL_PATH_NO_ROW &&
              heard.reasons[3] == LINK_EVENTS_STREAM_REFUSAL_REASON_UNMATCHED && heard.values[3] == 3,
          "a type no row reads is consumed whole");
    CHECK(heard.kinds[4] == 'r' && heard.paths[4] == LINK_EVENTS_STREAM_REFUSAL_PATH_STREAM_HEADER_MESSAGE &&
              heard.reasons[4] == LINK_EVENTS_STREAM_REFUSAL_REASON_CODEC &&
              heard.statuses[4] == SCE_FORGE_CODEC_NEED_MORE_BYTES && heard.values[4] == 2,
          "a message its codec refuses is consumed whole");
    CHECK(heard.kinds[5] == 'e' && heard.values[5] == -2, "the keepalive after them is read as any other");
    CHECK(stream.at == stream.len, "the whole stream is read");
}

static void heard_counted(void *ctx, const link_events_counted_received_t *received,
                          const link_events_frame_t *decoded) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    (void)decoded;
    heard->kinds[at] = 'e';
    heard->values[at] = (int)received->value.ev_counted_frame->msg_id;
}

static void refused_counted(void *ctx, const link_events_counted_refusal_t *refusal) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    heard->kinds[at] = 'r';
    heard->values[at] = refusal->header != NULL ? (int)refusal->header->msg_id : -1;
    heard->paths[at] = (int)refusal->path;
    heard->reasons[at] = (int)refusal->reason;
    heard->statuses[at] = refusal->status;
    heard->closes[at] = refusal->closes;
}

/* A framer that is its header alone judges each header, and a length that
 * counts the whole frame and is shorter than the header is a header refused:
 * its refusal carries the framer's value and closes the instance, and nothing
 * after it is read. An oversize frame's refusal carries the framer's value of
 * its header. */
static void a_header_refused_loses_the_stream_and_closes_the_instance(void) {
    uint8_t bytes[64];
    size_t len = 0;
    stream_t stream;
    link_events_counted_link_t link;
    stream_heard_t heard;
    uint8_t slot[16];
    size_t injected;
    static const uint8_t first[] = {0x07, 5, 0, 0xAA, 0xBB};
    static const uint8_t oversize[] = {0x09, 40, 0}; /* forty bytes, past the slot */
    static const uint8_t bare[] = {0x0A, 3, 0};      /* a frame of its header alone */
    static const uint8_t short_length[] = {0x08, 2, 0};
    static const uint8_t never[] = {0x0B, 3, 0};
    memcpy(bytes + len, first, sizeof first);
    len += sizeof first;
    memcpy(bytes + len, oversize, sizeof oversize);
    len += sizeof oversize;
    memset(bytes + len, 0x55, 37);
    len += 37;
    memcpy(bytes + len, bare, sizeof bare);
    len += sizeof bare;
    memcpy(bytes + len, short_length, sizeof short_length);
    len += sizeof short_length;
    memcpy(bytes + len, never, sizeof never);
    len += sizeof never;
    memset(&heard, 0, sizeof heard);
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = 4;
    link_events_counted_link_init(&link, stream_on(&stream));

    injected = link_events_counted_link_pump(&link, slot, sizeof slot, 0, heard_counted, refused_counted, &heard);

    CHECK(injected == 2 && heard.count == 4, "two frames and two refusals");
    CHECK(heard.kinds[0] == 'e' && heard.values[0] == 0x07, "the first frame");
    CHECK(heard.kinds[1] == 'r' && heard.paths[1] == LINK_EVENTS_COUNTED_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard.reasons[1] == LINK_EVENTS_COUNTED_REFUSAL_REASON_OVERSIZE && heard.values[1] == 0x09 &&
              !heard.closes[1],
          "the oversize frame is read past, its header's value carried");
    CHECK(heard.kinds[2] == 'e' && heard.values[2] == 0x0A, "a frame of its header alone after it");
    CHECK(heard.kinds[3] == 'r' && heard.paths[3] == LINK_EVENTS_COUNTED_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard.reasons[3] == LINK_EVENTS_COUNTED_REFUSAL_REASON_CODEC &&
              heard.statuses[3] == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE && heard.values[3] == 0x08 && heard.closes[3],
          "a length shorter than the header is a header refused, which closes the instance");
    CHECK(link_events_counted_link_is_lost(&link), "the refused header lost the stream");
    CHECK(link_events_counted_link_pump(&link, slot, sizeof slot, 0, heard_counted, refused_counted, &heard) == 0 &&
              heard.count == 4,
          "a lost stream reads nothing more");
}

static void heard_header(void *ctx, const link_events_header_received_t *received, const link_events_frame_t *decoded) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    (void)decoded;
    heard->kinds[at] = 'e';
    heard->values[at] = (int)received->value.ev_header_frame->msg_id;
}

static void refused_header(void *ctx, const link_events_header_refusal_t *refusal) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    heard->kinds[at] = 'r';
    heard->values[at] = refusal->header != NULL ? (int)refusal->header->msg_id : -1;
    heard->paths[at] = (int)refusal->path;
    heard->reasons[at] = (int)refusal->reason;
    heard->statuses[at] = refusal->status;
    heard->offsets[at] = refusal->offset;
}

/* A framer whose decode of a header refuses none, its length counting what
 * follows, reads every header as a frame: the link has no path for a lost
 * boundary, and its refusal says nothing of closing. A slot that cannot hold a
 * header is refused as oversize before any byte of the stream is taken, and a
 * slot that can then reads the stream from its start. A frame past the slot is
 * read past, refused with the framer's value of its header. */
static void a_stream_whose_header_nothing_refuses_reads_every_header_as_a_frame(void) {
    uint8_t bytes[64];
    size_t len = 0;
    stream_t stream;
    link_events_header_link_t link;
    stream_heard_t heard;
    uint8_t short_slot[2];
    uint8_t slot[16];
    size_t injected;
    static const uint8_t first[] = {0x01, 2, 0, 0xAA, 0xBB};
    static const uint8_t oversize[] = {0x02, 40, 0}; /* forty bytes of payload, past the slot */
    static const uint8_t last[] = {0xFF, 0, 0};      /* every pattern of a header is a frame */
    memcpy(bytes + len, first, sizeof first);
    len += sizeof first;
    memcpy(bytes + len, oversize, sizeof oversize);
    len += sizeof oversize;
    memset(bytes + len, 0x55, 40);
    len += 40;
    memcpy(bytes + len, last, sizeof last);
    len += sizeof last;
    memset(&heard, 0, sizeof heard);
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = 4;
    link_events_header_link_init(&link, stream_on(&stream));

    injected =
        link_events_header_link_pump(&link, short_slot, sizeof short_slot, 0, heard_header, refused_header, &heard);

    CHECK(injected == 0 && heard.count == 1 && heard.kinds[0] == 'r' &&
              heard.paths[0] == LINK_EVENTS_HEADER_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard.reasons[0] == LINK_EVENTS_HEADER_REFUSAL_REASON_OVERSIZE && heard.values[0] == -1 &&
              heard.offsets[0] == 0u,
          "a slot that cannot hold a header is refused as oversize");
    CHECK(stream.at == 0u, "nothing of the stream is taken into a slot that cannot hold a header");

    memset(&heard, 0, sizeof heard);
    injected = link_events_header_link_pump(&link, slot, sizeof slot, 0, heard_header, refused_header, &heard);

    CHECK(injected == 2 && heard.count == 3, "two frames and one refusal");
    CHECK(heard.kinds[0] == 'e' && heard.values[0] == 0x01, "the first frame, from the stream's start");
    CHECK(heard.kinds[1] == 'r' && heard.paths[1] == LINK_EVENTS_HEADER_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard.reasons[1] == LINK_EVENTS_HEADER_REFUSAL_REASON_OVERSIZE && heard.values[1] == 0x02 &&
              heard.offsets[1] == 3u,
          "the oversize frame is read past, its header's value carried");
    CHECK(heard.kinds[2] == 'e' && heard.values[2] == 0xFF, "the frame after it is read as any other");
    CHECK(stream.at == stream.len, "the whole stream is read");
}

static void heard_judged(void *ctx, const link_events_judged_received_t *received,
                         const link_events_kinded_frame_t *decoded) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    (void)decoded;
    heard->kinds[at] = 'e';
    heard->values[at] = (int)received->value.ev_judged_frame->payload_len;
}

static void refused_judged(void *ctx, const link_events_judged_refusal_t *refusal) {
    stream_heard_t *heard = (stream_heard_t *)ctx;
    size_t at = stream_heard_next(heard);
    heard->kinds[at] = 'r';
    heard->values[at] = refusal->header != NULL ? (int)refusal->header->payload_len : -1;
    heard->paths[at] = (int)refusal->path;
    heard->reasons[at] = (int)refusal->reason;
    heard->statuses[at] = refusal->status;
    heard->closes[at] = refusal->closes;
}

/* A framer whose closed enum can refuse a header judges each one by its
 * decode, and the decode's own status is the lost header's: its refusal closes
 * the instance, and nothing after it is read. A length counts what follows, so
 * a frame past the slot is read past first, with the framer's value of its
 * header. */
static void a_header_its_framer_refuses_loses_the_stream_with_the_framer_s_refusal(void) {
    uint8_t bytes[64];
    size_t len = 0;
    stream_t stream;
    link_events_judged_link_t link;
    stream_heard_t heard;
    uint8_t slot[16];
    size_t injected;
    static const uint8_t ping[] = {0x01, 0, 0};
    static const uint8_t two[] = {0x02, 2, 0, 0xAA, 0xBB};
    static const uint8_t oversize[] = {0x02, 40, 0};        /* forty bytes of payload, past the slot */
    static const uint8_t undeclared[] = {0x07, 1, 0, 0xCC}; /* a kind no variant declares */
    static const uint8_t never[] = {0x01, 0, 0};
    memcpy(bytes + len, ping, sizeof ping);
    len += sizeof ping;
    memcpy(bytes + len, two, sizeof two);
    len += sizeof two;
    memcpy(bytes + len, oversize, sizeof oversize);
    len += sizeof oversize;
    memset(bytes + len, 0x55, 40);
    len += 40;
    memcpy(bytes + len, undeclared, sizeof undeclared);
    len += sizeof undeclared;
    memcpy(bytes + len, never, sizeof never);
    len += sizeof never;
    memset(&heard, 0, sizeof heard);
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = 4;
    link_events_judged_link_init(&link, stream_on(&stream));

    injected = link_events_judged_link_pump(&link, slot, sizeof slot, 0, heard_judged, refused_judged, &heard);

    CHECK(injected == 2 && heard.count == 4, "two frames and two refusals");
    CHECK(heard.kinds[0] == 'e' && heard.values[0] == 0, "the ping");
    CHECK(heard.kinds[1] == 'e' && heard.values[1] == 2, "the frame of two bytes");
    CHECK(heard.kinds[2] == 'r' && heard.paths[2] == LINK_EVENTS_JUDGED_REFUSAL_PATH_LINK_EVENTS_KINDED_FRAME &&
              heard.reasons[2] == LINK_EVENTS_JUDGED_REFUSAL_REASON_OVERSIZE && heard.values[2] == 40 &&
              !heard.closes[2],
          "the oversize frame is read past, its header's value carried");
    CHECK(heard.kinds[3] == 'r' && heard.paths[3] == LINK_EVENTS_JUDGED_REFUSAL_PATH_LINK_EVENTS_KINDED_FRAME &&
              heard.reasons[3] == LINK_EVENTS_JUDGED_REFUSAL_REASON_CODEC &&
              heard.statuses[3] == SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE && heard.values[3] == -1 && heard.closes[3],
          "a kind no variant declares is the framer's refusal, which closes the instance");
    CHECK(link_events_judged_link_is_lost(&link), "the refused header lost the stream");
    CHECK(stream.at < stream.len, "nothing after the refused header is read");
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

/* ── A receive path that stops where its consumer has no room
 * (docs/adr/0111, D2: `<sce:backpressure>block</sce:backpressure>`) ─────── */

/* A consumer with room for `room` events: each event it took with the value
 * it carries, in the order it took them, how many times it was offered one,
 * and where each refusal it was handed was refused. */
#define BLOCKING_HEARD 12

typedef struct {
    size_t room;
    link_events_blocking_inbound_t events[BLOCKING_HEARD];
    unsigned values[BLOCKING_HEARD];
    size_t count;
    size_t offered;
    link_events_blocking_refusal_path_t paths[BLOCKING_HEARD];
    size_t refused;
} blocking_heard_t;

static bool heard_blocking(void *ctx, const link_events_blocking_received_t *received,
                           const link_events_frame_t *decoded) {
    blocking_heard_t *heard = (blocking_heard_t *)ctx;
    size_t at = heard->count;
    (void)decoded;
    ++heard->offered;
    if (heard->room == 0u || at >= BLOCKING_HEARD) {
        return false;
    }
    --heard->room;
    heard->events[at] = received->event;
    if (received->event == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_GREETING) {
        heard->values[at] = received->value.ev_blocking_greeting->peer;
    } else if (received->event == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_ITEM) {
        heard->values[at] = received->value.ev_blocking_item->seq;
    } else {
        heard->values[at] = received->value.ev_blocking_list->msg_id;
    }
    ++heard->count;
    return true;
}

static void refused_blocking(void *ctx, const link_events_blocking_refusal_t *refusal) {
    blocking_heard_t *heard = (blocking_heard_t *)ctx;
    if (heard->refused < BLOCKING_HEARD) {
        heard->paths[heard->refused] = refusal->path;
    }
    ++heard->refused;
}

/* The path stops at the first event its consumer does not take and keeps the
 * frame: the next pump offers that event again, before it gives the driver
 * its tick or asks it for a frame, whose bytes the driver holds only until
 * then. What the frame handed on before it stopped, an event or a refusal,
 * is not handed on again, and the frames behind it are read once it is
 * delivered to its end, so the consumer takes everything, in the wire's
 * order. */
static void a_link_that_blocks_stops_at_the_event_its_consumer_did_not_take(void) {
    static const uint8_t items[] = {0x03, 0x05, 0x00, 0x02, 0x01, 0x00, 0x02, 0x00};
    static const uint8_t short_list[] = {0x03, 0x03, 0x00, 0x02, 0x07, 0x00};
    static const uint8_t no_row[] = {0x07, 0x00, 0x00};
    static const uint8_t greeting[] = {0x01, 0x01, 0x00, 0x2A};
    wire_t wire;
    link_events_blocking_link_t link;
    blocking_heard_t heard;
    size_t injected;
    memset(&wire, 0, sizeof wire);
    memset(&heard, 0, sizeof heard);
    wire_push(&wire, items, sizeof items);
    wire_push(&wire, short_list, sizeof short_list);
    wire_push(&wire, no_row, sizeof no_row);
    wire_push(&wire, greeting, sizeof greeting);
    link_events_blocking_link_init(&link, loopback_on(&wire));
    CHECK(!link_events_blocking_link_is_blocked(&link), "a link just built holds no frame");

    /* Room for one event: the first item of the list. */
    heard.room = 1;
    injected = link_events_blocking_link_pump(&link, 11, heard_blocking, refused_blocking, &heard);
    CHECK(injected == 1 && heard.count == 1 && heard.offered == 2, "the first item is taken, the second offered");
    CHECK(link_events_blocking_link_is_blocked(&link), "the path holds the frame it stopped at");
    CHECK(wire.head == 1 && wire.last_deadline == 11, "the driver was ticked once and asked for one frame");

    /* No room: the same event is offered again, and nothing else is done. */
    injected = link_events_blocking_link_pump(&link, 22, heard_blocking, refused_blocking, &heard);
    CHECK(injected == 0 && heard.count == 1 && heard.offered == 3, "the second item is offered again, alone");
    CHECK(link_events_blocking_link_is_blocked(&link) && wire.head == 1 && wire.last_deadline == 11,
          "the driver is given no tick and asked for nothing while its frame is held");

    /* Room for two: the second item and the event after the list. The next
     * frame's list is short of an item: its codec's refusal is handed on, and
     * the event after it stops the path. */
    heard.room = 2;
    injected = link_events_blocking_link_pump(&link, 33, heard_blocking, refused_blocking, &heard);
    CHECK(injected == 2 && heard.count == 3 && heard.offered == 6, "the rest of the list, then the short list's event");
    CHECK(heard.refused == 1 && heard.paths[0] == LINK_EVENTS_BLOCKING_REFUSAL_PATH_LINK_EVENTS_BATCH,
          "the short list's refusal was handed on before the event that stopped the path");
    CHECK(link_events_blocking_link_is_blocked(&link) && wire.head == 2 && wire.last_deadline == 33,
          "the driver was ticked once the frame held was delivered, and asked for the next");

    /* No room: the event is offered again, and the refusal before it is not
     * handed on a second time. */
    injected = link_events_blocking_link_pump(&link, 44, heard_blocking, refused_blocking, &heard);
    CHECK(injected == 0 && heard.offered == 7 && heard.refused == 1, "a refusal handed on is not handed on again");
    CHECK(wire.head == 2 && wire.last_deadline == 33, "nor is the driver asked for anything");

    /* Room for the rest: the event after the short list, the frame no row
     * holds for, refused, and the greeting. */
    heard.room = 4;
    injected = link_events_blocking_link_pump(&link, 55, heard_blocking, refused_blocking, &heard);
    CHECK(injected == 2 && heard.count == 5 && heard.offered == 9, "the event after the short list and the greeting");
    CHECK(heard.refused == 2 && heard.paths[1] == LINK_EVENTS_BLOCKING_REFUSAL_PATH_NO_ROW,
          "the frame no row holds for is refused once");
    CHECK(!link_events_blocking_link_is_blocked(&link) && wire.head == 4 && wire.last_deadline == 55,
          "the path holds nothing, and the driver gave every frame");
    CHECK(heard.events[0] == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_ITEM && heard.values[0] == 1u &&
              heard.events[1] == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_ITEM && heard.values[1] == 2u,
          "each item once, in the order of the list");
    CHECK(heard.events[2] == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_LIST && heard.values[2] == 0x03u &&
              heard.events[3] == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_LIST && heard.values[3] == 0x03u,
          "the event after each list once");
    CHECK(heard.events[4] == LINK_EVENTS_BLOCKING_INBOUND_BLOCKING_GREETING && heard.values[4] == 0x2Au,
          "the greeting last");
}

/* What a consumer with room for `room` events took of a stream that blocks:
 * a message's address, or -2 for a keepalive. */
#define HELD_HEARD 8

typedef struct {
    size_t room;
    int values[HELD_HEARD];
    size_t count;
    size_t offered;
    size_t refused;
} held_heard_t;

static bool heard_held(void *ctx, const link_events_stream_blocking_received_t *received,
                       const stream_header_frame_t *decoded) {
    held_heard_t *heard = (held_heard_t *)ctx;
    size_t at = heard->count;
    (void)decoded;
    ++heard->offered;
    if (heard->room == 0u || at >= HELD_HEARD) {
        return false;
    }
    --heard->room;
    heard->values[at] = received->event == LINK_EVENTS_STREAM_BLOCKING_INBOUND_HELD_MESSAGE
                            ? (int)received->value.ev_held_message->address
                            : -2;
    ++heard->count;
    return true;
}

static void refused_held(void *ctx, const link_events_stream_blocking_refusal_t *refusal) {
    (void)refusal;
    ++((held_heard_t *)ctx)->refused;
}

/* A stream that blocks keeps the frame it stopped at in the slot the
 * instance reads into, and the bytes of the piece behind the frame stay with
 * the driver: the next pump offers the event again from the slot, reads on
 * from those bytes, and only then asks the driver for more. The stream comes
 * in pieces of five bytes, which split its frames, and in one piece, which
 * holds every frame behind the one held. */
static void a_stream_that_blocks_keeps_its_frame_in_the_slot_and_the_rest_of_the_piece(void) {
    static const uint8_t first[] = {0x01, 0x23, 0xAA, 0xBB, 0xCC, 0xDD};
    static const uint8_t second[] = {0x04, 0x56, 0xAA, 0xBB, 0xCC, 0xDD};
    static const size_t pieces[] = {5, 64};
    /* How much of the stream the driver had handed over where the path first
     * stopped, at the first message, which ends at byte 22, and where it
     * stopped next, at the keepalive after it, which ends at byte 30. */
    static const size_t first_stop[] = {25, 44};
    static const size_t second_stop[] = {30, 44};
    for (size_t round = 0; round < sizeof pieces / sizeof pieces[0]; ++round) {
        uint8_t bytes[64];
        size_t len = 0;
        stream_t stream;
        link_events_stream_blocking_link_t link;
        held_heard_t heard;
        uint8_t slot[32];
        size_t injected;
        len += header_frame(bytes + len, 1, 0, 0);
        len += header_frame(bytes + len, 2, 0, sizeof first);
        memcpy(bytes + len - sizeof first, first, sizeof first);
        len += header_frame(bytes + len, 1, 0, 0);
        len += header_frame(bytes + len, 2, 0, sizeof second);
        memcpy(bytes + len - sizeof second, second, sizeof second);
        memset(&heard, 0, sizeof heard);
        stream.bytes = bytes;
        stream.len = len;
        stream.at = 0;
        stream.piece = pieces[round];
        link_events_stream_blocking_link_init(&link, stream_on(&stream));

        /* Room for one event: the keepalive. The message behind it stops the
         * path. */
        heard.room = 1;
        injected = link_events_stream_blocking_link_pump(&link, slot, sizeof slot, 0, heard_held, refused_held, &heard);
        CHECK(len == 44 && injected == 1 && heard.count == 1 && heard.values[0] == -2 && heard.offered == 2,
              "the keepalive is taken, the message offered");
        CHECK(link_events_stream_blocking_link_is_blocked(&link) && stream.at == first_stop[round],
              "the path holds the message, and the driver handed over the piece it ends in");

        /* No room: the message is offered again, and the driver is asked for
         * nothing. */
        injected = link_events_stream_blocking_link_pump(&link, slot, sizeof slot, 0, heard_held, refused_held, &heard);
        CHECK(injected == 0 && heard.count == 1 && heard.offered == 3 && stream.at == first_stop[round],
              "the message is offered again, alone");

        /* Room for one: the message, read from the slot it was kept in. The
         * keepalive behind it, in the rest of the piece or in the next, stops
         * the path. */
        heard.room = 1;
        injected = link_events_stream_blocking_link_pump(&link, slot, sizeof slot, 0, heard_held, refused_held, &heard);
        CHECK(injected == 1 && heard.count == 2 && heard.values[1] == 0x0123 && heard.offered == 5,
              "the message kept in the slot is taken, the keepalive behind it offered");
        CHECK(link_events_stream_blocking_link_is_blocked(&link) && stream.at == second_stop[round],
              "the path holds the keepalive");

        /* Room for the rest. */
        heard.room = 4;
        injected = link_events_stream_blocking_link_pump(&link, slot, sizeof slot, 0, heard_held, refused_held, &heard);
        CHECK(injected == 2 && heard.count == 4 && heard.values[2] == -2 && heard.values[3] == 0x0456 &&
                  heard.offered == 7,
              "the keepalive and the message behind it, each once, in the stream's order");
        /* No header of this framing can be refused, so the link has no path
         * for a lost boundary and nothing asks whether the stream is lost. */
        CHECK(!link_events_stream_blocking_link_is_blocked(&link) && stream.at == len && heard.refused == 0,
              "the path holds nothing, the stream is read to its end, and nothing was refused");
    }
}

/* ── A link that receives into its receive pool (docs/adr/0111, D2 and D4,
 * amendment of 2026-12-08) ──────────────────────────────────────────────── */

/* The receive side of a stream's world that writes where it is told: the
 * stream's next bytes, at most `piece` of them and no more than the room
 * holds. What the room has no place for stays with the world. */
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

/* A world of datagrams that writes where it is told: the next one, as much of
 * it as the room holds, answered by its own length. */
#define PARCELS 4

typedef struct {
    const uint8_t *bytes[PARCELS];
    size_t lens[PARCELS];
    size_t count;
    size_t at;
} parcels_t;

static bool parcels_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    parcels_t *parcels = (parcels_t *)self;
    size_t kept;
    if (parcels->at >= parcels->count) {
        return false;
    }
    kept = parcels->lens[parcels->at] < room_len ? parcels->lens[parcels->at] : room_len;
    memcpy(room, parcels->bytes[parcels->at], kept);
    *len = parcels->lens[parcels->at];
    ++parcels->at;
    return true;
}

/* It hands out no piece of its own: what it holds is asked for by `fill`. */
static bool parcels_rx(void *self, sce_forge_link_rx_frame_t *out) {
    (void)self;
    (void)out;
    return false;
}

static const sce_forge_link_ops_t PARCELS_OPS = {parcels_rx, stream_tx, stream_poll};

/* What a pump over the receive pool handed its consumer, in the order it did:
 * each event with its value, the index of the slot its frame is in, whether
 * the pool holds that slot lent and where in the test's storage it lies; and
 * each refusal with its path, reason, codec status and whether the framer's
 * value came with it. `hold` has each message's event
 * take a hold of its frame's slot; `room` is how many events the consumer of
 * a link that blocks still takes, and `offered` how many it was offered. */
#define GATHERED_HEARD 8

typedef struct {
    link_events_rx_pool_over_t *pool;
    const uint8_t *arena;
    size_t arena_len;
    bool hold;
    size_t room;
    size_t offered;
    char kinds[GATHERED_HEARD]; /* 'e' an event, 'r' a refusal */
    int values[GATHERED_HEARD]; /* a message's address or a datagram's msg_id; -2 for a keepalive */
    int events[GATHERED_HEARD];
    sce_slot_index_t frames[GATHERED_HEARD];
    bool lent[GATHERED_HEARD];
    size_t offsets[GATHERED_HEARD];
    size_t bodies[GATHERED_HEARD]; /* where in the test's storage a message's body lies; SIZE_MAX outside it */
    size_t body_lens[GATHERED_HEARD];
    int paths[GATHERED_HEARD];
    int reasons[GATHERED_HEARD];
    sce_forge_codec_status_t statuses[GATHERED_HEARD];
    bool headers[GATHERED_HEARD];
    size_t count;
} gathered_heard_t;

static void gathered_heard_init(gathered_heard_t *heard, link_events_rx_pool_over_t *pool, const uint8_t *arena,
                                size_t arena_len) {
    memset(heard, 0, sizeof *heard);
    heard->pool = pool;
    heard->arena = arena;
    heard->arena_len = arena_len;
}

/* Note an event handed on with the slot `frame` names, and return its place. */
static size_t gathered_heard_event(gathered_heard_t *heard, sce_slot_index_t frame, int event, int value) {
    size_t at = heard->count < GATHERED_HEARD ? heard->count++ : GATHERED_HEARD - 1u;
    link_events_rx_pool_span_t span = link_events_rx_pool_over_lent(heard->pool, frame);
    uintptr_t start = (uintptr_t)(const void *)heard->arena;
    uintptr_t where = (uintptr_t)(const void *)span.ptr;
    heard->kinds[at] = 'e';
    heard->events[at] = event;
    heard->values[at] = value;
    heard->frames[at] = frame;
    heard->lent[at] = span.ptr != NULL && where >= start && where - start < heard->arena_len;
    heard->offsets[at] = heard->lent[at] ? (size_t)(where - start) : 0u;
    return at;
}

static void gathered_heard_refusal(gathered_heard_t *heard, int path, int reason, sce_forge_codec_status_t status,
                                   bool header) {
    size_t at = heard->count < GATHERED_HEARD ? heard->count++ : GATHERED_HEARD - 1u;
    heard->kinds[at] = 'r';
    heard->paths[at] = path;
    heard->reasons[at] = reason;
    heard->statuses[at] = status;
    heard->headers[at] = header;
}

static void heard_gathered(void *ctx, sce_slot_index_t frame, const link_events_gathered_received_t *received,
                           const stream_header_frame_t *decoded) {
    gathered_heard_t *heard = (gathered_heard_t *)ctx;
    (void)decoded;
    if (received->event == LINK_EVENTS_GATHERED_INBOUND_GATHERED_MESSAGE) {
        /* docs/adr/0111, amendment of 2026-12-08: the message's body is a view
         * of the frame, which lies in the slot the pool lent. */
        const sce_forge_bytes_view_t body = received->value.ev_gathered_message->body;
        const uintptr_t start = (uintptr_t)(const void *)heard->arena;
        const uintptr_t where = (uintptr_t)(const void *)body.data;
        const size_t at =
            gathered_heard_event(heard, frame, (int)received->event, (int)received->value.ev_gathered_message->address);
        heard->bodies[at] = body.data != NULL && where >= start && where - start < heard->arena_len
                                ? (size_t)(where - start)
                                : SIZE_MAX;
        heard->body_lens[at] = body.len;
        if (heard->hold) {
            CHECK(link_events_rx_pool_over_hold(heard->pool, frame), "an event takes a hold of its frame's slot");
        }
    } else {
        (void)gathered_heard_event(heard, frame, (int)received->event, -2);
    }
}

static void refused_gathered(void *ctx, const link_events_gathered_refusal_t *refusal) {
    gathered_heard_refusal((gathered_heard_t *)ctx, (int)refusal->path, (int)refusal->reason, refusal->status,
                           refusal->header != NULL);
}

/* A message frame of the consumer's protocol into `out`: `address` and one
 * byte of body. Returns its length, eleven bytes. */
static size_t message_frame(uint8_t *out, uint16_t address, uint8_t body) {
    size_t len = header_frame(out, 2, body, 3);
    out[8] = (uint8_t)(address >> 8);
    out[9] = (uint8_t)address;
    return len;
}

/* A stream link with an `<sce:rx-pool>` reads each frame into a slot of a
 * pool of the pool's lending type, which its world fills, and hands each
 * event on with the index of the slot its frame is in, which the delivery
 * holds for the call. A frame whose header states a length past a slot is read
 * past and refused as oversize, a frame no row holds for is consumed whole,
 * and every slot is back with the pool when the pump returns. */
static void a_stream_s_frames_are_handed_on_in_the_slots_of_its_receive_pool(void) {
    static _Alignas(32) uint8_t arena[128];
    uint8_t bytes[160];
    size_t len = 0;
    stream_t stream;
    link_events_rx_pool_over_t pool;
    link_events_gathered_link_t link;
    gathered_heard_t heard;
    size_t injected;
    len += header_frame(bytes + len, 1, 0, 0);
    len += message_frame(bytes + len, 0x0123, 0xAA);
    len += header_frame(bytes + len, 2, 0x77, 80); /* past the 64-byte slots */
    len += header_frame(bytes + len, 3, 0xEE, 1);  /* a type no row reads */
    len += header_frame(bytes + len, 1, 0, 0);
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, 2u, 64u), "two slots of 64 bytes");
    gathered_heard_init(&heard, &pool, arena, sizeof arena);
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = 5;
    link_events_gathered_link_init(&link, stream_on(&stream));

    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);

    CHECK(injected == 3 && heard.count == 5, "three events and two refusals, in the stream's order");
    CHECK(heard.kinds[0] == 'e' && heard.values[0] == -2 && heard.lent[0],
          "the keepalive first, in a slot the delivery holds");
    CHECK(heard.kinds[1] == 'e' && heard.values[1] == 0x0123 && heard.lent[1],
          "the message, decoded where the world wrote it");
    CHECK(heard.bodies[1] == heard.offsets[1] + 10u && heard.body_lens[1] == 1u,
          "its body is lent in the slot of the pool, behind the header and the address, and copied nowhere");
    CHECK(heard.kinds[2] == 'r' && heard.paths[2] == LINK_EVENTS_GATHERED_REFUSAL_PATH_STREAM_HEADER_FRAME &&
              heard.reasons[2] == LINK_EVENTS_GATHERED_REFUSAL_REASON_OVERSIZE &&
              heard.statuses[2] == SCE_FORGE_CODEC_OK && !heard.headers[2],
          "the frame past a slot is read past, and the instance stays open");
    CHECK(heard.kinds[3] == 'r' && heard.paths[3] == LINK_EVENTS_GATHERED_REFUSAL_PATH_NO_ROW &&
              heard.reasons[3] == LINK_EVENTS_GATHERED_REFUSAL_REASON_UNMATCHED && heard.headers[3],
          "a type no row reads is consumed whole");
    CHECK(heard.kinds[4] == 'e' && heard.values[4] == -2, "the keepalive after them is read as any other");
    CHECK(stream.at == len && link_events_rx_pool_over_free_count(&pool) == 2u,
          "the stream is read to its end, and every slot is back with the pool");
    CHECK(!link_events_gathered_link_is_starved(&link), "the pump did not starve");
}

/* An event that outlives the pump's call takes a hold of its frame's slot,
 * where the frame stays as the world wrote it until the release that leaves
 * no hold. A pump that finds no free slot stops and asks its world for
 * nothing, and the pump after a release reads on. */
static void an_event_that_holds_its_frame_s_slot_keeps_it_until_its_release(void) {
    static _Alignas(32) uint8_t arena[128];
    uint8_t bytes[33];
    size_t len = 0;
    stream_t stream;
    link_events_rx_pool_over_t pool;
    link_events_gathered_link_t link;
    gathered_heard_t heard;
    size_t injected;
    len += message_frame(bytes + len, 0x0101, 0xA1);
    len += message_frame(bytes + len, 0x0202, 0xA2);
    len += message_frame(bytes + len, 0x0303, 0xA3);
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, 2u, 64u), "two slots of 64 bytes");
    gathered_heard_init(&heard, &pool, arena, sizeof arena);
    heard.hold = true;
    stream.bytes = bytes;
    stream.len = len;
    stream.at = 0;
    stream.piece = sizeof bytes; /* every frame is with the world before the first pump */
    link_events_gathered_link_init(&link, stream_on(&stream));

    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 2 && heard.count == 2 && heard.values[0] == 0x0101 && heard.values[1] == 0x0202,
          "two frames, each in a slot of its own");
    CHECK(link_events_gathered_link_is_starved(&link) && link_events_rx_pool_over_free_count(&pool) == 0u,
          "each event holds its frame's slot, and the third frame finds none free");
    CHECK(stream.at == 22u, "the third frame is still with the world, whole");
    CHECK(heard.lent[0] && heard.lent[1] && heard.offsets[0] != heard.offsets[1],
          "two frames held at once lie in two slots");

    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 0 && stream.at == 22u && link_events_gathered_link_is_starved(&link),
          "a pump reads nothing while every slot is held");

    CHECK(link_events_rx_pool_over_release(&pool, heard.frames[0]) && link_events_rx_pool_over_free_count(&pool) == 1u,
          "the release that leaves no hold frees the slot");
    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 1 && heard.count == 3 && heard.values[2] == 0x0303 && stream.at == len,
          "the pump after the release reads on");
    CHECK(heard.lent[2] && memcmp(arena + heard.offsets[1], bytes + 11, 11) == 0 &&
              memcmp(arena + heard.offsets[2], bytes + 22, 11) == 0,
          "each held frame lies in its slot as the wire carried it");
    CHECK(heard.bodies[1] == heard.offsets[1] + 10u && heard.body_lens[1] == 1u && arena[heard.bodies[1]] == 0xA2 &&
              heard.bodies[2] == heard.offsets[2] + 10u && heard.body_lens[2] == 1u && arena[heard.bodies[2]] == 0xA3,
          "the body an event was handed is in the slot its hold keeps, for as long as it keeps it");

    CHECK(link_events_rx_pool_over_release(&pool, heard.frames[1]) &&
              link_events_rx_pool_over_release(&pool, heard.frames[2]) &&
              link_events_rx_pool_over_free_count(&pool) == 2u,
          "every hold released, every slot is back with the pool");
    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 0 && !link_events_gathered_link_is_starved(&link) && heard.count == 3,
          "a pump that armed a slot did not starve, and nothing was refused");
}

/* Between two pumps an instance holds a slot only while a frame of its stream
 * is partly read, and its close returns that slot when the instance ends
 * there. */
static void an_instance_keeps_a_slot_only_for_a_frame_partly_read(void) {
    static _Alignas(32) uint8_t arena[128];
    uint8_t bytes[11];
    stream_t stream;
    link_events_rx_pool_over_t pool;
    link_events_gathered_link_t link;
    gathered_heard_t heard;
    size_t injected;
    size_t len = message_frame(bytes, 0x0123, 0xAA);
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, 2u, 64u), "two slots of 64 bytes");
    gathered_heard_init(&heard, &pool, arena, sizeof arena);
    stream.bytes = bytes;
    stream.len = 9; /* the header and one byte of the payload */
    stream.at = 0;
    stream.piece = sizeof bytes;
    link_events_gathered_link_init(&link, stream_on(&stream));

    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 0 && link_events_rx_pool_over_free_count(&pool) == 1u &&
              !link_events_gathered_link_is_starved(&link),
          "the instance keeps the slot its frame is partly read into");

    stream.len = len;
    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 1 && heard.count == 1 && heard.values[0] == 0x0123, "the rest of the frame ends it");
    CHECK(link_events_rx_pool_over_free_count(&pool) == 2u, "an instance with no frame begun holds no slot");

    stream.len = 9;
    stream.at = 0;
    injected =
        link_events_gathered_link_pump_over(&link, &pool, stream_fill, 0, heard_gathered, refused_gathered, &heard);
    CHECK(injected == 0 && link_events_rx_pool_over_free_count(&pool) == 1u, "a frame is partly read again");
    link_events_gathered_link_close_over(&link, &pool);
    CHECK(link_events_rx_pool_over_free_count(&pool) == 2u, "an instance that ends returns the slot it holds");
}

static bool heard_waiting(void *ctx, sce_slot_index_t frame, const link_events_gathered_blocking_received_t *received,
                          const stream_header_frame_t *decoded) {
    gathered_heard_t *heard = (gathered_heard_t *)ctx;
    (void)decoded;
    ++heard->offered;
    if (heard->room == 0u || heard->count >= GATHERED_HEARD) {
        return false;
    }
    --heard->room;
    (void)gathered_heard_event(heard, frame, (int)received->event,
                               received->event == LINK_EVENTS_GATHERED_BLOCKING_INBOUND_WAITING_MESSAGE
                                   ? (int)received->value.ev_waiting_message->address
                                   : -2);
    return true;
}

static void refused_waiting(void *ctx, const link_events_gathered_blocking_refusal_t *refusal) {
    gathered_heard_refusal((gathered_heard_t *)ctx, (int)refusal->path, (int)refusal->reason, refusal->status,
                           refusal->header != NULL);
}

/* A stream that blocks and receives into its pool stops at the event its
 * consumer does not take: the frame waits in its slot, which the delivery
 * keeps its hold of, and the world is asked for nothing behind it, in
 * whatever pieces the stream comes. The next pump offers that event again
 * before it reads on, so the consumer takes everything, in the stream's
 * order, and an instance closed while it waits releases the hold. */
static void a_stream_that_blocks_keeps_its_frame_in_the_slot_the_pool_lent(void) {
    static const size_t pieces[] = {5, 64};
    for (size_t round = 0; round < sizeof pieces / sizeof pieces[0]; ++round) {
        static _Alignas(32) uint8_t arena[128];
        uint8_t bytes[38];
        size_t len = 0;
        stream_t stream;
        link_events_rx_pool_over_t pool;
        link_events_gathered_blocking_link_t link;
        gathered_heard_t heard;
        size_t injected;
        len += header_frame(bytes + len, 1, 0, 0);
        len += message_frame(bytes + len, 0x0123, 0xAA);
        len += header_frame(bytes + len, 1, 0, 0);
        len += message_frame(bytes + len, 0x0456, 0xBB);
        memset(arena, 0, sizeof arena);
        CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, 2u, 64u), "two slots of 64 bytes");
        gathered_heard_init(&heard, &pool, arena, sizeof arena);
        stream.bytes = bytes;
        stream.len = len;
        stream.at = 0;
        stream.piece = pieces[round];
        link_events_gathered_blocking_link_init(&link, stream_on(&stream));

        /* Room for one event: the keepalive. The message behind it stops the
         * path, and nothing behind the message is asked for. */
        heard.room = 1;
        injected = link_events_gathered_blocking_link_pump_over(&link, &pool, stream_fill, 0, heard_waiting,
                                                                refused_waiting, &heard);
        CHECK(len == 38 && injected == 1 && heard.count == 1 && heard.values[0] == -2 && heard.offered == 2,
              "the keepalive is taken, the message offered");
        CHECK(link_events_gathered_blocking_link_is_blocked(&link) && stream.at == 19u &&
                  link_events_rx_pool_over_free_count(&pool) == 1u,
              "the message waits in its slot, and the world was asked for no byte behind it");
        CHECK(memcmp(arena, bytes + 8, 11) == 0 || memcmp(arena + 64, bytes + 8, 11) == 0,
              "the message lies in a slot of the pool as the wire carried it");

        /* No room: the message is offered again, and the world is asked for
         * nothing. */
        injected = link_events_gathered_blocking_link_pump_over(&link, &pool, stream_fill, 0, heard_waiting,
                                                                refused_waiting, &heard);
        CHECK(injected == 0 && heard.count == 1 && heard.offered == 3 && stream.at == 19u,
              "the message is offered again, alone");

        /* Room for one: the message, read from the slot it waited in. The
         * keepalive behind it stops the path. */
        heard.room = 1;
        injected = link_events_gathered_blocking_link_pump_over(&link, &pool, stream_fill, 0, heard_waiting,
                                                                refused_waiting, &heard);
        CHECK(injected == 1 && heard.count == 2 && heard.values[1] == 0x0123 && heard.lent[1] && heard.offered == 5,
              "the message that waited is taken from its slot, the keepalive behind it offered");
        CHECK(link_events_gathered_blocking_link_is_blocked(&link) && stream.at == 27u, "the path holds the keepalive");

        /* Room for the rest. */
        heard.room = 4;
        injected = link_events_gathered_blocking_link_pump_over(&link, &pool, stream_fill, 0, heard_waiting,
                                                                refused_waiting, &heard);
        CHECK(injected == 2 && heard.count == 4 && heard.values[2] == -2 && heard.values[3] == 0x0456 &&
                  heard.offered == 7,
              "the keepalive and the message behind it, each once, in the stream's order");
        CHECK(!link_events_gathered_blocking_link_is_blocked(&link) && stream.at == len &&
                  link_events_rx_pool_over_free_count(&pool) == 2u,
              "the path holds nothing, the stream is read to its end, and every slot is back with the pool");

        /* An instance closed while a frame waits releases the delivery's
         * hold. */
        stream.at = 8;
        stream.len = 19;
        heard.room = 0;
        injected = link_events_gathered_blocking_link_pump_over(&link, &pool, stream_fill, 0, heard_waiting,
                                                                refused_waiting, &heard);
        CHECK(injected == 0 && link_events_gathered_blocking_link_is_blocked(&link) &&
                  link_events_rx_pool_over_free_count(&pool) == 1u,
              "a message waits in its slot");
        link_events_gathered_blocking_link_close_over(&link, &pool);
        CHECK(!link_events_gathered_blocking_link_is_blocked(&link) && link_events_rx_pool_over_free_count(&pool) == 2u,
              "the instance's close returns the slot the message waited in");
    }
}

static void heard_parcel(void *ctx, sce_slot_index_t frame, const link_events_gathered_datagram_received_t *received,
                         const link_events_frame_t *decoded) {
    (void)gathered_heard_event((gathered_heard_t *)ctx, frame, (int)received->event, (int)decoded->msg_id);
}

static void refused_parcel(void *ctx, const link_events_gathered_datagram_refusal_t *refusal) {
    gathered_heard_refusal((gathered_heard_t *)ctx, (int)refusal->path, (int)refusal->reason, refusal->status,
                           refusal->header != NULL);
}

/* A datagram link with an `<sce:rx-pool>` asks its world for one datagram at
 * a time, whole in a slot of the pool, and hands its events on with the
 * slot's index. A datagram longer than a slot is refused as oversize by the
 * framer's path, nothing of it is handed to a row, and the datagrams after it
 * are read as any other. */
static void datagrams_are_handed_on_in_the_slots_of_their_receive_pool(void) {
    static const uint8_t hello[] = {0x02, 0x05, 0x00};
    static const uint8_t other[] = {0x07, 0x00, 0x01};
    static _Alignas(32) uint8_t arena[64];
    uint8_t long_one[40]; /* past the 32-byte slots */
    parcels_t parcels;
    sce_forge_link_t driver;
    link_events_rx_pool_over_t pool;
    link_events_gathered_datagram_link_t link;
    gathered_heard_t heard;
    size_t injected;
    memset(long_one, 0x02, sizeof long_one);
    memset(&parcels, 0, sizeof parcels);
    parcels.bytes[0] = hello;
    parcels.lens[0] = sizeof hello;
    parcels.bytes[1] = long_one;
    parcels.lens[1] = sizeof long_one;
    parcels.bytes[2] = other;
    parcels.lens[2] = sizeof other;
    parcels.count = 3;
    driver.ops = &PARCELS_OPS;
    driver.self = &parcels;
    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof arena, 2u, 32u), "two slots of 32 bytes");
    gathered_heard_init(&heard, &pool, arena, sizeof arena);
    link_events_gathered_datagram_link_init(&link, driver);

    injected = link_events_gathered_datagram_link_pump_over(&link, &pool, parcels_fill, 0, heard_parcel, refused_parcel,
                                                            &heard);

    CHECK(injected == 3 && heard.count == 4, "three events and one refusal, in the wire's order");
    CHECK(heard.kinds[0] == 'e' && heard.events[0] == LINK_EVENTS_GATHERED_DATAGRAM_INBOUND_PARCEL_HELLO &&
              heard.values[0] == 2 && heard.lent[0],
          "the guarded row raises the hello first, in a slot the delivery holds");
    CHECK(heard.kinds[1] == 'e' && heard.events[1] == LINK_EVENTS_GATHERED_DATAGRAM_INBOUND_PARCEL_ANY &&
              heard.values[1] == 2 && heard.offsets[1] == heard.offsets[0],
          "the unguarded row raises its event for the same datagram, in the same slot");
    CHECK(heard.kinds[2] == 'r' && heard.paths[2] == LINK_EVENTS_GATHERED_DATAGRAM_REFUSAL_PATH_LINK_EVENTS_FRAME &&
              heard.reasons[2] == LINK_EVENTS_GATHERED_DATAGRAM_REFUSAL_REASON_OVERSIZE &&
              heard.statuses[2] == SCE_FORGE_CODEC_OK && !heard.headers[2],
          "the datagram past a slot is refused whole, and the instance stays open");
    CHECK(heard.kinds[3] == 'e' && heard.events[3] == LINK_EVENTS_GATHERED_DATAGRAM_INBOUND_PARCEL_ANY &&
              heard.values[3] == 7,
          "the datagram after it is read as any other");
    CHECK(parcels.at == 3 && link_events_rx_pool_over_free_count(&pool) == 2u &&
              !link_events_gathered_datagram_link_is_starved(&link),
          "every datagram is read, and every slot is back with the pool");
}

int main(void) {
    a_pump_injects_every_row_that_holds();
    a_send_through_the_pool_is_the_frame_the_next_pump_reads();
    a_send_without_a_pool_encodes_into_a_buffer();
    a_row_decodes_its_value_behind_the_framer_and_each_entry_of_its_list_is_an_event();
    a_stream_is_read_by_the_length_its_framer_s_header_states();
    a_header_refused_loses_the_stream_and_closes_the_instance();
    a_stream_whose_header_nothing_refuses_reads_every_header_as_a_frame();
    a_header_its_framer_refuses_loses_the_stream_with_the_framer_s_refusal();
    a_batching_instance_sends_its_batches_and_ends_by_the_host_s_close();
    a_returned_slot_tells_the_exhausted_instance_and_a_drained_one_is_idle();
    a_link_that_blocks_stops_at_the_event_its_consumer_did_not_take();
    a_stream_that_blocks_keeps_its_frame_in_the_slot_and_the_rest_of_the_piece();
    a_stream_s_frames_are_handed_on_in_the_slots_of_its_receive_pool();
    an_event_that_holds_its_frame_s_slot_keeps_it_until_its_release();
    an_instance_keeps_a_slot_only_for_a_frame_partly_read();
    a_stream_that_blocks_keeps_its_frame_in_the_slot_the_pool_lent();
    datagrams_are_handed_on_in_the_slots_of_their_receive_pool();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    return 0;
}
