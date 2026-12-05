// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The order a table walks its filled slots in, kept as an intrusive doubly
// linked list over the slot numbers (docs/adr/0154, item 7 of its amendment on
// acceptance): the C11 runtime's spelling of the Rust leaf crate's
// `sce_portable_bytes::SlotOrder`. Each slot holds, in a link the table keeps
// beside it, the slot just before it and the one just after it, and the order
// holds its first slot (its head) and its last (its tail). Emptying a slot
// unlinks it wherever it is, in O(1).
//
// A table orders its slots one of two ways, both kept here. In the order its
// entries were inserted in, a filled slot is linked at the tail in O(1), so the
// head is the oldest entry, the one a table that evicts its oldest entry
// evicts. In the ascending order of a key, a filled slot is linked after the
// last slot whose key is not above its own, found by a search back from the
// tail (`sce_slot_order_insert_ordered`): O(n) in the slots linked, which a
// bounded table's capacity bounds, and O(1) for keys inserted in ascending
// order; equal keys stay in the order they were inserted in.
//
// No count or time stamp orders the slots, so nothing here can wrap: the order
// is the links themselves. A link holds a slot's number plus one and 0 names no
// slot, so an order and its links in zeroed storage are an empty order, as a
// table in zeroed storage is an empty table: a table in static storage is
// ready before its init runs. A table's slot numbers are below `UINT32_MAX`
// (the one generational index's rule, `sce/slot_index.h`), so a number plus
// one fits. A retired slot is never filled again, so it is never linked.

#ifndef SCE_SLOT_ORDER_H
#define SCE_SLOT_ORDER_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// What `sce_slot_order_first`, `_last`, `_after` and `_before` answer when
// they name no slot: past every slot number a table holds.
#define SCE_SLOT_ORDER_NONE UINT32_MAX

// A slot's place in the order: the slot just before it and the one just after
// it, each its number plus one, or 0 when there is none.
typedef struct {
    uint32_t prev;
    uint32_t next;
} sce_slot_order_link_t;

// The ends of the order: the first linked slot and the last, each its number
// plus one, or 0 when no slot is linked.
typedef struct {
    uint32_t head;
    uint32_t tail;
} sce_slot_order_t;

// Whether the linked slot `other` of `table` goes before the slot `slot` the
// table is linking: for a table ordered by a key, whether the key of `other`
// is not above the key of `slot`.
typedef bool (*sce_slot_order_stays_before_fn)(const void *table, uint32_t other, uint32_t slot);

// The order of a table none of whose `capacity` slots, whose links are
// `links`, is filled: what zeroed storage already holds.
static inline void sce_slot_order_init(sce_slot_order_t *order, sce_slot_order_link_t *links, uint32_t capacity) {
    order->head = 0u;
    order->tail = 0u;
    for (uint32_t slot = 0u; slot < capacity; ++slot) {
        links[slot].prev = 0u;
        links[slot].next = 0u;
    }
}

// The slot a link names, or `SCE_SLOT_ORDER_NONE` for 0.
static inline uint32_t sce_slot_order_slot_(uint32_t link) {
    return link == 0u ? SCE_SLOT_ORDER_NONE : link - 1u;
}

// The first linked slot, or `SCE_SLOT_ORDER_NONE` when no slot is linked: in
// the order of insertion the oldest, the one a table that evicts its oldest
// entry evicts.
static inline uint32_t sce_slot_order_first(const sce_slot_order_t *order) {
    return sce_slot_order_slot_(order->head);
}

// The last linked slot, or `SCE_SLOT_ORDER_NONE` when no slot is linked.
static inline uint32_t sce_slot_order_last(const sce_slot_order_t *order) {
    return sce_slot_order_slot_(order->tail);
}

// The slot just after the linked `slot`, or `SCE_SLOT_ORDER_NONE` when `slot`
// is the last: the step of a walk of the table.
static inline uint32_t sce_slot_order_after(const sce_slot_order_link_t *links, uint32_t slot) {
    return sce_slot_order_slot_(links[slot].next);
}

// The slot just before the linked `slot`, or `SCE_SLOT_ORDER_NONE` when `slot`
// is the first.
static inline uint32_t sce_slot_order_before(const sce_slot_order_link_t *links, uint32_t slot) {
    return sce_slot_order_slot_(links[slot].prev);
}

// Whether `slot` is linked: it holds an entry of the table.
static inline bool sce_slot_order_is_linked(const sce_slot_order_t *order, const sce_slot_order_link_t *links,
                                            uint32_t slot) {
    return links[slot].prev != 0u || order->head == slot + 1u;
}

// Link `slot`, which the table has just filled and which is not linked, just
// after the linked slot `after`, or first when `after` is
// `SCE_SLOT_ORDER_NONE`.
static inline void sce_slot_order_link_after(sce_slot_order_t *order, sce_slot_order_link_t *links, uint32_t slot,
                                             uint32_t after) {
    const uint32_t link = slot + 1u;
    uint32_t next;
    if (after == SCE_SLOT_ORDER_NONE) {
        next = order->head;
        order->head = link;
        links[slot].prev = 0u;
    } else {
        next = links[after].next;
        links[after].next = link;
        links[slot].prev = after + 1u;
    }
    links[slot].next = next;
    if (next == 0u) {
        order->tail = link;
    } else {
        links[next - 1u].prev = link;
    }
}

// Link `slot`, which the table has just filled and which is not linked, as
// the last: the order of insertion.
static inline void sce_slot_order_push_last(sce_slot_order_t *order, sce_slot_order_link_t *links, uint32_t slot) {
    sce_slot_order_link_after(order, links, slot, sce_slot_order_last(order));
}

// Link `slot`, which the table has just filled and which is not linked, just
// after the last linked slot that `stays_before` holds goes before it,
// searching back from the last, or first when it holds that of none. A table
// ordered by a key asks whether a slot's key is not above the key of `slot`,
// so the walk is in ascending order of the key and an entry of a key already
// held comes after the entries of that key inserted before it. O(n) in the
// slots linked, and O(1) when keys come in ascending order.
static inline void sce_slot_order_insert_ordered(sce_slot_order_t *order, sce_slot_order_link_t *links, uint32_t slot,
                                                 sce_slot_order_stays_before_fn stays_before, const void *table) {
    uint32_t after = sce_slot_order_last(order);
    while (after != SCE_SLOT_ORDER_NONE && !stays_before(table, after, slot)) {
        after = sce_slot_order_before(links, after);
    }
    sce_slot_order_link_after(order, links, slot, after);
}

// Unlink `slot`, which the table has just emptied and which is linked,
// wherever it is in the order; its neighbours become each other's.
static inline void sce_slot_order_unlink(sce_slot_order_t *order, sce_slot_order_link_t *links, uint32_t slot) {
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

#endif  // SCE_SLOT_ORDER_H
