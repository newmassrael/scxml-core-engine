// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The door's table of the handles a host holds of what a machine keeps for it
// (docs/adr/0111, D3, "What the host holds, it ends by saying so", as amended
// 2026-12-05), the C11 runtime's spelling of sce-rust-runtime's `host_handle`
// module: the behaviour docs/formal/HostHandle.tla states.
//
// A document names each kind of handle (`<sce:host-handle kind="session"
// capacity="4" released="session.released"/>`), and the door keeps a table of
// `capacity` entries per kind, each named by SCE's one generational index,
// `sce_slot_index_t` (sce/slot_index.h). The host takes an entry before it
// tells the machine of the object (`sce_host_handle_take`, or
// `sce_host_handle_take_in` for a kind taken in a handle of its scope's kind),
// passes the entry's index in the event that declares the object, and ends it
// by saying so: `sce_host_handle_release`, which posts the kind's `released`,
// and, for a kind that names `delivery-ended`, `sce_host_handle_end_delivery`,
// which posts that. Each is posted at most once; its data is the record
// sce:std/host/handle_end.scxml (`sce_host_handle_end_t`). The machine ends a
// handle from its side by `<sce:handle-end>` (`sce_host_handle_machine_end`),
// after which the host's release answers `SCE_HOST_HANDLE_ENDED` and posts
// nothing. An entry is free again, its generation advanced, only when both
// holders have let it go.
//
// - A scope ends at once: ending a handle ends every handle taken in it, at
//   every depth, in the same step, told by the scope's own `released`, whose
//   `scoped` counts them.
// - An end is never lost: one the inbox refuses is held in its entry and posted
//   by `sce_host_handle_flush` before any later end of the entry.
// - No run starts after the delivery ended: `sce_host_handle_start_run` checks
//   and latches in one compare-and-swap of the entry's word, and an end sets
//   its bit in that word. An output it refuses is reported through the seam of
//   sce/contract.h as `handle/after-delivery-end`.
//
// C11 has no destructor, so its ends are the explicit calls alone: an index
// the host holds is ended by its release, and the host passes only the index of
// a handle it holds.
//
// The entry is one atomic word, laid out as the `SCE_HOST_HANDLE_WORD_*` macros
// say, beside the entry's generation and the slot of the handle it was taken
// in. The generation changes only while the word gives the entry to the party
// that let it go (closing), and is read only by a holder, so it is a plain
// `uint64_t` and the table needs atomics of 32 bits alone (sce/forge/atomics.h,
// which the platform supplies). An entry ended with its scope is told apart by
// the scope's slot: a scope's slot is taken again only after every handle
// taken in it ended, so no live handle names a slot whose scope is not the one
// it was taken in. An empty entry is all zero
// (`SCE_HOST_HANDLE_ENTRY_EMPTY`), so a table over a `static` span lies in
// `.bss`. The span is the caller's (the Lent contract, docs/adr/0146), its
// length checked once at `sce_host_handle_table_init`.

#ifndef SCE_HOST_HANDLE_H
#define SCE_HOST_HANDLE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/forge/atomics.h>

#include "sce/contract.h"
#include "sce/portability.h"
#include "sce/slot_index.h"

