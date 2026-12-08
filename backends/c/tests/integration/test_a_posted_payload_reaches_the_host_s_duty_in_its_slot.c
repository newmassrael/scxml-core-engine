// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A C11 machine's duty is lent a byte string its posted event views in the
// slot of the receive pool its frame is in (docs/adr/0111, D2 and D4,
// amendments of 2026-12-08; docs/adr/0124, amendment of 2026-12-08), as the
// Rust machine's is (`backends/rust/forge-conformance/tests/forge_link_events.rs`).
//
// `link_events_carrier` imports the stream link `link_events_carried`, which
// frames by a header of four numbers alone, its length counting the payload
// after it, and receives into `link_events_rx_pool`. Two of its rows carry the
// header alone; two decode the payload by a codec that ends in a byte string,
// a short frame of another bus and user data of at most 262140 bytes, and the
// machine hands each to a duty of its host. The host here hands each event of
// the link's pump over the pool to `link_events_carrier_post_carried` with the
// index of its frame's slot. The post copies no byte of the payload: the entry
// keeps the record, whose view stays aimed at the slot, and holds the slot
// until the macrostep of the event is complete, so each duty is handed the
// bytes where the stream wrote them. A frame whose header states a length past
// a slot is read past and refused as oversize, and the frames after it are
// read as any other.
//
// Fixture: tests/forge/conformance/link_events/link_events_carrier.scxml,
// generated at build time by `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link it imports, the codecs
// that reads and its receive pool, generated as one set, with an inbox of eight
// inputs.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_carried_over.h"
#include "link_events_carrier_sm.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The facts of an instance of the stream link as its host opens it: its
   slots are the receive pool's. */
static const sce_link_opened_t STREAM = {4128u, 4128u, true, true};

/* The seam of sce/contract.h, which the deployment defines: the reports of each
   kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machine, in static storage, since it holds its inbox; the pool its link
   receives into, four slots of 4128 bytes over storage the test holds. */
#define SLOTS 4u
#define SLOT_LEN 4128u
#define HEADER_LEN 8u

static link_events_carrier_t carrier;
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

/* A frame of the stream's protocol into `out`: the version and its inverse,
   `type`, the length of the payload, big-endian, and the `len` bytes of
   `payload`. Returns its length. */
static size_t carried_frame(uint8_t *out, uint16_t type, const uint8_t *payload, size_t len) {
    out[0] = 0x5A;
    out[1] = 0xA5;
    out[2] = (uint8_t)(type >> 8);
    out[3] = (uint8_t)(type & 0xFFu);
    out[4] = (uint8_t)((uint32_t)len >> 24);
    out[5] = (uint8_t)((uint32_t)len >> 16);
    out[6] = (uint8_t)((uint32_t)len >> 8);
    out[7] = (uint8_t)((uint32_t)len & 0xFFu);
    if (len != 0u) {
        memcpy(&out[HEADER_LEN], payload, len);
    }
    return HEADER_LEN + len;
}

/* What the host was handed with one payload: the numbers before it, its first
   bytes and its length, where in the pool's storage it lay, and how many slots
   were free meanwhile. */
#define HANDED 4u
#define KEPT 4u

typedef struct {
    uint16_t first;
    uint16_t second;
    uint8_t bytes[KEPT];
    size_t len;
    size_t at;
    size_t free;
} handed_t;

typedef struct {
    handed_t can[HANDED];
    unsigned cans;
    handed_t data[HANDED];
    unsigned datas;
} host_t;

/* Where `bytes` lie in the pool's storage; SIZE_MAX outside it. */
static size_t in_arena(const uint8_t *bytes) {
    const uintptr_t start = (uintptr_t)(const void *)arena;
    const uintptr_t where = (uintptr_t)(const void *)bytes;
    return bytes != NULL && where >= start && where - start < sizeof(arena) ? (size_t)(where - start) : SIZE_MAX;
}

static void keep(handed_t *handed, uint16_t first, uint16_t second, const uint8_t *bytes, size_t len) {
    handed->first = first;
    handed->second = second;
    memcpy(handed->bytes, bytes, len < KEPT ? len : KEPT);
    handed->len = len;
    handed->at = in_arena(bytes);
    handed->free = link_events_rx_pool_over_free_count(&pool);
}

