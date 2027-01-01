/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file procedures_shared.h
 * @brief What the parts of the engine's one body share, and the dialect they
 *        are written in (docs/adr/0224; docs/adr/0242, the amendment of
 *        2026-12-21)
 *
 * Appendix D over a document's tables is written once, in this header and
 * the parts `sce/engine/procedures_*.h`: the microstep, the general walk, the
 * row walk, the `<history>` and `<parallel>` procedures and isInFinalState.
 * Two languages compile it:
 *
 * - C, in the library `sce_c_engine`: each part is compiled once, in a unit
 *   of its own, under `backends/c/runtime/engine`, so an image links only the units its tables
 *   name (docs/adr/0224, the amendment of 2026-12-14), and the procedures a
 *   machine calls are those `sce/engine/engine.h` declares.
 * - C++, as a header: a unit that includes `sce/engine/procedures.h` reads
 *   every part, in the namespace `SCE::Engine` and each procedure `inline`, so a C++
 *   machine links no C library and a program that holds machines of both
 *   languages meets no name twice.
 *
 * Where the two languages spell a construct apart, the body names a macro
 * without arguments or a conversion function (`sce/engine/tables.h`) that
 * spells it for the language compiling it. The C++ reading holds the rule set
 * of docs/adr/0236 (D1), which the amendment of 2027-01-01 says for a header
 * that is also C11.
 *
 * This header holds what the parts share and no machine reads: the
 * procedure tables a document's tables name, the sets of states, the walk
 * stack, and the procedures one part calls of another.
 */

#ifndef SCE_ENGINE_PROCEDURES_SHARED_H
#define SCE_ENGINE_PROCEDURES_SHARED_H

#include <sce/engine/engine.h>
#include <sce/engine/tables.h>

#ifndef __cplusplus
#include <sce/portability.h>

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#endif

/* ── The dialect ──────────────────────────────────────────────────── */

/*
 * SCE_ENGINE_BEGIN, SCE_ENGINE_END, SCE_ENGINE_HELPER and SCE_ENGINE_NULL are
 * `sce/engine/tables.h`'s.
 *
 * SCE_ENGINE_PROC marks a procedure more than one part calls, or a machine
 * does: in C one of the library, defined in the unit of its part; in C++
 * `inline`. SCE_ENGINE_LOCAL marks a procedure of one part: in C local to
 * its unit; in C++ `inline`. SCE_ENGINE_TABLE marks a table of procedures: a
 * constant of the library in C, an `inline constexpr` one in C++.
 * SCE_ENGINE_NORETURN marks a procedure that never returns.
 */
#ifdef __cplusplus
#define SCE_ENGINE_PROC inline
#define SCE_ENGINE_LOCAL inline
#define SCE_ENGINE_TABLE inline constexpr
#define SCE_ENGINE_NORETURN [[noreturn]]
#else
#define SCE_ENGINE_PROC
#define SCE_ENGINE_LOCAL static
#define SCE_ENGINE_TABLE const
#define SCE_ENGINE_NORETURN _Noreturn
#endif

SCE_ENGINE_BEGIN

/* ── The procedures a document's tables name ─────────────────────── */

/** Appendix D's selectTransitions, or selectEventlessTransitions for the null event, as a walk makes it. */
typedef void (*sce_select_transitions_fn)(const sce_document_tables_t *tables, const sce_behaviour_t *behaviour,
                                          sce_event_id_t event, sce_transition_list_t *enabled,
                                          const sce_workspace_t *workspace);
/** Appendix D's exitStates over a microstep's transitions, as a walk forms it. */
typedef void (*sce_exit_states_fn)(const sce_document_tables_t *tables, const sce_behaviour_t *behaviour,
                                   const sce_transition_id_t *transitions, uint16_t count,
                                   const sce_workspace_t *workspace);
/** Appendix D's enterStates over a microstep's transitions, as a walk forms it. */
typedef sce_entered_t (*sce_enter_states_fn)(const sce_document_tables_t *tables, const sce_behaviour_t *behaviour,
                                             const sce_transition_id_t *transitions, uint16_t count,
                                             const sce_workspace_t *workspace);

/** How a microstep's sets are formed (the Rust runtime's `WalkProcedures`, docs/adr/0125, 0135). */
struct sce_walk_procedures {
    sce_select_transitions_fn select_transitions;
    sce_exit_states_fn exit_states;
    sce_enter_states_fn enter_states;
};