#ifdef __cplusplus
extern "C" {
#endif

// The layout of an entry's word, value for value with the Rust module's `word`.
// The host's value: none, live, or ended (it still holds it, but its end came
// another way, and it answers ended).
#define SCE_HOST_HANDLE_WORD_HOST 0x3u
#define SCE_HOST_HANDLE_WORD_HOST_NONE 0u
#define SCE_HOST_HANDLE_WORD_HOST_LIVE 1u
#define SCE_HOST_HANDLE_WORD_HOST_ENDED 2u
// The machine holds the entry.
#define SCE_HOST_HANDLE_WORD_MACHINE (1u << 2)
// The delivery has ended: no run starts.
#define SCE_HOST_HANDLE_WORD_DELIVERY_ENDED (1u << 3)
// The kind's delivery-ended was made for the entry, posted or held.
#define SCE_HOST_HANDLE_WORD_TOLD_DELIVERY_ENDED (1u << 4)
// The ends the entry holds while the inbox has no room, and their marks of a
// value dropped without its end (never set by the C11 runtime, which has no
// drop; kept so the word is the Rust runtime's).
#define SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED (1u << 5)
#define SCE_HOST_HANDLE_WORD_HELD_RELEASED (1u << 6)
#define SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED_DROPPED (1u << 7)
#define SCE_HOST_HANDLE_WORD_HELD_RELEASED_DROPPED (1u << 8)
// The entry ended with its scope; the machine lets go of it when it takes the
// scope's released.
#define SCE_HOST_HANDLE_WORD_WITH_SCOPE (1u << 9)
// The phase: settled (free when the word is zero), reserved and taking (a take
// in a scope in progress), refused (its scope ended meanwhile), closing (the
// generation advancing), retired (never taken again, docs/adr/0154, D2).
#define SCE_HOST_HANDLE_WORD_PHASE (0x7u << 10)
#define SCE_HOST_HANDLE_WORD_SETTLED 0u
#define SCE_HOST_HANDLE_WORD_RESERVED (1u << 10)
#define SCE_HOST_HANDLE_WORD_TAKING (2u << 10)
#define SCE_HOST_HANDLE_WORD_REFUSED (3u << 10)
#define SCE_HOST_HANDLE_WORD_CLOSING (4u << 10)
#define SCE_HOST_HANDLE_WORD_RETIRED (5u << 10)
// The count of runs of an output in progress, in the high half.
#define SCE_HOST_HANDLE_WORD_RUN (1u << 16)
#define SCE_HOST_HANDLE_WORD_RUNS (0xFFFFu << 16)

#define SCE_HOST_HANDLE_WORD_HELD_ (SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED | SCE_HOST_HANDLE_WORD_HELD_RELEASED)
#define SCE_HOST_HANDLE_WORD_HELD_HOW_                                                                                 \
    (SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED_DROPPED | SCE_HOST_HANDLE_WORD_HELD_RELEASED_DROPPED)

// One entry of a table. `reserved` is always zero.
typedef struct {
    uint32_t word;
    uint32_t scope_slot;
    uint32_t held_scoped;
    uint32_t reserved;
    uint64_t generation;
} sce_host_handle_entry_t;

// An empty entry, all zero, which a span is filled with.
#define SCE_HOST_HANDLE_ENTRY_EMPTY {0u, 0u, 0u, 0u, 0u}

SCE_STATIC_ASSERT(sizeof(sce_host_handle_entry_t) == 24u, "a host handle entry is 24 bytes on every target");

// How a handle ended: sce:std/host/handle_end_how.scxml, value for value.
typedef enum { SCE_HOST_HANDLE_EXPLICIT = 0, SCE_HOST_HANDLE_DROPPED = 1 } sce_host_handle_how_t;

// Which of a kind's ends an end is.
typedef enum { SCE_HOST_HANDLE_DELIVERY_ENDED = 0, SCE_HOST_HANDLE_RELEASED = 1 } sce_host_handle_event_t;

// An end as the machine is told of it: which of its kind's ends, and the record
// sce:std/host/handle_end.scxml its event carries (`handle`, `how`, and
// `scoped`, how many handles ended with it at every depth of its scopes).
typedef struct {
    sce_host_handle_event_t event;
    sce_slot_index_t handle;
    sce_host_handle_how_t how;
    uint32_t scoped;
} sce_host_handle_end_t;

// Where a table posts its ends: the machine's inbox, each end as its kind's
// event. True when the inbox took it; false when it had no room, and the table
// holds the end.
typedef bool (*sce_host_handle_post_fn)(void *context, const sce_host_handle_end_t *end);

// What a document declares of a kind that the table acts on.
typedef struct {
    bool delivery_ended;  // the kind names delivery-ended
    bool scoped;          // the kind names a scope: its handles are taken in one
} sce_host_handle_shape_t;

typedef struct sce_host_handle_table sce_host_handle_table_t;

// The door's table of one kind, over entries its caller lends.
struct sce_host_handle_table {
    sce_host_handle_entry_t *entries;
    uint32_t count;
    sce_host_handle_shape_t shape;
    sce_host_handle_post_fn post;
    void *context;
    // The kinds whose handles are taken in handles of this one.
    sce_host_handle_table_t *const *scoped_kinds;
    size_t scoped_kind_count;
};

// What a take did.
typedef enum {
    SCE_HOST_HANDLE_TAKEN = 0,
    SCE_HOST_HANDLE_FULL = 1,         // every entry is held, closing or retired
    SCE_HOST_HANDLE_SCOPE_ENDED = 2,  // the scope named has ended, or is ending
    SCE_HOST_HANDLE_SCOPED = 3,       // the kind has a scope: take it in one
    SCE_HOST_HANDLE_NOT_SCOPED = 4    // the kind has no scope
} sce_host_handle_take_t;

// What an end the host made did.
typedef enum {
    SCE_HOST_HANDLE_POSTED = 0,  // its events were posted
    SCE_HOST_HANDLE_HELD = 1,    // the inbox had no room: the entry holds them
    SCE_HOST_HANDLE_UNTOLD = 2,  // made, but the machine no longer holds the handle
    SCE_HOST_HANDLE_ENDED = 3    // the end had come already: nothing was posted
} sce_host_handle_answer_t;

// What a start of a run did.
typedef enum {
    SCE_HOST_HANDLE_RUN_STARTED = 0,
    SCE_HOST_HANDLE_RUN_DELIVERY_ENDED = 1,  // reported as handle/after-delivery-end
    SCE_HOST_HANDLE_RUN_BUSY = 2             // the count of runs is at its most
} sce_host_handle_run_t;

static inline uint32_t sce_host_handle_host_(uint32_t word) {
    return word & SCE_HOST_HANDLE_WORD_HOST;
}

static inline uint32_t sce_host_handle_phase_(uint32_t word) {
    return word & SCE_HOST_HANDLE_WORD_PHASE;
}

static inline uint32_t sce_host_handle_with_host_(uint32_t word, uint32_t value) {
    return (word & `SCE_HOST_HANDLE_WORD_HOST) | value;
}

// The host value of a live entry after an end that came another way.
static inline uint32_t sce_host_handle_host_ended_(uint32_t word) {
    return sce_host_handle_host_(word) == SCE_HOST_HANDLE_WORD_HOST_LIVE
               ? sce_host_handle_with_host_(word, SCE_HOST_HANDLE_WORD_HOST_ENDED)
               : word;
}

// `word`, or the closing word when it is the word of a settled entry both
// holders let go of, with no end held and no run in progress.
static inline uint32_t sce_host_handle_closed_if_let_go_(uint32_t word) {
    if (sce_host_handle_phase_(word) == SCE_HOST_HANDLE_WORD_SETTLED &&
        sce_host_handle_host_(word) == SCE_HOST_HANDLE_WORD_HOST_NONE &&
        (word & (SCE_HOST_HANDLE_WORD_MACHINE | SCE_HOST_HANDLE_WORD_HELD_ | SCE_HOST_HANDLE_WORD_RUNS)) == 0u) {
        return SCE_HOST_HANDLE_WORD_CLOSING;
    }
    return word;
}

static inline uint32_t sce_host_handle_add_(uint32_t a, uint32_t b) {
    return UINT32_MAX - a < b ? UINT32_MAX : a + b;
}

// Make a table of `count` entries over the first `count` of `entries`, which
// holds `len`, for a kind of `shape`, posting its ends through `post` with
// `context`; `scoped_kinds` are the `scoped_kind_count` kinds taken in handles
// of this one. False when the count is zero or longer than the span.
static inline bool sce_host_handle_table_init(sce_host_handle_table_t *table, sce_host_handle_entry_t *entries,
                                              size_t len, size_t count, sce_host_handle_shape_t shape,
                                              sce_host_handle_post_fn post, void *context,
                                              sce_host_handle_table_t *const *scoped_kinds, size_t scoped_kind_count) {
    if (count == 0u || count > len || count > (size_t)UINT32_MAX) {
        return false;
    }
    table->entries = entries;
    table->count = (uint32_t)count;
    table->shape = shape;
    table->post = post;
    table->context = context;
    table->scoped_kinds = scoped_kinds;
    table->scoped_kind_count = scoped_kind_count;
    return true;
}

// The entry at `slot` is free again when the step that moved its word moved it
// to `next` and that is closing: its generation advances, and an entry whose
// generation reaches the retired one is never taken again.
static inline void sce_host_handle_settle_(sce_host_handle_table_t *table, uint32_t slot, uint32_t next) {
    if (next != SCE_HOST_HANDLE_WORD_CLOSING) {
        return;
    }
    sce_host_handle_entry_t *entry = &table->entries[slot];
    uint64_t generation = sce_slot_generation_next(entry->generation);
    entry->generation = generation;
    sce_atomic_store_seq_cst_u32(&entry->word,
                                 sce_slot_generation_retired(generation) ? SCE_HOST_HANDLE_WORD_RETIRED : 0u);
}

// The entry `handle` names when the machine holds it at the handle's
// generation, or NULL. While the machine holds an entry only the machine can let
// it go, so the generation read here stays the entry's.
static inline sce_host_handle_entry_t *sce_host_handle_machine_holds_(const sce_host_handle_table_t *table,
                                                                      sce_slot_index_t handle) {
    if (handle.slot >= table->count) {
        return NULL;
    }
    sce_host_handle_entry_t *entry = &table->entries[handle.slot];
    uint32_t word = sce_atomic_load_seq_cst_u32(&entry->word);
    if (sce_host_handle_phase_(word) != SCE_HOST_HANDLE_WORD_SETTLED || (word & SCE_HOST_HANDLE_WORD_MACHINE) == 0u ||
        entry->generation != handle.generation) {
        return NULL;
    }
    return entry;
}

// Whether the machine holds `handle`: the machine's check of a handle its
// datamodel names.
static inline bool sce_host_handle_holds(const sce_host_handle_table_t *table, sce_slot_index_t handle) {
    return sce_host_handle_machine_holds_(table, handle) != NULL;
}

// The entry of a handle the host holds, or NULL for an index that names none.
static inline sce_host_handle_entry_t *sce_host_handle_host_holds_(const sce_host_handle_table_t *table,
                                                                   sce_slot_index_t handle) {
    if (handle.slot >= table->count) {
        return NULL;
    }
    sce_host_handle_entry_t *entry = &table->entries[handle.slot];
    uint32_t word = sce_atomic_load_seq_cst_u32(&entry->word);
    if (sce_host_handle_phase_(word) != SCE_HOST_HANDLE_WORD_SETTLED ||
        sce_host_handle_host_(word) == SCE_HOST_HANDLE_WORD_HOST_NONE || entry->generation != handle.generation) {
        return NULL;
    }
    return entry;
}

// Whether `scope` admits a handle taken in it: its host value is live and the
// machine holds it.
static inline bool sce_host_handle_admits_(const sce_host_handle_table_t *table, sce_slot_index_t scope) {
    if (scope.slot >= table->count) {
        return false;
    }
    const sce_host_handle_entry_t *entry = &table->entries[scope.slot];
    uint32_t word = sce_atomic_load_seq_cst_u32(&entry->word);
    return sce_host_handle_phase_(word) == SCE_HOST_HANDLE_WORD_SETTLED &&
           sce_host_handle_host_(word) == SCE_HOST_HANDLE_WORD_HOST_LIVE &&
           (word & SCE_HOST_HANDLE_WORD_MACHINE) != 0u && entry->generation == scope.generation;
}

// Take a free entry for a handle of a kind with no scope, before the machine is
// told of its object; its index into `*handle`.
static inline sce_host_handle_take_t sce_host_handle_take(sce_host_handle_table_t *table, sce_slot_index_t *handle) {
    if (table->shape.scoped) {
        return SCE_HOST_HANDLE_SCOPED;
    }
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        if (sce_atomic_cas_strong_acq_rel_u32(&entry->word, 0u,
                                              SCE_HOST_HANDLE_WORD_HOST_LIVE | SCE_HOST_HANDLE_WORD_MACHINE) == 0u) {
            *handle = sce_slot_index(slot, entry->generation);
            return SCE_HOST_HANDLE_TAKEN;
        }
    }
    return SCE_HOST_HANDLE_FULL;
}

// Take a free entry for a handle taken in `scope`, a live handle of
// `scope_table`, the kind this one names as its scope. The entry is reserved,
// its scope written, and the scope then asked whether it admits it; an end of
// the scope that runs meanwhile refuses the take it finds.
static inline sce_host_handle_take_t sce_host_handle_take_in(sce_host_handle_table_t *table,
                                                             const sce_host_handle_table_t *scope_table,
                                                             sce_slot_index_t scope, sce_slot_index_t *handle) {
    if (!table->shape.scoped) {
        return SCE_HOST_HANDLE_NOT_SCOPED;
    }
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        if (sce_atomic_cas_strong_acq_rel_u32(&entry->word, 0u, SCE_HOST_HANDLE_WORD_RESERVED) != 0u) {
            continue;
        }
        sce_atomic_store_relaxed_u32(&entry->scope_slot, scope.slot);
        sce_atomic_store_seq_cst_u32(&entry->word, SCE_HOST_HANDLE_WORD_TAKING);
        sce_atomic_fence_seq_cst();
        if (sce_host_handle_admits_(scope_table, scope) &&
            sce_atomic_cas_strong_acq_rel_u32(&entry->word, SCE_HOST_HANDLE_WORD_TAKING,
                                              SCE_HOST_HANDLE_WORD_HOST_LIVE | SCE_HOST_HANDLE_WORD_MACHINE) ==
                SCE_HOST_HANDLE_WORD_TAKING) {
            *handle = sce_slot_index(slot, entry->generation);
            return SCE_HOST_HANDLE_TAKEN;
        }
        // Never named, so its generation stays.
        sce_atomic_store_seq_cst_u32(&entry->word, 0u);
        return SCE_HOST_HANDLE_SCOPE_ENDED;
    }
    return SCE_HOST_HANDLE_FULL;
}

// Tell the machine the `count` `ends` of the entry at `slot`, in order: each is
// posted while the entry holds none and the inbox takes it, and held from the
// first the inbox refuses.
static inline sce_host_handle_answer_t sce_host_handle_tell_(sce_host_handle_table_t *table, uint32_t slot,
                                                             const sce_host_handle_end_t *ends, size_t count) {
    sce_host_handle_entry_t *entry = &table->entries[slot];
    for (size_t at = 0u; at < count; ++at) {
        if ((sce_atomic_load_seq_cst_u32(&entry->word) & SCE_HOST_HANDLE_WORD_HELD_) == 0u &&
            table->post(table->context, &ends[at])) {
            continue;
        }
        for (size_t held = at; held < count; ++held) {
            const sce_host_handle_end_t *end = &ends[held];
            uint32_t marks;
            if (end->event == SCE_HOST_HANDLE_DELIVERY_ENDED) {
                marks = SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED;
                if (end->how == SCE_HOST_HANDLE_DROPPED) {
                    marks |= SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED_DROPPED;
                }
            } else {
                marks = SCE_HOST_HANDLE_WORD_HELD_RELEASED;
                if (end->how == SCE_HOST_HANDLE_DROPPED) {
                    marks |= SCE_HOST_HANDLE_WORD_HELD_RELEASED_DROPPED;
                }
                sce_atomic_store_relaxed_u32(&entry->held_scoped, end->scoped);
            }
            (void)sce_atomic_fetch_or_acq_rel_u32(&entry->word, marks);
        }
        return SCE_HOST_HANDLE_HELD;
    }
    return SCE_HOST_HANDLE_POSTED;
}

static inline uint32_t sce_host_handle_end_scope_(sce_host_handle_table_t *table, uint32_t scope_slot);
static inline uint32_t sce_host_handle_machine_end_scope_(sce_host_handle_table_t *table, uint32_t scope_slot);
static inline void sce_host_handle_scope_released_taken_(sce_host_handle_table_t *table, uint32_t scope_slot);

// The host ended the handle at `scope_slot` of the scope kind: every handle of
// `table` taken in it whose host value is live answers ended from now on and its
// delivery ends; the machine lets go of each when it takes the scope's
// released. A take in it in progress is refused. How many ended, at every depth.
static inline uint32_t sce_host_handle_end_scope_(sce_host_handle_table_t *table, uint32_t scope_slot) {
    uint32_t ended = 0u;
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
        for (;;) {
            uint32_t phase = sce_host_handle_phase_(seen);
            bool in_scope = sce_atomic_load_relaxed_u32(&entry->scope_slot) == scope_slot;
            uint32_t next;
            if (phase == SCE_HOST_HANDLE_WORD_TAKING && in_scope) {
                next = SCE_HOST_HANDLE_WORD_REFUSED;
            } else if (phase == SCE_HOST_HANDLE_WORD_SETTLED &&
                       sce_host_handle_host_(seen) == SCE_HOST_HANDLE_WORD_HOST_LIVE && in_scope) {
                next = sce_host_handle_host_ended_(seen) | SCE_HOST_HANDLE_WORD_DELIVERY_ENDED |
                       SCE_HOST_HANDLE_WORD_WITH_SCOPE;
            } else {
                break;
            }
            uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
            if (now != seen) {
                seen = now;
                continue;
            }
            if (phase == SCE_HOST_HANDLE_WORD_SETTLED) {
                // The machine still holds the entry, so its slot names it while
                // the handles taken in it end.
                sce_atomic_fence_seq_cst();
                ended = sce_host_handle_add_(ended, 1u);
                for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
                    ended = sce_host_handle_add_(ended, sce_host_handle_end_scope_(table->scoped_kinds[kind], slot));
                }
            }
            break;
        }
    }
    return ended;
}

// Let the machine go of the entry at `slot`, which it holds: the step that ends
// a handle from the machine's side once what is taken in it has ended.
static inline void sce_host_handle_machine_let_go_(sce_host_handle_table_t *table, uint32_t slot) {
    sce_host_handle_entry_t *entry = &table->entries[slot];
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    for (;;) {
        uint32_t next =
            sce_host_handle_closed_if_let_go_(seen & `(SCE_HOST_HANDLE_WORD_MACHINE | SCE_HOST_HANDLE_WORD_WITH_SCOPE));
        uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
        if (now == seen) {
            sce_host_handle_settle_(table, slot, next);
            return;
        }
        seen = now;
    }
}

