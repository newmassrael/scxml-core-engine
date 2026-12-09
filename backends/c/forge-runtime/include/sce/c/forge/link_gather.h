/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge — frames gathered in the slots of a link's receive pool (C11;
 * docs/adr/0111, D2 and D4, amendment of 2026-12-08).
 *
 * Mirrors `backends/rust/link-runtime/src/gather.rs`. A link with an
 * `<sce:rx-pool>` receives each frame into a slot of the pool and lends the
 * slot to the frame's delivery, so an event the frame raises reads it where
 * the world wrote it. Three parties meet here:
 *
 *  - the world below the link, which writes the bytes it is asked for into the
 *    room it is handed (sce_forge_link_fill_fn of sce/c/forge/link.h), where the
 *    `rx` of its ops table hands out a piece of its own;
 *  - the pool, by the operations a generated link supplies over its rx-pool's
 *    lending form (sce_link_rx_pool_ops_t): a slot armed, its room, the slot
 *    lent once its frame is whole, and the delivery's hold released;
 *  - the instance's reader (sce_link_gather_t), which holds what one instance
 *    keeps between two pumps: the slot a frame of its stream is partly read
 *    into, whether its last pump found no free slot, and the frame whose
 *    event its consumer did not take.
 *
 * A stream is asked for what its reader asks for (sce_link_deframe_ask): the
 * rest of a header, then the rest of the frame the header states. So no fill
 * passes a frame's end, a frame is whole in one slot, and the bytes not asked
 * for stay with the world, which is where they wait while the pool has no free
 * slot. Datagrams are asked for one at a time, each whole.
 *
 * The delivery holds its frame's slot once, from the frame's last byte to the
 * return of the call it is handed to. An event that outlives the call takes a
 * hold of its own, and the slot returns to the pool at the release that leaves
 * none. A delivery that answers false stopped at an event its consumer did not
 * take (`<sce:backpressure>block</sce:backpressure>`, docs/adr/0111, D2): it
 * keeps its hold and its frame, nothing more is read, and the next pump hands
 * the frame on again before anything else. The Rust reader has no such
 * answer, since the inbox a Rust machine's link is pumped into takes every
 * event.
 */

#ifndef SCE_C_FORGE_LINK_GATHER_H
#define SCE_C_FORGE_LINK_GATHER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/sample.h>
#include <sce/slot_index.h>

#include "sce/c/forge/link.h"
#include "sce/c/forge/link_stream.h"

