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
 * The pool and the world are reached through tables of operations, the
 * separate-vtable shape of sce/forge/link.h: a generated link supplies the
 * table over its pool's lending form (<link>_over.h), and the storage of the
 * places, their batches and their armed slots is the caller's.
 *
 * This is the behaviour docs/formal/LinkChannel.tla states.
 */

#ifndef SCE_FORGE_LINK_BATCH_H
#define SCE_FORGE_LINK_BATCH_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/sample.h>

#include "sce/forge/codec.h"
#include "sce/forge/link.h"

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

/* What a world did with a frame it was lent. */
typedef enum {
    /* Sent, or copied, before `tx_lend` returned: the slot returns at once. */
    SCE_LINK_LENDING_DONE = 0,
    /* The world reads the frame until `tx_completed` answers its ticket. */
    SCE_LINK_LENDING_HELD = 1,
    /* The world did not take the frame; its slot returns to the pool. */
    SCE_LINK_LENDING_REFUSED = 2
} sce_link_lending_t;

/* The lending transmit operation of the world below a link (docs/adr/0111,
 * D3), beside the copying `sce_forge_link_ops_t.tx`: the world is lent the
 * bytes of a slot under a ticket, the slot's handle, and says when it is done
 * with them. */
typedef struct {
    /* The world can take a frame now. */
    bool (*tx_ready)(void *self);
    /* Send `frame`, lent under `ticket`; a held frame stays valid and
     * unwritten until `tx_completed` answers its ticket. */
    sce_link_lending_t (*tx_lend)(void *self, sce_slot_handle_t ticket, sce_forge_link_tx_frame_t frame);
    /* The ticket of a held frame the world is done with, into `*ticket`. */
    bool (*tx_completed)(void *self, sce_slot_handle_t *ticket);
} sce_link_lend_ops_t;

/* A lending world: its operations and its state. */
typedef struct {
    const sce_link_lend_ops_t *ops;
    void *self;
} sce_link_lender_t;

static inline bool sce_link_copying_ready(void *self) {
    (void)self;
    return true;
}

static inline sce_link_lending_t sce_link_copying_lend(void *self, sce_slot_handle_t ticket,
                                                       sce_forge_link_tx_frame_t frame) {
    sce_forge_link_t *driver = (sce_forge_link_t *)self;
    (void)ticket;
    return driver->ops->tx(driver->self, frame) == SCE_FORGE_LINK_OK ? SCE_LINK_LENDING_DONE : SCE_LINK_LENDING_REFUSED;
}

static inline bool sce_link_copying_completed(void *self, sce_slot_handle_t *ticket) {
    (void)self;
    (void)ticket;
    return false;
}

/* A copying driver lends as it sends: its `tx` copies what it keeps, so every
 * frame is done when `tx` returns, and one it refuses is refused. */
static inline sce_link_lender_t sce_link_copying_lender(sce_forge_link_t *driver) {
    static const sce_link_lend_ops_t ops = {sce_link_copying_ready, sce_link_copying_lend, sce_link_copying_completed};
    sce_link_lender_t lender;
    lender.ops = &ops;
    lender.self = driver;
    return lender;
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

/* The place freed, its generation advanced so every key of the instance that
 * held it is stale. */
static inline void sce_link_vacate(sce_link_place_t *place) {
    place->life = SCE_LINK_VACANT;
    place->generation += 1u;
}

/* The host opens an instance with what its transport states, into
 * `*instance`: false when every place is held, the slot length passes the
 * pool's, the frame limit is zero, or the instance is streamed and its
 * longest frame's length does not fit the headroom, which holds it in at
 * most eight bytes. */
static inline bool sce_link_open(sce_link_channel_t *channel, sce_link_opened_t opened, sce_link_instance_t *instance) {
    if (opened.slot_len > channel->ops->slot_len(channel->pool) || opened.frame_limit == 0u ||
        (opened.streamed && !sce_link_length_fits(opened.frame_limit, channel->headroom))) {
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

/* The driver's turn: the slots `lender` is done with returned to the pool,
 * then the instance's armed slots taken while the world can take a frame,
 * the lowest stage first and each stage in arming order, each with its
 * prefix written in front of the frame: a streamed frame's length,
 * little-endian, in the headroom's width, which sce_link_open checked holds
 * it; none for a datagram. */
static inline sce_link_pumped_t sce_link_pump(const sce_link_instance_t *instance, sce_link_lender_t lender) {
    sce_link_pumped_t pumped = {0u, 0u, 0u};
    sce_link_channel_t *channel = instance->channel;
    sce_slot_handle_t ticket;
    if (channel == NULL) {
        return pumped;
    }
    while (lender.ops->tx_completed(lender.self, &ticket)) {
        sce_link_complete(channel, ticket);
        ++pumped.completed;
    }
    while (lender.ops->tx_ready(lender.self)) {
        sce_link_place_t *place = sce_link_named(channel, instance->key);
        sce_slot_handle_t armed;
        sce_forge_link_tx_frame_t frame;
        uint8_t prefix[8];
        size_t width;
        size_t length = 0u;
        size_t range_len = 0u;
        const uint8_t *range;
        if (place == NULL || !sce_link_take_next(channel, instance->key, &armed, &length)) {
            break;
        }
        width = place->opened.streamed ? channel->headroom : 0u;
        for (size_t at = 0; at < width && at < sizeof prefix; ++at) {
            prefix[at] = (uint8_t)(((uint64_t)length >> (8u * at)) & 0xFFu);
        }
        range = channel->ops->take(channel->pool, armed, prefix, width, &range_len);
        if (range == NULL) {
            ++pumped.refused;
            continue;
        }
        ++pumped.taken;
        ticket = armed;
        ticket.state = SCE_SLOT_DMA_BUSY_TX;
        frame.data = range;
        frame.len = range_len;
        switch (lender.ops->tx_lend(lender.self, ticket, frame)) {
        case SCE_LINK_LENDING_HELD:
            break;
        case SCE_LINK_LENDING_DONE:
            sce_link_complete(channel, ticket);
            ++pumped.completed;
            break;
        case SCE_LINK_LENDING_REFUSED:
        default:
            sce_link_complete(channel, ticket);
            ++pumped.refused;
            break;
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

#endif /* SCE_FORGE_LINK_BATCH_H */