// The machine ended the handle at `scope_slot` of the scope kind: every handle
// of `table` taken in it whose host value is live answers ended from now on, its
// delivery ends, and, once what is taken in it has ended, the machine lets go of
// it. How many ended, at every depth.
static inline uint32_t sce_host_handle_machine_end_scope_(sce_host_handle_table_t *table, uint32_t scope_slot) {
    uint32_t ended = 0u;
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
        for (;;) {
            uint32_t phase = sce_host_handle_phase_(seen);
            bool in_scope = sce_atomic_load_relaxed_u32(&entry->scope_slot) == scope_slot;
            uint32_t next;
            if (phase == SCE_HOST_HANDLE_WORD_TAKING && in_scope) {
                next = SCE_HOST_HANDLE_WORD_REFUSED;
            } else if (phase == SCE_HOST_HANDLE_WORD_SETTLED &&
                       sce_host_handle_host_(seen) == SCE_HOST_HANDLE_WORD_HOST_LIVE && in_scope) {
                next = sce_host_handle_host_ended_(seen) | SCE_HOST_HANDLE_WORD_DELIVERY_ENDED;
            } else {
                break;
            }
            uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
            if (now != seen) {
                seen = now;
                continue;
            }
            if (phase == SCE_HOST_HANDLE_WORD_SETTLED) {
                sce_atomic_fence_seq_cst();
                ended = sce_host_handle_add_(ended, 1u);
                for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
                    ended = sce_host_handle_add_(ended,
                                                 sce_host_handle_machine_end_scope_(table->scoped_kinds[kind], slot));
                }
                sce_host_handle_machine_let_go_(table, slot);
            }
            break;
        }
    }
    return ended;
}