#ifdef __cplusplus
extern "C" {
#endif

/* A link's receive pool, as its instances gather frames into it (docs/adr/0111,
 * D4): a slot armed for a frame, its room, lent to the frame's delivery once
 * the frame is whole and named by its index from then on, and returned at the
 * release that leaves no hold. An armed slot is named by the pool's handle. */
typedef struct {
    /* Arm a free slot at the pool's slot length into `*slot`; false when
     * every slot the pool counts is out. */
    bool (*arm)(void *pool, sce_slot_handle_t *slot);
    /* The room of an armed slot, which the world writes the frame into, and
     * its length in `*len`; NULL for a slot the pool does not hold armed. */
    uint8_t *(*room)(void *pool, sce_slot_handle_t *slot, size_t *len);
    /* The frame is whole: lend the slot to its delivery, which holds it once.
     * Answers the slot's bytes, the frame at their front, and the index the
     * frame's events carry in `*index`; NULL for a slot the pool does not
     * hold armed. The handle names nothing afterwards, and the bytes are read
     * only until the delivery's hold is released. */
    const uint8_t *(*lend)(void *pool, sce_slot_handle_t *slot, sce_slot_index_t *index);
    /* Return an armed slot that holds no frame to the pool. */
    void (*give_back)(void *pool, sce_slot_handle_t *slot);
    /* Release one hold of a lent slot: the last returns it to the pool. */
    bool (*release)(void *pool, sce_slot_index_t index);
} sce_link_rx_pool_ops_t;

/* What the reading over a pool hands on. */
typedef enum {
    /* A whole frame, `bytes`/`len`, in the slot `index` names, which the
     * call holds. */
    SCE_LINK_GATHERED_FRAME = 0,
    /* A frame of `length` bytes, past a slot of the pool. Of a stream
     * `bytes`/`len` are its header, and its bytes are read past and not
     * kept; of datagrams nothing of it is handed on, and `len` is 0. */
    SCE_LINK_GATHERED_OVERSIZE = 1,
    /* A header refused (`bytes`/`len`, empty where a slot cannot hold a
     * header): the stream has no boundary to read on from. `refused` is the
     * judgment's refusal of it, or 0 where no judgment refused it, as of
     * SCE_LINK_READ_LOST. */
    SCE_LINK_GATHERED_LOST = 2,
} sce_link_gathered_kind_t;

typedef struct {
    sce_link_gathered_kind_t kind;
    /* The slot a whole frame is in; sce_slot_index_none() otherwise. */
    sce_slot_index_t index;
    const uint8_t *bytes;
    size_t len;
    size_t length;
    /* A whole frame's count of what its deliveries handed on, 0 at its first
     * and kept from one delivery of it to the next: the delivery's to count
     * on, so that a frame handed on again goes on from where it stopped. */
    size_t *done;
    /* Of a lost header the judgment refused, what the judgment answered,
     * never 0; 0 of every other end. */
    int refused;
} sce_link_gathered_t;

/* Where a frame, an oversize frame or a lost header is handed. Of a whole
 * frame the answer is whether it was delivered to its end: false keeps the
 * delivery's hold of the slot, and the frame is handed on again by the next
 * pump. The answer of the other two is not read. */
typedef bool (*sce_link_gathered_fn)(void *ctx, const sce_link_gathered_t *gathered);

/* What one instance's receive path over a pool keeps between two pumps: the
 * slot a frame of its stream is partly read into (`armed`, `slot`), whether
 * its last pump found no free slot, and the frame whose event the consumer
 * did not take (`blocked`: its slot's index, its bytes and how much of it
 * was handed on). */
typedef struct {
    sce_slot_handle_t slot;
    bool armed;
    bool starved;
    bool blocked;
    sce_slot_index_t index;
    const uint8_t *frame;
    size_t frame_len;
    size_t done;
} sce_link_gather_t;

/* An instance that holds no slot. */
static inline void sce_link_gather_init(sce_link_gather_t *gather) {
    gather->slot.state = SCE_SLOT_INVALID;
    gather->slot.idx = 0u;
    gather->armed = false;
    gather->starved = false;
    gather->blocked = false;
    gather->index = sce_slot_index_none();
    gather->frame = NULL;
    gather->frame_len = 0u;
    gather->done = 0u;
}

/* The last pump stopped because the pool had no free slot: what it did not
 * read is still with the world, and the next pump arms again. */
static inline bool sce_link_gather_is_starved(const sce_link_gather_t *gather) {
    return gather->starved;
}

/* The instance holds a frame whose event the consumer did not take: its next
 * pump hands the frame on again, and reads nothing until it is delivered to
 * its end. */
static inline bool sce_link_gather_is_blocked(const sce_link_gather_t *gather) {
    return gather->blocked;
}

/* The instance holds an armed slot of the pool between two pumps: a frame of
 * its stream is partly read. */
static inline bool sce_link_gather_holds_a_slot(const sce_link_gather_t *gather) {
    return gather->armed;
}

/* Hand the frame of a blocked delivery on again. True when the instance holds
 * no such frame, or its delivery now came to its end and its hold is
 * released; false while the consumer still takes no event of it. */
static inline bool sce_link_gather_resume(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool,
                                          sce_link_gathered_fn each, void *ctx) {
    sce_link_gathered_t gathered;
    if (!gather->blocked) {
        return true;
    }
    gathered.kind = SCE_LINK_GATHERED_FRAME;
    gathered.index = gather->index;
    gathered.bytes = gather->frame;
    gathered.len = gather->frame_len;
    gathered.length = gather->frame_len;
    gathered.done = &gather->done;
    gathered.refused = 0;
    if (!each(ctx, &gathered)) {
        return false;
    }
    gather->blocked = false;
    gather->frame = NULL;
    gather->frame_len = 0u;
    (void)ops->release(pool, gather->index);
    gather->index = sce_slot_index_none();
    return true;
}

/* Lend the armed slot, whose first `whole` bytes are a frame, to its
 * delivery: hand `each` the slot's index and the frame, and release the
 * delivery's hold when it answers true. False when the delivery stopped: the
 * instance keeps the frame and its hold. A slot the pool does not lend raises
 * nothing. */
static inline bool sce_link_gather_deliver(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool,
                                           size_t whole, sce_link_gathered_fn each, void *ctx) {
    sce_link_gathered_t gathered;
    sce_slot_index_t index = sce_slot_index_none();
    const uint8_t *bytes = ops->lend(pool, &gather->slot, &index);
    gather->armed = false;
    gather->slot.state = SCE_SLOT_INVALID;
    if (bytes == NULL) {
        return true;
    }
    gather->done = 0u;
    gathered.kind = SCE_LINK_GATHERED_FRAME;
    gathered.index = index;
    gathered.bytes = bytes;
    gathered.len = whole;
    gathered.length = whole;
    gathered.done = &gather->done;
    gathered.refused = 0;
    if (!each(ctx, &gathered)) {
        gather->blocked = true;
        gather->index = index;
        gather->frame = bytes;
        gather->frame_len = whole;
        return false;
    }
    (void)ops->release(pool, index);
    return true;
}

/* Hand on what is no frame: an oversize frame, or a lost header with the
 * judgment's refusal of it (`refused`, 0 where no judgment refused it). */
static inline void sce_link_gather_tell(sce_link_gathered_kind_t kind, const uint8_t *bytes, size_t len, size_t length,
                                        int refused, sce_link_gathered_fn each, void *ctx) {
    sce_link_gathered_t gathered;
    gathered.kind = kind;
    gathered.index = sce_slot_index_none();
    gathered.bytes = bytes;
    gathered.len = len;
    gathered.length = length;
    gathered.done = NULL;
    gathered.refused = refused;
    (void)each(ctx, &gathered);
}

/* The room of the slot the instance reads into, armed first where it holds
 * none, and its length in `*len`; NULL, the pump starved, when the pool has
 * no free slot. */
static inline uint8_t *sce_link_gather_room(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool,
                                            size_t *len) {
    uint8_t *room;
    if (!gather->armed) {
        if (!ops->arm(pool, &gather->slot)) {
            gather->starved = true;
            return NULL;
        }
        gather->armed = true;
    }
    room = ops->room(pool, &gather->slot, len);
    if (room == NULL) {
        /* A slot the pool no longer holds armed is none of the instance's. */
        gather->armed = false;
        gather->slot.state = SCE_SLOT_INVALID;
        gather->starved = true;
    }
    return room;
}

/* Return the slot the instance reads into to the pool. */
static inline void sce_link_gather_give_back(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool) {
    if (gather->armed) {
        ops->give_back(pool, &gather->slot);
        gather->armed = false;
        gather->slot.state = SCE_SLOT_INVALID;
    }
}

/* How the reading into one slot ended. */
typedef enum {
    /* A frame is whole in the slot. */
    SCE_LINK_GATHER_ENDED_FRAME = 0,
    /* The world has nothing more pending. */
    SCE_LINK_GATHER_ENDED_IDLE = 1,
    /* The stream is lost. */
    SCE_LINK_GATHER_ENDED_LOST = 2,
} sce_link_gather_ended_t;

/* Read into `room`, an armed slot's, until a frame is whole in it (its length
 * in `*whole`), the world has nothing more pending, or the stream is lost. An
 * oversize frame is handed to `each` and read past through the room, which
 * holds nothing of a frame meanwhile. */
static inline sce_link_gather_ended_t sce_link_gather_read(sce_link_deframe_t *stream,
                                                           const sce_link_header_length_t *length, uint8_t *room,
                                                           size_t room_len, sce_forge_link_fill_fn fill, void *world,
                                                           sce_link_judge_fn judge, sce_link_gathered_fn each,
                                                           void *ctx, size_t *whole) {
    sce_link_read_t read;
    if (length->header == 0u || room_len < length->header) {
        /* No header fits the slot, so no boundary is ever read. */
        sce_link_deframe_lose(stream);
        sce_link_gather_tell(SCE_LINK_GATHERED_LOST, room, 0u, 0u, 0, each, ctx);
        return SCE_LINK_GATHER_ENDED_LOST;
    }
    for (;;) {
        sce_link_ask_t ask = sce_link_deframe_ask(stream, length);
        size_t got = 0u;
        if (ask.skip) {
            size_t most = ask.len < room_len ? ask.len : room_len;
            if (!fill(world, room, most, &got) || got == 0u) {
                return SCE_LINK_GATHER_ENDED_IDLE;
            }
            sce_link_deframe_skipped(stream, got < most ? got : most);
            continue;
        }
        if (!fill(world, room + ask.at, ask.len, &got) || got == 0u) {
            return SCE_LINK_GATHER_ENDED_IDLE;
        }
        if (got > ask.len) {
            got = ask.len;
        }
        if (!sce_link_deframe_stored(stream, length, room, room_len, got, judge, ctx, &read)) {
            continue;
        }
        if (read.kind == SCE_LINK_READ_FRAME) {
            *whole = read.len;
            return SCE_LINK_GATHER_ENDED_FRAME;
        }
        if (read.kind == SCE_LINK_READ_OVERSIZE) {
            sce_link_gather_tell(SCE_LINK_GATHERED_OVERSIZE, read.bytes, read.len, read.length, 0, each, ctx);
            continue;
        }
        sce_link_gather_tell(SCE_LINK_GATHERED_LOST, read.bytes, read.len, 0u, read.refused, each, ctx);
        return SCE_LINK_GATHER_ENDED_LOST;
    }
}

/* Read what the stream below holds, each frame into a slot of `pool`
 * (docs/adr/0111, amendment of 2026-12-08). The world is asked through `fill`
 * for what `stream` asks for and writes it in the slot, and each whole frame
 * is handed to `each` in the slot it was read into, with the slot's index. A
 * frame whose header states a length past the slot is read past and handed on
 * as oversize. `judge` judges each header once it is whole and states a
 * frame, and once only (none where it is NULL): a header it refuses loses the
 * stream and is handed on with its refusal (`refused`), as a header that
 * states a frame shorter than itself, or one a slot cannot hold, loses it with
 * `refused` 0. `ctx` is handed to `judge` and to `each`.
 *
 * A frame an earlier pump's delivery stopped at is handed on again first, and
 * nothing is read while it still stops. The reading stops when the world has
 * nothing more pending, the slot kept while it holds a part of a frame and
 * returned otherwise; when the stream is lost; when a delivery stops
 * (sce_link_gather_is_blocked); and when the pool has no free slot
 * (sce_link_gather_is_starved). */
static inline void sce_link_gather_stream(sce_link_gather_t *gather, sce_link_deframe_t *stream,
                                          const sce_link_header_length_t *length, const sce_link_rx_pool_ops_t *ops,
                                          void *pool, sce_forge_link_fill_fn fill, void *world, sce_link_judge_fn judge,
                                          sce_link_gathered_fn each, void *ctx) {
    gather->starved = false;
    if (!sce_link_gather_resume(gather, ops, pool, each, ctx)) {
        return;
    }
    while (!stream->lost) {
        size_t room_len = 0u;
        size_t whole = 0u;
        uint8_t *room = sce_link_gather_room(gather, ops, pool, &room_len);
        if (room == NULL) {
            return;
        }
        switch (sce_link_gather_read(stream, length, room, room_len, fill, world, judge, each, ctx, &whole)) {
        case SCE_LINK_GATHER_ENDED_FRAME:
            if (!sce_link_gather_deliver(gather, ops, pool, whole, each, ctx)) {
                return;
            }
            break;
        case SCE_LINK_GATHER_ENDED_IDLE:
            if (stream->held == 0u) {
                sce_link_gather_give_back(gather, ops, pool);
            }
            return;
        case SCE_LINK_GATHER_ENDED_LOST:
        default:
            sce_link_gather_give_back(gather, ops, pool);
            return;
        }
    }
}

/* Read the datagrams the world below holds, each into a slot of `pool`, and
 * hand each to `each` in the slot it was read into, with the slot's index. A
 * datagram longer than a slot is handed on as oversize, by its length.
 *
 * A datagram an earlier pump's delivery stopped at is handed on again first,
 * and nothing is read while it still stops. The reading stops when the world
 * has nothing more pending, the slot returned; when a delivery stops
 * (sce_link_gather_is_blocked); and when the pool has no free slot
 * (sce_link_gather_is_starved). */
static inline void sce_link_gather_datagrams(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool,
                                             sce_forge_link_fill_fn fill, void *world, sce_link_gathered_fn each,
                                             void *ctx) {
    gather->starved = false;
    if (!sce_link_gather_resume(gather, ops, pool, each, ctx)) {
        return;
    }
    for (;;) {
        size_t room_len = 0u;
        size_t length = 0u;
        uint8_t *room = sce_link_gather_room(gather, ops, pool, &room_len);
        if (room == NULL) {
            return;
        }
        if (!fill(world, room, room_len, &length)) {
            sce_link_gather_give_back(gather, ops, pool);
            return;
        }
        if (length > room_len) {
            sce_link_gather_tell(SCE_LINK_GATHERED_OVERSIZE, room, 0u, length, 0, each, ctx);
            continue;
        }
        if (!sce_link_gather_deliver(gather, ops, pool, length, each, ctx)) {
            return;
        }
    }
}

/* The instance receives no more: the slot it holds for a frame partly read
 * returns to the pool, and the hold of a frame whose delivery stopped is
 * released. It is pumped no more after this. */
static inline void sce_link_gather_close(sce_link_gather_t *gather, const sce_link_rx_pool_ops_t *ops, void *pool) {
    sce_link_gather_give_back(gather, ops, pool);
    if (gather->blocked) {
        (void)ops->release(pool, gather->index);
    }
    sce_link_gather_init(gather);
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_LINK_GATHER_H */
