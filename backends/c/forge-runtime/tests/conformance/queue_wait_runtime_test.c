/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The waiting order of ADR 0157 D3 in the C11 runtime (sce/c/forge/queue_wait.h):
 * producers that wait for room and a consumer that waits for elements, each side
 * through its own waiting object, over the locked ring; a close that wakes every
 * waiting consumer; and a wait that ends at its deadline. The host's park and wake
 * are a mutex and a condition variable per waiting object, the reference a hosted
 * deployment copies. A lost wake-up is a waiter that never returns, so this test
 * failing that way is ctest's timeout.
 */

/* clock_gettime and pthread_cond_timedwait are POSIX, and the build asks for strict C11. */
#define _POSIX_C_SOURCE 200809L

#include <errno.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

#include <sce/c/forge/queue_locked.h>
#include <sce/c/forge/queue_wait.h>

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

/* ── The host's park and wake ─────────────────────────────────────── */

typedef struct host_waker {
    pthread_mutex_t lock;
    pthread_cond_t changed;
} host_waker_t;

static void host_waker_init(host_waker_t *w) {
    (void)pthread_mutex_init(&w->lock, NULL);
    (void)pthread_cond_init(&w->changed, NULL);
}

static void host_waker_destroy(host_waker_t *w) {
    (void)pthread_cond_destroy(&w->changed);
    (void)pthread_mutex_destroy(&w->lock);
}

/* The host's clock: nanoseconds of the clock pthread_cond_timedwait reads. */
static uint64_t host_now(void) {
    struct timespec now;
    (void)clock_gettime(CLOCK_REALTIME, &now);
    return (uint64_t)now.tv_sec * 1000000000u + (uint64_t)now.tv_nsec;
}

/* The check of the count and the park are one step against host_wake, which takes
   the same mutex: a wake after the count changed cannot fall between them. */
static sce_queue_wait_t host_park(void *context, const uint32_t *count, uint32_t seen, uint64_t deadline) {
    host_waker_t *w = (host_waker_t *)context;
    sce_queue_wait_t answer = SCE_QUEUE_WAIT_WOKEN;
    (void)pthread_mutex_lock(&w->lock);
    while (sce_atomic_load_acquire_u32(count) == seen) {
        if (deadline == SCE_QUEUE_NO_DEADLINE) {
            (void)pthread_cond_wait(&w->changed, &w->lock);
        } else {
            struct timespec at;
            at.tv_sec = (time_t)(deadline / 1000000000u);
            at.tv_nsec = (long)(deadline % 1000000000u);
            if (pthread_cond_timedwait(&w->changed, &w->lock, &at) == ETIMEDOUT) {
                answer = SCE_QUEUE_WAIT_TIMED_OUT;
                break;
            }
        }
    }
    (void)pthread_mutex_unlock(&w->lock);
    return answer;
}

static void host_wake(void *context, const uint32_t *count, bool all) {
    host_waker_t *w = (host_waker_t *)context;
    (void)count;
    (void)pthread_mutex_lock(&w->lock);
    if (all) {
        (void)pthread_cond_broadcast(&w->changed);
    } else {
        (void)pthread_cond_signal(&w->changed);
    }
    (void)pthread_mutex_unlock(&w->lock);
}

/* ── A locked ring with a waiting object per side ─────────────────── */

#define CAPACITY 2u

typedef struct shared {
    sce_queue_ring_t state;
    uint64_t slots[CAPACITY];
    host_waker_t arrived_host;
    host_waker_t room_host;
    sce_queue_eventcount_t arrived;
    sce_queue_eventcount_t room;
} shared_t;

static void shared_init(shared_t *q) {
    (void)sce_queue_ring_init(&q->state, CAPACITY, CAPACITY);
    host_waker_init(&q->arrived_host);
    host_waker_init(&q->room_host);
    sce_queue_eventcount_init(&q->arrived, host_park, host_wake, &q->arrived_host);
    sce_queue_eventcount_init(&q->room, host_park, host_wake, &q->room_host);
}

