/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The rings of ADR 0157 D3 in the C11 runtime, on their own: the table of D1
 * (sce/c/forge/queue_ring.h) row by row, and the two locks it runs under, the
 * deployment's critical section (sce/c/forge/queue_locked.h, over the hosted
 * double sce_critical_host.c) and the interrupt-masked section of a target with
 * no read-modify-write atomic (sce/c/forge/queue_irq.h, over sce_irq_host.c).
 * What a generated header adds is queue_generated_test.c's.
 */

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#include "host_critical.h"
#include "host_irq.h"

#include <sce/c/forge/queue_irq.h>
#include <sce/c/forge/queue_locked.h>
#include <sce/c/forge/queue_ring.h>

static unsigned g_failures = 0;
static unsigned g_checks = 0;

#define CHECK(condition, ...)                                                                                          \
    do {                                                                                                               \
        g_checks++;                                                                                                    \
        if (!(condition)) {                                                                                            \
            g_failures++;                                                                                              \
            (void)fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                                 \
            (void)fprintf(stderr, __VA_ARGS__);                                                                        \
            (void)fputc('\n', stderr);                                                                                 \
        }                                                                                                              \
    } while (0)

#define SLOT_COUNT 4u

typedef struct ring {
    sce_queue_ring_t state;
    uint64_t slots[SLOT_COUNT];
} ring_t;

static int ring_init(ring_t *r, uint32_t capacity) {
    return sce_queue_ring_init(&r->state, SLOT_COUNT, capacity);
}

static sce_queue_ring_push_t ring_push(ring_t *r, sce_queue_on_full_t on_full, uint64_t value, uint64_t *evicted) {
    return sce_queue_ring_push(&r->state, (unsigned char *)r->slots, SLOT_COUNT, sizeof(uint64_t), on_full, &value,
                               evicted);
}

static sce_queue_ring_pop_t ring_pop(ring_t *r, uint64_t *out) {
    return sce_queue_ring_pop(&r->state, (unsigned char *)r->slots, SLOT_COUNT, sizeof(uint64_t), out);
}

static int ring_drain(ring_t *r, uint64_t *out) {
    return sce_queue_ring_drain(&r->state, (unsigned char *)r->slots, SLOT_COUNT, sizeof(uint64_t), out);
}

static void a_refusing_ring_hands_the_value_back_when_full(void) {
    ring_t r;
    uint64_t got = 0;
    CHECK(ring_init(&r, 2u), "a capacity of two over four slots");
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_REFUSE, 1u, NULL) == SCE_QUEUE_RING_PUSH_PUSHED, "the first push fits");
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_REFUSE, 2u, NULL) == SCE_QUEUE_RING_PUSH_PUSHED, "the second push fits");
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_REFUSE, 3u, NULL) == SCE_QUEUE_RING_PUSH_FULL,
          "a full queue refuses at its capacity, not at its slot count");
    CHECK(sce_queue_ring_lost(&r.state) == 0u, "a refusal loses nothing");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 1u, "the oldest first");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 2u, "then the next");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_EMPTY, "the refused value was never taken");
}

static void a_dropping_ring_hands_the_new_value_back_and_counts_it(void) {
    ring_t r;
    uint64_t got = 0;
    CHECK(ring_init(&r, 2u), "a capacity of two");
    (void)ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 1u, NULL);
    (void)ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 2u, NULL);
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 3u, NULL) == SCE_QUEUE_RING_PUSH_DROPPED,
          "a full queue drops the new value");
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 4u, NULL) == SCE_QUEUE_RING_PUSH_DROPPED, "and the next");
    CHECK(sce_queue_ring_lost(&r.state) == 2u, "each drop is counted");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 1u, "what was held stays, oldest first");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 2u, "then the next");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_EMPTY, "the dropped values were never taken");
}

