/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * SCE Forge -- the locked ring (ADR 0157, D3) for C11: the table of
 * sce/c/forge/queue_ring.h, every operation but the drain inside the deployment's
 * critical section.
 *
 * The section is the deployment's `_sce_critical_enter` and `_sce_critical_exit`,
 * the seams ADR 0111 D4 declares for a `shared` pool: a mutex on a hosted
 * deployment, interrupts masked on a single core. The deployment defines them, and
 * this header, which only a generated locked ring includes, declares them. A
 * target with no read-modify-write atomic takes the interrupt-masked section
 * instead (`sce_queue_locked_irq_*`, sce/c/forge/queue_irq.h), the RFC's rule for
 * every row there.
 *
 * Nothing but the table runs inside the section: a copy of one element and a few
 * words, and no caller code. A read of the loss count takes the section like any
 * other operation, so the count is linearizable with the pushes that change it.
 * Progress is `blocking` on both sides: a holder stopped inside the section stops
 * the others, so where the section is a mutex no side may be an interrupt handler.
 */

#ifndef SCE_C_FORGE_QUEUE_LOCKED_H
#define SCE_C_FORGE_QUEUE_LOCKED_H

#include <stddef.h>
#include <stdint.h>

#include <sce/c/forge/queue_ring.h>

#ifdef __cplusplus
extern "C" {
#endif

extern void _sce_critical_enter(void);
extern void _sce_critical_exit(void);

/* `sce_queue_ring_push` inside the section. */
static inline sce_queue_ring_push_t sce_queue_locked_push(sce_queue_ring_t *q, unsigned char *slots,
                                                          uint32_t slot_count, size_t element_size,
                                                          sce_queue_on_full_t on_full, const void *value,
                                                          void *evicted) {
    sce_queue_ring_push_t answer;
    _sce_critical_enter();
    answer = sce_queue_ring_push(q, slots, slot_count, element_size, on_full, value, evicted);
    _sce_critical_exit();
    return answer;
}

/* `sce_queue_ring_pop` inside the section. */
static inline sce_queue_ring_pop_t sce_queue_locked_pop(sce_queue_ring_t *q, unsigned char *slots, uint32_t slot_count,
                                                        size_t element_size, void *out) {
    sce_queue_ring_pop_t answer;
    _sce_critical_enter();
    answer = sce_queue_ring_pop(q, slots, slot_count, element_size, out);
    _sce_critical_exit();
    return answer;
}

/* `sce_queue_ring_close` inside the section. */
static inline void sce_queue_locked_close(sce_queue_ring_t *q) {
    _sce_critical_enter();
    sce_queue_ring_close(q);
    _sce_critical_exit();
}

/* `sce_queue_ring_lost` inside the section. */
static inline uint64_t sce_queue_locked_lost(sce_queue_ring_t *q) {
    uint64_t lost;
    _sce_critical_enter();
    lost = sce_queue_ring_lost(q);
    _sce_critical_exit();
    return lost;
}

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_QUEUE_LOCKED_H */
