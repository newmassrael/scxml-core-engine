/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * What the simulation host (sce/sim.h) does with a generated C11 machine, for
 * one machine type, written once here rather than by every program that runs
 * one. After the machine's generated header, in one translation unit of the
 * program:
 *
 *     #include "sim_door_sm.h"
 *     #include <sce/sim_machine.h>
 *     SCE_SIM_MACHINE_TIMED(sim_door)
 *
 * defines `sim_door_sim_ops`, the operations `sce_sim_add_machine` takes, and the
 * machine type's inbox port, `sim_door_external_enqueue`, which tells the host
 * what enters the machine's external queue during its step (docs/adr/0147, D3).
 * So the machine is built with `SCE_INBOX_PORT=1` and an inbox
 * (`SCE_MAX_INBOX`), and no other definition of its port is linked.
 *
 * `SCE_SIM_MACHINE_TIMED` is for a machine that schedules (it has `_tick`), whose
 * step is one `_tick`; `SCE_SIM_MACHINE_UNTIMED` for one that does not, whose
 * step is one `_step` (docs/SCE_SIM_HOST.md section 2.1). The generator says
 * which: a machine that schedules declares `_time_until_next_scheduled_ms`.
 */
#ifndef SCE_SIM_MACHINE_H
#define SCE_SIM_MACHINE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/sim.h"

/* The operations every machine type shares. */
#define SCE_SIM_MACHINE_COMMON_(prefix)                                                                                \
    static bool prefix##_sim_hold_to_one_event_(void *machine) {                                                       \
        return prefix##_set_max_external_events_per_call((prefix##_t *)machine, 1u);                                   \
    }                                                                                                                  \
    static bool prefix##_sim_queued_(const void *machine) {                                                            \
        const prefix##_t *sm = (const prefix##_t *)machine;                                                            \
        return sm->external_queue.count != 0u || sm->internal_queue.count != 0u;                                       \
    }                                                                                                                  \
    static bool prefix##_sim_post_(void *machine, const void *input) {                                                 \
        return prefix##_inbox_post((prefix##_t *)machine, (const prefix##_inbox_input_t *)input);                      \
    }                                                                                                                  \
    static void prefix##_sim_count_refusal_(void *machine) {                                                           \
        sce_inbox_count_refusal(&((prefix##_t *)machine)->inbox);                                                      \
    }                                                                                                                  \
    static bool prefix##_sim_ended_(const void *machine) {                                                             \
        const prefix##_t *sm = (const prefix##_t *)machine;                                                            \
        return !sm->is_running || prefix##_is_in_final_state(sm);                                                      \
    }                                                                                                                  \
    void prefix##_external_enqueue(const prefix##_t *sm, const prefix##_event_with_meta_t *evt, bool posted,           \
                                   bool entered) {                                                                     \
        (void)evt;                                                                                                     \
        sce_sim_tell_enqueue((const void *)sm, posted, entered);                                                       \
    }

/* A machine that schedules: its step is one `_tick`. */
#define SCE_SIM_MACHINE_TIMED(prefix)                                                                                  \
    SCE_SIM_MACHINE_COMMON_(prefix)                                                                                    \
    static void prefix##_sim_drive_(void *machine) {                                                                   \
        prefix##_tick((prefix##_t *)machine);                                                                          \
    }                                                                                                                  \
    static int64_t prefix##_sim_until_due_ms_(const void *machine) {                                                   \
        return prefix##_time_until_next_scheduled_ms((const prefix##_t *)machine);                                     \
    }                                                                                                                  \
    static const sce_sim_machine_ops_t prefix##_sim_ops = {prefix##_sim_hold_to_one_event_,                            \
                                                           prefix##_sim_drive_,                                        \
                                                           prefix##_sim_queued_,                                       \
                                                           prefix##_sim_until_due_ms_,                                 \
                                                           prefix##_sim_post_,                                         \
                                                           prefix##_sim_count_refusal_,                                \
                                                           prefix##_sim_ended_};

/* A machine that schedules nothing: its step is one `_step`. */
#define SCE_SIM_MACHINE_UNTIMED(prefix)                                                                                \
    SCE_SIM_MACHINE_COMMON_(prefix)                                                                                    \
    static void prefix##_sim_drive_(void *machine) {                                                                   \
        prefix##_step((prefix##_t *)machine);                                                                          \
    }                                                                                                                  \
    static const sce_sim_machine_ops_t prefix##_sim_ops = {                                                            \
        prefix##_sim_hold_to_one_event_, prefix##_sim_drive_, prefix##_sim_queued_, NULL, prefix##_sim_post_,          \
        prefix##_sim_count_refusal_,     prefix##_sim_ended_};

#endif /* SCE_SIM_MACHINE_H */