static void an_evicting_ring_hands_the_oldest_back_and_counts_it(void) {
    ring_t r;
    uint64_t got = 0;
    uint64_t evicted = 0;
    uint64_t v;
    /* Every slot: the new value takes the evicted one's own slot. */
    CHECK(ring_init(&r, SLOT_COUNT), "a capacity of every slot");
    for (v = 1u; v <= SLOT_COUNT; v++) {
        (void)ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, v, NULL);
    }
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, 5u, &evicted) == SCE_QUEUE_RING_PUSH_EVICTED && evicted == 1u,
          "a full queue hands the oldest back");
    CHECK(sce_queue_ring_lost(&r.state) == 1u, "the eviction is counted");
    for (v = 2u; v <= 5u; v++) {
        CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == v, "pop %u in order", (unsigned)v);
    }
    /* Fewer than the slots: each eviction moves the start round the run of four
     * slots, and the new value goes after the newest. */
    CHECK(ring_init(&r, 2u), "a capacity of two over four slots");
    for (v = 1u; v <= 11u; v++) {
        const sce_queue_ring_push_t answer = ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, v, &evicted);
        if (v <= 2u) {
            CHECK(answer == SCE_QUEUE_RING_PUSH_PUSHED, "push %u fits", (unsigned)v);
        } else {
            CHECK(answer == SCE_QUEUE_RING_PUSH_EVICTED && evicted == v - 2u, "push %u evicts %u, got %u", (unsigned)v,
                  (unsigned)(v - 2u), (unsigned)evicted);
        }
    }
    CHECK(sce_queue_ring_lost(&r.state) == 9u, "nine evictions are counted");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 10u, "the two newest are held");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 11u, "in order");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_EMPTY, "and nothing else");
}

static void a_closed_ring_delivers_what_it_held_and_then_answers_closed(void) {
    ring_t r;
    uint64_t got = 0;
    uint64_t evicted = 0;
    CHECK(ring_init(&r, 1u), "a capacity of one");
    (void)ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, 1u, &evicted);
    sce_queue_ring_close(&r.state);
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, 2u, &evicted) == SCE_QUEUE_RING_PUSH_CLOSED,
          "a closed queue refuses a push, full or not");
    CHECK(sce_queue_ring_lost(&r.state) == 0u, "a push refused for the close is not lost");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_POPPED && got == 1u, "a closed queue still delivers what it held");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_CLOSED, "and answers closed once it holds nothing");
    sce_queue_ring_close(&r.state);
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_CLOSED, "a second close changes nothing");
}

static void a_drain_hands_back_what_the_ring_held_oldest_first(void) {
    ring_t r;
    uint64_t got = 0;
    uint64_t v;
    CHECK(ring_init(&r, 3u), "a capacity of three");
    for (v = 1u; v <= 5u; v++) {
        uint64_t evicted = 0;
        (void)ring_push(&r, SCE_QUEUE_ON_FULL_EVICT_OLDEST, v, &evicted);
    }
    sce_queue_ring_close(&r.state);
    for (v = 3u; v <= 5u; v++) {
        CHECK(ring_drain(&r, &got) && got == v, "drain %u", (unsigned)v);
    }
    CHECK(!ring_drain(&r, &got), "then nothing");
}

static void an_all_zero_ring_is_an_empty_open_queue_over_every_slot(void) {
    static ring_t r;
    uint64_t got = 0;
    uint64_t v;
    CHECK(sce_queue_ring_capacity(&r.state, SLOT_COUNT) == SLOT_COUNT, "zero bytes hold every slot");
    CHECK(ring_pop(&r, &got) == SCE_QUEUE_RING_POP_EMPTY, "zero bytes are empty and open");
    for (v = 1u; v <= SLOT_COUNT; v++) {
        CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_REFUSE, v, NULL) == SCE_QUEUE_RING_PUSH_PUSHED, "push %u", (unsigned)v);
    }
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_REFUSE, 9u, NULL) == SCE_QUEUE_RING_PUSH_FULL, "full at the slot count");
}

static void a_capacity_outside_the_slots_is_refused(void) {
    ring_t r;
    CHECK(!ring_init(&r, 0u), "a capacity of none");
    CHECK(!ring_init(&r, SLOT_COUNT + 1u), "a capacity past the slots");
    CHECK(ring_init(&r, SLOT_COUNT), "a capacity of every slot");
}

static void the_loss_count_saturates(void) {
    ring_t r;
    CHECK(ring_init(&r, 1u), "a capacity of one");
    (void)ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 1u, NULL);
    r.state.lost = UINT64_MAX;
    CHECK(ring_push(&r, SCE_QUEUE_ON_FULL_DROP_NEWEST, 2u, NULL) == SCE_QUEUE_RING_PUSH_DROPPED, "dropped");
    CHECK(sce_queue_ring_lost(&r.state) == UINT64_MAX, "the count stays at its largest value");
}