// The machine took the released of the handle at `scope_slot` of the scope kind:
// it lets go of every handle of `table` that ended with it, and of those taken in
// them.
static inline void sce_host_handle_scope_released_taken_(sce_host_handle_table_t *table, uint32_t scope_slot) {
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        uint32_t word = sce_atomic_load_seq_cst_u32(&entry->word);
        if (sce_host_handle_phase_(word) != SCE_HOST_HANDLE_WORD_SETTLED ||
            (word & SCE_HOST_HANDLE_WORD_WITH_SCOPE) == 0u ||
            sce_atomic_load_relaxed_u32(&entry->scope_slot) != scope_slot) {
            continue;
        }
        for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
            sce_host_handle_scope_released_taken_(table->scoped_kinds[kind], slot);
        }
        sce_host_handle_machine_let_go_(table, slot);
    }
}

// The host lets go of `handle`, a handle it holds: its delivery ends, every
// handle taken in it ends with it, and the machine, while it holds it, is told
// by the kind's released. SCE_HOST_HANDLE_ENDED when the end had come another
// way, which posts nothing.
static inline sce_host_handle_answer_t sce_host_handle_release(sce_host_handle_table_t *table,
                                                               sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = sce_host_handle_host_holds_(table, handle);
    if (entry == NULL) {
        return SCE_HOST_HANDLE_ENDED;
    }
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    uint32_t next = 0u;
    for (;;) {
        uint32_t host = sce_host_handle_host_(seen);
        if (host == SCE_HOST_HANDLE_WORD_HOST_LIVE) {
            next = sce_host_handle_closed_if_let_go_(sce_host_handle_with_host_(seen, SCE_HOST_HANDLE_WORD_HOST_NONE) |
                                                     SCE_HOST_HANDLE_WORD_DELIVERY_ENDED);
        } else if (host == SCE_HOST_HANDLE_WORD_HOST_ENDED) {
            next = sce_host_handle_closed_if_let_go_(sce_host_handle_with_host_(seen, SCE_HOST_HANDLE_WORD_HOST_NONE));
        } else {
            return SCE_HOST_HANDLE_ENDED;
        }
        uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
        if (now == seen) {
            break;
        }
        seen = now;
    }
    if (sce_host_handle_host_(seen) != SCE_HOST_HANDLE_WORD_HOST_LIVE) {
        sce_host_handle_settle_(table, handle.slot, next);
        return SCE_HOST_HANDLE_ENDED;
    }
    sce_atomic_fence_seq_cst();
    uint32_t scoped = 0u;
    for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
        scoped = sce_host_handle_add_(scoped, sce_host_handle_end_scope_(table->scoped_kinds[kind], handle.slot));
    }
    if ((seen & SCE_HOST_HANDLE_WORD_MACHINE) == 0u) {
        sce_host_handle_settle_(table, handle.slot, next);
        return SCE_HOST_HANDLE_UNTOLD;
    }
    sce_host_handle_end_t released;
    released.event = SCE_HOST_HANDLE_RELEASED;
    released.handle = handle;
    released.how = SCE_HOST_HANDLE_EXPLICIT;
    released.scoped = scoped;
    return sce_host_handle_tell_(table, handle.slot, &released, 1u);
}

