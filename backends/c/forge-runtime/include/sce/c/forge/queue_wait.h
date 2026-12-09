/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge -- the waiting order (ADR 0157, D3 "Waiting") for C11: how a context
 * that waits for a queue is paired with a queue that never waits, so that no
 * wake-up is lost.
 *
 * No queue operation waits. A consumer that waits for an element, or a producer
 * that waits for room, pairs the queue with a waiting object per side, an
 * eventcount (Reed and Kanodia 1979), by one order:
 *
 *   1. The waiter registers and reads the count, then a full fence
 *      (`sce_queue_eventcount_prepare`).
 *   2. It tries the queue again; if the queue answers, it withdraws
 *      (`sce_queue_eventcount_cancel`) and returns the answer.
 *   3. Otherwise it waits while the count is still the one it read
 *      (`sce_queue_eventcount_wait`), with a deadline, and on waking goes back
 *      to its try.
 *
 * `sce_queue_eventcount_wait_for` is the three steps around a try the host gives.
 *
 * The other side, after an operation that can end a wait, notifies: a full fence,
 * and then, only when a waiter is registered, a change of the count and a call of
 * the host's wake. The consumers' object is notified with
 * `sce_queue_eventcount_notify_one` after a push that answered pushed or evicted,
 * the producers' after a pop that answered popped, and both with
 * `sce_queue_eventcount_notify_all` after a close.
 *
 * The runtime has no threads and no clock, so the parking is the host's, as the
 * inbox's waker is (sce/inbox.h): the host installs a park and a wake. Its park
 * parks the calling context while the count still equals the value it is given,
 * checking that and parking as one step against its wake (a futex's wait, or a
 * check and a condition wait under the mutex its wake takes), and returns on a
 * wake or when the deadline, in the host's own clock, has passed. Its wake wakes
 * one parked context, or every one.
 *
 * No wake-up is lost: the waiter writes its registration and then reads the queue,
 * the notifier writes the queue and then reads the registrations, with a full fence
 * between each write and the read after it, so at least one of them sees the
 * other's write. The count closes the remaining gap, a notification between the
 * waiter's second try and its park: the count changed, so the park returns at once.
 * What it costs a notifier when nobody waits is a fence and one load.
 *
 * The count and the registrations are words of the `sce_atomic_*` family
 * (sce/c/forge/atomics.h), which a target without a read-modify-write instruction
 * implements in an interrupt-masked section.
 */

#ifndef SCE_C_FORGE_QUEUE_WAIT_H
#define SCE_C_FORGE_QUEUE_WAIT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/c/forge/atomics.h>

