/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge -- the table of a bounded queue that drops, evicts or closes (ADR
 * 0157, D1), for C11: the sequential specification every ring of ADR 0157 D3 runs,
 * written once.
 *
 * A ring is a start index, a length, the count of lost elements and the close
 * flag, over `slot_count` slots of `element_size` bytes that its caller holds. Its
 * capacity is at most the slot count; the state keeps the slots it withholds
 * (`slot_count - capacity`) rather than the capacity, so a ring that is all zero
 * bytes is an empty, open queue over every slot it is given, and a `static` one
 * lies in `.bss` (ADR 0157 D3, "Storage the caller lends").
 *
 * Nothing here excludes anything. The rows add what keeps two contexts from
 * running a step at once:
 *
 *   - the sequential ring (`<sce:sharing>owner</sce:sharing>`) calls these
 *     functions as they are: one context runs every operation;
 *   - the locked ring calls them inside its lock: the deployment's critical
 *     section (sce/c/forge/queue_locked.h), or the interrupt-masked section of a
 *     target with no read-modify-write atomic (sce/c/forge/queue_irq.h).
 *
 * Every outcome hands its value back (D1, "Hand-back, never disposal"): a push
 * that does not take its element leaves it with the caller, and an eviction copies
 * the oldest element into the caller's `evicted`. No caller code runs inside a
 * step, so a lock around one holds it for a copy and a few words.
 *
 * The drain (`sce_queue_ring_drain`) is the teardown: the last operation on the
 * object, under no lock, which hands every element still held to its caller,
 * oldest first. C has no destructor to run, so an element left in the queue at the
 * end goes to the drain's caller, which releases it.
 */

#ifndef SCE_C_FORGE_QUEUE_RING_H
#define SCE_C_FORGE_QUEUE_RING_H

#include <stddef.h>
#include <stdint.h>

#include <sce/c/forge/queue.h>
#include <sce/text.h>