// The host's sink of the machine's outputs for `handle` is gone, while the
// handle may still be held: no run starts from now on, and, for a kind that
// names delivery-ended, the machine is told so, once.
static inline sce_host_handle_answer_t sce_host_handle_end_delivery(sce_host_handle_table_t *table,
                                                                    sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = sce_host_handle_host_holds_(table, handle);
    if (entry == NULL) {
        return SCE_HOST_HANDLE_ENDED;
    }
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    for (;;) {
        if (sce_host_handle_host_(seen) != SCE_HOST_HANDLE_WORD_HOST_LIVE ||
            (seen & SCE_HOST_HANDLE_WORD_TOLD_DELIVERY_ENDED) != 0u) {
            return SCE_HOST_HANDLE_ENDED;
        }
        uint32_t next = seen | SCE_HOST_HANDLE_WORD_DELIVERY_ENDED | SCE_HOST_HANDLE_WORD_TOLD_DELIVERY_ENDED;
        uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
        if (now == seen) {
            break;
        }
        seen = now;
    }
    if (!table->shape.delivery_ended || (seen & SCE_HOST_HANDLE_WORD_MACHINE) == 0u) {
        return SCE_HOST_HANDLE_UNTOLD;
    }
    sce_host_handle_end_t end;
    end.event = SCE_HOST_HANDLE_DELIVERY_ENDED;
    end.handle = handle;
    end.how = SCE_HOST_HANDLE_EXPLICIT;
    end.scoped = 0u;
    return sce_host_handle_tell_(table, handle.slot, &end, 1u);
}

