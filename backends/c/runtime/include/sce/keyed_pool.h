// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A keyed pool of statechart instances kept in storage its host lends
// (docs/adr/0113, D7, as amended on 2026-12-05): the bounded form of a machine a
// deployment serves as a pool of sessions, one per key (`sessions:`,
// SCE_MESH.md section 14.4), for a host with no allocator and no session store.
// The C11 port of `sce_rust_runtime::keyed_pool`; both are held to one table,
// tests/mesh/keyed_pool_bounded.json.
//
// The host lends a run of slots and the bytes their keys are kept in, and keeps
// the instances themselves in storage of its own, one machine per slot: this
// header holds the rule, which is the same for every machine, and the host's
// operations (`sce_keyed_pool_ops_t`) start, ask and end the machine in a slot,
// as the host core's `SessionHost` builds a session's machine. The generated
// `<machine>_keyed_pool.h` names the machine's plan, read from the same
// resolution of `sessions:` the host core's peer table is written from.
//
// What a document sees is the host core's rule:
//
//   - an input for a key no instance holds starts the machine from its initial
//     configuration in the lowest free slot and is then delivered to it;
//   - the inputs of one key reach one instance, in the order delivered, each run
//     to completion before the call returns;
//   - an instance whose run reaches a top-level final state is ended and its
//     slot freed, and the next input for its key starts a new one;
//   - when every slot holds a live instance, an input for a new key is shed and
//     reaches no instance, and no live instance is put out for it;
//   - a key that is empty or longer than the plan's bound reaches no instance; a
//     pool that keeps one instance (`key_from: none`) reads no key.
//
// What needs a store it does not have: an idle instance is kept in its slot,
// where the host core would save it and drop it from memory, which a document
// does not see; there is no checkpoint, no durable receipt and no journal.
//
// Header-only, allocation-free and freestanding: it includes no header beyond
// what a freestanding implementation provides. One owner drives a pool, as one
// owns a machine (ARCHITECTURE.md "Engine Threading").

#ifndef SCE_KEYED_POOL_H
#define SCE_KEYED_POOL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Where a pool reads the key of an input: deploy.yaml's `sessions.key_from`, in
   the forms a pool in lent storage serves. */
typedef enum sce_keyed_pool_key_e {
    /* `client`: the key the host names with each input, the name of the link,
       the row or the stream it arrived on. Never empty, and at most the plan's
       `max_key_bytes`. */
    SCE_KEYED_POOL_KEY_CLIENT = 1,
    /* `none`: no key is read. The pool keeps one instance, whose key is the
       empty key, and every input is that instance's. */
    SCE_KEYED_POOL_KEY_ONE = 2
} sce_keyed_pool_key_t;

/* A machine's pool as its deployment declares it. */
typedef struct sce_keyed_pool_plan_s {
    sce_keyed_pool_key_t key;
    /* The most bytes a key holds: 256 for a name the host gives, 0 for the empty
       key of a pool that keeps one instance. */
    size_t max_key_bytes;
    /* deploy.yaml's `sessions.max_live`: the most instances live at once, and so
       the most slots a host may lend. */
    size_t max_live;
} sce_keyed_pool_plan_t;

/* One slot of the run a host lends. Its fields are the pool's. */
typedef struct sce_keyed_pool_slot_s {
    size_t key_len;
    bool live;
} sce_keyed_pool_slot_t;

/* A slot that holds nothing, to build a run of slots from. */
#define SCE_KEYED_POOL_SLOT_EMPTY {0u, false}

/* What the host does to the machine in a slot. `host` is the pointer the pool
   was lent with. */
typedef struct sce_keyed_pool_ops_s {
    /* Start the machine in `slot` for `key` (`key_len` bytes, NULL when it is
       the empty key): constructed and its initial configuration entered. False
       when it refused to start, which leaves nothing in the slot to end. */
    bool (*start)(void *host, size_t slot, const uint8_t *key, size_t key_len);
    /* Whether the machine in `slot` has ended its run at a top-level final state
       (`<machine>_is_in_final_state`). */
    bool (*has_ended)(void *host, size_t slot);
    /* End the machine in `slot` (`<machine>_destroy`): it is removed, and the
       slot is free once this returns. */
    void (*end)(void *host, size_t slot);
} sce_keyed_pool_ops_t;

/* Hand `input` to the machine in `slot` and run it until the input is taken. */
typedef void (*sce_keyed_pool_input_fn)(void *host, size_t slot, const void *input);

/* Visit the live machine in `slot`, whose key is `key` (`key_len` bytes). */
typedef void (*sce_keyed_pool_visit_fn)(void *host, size_t slot, const uint8_t *key, size_t key_len, void *context);

