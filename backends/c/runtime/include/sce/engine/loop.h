/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file loop.h
 * @brief The main event loop every C11 machine of a program runs on (docs/adr/0224)
 *
 * Appendix D's mainEventLoop, with the start and the stop of a run, compiled
 * once in the library `sce_c_engine` (backends/c/runtime/engine/main_loop.c),
 * and the polling of a machine's delayed sends, a unit of its own
 * (engine/tick.c) that only a machine with a scheduler names: the loop's
 * control, its budgets and the order of every step of it are the engine's,
 * and what a machine is beyond them reaches the loop as a `sce_loop_t`.
 *
 * That is two things. A table of hooks (`sce_loop_ops_t`) for what is the
 * machine's own: taking the oldest event off one of its queues and making it
 * the event being processed, the selection and the microstep over its walk,
 * what it records of an event a transition did not take, and the doors of its
 * inbox and its invocations. And where the loop finds the numbers it reads
 * and writes itself (`sce_loop_layout_t`): whether the run runs, whether it
 * ended, the budget of the macrostep in progress, how many events each queue
 * holds, the external budget the host chose, the configuration word and the
 * host's completion callback, each an offset into the machine (`offsetof`).
 * A machine's loop is therefore constant data, and the loop's one body reads
 * every machine through it.
 *
 * The queues stay the machine's: their storage is sized by the document
 * (docs/adr/0076, 0132) and an entry is the machine's own type, so the loop
 * asks the machine to take an event off one and reads only how many each
 * holds. An event reaches the loop as its enumerator's value: every machine
 * numbers its events from one, and the null event that selects eventless
 * transitions is zero (`SCE_LOOP_NO_EVENT`).
 *
 * Freestanding and allocation-free (docs/adr/0110): the loop holds no state of
 * its own, and nothing of it is a build flag.
 */

#ifndef SCE_ENGINE_LOOP_H
#define SCE_ENGINE_LOOP_H

#include <sce/engine/engine.h>

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** The event a step is asked with when it selects eventless transitions. */
#define SCE_LOOP_NO_EVENT 0u

/** What became of the oldest event of a queue a machine was asked to take. */
typedef enum sce_loop_take {
    /** The queue held nothing. */
    SCE_LOOP_TAKE_EMPTY = 0,
    /** An event was taken and dropped before a macrostep began with it: a cancelled invocation's late reply. */
    SCE_LOOP_TAKE_DROPPED,
    /** An event was taken and settled where it was taken: a delivery its door refused, counted there. */
    SCE_LOOP_TAKE_SETTLED,
    /** An event was taken by a run that is in a final state: nothing is selected for it. */
    SCE_LOOP_TAKE_ENDED,
    /** An event was taken and is the event being processed: the loop selects for it. */
    SCE_LOOP_TAKE_EVENT
} sce_loop_take_t;

/** What a step did. */
typedef enum sce_loop_step {
    /** No transition was enabled. */
    SCE_LOOP_STEP_NONE = 0,
    /** The enabled transitions were taken as one microstep. */
    SCE_LOOP_STEP_TAKEN,
    /** Transitions were enabled, and refused at the macrostep's budget; the machine recorded the cut. */
    SCE_LOOP_STEP_REFUSED
} sce_loop_step_t;

/** The host's callback a run that ended tells, and the pointer it is handed. */
typedef void (*sce_loop_completion_fn)(void *user_data);

/**
 * What the loop asks of a machine, each hook handed the machine pointer back.
 * A hook named "NULL for none" may be NULL; every other is required.
 */
typedef struct sce_loop_ops {
    /**
     * Select the transitions `event` enables (`SCE_LOOP_NO_EVENT`: the
     * eventless ones) over the machine's walk, and take them as one microstep.
     * Asked with `may_take` false when the macrostep's budget is spent: a
     * selection is then refused, and the machine records the macrostep as cut
     * at the source of the first transition it selected.
     */
    sce_loop_step_t (*step)(void *machine, uint32_t event, bool may_take);
    /** Take the oldest event of the internal queue and make it the event being processed (`*event`). */
    sce_loop_take_t (*take_internal)(void *machine, uint32_t *event);
    /** An event taken off the internal queue was processed; `selected` says whether a microstep took it. NULL for none.
     */
    void (*internal_taken)(void *machine, uint32_t event, bool selected);
    /** The internal queue still held an event when the macrostep's budget was spent: record the cut. */
    void (*internal_refused)(void *machine);
    /** The internal queue emptied. NULL for none. */
    void (*internal_drained)(void *machine);
    /** Take the oldest event of the external queue and make it the event being processed (`*event`). */
    sce_loop_take_t (*take_external)(void *machine, uint32_t *event);
    /** An event taken off the external queue was processed; `selected` says whether a microstep took it. */
    void (*external_taken)(void *machine, uint32_t event, bool selected);
    /** The macrostep is complete, before anything else is applied or taken. NULL for none. */
    void (*macrostep_complete)(void *machine);
    /** Between two macrosteps of a run that goes on: what other contexts posted, then the deferred invocations. */
    void (*between_macrosteps)(void *machine);
    /** The loop is over: what other contexts posted is applied, and every external event still queued counted unseen.
     */
    void (*close_run)(void *machine);
    /** Appendix D's exitInterpreter over the machine's walk, and what else ends with the run. */
    void (*exit_run)(void *machine);
    /** A call was handed back at its external budget with an event still queued: record it. */
    void (*event_chain_cut)(void *machine);
    /** What a run restored from a saved state starts before its first macrostep. NULL for none. */
    void (*resume)(void *machine);
    /** Appendix D's interpret: enter the initial configuration over the machine's walk. */
    void (*enter_initial)(void *machine);
    /** Open a turn, the one clock reading a call's executable content shares; whether this call opened it. NULL for
     * none. */
    bool (*begin_turn)(void *machine);
    /** Close the turn `begin_turn` answered `opened` for. NULL exactly when `begin_turn` is. */
    void (*end_turn)(void *machine, bool opened);
} sce_loop_ops_t;