static void on_put_can(void *user_data, uint16_t can_id, const uint8_t *frame, size_t frame_len) {
    host_t *host = (host_t *)user_data;
    if (host->cans < HANDED) {
        keep(&host->can[host->cans], can_id, 0u, frame, frame_len);
    }
    ++host->cans;
}

static void on_forward(void *context, uint16_t source, uint16_t target, const uint8_t *user_data,
                       size_t user_data_len) {
    host_t *host = (host_t *)context;
    if (host->datas < HANDED) {
        keep(&host->data[host->datas], source, target, user_data, user_data_len);
    }
    ++host->datas;
}

/* What the rows of `link_events_carried` were handed to: the machine and the
   instance, the answers of the posts, where in the pool's storage each posted
   frame's payload lies with its payload type, and what the pump refused. */
#define POSTED 8u

typedef struct {
    link_events_carrier_t *sm;
    sce_slot_index_t instance;
    unsigned taken;
    unsigned other;
    uint16_t types[POSTED];
    size_t payloads[POSTED];
    unsigned posted;
    int refusals[POSTED];
    uint32_t stated[POSTED];
    unsigned refused;
} posting_t;

static void post_carried(void *ctx, sce_slot_index_t frame, const link_events_carried_received_t *received,
                         const link_events_carried_head_t *header) {
    posting_t *posting = (posting_t *)ctx;
    link_events_rx_pool_span_t slot = link_events_rx_pool_over_lent(&pool, frame);
    if (posting->posted < POSTED) {
        posting->types[posting->posted] = header->payload_type;
        posting->payloads[posting->posted] = slot.ptr != NULL ? in_arena(slot.ptr) + HEADER_LEN : SIZE_MAX;
    }
    ++posting->posted;
    if (link_events_carrier_post_carried(posting->sm, posting->instance, frame, received, header) ==
        SCE_LINK_POST_TAKEN) {
        ++posting->taken;
    } else {
        ++posting->other;
    }
}

static void refused_carried(void *ctx, const link_events_carried_refusal_t *refusal) {
    posting_t *posting = (posting_t *)ctx;
    if (posting->refused < POSTED) {
        posting->refusals[posting->refused] = (int)refusal->reason;
        posting->stated[posting->refused] = refusal->header != NULL ? refusal->header->payload_length : 0u;
    }
    ++posting->refused;
}

/* The stream a peer sends: a frame that is alive, one that asks with three
   bytes no row reads, a short frame of another bus, user data, a frame whose
   header states more than a slot of the pool holds, and user data again.
   Returns its length. */
#define PAST_A_SLOT 5000u

static size_t carried_stream(uint8_t *out) {
    static const uint8_t ASKED[] = {9, 9, 9};
    static const uint8_t CAN[] = {0x07, 0xE0, 0x02, 0x10, 0x01};
    static const uint8_t FIRST[] = {0x0E, 0x80, 0x07, 0xE0, 0x3E, 0x00};
    static const uint8_t SECOND[] = {0x0E, 0x81, 0x07, 0xE1, 0x10, 0x03, 0xAA};
    static uint8_t past[PAST_A_SLOT];
    size_t len = 0u;
    memset(past, 0x55, sizeof(past));
    len += carried_frame(out + len, 1u, NULL, 0u);
    len += carried_frame(out + len, 2u, ASKED, sizeof(ASKED));
    len += carried_frame(out + len, 3u, CAN, sizeof(CAN));
    len += carried_frame(out + len, 4u, FIRST, sizeof(FIRST));
    len += carried_frame(out + len, 4u, past, sizeof(past));
    len += carried_frame(out + len, 4u, SECOND, sizeof(SECOND));
    return len;
}

/* A payload is posted as a view of the slot the stream wrote it in, and each
   duty is handed those bytes: the short frame behind its identifier and each
   user data behind its two addresses, each while every payload still queued
   holds its slot and the slot of the event before it is the pool's again. The
   two rows that carry the header alone hold nothing, and the frame past a slot
   is refused with the header that stated it and read past. */
