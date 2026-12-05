// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The order in which a table's slots were filled, oldest first, kept as an
// intrusive doubly linked list over the slot numbers (docs/adr/0154, item 7 of
// its amendment on acceptance): the C11 runtime's spelling of the Rust leaf
// crate's `sce_portable_bytes::InsertionOrder`. Each slot holds, in a link the
// table keeps beside it, the slot filled just before it and the one filled
// just after it, and the order holds the oldest (its head) and the newest (its
// tail). Filling a slot links it at the tail and emptying one unlinks it
// wherever it is, both in O(1), so a table that evicts its oldest entry evicts
// the head.
//
// No count or time stamp orders the slots, so nothing here can wrap: the order
// is the links themselves. A link holds a slot's number plus one and 0 names no
// slot, so an order and its links in zeroed storage are an empty order, as a
// table in zeroed storage is an empty table: a table in static storage is
// ready before its init runs. A table's slot numbers are below `UINT32_MAX`
// (the one generational index's rule, `sce/slot_index.h`), so a number plus
// one fits. A retired slot is never filled again, so it is never linked.

#ifndef SCE_INSERTION_ORDER_H
#define SCE_INSERTION_ORDER_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// What `sce_insertion_order_oldest` and `sce_insertion_order_newest` answer
// when no slot is linked: past every slot number a table holds.
#define SCE_INSERTION_ORDER_NONE UINT32_MAX

// A slot's place in the order: the slot filled just before it and the one
// filled just after it, each its number plus one, or 0 when there is none.
typedef struct {
    uint32_t prev;
    uint32_t next;
} sce_insertion_link_t;

// The ends of the order: the oldest linked slot and the newest, each its
// number plus one, or 0 when no slot is linked.
typedef struct {
    uint32_t head;
    uint32_t tail;
} sce_insertion_order_t;

// The order of a table none of whose `capacity` slots, whose links are
// `links`, is filled: what zeroed storage already holds.
static inline void sce_insertion_order_init(sce_insertion_order_t *order, sce_insertion_link_t *links,
                                            uint32_t capacity) {
    order->head = 0u;
    order->tail = 0u;
    for (uint32_t slot = 0u; slot < capacity; ++slot) {
        links[slot].prev = 0u;
        links[slot].next = 0u;
    }
}

// The slot a link names, or `SCE_INSERTION_ORDER_NONE` for 0.
static inline uint32_t sce_insertion_order_slot_(uint32_t link) {
    return link == 0u ? SCE_INSERTION_ORDER_NONE : link - 1u;
}

// The oldest linked slot, the one a table that evicts its oldest entry
// evicts, or `SCE_INSERTION_ORDER_NONE` when no slot is linked.
static inline uint32_t sce_insertion_order_oldest(const sce_insertion_order_t *order) {
    return sce_insertion_order_slot_(order->head);
}

// The newest linked slot, or `SCE_INSERTION_ORDER_NONE` when no slot is
// linked.
static inline uint32_t sce_insertion_order_newest(const sce_insertion_order_t *order) {
    return sce_insertion_order_slot_(order->tail);
}

// The slot filled just after the linked `slot`, or `SCE_INSERTION_ORDER_NONE`
// when `slot` is the newest: the step of a walk of the table, oldest first.
static inline uint32_t sce_insertion_order_after(const sce_insertion_link_t *links, uint32_t slot) {
    return sce_insertion_order_slot_(links[slot].next);
}

// Whether `slot` is linked: it holds an entry of the table.
static inline bool sce_insertion_order_is_linked(const sce_insertion_order_t *order, const sce_insertion_link_t *links,
                                                 uint32_t slot) {
    return links[slot].prev != 0u || order->head == slot + 1u;
}

// Link `slot`, which the table has just filled and which is not linked, as
// the newest.
static inline void sce_insertion_order_push_newest(sce_insertion_order_t *order, sce_insertion_link_t *links,
                                                   uint32_t slot) {
    const uint32_t newest = slot + 1u;
    links[slot].prev = order->tail;
    links[slot].next = 0u;
    if (order->tail == 0u) {
        order->head = newest;
    } else {
        links[order->tail - 1u].next = newest;
    }
    order->tail = newest;
}

// Unlink `slot`, which the table has just emptied and which is linked,
// wherever it is in the order; its neighbours become each other's.
static inline void sce_insertion_order_unlink(sce_insertion_order_t *order, sce_insertion_link_t *links,
                                              uint32_t slot) {
    const uint32_t before = links[slot].prev;
    const uint32_t after = links[slot].next;
    if (before == 0u) {
        order->head = after;
    } else {
        links[before - 1u].next = after;
    }
    if (after == 0u) {
        order->tail = before;
    } else {
        links[after - 1u].prev = before;
    }
    links[slot].prev = 0u;
    links[slot].next = 0u;
}

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_INSERTION_ORDER_H