// Close the delivery of `handle` without telling the machine yet: no run starts
// from now on. An adapter whose API waits for the last run closes it, waits
// until sce_host_handle_runs is zero, and then ends it. Whether it was open.
static inline bool sce_host_handle_close_delivery(sce_host_handle_table_t *table, sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = sce_host_handle_host_holds_(table, handle);
    if (entry == NULL) {
        return false;
    }
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    for (;;) {
        if (sce_host_handle_host_(seen) != SCE_HOST_HANDLE_WORD_HOST_LIVE ||
            (seen & SCE_HOST_HANDLE_WORD_DELIVERY_ENDED) != 0u) {
            return false;
        }
        uint32_t now =
            sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, seen | SCE_HOST_HANDLE_WORD_DELIVERY_ENDED);
        if (now == seen) {
            return true;
        }
        seen = now;
    }
}

// How many runs of an output for `handle` are in progress.
static inline uint32_t sce_host_handle_runs(const sce_host_handle_table_t *table, sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = sce_host_handle_host_holds_(table, handle);
    if (entry == NULL) {
        return 0u;
    }
    return (sce_atomic_load_seq_cst_u32(&entry->word) & SCE_HOST_HANDLE_WORD_RUNS) / SCE_HOST_HANDLE_WORD_RUN;
}

