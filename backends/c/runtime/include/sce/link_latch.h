// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The refusal latch of an instance of a link (docs/adr/0111, D2, "A refusal is
// never lost", as amended 2026-12-08): the word that orders the contexts that
// post an instance's refusals against the machine that is told them. Below it,
// the tally of an instance, the word that counts the events of its rows a
// machine's inbox had no room for (`signal-event`), and the listening word of
// an instance, which tells a poster the listener it came in on.
//
// A link that names the event its refusals are posted as hands each refusal to
// the machine that imports it. Off the drive it is posted into the machine's
// inbox (`<machine>_post_refused_<link>`), which is bounded and may have no
// room. A refusal that finds none is not dropped: it is written into the latch
// of its instance, one record beside this word in the machine's storage, and
// the machine posts it into its own inbox once a drain made room, before any
// later event of the instance, which is refused while the latch holds
// anything. A refusal that comes while the latch holds one is counted into it,
// and the machine is told the count with the one held (the record's
// `untold`).
//
// The table of a link's instances is its machine's alone (sce/link_table.h),
// so a poster cannot ask it whether the instance it posts for is still the one
// its entry holds, and a post for an instance the machine has closed may be
// under way when another is opened in the entry. The word therefore names the
// instance the latch stands for, by the low sixteen bits of its generation,
// which the machine writes when it opens the instance: every step a poster
// takes is one compare-and-swap of a word that names its own instance, so a
// post for an earlier instance of the entry neither takes the latch nor counts
// into it. Sixteen bits tell an instance from the 65535 that follow it in its
// entry, and the word guards one call, not a name that is kept: a post would
// have to stand still while its entry was closed and opened 65536 times to be
// taken for the instance it is not.
//
// The word, low to high: the latch's state, two bits; how many refusals were
// counted into the one it holds, fourteen bits, which stays at its most; the
// instance, sixteen bits. A poster moves the word from empty to writing,
// writes the record, which is its own while the word says writing, and
// publishes it. The machine moves a published latch to taking, reads the
// record, which is its own while the word says taking, and empties the latch
// in the step that answers the count: a refusal counted before that step is in
// the count, and one that comes after it finds the latch empty. No step waits
// for another context, so an interrupt handler posts through it as a thread
// does. An empty latch of an entry never opened is all zero.
//
// The word moves through the `sce_atomic_*` intrinsics the door's table moves
// through (sce/c/forge/atomics.h), which the platform supplies.

#ifndef SCE_LINK_LATCH_H
#define SCE_LINK_LATCH_H

#include <stdbool.h>
#include <stdint.h>

#include <sce/c/forge/atomics.h>

#include "sce/link_table.h"
#include "sce/slot_index.h"

