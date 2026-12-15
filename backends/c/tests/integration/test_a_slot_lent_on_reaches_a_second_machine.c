// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A slot is lent on (docs/adr/0111, D7), on the C11 lane as on the Rust one
// (`sce-build/tests/a_slot_is_lent_on.rs`): a byte string that holds the slot a
// pool lent it in is handed to a host's duty as the view of the slot
// (`sce/lent_bytes.h`), not as a copy of its bytes, and the host makes an event
// of a second machine of it, whose schema says `sce:lent="true"` of the field
// that holds it.
//
// `link_events_lender` imports the stream link `link_events_carried`, which
// receives into `link_events_rx_pool`, and hands the user data of each frame
// for the target it serves to its duty `forward` as the view of the slot the
// frame lies in. The host makes of it the request of `link_events_gate`
// (`link_events_gate_raise_gate_request_typed`), which takes a hold of its own
// of the slot before it queues the request, and the gate hands the view on to
// its own duty `deliver`. Each holder releases its hold where its event ends,
// so the slot is the pool's again once the last of them is done with it, and
// no byte of the user data is copied on its way from the slot the stream wrote
// it in to the gate's duty. A request that comes while the gate delivers is
// dropped, and its slot is released with the step that dropped it; a view
// kept past every hold is refused, and the pool counts it.
//
// Fixtures: tests/forge/conformance/link_events/link_events_lender.scxml and
// link_events_gate.scxml, generated at build time by
// `sce_generate_static_integration_c_test(...)` in
// `backends/c/tests/CMakeLists.txt`, beside the link the lender imports, its
// codecs and its receive pool, generated as one set, with an inbox of eight
// inputs each.

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "link_events_carried_over.h"
#include "link_events_gate_sm.h"
#include "link_events_lender_sm.h"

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

/* The machines, in static storage, since each holds its inbox; the pool the
   lender's link receives into, four slots of 4128 bytes over storage the test
   holds. */
#define SLOTS 4u
#define SLOT_LEN 4128u
#define HEADER_LEN 8u

static link_events_lender_t lender;
static link_events_gate_t gate;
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

/* A frame of user data of the stream's protocol into `out`: the version and
   its inverse, the type of user data (4), the length of the payload,
   big-endian, and the payload, the two addresses and the `len` bytes of
   `user_data`. Returns its length. */
static size_t user_data_frame(uint8_t *out, uint16_t source, uint16_t target, const uint8_t *user_data, size_t len) {
    const size_t payload = 4u + len;
    out[0] = 0x5A;
    out[1] = 0xA5;
    out[2] = 0x00;
    out[3] = 0x04;
    out[4] = (uint8_t)((uint32_t)payload >> 24);
    out[5] = (uint8_t)((uint32_t)payload >> 16);
    out[6] = (uint8_t)((uint32_t)payload >> 8);
    out[7] = (uint8_t)((uint32_t)payload & 0xFFu);
    out[8] = (uint8_t)(source >> 8);
    out[9] = (uint8_t)(source & 0xFFu);
    out[10] = (uint8_t)(target >> 8);
    out[11] = (uint8_t)(target & 0xFFu);
    memcpy(&out[HEADER_LEN + 4u], user_data, len);
    return HEADER_LEN + payload;
}

/* Where `bytes` lie in the pool's storage; SIZE_MAX outside it. */
static size_t in_arena(const uint8_t *bytes) {
    const uintptr_t start = (uintptr_t)(const void *)arena;
    const uintptr_t where = (uintptr_t)(const void *)bytes;
    return bytes != NULL && where >= start && where - start < sizeof(arena) ? (size_t)(where - start) : SIZE_MAX;
}

/* What the hosts saw: each request the lender's host made of a view it was
   lent, whether the gate took it, and what the gate's duty was handed, where
   it lay in the pool's storage, and how many slots were free meanwhile. */
#define KEPT 4u
#define HANDED 4u

typedef struct {
    uint16_t address;
    uint8_t bytes[KEPT];
    size_t len;
    size_t at;
    size_t free;
} handed_t;

typedef struct {
    link_events_gate_gate_request_payload_t requests[HANDED];
    bool taken[HANDED];
    size_t forwarded_at[HANDED];
    unsigned forwards;
    handed_t delivered[HANDED];
    unsigned deliveries;
} host_t;

static void keep(handed_t *handed, uint16_t address, const sce_lent_bytes_t *body) {
    const uint8_t *bytes = sce_lent_bytes_data(body);
    const size_t len = sce_lent_bytes_len(body);
    handed->address = address;
    if (bytes != NULL) {
        memcpy(handed->bytes, bytes, len < KEPT ? len : KEPT);
    }
    handed->len = len;
    handed->at = in_arena(bytes);
    handed->free = link_events_rx_pool_over_free_count(&pool);
}