// Start a run of an output for `handle`, while its delivery has not ended: the
// check and the latch are one step. An output whose delivery has ended is not
// run and is reported as handle/after-delivery-end.
static inline sce_host_handle_run_t sce_host_handle_start_run(sce_host_handle_table_t *table, sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = sce_host_handle_host_holds_(table, handle);
    if (entry != NULL) {
        uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
        for (;;) {
            if (sce_host_handle_host_(seen) != SCE_HOST_HANDLE_WORD_HOST_LIVE ||
                (seen & SCE_HOST_HANDLE_WORD_DELIVERY_ENDED) != 0u) {
                break;
            }
            if ((seen & SCE_HOST_HANDLE_WORD_RUNS) == SCE_HOST_HANDLE_WORD_RUNS) {
                return SCE_HOST_HANDLE_RUN_BUSY;
            }
            uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, seen + SCE_HOST_HANDLE_WORD_RUN);
            if (now == seen) {
                return SCE_HOST_HANDLE_RUN_STARTED;
            }
            seen = now;
        }
    }
    _sce_contract_violation(SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END, (size_t)handle.slot);
    return SCE_HOST_HANDLE_RUN_DELIVERY_ENDED;
}

// A run of an output for `handle` that sce_host_handle_start_run started has
// returned.
static inline void sce_host_handle_finish_run(sce_host_handle_table_t *table, sce_slot_index_t handle) {
    sce_host_handle_entry_t *entry = &table->entries[handle.slot];
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    for (;;) {
        uint32_t next = sce_host_handle_closed_if_let_go_(seen - SCE_HOST_HANDLE_WORD_RUN);
        uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
        if (now == seen) {
            sce_host_handle_settle_(table, handle.slot, next);
            return;
        }
        seen = now;
    }
}

// The machine ends `handle` from its side (`<sce:handle-end>`): its delivery
// ends, the host's value answers ended from now on, every handle taken in it
// ends with it, and the machine lets go of all of them. Nothing is posted. False
// for a handle the machine does not hold; how many ended with it into `*scoped`
// otherwise.
static inline bool sce_host_handle_machine_end(sce_host_handle_table_t *table, sce_slot_index_t handle,
                                               uint32_t *scoped) {
    sce_host_handle_entry_t *entry = sce_host_handle_machine_holds_(table, handle);
    if (entry == NULL) {
        return false;
    }
    // First its ends, keeping the machine's hold, so its slot names it while
    // the handles taken in it end; then the machine lets go.
    uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
    for (;;) {
        uint32_t next = sce_host_handle_host_ended_(seen) | SCE_HOST_HANDLE_WORD_DELIVERY_ENDED;
        uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
        if (now == seen) {
            break;
        }
        seen = now;
    }
    sce_atomic_fence_seq_cst();
    uint32_t ended = 0u;
    for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
        ended = sce_host_handle_add_(ended, sce_host_handle_machine_end_scope_(table->scoped_kinds[kind], handle.slot));
    }
    sce_host_handle_machine_let_go_(table, handle.slot);
    *scoped = ended;
    return true;
}

