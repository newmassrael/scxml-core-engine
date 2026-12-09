/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * Frames gathered in the slots of a link's receive pool
 * (sce/c/forge/link_gather.h; docs/adr/0111, D2 and D4, amendment of
 * 2026-12-08): a pool and a world of the test's own, as the tests of
 * backends/rust/link-runtime/src/gather.rs have, and the delivery that stops
 * at an event its consumer does not take, which the C11 reader alone has.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "sce/c/forge/link_gather.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The consumer's header: eight bytes, the payload's length a big-endian
   32-bit number at byte 4, counting what follows. */
static const sce_link_header_length_t HEADER = {8u, 4u, 4u, true, SCE_LINK_COUNTS_FOLLOWING};

/* A frame of the consumer's protocol into `out`: version, its inverse, the
   type, the payload's length, the payload. Returns its length. */
static size_t frame(uint8_t *out, uint16_t kind, const uint8_t *payload, uint32_t len) {
    out[0] = 0x5au;
    out[1] = 0xa5u;
    out[2] = (uint8_t)(kind >> 8u);
    out[3] = (uint8_t)(kind & 0xffu);
    out[4] = (uint8_t)(len >> 24u);
    out[5] = (uint8_t)((len >> 16u) & 0xffu);
    out[6] = (uint8_t)((len >> 8u) & 0xffu);
    out[7] = (uint8_t)(len & 0xffu);
    if (len > 0u) {
        memcpy(out + 8, payload, len);
    }
    return 8u + (size_t)len;
}

#define SLOTS 2u
#define SLOT_LEN 64u

typedef enum { SPOT_FREE = 0, SPOT_ARMED = 1, SPOT_LENT = 2 } spot_t;

/* A receive pool of `count` slots `len` long, its book open to the tests. */
typedef struct {
    size_t count;
    size_t len;
    spot_t spots[SLOTS];
    uint32_t holds[SLOTS];
    uint64_t generations[SLOTS];
    uint8_t bytes[SLOTS][SLOT_LEN];
    /* The next lend is refused, and its slot returned. */
    bool refuse;
} shelf_t;

static void shelf_init(shelf_t *shelf, size_t count, size_t len) {
    memset(shelf, 0, sizeof *shelf);
    shelf->count = count;
    shelf->len = len;
}

static size_t shelf_free(const shelf_t *shelf) {
    size_t free_slots = 0u;
    for (size_t at = 0; at < shelf->count; ++at) {
        if (shelf->spots[at] == SPOT_FREE) {
            ++free_slots;
        }
    }
    return free_slots;
}

static void shelf_end(shelf_t *shelf, size_t at) {
    shelf->spots[at] = SPOT_FREE;
    shelf->holds[at] = 0u;
    shelf->generations[at] += 1u;
}

static bool shelf_armed(const shelf_t *shelf, const sce_slot_handle_t *slot) {
    return slot->state == SCE_SLOT_DMA_ARMED_RX && slot->idx < shelf->count && shelf->spots[slot->idx] == SPOT_ARMED;
}

static bool shelf_named(const shelf_t *shelf, sce_slot_index_t index) {
    return index.slot < shelf->count && shelf->spots[index.slot] == SPOT_LENT &&
           shelf->generations[index.slot] == index.generation;
}

static bool shelf_arm(void *pool, sce_slot_handle_t *slot) {
    shelf_t *shelf = (shelf_t *)pool;
    for (size_t at = 0; at < shelf->count; ++at) {
        if (shelf->spots[at] == SPOT_FREE) {
            shelf->spots[at] = SPOT_ARMED;
            slot->state = SCE_SLOT_DMA_ARMED_RX;
            slot->idx = at;
            return true;
        }
    }
    return false;
}

static uint8_t *shelf_room(void *pool, sce_slot_handle_t *slot, size_t *len) {
    shelf_t *shelf = (shelf_t *)pool;
    if (!shelf_armed(shelf, slot)) {
        return NULL;
    }
    *len = shelf->len;
    return shelf->bytes[slot->idx];
}

