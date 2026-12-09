/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge: a link's batching transmit side (C11), docs/adr/0111, D3 and D4.
 *
 * Mirrors backends/rust/link-runtime/src/batch.rs. The instances of one link
 * build their batches in slots of the transmit pool they share, and the
 * driver takes what they armed.
 *
 * The machine owns its batches. An instance holds at most one open batch per
 * stage, in a slot the pool lent it with the link's headroom in front. The
 * machine opens a batch with its envelope, appends messages while the batch
 * stays within the instance's frame limit, and arms it; each operation
 * answers an outcome of sce:std/link/tx_outcome.scxml at once, and one that
 * does not answer ok changes nothing. The driver runs outside the macrostep:
 * it takes armed slots in strict priority of their stage, and in arming order
 * within a stage, writes the link's prefix into the headroom, lends prefix
 * and batch to its world as one range, and returns the slot to the pool when
 * the world is done with it. The machine lowers an instance's frame limit and
 * never raises it, and asks its close, after what it armed has been taken or
 * at once with what it armed discarded. The host ends an instance by saying
 * so, sce_link_close; C11 has no destructor, so that call is the only end.
 *
 * The pool and the stack are reached through tables of operations, the
 * separate-vtable shape of sce/c/forge/link.h: a generated link supplies the
 * table over its pool's lending form (<link>_over.h), and the storage of the
 * places, their batches and their armed slots is the caller's. The driver is
 * a body of the seam sce:std/link/link_lend.scxml, proved against its
 * contracts (docs/adr/0170, the amendment in order step 5), run over struct
 * link_lend_world, which hands each range to the deployment's stack.
 *
 * This is the behaviour docs/formal/LinkChannel.tla states.
 */

#ifndef SCE_C_FORGE_LINK_BATCH_H
#define SCE_C_FORGE_LINK_BATCH_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/sample.h>

#include "sce/c/forge/codec.h"
#include "sce/c/forge/link.h"
/* The seam sce:std/link/link_lend.scxml, generated into the C11 runtime's
 * seams (tools/codegen/trees/runtime-c.toml): the operations of the body the
 * pump runs and the world it runs them over. */
#include "seams/generated/link_lend.h"

