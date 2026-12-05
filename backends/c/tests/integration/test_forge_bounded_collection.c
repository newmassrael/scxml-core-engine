// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// RFC §synth-5-D — forge bounded-collection C11 output, exercised
// rather than read.
//
// Sibling of `test_forge_buffer_pool.c`, and the reason it exists is
// slightly different. The pool header had no compile target at all; the
// bounded collection was compiled, but only by accident — a keyexpr
// fixture happens to emit one, so `c7_keyexpr_field_match` dragged it
// through a compiler as a side effect. Accidental coverage disappears
// the moment that unrelated fixture changes, and it never covered
// behaviour in the first place.
//
// The property worth asserting here is the generation-tagged handle,
// SCE's one generational index (`sce/slot_index.h`, docs/adr/0154).
// `insert` returns a handle carrying the slot's current generation;
// `remove` moves it on. That is what makes a stale handle to a *reused*
// slot detectable — the ABA case, where a naive slot-index handle would
// silently address whatever moved in afterwards — and a slot whose
// generation would reach `SCE_SLOT_GENERATION_RETIRED` is retired rather
// than wrapped, so the case has no exception. A text grep over the
// emitted source cannot see any of it.
//
// Fixtures: tests/forge/resources/{subscription_entry,local_sub_table}.scxml
// (capacity 8, `<sce:on-overflow>reject</sce:on-overflow>`).

#include <stdint.h>
#include <stdio.h>

#include <sce/slot_index.h>

#include "local_sub_table.h"

static int failures = 0;

#define CHECK(cond, msg)                                                                                               \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            fprintf(stderr, "forge_bounded_collection: FAIL — %s\n  (%s, line %d)\n", (msg), #cond, __LINE__);         \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

static subscription_entry_t entry(uint32_t id) {
    subscription_entry_t e;
    e.callback_id = id;
    return e;
}

/// insert → get → remove, with `len` following each step.
static void insert_get_remove_round_trip(void) {
    local_sub_table_t t;
    local_sub_table_init(&t);
    CHECK(local_sub_table_len(&t) == 0u, "a freshly initialised table is empty");

    const subscription_entry_t e = entry(4242u);
    local_sub_table_insert_result_t r = local_sub_table_insert(&t, &e);
    CHECK(r.ok, "inserting into a table with room must succeed");
    CHECK(local_sub_table_len(&t) == 1u, "insert must raise len by one");

    const subscription_entry_t *got = local_sub_table_get(&t, r.handle);
    CHECK(got != NULL, "a live handle must resolve");
    if (got != NULL) {
        CHECK(got->callback_id == 4242u, "the element read back must be the one inserted");
    }

    CHECK(local_sub_table_remove(&t, r.handle), "removing a live handle must succeed");
    CHECK(local_sub_table_len(&t) == 0u, "remove must lower len by one");
    CHECK(local_sub_table_get(&t, r.handle) == NULL, "a removed handle must stop resolving");
}

/// The ABA case: a handle to a slot that has since been reused must not
/// resolve, and must not remove the new occupant.
///
/// This is the assertion the generation counter exists for. With a
/// slot-index-only handle every check here still passes on the *first*
/// insert and then silently addresses the wrong element — which is why
/// the reused slot, not merely a removed one, is what is tested.
static void stale_handle_to_a_reused_slot_is_rejected(void) {
    local_sub_table_t t;
    local_sub_table_init(&t);

    const subscription_entry_t first = entry(1u);
    local_sub_table_insert_result_t a = local_sub_table_insert(&t, &first);
    CHECK(a.ok, "first insert must succeed");
    const local_sub_table_handle_t stale = a.handle;

    CHECK(local_sub_table_remove(&t, a.handle), "removing the first element must succeed");

    const subscription_entry_t second = entry(2u);
    local_sub_table_insert_result_t b = local_sub_table_insert(&t, &second);
    CHECK(b.ok, "second insert must succeed");
    CHECK(b.handle.slot == stale.slot,
          "the second insert must reuse the freed slot — otherwise this test proves nothing");
    CHECK(b.handle.generation != stale.generation, "reusing a slot must hand out a different generation");

    CHECK(local_sub_table_get(&t, stale) == NULL, "a stale handle must not resolve to the element that replaced it");
    CHECK(!local_sub_table_remove(&t, stale), "a stale handle must not remove the new occupant");
    CHECK(local_sub_table_len(&t) == 1u, "the rejected remove must leave the new element in place");

    const subscription_entry_t *live = local_sub_table_get(&t, b.handle);
    CHECK(live != NULL && live->callback_id == 2u, "the live handle must still resolve to its own element");
}