static const uint8_t *shelf_lend(void *pool, sce_slot_handle_t *slot, sce_slot_index_t *index) {
    shelf_t *shelf = (shelf_t *)pool;
    size_t at = slot->idx;
    if (!shelf_armed(shelf, slot)) {
        return NULL;
    }
    slot->state = SCE_SLOT_INVALID;
    if (shelf->refuse) {
        shelf->refuse = false;
        shelf_end(shelf, at);
        return NULL;
    }
    shelf->spots[at] = SPOT_LENT;
    shelf->holds[at] = 1u;
    *index = sce_slot_index((uint32_t)at, shelf->generations[at]);
    return shelf->bytes[at];
}

static void shelf_give_back(void *pool, sce_slot_handle_t *slot) {
    shelf_t *shelf = (shelf_t *)pool;
    if (shelf_armed(shelf, slot)) {
        shelf_end(shelf, slot->idx);
        slot->state = SCE_SLOT_INVALID;
    }
}

/* One more hold of a lent slot: an event the frame raised outlives the
   delivery. */
static bool shelf_hold(shelf_t *shelf, sce_slot_index_t index) {
    if (!shelf_named(shelf, index)) {
        return false;
    }
    shelf->holds[index.slot] += 1u;
    return true;
}

static bool shelf_release(void *pool, sce_slot_index_t index) {
    shelf_t *shelf = (shelf_t *)pool;
    if (!shelf_named(shelf, index)) {
        return false;
    }
    shelf->holds[index.slot] -= 1u;
    if (shelf->holds[index.slot] == 0u) {
        shelf_end(shelf, index.slot);
    }
    return true;
}

static const sce_link_rx_pool_ops_t SHELF = {shelf_arm, shelf_room, shelf_lend, shelf_give_back, shelf_release};

#define ASKS 32u

/* A stream that writes its bytes where it is told, no more than `most` at a
   time, and keeps what each fill asked it for. */
typedef struct {
    uint8_t bytes[160];
    size_t len;
    size_t at;
    size_t most;
    size_t asked[ASKS];
    size_t asks;
} wire_t;

static void wire_init(wire_t *wire) {
    memset(wire, 0, sizeof *wire);
    wire->most = SIZE_MAX;
}

static void wire_add(wire_t *wire, const uint8_t *bytes, size_t len) {
    memcpy(wire->bytes + wire->len, bytes, len);
    wire->len += len;
}

static bool wire_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    wire_t *wire = (wire_t *)self;
    size_t n = room_len;
    if (wire->asks < ASKS) {
        wire->asked[wire->asks] = room_len;
    }
    ++wire->asks;
    if (n > wire->most) {
        n = wire->most;
    }
    if (n > wire->len - wire->at) {
        n = wire->len - wire->at;
    }
    if (n == 0u) {
        return false;
    }
    memcpy(room, wire->bytes + wire->at, n);
    wire->at += n;
    *len = n;
    return true;
}

typedef struct {
    const uint8_t *bytes;
    size_t len;
} datagram_t;

/* Datagrams, each written whole where it is told, or its front where it is
   longer than the room. */
typedef struct {
    datagram_t pending[4];
    size_t count;
    size_t next;
} post_t;

static bool post_fill(void *self, uint8_t *room, size_t room_len, size_t *len) {
    post_t *post = (post_t *)self;
    const datagram_t *datagram;
    size_t n;
    if (post->next == post->count) {
        return false;
    }
    datagram = &post->pending[post->next];
    ++post->next;
    n = datagram->len < room_len ? datagram->len : room_len;
    if (n > 0u) {
        memcpy(room, datagram->bytes, n);
    }
    *len = datagram->len;
    return true;
}

#define SEEN 8u

typedef struct {
    sce_link_gathered_kind_t kind;
    uint32_t slot;
    size_t len;
    size_t length;
    /* What the delivery's count was when the frame was handed on. */
    size_t done;
    /* The judgment's refusal a lost header was handed on with. */
    int refused;
    uint8_t bytes[SLOT_LEN];
} seen_t;

/* What a pump handed on, and how the test's consumer answers a frame: holding
   it once more (`keep`), or taking no event of it (`stop`). */
typedef struct {
    shelf_t *shelf;
    bool keep;
    bool stop;
    seen_t seen[SEEN];
    size_t count;
    /* Every frame handed on was in a slot its delivery held once. */
    bool held_once;
    /* The slot of the last frame handed on. */
    sce_slot_index_t last;
    /* How many headers were judged. */
    size_t judged;
} catch_t;

static void catch_init(catch_t *caught, shelf_t *shelf) {
    memset(caught, 0, sizeof *caught);
    caught->shelf = shelf;
    caught->held_once = true;
    caught->last = sce_slot_index_none();
}