#ifdef __cplusplus
extern "C" {
#endif

// The bits of the latch's state, one of the four below.
#define SCE_LINK_LATCH_STATE 0x00000003u
// The latch holds nothing.
#define SCE_LINK_LATCH_EMPTY 0u
// A poster is writing the record of the refusal the latch holds.
#define SCE_LINK_LATCH_WRITING 1u
// The latch holds a refusal, written.
#define SCE_LINK_LATCH_HELD 2u
// The machine is reading the record of the refusal the latch holds.
#define SCE_LINK_LATCH_TAKING 3u
// The bits of the count of the refusals counted into the one the latch holds,
// and one of them.
#define SCE_LINK_LATCH_COUNT 0x0000FFFCu
#define SCE_LINK_LATCH_ONE 0x00000004u
// The most the count holds, where it stays.
#define SCE_LINK_LATCH_COUNT_MOST 16383u
// The bits that name the instance the latch stands for: the low sixteen bits
// of its generation.
#define SCE_LINK_LATCH_INSTANCE 0xFFFF0000u

// The latch of one entry of a link's table: its word. The record it orders
// stands beside it, in the machine's own type.
typedef struct {
    uint32_t word;
} sce_link_latch_t;

// What a poster whose refusal the inbox did not take is to do with it
// (`sce_link_latch_hold`).
typedef enum {
    // The latch was empty and is the caller's to write: it writes the record
    // beside the latch and calls `sce_link_latch_publish`.
    SCE_LINK_LATCH_HOLD_WRITE = 0,
    // The latch held a refusal of the instance, and this one was counted into
    // it.
    SCE_LINK_LATCH_HOLD_COUNTED = 1,
    // The latch stands for another instance of the entry: the caller's was
    // closed, and nothing of it is held.
    SCE_LINK_LATCH_HOLD_ANOTHER = 2
} sce_link_latch_hold_t;

// The bits of a word that name the instance of the generation `generation`.
static inline uint32_t sce_link_latch_instance_(uint64_t generation) {
    return (uint32_t)(generation & 0xFFFFu) << 16;
}

// Whether the latch holds a refusal of the instance of `generation`, written or
// being written or read: while it does, no later event of the instance is
// posted. Any context's.
static inline bool sce_link_latch_holds(const sce_link_latch_t *latch, uint64_t generation) {
    const uint32_t word = sce_atomic_load_seq_cst_u32(&latch->word);
    return (word & SCE_LINK_LATCH_INSTANCE) == sce_link_latch_instance_(generation) &&
           (word & SCE_LINK_LATCH_STATE) != SCE_LINK_LATCH_EMPTY;
}

// Count one refusal of the instance of `generation` into the one the latch
// holds, or, where `claim` says so, take an empty latch to write it; `*entered`
// is whether either was done.
static inline sce_link_latch_hold_t sce_link_latch_enter_(sce_link_latch_t *latch, uint64_t generation, bool claim,
                                                          bool *entered) {
    const uint32_t instance = sce_link_latch_instance_(generation);
    uint32_t seen = sce_atomic_load_seq_cst_u32(&latch->word);
    *entered = true;
    for (;;) {
        uint32_t next;
        uint32_t now;
        if ((seen & SCE_LINK_LATCH_INSTANCE) != instance) {
            *entered = false;
            return SCE_LINK_LATCH_HOLD_ANOTHER;
        }
        if ((seen & SCE_LINK_LATCH_STATE) == SCE_LINK_LATCH_EMPTY) {
            if (!claim) {
                *entered = false;
                return SCE_LINK_LATCH_HOLD_WRITE;
            }
            next = instance | SCE_LINK_LATCH_WRITING;
        } else if ((seen & SCE_LINK_LATCH_COUNT) == SCE_LINK_LATCH_COUNT) {
            return SCE_LINK_LATCH_HOLD_COUNTED;
        } else {
            next = seen + SCE_LINK_LATCH_ONE;
        }
        now = sce_atomic_cas_strong_acq_rel_u32(&latch->word, seen, next);
        if (now == seen) {
            return (seen & SCE_LINK_LATCH_STATE) == SCE_LINK_LATCH_EMPTY ? SCE_LINK_LATCH_HOLD_WRITE
                                                                         : SCE_LINK_LATCH_HOLD_COUNTED;
        }
        seen = now;
    }
}

// Count one refusal of the instance of `generation` into the one the latch
// holds; false, with nothing counted, when it holds none of that instance. Any
// context's: what a poster asks before it posts a refusal, so that none passes
// the one held.
static inline bool sce_link_latch_count(sce_link_latch_t *latch, uint64_t generation) {
    bool entered;
    (void)sce_link_latch_enter_(latch, generation, false, &entered);
    return entered;
}

// Hold a refusal of the instance of `generation` the inbox did not take: the
// latch is the caller's to write, or the refusal was counted into the one it
// holds, or the latch stands for another instance. Any context's.
static inline sce_link_latch_hold_t sce_link_latch_hold(sce_link_latch_t *latch, uint64_t generation) {
    bool entered;
    return sce_link_latch_enter_(latch, generation, true, &entered);
}

// The record is written: the latch holds it. The context's that
// `sce_link_latch_hold` answered SCE_LINK_LATCH_HOLD_WRITE. A refusal counted
// while the record was being written stays counted.
static inline void sce_link_latch_publish(sce_link_latch_t *latch) {
    (void)sce_atomic_fetch_add_acq_rel_u32(&latch->word, SCE_LINK_LATCH_HELD - SCE_LINK_LATCH_WRITING);
}

// Begin to take the refusal the latch holds; false when it holds none that is
// written. The record is the caller's until it empties the latch or puts the
// refusal back. The machine's alone.
static inline bool sce_link_latch_take(sce_link_latch_t *latch) {
    uint32_t seen = sce_atomic_load_seq_cst_u32(&latch->word);
    for (;;) {
        uint32_t now;
        if ((seen & SCE_LINK_LATCH_STATE) != SCE_LINK_LATCH_HELD) {
            return false;
        }
        now =
            sce_atomic_cas_strong_acq_rel_u32(&latch->word, seen, seen + (SCE_LINK_LATCH_TAKING - SCE_LINK_LATCH_HELD));
        if (now == seen) {
            return true;
        }
        seen = now;
    }
}

// The record is read: empty the latch, which stands for its instance still,
// and answer how many refusals were counted into the one it held. The
// machine's alone, after `sce_link_latch_take` answered true.
static inline uint32_t sce_link_latch_taken(sce_link_latch_t *latch) {
    uint32_t seen = sce_atomic_load_seq_cst_u32(&latch->word);
    for (;;) {
        const uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&latch->word, seen,
                                                               (seen & SCE_LINK_LATCH_INSTANCE) | SCE_LINK_LATCH_EMPTY);
        if (now == seen) {
            return (seen & SCE_LINK_LATCH_COUNT) / SCE_LINK_LATCH_ONE;
        }
        seen = now;
    }
}