/* Whether a run of slots was taken as a pool's storage. */
typedef enum sce_keyed_pool_lend_e {
    SCE_KEYED_POOL_LENT = 0,
    /* The run holds no slot, and a pool that can hold no instance serves none. */
    SCE_KEYED_POOL_LEND_NO_SLOT,
    /* The run holds more slots than the plan lets a pool keep live. */
    SCE_KEYED_POOL_LEND_PAST_BOUND,
    /* A slot has room for fewer bytes of key than the plan's widest key. */
    SCE_KEYED_POOL_LEND_KEY_ROOM_SHORT
} sce_keyed_pool_lend_t;

/* What one input came to. */
typedef enum sce_keyed_pool_outcome_e {
    /* The input reached the instance of its key. */
    SCE_KEYED_POOL_DELIVERED = 0,
    /* The key is empty or longer than the plan's bound: no instance took it. */
    SCE_KEYED_POOL_KEY_REFUSED,
    /* No instance holds the key and every slot holds a live one: the input is
       shed, and the host tells its sender as its transport does. */
    SCE_KEYED_POOL_SHED,
    /* The machine of a new instance refused to start; its slot holds nothing. */
    SCE_KEYED_POOL_START_REFUSED
} sce_keyed_pool_outcome_t;

typedef struct sce_keyed_pool_answer_s {
    sce_keyed_pool_outcome_t outcome;
    /* Delivered to an instance started for this input. */
    bool started;
    /* Delivered, and the instance ended and was removed. */
    bool ended;
    /* The slot the input was delivered to; SIZE_MAX when it reached none. */
    size_t slot;
} sce_keyed_pool_answer_t;

/* A pool of instances of one machine, each the instance of one key. Its fields
   are the pool's; a host reads them through the functions below. */
typedef struct sce_keyed_pool_s {
    sce_keyed_pool_plan_t plan;
    sce_keyed_pool_slot_t *slots;
    uint8_t *keys;
    size_t key_room;
    size_t limit;
    size_t live;
    const sce_keyed_pool_ops_t *ops;
    void *host;
} sce_keyed_pool_t;

/* The pool of `plan` over the run `slots` of `limit` slots and the bytes `keys`,
   `key_room` of them for each slot (`limit * key_room` in all), every slot
   emptied without ending anything: close a pool before its run is lent again.
   Refused, with `*pool` and the run as they were, when the run holds no slot,
   more than the plan's `max_live`, or `key_room` is narrower than the plan's
   widest key. `ops` and `host` are kept for the life of the pool. */
static inline sce_keyed_pool_lend_t sce_keyed_pool_over(sce_keyed_pool_t *pool, sce_keyed_pool_plan_t plan,
                                                        sce_keyed_pool_slot_t *slots, size_t limit, uint8_t *keys,
                                                        size_t key_room, const sce_keyed_pool_ops_t *ops, void *host) {
    if (limit == 0u || slots == NULL) {
        return SCE_KEYED_POOL_LEND_NO_SLOT;
    }
    if (limit > plan.max_live) {
        return SCE_KEYED_POOL_LEND_PAST_BOUND;
    }
    if (key_room < plan.max_key_bytes || (key_room > 0u && keys == NULL)) {
        return SCE_KEYED_POOL_LEND_KEY_ROOM_SHORT;
    }
    for (size_t i = 0u; i < limit; i++) {
        slots[i].key_len = 0u;
        slots[i].live = false;
    }
    pool->plan = plan;
    pool->slots = slots;
    pool->keys = keys;
    pool->key_room = key_room;
    pool->limit = limit;
    pool->live = 0u;
    pool->ops = ops;
    pool->host = host;
    return SCE_KEYED_POOL_LENT;
}

/* The most instances the pool holds at once: the slots it was lent. */
static inline size_t sce_keyed_pool_limit(const sce_keyed_pool_t *pool) {
    return pool->limit;
}

/* How many instances are live. */
static inline size_t sce_keyed_pool_live(const sce_keyed_pool_t *pool) {
    return pool->live;
}

/* The bytes of the key of `slot`. */
static inline const uint8_t *sce_keyed_pool_key_at_(const sce_keyed_pool_t *pool, size_t slot) {
    return pool->key_room > 0u ? pool->keys + slot * pool->key_room : NULL;
}

/* The key the pool reads of `key`: false for one past the plan's bound or an
   empty one; the empty key under `key_from: none`. */
static inline bool sce_keyed_pool_key_of_(const sce_keyed_pool_t *pool, const uint8_t **key, size_t *key_len) {
    if (pool->plan.key == SCE_KEYED_POOL_KEY_ONE) {
        *key = NULL;
        *key_len = 0u;
        return true;
    }
    return *key != NULL && *key_len > 0u && *key_len <= pool->plan.max_key_bytes;
}

