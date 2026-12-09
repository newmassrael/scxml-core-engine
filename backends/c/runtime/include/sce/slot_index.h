// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The one generational index of SCE (docs/adr/0154 D2 and docs/adr/0111 D4,
// both as amended 2026-12-05), the C11 runtime's spelling of the Rust leaf
// crate's `sce_portable_bytes::SlotIndex`: the name a slot crosses an interface
// by, whether the slot is an entry of a map whose host lends its slots
// (`sce/c/forge/map.h`) or a slot of a buffer pool over storage the caller holds
// (a generated `<pool>_over.h`). One type and one rule serve them all, so a
// host that keeps a table of its own beside any of them indexes it the same way
// and reads a stale name the same way.
//
// The rule (the slot-map pattern): each slot keeps a generation, how many times
// it was freed, and a name is the slot's number and the generation the slot had
// when the name was taken. A name whose generation is not the slot's names
// nothing. The generation is 64 bits, and a slot whose generation would reach
// `SCE_SLOT_GENERATION_RETIRED` is retired instead: it is never taken again,
// and counts as taken toward its table's limit, so no slot is ever named twice
// by one generation. A 32-bit generation would not do: one slot freed 10^4 times
// a second wraps 2^32 in about five days.
//
// The layout is the Rust type's on every target: the number at offset 0, four
// bytes that are always zero at offset 4, and the generation at offset 8, 16
// bytes in all. The reserved word places the generation where a `uint64_t`
// aligned to 8 bytes sits whatever the target aligns a `uint64_t` to; the
// assertions at the end of this header hold it.

#ifndef SCE_SLOT_INDEX_H
#define SCE_SLOT_INDEX_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/portability.h"

#ifdef __cplusplus
extern "C" {
#endif

// A slot's name across an interface: its number and the generation the slot
// had when the name was taken. `reserved` is always zero; build one with
// `sce_slot_index`.
typedef struct {
    uint32_t slot;
    uint32_t reserved;
    uint64_t generation;
} sce_slot_index_t;

// The generation of a retired slot, which no lending and no entry ever has: a
// slot freed at the generation before it is retired, never taken again.
#define SCE_SLOT_GENERATION_RETIRED UINT64_MAX

// The name of the slot numbered `slot` at the generation `generation`.
static inline sce_slot_index_t sce_slot_index(uint32_t slot, uint64_t generation) {
    sce_slot_index_t index;
    index.slot = slot;
    index.reserved = 0u;
    index.generation = generation;
    return index;
}

// The name no slot has: past every number a table holds, of the retired
// generation, which no slot that holds anything is of.
static inline sce_slot_index_t sce_slot_index_none(void) {
    return sce_slot_index(UINT32_MAX, SCE_SLOT_GENERATION_RETIRED);
}

// Whether two names are the same name.
static inline bool sce_slot_index_equal(sce_slot_index_t a, sce_slot_index_t b) {
    return a.slot == b.slot && a.generation == b.generation;
}

// The generation a slot of the generation `generation` has once it is freed:
// the next one, or `SCE_SLOT_GENERATION_RETIRED`, which it stays at once it is
// there.
static inline uint64_t sce_slot_generation_next(uint64_t generation) {
    return generation == SCE_SLOT_GENERATION_RETIRED ? SCE_SLOT_GENERATION_RETIRED : generation + 1u;
}

// Whether a slot of the generation `generation` is retired: it is never taken
// again, and counts as taken toward its table's limit.
static inline bool sce_slot_generation_retired(uint64_t generation) {
    return generation == SCE_SLOT_GENERATION_RETIRED;
}

SCE_STATIC_ASSERT(sizeof(sce_slot_index_t) == 16u, "a slot index is 16 bytes on every target");
SCE_STATIC_ASSERT(offsetof(sce_slot_index_t, slot) == 0u, "a slot index's number is at offset 0");
SCE_STATIC_ASSERT(offsetof(sce_slot_index_t, reserved) == 4u, "a slot index's reserved word is at offset 4");
SCE_STATIC_ASSERT(offsetof(sce_slot_index_t, generation) == 8u, "a slot index's generation is at offset 8");

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_SLOT_INDEX_H
