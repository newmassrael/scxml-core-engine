/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The part of the engine's body every machine reaches whatever its document
 * holds (docs/adr/0224, sce/engine/procedures.h): the microstep and its
 * dispatch to the walk the tables carry, the entry into the initial
 * configuration, exitInterpreter, and what both walks ask: a state exited, a
 * state entered, the last state of a set and the selection's list. The twin
 * of the Rust runtime's helpers/microstep.rs and helpers/state_set.rs.
 *
 * It holds nothing else: what only the general walk, a `<history>` or a
 * `<parallel>` reaches is in their parts, so the C image of a machine the row
 * walk serves links none of it, whether or not its linker collects sections.
 */

#ifndef SCE_ENGINE_PROCEDURES_MICROSTEP_H
#define SCE_ENGINE_PROCEDURES_MICROSTEP_H

#include <sce/engine/procedures.h>

SCE_ENGINE_BEGIN

SCE_ENGINE_NORETURN SCE_ENGINE_PROC void sce_engine_fault(void) {
    SCE_UNREACHED();
}

/* ── Sets of states ───────────────────────────────────────────────── */

/* The highest set bit of a word that has one. */
SCE_ENGINE_LOCAL uint32_t highest_bit(sce_state_word_t word) {
#if defined(__GNUC__) || defined(__clang__)
    return 31u - SCE_ENGINE_CAST(uint32_t, __builtin_clz(word));
#else
    uint32_t bit = 31u;
    while ((word & (SCE_ENGINE_CAST(sce_state_word_t, 1u) << bit)) == 0u) {
        --bit;
    }
    return bit;
#endif
}

SCE_ENGINE_PROC sce_state_id_t sce_set_last_to(const sce_state_word_t *set, uint16_t words, uint32_t to) {
    if (words == 0u) {
        return SCE_ENGINE_ABSENT;
    }
    uint32_t index = to / 32u;
    sce_state_word_t word;
    if (index >= SCE_ENGINE_CAST(uint32_t, words)) {
        /* A bound past the last word: the whole of every word. */
        index = SCE_ENGINE_CAST(uint32_t, words) - 1u;
        word = set[index];
    } else {
        const uint32_t bit = to % 32u;
        word = bit == 31u ? set[index] : (set[index] & (((SCE_ENGINE_CAST(sce_state_word_t, 1u)) << (bit + 1u)) - 1u));
    }
    for (;;) {
        if (word != 0u) {
            return SCE_ENGINE_CAST(sce_state_id_t, index * 32u + highest_bit(word));
        }
        if (index == 0u) {
            return SCE_ENGINE_ABSENT;
        }
        --index;
        word = set[index];
    }
}

/* ── The selection's list ─────────────────────────────────────────── */

SCE_ENGINE_PROC void sce_engine_add_once(sce_transition_list_t *list, sce_transition_id_t transition) {
    for (uint16_t i = 0u; i < list->count; ++i) {
        if (list->items[i] == transition) {
            return;
        }
    }
    if (list->count >= list->capacity) {
        sce_engine_fault();
    }
    list->items[list->count] = transition;
    list->count = SCE_ENGINE_CAST(uint16_t, list->count + 1u);
}

/* ── A state exited, a state entered ──────────────────────────────── */

SCE_ENGINE_PROC void sce_engine_exit_one(sce_behaviour_t *behaviour, sce_state_id_t state) {
    /* Appendix D's exitStates: onexit, then cancelInvoke, then
       configuration.delete(s), so `In(s)` inside the state's own handler is
       true. */
    behaviour->ops->exit_state(behaviour->machine, state);
    sce_set_remove(behaviour->store.configuration, state);
}

SCE_ENGINE_PROC void sce_engine_exit_active(sce_behaviour_t *behaviour, uint32_t from, uint32_t to) {
    /* The last active state of the range is asked for again after each exit,
       so the configuration is read as it shrinks and never copied. A range
       of ids is a subtree, or the whole document, so last first is exit
       order. */
    for (;;) {
        const sce_state_id_t state = sce_set_last_to(behaviour->store.configuration, behaviour->store.words, to);
        if (state == SCE_ENGINE_ABSENT || SCE_ENGINE_CAST(uint32_t, state) < from) {
            return;
        }
        sce_engine_exit_one(behaviour, state);
    }
}

SCE_ENGINE_PROC sce_state_id_t sce_engine_enter_one(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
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

SCE_ENGINE_PROC void sce_engine_select_transitions(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                   sce_event_id_t event, sce_transition_list_t *enabled,
                                                   const sce_workspace_t *workspace) {
    /* Appendix D's selectTransitions, and for the null event
       Appendix D's selectEventlessTransitions, by the walk the tables carry. */
    tables->walk->select_transitions(tables, behaviour, event, enabled, workspace);
}

SCE_ENGINE_PROC sce_entered_t sce_engine_microstep(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                   const sce_transition_id_t *transitions, uint16_t count,
                                                   const sce_workspace_t *workspace) {
    if (behaviour->ops->take_transition != SCE_ENGINE_NULL) {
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

SCE_ENGINE_PROC sce_entered_t sce_engine_enter_initial_configuration(const sce_document_tables_t *tables,
                                                                     sce_behaviour_t *behaviour,
                                                                     const sce_workspace_t *workspace) {
    /* Appendix D's interpret: enterStates of the document's initial transition. */
    const sce_transition_id_t initial = tables->initial;
    return tables->walk->enter_states(tables, behaviour, &initial, 1u, workspace);
}

SCE_ENGINE_PROC void sce_engine_exit_interpreter(sce_behaviour_t *behaviour) {
    /* Appendix D's exitInterpreter: every state of the configuration, in exit
       order, which is descending order. */
    sce_engine_exit_active(behaviour, 0u, SCE_SET_END);
}

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_MICROSTEP_H */