/* Find the live slot whose key is `key` (already read by `_key_of_`). */
static inline bool sce_keyed_pool_find_(const sce_keyed_pool_t *pool, const uint8_t *key, size_t key_len,
                                        size_t *slot) {
    for (size_t i = 0u; i < pool->limit; i++) {
        if (!pool->slots[i].live || pool->slots[i].key_len != key_len) {
            continue;
        }
        const uint8_t *held = sce_keyed_pool_key_at_(pool, i);
        size_t at = 0u;
        while (at < key_len && held[at] == key[at]) {
            at++;
        }
        if (at == key_len) {
            *slot = i;
            return true;
        }
    }
    return false;
}

/* End the instance in `slot` and free it. */
static inline void sce_keyed_pool_vacate_(sce_keyed_pool_t *pool, size_t slot) {
    pool->ops->end(pool->host, slot);
    pool->slots[slot].live = false;
    pool->slots[slot].key_len = 0u;
    pool->live--;
}

/* The slot of the instance of `key` in `*slot`, when one is live; under
   `key_from: none` the one instance's, whatever `key` is. */
static inline bool sce_keyed_pool_find(const sce_keyed_pool_t *pool, const uint8_t *key, size_t key_len, size_t *slot) {
    return sce_keyed_pool_key_of_(pool, &key, &key_len) && sce_keyed_pool_find_(pool, key, key_len, slot);
}

/* Deliver `input` to the instance of `key` (`key_len` bytes): `deliver` is handed
   its slot and raises the input on the machine there. When no instance holds the
   key, the lowest free slot is started for it first (`ops->start`). An instance
   whose run has ended after the input is ended and removed (`ops->end`). */
static inline sce_keyed_pool_answer_t sce_keyed_pool_deliver(sce_keyed_pool_t *pool, const uint8_t *key, size_t key_len,
                                                             sce_keyed_pool_input_fn deliver, const void *input) {
    sce_keyed_pool_answer_t answer;
    answer.outcome = SCE_KEYED_POOL_DELIVERED;
    answer.started = false;
    answer.ended = false;
    answer.slot = SIZE_MAX;
    if (!sce_keyed_pool_key_of_(pool, &key, &key_len)) {
        answer.outcome = SCE_KEYED_POOL_KEY_REFUSED;
        return answer;
    }
    size_t slot = 0u;
    if (!sce_keyed_pool_find_(pool, key, key_len, &slot)) {
        bool vacant = false;
        for (size_t i = 0u; i < pool->limit; i++) {
            if (!pool->slots[i].live) {
                slot = i;
                vacant = true;
                break;
            }
        }
        if (!vacant) {
            answer.outcome = SCE_KEYED_POOL_SHED;
            return answer;
        }
        if (!pool->ops->start(pool->host, slot, key, key_len)) {
            answer.outcome = SCE_KEYED_POOL_START_REFUSED;
            return answer;
        }
        /* A key that is not empty fits the room lent for it, which the pool
           checked was at least the plan's widest key. */
        if (key_len > 0u) {
            uint8_t *held = pool->keys + slot * pool->key_room;
            for (size_t at = 0u; at < key_len; at++) {
                held[at] = key[at];
            }
        }
        pool->slots[slot].key_len = key_len;
        pool->slots[slot].live = true;
        pool->live++;
        answer.started = true;
    }
    deliver(pool->host, slot, input);
    answer.slot = slot;
    if (pool->ops->has_ended(pool->host, slot)) {
        sce_keyed_pool_vacate_(pool, slot);
        answer.ended = true;
    }
    return answer;
}

/* Hand every live instance, in the order of its slot, to `visit` with its key
   and `context`: what a host does to move each machine's clock or to tell each of
   something. An instance whose run has ended after the visit is ended and
   removed. How many were removed. */
static inline size_t sce_keyed_pool_each(sce_keyed_pool_t *pool, sce_keyed_pool_visit_fn visit, void *context) {
    size_t removed = 0u;
    for (size_t i = 0u; i < pool->limit; i++) {
        if (!pool->slots[i].live) {
            continue;
        }
        visit(pool->host, i, sce_keyed_pool_key_at_(pool, i), pool->slots[i].key_len, context);
        if (pool->ops->has_ended(pool->host, i)) {
            sce_keyed_pool_vacate_(pool, i);
            removed++;
        }
    }
    return removed;
}

/* End every live instance: the pool holds none after, and its run may be lent
   again. */
static inline void sce_keyed_pool_close(sce_keyed_pool_t *pool) {
    for (size_t i = 0u; i < pool->limit; i++) {
        if (pool->slots[i].live) {
            sce_keyed_pool_vacate_(pool, i);
        }
    }
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_KEYED_POOL_H */