/* The framer's judgment of a header, counted: every type but 9, which it
   refuses by its type. */
static int judge(void *ctx, const uint8_t *header, size_t len) {
    catch_t *caught = (catch_t *)ctx;
    (void)len;
    ++caught->judged;
    return header[3] == 9u ? 9 : 0;
}

static bool each(void *ctx, const sce_link_gathered_t *gathered) {
    catch_t *caught = (catch_t *)ctx;
    seen_t *seen;
    if (caught->count == SEEN) {
        ++failures;
        return true;
    }
    seen = &caught->seen[caught->count];
    ++caught->count;
    seen->kind = gathered->kind;
    seen->slot = gathered->index.slot;
    seen->len = gathered->len;
    seen->length = gathered->length;
    seen->done = gathered->done != NULL ? *gathered->done : SIZE_MAX;
    seen->refused = gathered->refused;
    if (gathered->len > 0u) {
        memcpy(seen->bytes, gathered->bytes, gathered->len < SLOT_LEN ? gathered->len : SLOT_LEN);
    }
    if (gathered->kind != SCE_LINK_GATHERED_FRAME) {
        return true;
    }
    caught->last = gathered->index;
    if (!shelf_named(caught->shelf, gathered->index) || caught->shelf->holds[gathered->index.slot] != 1u) {
        caught->held_once = false;
    }
    if (caught->stop) {
        *gathered->done += 1u;
        return false;
    }
    if (caught->keep) {
        (void)shelf_hold(caught->shelf, gathered->index);
    }
    return true;
}

static bool was_frame(const catch_t *caught, size_t at, uint32_t slot, const uint8_t *bytes, size_t len) {
    const seen_t *seen = &caught->seen[at];
    return at < caught->count && seen->kind == SCE_LINK_GATHERED_FRAME && seen->slot == slot && seen->len == len &&
           (len == 0u || memcmp(seen->bytes, bytes, len) == 0);
}

/* One pump of `gather` over `shelf` and `wire`: what it handed on is in
   `caught`. */
static void pump(sce_link_gather_t *gather, sce_link_deframe_t *stream, shelf_t *shelf, wire_t *wire, catch_t *caught) {
    caught->count = 0u;
    sce_link_gather_stream(gather, stream, &HEADER, &SHELF, shelf, wire_fill, wire, judge, each, caught);
}

/* One pump of `gather` over `shelf` and `post`. */
static void deliveries(sce_link_gather_t *gather, shelf_t *shelf, post_t *post, catch_t *caught) {
    caught->count = 0u;
    sce_link_gather_datagrams(gather, &SHELF, shelf, post_fill, post, each, caught);
}

/* Each frame is read into a slot of its own and handed on whole, the world
   asked for a header and then for the payload it states and for nothing past
   it; a delivery nothing outlives returns its slot. */
static void test_a_stream_s_frames_are_each_gathered_whole_in_a_slot(void) {
    static const uint8_t three[3] = {1u, 2u, 3u};
    uint8_t a[8];
    uint8_t b[11];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t a_len = frame(a, 1u, NULL, 0u);
    size_t b_len = frame(b, 2u, three, 3u);
    shelf_init(&shelf, 2u, 64u);
    wire_init(&wire);
    wire_add(&wire, a, a_len);
    wire_add(&wire, b, b_len);
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 2u && was_frame(&caught, 0u, 0u, a, a_len) && was_frame(&caught, 1u, 0u, b, b_len),
          "each frame is handed on whole, the second in the slot the first delivery returned");
    CHECK(caught.held_once, "the delivery holds the slot its frame is in");
    CHECK(wire.asks == 4u && wire.asked[0] == 8u && wire.asked[1] == 8u && wire.asked[2] == 3u && wire.asked[3] == 8u,
          "the world is asked for a header, a header and its payload, and a header that is not there");
    CHECK(shelf_free(&shelf) == 2u && !sce_link_gather_holds_a_slot(&gather), "an idle instance holds no slot");
    CHECK(!sce_link_gather_is_starved(&gather) && !sce_link_gather_is_blocked(&gather),
          "and is neither starved nor blocked");
}

/* A frame an event holds past its delivery keeps its slot, and a pump that
   finds no free slot stops with the rest of the stream unread, which the next
   pump reads once a slot has returned. */
