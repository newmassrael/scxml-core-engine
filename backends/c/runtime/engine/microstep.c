/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The procedures every machine reaches whatever its document holds
 * (docs/adr/0224): the microstep and its dispatch to the walk the tables
 * carry, the entry into the initial configuration, exitInterpreter,
 * isInFinalState, and what the walks share: a state exited, a state entered,
 * the sets of states and the walk stack. The C twin of the Rust runtime's
 * helpers/microstep.rs and helpers/state_set.rs.
 */

#include "engine_internal.h"

_Noreturn void sce_engine_fault(void) {
    SCE_UNREACHED();
}

/* ── Sets of states ───────────────────────────────────────────────── */

/* The lowest set bit of a word that has one, and the highest. */
static uint32_t lowest_bit(sce_state_word_t word) {
#if defined(__GNUC__) || defined(__clang__)
    return (uint32_t)__builtin_ctz(word);
#else
    uint32_t bit = 0u;
    while ((word & 1u) == 0u) {
        word >>= 1;
        ++bit;
    }
    return bit;
#endif
}

static uint32_t highest_bit(sce_state_word_t word) {
#if defined(__GNUC__) || defined(__clang__)
    return 31u - (uint32_t)__builtin_clz(word);
#else
    uint32_t bit = 31u;
    while ((word & ((sce_state_word_t)1u << bit)) == 0u) {
        --bit;
    }
    return bit;
#endif
}

sce_state_id_t sce_set_first_from(const sce_state_word_t *set, uint16_t words, uint32_t from) {
    uint32_t index = from / 32u;
    if (index >= (uint32_t)words) {
        return SCE_ENGINE_ABSENT;
    }
    /* The bits at and above `from` of its word, then each word after it whole. */
    sce_state_word_t word = set[index] & ~(((sce_state_word_t)1u << (from % 32u)) - 1u);
    for (;;) {
        if (word != 0u) {
            return (sce_state_id_t)(index * 32u + lowest_bit(word));
        }
        ++index;
        if (index >= (uint32_t)words) {
            return SCE_ENGINE_ABSENT;
        }
        word = set[index];
    }
}

sce_state_id_t sce_set_last_to(const sce_state_word_t *set, uint16_t words, uint32_t to) {
    if (words == 0u) {
        return SCE_ENGINE_ABSENT;
    }
    uint32_t index = to / 32u;
    sce_state_word_t word;
    if (index >= (uint32_t)words) {
        /* A bound past the last word: the whole of every word. */
        index = (uint32_t)words - 1u;
        word = set[index];
    } else {
        const uint32_t bit = to % 32u;
        word = bit == 31u ? set[index] : (set[index] & ((((sce_state_word_t)1u) << (bit + 1u)) - 1u));
    }
    for (;;) {
        if (word != 0u) {
            return (sce_state_id_t)(index * 32u + highest_bit(word));
        }
        if (index == 0u) {
            return SCE_ENGINE_ABSENT;
        }
        --index;
        word = set[index];
    }
}

bool sce_set_meets(const sce_state_word_t *set, uint16_t words, uint32_t first, uint32_t last) {
    if (first > last) {
        return false;
    }
    const sce_state_id_t found = sce_set_first_from(set, words, first);
    return found != SCE_ENGINE_ABSENT && (uint32_t)found <= last;
}

/* ── The walk stack and the selection's list ──────────────────────── */

void sce_walk_push(sce_walk_stack_t *stack, sce_walk_step_t step) {
    if (stack->len >= stack->capacity) {
        sce_engine_fault();
    }
    stack->slots[stack->len] = step;
    stack->len = (uint16_t)(stack->len + 1u);
}

void sce_engine_add_once(sce_transition_list_t *list, sce_transition_id_t transition) {
    for (uint16_t i = 0u; i < list->count; ++i) {
        if (list->items[i] == transition) {
            return;
        }
    }
    if (list->count >= list->capacity) {
        sce_engine_fault();
    }
    list->items[list->count] = transition;
    list->count = (uint16_t)(list->count + 1u);
}

/* ── A state exited, a state entered ──────────────────────────────── */

void sce_engine_exit_one(sce_behaviour_t *behaviour, sce_state_id_t state) {
    /* Appendix D's exitStates: onexit, then cancelInvoke, then
       configuration.delete(s), so `In(s)` inside the state's own handler is
       true. */
    behaviour->ops->exit_state(behaviour->machine, state);
    sce_set_remove(behaviour->store.configuration, state);
}