static void shared_destroy(shared_t *q) {
    host_waker_destroy(&q->arrived_host);
    host_waker_destroy(&q->room_host);
}

typedef struct push_try {
    shared_t *q;
    uint64_t value;
} push_try_t;

/* A refused push waits; any other answer ends the wait. */
static bool try_push(void *context) {
    push_try_t *t = (push_try_t *)context;
    uint64_t evicted = 0u;
    return sce_queue_locked_push(&t->q->state, (unsigned char *)t->q->slots, CAPACITY, sizeof(uint64_t),
                                 SCE_QUEUE_ON_FULL_REFUSE, &t->value, &evicted) != SCE_QUEUE_RING_PUSH_FULL;
}

typedef struct pop_try {
    shared_t *q;
    sce_queue_ring_pop_t answer;
    uint64_t value;
} pop_try_t;

/* An empty pop waits; an element or the close ends the wait. */
static bool try_pop(void *context) {
    pop_try_t *t = (pop_try_t *)context;
    t->answer = sce_queue_locked_pop(&t->q->state, (unsigned char *)t->q->slots, CAPACITY, sizeof(uint64_t), &t->value);
    return t->answer != SCE_QUEUE_RING_POP_EMPTY;
}

/* ── Producers and a consumer that wait ───────────────────────────── */

#define PRODUCERS 2u
#define PER_PRODUCER 2000u

typedef struct producer_arg {
    shared_t *q;
    uint32_t index;
} producer_arg_t;

static void *produce(void *arg) {
    producer_arg_t *a = (producer_arg_t *)arg;
    uint32_t i;
    for (i = 0; i < PER_PRODUCER; i++) {
        push_try_t t;
        t.q = a->q;
        t.value = (uint64_t)a->index * PER_PRODUCER + i;
        (void)sce_queue_eventcount_wait_for(&a->q->room, try_push, &t, SCE_QUEUE_NO_DEADLINE);
        sce_queue_eventcount_notify_one(&a->q->arrived);
    }
    return NULL;
}

static unsigned char g_seen[PRODUCERS * PER_PRODUCER];

static void parties_that_keep_the_waiting_order_deliver_every_value(void) {
    shared_t q;
    pthread_t producers[PRODUCERS];
    producer_arg_t args[PRODUCERS];
    uint32_t i;
    uint32_t repeated = 0u;
    uint32_t missing = 0u;
    shared_init(&q);
    for (i = 0; i < PRODUCERS; i++) {
        args[i].q = &q;
        args[i].index = i;
        CHECK(pthread_create(&producers[i], NULL, produce, &args[i]) == 0, "producer %u starts", (unsigned)i);
    }
    for (i = 0; i < PRODUCERS * PER_PRODUCER; i++) {
        pop_try_t t;
        t.q = &q;
        t.value = 0u;
        (void)sce_queue_eventcount_wait_for(&q.arrived, try_pop, &t, SCE_QUEUE_NO_DEADLINE);
        CHECK(t.answer == SCE_QUEUE_RING_POP_POPPED, "an open queue's wait ends with an element");
        if (t.value < PRODUCERS * PER_PRODUCER) {
            g_seen[t.value]++;
        }
        sce_queue_eventcount_notify_one(&q.room);
    }
    for (i = 0; i < PRODUCERS; i++) {
        (void)pthread_join(producers[i], NULL);
    }
    for (i = 0; i < PRODUCERS * PER_PRODUCER; i++) {
        if (g_seen[i] > 1u) {
            repeated++;
        } else if (g_seen[i] == 0u) {
            missing++;
        }
    }
    CHECK(repeated == 0u && missing == 0u, "every value is popped once: %u repeated, %u missing", (unsigned)repeated,
          (unsigned)missing);
    shared_destroy(&q);
}

/* ── A close wakes every waiter ───────────────────────────────────── */

#define WAITERS 3u