/* The lender's duty: the view it is lent is made the gate's request, which
   holds the slot by a hold of its own. */
static void on_forward(void *user_data, uint16_t address, const sce_lent_bytes_t *body) {
    host_t *host = (host_t *)user_data;
    if (host->forwards < HANDED) {
        link_events_gate_gate_request_payload_t *request = &host->requests[host->forwards];
        request->address = address;
        request->body = *body;
        host->forwarded_at[host->forwards] = in_arena(sce_lent_bytes_data(body));
        host->taken[host->forwards] = link_events_gate_raise_gate_request_typed(&gate, request);
    }
    ++host->forwards;
}

/* The gate's duty, handed the view its request holds. */
static void on_deliver(void *user_data, uint16_t address, const sce_lent_bytes_t *body) {
    host_t *host = (host_t *)user_data;
    if (host->deliveries < HANDED) {
        keep(&host->delivered[host->deliveries], address, body);
    }
    ++host->deliveries;
}

/* What the rows of `link_events_carried` were handed to: the lender and the
   instance, and how each event was taken, posted or processed under the
   drive. */
typedef struct {
    link_events_lender_t *sm;
    sce_slot_index_t instance;
    bool drive;
    unsigned taken;
    unsigned other;
    unsigned refused;
} posting_t;

static void inject_carried(void *ctx, sce_slot_index_t frame, const link_events_carried_received_t *received,
                           const link_events_carried_head_t *header) {
    posting_t *posting = (posting_t *)ctx;
    bool taken;
    if (posting->drive) {
        taken = link_events_lender_receive_carried(posting->sm, posting->instance, frame, received, header);
    } else {
        taken = link_events_lender_post_carried(posting->sm, posting->instance, frame, received, header) ==
                SCE_LINK_POST_TAKEN;
    }
    if (taken) {
        ++posting->taken;
    } else {
        ++posting->other;
    }
}

static void refused_carried(void *ctx, const link_events_carried_refusal_t *refusal) {
    posting_t *posting = (posting_t *)ctx;
    (void)refusal;
    ++posting->refused;
}

/* The stream a peer sends: user data for the target the lender serves, user
   data for it again, and user data for another target. Returns its length. */
static size_t lent_stream(uint8_t *out) {
    static const uint8_t FIRST[] = {0xDE, 0xAD, 0xBE};
    static const uint8_t SECOND[] = {0x10, 0x20};
    static const uint8_t OTHER[] = {0x77};
    size_t len = 0u;
    len += user_data_frame(out + len, 0x0E80u, 1u, FIRST, sizeof(FIRST));
    len += user_data_frame(out + len, 0x0E81u, 1u, SECOND, sizeof(SECOND));
    len += user_data_frame(out + len, 0x0E82u, 2u, OTHER, sizeof(OTHER));
    return len;
}

/* Start both machines over the pool, the lender's host forwarding to the
   gate, and pump the stream into the lender, posted or under the drive. */
static void lend(host_t *host, posting_t *posting, bool drive) {
    static uint8_t bytes[3u * (HEADER_LEN + 4u) + 3u + 2u + 1u];
    static link_events_lender_actions_t lending;
    static link_events_gate_actions_t delivering;
    stream_t stream;
    link_events_carried_link_t link;
    size_t raised;
    memset(host, 0, sizeof(*host));
    memset(posting, 0, sizeof(*posting));
    memset(&lending, 0, sizeof(lending));
    memset(&delivering, 0, sizeof(delivering));
    memset(reports, 0, sizeof(reports));
    lending.realization = SCE_ACTION_PERFORMS;
    lending.forward = on_forward;
    lending.user_data = host;
    delivering.realization = SCE_ACTION_PERFORMS;
    delivering.deliver = on_deliver;
    delivering.user_data = host;

    CHECK(link_events_rx_pool_init_over(&pool, arena, sizeof(arena), SLOTS, SLOT_LEN), "four slots of 4128 bytes");
    REQUIRE_STARTED(link_events_lender_init_with_actions(&lender, &lending), LINK_EVENTS_LENDER_START_OK);
    REQUIRE_STARTED(link_events_gate_init_with_actions(&gate, &delivering), LINK_EVENTS_GATE_START_OK);
    link_events_lender_register_link_frames_carried(&lender, &pool);
    link_events_lender_run(&lender);
    link_events_gate_run(&gate);
    posting->sm = &lender;
    posting->instance = sce_slot_index_none();
    posting->drive = drive;
    CHECK(link_events_lender_open_link_carried(&lender, &STREAM, &posting->instance) == SCE_LINK_OPENED,
          "the table holds a first instance");

    stream.bytes = bytes;
    stream.len = lent_stream(bytes);
    stream.at = 0u;
    stream.piece = 512u;
    CHECK(stream.len == sizeof(bytes), "the stream fills its buffer");
    link_events_carried_link_init(&link, stream_on(&stream));
    raised = link_events_carried_link_pump_over(&link, &pool, stream_fill, 0, inject_carried, refused_carried, posting);
    CHECK(stream.at == stream.len && !link_events_carried_link_is_starved(&link),
          "the pump read the stream to its end");
    link_events_carried_link_close_over(&link, &pool);
    CHECK(raised == 3u && posting->taken == 3u && posting->other == 0u && posting->refused == 0u,
          "each frame is taken");
}

