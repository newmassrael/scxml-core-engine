/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * What the engine's translation units share and no machine reads
 * (docs/adr/0224): the procedure tables a document's tables name, the sets of
 * states, the walk stack, and the procedures one walk calls of another.
 *
 * Each feature is a unit of its own, reached from a machine only through its
 * tables or its doors: the general walk (general_walk.c), the row walk
 * (row_walk.c), the `<history>` procedures (history.c), the `<parallel>`
 * procedures (parallel.c), isInFinalState, which only a `<parallel>` asks
 * (final_state.c), and the polling of delayed sends (tick.c), over the
 * microstep (microstep.c), the main event loop (main_loop.c) and the reading
 * of cold texts (texts.c), which every machine uses. A program none of whose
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
#include <sce/portability.h>

#include <stdbool.h>
#include <stdint.h>

/* ── The procedures a document's tables name ─────────────────────── */

/** Appendix D's selectTransitions, or selectEventlessTransitions for the null event, as a walk makes it. */
typedef void (*sce_select_transitions_fn)(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                          sce_event_id_t event, sce_transition_list_t *enabled,
                                          const sce_workspace_t *workspace);
/** Appendix D's exitStates over a microstep's transitions, as a walk forms it. */
typedef void (*sce_exit_states_fn)(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                   const sce_transition_id_t *transitions, uint16_t count,
                                   const sce_workspace_t *workspace);
/** Appendix D's enterStates over a microstep's transitions, as a walk forms it. */
typedef sce_entered_t (*sce_enter_states_fn)(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                             const sce_transition_id_t *transitions, uint16_t count,
                                             const sce_workspace_t *workspace);

/** How a microstep's sets are formed (the Rust runtime's `WalkProcedures`, docs/adr/0125, 0135). */
struct sce_walk_procedures {
    sce_select_transitions_fn select_transitions;
    sce_exit_states_fn exit_states;
    sce_enter_states_fn enter_states;
};