/// A slot whose generation would reach `SCE_SLOT_GENERATION_RETIRED` is
/// retired by the remove that would move it there: it is never taken again,
/// and counts as taken toward the capacity.
///
/// A wrap is what this rules out. Were the generation to wrap to 0 the slot
/// would be taken again, and a handle taken at generation 0, 2^64 removes
/// before, would read the entry that took it. The slot is placed at its last
/// generation directly, as 2^64 - 1 removes would leave it.
static void a_slot_at_its_last_generation_is_retired_by_its_remove(void) {
    local_sub_table_t t;
    local_sub_table_init(&t);
    t.generation[0] = SCE_SLOT_GENERATION_RETIRED - 1u;

    const subscription_entry_t last = entry(1u);
    local_sub_table_insert_result_t a = local_sub_table_insert(&t, &last);
    CHECK(a.ok && a.handle.slot == 0u, "the slot at its last generation is still taken");
    CHECK(a.handle.generation == SCE_SLOT_GENERATION_RETIRED - 1u, "the handle carries the slot's last generation");
    CHECK(local_sub_table_remove(&t, a.handle), "the entry at the last generation is removed");
    CHECK(t.generation[0] == SCE_SLOT_GENERATION_RETIRED, "the remove retires the slot rather than wrapping it to 0");
    CHECK(local_sub_table_get(&t, a.handle) == NULL, "the removed entry's handle names nothing");

    const subscription_entry_t next = entry(2u);
    local_sub_table_insert_result_t b = local_sub_table_insert(&t, &next);
    CHECK(b.ok && b.handle.slot == 1u, "an insert skips the retired slot");
    CHECK(local_sub_table_get(&t, sce_slot_index(0u, 0u)) == NULL, "the generation a wrap would give names nothing");
    CHECK(!local_sub_table_remove(&t, sce_slot_index(0u, SCE_SLOT_GENERATION_RETIRED)),
          "the retired generation names nothing either");

    for (uint32_t i = 2u; i < LOCAL_SUB_TABLE_CAPACITY; ++i) {
        const subscription_entry_t e = entry(i);
        CHECK(local_sub_table_insert(&t, &e).ok, "every slot but the retired one takes an entry");
    }
    CHECK(local_sub_table_len(&t) == LOCAL_SUB_TABLE_CAPACITY - 1u, "the retired slot holds nothing");
    const subscription_entry_t refused = entry(999u);
    local_sub_table_insert_result_t r = local_sub_table_insert(&t, &refused);
    CHECK(!r.ok, "the retired slot counts as taken toward the capacity");
    CHECK(sce_slot_index_equal(r.handle, sce_slot_index_none()), "a refused insert names no slot");
}

/// `<sce:on-overflow>reject</sce:on-overflow>`: a full table refuses
/// rather than evicting.
static void overflow_is_rejected(void) {
    local_sub_table_t t;
    local_sub_table_init(&t);

    for (uint32_t i = 0u; i < LOCAL_SUB_TABLE_CAPACITY; ++i) {
        const subscription_entry_t e = entry(i);
        local_sub_table_insert_result_t r = local_sub_table_insert(&t, &e);
        CHECK(r.ok, "every insert up to capacity must succeed");
    }
    CHECK(local_sub_table_len(&t) == LOCAL_SUB_TABLE_CAPACITY, "the table must fill to capacity");

    const subscription_entry_t overflow = entry(999u);
    local_sub_table_insert_result_t r = local_sub_table_insert(&t, &overflow);
    CHECK(!r.ok, "inserting past capacity must be rejected under `reject` overflow policy");
    CHECK(local_sub_table_len(&t) == LOCAL_SUB_TABLE_CAPACITY, "a rejected insert must not change len");
}

static uint32_t seen_count;
static uint32_t seen_sum;

static void tally(const subscription_entry_t *e, void *ctx) {
    (void)ctx;
    ++seen_count;
    seen_sum += e->callback_id;
}

/// `foreach` visits exactly the live elements, skipping freed slots.
static void foreach_visits_live_elements_only(void) {
    local_sub_table_t t;
    local_sub_table_init(&t);

    // The middle entry's handle is the result of its own insert, so the
    // remove below names the entry that insert placed and no other.
    const subscription_entry_t first = entry(1u);
    CHECK(local_sub_table_insert(&t, &first).ok, "setup inserts must succeed");
    const subscription_entry_t middle = entry(2u);
    const local_sub_table_insert_result_t inserted = local_sub_table_insert(&t, &middle);
    CHECK(inserted.ok, "setup inserts must succeed");
    for (uint32_t i = 3u; i <= 4u; ++i) {
        const subscription_entry_t e = entry(i);
        CHECK(local_sub_table_insert(&t, &e).ok, "setup inserts must succeed");
    }
    CHECK(local_sub_table_remove(&t, inserted.handle), "removing the middle element must succeed");

    seen_count = 0u;
    seen_sum = 0u;
    local_sub_table_foreach(&t, tally, NULL);
    CHECK(seen_count == 3u, "foreach must visit exactly the live elements");
    CHECK(seen_sum == 1u + 3u + 4u, "foreach must skip the freed slot rather than visit stale bytes");
}

int main(void) {
    insert_get_remove_round_trip();
    stale_handle_to_a_reused_slot_is_rejected();
    a_slot_at_its_last_generation_is_retired_by_its_remove();
    overflow_is_rejected();
    foreach_visits_live_elements_only();

    if (failures != 0) {
        fprintf(stderr,
                "forge_bounded_collection: %d assertion(s) failed — the generated collection "
                "does not match RFC §synth-5-D. An emit-shape grep over this header would "
                "still be green.\n",
                failures);
        return 1;
    }
    return 0;
}
