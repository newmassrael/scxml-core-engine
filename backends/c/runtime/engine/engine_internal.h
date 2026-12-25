/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * What the engine's C units share and no machine reads (docs/adr/0224): the
 * one body of the procedures (sce/engine/procedures.h), and what the main
 * event loop reads and writes of a machine.
 *
 * Each feature is a unit of its own, reached from a machine only through its
 * tables, its doors or the reader of its events' data: the general walk
 * (general_walk.c), the row walk (row_walk.c), the `<history>` procedures
 * (history.c), the `<parallel>` procedures (parallel.c), isInFinalState,
 * which only a `<parallel>` asks (final_state.c), the polling of delayed
 * sends (tick.c), and the depth a delivery's text nests to (payload_depth.c),
 * over the microstep (microstep.c), the main event loop (main_loop.c) and the
 * reading of cold texts (texts.c), which every machine uses. The units of the
 * procedures each compile one part of the body. A program none of whose
 * machines names one links none of it, since an archive's member is linked
 * only when a symbol of it is referenced. A procedure is defined in a unit
 * every image that links the unit reaches it from, so a unit holds nothing a
 * machine linking it never calls, whether or not the linker collects sections
 * (docs/adr/0224, the amendment of 2026-12-14).
 */

#ifndef SCE_ENGINE_INTERNAL_H
#define SCE_ENGINE_INTERNAL_H

#include <sce/engine/engine.h>
#include <sce/engine/loop.h>
#include <sce/engine/procedures.h>
#include <sce/portability.h>

#include <stdbool.h>
#include <stdint.h>

/* ── What the main event loop reads and writes of a machine ─────────── */

/*
 * The loop (main_loop.c, tick.c) reads a machine's numbers at the offsets its
 * layout names (`sce_loop_layout_t`, sce/engine/loop.h): each is a member of
 * the type the layout says, read and written as that type.
 */

static inline void *sce_loop_member(void *machine, uint32_t offset) {
    return (unsigned char *)machine + offset;
}

static inline bool sce_loop_running(const sce_loop_t *loop, void *machine) {
    return *(const bool *)sce_loop_member(machine, loop->layout->running);
}

static inline bool sce_loop_ended(const sce_loop_t *loop, void *machine) {
    return *(const bool *)sce_loop_member(machine, loop->layout->ended);
}

static inline bool *sce_loop_truncated(const sce_loop_t *loop, void *machine) {
    return (bool *)sce_loop_member(machine, loop->layout->macrostep_truncated);
}

static inline uint32_t *sce_loop_microsteps(const sce_loop_t *loop, void *machine) {
    return (uint32_t *)sce_loop_member(machine, loop->layout->microsteps_taken);
}

static inline uint16_t sce_loop_internal_pending(const sce_loop_t *loop, void *machine) {
    return *(const uint16_t *)sce_loop_member(machine, loop->layout->internal_pending);
}

static inline uint16_t sce_loop_external_pending(const sce_loop_t *loop, void *machine) {
    return *(const uint16_t *)sce_loop_member(machine, loop->layout->external_pending);
}

/** A run that ended tells its host's completion callback, when it has one. */
void sce_loop_tell_completion(const sce_loop_t *loop, void *machine);

#endif /* SCE_ENGINE_INTERNAL_H */