/** The walk stack: the slots of a workspace, of which `len` hold steps. */
typedef struct sce_walk_stack {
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
enum {
    SCE_LISTED_INITIAL = 0u,  /**< a compound state's initial transition's */
    SCE_LISTED_RECORDED = 1u, /**< the states a `<history>` recorded */
    SCE_LISTED_DEFAULTS = 2u  /**< a `<history>`'s default transition's */
};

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
    void (*record)(const sce_document_tables_t *tables, sce_run_store_t *store, const sce_state_word_t *exited);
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

/* ── Sets of states ───────────────────────────────────────────────── */

/** The word of `state` and its bit there. */
static inline uint32_t sce_set_word(sce_state_id_t state) {
    return (uint32_t)state / 32u;
}

static inline sce_state_word_t sce_set_bit(sce_state_id_t state) {
    return (sce_state_word_t)1u << ((uint32_t)state % 32u);
}

static inline bool sce_set_contains(const sce_state_word_t *set, sce_state_id_t state) {
    return (set[sce_set_word(state)] & sce_set_bit(state)) != 0u;
}

/** Add `state`; whether it was not there before. */
static inline bool sce_set_insert(sce_state_word_t *set, sce_state_id_t state) {
    sce_state_word_t *const word = &set[sce_set_word(state)];
    const sce_state_word_t bit = sce_set_bit(state);
    if ((*word & bit) != 0u) {
        return false;
    }
    *word |= bit;
    return true;
}

static inline void sce_set_remove(sce_state_word_t *set, sce_state_id_t state) {
    set[sce_set_word(state)] &= ~sce_set_bit(state);
}

static inline void sce_set_clear(sce_state_word_t *set, uint16_t words) {
    for (uint16_t i = 0u; i < words; ++i) {
        set[i] = 0u;
    }
}

static inline void sce_set_copy(sce_state_word_t *to, const sce_state_word_t *from, uint16_t words) {
    for (uint16_t i = 0u; i < words; ++i) {
        to[i] = from[i];
    }
}

/** The first state of `set` at or after `from`, ascending; `SCE_ENGINE_ABSENT` when none is (general_walk.c). */
sce_state_id_t sce_set_first_from(const sce_state_word_t *set, uint16_t words, uint32_t from);

/** The last state of `set` at or before `to`; `SCE_ENGINE_ABSENT` when none is (microstep.c). */
sce_state_id_t sce_set_last_to(const sce_state_word_t *set, uint16_t words, uint32_t to);

/** Whether `set` holds a state from `first` to `last`; none when `first` is past `last` (general_walk.c). */
bool sce_set_meets(const sce_state_word_t *set, uint16_t words, uint32_t first, uint32_t last);

/** The last state a set can hold, which every bound past the end of the document stands for. */
#define SCE_SET_END 0xFFFFu

/* ── The walk stack ───────────────────────────────────────────────── */

/** The steps of a walk (the Rust runtime's `WalkStep` variants). */
enum {
    SCE_WALK_DESCENDANTS = 0u,       /**< addDescendantStatesToEnter(a: target) */
    SCE_WALK_ANCESTORS = 1u,         /**< addAncestorStatesToEnter(a: target, b: stop or absent) */
    SCE_WALK_ANCESTORS_FROM = 2u,    /**< the rest of that loop: a: the next ancestor, b: the stop */
    SCE_WALK_REGIONS = 3u,           /**< the regions of a: the <parallel>, from child b on */
    SCE_WALK_LISTED = 4u,            /**< a list of targets: a: whose, b: the cursor, flags: the source and pass */
    SCE_WALK_EFFECTIVE_TARGET = 5u,  /**< getEffectiveTargetStates of a: one target */
    SCE_WALK_EFFECTIVE_DEFAULTS = 6u /**< the defaults of a: a <history> that recorded nothing, from b on */
};

static inline sce_walk_step_t sce_walk_step(uint8_t kind, uint16_t a, uint16_t b, uint8_t flags) {
    sce_walk_step_t step;
    step.a = a;
    step.b = b;
    step.kind = kind;
    step.flags = flags;
    return step;
}

/** A walk stack over the workspace's slots, empty. */
static inline sce_walk_stack_t sce_walk_stack(const sce_workspace_t *workspace) {
    sce_walk_stack_t stack;
    stack.slots = workspace->walk;
    stack.len = 0u;
    stack.capacity = workspace->walk_capacity;
    return stack;
}

/** Push a step; a stack the document's bound does not hold is a fault of the generator (general_walk.c). */
void sce_walk_push(sce_walk_stack_t *stack, sce_walk_step_t step);

static inline bool sce_walk_pop(sce_walk_stack_t *stack, sce_walk_step_t *step) {
    if (stack->len == 0u) {
        return false;
    }
    stack->len = (uint16_t)(stack->len - 1u);
    *step = stack->slots[stack->len];
    return true;
}

/* ── What the walks share ─────────────────────────────────────────── */

/**
 * A buffer of the workspace or tables that name a feature without carrying
 * its procedures: a fault of the generator, which stops the program with no
 * message, since a formatted one would bring the formatting into every
 * bare-metal image for a branch nothing reaches. One body for every caller.
 */
_Noreturn void sce_engine_fault(void);

/** The machine's answer whether the guard of `transition` holds. */
static inline bool sce_engine_guard_holds(sce_behaviour_t *behaviour, sce_transition_id_t transition) {
    return behaviour->ops->guard_holds == NULL || behaviour->ops->guard_holds(behaviour->machine, transition);
}

/** Add `transition` to `list` unless it is there, keeping the list's order. */
void sce_engine_add_once(sce_transition_list_t *list, sce_transition_id_t transition);

/** One state exited: its onexit and the cancel of its invocations, then out of the configuration. */
void sce_engine_exit_one(sce_behaviour_t *behaviour, sce_state_id_t state);

/** Every active state from `from` to `to` exited, last first, as the configuration shrinks. */
void sce_engine_exit_active(sce_behaviour_t *behaviour, uint32_t from, uint32_t to);

/**
 * One state of an entry set entered: added to the configuration and, unless
 * it was active already, entered. The state when it is a `<final>` child of
 * the `<scxml>` element, whose entry ends the run; `SCE_ENGINE_ABSENT`
 * otherwise.
 */
sce_state_id_t sce_engine_enter_one(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                    sce_state_id_t state, bool is_default_entry);

/** Whether one of the `<final>` children of the compound state `state` is active (final_state.c). */
bool sce_engine_in_final_child(const sce_document_tables_t *tables, sce_state_id_t state,
                               const sce_state_word_t *configuration);

/** Which active states a transition exits: none, every one, or those below a domain. */
#define SCE_EXIT_NOTHING 0xFFFFu
#define SCE_EXIT_ALL 0xFFFEu

/**
 * Appendix D's computeExitSet for one transition, as the scope a
 * configuration is read through: `SCE_EXIT_NOTHING`, `SCE_EXIT_ALL` or the
 * domain whose active proper descendants it exits. `effective` is a set the
 * call may use.
 */
uint16_t sce_engine_compute_exit_set(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                     sce_transition_id_t transition, sce_state_word_t *effective,
                                     const sce_workspace_t *workspace);

/** Whether the exit sets of two transitions, read off `configuration`, share a state. */
bool sce_engine_scopes_meet(const sce_document_tables_t *tables, uint16_t one, uint16_t other,
                            const sce_state_word_t *configuration, uint16_t words);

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