static void test_a_pump_with_no_free_slot_leaves_the_stream_with_the_world(void) {
    static const uint8_t one[1] = {1u};
    static const uint8_t two[2] = {2u, 3u};
    uint8_t a[9];
    uint8_t b[10];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    sce_slot_index_t held;
    size_t a_len = frame(a, 2u, one, 1u);
    size_t b_len = frame(b, 2u, two, 2u);
    shelf_init(&shelf, 1u, 64u);
    wire_init(&wire);
    wire_add(&wire, a, a_len);
    wire_add(&wire, b, b_len);
    catch_init(&caught, &shelf);
    caught.keep = true;
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, a, a_len), "the first frame is handed on");
    CHECK(sce_link_gather_is_starved(&gather), "the pump found no free slot for the second");
    CHECK(wire.at == a_len, "nothing of the second frame was asked for");
    CHECK(shelf.spots[0] == SPOT_LENT && shelf.holds[0] == 1u, "the event's hold keeps the slot");
    held = caught.last;

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 0u && sce_link_gather_is_starved(&gather) && wire.at == a_len, "the pool is still out");

    CHECK(shelf_release(&shelf, held), "the event's step ends");
    caught.keep = false;
    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, b, b_len), "the second frame is read once a slot returned");
    CHECK(!sce_link_gather_is_starved(&gather) && shelf_free(&shelf) == 1u, "and the instance is idle again");
}

/* A frame the world holds a part of keeps its slot until the pump that reads
   the rest, in pieces of whatever length the world gives. */
static void test_a_frame_partly_read_keeps_its_slot_between_pumps(void) {
    static const uint8_t six[6] = {1u, 2u, 3u, 4u, 5u, 6u};
    uint8_t one[14];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t len = frame(one, 2u, six, 6u);
    shelf_init(&shelf, 2u, 64u);
    wire_init(&wire);
    wire_add(&wire, one, 10u);
    wire.most = 3u;
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 0u, "nothing is handed on before the frame is whole");
    CHECK(sce_link_gather_holds_a_slot(&gather) && shelf.spots[0] == SPOT_ARMED, "the instance keeps the armed slot");
    CHECK(stream.held == 10u && !sce_link_gather_is_starved(&gather), "which holds the part read");

    wire_add(&wire, one + 10, len - 10u);
    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, one, len), "the next pump ends the frame in that slot");
    CHECK(!sce_link_gather_holds_a_slot(&gather) && shelf_free(&shelf) == 2u, "and the slot returns");
}

/* A frame whose header states a length past the slot is handed on as oversize
   and read past through the slot, and the frames after it are read as any
   other. */
static void test_an_oversize_frame_is_read_past_and_the_stream_goes_on(void) {
    static const uint8_t two[2] = {9u, 9u};
    uint8_t payload[40];
    uint8_t big[48];
    uint8_t after[10];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t big_len;
    size_t after_len;
    memset(payload, 0x77, sizeof payload);
    big_len = frame(big, 2u, payload, 40u);
    after_len = frame(after, 2u, two, 2u);
    shelf_init(&shelf, 1u, 16u);
    wire_init(&wire);
    wire_add(&wire, big, big_len);
    wire_add(&wire, after, after_len);
    wire.most = 7u;
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 2u && caught.seen[0].kind == SCE_LINK_GATHERED_OVERSIZE && caught.seen[0].length == 48u &&
              caught.seen[0].len == 8u && memcmp(caught.seen[0].bytes, big, 8u) == 0,
          "the oversize frame is handed on by its header and the length it states");
    CHECK(was_frame(&caught, 1u, 0u, after, after_len), "and the frame after it is read as any other");
    CHECK(!stream.lost && wire.at == wire.len && shelf_free(&shelf) == 1u, "an oversize frame keeps the boundary");
}

/* A header the framer refuses loses the stream, handed on with the judgment's
   refusal: the slot returns, and nothing more is asked of the world. */