// The machine took `end` off its queue: a released lets go of its handle, and
// of every handle that ended with it.
static inline void sce_host_handle_taken(sce_host_handle_table_t *table, const sce_host_handle_end_t *end) {
    if (end->event != SCE_HOST_HANDLE_RELEASED || sce_host_handle_machine_holds_(table, end->handle) == NULL) {
        return;
    }
    for (size_t kind = 0u; kind < table->scoped_kind_count; ++kind) {
        sce_host_handle_scope_released_taken_(table->scoped_kinds[kind], end->handle.slot);
    }
    sce_host_handle_machine_let_go_(table, end->handle.slot);
}

// Post the ends the table holds, in the order each entry made them, until the
// inbox refuses one: whether none is held any more. The owner calls it when the
// inbox has room, before any later input of the handles.
static inline bool sce_host_handle_flush(sce_host_handle_table_t *table) {
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        for (;;) {
            uint32_t word = sce_atomic_load_seq_cst_u32(&entry->word);
            sce_host_handle_end_t end;
            uint32_t posted;
            if ((word & SCE_HOST_HANDLE_WORD_HELD_) == 0u) {
                break;
            }
            // An entry that holds an end is not let go of, so its generation
            // stays while it is read.
            end.handle = sce_slot_index(slot, entry->generation);
            if ((word & SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED) != 0u) {
                end.event = SCE_HOST_HANDLE_DELIVERY_ENDED;
                end.how = (word & SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED_DROPPED) != 0u ? SCE_HOST_HANDLE_DROPPED
                                                                                          : SCE_HOST_HANDLE_EXPLICIT;
                end.scoped = 0u;
                posted = SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED | SCE_HOST_HANDLE_WORD_HELD_DELIVERY_ENDED_DROPPED;
            } else {
                end.event = SCE_HOST_HANDLE_RELEASED;
                end.how = (word & SCE_HOST_HANDLE_WORD_HELD_RELEASED_DROPPED) != 0u ? SCE_HOST_HANDLE_DROPPED
                                                                                    : SCE_HOST_HANDLE_EXPLICIT;
                end.scoped = sce_atomic_load_relaxed_u32(&entry->held_scoped);
                posted = SCE_HOST_HANDLE_WORD_HELD_RELEASED | SCE_HOST_HANDLE_WORD_HELD_RELEASED_DROPPED;
            }
            if (!table->post(table->context, &end)) {
                return false;
            }
            uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
            for (;;) {
                uint32_t next = sce_host_handle_closed_if_let_go_(seen & `posted);
                uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
                if (now == seen) {
                    sce_host_handle_settle_(table, slot, next);
                    break;
                }
                seen = now;
            }
        }
    }
    return true;
}

// The run ended: every handle still held ends, posting nothing to a run that
// has ended, and each host index answers ended from now on.
static inline void sce_host_handle_end_run(sce_host_handle_table_t *table) {
    for (uint32_t slot = 0u; slot < table->count; ++slot) {
        sce_host_handle_entry_t *entry = &table->entries[slot];
        uint32_t seen = sce_atomic_load_seq_cst_u32(&entry->word);
        for (;;) {
            uint32_t phase = sce_host_handle_phase_(seen);
            uint32_t next;
            if (phase == SCE_HOST_HANDLE_WORD_TAKING) {
                next = SCE_HOST_HANDLE_WORD_REFUSED;
            } else if (phase == SCE_HOST_HANDLE_WORD_SETTLED && seen != 0u) {
                next = sce_host_handle_closed_if_let_go_((sce_host_handle_host_ended_(seen) &
                     `(SCE_HOST_HANDLE_WORD_MACHINE | SCE_HOST_HANDLE_WORD_WITH_SCOPE | SCE_HOST_HANDLE_WORD_HELD_ |
                                                          SCE_HOST_HANDLE_WORD_HELD_HOW_)) |
                                                         SCE_HOST_HANDLE_WORD_DELIVERY_ENDED);
            } else {
                break;
            }
            uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&entry->word, seen, next);
            if (now == seen) {
                sce_host_handle_settle_(table, slot, next);
                break;
            }
            seen = now;
        }
    }
}

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_HOST_HANDLE_H