static void a_posted_payload_reaches_the_host_s_duty_in_the_slot_the_wire_wrote_it_in(void) {
    static uint8_t bytes[6 * HEADER_LEN + 3u + 5u + 6u + PAST_A_SLOT + 7u];
    static host_t host;
    link_events_carrier_actions_t actions;
    posting_t posting;
    stream_t stream;
    link_events_carried_link_t link;
    size_t raised;
    memset(&host, 0, sizeof(host));
    memset(&actions, 0, sizeof(actions));
    memset(&posting, 0, sizeof(posting));
    memset(reports, 0, sizeof(reports));
    actions.realization = SCE_ACTION_PERFORMS;
    actions.put_can = on_put_can;
    actions.forward = on_forward;
    actions.user_data = &host;

    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof(arena), SLOTS, SLOT_LEN), "four slots of 4128 bytes");
    REQUIRE_STARTED(link_events_carrier_init_with_actions(&carrier, &actions), LINK_EVENTS_CARRIER_START_OK);
    link_events_carrier_register_link_frames_carried(&carrier, &pool);
    link_events_carrier_run(&carrier);
    posting.sm = &carrier;
    posting.instance = sce_slot_index_none();
    CHECK(link_events_carrier_open_link_carried(&carrier, &STREAM, &posting.instance) == SCE_LINK_OPENED,
          "the table holds a first instance");

    stream.bytes = bytes;
    stream.len = carried_stream(bytes);
    stream.at = 0u;
    stream.piece = 512u;
    CHECK(stream.len == sizeof(bytes), "the stream fills its buffer");
    link_events_carried_link_init(&link, stream_on(&stream));
    raised = link_events_carried_link_pump_over(&link, &pool, stream_fill, 0, post_carried, refused_carried, &posting);
    CHECK(stream.at == stream.len && !link_events_carried_link_is_starved(&link),
          "the pump read the stream to its end");
    link_events_carried_link_close_over(&link, &pool);

    CHECK(raised == 5u && posting.posted == 5u, "five frames a row holds for");
    CHECK(posting.taken == 5u && posting.other == 0u, "the inbox took each");
    CHECK(posting.types[0] == 1u && posting.types[1] == 2u && posting.types[2] == 3u && posting.types[3] == 4u &&
              posting.types[4] == 4u,
          "in the stream's order, the frame past a slot left out");
    CHECK(posting.refused == 1u && posting.refusals[0] == (int)LINK_EVENTS_CARRIED_REFUSAL_REASON_OVERSIZE &&
              posting.stated[0] == PAST_A_SLOT,
          "the frame past a slot is refused with the header that stated it");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 3u,
          "the three events with a payload hold their slots; the two with none hold nothing");
    CHECK(host.cans == 0u && host.datas == 0u, "nothing is taken before the step");

    link_events_carrier_step(&carrier);
    CHECK(link_events_carrier_get_alive(&carrier) == 1u && link_events_carrier_get_asked(&carrier) == 1u &&
              link_events_carrier_get_stated(&carrier) == 3u,
          "the rows that carry the header alone are counted, and the length the asking one stated kept");
    CHECK(host.cans == 1u && host.can[0].first == 0x07E0u && host.can[0].len == 3u && host.can[0].bytes[0] == 0x02u &&
              host.can[0].bytes[1] == 0x10u && host.can[0].bytes[2] == 0x01u,
          "the short frame, behind its identifier");
    CHECK(host.can[0].at == posting.payloads[2] + 2u && host.can[0].free == SLOTS - 3u,
          "read where it lies in its slot, while every payload still queued holds its slot");
    CHECK(host.datas == 2u && host.data[0].first == 0x0E80u && host.data[0].second == 0x07E0u &&
              host.data[0].len == 2u && host.data[0].bytes[0] == 0x3Eu && host.data[0].bytes[1] == 0x00u,
          "the first user data, behind its two addresses");
    CHECK(host.data[0].at == posting.payloads[3] + 4u && host.data[0].free == SLOTS - 2u,
          "read in its slot, the slot of the event before it the pool's again by then");
    CHECK(host.data[1].first == 0x0E81u && host.data[1].second == 0x07E1u && host.data[1].len == 3u &&
              host.data[1].bytes[0] == 0x10u && host.data[1].bytes[2] == 0xAAu,
          "the second user data");
    CHECK(host.data[1].at == posting.payloads[4] + 4u && host.data[1].free == SLOTS - 1u, "read in its slot too");
    CHECK(link_events_carrier_discarded_external_events(&carrier) == 0u, "a transition took each event");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS &&
              link_events_rx_pool_over_ownership_violations(&pool) == 0u,
          "every slot is back with the pool, each released once");
    link_events_carrier_destroy(&carrier);
}

int main(void) {
    a_posted_payload_reaches_the_host_s_duty_in_the_slot_the_wire_wrote_it_in();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a posted payload reaches the host's duty in its slot: every check passed\n");
    return 0;
}