static void test_a_refused_header_loses_the_stream_and_returns_the_slot(void) {
    static const uint8_t one[1] = {1u};
    uint8_t bad[9];
    uint8_t good[9];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t asks;
    size_t bad_len = frame(bad, 9u, one, 1u);
    size_t good_len = frame(good, 2u, one, 1u);
    shelf_init(&shelf, 1u, 64u);
    wire_init(&wire);
    wire_add(&wire, bad, bad_len);
    wire_add(&wire, good, good_len);
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && caught.seen[0].kind == SCE_LINK_GATHERED_LOST && caught.seen[0].len == 8u,
          "the refused header is handed on as a lost stream");
    CHECK(caught.seen[0].refused == 9, "with the judgment's refusal of it");
    CHECK(stream.lost && shelf_free(&shelf) == 1u && wire.at == 8u, "the slot returns, and only the header was read");

    asks = wire.asks;
    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 0u && wire.asks == asks && !sce_link_gather_is_starved(&gather),
          "a lost stream is asked for nothing");
}

/* The judgment is asked once of each header, whether the world writes it in
   one fill or in several, and a header it refuses is handed on with the
   refusal: what lost the stream is known with no second judgment. Red if the
   reader judges a header again, or hands on a refusal that is not the
   judgment's. */
static void test_each_header_is_judged_once_and_its_refusal_handed_on(void) {
    static const uint8_t two[2] = {1u, 2u};
    static const uint8_t one[1] = {3u};
    uint8_t good[10];
    uint8_t bad[9];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t good_len = frame(good, 2u, two, 2u);
    size_t bad_len = frame(bad, 9u, one, 1u);
    shelf_init(&shelf, 1u, 64u);
    wire_init(&wire);
    wire_add(&wire, good, good_len);
    wire_add(&wire, bad, bad_len);
    wire.most = 3u;
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.judged == 2u, "one judgment of each of the two headers, each written in three fills");
    CHECK(caught.count == 2u && was_frame(&caught, 0u, 0u, good, good_len), "the frame is handed on");
    CHECK(caught.seen[1].kind == SCE_LINK_GATHERED_LOST && caught.seen[1].len == 8u && caught.seen[1].refused == 9,
          "and the refused header with the judgment's refusal");
    CHECK(stream.lost && shelf_free(&shelf) == 1u, "which loses the stream and returns the slot");
}

/* A pool whose slots cannot hold a header reads no boundary: the stream is
   lost before the world is asked for a byte. */
static void test_a_pool_whose_slots_hold_no_header_loses_the_stream(void) {
    static const uint8_t one[1] = {1u};
    uint8_t bytes[9];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t len = frame(bytes, 2u, one, 1u);
    shelf_init(&shelf, 1u, 4u);
    wire_init(&wire);
    wire_add(&wire, bytes, len);
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && caught.seen[0].kind == SCE_LINK_GATHERED_LOST && caught.seen[0].len == 0u,
          "a slot that holds no header loses the stream, with no header to show");
    CHECK(caught.seen[0].refused == 0 && caught.judged == 0u, "and no judgment asked or refusal to show");
    CHECK(stream.lost && wire.asks == 0u && shelf_free(&shelf) == 1u, "before the world is asked for a byte");
}

/* A slot the pool does not lend raises no frame, and the frames after it are
   read as any other. */
static void test_a_slot_the_pool_does_not_lend_raises_no_frame(void) {
    static const uint8_t one[1] = {1u};
    static const uint8_t two[1] = {2u};
    uint8_t a[9];
    uint8_t b[9];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t a_len = frame(a, 2u, one, 1u);
    size_t b_len = frame(b, 2u, two, 1u);
    shelf_init(&shelf, 1u, 64u);
    shelf.refuse = true;
    wire_init(&wire);
    wire_add(&wire, a, a_len);
    wire_add(&wire, b, b_len);
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, b, b_len), "the frame of the refused lend is not handed on");
    CHECK(shelf_free(&shelf) == 1u && !sce_link_gather_is_blocked(&gather), "and the instance holds nothing of it");
}

/* An instance that ends while a frame is partly read returns the slot it
   holds. */
static void test_an_instance_closed_with_a_frame_partly_read_returns_its_slot(void) {
    static const uint8_t three[3] = {1u, 2u, 3u};
    uint8_t one[11];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    (void)frame(one, 2u, three, 3u);
    shelf_init(&shelf, 1u, 64u);
    wire_init(&wire);
    wire_add(&wire, one, 9u);
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 0u && shelf_free(&shelf) == 0u, "a frame partly read holds a slot");
    sce_link_gather_close(&gather, &SHELF, &shelf);
    CHECK(shelf_free(&shelf) == 1u && !sce_link_gather_holds_a_slot(&gather), "which the close returns");
    sce_link_gather_close(&gather, &SHELF, &shelf);
    CHECK(shelf_free(&shelf) == 1u, "an instance that holds no slot returns none");
}