/** The walk stack: the slots of a workspace, of which `len` hold steps. */
typedef struct sce_walk_stack_tag {
    sce_walk_step_t *slots;
    uint16_t len;
    uint16_t capacity;
} sce_walk_stack_t;

/** What Appendix D's computeEntrySet fills: its three out-parameters, and where the current state is read from. */
typedef struct sce_entry_set {
    sce_state_word_t *states_to_enter;
    sce_state_word_t *states_for_default_entry;
    sce_state_word_t *effective;
    sce_history_default_t *default_history_content;
    uint16_t default_history_count;
    uint16_t default_history_capacity;
    /** The first effective target of the last transition that has one; `SCE_ENGINE_ABSENT` before one. */
    sce_state_id_t last_target;
} sce_entry_set_t;

/** Whose list of targets a `SCE_WALK_LISTED` step goes through. */
#ifdef __cplusplus
inline constexpr uint8_t SCE_LISTED_INITIAL = 0u;  /**< a compound state's initial transition's */
inline constexpr uint8_t SCE_LISTED_RECORDED = 1u; /**< the states a `<history>` recorded */
inline constexpr uint8_t SCE_LISTED_DEFAULTS = 2u; /**< a `<history>`'s default transition's */
#else
enum {
    SCE_LISTED_INITIAL = 0u,  /**< a compound state's initial transition's */
    SCE_LISTED_RECORDED = 1u, /**< the states a `<history>` recorded */
    SCE_LISTED_DEFAULTS = 2u  /**< a `<history>`'s default transition's */
};
#endif

/** The bits of a `SCE_WALK_LISTED` step's flags: whose list, and whether it is the ancestors pass. */
#define SCE_LISTED_SOURCE_BITS 0x03u
#define SCE_LISTED_ANCESTORS_BIT 0x04u

/** The procedures only a `<history>` reaches (the Rust runtime's `HistoryProcedures`). */
struct sce_history_procedures {
    /** getEffectiveTargetStates of a `<history>` target, added to `effective`; the first state it adds. */
    sce_state_id_t (*effective)(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                sce_history_id_t history, sce_state_word_t *effective,
                                const sce_workspace_t *workspace);
    /** addDescendantStatesToEnter of a `<history>` target: whose list the walk enters (`SCE_LISTED_*`). */
    uint8_t (*descend)(const sce_document_tables_t *tables, const sce_run_store_t *store, sce_history_id_t history,
                       sce_entry_set_t *entry);
    /** The first state a `<history>` recorded from `from` on; `SCE_ENGINE_ABSENT` past the last. */
    sce_state_id_t (*recorded_from)(const sce_run_store_t *store, sce_history_id_t history, sce_state_id_t from);
    /** exitStates' records of the histories of the states in `exited`. */
    void (*record)(const sce_document_tables_t *tables, const sce_run_store_t *store, const sce_state_word_t *exited);
};

/** The procedures only a `<parallel>` reaches (the Rust runtime's `ParallelProcedures`). */
struct sce_parallel_procedures {
    /** The entry walk's defaults for the regions of `parallel` from child `next` on. */
    void (*regions)(const sce_document_tables_t *tables, sce_state_id_t parallel, sce_state_id_t next,
                    sce_walk_stack_t *stack, const sce_state_word_t *states_to_enter);
    /** removeConflictingTransitions, over `enabled` itself. */
    void (*remove_conflicting)(const sce_document_tables_t *tables, const sce_run_store_t *store,
                               sce_transition_list_t *enabled, const sce_workspace_t *workspace);
    /** isInFinalState of a `<parallel>`. */
    bool (*in_final)(const sce_document_tables_t *tables, sce_state_id_t state, const sce_state_word_t *configuration);
};

/** The last state a set can hold, which every bound past the end of the document stands for. */
#define SCE_SET_END 0xFFFFu

/** The steps of a walk (the Rust runtime's `WalkStep` variants). */
#ifdef __cplusplus
inline constexpr uint8_t SCE_WALK_DESCENDANTS = 0u;    /**< addDescendantStatesToEnter(a: target) */
inline constexpr uint8_t SCE_WALK_ANCESTORS = 1u;      /**< addAncestorStatesToEnter(a: target, b: stop or absent) */
inline constexpr uint8_t SCE_WALK_ANCESTORS_FROM = 2u; /**< the rest of that loop: a: the next ancestor, b: the stop */
inline constexpr uint8_t SCE_WALK_REGIONS = 3u;        /**< the regions of a: the <parallel>, from child b on */
inline constexpr uint8_t SCE_WALK_LISTED =
    4u; /**< a list of targets: a: whose, b: the cursor, flags: the source and pass */