/**
 * Where the loop finds what it reads and writes itself in a machine, each the
 * offset of a member (`offsetof`), and the budgets the machine was compiled
 * with.
 */
typedef struct sce_loop_layout {
    /** `bool`: the run started, and has neither ended nor been stopped. */
    uint32_t running;
    /** `bool`: the run entered a top-level `<final>`. */
    uint32_t ended;
    /** `bool`: the macrostep in progress was cut at its budget. */
    uint32_t macrostep_truncated;
    /** `uint32_t`: the microsteps the macrostep in progress has taken. */
    uint32_t microsteps_taken;
    /** `uint16_t`: the events the internal queue holds. */
    uint32_t internal_pending;
    /** `uint16_t`: the events the external queue holds. */
    uint32_t external_pending;
    /** `uint32_t`: the external events one call may take, as the host chose it; zero for none chosen. */
    uint32_t external_budget;
    /**
     * `sce_state_word_t`: the configuration. One word: a C11 machine holds at most
     * 32 states, which its header asserts.
     */
    uint32_t configuration;
    /** `sce_loop_completion_fn`: the host's completion callback, NULL for none. */
    uint32_t completion;
    /** `void *`: what the completion callback is handed. */
    uint32_t completion_context;
    /** The microsteps one macrostep may take (`SCE_MAX_MACROSTEP_MICROSTEPS` as the machine was compiled). */
    uint32_t microstep_budget;
    /** The external events one call takes while the host chose none (`SCE_MAX_EXTERNAL_EVENTS_PER_CALL`). */
    uint32_t default_external_budget;
} sce_loop_layout_t;

/** A machine as the loop sees it, over one of its walks: its hooks, and where its numbers are. */
typedef struct sce_loop {
    const sce_loop_ops_t *ops;
    const sce_loop_layout_t *layout;
} sce_loop_t;

/**
 * What the scheduler of a machine's delayed sends asks of it (engine/tick.c),
 * each hook handed the machine pointer back.
 */
typedef struct sce_tick_ops {
    /** The clock reading this turn judges every entry against. */
    uint64_t (*now)(void *machine);
    /** Whether the earliest waiting entry is due at `now` exactly. */
    bool (*due_at)(void *machine, uint64_t now);
    /** The entries due at the reading outran the call's budget: record the cut at the earliest. */
    void (*cut)(void *machine);
    /** Take the earliest entry due by `now` into the machine's ready entry; whether there was one. */
    bool (*pop)(void *machine, uint64_t now);
    /** Deliver the ready entry; whether a macrostep is to be run on what it delivered. */
    bool (*deliver)(void *machine);
    /** What the last entry delivered still holds is freed. NULL for none. */
    void (*release)(void *machine);
} sce_tick_ops_t;

/**
 * The external events one call of the loop may take: the host's choice, or
 * the default while it has made none. A fact of the layout alone, so a
 * machine's accessor of it names no hook of its loop.
 */
uint32_t sce_engine_external_budget(const sce_loop_layout_t *layout, const void *machine);

/**
 * Appendix D's mainEventLoop, from where a call finds the machine: complete
 * the macrostep on eventless transitions and internal events, run what lies
 * between two macrosteps, and take one external event at a time until the
 * queue is empty, the budget of the call is spent or the run ended.
 */
void sce_engine_run_main_event_loop(const sce_loop_t *loop, void *machine);

/** One drive of a machine by its host: the loop in a turn, and the completion told of a run that ended. */
void sce_engine_step(const sce_loop_t *loop, void *machine);

/** Appendix D's interpret, once the machine is built: the initial configuration entered and its macrostep completed. */
void sce_engine_start(const sce_loop_t *loop, void *machine);

/** Drive the machine until it ends or a drive changes nothing and leaves both queues empty. */
void sce_engine_run(const sce_loop_t *loop, void *machine);

/** Appendix D's exitInterpreter of a run its host stops; a run that ended was exited already. */
void sce_engine_stop(const sce_loop_t *loop, void *machine);

/**
 * The polling of a machine's delayed sends (engine/tick.c): every entry due
 * at one clock reading delivered one macrostep apart, the entries due at the
 * reading itself held to the call's external budget, then a drive.
 */
void sce_engine_tick(const sce_loop_t *loop, const sce_tick_ops_t *tick, void *machine);

/**
 * What a machine says, once, when its host moves a clock it does not own
 * (`_advance_time_us` on a machine not started on `sce_clock_manual`): the
 * text of the warning, whose label is the door the host called. Beside the
 * polling, since only a machine that polls has the door.
 */
extern const char sce_engine_unowned_clock_warning[];

#ifdef __cplusplus
}
#endif

#endif /* SCE_ENGINE_LOOP_H */