// The inbox had no room after all: the latch holds its refusal again, with
// what was counted into it meanwhile. The machine's alone, after
// `sce_link_latch_take` answered true.
static inline void sce_link_latch_put_back(sce_link_latch_t *latch) {
    (void)sce_atomic_fetch_sub_acq_rel_u32(&latch->word, SCE_LINK_LATCH_TAKING - SCE_LINK_LATCH_HELD);
}

// The machine opens an instance of `generation` in the latch's entry: the
// latch stands for it from now on, empty, and a refusal it held of an earlier
// instance, which is closed, is let go with it. False, with nothing changed,
// while a post of an earlier instance is writing its record: the entry is not
// free yet. The machine's alone.
static inline bool sce_link_latch_open(sce_link_latch_t *latch, uint64_t generation) {
    const uint32_t opened = sce_link_latch_instance_(generation) | SCE_LINK_LATCH_EMPTY;
    uint32_t seen = sce_atomic_load_seq_cst_u32(&latch->word);
    for (;;) {
        const uint32_t state = seen & SCE_LINK_LATCH_STATE;
        uint32_t now;
        if (state == SCE_LINK_LATCH_WRITING || state == SCE_LINK_LATCH_TAKING) {
            return false;
        }
        now = sce_atomic_cas_strong_acq_rel_u32(&latch->word, seen, opened);
        if (now == seen) {
            return true;
        }
        seen = now;
    }
}

// `sce_link_mint` for a table whose entries each have a latch, the entry at a
// slot beside the latch at it: the first entry no instance holds, that is not
// retired and whose latch no post is writing is taken, its latch opened for
// the instance, and named into `*handle`; false when there is none.
static inline bool sce_link_mint_latched(sce_link_entry_t *entries, sce_link_latch_t *latches, uint32_t count,
                                         sce_slot_index_t *handle) {
    for (uint32_t slot = 0u; slot < count; ++slot) {
        sce_link_entry_t *entry = &entries[slot];
        if (!entry->open && !sce_slot_generation_retired(entry->generation) &&
            sce_link_latch_open(&latches[slot], entry->generation)) {
            entry->open = true;
            *handle = sce_slot_index(slot, entry->generation);
            return true;
        }
    }
    return false;
}