inline constexpr uint8_t SCE_WALK_EFFECTIVE_TARGET = 5u; /**< getEffectiveTargetStates of a: one target */
inline constexpr uint8_t SCE_WALK_EFFECTIVE_DEFAULTS =
    6u; /**< the defaults of a: a <history> that recorded nothing, from b on */
#else
enum {
    SCE_WALK_DESCENDANTS = 0u,       /**< addDescendantStatesToEnter(a: target) */
    SCE_WALK_ANCESTORS = 1u,         /**< addAncestorStatesToEnter(a: target, b: stop or absent) */
    SCE_WALK_ANCESTORS_FROM = 2u,    /**< the rest of that loop: a: the next ancestor, b: the stop */
    SCE_WALK_REGIONS = 3u,           /**< the regions of a: the <parallel>, from child b on */
    SCE_WALK_LISTED = 4u,            /**< a list of targets: a: whose, b: the cursor, flags: the source and pass */
    SCE_WALK_EFFECTIVE_TARGET = 5u,  /**< getEffectiveTargetStates of a: one target */
    SCE_WALK_EFFECTIVE_DEFAULTS = 6u /**< the defaults of a: a <history> that recorded nothing, from b on */
};

#endif

/** Which active states a transition exits: none, every one, or those below a domain. */
#define SCE_EXIT_NOTHING 0xFFFFu
#define SCE_EXIT_ALL 0xFFFEu

/* ── Sets of states ───────────────────────────────────────────────── */

/** The word of `state` and its bit there. */
SCE_ENGINE_HELPER uint32_t sce_set_word(sce_state_id_t state) {
    return sce_u32(state) / 32u;
}

SCE_ENGINE_HELPER sce_state_word_t sce_set_bit(sce_state_id_t state) {
    return sce_u32(1u) << (sce_u32(state) % 32u);
}

SCE_ENGINE_HELPER bool sce_set_contains(const sce_state_word_t *set, sce_state_id_t state) {
    return (set[sce_set_word(state)] & sce_set_bit(state)) != 0u;
}

/** Add `state`, there or not. */
SCE_ENGINE_HELPER void sce_set_add(sce_state_word_t *set, sce_state_id_t state) {
    set[sce_set_word(state)] |= sce_set_bit(state);
}

/** Add `state`; whether it was not there before. */
SCE_ENGINE_HELPER bool sce_set_insert(sce_state_word_t *set, sce_state_id_t state) {
    sce_state_word_t *const word = &set[sce_set_word(state)];
    const sce_state_word_t bit = sce_set_bit(state);
    if ((*word & bit) != 0u) {
        return false;
    }
    *word |= bit;
    return true;
}

SCE_ENGINE_HELPER void sce_set_remove(sce_state_word_t *set, sce_state_id_t state) {
    set[sce_set_word(state)] &= ~sce_set_bit(state);
}

SCE_ENGINE_HELPER void sce_set_clear(sce_state_word_t *set, uint16_t words) {
    const uint32_t count = sce_u32(words);
    for (uint32_t i = 0u; i < count; ++i) {
        set[i] = 0u;
    }
}

SCE_ENGINE_HELPER void sce_set_copy(sce_state_word_t *to, const sce_state_word_t *from, uint16_t words) {
    const uint32_t count = sce_u32(words);
    for (uint32_t i = 0u; i < count; ++i) {
        to[i] = from[i];
    }
}

/** The first state of `set` at or after `from`, ascending; `SCE_ENGINE_ABSENT` when none is (the general walk). */
SCE_ENGINE_PROC sce_state_id_t sce_set_first_from(const sce_state_word_t *set, uint16_t words, uint32_t from);

/** The last state of `set` at or before `to`; `SCE_ENGINE_ABSENT` when none is (the microstep). */
SCE_ENGINE_PROC sce_state_id_t sce_set_last_to(const sce_state_word_t *set, uint16_t words, uint32_t to);

/** Whether `set` holds a state from `first` to `last`; none when `first` is past `last` (the general walk). */
SCE_ENGINE_PROC bool sce_set_meets(const sce_state_word_t *set, uint16_t words, uint32_t first, uint32_t last);

/** Whether an id is the one that says there is none. */
SCE_ENGINE_HELPER bool sce_is_absent(uint16_t id) {
    return sce_u32(id) == SCE_ENGINE_ABSENT_VALUE;
}