#ifdef __cplusplus
extern "C" {
#endif

/* How a park or a wait ended. */
typedef enum sce_queue_wait_e { SCE_QUEUE_WAIT_WOKEN = 0, SCE_QUEUE_WAIT_TIMED_OUT = 1 } sce_queue_wait_t;

/* The deadline of a wait that has none. */
#define SCE_QUEUE_NO_DEADLINE UINT64_MAX

/* The host's park: park the calling context while `*count == seen`, the check and
   the park one step against the wake, until a wake or until `deadline` in the
   host's clock (SCE_QUEUE_NO_DEADLINE: none) has passed. */
typedef sce_queue_wait_t (*sce_queue_park_fn)(void *context, const uint32_t *count, uint32_t seen, uint64_t deadline);

/* The host's wake: wake one context parked on `count`, or every one. */
typedef void (*sce_queue_wake_fn)(void *context, const uint32_t *count, bool all);

/* One side's waiting object. Every field is the runtime's but the host's pair. */
typedef struct sce_queue_eventcount_s {
    uint32_t count;
    uint32_t waiters;
    sce_queue_park_fn park;
    sce_queue_wake_fn wake;
    void *context;
} sce_queue_eventcount_t;

/* A waiting object nobody waits on, parking and waking through the host's pair.
   The owner's, before the queue is handed to another context. */
static inline void sce_queue_eventcount_init(sce_queue_eventcount_t *ec, sce_queue_park_fn park, sce_queue_wake_fn wake,
                                             void *context) {
    ec->count = 0u;
    ec->waiters = 0u;
    ec->park = park;
    ec->wake = wake;
    ec->context = context;
}

/* Step 1: register and read the count, then a full fence, so that the try after
   it reads the queue after the registration is visible to a notifier. Answers the
   count read, which the wait is given. */
static inline uint32_t sce_queue_eventcount_prepare(sce_queue_eventcount_t *ec) {
    uint32_t key;
    (void)sce_atomic_fetch_add_acq_rel_u32(&ec->waiters, 1u);
    key = sce_atomic_load_acquire_u32(&ec->count);
    sce_atomic_fence_seq_cst();
    return key;
}

/* Step 2's way out: the try answered, so the registration is withdrawn. */
static inline void sce_queue_eventcount_cancel(sce_queue_eventcount_t *ec) {
    (void)sce_atomic_fetch_sub_acq_rel_u32(&ec->waiters, 1u);
}

/* Step 3: park while the count is `key`, then end the registration. Answers
   SCE_QUEUE_WAIT_TIMED_OUT when the deadline passed with the count unchanged. */
static inline sce_queue_wait_t sce_queue_eventcount_wait(sce_queue_eventcount_t *ec, uint32_t key, uint64_t deadline) {
    sce_queue_wait_t answer = SCE_QUEUE_WAIT_WOKEN;
    while (sce_atomic_load_acquire_u32(&ec->count) == key) {
        if (ec->park(ec->context, &ec->count, key, deadline) == SCE_QUEUE_WAIT_TIMED_OUT) {
            answer = SCE_QUEUE_WAIT_TIMED_OUT;
            break;
        }
    }
    (void)sce_atomic_fetch_sub_acq_rel_u32(&ec->waiters, 1u);
    return answer;
}

/* The notifier's half: a full fence after the queue's write, then, when a waiter is
   registered, a change of the count before the host's wake. Answers whether there
   is anyone to wake. */
static inline bool sce_queue_eventcount_announce_(sce_queue_eventcount_t *ec) {
    sce_atomic_fence_seq_cst();
    if (sce_atomic_load_relaxed_u32(&ec->waiters) == 0u) {
        return false;
    }
    (void)sce_atomic_fetch_add_acq_rel_u32(&ec->count, 1u);
    return true;
}

/* Wake one waiter, after an operation that can end one wait. */
static inline void sce_queue_eventcount_notify_one(sce_queue_eventcount_t *ec) {
    if (sce_queue_eventcount_announce_(ec)) {
        ec->wake(ec->context, &ec->count, false);
    }
}

/* Wake every waiter, after a close. */
static inline void sce_queue_eventcount_notify_all(sce_queue_eventcount_t *ec) {
    if (sce_queue_eventcount_announce_(ec)) {
        ec->wake(ec->context, &ec->count, true);
    }
}

/* A try of the queue: true when the queue answered (with an element, with room or
   with its close), false when the context has to wait. */
typedef bool (*sce_queue_attempt_fn)(void *context);

/* The three steps around `attempt`: true once a try answered, false when the
   deadline passed first. The second try, after the registration, is what no
   wake-up being lost rests on: a notification that came between the first try and
   the registration found nobody to wake, and only the second try sees its push. */
static inline bool sce_queue_eventcount_wait_for(sce_queue_eventcount_t *ec, sce_queue_attempt_fn attempt,
                                                 void *context, uint64_t deadline) {
    for (;;) {
        uint32_t key;
        if (attempt(context)) {
            return true;
        }
        key = sce_queue_eventcount_prepare(ec);
        if (attempt(context)) {
            sce_queue_eventcount_cancel(ec);
            return true;
        }
        if (sce_queue_eventcount_wait(ec, key, deadline) == SCE_QUEUE_WAIT_TIMED_OUT) {
            return false;
        }
    }
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_C_FORGE_QUEUE_WAIT_H */
