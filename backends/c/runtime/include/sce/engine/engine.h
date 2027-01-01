/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file engine.h
 * @brief The one engine every C11 machine of a program runs on (docs/adr/0224)
 *
 * Appendix D's procedures, compiled once in the library `sce_c_engine`
 * (backends/c/runtime/engine) and read over a machine's tables
 * (`sce/engine/tables.h`): selectTransitions, the microstep's exitStates,
 * executeTransitionContent and enterStates, the entry into the initial
 * configuration, exitInterpreter and isInFinalState. The C twin of the Rust
 * runtime's `helpers::microstep` (docs/adr/0064, 0068, 0074, 0125, 0127,
 * 0135), procedure for procedure.
 *
 * What a machine is beyond its tables reaches the engine as a
 * `sce_behaviour_t`: its run store, the configuration and the histories'
 * records, which the procedures read and write themselves since they are
 * numbers and the same for every machine; and a table of hooks the
 * procedures call for what is the machine's own: a guard, a state's onentry
 * and onexit, a transition's content, a history's default content.
 *
 * Every set is a run of 32-bit words over the state ids, and every buffer is
 * the caller's (`sce_workspace_t`), sized by the generator from the
 * document (`MicrostepBounds`), so the engine allocates nothing, holds no
 * state of its own and keeps its stack bounded: Appendix D's recursions are
 * walked over an explicit stack of `sce_walk_step_t`. A buffer a call
 * outgrows is a fault of the generator and stops the program
 * (`SCE_UNREACHED`).
 *
 * Freestanding and allocation-free (docs/adr/0110).
 */

#ifndef SCE_ENGINE_ENGINE_H
#define SCE_ENGINE_ENGINE_H

#include <sce/engine/tables.h>

#ifdef __cplusplus
#include <cstdint>
#else
#include <stdbool.h>
#include <stdint.h>
#endif

SCE_ENGINE_BEGIN

/** One word of a set of states: bit `id % 32` of word `id / 32` holds the state `id`. */
typedef uint32_t sce_state_word_t;

/** The words a set of `states` states takes. */
#ifdef __cplusplus
template <typename Count> constexpr uint32_t sce_state_words(Count states) {
    return (sce_u32(states) + 31u) / 32u;
}
#else
static inline uint32_t sce_state_words(uint32_t states) {
    return (states + 31u) / 32u;
}
#endif

/** How many sets of states a call's workspace holds: the most one procedure has in use at once. */
#define SCE_ENGINE_STATE_SETS 3u

/**
 * A machine's configuration and the records of its histories, which the
 * procedures read and write themselves.
 *
 * `configuration` is `words` words. `records` holds `words` words for
 * each `<history>`, by its id, and `recorded` one flag for each, which
 * says whether its parent was ever exited; both NULL for a document with no
 * `<history>`.
 */
typedef struct sce_run_store {
    sce_state_word_t *configuration;
    sce_state_word_t *records;
    bool *recorded;
    uint16_t words;
} sce_run_store_t;

/**
 * What the procedures ask of a machine, each hook handed the machine's
 * `machine` pointer back.
 */
typedef struct sce_behaviour_ops {
    /**
     * The state's first transition, in document order, that the event enables
     * and whose guard holds, or `SCE_ENGINE_ABSENT`. Asked only by tables
     * that carry no selection rows (`sce_document_tables_t::selection`),
     * which a generated machine's always do; NULL for such a machine.
     */
    sce_transition_id_t (*first_enabled_transition)(void *machine, sce_state_id_t state, sce_event_id_t event);
    /**
     * Whether the guard of a written transition the event being selected for
     * enables holds; asked in the order the state's transitions are written,
     * until one holds (docs/adr/0127), so a guard runs exactly where the
     * appendix's selection runs it. NULL: every guard holds.
     */
    bool (*guard_holds)(void *machine, sce_transition_id_t transition);
    /**
     * Take one selected transition, before any state of the microstep exits:
     * what a branch of a test component removes from the round's snapshot
     * (docs/SCE_TEST_PROFILE.md §4.4, P4 step 1). NULL for a statechart,
     * whose transitions take nothing.
     */
    void (*take_transition)(void *machine, sce_transition_id_t transition);
    /** Run the state's onexit and cancel its invocations; the procedure removes it from the configuration after. */
    void (*exit_state)(void *machine, sce_state_id_t state);
    /** Run one transition's executable content; asked only of a row that has content. */
    void (*execute_transition_content)(void *machine, sce_transition_id_t transition);
    /**
     * The state has been added to the configuration: run its onentry, then its
     * initial transition's content when `is_default_entry`; for a
     * `<final>`, what the appendix does on entering one.
     */
    void (*enter_state)(void *machine, sce_state_id_t state, bool is_default_entry);
    /** Run a `<history>`'s default transition content; NULL for a document with no `<history>`. */
    void (*execute_history_default_content)(void *machine, sce_history_id_t history);
} sce_behaviour_ops_t;