/* ── The walk stack ───────────────────────────────────────────────── */

SCE_ENGINE_HELPER sce_walk_step_t sce_walk_step(uint8_t kind, uint16_t a, uint16_t b, uint8_t flags) {
    sce_walk_step_t step = {0u, 0u, 0u, 0u};
    step.a = a;
    step.b = b;
    step.kind = kind;
    step.flags = flags;
    return step;
}

/** A walk stack over the workspace's slots, empty. */
SCE_ENGINE_HELPER sce_walk_stack_t sce_walk_stack(const sce_workspace_t *workspace) {
    sce_walk_stack_t stack = {SCE_ENGINE_NULL, 0u, 0u};
    stack.slots = workspace->walk;
    stack.len = sce_u16(0u);
    stack.capacity = workspace->walk_capacity;
    return stack;
}

/** Push a step; a stack the document's bound does not hold is a fault of the generator (the general walk). */
SCE_ENGINE_PROC void sce_walk_push(sce_walk_stack_t *stack, sce_walk_step_t step);

SCE_ENGINE_HELPER bool sce_walk_pop(sce_walk_stack_t *stack, sce_walk_step_t *step) {
    if (sce_u32(stack->len) == 0u) {
        return false;
    }
    stack->len = sce_u16(sce_u32(stack->len) - 1u);
    *step = stack->slots[stack->len];
    return true;
}

/* ── What the parts share ─────────────────────────────────────────── */

/**
 * A buffer of the workspace or tables that name a feature without carrying
 * its procedures: a fault of the generator, which stops the program with no
 * message, since a formatted one would bring the formatting into every
 * bare-metal image for a branch nothing reaches. One body for every caller
 * (the microstep).
 */
SCE_ENGINE_NORETURN SCE_ENGINE_PROC void sce_engine_fault(void);

/** The machine's answer whether the guard of `transition` holds. */
SCE_ENGINE_HELPER bool sce_engine_guard_holds(const sce_behaviour_t *behaviour, sce_transition_id_t transition) {
    return (behaviour->ops->guard_holds == SCE_ENGINE_NULL) ||
           behaviour->ops->guard_holds(behaviour->machine, transition);
}

/** Add `transition` to `list` unless it is there, keeping the list's order (the microstep). */
SCE_ENGINE_PROC void sce_engine_add_once(sce_transition_list_t *list, sce_transition_id_t transition);

/** One state exited: its onexit and the cancel of its invocations, then out of the configuration (the microstep). */
SCE_ENGINE_PROC void sce_engine_exit_one(const sce_behaviour_t *behaviour, sce_state_id_t state);

/** Every active state from `from` to `to` exited, last first, as the configuration shrinks (the microstep). */
SCE_ENGINE_PROC void sce_engine_exit_active(const sce_behaviour_t *behaviour, uint32_t from, uint32_t to);

/**
 * One state of an entry set entered: added to the configuration and, unless
 * it was active already, entered. The state when it is a `<final>` child of
 * the `<scxml>` element, whose entry ends the run; `SCE_ENGINE_ABSENT`
 * otherwise (the microstep).
 */
SCE_ENGINE_PROC sce_state_id_t sce_engine_enter_one(const sce_document_tables_t *tables,
                                                    const sce_behaviour_t *behaviour, sce_state_id_t state,
                                                    bool is_default_entry);

/** Whether one of the `<final>` children of the compound state `state` is active (isInFinalState). */
SCE_ENGINE_PROC bool sce_engine_in_final_child(const sce_document_tables_t *tables, sce_state_id_t state,
                                               const sce_state_word_t *configuration);

/**
 * Appendix D's computeExitSet for one transition, as the scope a
 * configuration is read through: `SCE_EXIT_NOTHING`, `SCE_EXIT_ALL` or the
 * domain whose active proper descendants it exits. `effective` is a set the
 * call may use (the general walk).
 */
SCE_ENGINE_PROC uint16_t sce_engine_compute_exit_set(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                                     sce_transition_id_t transition, sce_state_word_t *effective,
                                                     const sce_workspace_t *workspace);

/** Whether the exit sets of two transitions, read off `configuration`, share a state (the general walk). */
SCE_ENGINE_PROC bool sce_engine_scopes_meet(const sce_document_tables_t *tables, uint16_t one, uint16_t other,
                                            const sce_state_word_t *configuration, uint16_t words);

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_SHARED_H */