/* What the gate makes of the two requests, whichever way the lender took its
   events: the first delivered as the view of the slot the stream wrote it in,
   while its request holds the slot, and the second dropped while the gate
   delivers; every slot the pool's again once both steps are done, each
   released once. */
static void the_gate_delivers_the_first_request_in_its_slot(const host_t *host) {
    CHECK(host->forwards == 2u && host->taken[0] && host->taken[1], "the gate took a request of each forwarded view");
    CHECK(host->forwarded_at[0] != SIZE_MAX && host->forwarded_at[1] != SIZE_MAX,
          "each view the lender's duty was lent names bytes in the pool's storage");
    CHECK(link_events_lender_get_forwarded(&lender) == 2u && link_events_lender_get_dropped(&lender) == 1u,
          "two frames for the target the lender serves, one for another");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 2u,
          "the gate's two queued requests hold their slots, and the dropped frame's is the pool's again");

    link_events_gate_step(&gate);
    CHECK(host->deliveries == 1u && host->delivered[0].address == 0x0E80u && host->delivered[0].len == 3u &&
              host->delivered[0].bytes[0] == 0xDEu && host->delivered[0].bytes[1] == 0xADu &&
              host->delivered[0].bytes[2] == 0xBEu,
          "the first request is delivered with the bytes of its frame");
    CHECK(host->delivered[0].at == host->forwarded_at[0], "read where the stream wrote them, no byte copied");
    CHECK(host->delivered[0].free == SLOTS - 2u, "while each request still holds its slot");
    CHECK(link_events_gate_get_delivered(&gate) == 1u && link_events_gate_get_dropped(&gate) == 1u,
          "the second request comes while the gate delivers, and is dropped");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS &&
              link_events_rx_pool_over_ownership_violations(&pool) == 0u,
          "every slot is back with the pool, each released once");
}

/* Posted: the lender's entries hold the slots their frames are in until the
   lender's step is done with each, and the gate's requests hold them on. */
static void a_slot_lent_on_by_a_post_reaches_a_second_machine(void) {
    static host_t host;
    static posting_t posting;
    lend(&host, &posting, false);
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 3u, "each posted event holds its frame's slot");
    CHECK(host.forwards == 0u, "nothing is forwarded before the step");
    link_events_lender_step(&lender);
    the_gate_delivers_the_first_request_in_its_slot(&host);

    /* A view kept past every hold names a slot the pool lent again or holds
       free: the gate refuses a request of it, and the pool counts the hold. */
    CHECK(!link_events_gate_raise_gate_request_typed(&gate, &host.requests[0]),
          "a request of a view whose slot the pool took back is refused");
    CHECK(link_events_rx_pool_over_ownership_violations(&pool) == 1u, "the pool counts the stale hold");
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS, "and holds every slot free");
    link_events_gate_destroy(&gate);
    link_events_lender_destroy(&lender);
}

/* Under the drive: the delivery holds the slot for the call that processes the
   event, and the gate's request holds it past the call. */
static void a_slot_lent_on_under_the_drive_reaches_a_second_machine(void) {
    static host_t host;
    static posting_t posting;
    lend(&host, &posting, true);
    the_gate_delivers_the_first_request_in_its_slot(&host);
    link_events_gate_destroy(&gate);
    link_events_lender_destroy(&lender);
}

/* A machine destroyed with a request queued releases the slot it holds. */
static void a_gate_destroyed_with_a_request_queued_releases_its_slot(void) {
    static host_t host;
    static posting_t posting;
    lend(&host, &posting, true);
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS - 2u, "the gate's requests hold their slots");
    link_events_gate_destroy(&gate);
    CHECK(link_events_rx_pool_over_free_count(&pool) == SLOTS &&
              link_events_rx_pool_over_ownership_violations(&pool) == 0u,
          "the gate's destruction releases each slot its queue held, once");
    link_events_lender_destroy(&lender);
}

int main(void) {
    a_slot_lent_on_by_a_post_reaches_a_second_machine();
    a_slot_lent_on_under_the_drive_reaches_a_second_machine();
    a_gate_destroyed_with_a_request_queued_releases_its_slot();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("a slot lent on reaches a second machine: every check passed\n");
    return 0;
}