/** A machine as the procedures see it: its hooks, the pointer they are handed, and its run store. */
typedef struct sce_behaviour {
    const sce_behaviour_ops_t *ops;
    void *machine;
    sce_run_store_t store;
} sce_behaviour_t;

/**
 * One step a walk over the document still owes (the Rust runtime's
 * `WalkStep`): what one call of Appendix D's recursion does before and
 * between the calls it makes. `kind` says which step it is, and `a`,
 * `b` and `flags` hold its operands.
 */
typedef struct sce_walk_step_tag {
    uint16_t a;
    uint16_t b;
    uint8_t kind;
    uint8_t flags;
} sce_walk_step_t;

/** A `<history>` whose default content runs once `parent` is entered. */
typedef struct sce_history_default {
    sce_state_id_t parent;
    sce_history_id_t history;
} sce_history_default_t;

/**
 * The buffers one call of the engine works in, the caller's: `sets` is
 * `SCE_ENGINE_STATE_SETS` sets of the store's `words` words, `walk` the
 * slots of the walk stack and `history_defaults` the history default
 * contents one microstep owes, each sized by the document. A call holds
 * nothing in them past its return, so a machine declares them where it calls.
 */
typedef struct sce_workspace {
    sce_state_word_t *sets;
    sce_walk_step_t *walk;
    sce_history_default_t *history_defaults;
    uint16_t walk_capacity;
    uint16_t history_defaults_capacity;
} sce_workspace_t;

/** A list of transitions in a buffer of the caller's: the selection's optimal enabled transition set. */
typedef struct sce_transition_list {
    sce_transition_id_t *items;
    uint16_t count;
    uint16_t capacity;
} sce_transition_list_t;

/** What a microstep or the entry into the initial configuration did. */
typedef struct sce_entered {
    /** How many states the entry set held. */
    uint16_t states;
    /**
     * The atomic state the last targeted transition brought the machine into:
     * its first effective target, then down through the configuration, the
     * first active child of each state in document order.
     * `SCE_ENGINE_ABSENT` when nothing was entered.
     */
    sce_state_id_t current;
    /**
     * The `<final>` child of the `<scxml>` element the set entered, which
     * ends the run, or `SCE_ENGINE_ABSENT`: read from the tables, so a
     * machine's entry hook decides nothing about the run (docs/adr/0123).
     */
    sce_state_id_t ended_in;
} sce_entered_t;

/*
 * The procedures a C machine calls, which the library `sce_c_engine` defines.
 * C++ reads the same procedures in the namespace `SCE::Engine`, inline
 * (sce/engine/procedures.h; docs/adr/0242, the amendment of 2026-12-21), so
 * a C++ unit is given none of these: no C++ name of the engine is a C name of
 * the library, and no call in C++ finds both.
 */
#ifndef __cplusplus

/**
 * Appendix D's selectTransitions, or its selectEventlessTransitions when
 * `event` is the tables' `null_event`, by the walk the tables carry: the
 * optimal enabled transition set, in selection order, in `enabled`.
 */
void sce_engine_select_transitions(const sce_document_tables_t *tables, const sce_behaviour_t *behaviour,
                                   sce_event_id_t event, sce_transition_list_t *enabled,
                                   const sce_workspace_t *workspace);

/**
 * Appendix D's microstep over the transitions a selection enabled: each taken
 * (`take_transition`), then every exit, every transition's content in
 * selection order, every entry.
 */
sce_entered_t sce_engine_microstep(const sce_document_tables_t *tables, const sce_behaviour_t *behaviour,
                                   const sce_transition_id_t *transitions, uint16_t count,
                                   const sce_workspace_t *workspace);

/** The entry into the initial configuration: enterStates of the document's own initial transition alone. */
sce_entered_t sce_engine_enter_initial_configuration(const sce_document_tables_t *tables,
                                                     const sce_behaviour_t *behaviour,
                                                     const sce_workspace_t *workspace);

/**
 * Appendix D's exitInterpreter: every state still in the configuration exited
 * in exit order, each as exitStates exits one. No history is recorded; the
 * configuration it leaves is empty, so a second call exits nothing.
 */
void sce_engine_exit_interpreter(const sce_behaviour_t *behaviour);

/**
 * Appendix D's isInFinalState of `state` over `configuration`: a compound
 * state when one of its `<final>` children is active, a `<parallel>` when
 * every region is; nothing else ever is.
 */
bool sce_engine_is_in_final_state(const sce_document_tables_t *tables, sce_state_id_t state,
                                  const sce_state_word_t *configuration);

#endif /* !__cplusplus */

SCE_ENGINE_END

#endif /* SCE_ENGINE_ENGINE_H */