/* ADR 0157 D3: every operation of the locked ring but the drain runs inside the
 * deployment's section, the read of the loss count included, so that the count
 * is linearizable with the pushes that change it. */
static void every_locked_operation_takes_the_deployments_section_once(void) {
    ring_t r;
    uint64_t got = 0;
    uint64_t evicted = 0;
    uint64_t value = 7u;
    uint64_t before;
    CHECK(ring_init(&r, 1u), "a capacity of one");
    before = sce_critical_host_entries();
    CHECK(sce_queue_locked_push(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t),
                                SCE_QUEUE_ON_FULL_EVICT_OLDEST, &value, &evicted) == SCE_QUEUE_RING_PUSH_PUSHED,
          "push");
    CHECK(sce_critical_host_entries() == before + 1u, "a push takes the section");
    value = 8u;
    CHECK(sce_queue_locked_push(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t),
                                SCE_QUEUE_ON_FULL_EVICT_OLDEST, &value, &evicted) == SCE_QUEUE_RING_PUSH_EVICTED &&
              evicted == 7u,
          "an eviction under the section hands the oldest back");
    CHECK(sce_critical_host_entries() == before + 2u, "an evicting push takes the section");
    CHECK(sce_queue_locked_lost(&r.state) == 1u, "the eviction is counted");
    CHECK(sce_critical_host_entries() == before + 3u, "a read of the loss count takes the section");
    sce_queue_locked_close(&r.state);
    CHECK(sce_critical_host_entries() == before + 4u, "a close takes the section");
    CHECK(sce_queue_locked_pop(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t), &got) ==
                  SCE_QUEUE_RING_POP_POPPED &&
              got == 8u,
          "pop");
    CHECK(sce_critical_host_entries() == before + 5u, "a pop takes the section");
    CHECK(!ring_drain(&r, &got), "nothing is left");
    CHECK(sce_critical_host_entries() == before + 5u, "the drain, the teardown, takes none");
}

/* ADR 0157 D3, "A core without compare-and-swap": the locked ring of such a
 * target runs the same table in the interrupt-masked section. */
static void the_interrupt_masked_locked_ring_runs_the_same_table(void) {
    ring_t r;
    uint64_t got = 0;
    uint64_t evicted = 0;
    uint64_t value;
    CHECK(ring_init(&r, 2u), "a capacity of two");
    for (value = 1u; value <= 3u; value++) {
        (void)sce_queue_locked_irq_push(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t),
                                        SCE_QUEUE_ON_FULL_EVICT_OLDEST, &value, &evicted);
    }
    CHECK(evicted == 1u, "the third push evicted the first");
    CHECK(sce_queue_locked_irq_lost(&r.state) == 1u, "and counted it");
    sce_queue_locked_irq_close(&r.state);
    CHECK(sce_queue_locked_irq_pop(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t), &got) ==
                  SCE_QUEUE_RING_POP_POPPED &&
              got == 2u,
          "the oldest held");
    CHECK(sce_queue_locked_irq_pop(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t), &got) ==
                  SCE_QUEUE_RING_POP_POPPED &&
              got == 3u,
          "then the newest");
    CHECK(sce_queue_locked_irq_pop(&r.state, (unsigned char *)r.slots, SLOT_COUNT, sizeof(uint64_t), &got) ==
              SCE_QUEUE_RING_POP_CLOSED,
          "then closed");
}

int main(void) {
    a_refusing_ring_hands_the_value_back_when_full();
    a_dropping_ring_hands_the_new_value_back_and_counts_it();
    an_evicting_ring_hands_the_oldest_back_and_counts_it();
    a_closed_ring_delivers_what_it_held_and_then_answers_closed();
    a_drain_hands_back_what_the_ring_held_oldest_first();
    an_all_zero_ring_is_an_empty_open_queue_over_every_slot();
    a_capacity_outside_the_slots_is_refused();
    the_loss_count_saturates();
    every_locked_operation_takes_the_deployments_section_once();
    the_interrupt_masked_locked_ring_runs_the_same_table();
    (void)printf("queue rings (C11): %u check(s), %u failure(s)\n", g_checks, g_failures);
    return g_failures == 0u ? 0 : 1;
}