/* A delivery that stops at an event its consumer does not take keeps its frame
   and its hold: nothing more is read, the next pump hands the frame on again
   with the count its deliveries kept, and the stream goes on once it is
   taken. */
static void test_a_delivery_that_stops_keeps_its_frame_until_it_is_taken(void) {
    static const uint8_t one[1] = {1u};
    static const uint8_t two[2] = {2u, 3u};
    uint8_t a[9];
    uint8_t b[10];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t asks;
    size_t a_len = frame(a, 2u, one, 1u);
    size_t b_len = frame(b, 2u, two, 2u);
    shelf_init(&shelf, 2u, 64u);
    wire_init(&wire);
    wire_add(&wire, a, a_len);
    wire_add(&wire, b, b_len);
    catch_init(&caught, &shelf);
    caught.stop = true;
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, a, a_len) && caught.seen[0].done == 0u,
          "the frame is handed on, its count at nothing");
    CHECK(sce_link_gather_is_blocked(&gather) && !sce_link_gather_is_starved(&gather), "the delivery stopped");
    CHECK(shelf.spots[0] == SPOT_LENT && shelf.holds[0] == 1u, "and keeps its hold of the slot");
    CHECK(wire.at == a_len, "nothing of the next frame was asked for");

    asks = wire.asks;
    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, a, a_len) && caught.seen[0].done == 1u,
          "the next pump hands the same frame on, from where its delivery stopped");
    CHECK(sce_link_gather_is_blocked(&gather) && wire.asks == asks, "and reads nothing while it still stops");

    caught.stop = false;
    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(caught.count == 2u && was_frame(&caught, 0u, 0u, a, a_len) && caught.seen[0].done == 2u,
          "the frame is delivered to its end once its event is taken");
    CHECK(was_frame(&caught, 1u, 0u, b, b_len) && caught.seen[1].done == 0u,
          "and the frame behind it is read, its count at nothing");
    CHECK(caught.held_once, "every delivery held its slot once");
    CHECK(!sce_link_gather_is_blocked(&gather) && shelf_free(&shelf) == 2u, "leaving the instance idle");
}

/* An instance that ends while a delivery is stopped releases the hold the
   delivery kept. */
static void test_an_instance_closed_with_a_delivery_stopped_releases_its_hold(void) {
    static const uint8_t one[1] = {1u};
    uint8_t a[9];
    shelf_t shelf;
    wire_t wire;
    catch_t caught;
    sce_link_gather_t gather;
    sce_link_deframe_t stream;
    size_t a_len = frame(a, 2u, one, 1u);
    shelf_init(&shelf, 1u, 64u);
    wire_init(&wire);
    wire_add(&wire, a, a_len);
    catch_init(&caught, &shelf);
    caught.stop = true;
    sce_link_gather_init(&gather);
    sce_link_deframe_init(&stream);

    pump(&gather, &stream, &shelf, &wire, &caught);
    CHECK(sce_link_gather_is_blocked(&gather) && shelf_free(&shelf) == 0u, "a stopped delivery holds its slot");
    sce_link_gather_close(&gather, &SHELF, &shelf);
    CHECK(!sce_link_gather_is_blocked(&gather) && shelf_free(&shelf) == 1u, "which the close releases");
}

/* Each datagram is read whole into a slot and handed on at its own length, an
   empty one among them; one longer than a slot is handed on as oversize, and
   the slot it was read into takes the next. */