void sce_engine_exit_active(sce_behaviour_t *behaviour, uint32_t from, uint32_t to) {
    /* The last active state of the range is asked for again after each exit,
       so the configuration is read as it shrinks and never copied. A range
       of ids is a subtree, or the whole document, so last first is exit
       order. */
    for (;;) {
        const sce_state_id_t state = sce_set_last_to(behaviour->store.configuration, behaviour->store.words, to);
        if (state == SCE_ENGINE_ABSENT || (uint32_t)state < from) {
            return;
        }
        sce_engine_exit_one(behaviour, state);
    }
}

sce_state_id_t sce_engine_enter_one(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                    sce_state_id_t state, bool is_default_entry) {
    /* Appendix D's enterStates: configuration.add(s), then onentry, then the
       initial transition's content when the state's initial state is entered
       by default. A state already active is not entered twice. */
    if (!sce_set_insert(behaviour->store.configuration, state)) {
        return SCE_ENGINE_ABSENT;
    }
    behaviour->ops->enter_state(behaviour->machine, state, is_default_entry);
    /* Appendix D's enterStates: entering a <final> whose parent is the <scxml>
       element ends the run; the tables answer it, no hook is asked. */
    if (sce_tables_is_final(tables, state) && sce_tables_parent(tables, state) == SCE_ENGINE_ABSENT) {
        return state;
    }
    return SCE_ENGINE_ABSENT;
}

/* ── The microstep ────────────────────────────────────────────────── */

void sce_engine_select_transitions(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                   sce_event_id_t event, sce_transition_list_t *enabled,
                                   const sce_workspace_t *workspace) {
    /* Appendix D's selectTransitions, and for the null event
       Appendix D's selectEventlessTransitions, by the walk the tables carry. */
    tables->walk->select_transitions(tables, behaviour, event, enabled, workspace);
}

sce_entered_t sce_engine_microstep(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                   const sce_transition_id_t *transitions, uint16_t count,
                                   const sce_workspace_t *workspace) {
    if (behaviour->ops->take_transition != NULL) {
        for (uint16_t i = 0u; i < count; ++i) {
            behaviour->ops->take_transition(behaviour->machine, transitions[i]);
        }
    }
    /* Appendix D's microstepProcedure: every exit, then every transition's
       content, then every entry, for the whole set at once. */
    tables->walk->exit_states(tables, behaviour, transitions, count, workspace);
    /* Appendix D's executeTransitionContent: in the order the transitions were
       selected. */
    for (uint16_t i = 0u; i < count; ++i) {
        if (sce_tables_has_content(tables, transitions[i])) {
            behaviour->ops->execute_transition_content(behaviour->machine, transitions[i]);
        }
    }
    return tables->walk->enter_states(tables, behaviour, transitions, count, workspace);
}

sce_entered_t sce_engine_enter_initial_configuration(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                     const sce_workspace_t *workspace) {
    /* Appendix D's interpret: enterStates of the document's initial transition. */
    const sce_transition_id_t initial = tables->initial;
    return tables->walk->enter_states(tables, behaviour, &initial, 1u, workspace);
}

void sce_engine_exit_interpreter(sce_behaviour_t *behaviour) {
    /* Appendix D's exitInterpreter: every state of the configuration, in exit
       order, which is descending order. */
    sce_engine_exit_active(behaviour, 0u, SCE_SET_END);
}

/* ── Predicates ───────────────────────────────────────────────────── */

bool sce_engine_in_final_child(const sce_document_tables_t *tables, sce_state_id_t state,
                               const sce_state_word_t *configuration) {
    const uint32_t last = (uint32_t)sce_tables_last_descendant(tables, state);
    uint32_t child = (uint32_t)state + 1u;
    while (child <= last) {
        if (sce_tables_is_final(tables, (sce_state_id_t)child) &&
            sce_set_contains(configuration, (sce_state_id_t)child)) {
            return true;
        }
        child = (uint32_t)sce_tables_last_descendant(tables, (sce_state_id_t)child) + 1u;
    }
    return false;
}

bool sce_engine_is_in_final_state(const sce_document_tables_t *tables, sce_state_id_t state,
                                  const sce_state_word_t *configuration) {
    /* Appendix D's isInFinalState. */
    switch (sce_tables_kind(tables, state)) {
    case SCE_STATE_KIND_COMPOUND:
        return sce_engine_in_final_child(tables, state, configuration);
    case SCE_STATE_KIND_PARALLEL:
        if (tables->parallel == NULL) {
            sce_engine_fault();
        }
        return tables->parallel->in_final(tables, state, configuration);
    case SCE_STATE_KIND_ATOMIC:
    case SCE_STATE_KIND_FINAL:
    default:
        return false;
    }
}