static void *wait_for_close(void *arg) {
    pop_try_t *t = (pop_try_t *)arg;
    (void)sce_queue_eventcount_wait_for(&t->q->arrived, try_pop, t, SCE_QUEUE_NO_DEADLINE);
    return NULL;
}

static void a_close_wakes_every_consumer_that_waits(void) {
    shared_t q;
    pthread_t waiters[WAITERS];
    pop_try_t tries[WAITERS];
    uint32_t i;
    shared_init(&q);
    for (i = 0; i < WAITERS; i++) {
        tries[i].q = &q;
        tries[i].answer = SCE_QUEUE_RING_POP_EMPTY;
        tries[i].value = 0u;
        CHECK(pthread_create(&waiters[i], NULL, wait_for_close, &tries[i]) == 0, "waiter %u starts", (unsigned)i);
    }
    sce_queue_locked_close(&q.state);
    sce_queue_eventcount_notify_all(&q.arrived);
    for (i = 0; i < WAITERS; i++) {
        (void)pthread_join(waiters[i], NULL);
        CHECK(tries[i].answer == SCE_QUEUE_RING_POP_CLOSED, "waiter %u's wait ends at the close", (unsigned)i);
    }
    shared_destroy(&q);
}

/* ── A deadline ───────────────────────────────────────────────────── */

static void a_wait_with_a_deadline_ends_when_nothing_arrives(void) {
    shared_t q;
    pop_try_t t;
    push_try_t five;
    uint64_t deadline;
    shared_init(&q);
    t.q = &q;
    t.value = 0u;
    deadline = host_now() + 20000000u;
    CHECK(!sce_queue_eventcount_wait_for(&q.arrived, try_pop, &t, deadline),
          "a wait on a queue that never answers ends at its deadline");
    CHECK(host_now() >= deadline, "a wait that timed out lasted until its deadline");
    CHECK(q.arrived.waiters == 0u, "a wait that timed out withdrew its registration");
    five.q = &q;
    five.value = 5u;
    CHECK(try_push(&five), "an empty queue takes a push");
    CHECK(sce_queue_eventcount_wait_for(&q.arrived, try_pop, &t, deadline),
          "a queue that answers ends the wait whatever the deadline");
    CHECK(t.answer == SCE_QUEUE_RING_POP_POPPED && t.value == 5u, "the wait was handed the element");
    shared_destroy(&q);
}

/* ── Nobody waiting ───────────────────────────────────────────────── */

static unsigned g_wakes = 0;

static void counting_wake(void *context, const uint32_t *count, bool all) {
    (void)context;
    (void)count;
    (void)all;
    g_wakes++;
}

static void a_notification_with_nobody_waiting_wakes_nobody(void) {
    sce_queue_eventcount_t ec;
    uint32_t key;
    sce_queue_eventcount_init(&ec, host_park, counting_wake, NULL);
    sce_queue_eventcount_notify_one(&ec);
    sce_queue_eventcount_notify_all(&ec);
    CHECK(g_wakes == 0u && ec.count == 0u, "nobody registered, so nothing changed and nobody was woken");
    key = sce_queue_eventcount_prepare(&ec);
    sce_queue_eventcount_notify_one(&ec);
    CHECK(g_wakes == 1u && ec.count != key, "a registered waiter's count changed and the host was asked to wake");
    CHECK(sce_queue_eventcount_wait(&ec, key, SCE_QUEUE_NO_DEADLINE) == SCE_QUEUE_WAIT_WOKEN,
          "a wait whose count already changed returns at once");
    CHECK(ec.waiters == 0u, "the wait ended its registration");
}

int main(void) {
    parties_that_keep_the_waiting_order_deliver_every_value();
    a_close_wakes_every_consumer_that_waits();
    a_wait_with_a_deadline_ends_when_nothing_arrives();
    a_notification_with_nobody_waiting_wakes_nobody();
    (void)printf("queue waiting order (C11): %u check(s), %u failure(s)\n", g_checks, g_failures);
    return g_failures == 0u ? 0 : 1;
}
