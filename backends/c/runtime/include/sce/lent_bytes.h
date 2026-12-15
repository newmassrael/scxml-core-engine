// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A byte string lent on (docs/adr/0111, D7): a view of bytes that lie in a slot
// a pool lent, which holds the slot by a hold of its own in the pool's book. The
// C11 runtime's spelling of the Rust runtime's `FrameBytes`
// (`sce_rust_runtime::portable::FrameBytes`).
//
// A machine is lent the slot of a frame its link received into a pool (D4): the
// event of the frame holds the slot, and the slot returns to the pool at the
// release that leaves no hold. A machine that hands such a byte string to its
// host by `<sce:arg lent="true">` hands it a view of this type, lent for the
// call; a host that keeps the slot past the call takes a hold of its own
// (`sce_lent_bytes_hold`) and ends it (`sce_lent_bytes_release`). The host may
// make the event of another machine of the view, whose schema says
// `sce:lent="true"` of the field that holds it: that machine takes a hold of
// its own where it queues the event and releases it where the event ends.
//
// The view is a few words whatever the field's bound: the pool's operations
// (`sce_slot_lender_t`), the pool, the slot's index and where the bytes lie in
// the slot's frame. The bytes are read through the pool by the index each time
// (`sce_lent_bytes_data`), so a view kept past every hold, whose slot was
// released and lent again at another generation, reads nothing, and the pool
// counts the read as an ownership violation, as it counts every index of
// another generation. A pool over storage its caller holds answers the
// operations (`<pool>_over_lender`, a generated `<pool>_over.h`).

#ifndef SCE_LENT_BYTES_H
#define SCE_LENT_BYTES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/slot_index.h"

#ifdef __cplusplus
extern "C" {
#endif

// The operations of a pool whose slots a byte string lent on holds, each of the
// pool `pool` points to:
// - `hold`: one more holder of the slot `index` names; false, and nothing held,
//   for an index that names no slot the pool holds lent at its generation;
// - `release`: one fewer holder of it, the last returning the slot to the pool;
//   false for such an index or a release past the holds;
// - `frame`: the frame of the slot, `*len` its bytes; NULL for such an index.
typedef struct {
    bool (*hold)(void *pool, sce_slot_index_t index);
    bool (*release)(void *pool, sce_slot_index_t index);
    const uint8_t *(*frame)(void *pool, sce_slot_index_t index, size_t *len);
} sce_slot_lender_t;

// A view of the `len` bytes `at` bytes into the frame of the slot `index` of the
// pool `pool`, whose operations are `lender`. A view of no slot has no lender.
typedef struct {
    const sce_slot_lender_t *lender;
    void *pool;
    sce_slot_index_t index;
    size_t at;
    size_t len;
} sce_lent_bytes_t;

// The view of no slot: it holds nothing and reads nothing.
static inline sce_lent_bytes_t sce_lent_bytes_none(void) {
    sce_lent_bytes_t none;
    none.lender = NULL;
    none.pool = NULL;
    none.index = sce_slot_index_none();
    none.at = 0u;
    none.len = 0u;
    return none;
}

// Make into `*out` the view of the `len` bytes at `data`, which lie in the frame
// of the slot `index` of `pool`, whose operations are `lender`. No hold is taken:
// the view is lent for as long as its maker holds the slot. False, and `*out`
// left as it was, for an index that names no slot the pool holds lent, and for
// bytes that do not lie in its frame; a view of no byte lies anywhere.
static inline bool sce_lent_bytes_view(const sce_slot_lender_t *lender, void *pool, sce_slot_index_t index,
                                       const uint8_t *data, size_t len, sce_lent_bytes_t *out) {
    size_t room = 0u;
    const uint8_t *start;
    uintptr_t first;
    uintptr_t where;
    if (lender == NULL || out == NULL) {
        return false;
    }
    start = lender->frame(pool, index, &room);
    if (start == NULL) {
        return false;
    }
    first = (uintptr_t)(const void *)start;
    where = (uintptr_t)(const void *)data;
    if (len != 0u &&
        (data == NULL || where < first || (size_t)(where - first) > room || len > room - (size_t)(where - first))) {
        return false;
    }
    out->lender = lender;
    out->pool = pool;
    out->index = index;
    out->at = len != 0u ? (size_t)(where - first) : 0u;
    out->len = len;
    return true;
}

// The bytes the view holds.
static inline size_t sce_lent_bytes_len(const sce_lent_bytes_t *bytes) {
    return bytes != NULL ? bytes->len : 0u;
}

// One more holder of the slot the view lies in: the hold of a host that keeps
// the view past the call it was lent for, or of an event made of it. False, and
// nothing held, for a view of no slot and for one whose slot the pool no longer
// holds lent at its generation.
static inline bool sce_lent_bytes_hold(const sce_lent_bytes_t *bytes) {
    if (bytes == NULL || bytes->lender == NULL) {
        return false;
    }
    return bytes->lender->hold(bytes->pool, bytes->index);
}

// One fewer holder of the slot the view lies in: the end of a hold
// `sce_lent_bytes_hold` took. The slot returns to the pool at the release that
// leaves no hold. False for a view of no slot and for a release the pool
// refused, which it counts as an ownership violation.
static inline bool sce_lent_bytes_release(const sce_lent_bytes_t *bytes) {
    if (bytes == NULL || bytes->lender == NULL) {
        return false;
    }
    return bytes->lender->release(bytes->pool, bytes->index);
}

// The bytes the view names, read through the pool by the slot's index, valid
// while a hold of the slot lasts. NULL for a view of no slot, for one whose slot
// the pool no longer holds lent at its generation, which the pool counts as an
// ownership violation, and for bytes past the slot's frame.
static inline const uint8_t *sce_lent_bytes_data(const sce_lent_bytes_t *bytes) {
    size_t room = 0u;
    const uint8_t *start;
    if (bytes == NULL || bytes->lender == NULL) {
        return NULL;
    }
    start = bytes->lender->frame(bytes->pool, bytes->index, &room);
    if (start == NULL || bytes->at > room || bytes->len > room - bytes->at) {
        return NULL;
    }
    return start + bytes->at;
}

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_LENT_BYTES_H