// The tally of an instance of a link (docs/adr/0111, D2, as amended
// 2026-12-08, "signal-event"): how many events of its rows the machine's inbox
// had no room for that the machine has not been told of.
//
// A link whose backpressure is `signal-event` loses an event the inbox of its
// machine has no room for (`<machine>_post_<link>`), and the event is counted
// here, in the tally of its instance, one beside each entry of the link's
// table. The machine posts the event the link signals by into its own inbox
// once a drain made room, with the count as its record's `lost`. While the
// tally of an instance counts anything, no later event of its rows is posted:
// it is counted too, so each signal stands for one run of events lost between
// two the machine took, and tells where in the order of the instance's events
// the run was.
//
// The word names the instance the tally stands for as a latch's does, by the
// low sixteen bits of its generation, and for the reason a latch's does; below
// them is the count, sixteen bits, which stays at its most. Every step is one
// compare-and-swap that waits for no other context. A tally of an entry never
// opened is all zero.

// The bits of the count of the events lost and not told, and the most it
// holds, where it stays.
#define SCE_LINK_TALLY_COUNT 0x0000FFFFu
#define SCE_LINK_TALLY_COUNT_MOST 65535u
// The bits that name the instance the tally stands for: the low sixteen bits
// of its generation.
#define SCE_LINK_TALLY_INSTANCE 0xFFFF0000u

// The tally of one entry of a link's table: its word.
typedef struct {
    uint32_t word;
} sce_link_tally_t;

// What became of an event the inbox did not take (`sce_link_tally_count`).
typedef enum {
    // Counted, the first the machine has not been told of: the caller wakes
    // the machine, whose next drain posts the signal.
    SCE_LINK_TALLY_FIRST = 0,
    // Counted into those the machine has not been told of yet.
    SCE_LINK_TALLY_MORE = 1,
    // The tally stands for another instance of the entry: the caller's was
    // closed, and nothing is counted.
    SCE_LINK_TALLY_ANOTHER = 2
} sce_link_tally_count_t;

// Whether the tally counts an event of the instance of `generation` the
// machine has not been told of. Any context's.
static inline bool sce_link_tally_pending(const sce_link_tally_t *tally, uint64_t generation) {
    const uint32_t word = sce_atomic_load_seq_cst_u32(&tally->word);
    return (word & SCE_LINK_TALLY_INSTANCE) == sce_link_latch_instance_(generation) &&
           (word & SCE_LINK_TALLY_COUNT) != 0u;
}

// Count one event of the instance of `generation`: into those the tally counts
// already, or, where `begin` says so, as the first of them. `*counted` is
// whether the event is in the tally, which it is past the most as well.
static inline sce_link_tally_count_t sce_link_tally_enter_(sce_link_tally_t *tally, uint64_t generation, bool begin,
                                                           bool *counted) {
    const uint32_t instance = sce_link_latch_instance_(generation);
    uint32_t seen = sce_atomic_load_seq_cst_u32(&tally->word);
    *counted = true;
    for (;;) {
        const uint32_t count = seen & SCE_LINK_TALLY_COUNT;
        uint32_t now;
        if ((seen & SCE_LINK_TALLY_INSTANCE) != instance) {
            *counted = false;
            return SCE_LINK_TALLY_ANOTHER;
        }
        if (count == 0u && !begin) {
            *counted = false;
            return SCE_LINK_TALLY_FIRST;
        }
        if (count == SCE_LINK_TALLY_COUNT_MOST) {
            return SCE_LINK_TALLY_MORE;
        }
        now = sce_atomic_cas_strong_acq_rel_u32(&tally->word, seen, seen + 1u);
        if (now == seen) {
            return count == 0u ? SCE_LINK_TALLY_FIRST : SCE_LINK_TALLY_MORE;
        }
        seen = now;
    }
}

