/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/* THREADS: 3 */
/* REQUIRED: cas store_release rmw acquire_release all */

/*
 * What this harness is expected to catch, and what has not been measured: the
 * mutants that weaken the lock's two hand-overs. The section below is taken by a
 * compare-and-swap (`cas`, and `rmw` with it) and given back by a release store
 * (`store_release`, and `acquire_release` with it), and every field of the ring
 * is a plain word read and written only inside it; weakening either end leaves
 * the next holder's accesses unordered with the last holder's, which GenMC
 * reports as a non-atomic race. Chosen by reading and NOT run on GenMC when this
 * was written; the gate prints each mutant that survives.
 */

/*
 * The GenMC layer of ADR 0157 D5 item 3 for the C11 locked ring (ADR 0157 D3,
 * sce/c/forge/queue_locked.h): the table of D1 run under the deployment's critical
 * section, here a lock built on the hosted atomics, so that the gate's mutants of
 * those atomics weaken the lock.
 *
 * A ring of one slot evicts and can be closed. A producer pushes two elements, so
 * the second evicts the first unless the consumer took it or the close came
 * between; a consumer pops once; a closer closes the queue and then reads the
 * loss count. `main` drains what is left once every thread is joined. Held to D1:
 *
 *   - Conservation: each element has exactly one owner at the end, the consumer
 *     that popped it, the producer it was evicted back to or refused to, or the
 *     drain;
 *   - the loss count is the number of evictions, and the closer's read, made
 *     after its close, counts no eviction that could not have come before it;
 *   - a pop that answered closed found the queue closed and empty, so the drain
 *     finds nothing.
 *
 * See scq64_two_threads.c for why the copy is written out and why the harness
 * includes the hosted atomics whole.
 */

#include <assert.h>
#include <pthread.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "../conformance/sce_atomic_host.c"

static void *genmc_copy(void *destination, const void *source, size_t bytes) {
    uint64_t *to = (uint64_t *)destination;
    const uint64_t *from = (const uint64_t *)source;
    size_t words = bytes / sizeof(uint64_t);
    size_t i;
    for (i = 0; i < words; i++) {
        to[i] = from[i];
    }
    return destination;
}

#define memcpy genmc_copy

/* The deployment's critical section, as a lock on the hosted atomics: taken by a
 * compare-and-swap from free to held, given back by a release store. */
static uint32_t g_section;

void _sce_critical_enter(void);
void _sce_critical_exit(void);

void _sce_critical_enter(void) {
    while (sce_atomic_cas_strong_acq_rel_u32(&g_section, 0u, 1u) != 0u) {
    }
}

void _sce_critical_exit(void) {
    sce_atomic_store_release_u32(&g_section, 0u);
}

#include <sce/c/forge/queue_locked.h>

#include <genmc.h>

#define SLOTS 1u

typedef struct {
    uint64_t a;
    uint64_t b;
} element_t;

static sce_queue_ring_t g_queue;
static element_t g_slots[SLOTS];

static sce_queue_ring_push_t g_pushed[2];
static element_t g_evicted[2];
static sce_queue_ring_pop_t g_popped;
static element_t g_got;
static uint64_t g_lost_read;

static void *produce(void *arg) {
    unsigned i;
    (void)arg;
    for (i = 0; i < 2u; i++) {
        element_t e;
        e.a = i + 1u;
        e.b = i + 1u;
        g_pushed[i] = sce_queue_locked_push(&g_queue, (unsigned char *)g_slots, SLOTS, sizeof(element_t),
                                            SCE_QUEUE_ON_FULL_EVICT_OLDEST, &e, &g_evicted[i]);
    }
    return NULL;
}

static void *consume(void *arg) {
    (void)arg;
    g_popped = sce_queue_locked_pop(&g_queue, (unsigned char *)g_slots, SLOTS, sizeof(element_t), &g_got);
    return NULL;
}

static void *shut(void *arg) {
    (void)arg;
    sce_queue_locked_close(&g_queue);
    g_lost_read = sce_queue_locked_lost(&g_queue);
    return NULL;
}

int main(void) {
    pthread_t producer;
    pthread_t consumer;
    pthread_t closer;
    unsigned owners[3] = {0u, 0u, 0u};
    unsigned evictions = 0u;
    element_t left;
    unsigned i;

    if (!sce_queue_ring_init(&g_queue, SLOTS, SLOTS)) {
        return 1;
    }
    pthread_create(&producer, NULL, produce, NULL);
    pthread_create(&consumer, NULL, consume, NULL);
    pthread_create(&closer, NULL, shut, NULL);
    pthread_join(producer, NULL);
    pthread_join(consumer, NULL);
    pthread_join(closer, NULL);

    for (i = 0; i < 2u; i++) {
        if (g_pushed[i] == SCE_QUEUE_RING_PUSH_EVICTED) {
            assert(g_evicted[i].a == g_evicted[i].b);
            assert(g_evicted[i].a >= 1u && g_evicted[i].a <= 2u);
            owners[g_evicted[i].a]++;
            evictions++;
        } else if (g_pushed[i] == SCE_QUEUE_RING_PUSH_CLOSED) {
            owners[i + 1u]++;
        } else {
            assert(g_pushed[i] == SCE_QUEUE_RING_PUSH_PUSHED);
        }
    }
    if (g_popped == SCE_QUEUE_RING_POP_POPPED) {
        assert(g_got.a == g_got.b);
        assert(g_got.a >= 1u && g_got.a <= 2u);
        owners[g_got.a]++;
    }
    while (sce_queue_ring_drain(&g_queue, (unsigned char *)g_slots, SLOTS, sizeof(element_t), &left)) {
        assert(g_popped != SCE_QUEUE_RING_POP_CLOSED);
        assert(left.a == left.b);
        assert(left.a >= 1u && left.a <= 2u);
        owners[left.a]++;
    }
    assert(owners[1] == 1u && owners[2] == 1u);
    assert(sce_queue_ring_lost(&g_queue) == evictions);
    assert(g_lost_read <= evictions);
    return 0;
}
