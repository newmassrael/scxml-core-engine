/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file compiled.h
 * @brief The run a machine printed as its own transitions keeps (docs/adr/0168)
 *
 * A document of the compiled class is printed twice: over its tables, the
 * general interpreter each `<machine>_sm.c` carries, and as its own
 * transitions, a function per effect the plan of its effects names, which
 * keeps no configuration, no queue and no table. What the printed body keeps
 * of its run is this record: the atomic state it is in, whether it runs, the
 * top-level `<final>` it ended in, and the counts the tables' machine keeps of
 * the external events it discarded and of those it never looked at, each with
 * the event it counted last. Every function here is one step of that
 * bookkeeping, named for the step of the interpreter it stands for, so the two
 * forms count alike by construction.
 *
 * States and events are held as their enumerators' values: one record serves
 * every machine, and the machine's own readers hand them back in its types.
 * A host names neither form directly: `<machine>_machine_t` and its functions
 * are the one it builds against, and `<MACHINE>_FORM` says which form they are
 * (docs/adr/0159, decision 4). Header-only and allocation-free.
 */

#ifndef SCE_COMPILED_H
#define SCE_COMPILED_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Which form a machine's alias names: its tables, or its own transitions.
 * `<MACHINE>_FORM` is one of these for every generated machine; the document's
 * class decides it, and no build option does (docs/adr/0168, decision 1).
 */
typedef enum {
    SCE_MACHINE_FORM_TABLES = 0, /**< the interpreter over the machine's tables */
    SCE_MACHINE_FORM_COMPILED    /**< the machine's own transitions */
} sce_machine_form_t;

/**
 * What a machine printed as its own transitions keeps of its run.
 *
 * Zero is a run that has not started: not running, nothing ended, nothing
 * counted. Its members are read by the machine's own functions; a host reads
 * them through those.
 */
typedef struct sce_compiled_run {
    /** The atomic state the run is in, while it runs: the state enumerator's value. */
    uint32_t current;
    /** Whether the run has started and has neither ended nor been stopped. */
    bool running;
    /** Whether the run entered a top-level `<final>`, and which. */
    bool has_terminal_state;
    uint32_t terminal_state;
    /** External events taken while running that no transition took, and the last of them. */
    uint32_t discarded_external_events;
    bool has_discarded_event;
    uint32_t last_discarded_event;
    /** External events handed to a run that was not running, and the last of them. */
    uint32_t unseen_external_events;
    bool has_unseen_event;
    uint32_t last_unseen_event;
} sce_compiled_run_t;

/**
 * @brief Start `run`: running, nothing ended and nothing counted
 *
 * The record a start makes before the initial configuration is entered, as
 * the tables' machine clears its own before it enters it.
 */
static inline void sce_compiled_run_start(sce_compiled_run_t *run) {
    run->current = 0u;
    run->running = true;
    run->has_terminal_state = false;
    run->terminal_state = 0u;
    run->discarded_external_events = 0u;
    run->has_discarded_event = false;
    run->last_discarded_event = 0u;
    run->unseen_external_events = 0u;
    run->has_unseen_event = false;
    run->last_unseen_event = 0u;
}

/** @brief The run's atomic state is `state` once an effect has entered it. */
static inline void sce_compiled_run_enter(sce_compiled_run_t *run, uint32_t state) {
    run->current = state;
}

/**
 * @brief The run entered the top-level `<final>` `state`, which ends it
 *
 * Recorded as the tables' machine records its terminal state: a fact the run
 * keeps after it is exited.
 */
static inline void sce_compiled_run_end_in(sce_compiled_run_t *run, uint32_t state) {
    run->terminal_state = state;
    run->has_terminal_state = true;
}

/**
 * @brief The run is exited: it ended, or its host stopped it
 *
 * Its states were exited before this, by the machine's own exit functions;
 * the run takes no event after it.
 */
static inline void sce_compiled_run_exit(sce_compiled_run_t *run) {
    run->running = false;
}

/**
 * @brief `event` was taken while the run was running and no transition took it
 *
 * The discard the tables' machine counts of an external event that selected
 * nothing.
 */
static inline void sce_compiled_run_discard(sce_compiled_run_t *run, uint32_t event) {
    run->discarded_external_events++;
    run->last_discarded_event = event;
    run->has_discarded_event = true;
}

/**
 * @brief `event` was handed to a run that was not running
 *
 * The event the tables' machine counts as unseen: its main event loop had
 * ended, so it was never looked at.
 */
static inline void sce_compiled_run_refuse(sce_compiled_run_t *run, uint32_t event) {
    run->unseen_external_events++;
    run->last_unseen_event = event;
    run->has_unseen_event = true;
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_COMPILED_H */