static void test_datagrams_are_each_gathered_whole_and_one_past_the_slot_is_refused(void) {
    static const uint8_t three[3] = {1u, 2u, 3u};
    static const uint8_t eight[8] = {4u, 4u, 4u, 4u, 4u, 4u, 4u, 4u};
    uint8_t twenty[20];
    shelf_t shelf;
    post_t post;
    catch_t caught;
    sce_link_gather_t gather;
    memset(twenty, 7, sizeof twenty);
    shelf_init(&shelf, 1u, 8u);
    memset(&post, 0, sizeof post);
    post.pending[0].bytes = three;
    post.pending[0].len = 3u;
    post.pending[1].bytes = twenty;
    post.pending[1].len = 20u;
    post.pending[2].bytes = NULL;
    post.pending[2].len = 0u;
    post.pending[3].bytes = eight;
    post.pending[3].len = 8u;
    post.count = 4u;
    catch_init(&caught, &shelf);
    sce_link_gather_init(&gather);

    deliveries(&gather, &shelf, &post, &caught);
    CHECK(caught.count == 4u && was_frame(&caught, 0u, 0u, three, 3u), "a datagram is handed on at its own length");
    CHECK(caught.seen[1].kind == SCE_LINK_GATHERED_OVERSIZE && caught.seen[1].length == 20u && caught.seen[1].len == 0u,
          "one longer than a slot is handed on as oversize, by its length");
    CHECK(was_frame(&caught, 2u, 0u, NULL, 0u), "an empty datagram is a frame of no bytes");
    CHECK(was_frame(&caught, 3u, 0u, eight, 8u), "and one as long as the slot is whole in it");
    CHECK(caught.held_once && shelf_free(&shelf) == 1u && !sce_link_gather_holds_a_slot(&gather),
          "an idle instance holds no slot");
    CHECK(!sce_link_gather_is_starved(&gather), "and is not starved");
}

/* A datagram waits with the world while the pool has no free slot, and while
   the delivery of the one before it is stopped. */
static void test_a_datagram_waits_with_the_world_while_none_can_be_taken(void) {
    static const uint8_t one[1] = {1u};
    static const uint8_t two[1] = {2u};
    static const uint8_t three[1] = {3u};
    shelf_t shelf;
    post_t post;
    catch_t caught;
    sce_link_gather_t gather;
    sce_slot_index_t held;
    shelf_init(&shelf, 1u, 8u);
    memset(&post, 0, sizeof post);
    post.pending[0].bytes = one;
    post.pending[0].len = 1u;
    post.pending[1].bytes = two;
    post.pending[1].len = 1u;
    post.pending[2].bytes = three;
    post.pending[2].len = 1u;
    post.count = 3u;
    catch_init(&caught, &shelf);
    caught.keep = true;
    sce_link_gather_init(&gather);

    deliveries(&gather, &shelf, &post, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, one, 1u), "the first datagram is handed on");
    CHECK(sce_link_gather_is_starved(&gather) && post.next == 1u, "and the second was not asked for");
    held = caught.last;

    CHECK(shelf_release(&shelf, held), "the event's step ends");
    caught.keep = false;
    caught.stop = true;
    deliveries(&gather, &shelf, &post, &caught);
    CHECK(caught.count == 1u && was_frame(&caught, 0u, 0u, two, 1u) && sce_link_gather_is_blocked(&gather),
          "the second is handed on, and its delivery stops");
    CHECK(!sce_link_gather_is_starved(&gather) && post.next == 2u, "so the third was not asked for");

    caught.stop = false;
    deliveries(&gather, &shelf, &post, &caught);
    CHECK(caught.count == 2u && was_frame(&caught, 0u, 0u, two, 1u) && was_frame(&caught, 1u, 0u, three, 1u),
          "the second is handed on again and taken, then the third");
    CHECK(!sce_link_gather_is_blocked(&gather) && shelf_free(&shelf) == 1u, "leaving the instance idle");
}

int main(void) {
    test_a_stream_s_frames_are_each_gathered_whole_in_a_slot();
    test_a_pump_with_no_free_slot_leaves_the_stream_with_the_world();
    test_a_frame_partly_read_keeps_its_slot_between_pumps();
    test_an_oversize_frame_is_read_past_and_the_stream_goes_on();
    test_a_refused_header_loses_the_stream_and_returns_the_slot();
    test_each_header_is_judged_once_and_its_refusal_handed_on();
    test_a_pool_whose_slots_hold_no_header_loses_the_stream();
    test_a_slot_the_pool_does_not_lend_raises_no_frame();
    test_an_instance_closed_with_a_frame_partly_read_returns_its_slot();
    test_a_delivery_that_stops_keeps_its_frame_until_it_is_taken();
    test_an_instance_closed_with_a_delivery_stopped_releases_its_hold();
    test_datagrams_are_each_gathered_whole_and_one_past_the_slot_is_refused();
    test_a_datagram_waits_with_the_world_while_none_can_be_taken();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    puts("link_gather_c: all passed");
    return 0;
}