// Count one event of the instance of `generation` into those the tally counts
// already; false, with nothing counted, when it counts none of that instance.
// Any context's: what a poster asks before it posts an event, so that none
// passes a run of events the machine has not been told of.
static inline bool sce_link_tally_follow(sce_link_tally_t *tally, uint64_t generation) {
    bool counted;
    (void)sce_link_tally_enter_(tally, generation, false, &counted);
    return counted;
}

// Count one event of the instance of `generation` the inbox did not take: the
// first the machine has not been told of, one more of them, or none where the
// tally stands for another instance. Any context's.
static inline sce_link_tally_count_t sce_link_tally_count(sce_link_tally_t *tally, uint64_t generation) {
    bool counted;
    return sce_link_tally_enter_(tally, generation, true, &counted);
}

// Empty the tally, which stands for its instance still, and answer how many
// events it counted. An event counted before this step is in the answer, and
// one that comes after it begins the next run. The machine's alone.
static inline uint32_t sce_link_tally_take(sce_link_tally_t *tally) {
    uint32_t seen = sce_atomic_load_seq_cst_u32(&tally->word);
    for (;;) {
        const uint32_t now = sce_atomic_cas_strong_acq_rel_u32(&tally->word, seen, seen & SCE_LINK_TALLY_INSTANCE);
        if (now == seen) {
            return seen & SCE_LINK_TALLY_COUNT;
        }
        seen = now;
    }
}

// The machine opens an instance of `generation` in the tally's entry: the
// tally stands for it from now on, counting nothing, and what it counted of an
// earlier instance, which is closed and is told nothing more, is let go. The
// machine's alone.
static inline void sce_link_tally_open(sce_link_tally_t *tally, uint64_t generation) {
    sce_atomic_store_seq_cst_u32(&tally->word, sce_link_latch_instance_(generation));
}

// The listening word of an entry of a link that names its listeners
// (docs/adr/0111, amendment of 2026-12-14): the instance the entry was last
// opened for, and the listener it came in on.
//
// The record of each row, refusal and signal of such a link holds the
// listener its instance came in on, which the machine's table keeps. A poster
// makes the record of what it posts in the inbox's slot, and cannot ask the
// table, which is the machine's alone. The machine therefore publishes the
// listener of each instance it opens in the word of the instance's entry,
// before the host is handed the handle, and a poster reads the word of the
// entry its handle names. The word names the instance as a latch's does, by
// the low sixteen bits of its generation, and for the reason a latch's does;
// below them is the listener's position among those the link names, counted
// from one, zero for an instance the machine dialed. A word that names
// another instance tells the poster its own was closed, and nothing of it is
// posted: the machine would discard it where it took it. The word of an
// entry never opened is all zero.

// The bits of the listener's position, counted from one.
#define SCE_LINK_LISTENING_LISTENER 0x0000FFFFu
// The bits that name the instance the word stands for: the low sixteen bits
// of its generation.
#define SCE_LINK_LISTENING_INSTANCE 0xFFFF0000u

// The listening word of one entry of a link's table.
typedef struct {
    uint32_t word;
} sce_link_listening_t;

// The machine opened the instance of `generation` in the word's entry, on the
// listener at `listener`, counted from one, or on none, zero: the word stands
// for it from now on. The machine's alone.
static inline void sce_link_listening_open(sce_link_listening_t *listening, uint64_t generation, uint32_t listener) {
    sce_atomic_store_release_u32(&listening->word,
                                 sce_link_latch_instance_(generation) | (listener & SCE_LINK_LISTENING_LISTENER));
}

// The listener the instance of `generation` came in on, counted from one and
// zero for none, into `*listener`; false, with nothing written, when the word
// stands for another instance of the entry. Any context's.
static inline bool sce_link_listening_read(const sce_link_listening_t *listening, uint64_t generation,
                                           uint32_t *listener) {
    const uint32_t word = sce_atomic_load_acquire_u32(&listening->word);
    if ((word & SCE_LINK_LISTENING_INSTANCE) != sce_link_latch_instance_(generation)) {
        return false;
    }
    *listener = word & SCE_LINK_LISTENING_LISTENER;
    return true;
}

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_LINK_LATCH_H