#ifdef __cplusplus
extern "C" {
#endif

/* What an operation of the transmit side did: sce:std/link/tx_outcome.scxml,
 * value for value. An outcome other than OK changes nothing. */
typedef enum {
    SCE_LINK_TX_OK = 0,
    SCE_LINK_TX_SLOT_FULL = 1,
    SCE_LINK_TX_POOL_EXHAUSTED = 2,
    SCE_LINK_TX_PAST_LIMIT = 3,
    SCE_LINK_TX_SLOT_SHORT = 4,
    SCE_LINK_TX_ENCODE_REFUSED = 5,
    SCE_LINK_TX_NO_OPEN_BATCH = 6,
    SCE_LINK_TX_BATCH_OPEN = 7,
    SCE_LINK_TX_STALE_LINK = 8,
    SCE_LINK_TX_NOT_LOWER = 9,
    SCE_LINK_TX_LIMIT_SHORT = 10
} sce_link_tx_outcome_t;

/* Why an instance closed: sce:std/link/close_reason.scxml, value for value.
 * UNCLAIMED and RESTORED are the engine's (a dial's), and DROPPED is a value
 * dropped without its close, which C11 has no destructor to make. */
typedef enum {
    SCE_LINK_CLOSE_ASKED = 0,
    SCE_LINK_CLOSE_DISCARDED = 1,
    SCE_LINK_CLOSE_PEER = 2,
    SCE_LINK_CLOSE_HOST = 3,
    SCE_LINK_CLOSE_UNCLAIMED = 4,
    SCE_LINK_CLOSE_RESTORED = 5,
    SCE_LINK_CLOSE_DROPPED = 6
} sce_link_close_reason_t;

/* Why the host closes an instance: sce:std/link/close_cause.scxml, value for
 * value. */
typedef enum { SCE_LINK_CAUSE_PEER = 0, SCE_LINK_CAUSE_HOST = 1 } sce_link_close_cause_t;

/* The record of an instance's closed event: sce:std/link/closed.scxml. */
typedef struct {
    sce_link_close_reason_t reason;
    uint32_t unsent;
} sce_link_closed_t;

/* What an encoding of a message into a batch did. */
typedef enum {
    /* It wrote the message; `*written` says how many bytes. */
    SCE_LINK_ENCODED = 0,
    /* The room it was given is too short for the message. */
    SCE_LINK_ENCODE_SHORT = 1,
    /* The codec cannot write the value. */
    SCE_LINK_ENCODE_REFUSED = 2
} sce_link_encoding_t;

/* A codec's answer as an encoding: a buffer overflow is a short room. */
static inline sce_link_encoding_t sce_link_encoding_of(sce_forge_codec_status_t status) {
    if (status == SCE_FORGE_CODEC_OK) {
        return SCE_LINK_ENCODED;
    }
    if (status == SCE_FORGE_CODEC_BUFFER_OVERFLOW) {
        return SCE_LINK_ENCODE_SHORT;
    }
    return SCE_LINK_ENCODE_REFUSED;
}

/* Encode `value` into the `len` bytes at `room`. */
typedef sce_link_encoding_t (*sce_link_encode_fn)(const void *value, uint8_t *room, size_t len, size_t *written);

/* A message of a batch: a value and the encoding of its row's codec. A
 * generated link makes one per outbound row, typed, by
 * <link>_message_<row>. */
typedef struct {
    sce_link_encode_fn encode;
    const void *value;
} sce_link_message_t;

/* What a pool did with a lending. */
typedef enum {
    SCE_LINK_LENT = 0,
    /* Every slot the pool counts is out. */
    SCE_LINK_LEND_EXHAUSTED = 1,
    /* The length cannot hold the headroom and one byte, or passes the pool's
     * slot length. */
    SCE_LINK_LEND_SHORT = 2
} sce_link_lend_t;

/* A link's transmit pool, as the instances of a batching link lend from it
 * (docs/adr/0111, D4): a slot lent for a batch, its frame's room, armed for
 * the driver, taken with the link's prefix in front, and returned when the
 * world is done with it. Every slot is named by the pool's handle. */
typedef struct {
    /* The pool's slot length: the most an instance's slot may be. */
    size_t (*slot_len)(void *pool);
    /* Lend a free slot `len` bytes long, `headroom` of them kept in front of
     * the frame, into `*slot`. */
    sce_link_lend_t (*lend)(void *pool, size_t len, size_t headroom, sce_slot_handle_t *slot);
    /* The frame's room of a lent slot, its bytes after the headroom, and
     * their count in `*len`; NULL for a slot the pool did not lend. */
    uint8_t *(*room)(void *pool, sce_slot_handle_t *slot, size_t *len);
    /* Arm a lent slot whose first `frame` bytes of room hold the frame; the
     * handle then names the armed slot. False, the slot unchanged, when the
     * frame is longer than the room. */
    bool (*arm)(void *pool, sce_slot_handle_t *slot, size_t frame);
    /* Return a lent slot to the pool unarmed. */
    void (*give_back)(void *pool, sce_slot_handle_t *slot);
    /* Return an armed slot the driver never took to the pool, unsent. */
    bool (*unarm)(void *pool, sce_slot_handle_t armed);
    /* Take an armed slot for the world, `prefix` written just in front of
     * its frame: the bytes of prefix and frame as one range, their count in
     * `*len`, or NULL on a refusal. Nothing writes the slot, and the range
     * is read only, until `complete` returns it. */
    const uint8_t *(*take)(void *pool, sce_slot_handle_t armed, const uint8_t *prefix, size_t prefix_len, size_t *len);
    /* Return a slot the driver took to the pool: the world is done with it. */
    bool (*complete)(void *pool, sce_slot_handle_t busy);
} sce_link_pool_ops_t;

/* The stack below a lending driver (docs/adr/0111, D3): what reads a range of
 * a slot in place, named by the slot's handle, and says when it reads it no
 * more. It is the world of the seam sce:std/link/link_lend.scxml as a
 * deployment gives it; struct link_lend_world below adapts it to the seam's
 * world, which the seam's body is proved over. */
typedef struct {
    /* The stack takes a range now; while it does not, the armed slots wait. */
    bool (*accepts)(void *self);
    /* Send `range`, the bytes of the slot `index` names: HELD while the stack
     * still reads it, the range valid and unwritten until `finished` answers
     * otherwise for `index`; DONE when it sent it and reads it no more;
     * REFUSED when it sent nothing of it and reads it no more. */
    LendOutcome_t (*send)(void *self, sce_slot_handle_t index, sce_forge_link_tx_frame_t range);
    /* What the stack did with the range of `index` it answered HELD. */
    LendOutcome_t (*finished)(void *self, sce_slot_handle_t index);
} sce_link_stack_ops_t;

/* The world of the seam link_lend a batching link's pump runs a body of it
 * over (docs/adr/0170, the amendment in order step 5): a stack, with the
 * range the pump took for the body's next take, the last range the stack said
 * it reads no more, and the slot the body returned, which the pump gives back
 * to the pool. A range is named to the seam by its slot's index and the
 * generation 0: this pool's handle counts no generation.
 *
 * transmit hands the stack the range the pump took, when the body names that
 * range; tx_complete returns a slot only when the stack said last it is done
 * with that range, the call's precondition, so no slot the stack still reads
 * returns to the pool whatever a body does. A program defines the seam's
 * world calls over it once, by SCE_LINK_LEND_WORLD_CALLS. */
struct link_lend_world {
    const sce_link_stack_ops_t *ops;
    void *stack;
    bool staged;
    size_t staged_slot;
    sce_forge_link_tx_frame_t staged_range;
    bool finished;
    size_t finished_slot;
    bool returned;
    size_t returned_slot;
};

/* The world over the stack `stack` of the operations `ops`, holding no
 * range. */
static inline void sce_link_lend_world_init(link_lend_world_t *world, const sce_link_stack_ops_t *ops, void *stack) {
    world->ops = ops;
    world->stack = stack;
    world->staged = false;
    world->staged_slot = 0u;
    world->staged_range.data = NULL;
    world->staged_range.len = 0u;
    world->finished = false;
    world->finished_slot = 0u;
    world->returned = false;
    world->returned_slot = 0u;
}

/* The handle of a slot the stack was lent. */
static inline sce_slot_handle_t sce_link_lent_handle(size_t slot) {
    sce_slot_handle_t handle;
    handle.state = SCE_SLOT_DMA_BUSY_TX;
    handle.idx = slot;
    return handle;
}

static inline bool sce_link_lend_world_accepts(link_lend_world_t *world) {
    return world->ops->accepts(world->stack);
}

static inline LendOutcome_t sce_link_lend_world_transmit(link_lend_world_t *world, uint32_t slot, uint64_t generation,
                                                         uint32_t length) {
    LendOutcome_t outcome;
    bool lent = world->staged && generation == 0u && world->staged_slot == (size_t)slot &&
                world->staged_range.len == (size_t)length;
    /* Only the range the pump took for this call is handed on, and only under
     * its own index and length: a body that names another range is answered
     * REFUSED, and no slot is returned for it. */
    world->staged = false;
    if (!lent) {
        return LEND_OUTCOME_REFUSED;
    }
    outcome = world->ops->send(world->stack, sce_link_lent_handle((size_t)slot), world->staged_range);
    if (outcome != LEND_OUTCOME_HELD) {
        world->finished = true;
        world->finished_slot = (size_t)slot;
    }
    return outcome;
}

static inline LendOutcome_t sce_link_lend_world_finished(link_lend_world_t *world, uint32_t slot, uint64_t generation) {
    LendOutcome_t outcome;
    if (generation != 0u) {
        return LEND_OUTCOME_HELD;
    }
    outcome = world->ops->finished(world->stack, sce_link_lent_handle((size_t)slot));
    if (outcome != LEND_OUTCOME_HELD) {
        world->finished = true;
        world->finished_slot = (size_t)slot;
    }
    return outcome;
}

static inline void sce_link_lend_world_tx_complete(link_lend_world_t *world, uint32_t slot, uint64_t generation) {
    if (world->finished && generation == 0u && world->finished_slot == (size_t)slot) {
        world->finished = false;
        world->returned = true;
        world->returned_slot = (size_t)slot;
    }
}

/* The seam's world calls, defined over struct link_lend_world: written once
 * in the one translation unit of a program that defines them. */
#define SCE_LINK_LEND_WORLD_CALLS                                                                                      \
    bool link_lend_world_accepts(link_lend_world_t *world) {                                                           \
        return sce_link_lend_world_accepts(world);                                                                     \
    }                                                                                                                  \
    LendOutcome_t link_lend_world_transmit(link_lend_world_t *world, uint32_t slot, uint64_t generation,               \
                                           uint32_t length) {                                                          \
        return sce_link_lend_world_transmit(world, slot, generation, length);                                          \
    }                                                                                                                  \
    LendOutcome_t link_lend_world_finished(link_lend_world_t *world, uint32_t slot, uint64_t generation) {             \
        return sce_link_lend_world_finished(world, slot, generation);                                                  \
    }                                                                                                                  \
    void link_lend_world_tx_complete(link_lend_world_t *world, uint32_t slot, uint64_t generation) {                   \
        sce_link_lend_world_tx_complete(world, slot, generation);                                                      \
    }

static inline bool sce_link_copying_accepts(void *self) {
    (void)self;
    return true;
}

static inline LendOutcome_t sce_link_copying_send(void *self, sce_slot_handle_t index,
                                                  sce_forge_link_tx_frame_t range) {
    sce_forge_link_t *driver = (sce_forge_link_t *)self;
    (void)index;
    return driver->ops->tx(driver->self, range) == SCE_FORGE_LINK_OK ? LEND_OUTCOME_DONE : LEND_OUTCOME_REFUSED;
}

static inline LendOutcome_t sce_link_copying_finished(void *self, sce_slot_handle_t index) {
    (void)self;
    (void)index;
    return LEND_OUTCOME_DONE;
}

/* A copying driver is a stack that is done with each range when its `tx`
 * returns: it copies what it keeps, so it holds no range, and one it refuses
 * is refused. */
static inline void sce_link_copying_world(link_lend_world_t *world, sce_forge_link_t *driver) {
    static const sce_link_stack_ops_t ops = {sce_link_copying_accepts, sce_link_copying_send,
                                             sce_link_copying_finished};
    sce_link_lend_world_init(world, &ops, driver);
}

/* What the host states of an instance it opens (docs/adr/0111, D3, "A
 * run-time frame limit"): the transport's own. */
typedef struct {
    /* The length of each slot the instance lends, its headroom among it. */
    size_t slot_len;
    /* The longest frame the instance sends, its prefix not counted. */
    size_t frame_limit;
    /* The transport is a byte stream, so the frame's length is written into
     * the headroom in front of it, little-endian (docs/adr/0111, D4). */
    bool streamed;
} sce_link_opened_t;

/* Which of the events of an instance its link declares (<sce:tx-room>,
 * <sce:tx-idle>, <sce:closed>); one it does not declare is never posted. */
typedef struct {
    bool room;
    bool idle;
    bool closed;
} sce_link_posts_t;

/* An event posted for an instance. */
typedef enum {
    /* <sce:tx-room>: a slot returned to the pool after an operation of the
     * instance answered POOL_EXHAUSTED. */
    SCE_LINK_EVENT_ROOM = 0,
    /* <sce:tx-idle>: the driver took every slot the instance armed while it
     * holds an open batch. */
    SCE_LINK_EVENT_IDLE = 1,
    /* <sce:closed>: the instance closed; its last event, after which its key
     * is stale. */
    SCE_LINK_EVENT_CLOSED = 2
} sce_link_event_kind_t;

typedef struct {
    sce_link_event_kind_t kind;
    /* The record of a CLOSED event. */
    sce_link_closed_t closed;
} sce_link_event_t;

/* An instance's name, as the machine holds it: its place in the channel and
 * the generation of the opening there, so a key kept past its instance's end
 * names no instance. */
typedef struct {
    size_t at;
    uint64_t generation;
} sce_link_key_t;

static inline bool sce_link_key_eq(sce_link_key_t a, sce_link_key_t b) {
    return a.at == b.at && a.generation == b.generation;
}

/* What a pump of an instance's driver did. */
typedef struct {
    /* The armed slots taken and lent to the world. */
    size_t taken;
    /* The slots returned to the pool because the world was done with them. */
    size_t completed;
    /* The frames the pool or the world refused. */
    size_t refused;
} sce_link_pumped_t;

/* Where an instance is in its life. */
typedef enum {
    SCE_LINK_VACANT = 0,
    SCE_LINK_OPEN = 1,
    /* The machine asked its close, once what it armed has been taken. */
    SCE_LINK_ASKED_DRAIN = 2,
    /* The machine asked its close at once, what it armed returned. */
    SCE_LINK_ASKED_DISCARD = 3,
    /* The instance ended; its closed record waits to be taken. */
    SCE_LINK_ENDED = 4
} sce_link_life_t;

/* A batch open on a stage of a place. */
typedef struct {
    bool open;
    bool messages;
    sce_slot_handle_t slot;
    size_t used;
} sce_link_batch_t;

/* A slot a place armed: its stage, its place in the arming order, and the
 * length of its frame, which a streamed instance's prefix states. */
typedef struct {
    bool armed;
    uint8_t stage;
    uint64_t order;
    sce_slot_handle_t slot;
    size_t length;
} sce_link_armed_t;

/* One place of a channel. */
typedef struct {
    sce_link_life_t life;
    uint64_t generation;
    sce_link_opened_t opened;
    uint64_t order;
    uint32_t unsent;
    bool wants_room;
    bool room;
    bool idle;
    bool has_closed;
    sce_link_closed_t closed;
} sce_link_place_t;

/* The instances of one batching link over the transmit pool they share
 * (docs/adr/0111, D3): `place_count` places, `stages` stages each, at most
 * `armed_per_place` slots armed by an instance at once (the pool's slot
 * count bounds it). The storage is the caller's: `places[place_count]`,
 * `batches[place_count * stages]` and `armed[place_count * armed_per_place]`,
 * outliving the channel. */
typedef struct {
    const sce_link_pool_ops_t *ops;
    void *pool;
    size_t headroom;
    /* The link writes a length of its own in front of a streamed frame; a link
     * its framer's header frames writes none (docs/adr/0111, amendment of
     * 2026-12-07). */
    bool prefixed;
    sce_link_posts_t posts;
    sce_link_place_t *places;
    size_t place_count;
    sce_link_batch_t *batches;
    size_t stages;
    sce_link_armed_t *armed;
    size_t armed_per_place;
} sce_link_channel_t;

/* A link instance as the host holds it: its channel and its key. The host
 * ends it by sce_link_close, after which it names no channel. */
typedef struct {
    sce_link_channel_t *channel;
    sce_link_key_t key;
} sce_link_instance_t;

/* A channel of no instance over `pool`, each slot lent with `headroom` in
 * front of its frame, posting the events `posts` names. */
static inline void sce_link_channel_init(sce_link_channel_t *channel, const sce_link_pool_ops_t *ops, void *pool,
                                         size_t headroom, sce_link_posts_t posts, sce_link_place_t *places,
                                         size_t place_count, sce_link_batch_t *batches, size_t stages,
                                         sce_link_armed_t *armed, size_t armed_per_place) {
    channel->ops = ops;
    channel->pool = pool;
    channel->headroom = headroom;
    channel->prefixed = true;
    channel->posts = posts;
    channel->places = places;
    channel->place_count = place_count;
    channel->batches = batches;
    channel->stages = stages;
    channel->armed = armed;
    channel->armed_per_place = armed_per_place;
    for (size_t at = 0; at < place_count; ++at) {
        sce_link_place_t *place = &places[at];
        place->life = SCE_LINK_VACANT;
        place->generation = 0u;
        place->opened.slot_len = 0u;
        place->opened.frame_limit = 0u;
        place->opened.streamed = false;
        place->order = 0u;
        place->unsent = 0u;
        place->wants_room = false;
        place->room = false;
        place->idle = false;
        place->has_closed = false;
        place->closed.reason = SCE_LINK_CLOSE_ASKED;
        place->closed.unsent = 0u;
        for (size_t stage = 0; stage < stages; ++stage) {
            batches[at * stages + stage].open = false;
        }
        for (size_t slot = 0; slot < armed_per_place; ++slot) {
            armed[at * armed_per_place + slot].armed = false;
        }
    }
}

/* A length up to `limit` is written in `width` bytes, at most eight. */
static inline bool sce_link_length_fits(size_t limit, size_t width) {
    if (width == 0u || width > 8u) {
        return false;
    }
    if (width == 8u) {
        return true;
    }
    return ((uint64_t)limit >> (8u * width)) == 0u;
}

static inline uint32_t sce_link_add_unsent(uint32_t unsent, uint32_t more) {
    return unsent > UINT32_MAX - more ? UINT32_MAX : unsent + more;
}

/* The place `key` names, whatever its life. */
static inline sce_link_place_t *sce_link_named(sce_link_channel_t *channel, sce_link_key_t key) {
    sce_link_place_t *place;
    if (key.at >= channel->place_count) {
        return NULL;
    }
    place = &channel->places[key.at];
    return place->generation == key.generation ? place : NULL;
}

/* The place `key` names, when the machine may use it: open, and not asked to
 * close. */
static inline sce_link_place_t *sce_link_usable(sce_link_channel_t *channel, sce_link_key_t key) {
    sce_link_place_t *place = sce_link_named(channel, key);
    return place != NULL && place->life == SCE_LINK_OPEN ? place : NULL;
}

static inline sce_link_batch_t *sce_link_batch_at(sce_link_channel_t *channel, size_t at, size_t stage) {
    return &channel->batches[at * channel->stages + stage];
}

static inline sce_link_armed_t *sce_link_armed_at(sce_link_channel_t *channel, size_t at, size_t slot) {
    return &channel->armed[at * channel->armed_per_place + slot];
}

static inline size_t sce_link_armed_count(sce_link_channel_t *channel, size_t at) {
    size_t count = 0u;
    for (size_t slot = 0; slot < channel->armed_per_place; ++slot) {
        if (sce_link_armed_at(channel, at, slot)->armed) {
            ++count;
        }
    }
    return count;
}

static inline bool sce_link_holds_an_open_batch(sce_link_channel_t *channel, size_t at) {
    for (size_t stage = 0; stage < channel->stages; ++stage) {
        if (sce_link_batch_at(channel, at, stage)->open) {
            return true;
        }
    }
    return false;
}

/* The longest a batch may grow: the instance's frame limit, and the room its
 * slot leaves after the headroom. */
static inline size_t sce_link_frame_cap(const sce_link_channel_t *channel, const sce_link_place_t *place) {
    size_t room = place->opened.slot_len > channel->headroom ? place->opened.slot_len - channel->headroom : 0u;
    return place->opened.frame_limit < room ? place->opened.frame_limit : room;
}

/* A slot returned to the pool: each instance that asked for room is told, but
 * the one at `but` when `has_but`, and none that has ended. */
static inline void sce_link_tell_room(sce_link_channel_t *channel, bool has_but, size_t but) {
    for (size_t at = 0; at < channel->place_count; ++at) {
        sce_link_place_t *place = &channel->places[at];
        bool living = place->life == SCE_LINK_OPEN || place->life == SCE_LINK_ASKED_DRAIN ||
                      place->life == SCE_LINK_ASKED_DISCARD;
        if (place->wants_room && living && !(has_but && at == but)) {
            place->wants_room = false;
            place->room = channel->posts.room;
        }
    }
}

/* Every batch open on the place returned to the pool unarmed; how many. */
static inline size_t sce_link_return_open(sce_link_channel_t *channel, size_t at) {
    size_t returned = 0u;
    for (size_t stage = 0; stage < channel->stages; ++stage) {
        sce_link_batch_t *batch = sce_link_batch_at(channel, at, stage);
        if (batch->open) {
            batch->open = false;
            channel->ops->give_back(channel->pool, &batch->slot);
            ++returned;
        }
    }
    return returned;
}

/* Every slot the place armed and the driver never took returned to the pool
 * unsent; how many. */
static inline uint32_t sce_link_return_armed(sce_link_channel_t *channel, size_t at) {
    uint32_t returned = 0u;
    for (size_t slot = 0; slot < channel->armed_per_place; ++slot) {
        sce_link_armed_t *armed = sce_link_armed_at(channel, at, slot);
        if (armed->armed) {
            armed->armed = false;
            if (channel->ops->unarm(channel->pool, armed->slot)) {
                returned = sce_link_add_unsent(returned, 1u);
            }
        }
    }
    return returned;
}

/* A channel of no instance over `pool` for a link its framer's header frames
 * (docs/adr/0111, amendment of 2026-12-07): a frame is the bytes its messages
 * encode to, each one of the framer's, and the link writes nothing in front of
 * it, so a slot keeps no headroom and a streamed instance's frame limit needs
 * no length of the link's own to fit. */
static inline void sce_link_channel_init_framed_by_header(sce_link_channel_t *channel, const sce_link_pool_ops_t *ops,
                                                          void *pool, sce_link_posts_t posts, sce_link_place_t *places,
                                                          size_t place_count, sce_link_batch_t *batches, size_t stages,
                                                          sce_link_armed_t *armed, size_t armed_per_place) {
    sce_link_channel_init(channel, ops, pool, 0u, posts, places, place_count, batches, stages, armed, armed_per_place);
    channel->prefixed = false;
}

/* The place freed, its generation advanced so every key of the instance that
 * held it is stale. */
static inline void sce_link_vacate(sce_link_place_t *place) {
    place->life = SCE_LINK_VACANT;
    place->generation += 1u;
}

/* The host opens an instance with what its transport states, into
 * `*instance`: false when every place is held, the slot length passes the
 * pool's, the frame limit is zero, or the instance is streamed, the link
 * writes a length of its own in front of a frame, and its longest frame's
 * length does not fit the headroom, which holds it in at most eight bytes. */
static inline bool sce_link_open(sce_link_channel_t *channel, sce_link_opened_t opened, sce_link_instance_t *instance) {
    if (opened.slot_len > channel->ops->slot_len(channel->pool) || opened.frame_limit == 0u ||
        (opened.streamed && channel->prefixed && !sce_link_length_fits(opened.frame_limit, channel->headroom))) {
        return false;
    }
    for (size_t at = 0; at < channel->place_count; ++at) {
        sce_link_place_t *place = &channel->places[at];
        if (place->life == SCE_LINK_VACANT) {
            place->life = SCE_LINK_OPEN;
            place->opened = opened;
            place->order = 0u;
            place->unsent = 0u;
            place->wants_room = false;
            place->room = false;
            place->idle = false;
            place->has_closed = false;
            instance->channel = channel;
            instance->key.at = at;
            instance->key.generation = place->generation;
            return true;
        }
    }
    return false;
}

/* <sce:link-open>: a free slot lent to `stage`, the envelope encoded at the
 * start of its frame. A stage at or past the link's count holds no batch and
 * opens none. */
static inline sce_link_tx_outcome_t sce_link_open_batch(sce_link_channel_t *channel, sce_link_key_t key, uint8_t stage,
                                                        sce_link_message_t envelope) {
    sce_link_place_t *place = sce_link_usable(channel, key);
    sce_link_batch_t *batch;
    sce_slot_handle_t slot;
    sce_link_lend_t lent;
    sce_link_encoding_t encoded;
    uint8_t *room;
    size_t room_len = 0u;
    size_t cap;
    size_t used = 0u;
    if (place == NULL) {
        return SCE_LINK_TX_STALE_LINK;
    }
    if ((size_t)stage >= channel->stages) {
        return SCE_LINK_TX_NO_OPEN_BATCH;
    }
    batch = sce_link_batch_at(channel, key.at, stage);
    if (batch->open) {
        return SCE_LINK_TX_BATCH_OPEN;
    }
    if (place->opened.slot_len <= channel->headroom) {
        return SCE_LINK_TX_SLOT_SHORT;
    }
    lent = channel->ops->lend(channel->pool, place->opened.slot_len, channel->headroom, &slot);
    if (lent == SCE_LINK_LEND_EXHAUSTED) {
        place->wants_room = true;
        return SCE_LINK_TX_POOL_EXHAUSTED;
    }
    if (lent != SCE_LINK_LENT) {
        return SCE_LINK_TX_SLOT_SHORT;
    }
    room = channel->ops->room(channel->pool, &slot, &room_len);
    cap = sce_link_frame_cap(channel, place);
    if (cap > room_len) {
        cap = room_len;
    }
    encoded = room == NULL ? SCE_LINK_ENCODE_SHORT : envelope.encode(envelope.value, room, cap, &used);
    if (encoded == SCE_LINK_ENCODED && used <= cap) {
        batch->open = true;
        batch->messages = false;
        batch->slot = slot;
        batch->used = used;
        return SCE_LINK_TX_OK;
    }
    channel->ops->give_back(channel->pool, &slot);
    return encoded == SCE_LINK_ENCODE_REFUSED ? SCE_LINK_TX_ENCODE_REFUSED : SCE_LINK_TX_PAST_LIMIT;
}

/* <sce:link-append>: a message encoded at the end of the batch open on
 * `stage`. One that does not fit is rolled back: SLOT_FULL when the batch
 * holds a message besides its envelope, so the machine arms it and opens
 * another, and PAST_LIMIT when it holds its envelope alone, which no batch
 * has more room than. */
static inline sce_link_tx_outcome_t sce_link_append(sce_link_channel_t *channel, sce_link_key_t key, uint8_t stage,
                                                    sce_link_message_t message) {
    sce_link_place_t *place = sce_link_usable(channel, key);
    sce_link_batch_t *batch;
    sce_link_tx_outcome_t full;
    sce_link_encoding_t encoded;
    uint8_t *room;
    size_t room_len = 0u;
    size_t cap;
    size_t length = 0u;
    if (place == NULL) {
        return SCE_LINK_TX_STALE_LINK;
    }
    if ((size_t)stage >= channel->stages) {
        return SCE_LINK_TX_NO_OPEN_BATCH;
    }
    batch = sce_link_batch_at(channel, key.at, stage);
    if (!batch->open) {
        return SCE_LINK_TX_NO_OPEN_BATCH;
    }
    room = channel->ops->room(channel->pool, &batch->slot, &room_len);
    cap = sce_link_frame_cap(channel, place);
    if (cap > room_len) {
        cap = room_len;
    }
    full = batch->messages ? SCE_LINK_TX_SLOT_FULL : SCE_LINK_TX_PAST_LIMIT;
    if (room == NULL || batch->used > cap) {
        return full;
    }
    encoded = message.encode(message.value, room + batch->used, cap - batch->used, &length);
    if (encoded == SCE_LINK_ENCODED && length <= cap - batch->used) {
        batch->used += length;
        batch->messages = true;
        return SCE_LINK_TX_OK;
    }
    return encoded == SCE_LINK_ENCODE_REFUSED ? SCE_LINK_TX_ENCODE_REFUSED : full;
}

/* <sce:link-arm>: the batch open on `stage` queued for the driver, behind
 * what the stage armed before it. */
static inline sce_link_tx_outcome_t sce_link_arm(sce_link_channel_t *channel, sce_link_key_t key, uint8_t stage) {
    sce_link_place_t *place = sce_link_usable(channel, key);
    sce_link_armed_t *armed = NULL;
    sce_link_batch_t *batch;
    if (place == NULL) {
        return SCE_LINK_TX_STALE_LINK;
    }
    for (size_t slot = 0; slot < channel->armed_per_place && armed == NULL; ++slot) {
        if (!sce_link_armed_at(channel, key.at, slot)->armed) {
            armed = sce_link_armed_at(channel, key.at, slot);
        }
    }
    if (armed == NULL) {
        /* Every slot the pool counts is armed by this instance, so the
           batch's own slot cannot be among them: unreachable while
           `armed_per_place` is at least the pool's slot count, and refused
           unchanged. */
        return SCE_LINK_TX_POOL_EXHAUSTED;
    }
    if ((size_t)stage >= channel->stages || !sce_link_batch_at(channel, key.at, stage)->open) {
        return SCE_LINK_TX_NO_OPEN_BATCH;
    }
    batch = sce_link_batch_at(channel, key.at, stage);
    if (!channel->ops->arm(channel->pool, &batch->slot, batch->used)) {
        /* The batch never grows past its slot's room, so the pool arms every
           batch; one it refused stays open as it was. */
        return SCE_LINK_TX_PAST_LIMIT;
    }
    armed->armed = true;
    armed->stage = stage;
    armed->order = place->order;
    armed->slot = batch->slot;
    armed->length = batch->used;
    place->order += 1u;
    batch->open = false;
    return SCE_LINK_TX_OK;
}

/* <sce:link-limit>: the instance's frame limit lowered to `limit`. It only
 * falls: a value above the current limit answers NOT_LOWER, zero
 * LIMIT_SHORT, and a value below a batch open on a stage BATCH_OPEN; the
 * current limit itself is OK and changes nothing. */
static inline sce_link_tx_outcome_t sce_link_lower_limit(sce_link_channel_t *channel, sce_link_key_t key,
                                                         size_t limit) {
    sce_link_place_t *place = sce_link_usable(channel, key);
    if (place == NULL) {
        return SCE_LINK_TX_STALE_LINK;
    }
    if (limit == 0u) {
        return SCE_LINK_TX_LIMIT_SHORT;
    }
    if (limit > place->opened.frame_limit) {
        return SCE_LINK_TX_NOT_LOWER;
    }
    for (size_t stage = 0; stage < channel->stages; ++stage) {
        const sce_link_batch_t *batch = sce_link_batch_at(channel, key.at, stage);
        if (batch->open && batch->used > limit) {
            return SCE_LINK_TX_BATCH_OPEN;
        }
    }
    place->opened.frame_limit = limit;
    return SCE_LINK_TX_OK;
}

/* <sce:link-close>: the machine asks the host to close the instance, its
 * open batches returned to the pool; once what it armed has been taken, or,
 * with `discard`, at once, what it armed returned unsent. Every operation of
 * the instance answers STALE_LINK from then on. */
static inline sce_link_tx_outcome_t sce_link_ask_close(sce_link_channel_t *channel, sce_link_key_t key, bool discard) {
    sce_link_place_t *place = sce_link_usable(channel, key);
    size_t returned;
    if (place == NULL) {
        return SCE_LINK_TX_STALE_LINK;
    }
    returned = sce_link_return_open(channel, key.at);
    if (discard) {
        uint32_t unsent = sce_link_return_armed(channel, key.at);
        place->unsent = sce_link_add_unsent(place->unsent, unsent);
        returned += (size_t)unsent;
        place->life = SCE_LINK_ASKED_DISCARD;
    } else {
        place->life = SCE_LINK_ASKED_DRAIN;
    }
    if (returned > 0u) {
        sce_link_tell_room(channel, true, key.at);
    }
    return SCE_LINK_TX_OK;
}

/* The next event posted for an instance, with the instance's key. An
 * instance's CLOSED comes after every other event of it, and taking it frees
 * the instance's place: its key is stale from then on. */
static inline bool sce_link_next_event(sce_link_channel_t *channel, sce_link_key_t *key, sce_link_event_t *event) {
    for (size_t at = 0; at < channel->place_count; ++at) {
        sce_link_place_t *place = &channel->places[at];
        key->at = at;
        key->generation = place->generation;
        if (place->room) {
            place->room = false;
            event->kind = SCE_LINK_EVENT_ROOM;
            return true;
        }
        if (place->idle) {
            place->idle = false;
            event->kind = SCE_LINK_EVENT_IDLE;
            return true;
        }
        if (place->has_closed) {
            place->has_closed = false;
            event->kind = SCE_LINK_EVENT_CLOSED;
            event->closed = place->closed;
            sce_link_vacate(place);
            return true;
        }
    }
    return false;
}

/* The machine asked the instance's close and the host may complete it now,
 * by sce_link_close: the machine discarded what it armed, or the driver took
 * it all. */
static inline bool sce_link_close_due(const sce_link_instance_t *instance) {
    sce_link_place_t *place;
    if (instance->channel == NULL) {
        return false;
    }
    place = sce_link_named(instance->channel, instance->key);
    if (place == NULL) {
        return false;
    }
    return place->life == SCE_LINK_ASKED_DISCARD ||
           (place->life == SCE_LINK_ASKED_DRAIN && sce_link_armed_count(instance->channel, instance->key.at) == 0u);
}

/* The world is done with the slot `busy` names: it returns to the pool, and
 * every instance that asked for room is told. */
static inline void sce_link_complete(sce_link_channel_t *channel, sce_slot_handle_t busy) {
    if (channel->ops->complete(channel->pool, busy)) {
        sce_link_tell_room(channel, false, 0u);
    }
}

/* The armed slot of the instance at `key` the driver takes next, of the
 * lowest stage and the first armed within it, out of the instance's armed
 * set, with the length of its frame. */
static inline bool sce_link_take_next(sce_link_channel_t *channel, sce_link_key_t key, sce_slot_handle_t *slot,
                                      size_t *length) {
    sce_link_place_t *place = sce_link_named(channel, key);
    sce_link_armed_t *next = NULL;
    if (place == NULL || place->life == SCE_LINK_VACANT || place->life == SCE_LINK_ENDED) {
        return false;
    }
    for (size_t at = 0; at < channel->armed_per_place; ++at) {
        sce_link_armed_t *armed = sce_link_armed_at(channel, key.at, at);
        if (armed->armed && (next == NULL || armed->stage < next->stage ||
                             (armed->stage == next->stage && armed->order < next->order))) {
            next = armed;
        }
    }
    if (next == NULL) {
        return false;
    }
    next->armed = false;
    *slot = next->slot;
    *length = next->length;
    if (channel->posts.idle && sce_link_armed_count(channel, key.at) == 0u &&
        sce_link_holds_an_open_batch(channel, key.at)) {
        place->idle = true;
    }
    return true;
}

/* The slot the body returned through `world`'s tx_complete, if any, back in
 * the pool. */
static inline void sce_link_give_back_returned(sce_link_channel_t *channel, link_lend_world_t *world) {
    if (world->returned) {
        world->returned = false;
        sce_link_complete(channel, sce_link_lent_handle(world->returned_slot));
    }
}

/* The driver's turn, `lend` a body of the seam sce:std/link/link_lend.scxml
 * over `world`: while the body holds a range, the oldest one is asked about
 * and its slot returned once the world reads it no more; then, while the body
 * is ready, the instance's armed slots are taken, the lowest stage first and
 * each stage in arming order, each with its prefix written in front of the
 * frame (a streamed frame's length, little-endian, in the headroom's width,
 * which sce_link_open checked holds it; none for a datagram), and each range
 * handed to the body, which hands it to the world. */
static inline sce_link_pumped_t sce_link_pump(const sce_link_instance_t *instance, link_lend_t *lend,
                                              link_lend_world_t *world) {
    sce_link_pumped_t pumped = {0u, 0u, 0u};
    sce_link_channel_t *channel = instance->channel;
    if (channel == NULL) {
        return pumped;
    }
    while (link_lend_holds(lend, world)) {
        LendCompletionPayload_t completion = link_lend_complete(lend, world);
        sce_link_give_back_returned(channel, world);
        if (completion.outcome == LEND_OUTCOME_HELD) {
            break;
        }
        if (completion.outcome == LEND_OUTCOME_DONE) {
            ++pumped.completed;
        } else {
            ++pumped.refused;
        }
    }
    while (link_lend_ready(lend, world)) {
        sce_link_place_t *place = sce_link_named(channel, instance->key);
        sce_slot_handle_t armed;
        sce_slot_handle_t ticket;
        uint8_t prefix[8];
        size_t width;
        size_t length = 0u;
        size_t range_len = 0u;
        const uint8_t *range;
        LendOutcome_t outcome;
        if (place == NULL || !sce_link_take_next(channel, instance->key, &armed, &length)) {
            break;
        }
        width = (place->opened.streamed && channel->prefixed) ? channel->headroom : 0u;
        for (size_t at = 0; at < width && at < sizeof prefix; ++at) {
            prefix[at] = (uint8_t)(((uint64_t)length >> (8u * at)) & 0xFFu);
        }
        range = channel->ops->take(channel->pool, armed, prefix, width, &range_len);
        if (range == NULL) {
            ++pumped.refused;
            continue;
        }
        ticket = sce_link_lent_handle(armed.idx);
        if ((uint64_t)armed.idx > UINT32_MAX || (uint64_t)range_len > UINT32_MAX) {
            /* A range the seam cannot name is handed to no world. */
            sce_link_complete(channel, ticket);
            ++pumped.refused;
            continue;
        }
        ++pumped.taken;
        world->staged = true;
        world->staged_slot = armed.idx;
        world->staged_range.data = range;
        world->staged_range.len = range_len;
        outcome = link_lend_take(lend, world, (uint32_t)armed.idx, 0u, (uint32_t)range_len);
        world->staged = false;
        sce_link_give_back_returned(channel, world);
        if (outcome == LEND_OUTCOME_DONE) {
            ++pumped.completed;
        } else if (outcome == LEND_OUTCOME_REFUSED) {
            ++pumped.refused;
        }
    }
    return pumped;
}

/* The host ends the instance, for `cause`: its peer closed or the transport
 * was lost (PEER), or its own decision (HOST). Where the machine asked the
 * close, this completes it and the reason is the machine's. What it lent
 * and armed returns to the pool, what it armed counted unsent, and its
 * closed record is posted as its last event. The instance names no channel
 * afterwards, so a second close does nothing. */
static inline void sce_link_close(sce_link_instance_t *instance, sce_link_close_cause_t cause) {
    sce_link_channel_t *channel = instance->channel;
    sce_link_place_t *place;
    sce_link_close_reason_t reason;
    size_t lent;
    uint32_t armed;
    if (channel == NULL) {
        return;
    }
    instance->channel = NULL;
    place = sce_link_named(channel, instance->key);
    if (place == NULL) {
        return;
    }
    switch (place->life) {
    case SCE_LINK_ASKED_DRAIN:
        reason = SCE_LINK_CLOSE_ASKED;
        break;
    case SCE_LINK_ASKED_DISCARD:
        reason = SCE_LINK_CLOSE_DISCARDED;
        break;
    case SCE_LINK_OPEN:
        reason = cause == SCE_LINK_CAUSE_PEER ? SCE_LINK_CLOSE_PEER : SCE_LINK_CLOSE_HOST;
        break;
    case SCE_LINK_VACANT:
    case SCE_LINK_ENDED:
    default:
        return;
    }
    lent = sce_link_return_open(channel, instance->key.at);
    armed = sce_link_return_armed(channel, instance->key.at);
    place->wants_room = false;
    place->room = false;
    place->idle = false;
    if (channel->posts.closed) {
        place->life = SCE_LINK_ENDED;
        place->has_closed = true;
        place->closed.reason = reason;
        place->closed.unsent = sce_link_add_unsent(place->unsent, armed);
    } else {
        sce_link_vacate(place);
    }
    if (lent + (size_t)armed > 0u) {
        sce_link_tell_room(channel, true, instance->key.at);
    }
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_LINK_BATCH_H */