#ifdef __cplusplus
extern "C" {
#endif

/* What a push that meets the queue full does (`<sce:on-full>`). */
typedef enum sce_queue_on_full {
    SCE_QUEUE_ON_FULL_REFUSE = 0,
    SCE_QUEUE_ON_FULL_DROP_NEWEST = 1,
    SCE_QUEUE_ON_FULL_EVICT_OLDEST = 2
} sce_queue_on_full_t;

/* What a push answers. The first two are the bounded queue's own answers
 * (`sce_queue_push_status_t`), so a queue that refuses and does not close answers
 * exactly what every other bounded queue answers. A queue's policy and close
 * decide which of the others it can give. */
typedef enum sce_queue_ring_push {
    SCE_QUEUE_RING_PUSH_PUSHED = SCE_QUEUE_PUSH_OK,
    SCE_QUEUE_RING_PUSH_FULL = SCE_QUEUE_PUSH_FULL,
    SCE_QUEUE_RING_PUSH_DROPPED = 3,
    SCE_QUEUE_RING_PUSH_EVICTED = 4,
    SCE_QUEUE_RING_PUSH_CLOSED = 5
} sce_queue_ring_push_t;

/* What a pop answers. CLOSED comes only once the queue is closed and holds
 * nothing, and from then on it is the only answer. */
typedef enum sce_queue_ring_pop {
    SCE_QUEUE_RING_POP_POPPED = 0,
    SCE_QUEUE_RING_POP_EMPTY = 1,
    SCE_QUEUE_RING_POP_CLOSED = 2
} sce_queue_ring_pop_t;

/* The state of a ring. All zero bytes is an empty, open queue over every slot. */
typedef struct sce_queue_ring {
    uint32_t start;
    uint32_t len;
    uint32_t withheld;
    uint32_t closed;
    uint64_t lost;
} sce_queue_ring_t;

/* Builds an empty queue over `slot_count` slots that holds at most `capacity`
 * elements. Returns zero, and builds nothing, for a capacity below one or above
 * the slot count. Not safe against a concurrent user. */
static inline int sce_queue_ring_init(sce_queue_ring_t *q, uint32_t slot_count, uint32_t capacity) {
    if (capacity < 1u || capacity > slot_count) {
        return 0;
    }
    q->start = 0u;
    q->len = 0u;
    q->withheld = slot_count - capacity;
    q->closed = 0u;
    q->lost = 0u;
    return 1;
}

/* The most elements the queue holds. */
static inline uint32_t sce_queue_ring_capacity(const sce_queue_ring_t *q, uint32_t slot_count) {
    return slot_count - q->withheld;
}

/* The slot after `slot`, wrapping at the end of the run. */
static inline uint32_t sce_queue_ring_after(uint32_t slot, uint32_t slot_count) {
    return slot + 1u == slot_count ? 0u : slot + 1u;
}

/* The slot `offset` places after the oldest element's. `start` and `offset` are
 * each at most the slot count, so the sum is taken without overflowing. */
static inline uint32_t sce_queue_ring_at(const sce_queue_ring_t *q, uint32_t slot_count, uint32_t offset) {
    const uint32_t before_end = slot_count - q->start;
    return offset >= before_end ? offset - before_end : q->start + offset;
}

/* Counts one element lost, saturating at the largest count. */
static inline void sce_queue_ring_count_loss(sce_queue_ring_t *q) {
    if (q->lost != UINT64_MAX) {
        q->lost++;
    }
}

/* Moves the oldest element into `*out`, or returns zero when the queue holds
 * none. */
static inline int sce_queue_ring_take(sce_queue_ring_t *q, unsigned char *slots, uint32_t slot_count,
                                      size_t element_size, void *out) {
    if (q->len == 0u) {
        return 0;
    }
    memcpy(out, slots + (size_t)q->start * element_size, element_size);
    q->start = sce_queue_ring_after(q->start, slot_count);
    q->len--;
    return 1;
}

/* D1's `push(v)`. `*value` is the element; `evicted` receives the oldest element
 * when an evicting queue is full, and is not written otherwise (it may be NULL
 * under any other policy). An answer other than PUSHED and EVICTED leaves the
 * element with the caller. */
static inline sce_queue_ring_push_t sce_queue_ring_push(sce_queue_ring_t *q, unsigned char *slots, uint32_t slot_count,
                                                        size_t element_size, sce_queue_on_full_t on_full,
                                                        const void *value, void *evicted) {
    uint32_t oldest;
    if (q->closed != 0u) {
        return SCE_QUEUE_RING_PUSH_CLOSED;
    }
    if (q->len < sce_queue_ring_capacity(q, slot_count)) {
        memcpy(slots + (size_t)sce_queue_ring_at(q, slot_count, q->len) * element_size, value, element_size);
        q->len++;
        return SCE_QUEUE_RING_PUSH_PUSHED;
    }
    switch (on_full) {
    case SCE_QUEUE_ON_FULL_DROP_NEWEST:
        sce_queue_ring_count_loss(q);
        return SCE_QUEUE_RING_PUSH_DROPPED;
    case SCE_QUEUE_ON_FULL_EVICT_OLDEST:
        /* The oldest element leaves, the new one takes the slot after the newest,
         * and the start moves on by one, so no other element is moved. At a
         * capacity of every slot that slot is the oldest one's own, read first. */
        oldest = q->start;
        memcpy(evicted, slots + (size_t)oldest * element_size, element_size);
        memcpy(slots + (size_t)sce_queue_ring_at(q, slot_count, q->len) * element_size, value, element_size);
        q->start = sce_queue_ring_after(oldest, slot_count);
        sce_queue_ring_count_loss(q);
        return SCE_QUEUE_RING_PUSH_EVICTED;
    case SCE_QUEUE_ON_FULL_REFUSE:
    default:
        return SCE_QUEUE_RING_PUSH_FULL;
    }
}

/* D1's `pop()`: the oldest element into `*out`, or EMPTY, or CLOSED once the
 * queue is closed and holds nothing. */
static inline sce_queue_ring_pop_t sce_queue_ring_pop(sce_queue_ring_t *q, unsigned char *slots, uint32_t slot_count,
                                                      size_t element_size, void *out) {
    if (sce_queue_ring_take(q, slots, slot_count, element_size, out)) {
        return SCE_QUEUE_RING_POP_POPPED;
    }
    return q->closed != 0u ? SCE_QUEUE_RING_POP_CLOSED : SCE_QUEUE_RING_POP_EMPTY;
}

/* D1's `close()`. A second close changes nothing. */
static inline void sce_queue_ring_close(sce_queue_ring_t *q) {
    q->closed = 1u;
}

/* D1's `lost()`: how many elements the queue has dropped or evicted. */
static inline uint64_t sce_queue_ring_lost(const sce_queue_ring_t *q) {
    return q->lost;
}

/* D1's `drain()`, one element a call: the oldest element still held into
 * `*out`, or zero once there is none. The teardown, under no lock: no other
 * participant may reach the queue once the first call is made. */
static inline int sce_queue_ring_drain(sce_queue_ring_t *q, unsigned char *slots, uint32_t slot_count,
                                       size_t element_size, void *out) {
    return sce_queue_ring_take(q, slots, slot_count, element_size, out);
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_QUEUE_RING_H */
