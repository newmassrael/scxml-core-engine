/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The procedures of Appendix D that only a `<history>` reaches (docs/adr/0224,
 * sce/engine/procedures.h; the Rust runtime's `HISTORY`), carried by the
 * tables of a document that has one and reached through them alone, so a C
 * program none of whose documents has a `<history>` links none of this part.
 */

#ifndef SCE_ENGINE_PROCEDURES_HISTORY_H
#define SCE_ENGINE_PROCEDURES_HISTORY_H

#include <sce/engine/procedures_shared.h>

SCE_ENGINE_BEGIN

/* What `history` recorded when its parent was last exited; a null pointer before
   that ever happened. */
SCE_ENGINE_LOCAL const sce_state_word_t *history_value(const sce_run_store_t *store, sce_history_id_t history) {
    if (!store->recorded[history]) {
        return SCE_ENGINE_NULL;
    }
    return store->records + (sce_u32(history) * sce_u32(store->words));
}

/* Whether `history` recorded a state: recorded, and not empty. */
SCE_ENGINE_LOCAL bool recorded_a_state(const sce_run_store_t *store, sce_history_id_t history) {
    const sce_state_word_t *const recorded = history_value(store, history);
    return (recorded != SCE_ENGINE_NULL) && !sce_is_absent(sce_set_first_from(recorded, store->words, 0u));
}

/* getEffectiveTargetStates of the <history> target `history`, added to
   `effective` over the walk stack; the first state it adds. */
SCE_ENGINE_LOCAL sce_state_id_t effective_history_targets(const sce_document_tables_t *tables,
                                                          const sce_run_store_t *store, sce_history_id_t history,
                                                          sce_state_word_t *effective,
                                                          const sce_workspace_t *workspace) {
    sce_state_id_t first = SCE_ENGINE_ABSENT;
    sce_walk_stack_t stack = sce_walk_stack(workspace);
    sce_walk_push(&stack,
                  sce_walk_step(SCE_WALK_EFFECTIVE_TARGET, sce_target_of_history(history), sce_u16(0u), sce_u8(0u)));
    sce_walk_step_t step = sce_walk_step(SCE_WALK_EFFECTIVE_TARGET, sce_u16(0u), sce_u16(0u), sce_u8(0u));
    while (sce_walk_pop(&stack, &step)) {
        if (sce_u32(step.kind) == sce_u32(SCE_WALK_EFFECTIVE_TARGET)) {
            const sce_target_t target = step.a;
            if (!sce_target_is_history(target)) {
                const sce_state_id_t state = sce_target_id(target);
                sce_set_add(effective, state);
                if (sce_is_absent(first)) {
                    first = state;
                }
                continue;
            }
            /* Appendix D's getEffectiveTargetStates: a history stands for the
               configuration it recorded, and before its parent was ever
               exited for the targets of its default transition, which may
               name histories themselves. */
            const sce_history_id_t named = sce_target_id(target);
            if (recorded_a_state(store, named)) {
                const sce_state_word_t *const recorded = history_value(store, named);
                sce_state_id_t state = sce_set_first_from(recorded, store->words, 0u);
                while (!sce_is_absent(state)) {
                    sce_set_add(effective, state);
                    if (sce_is_absent(first)) {
                        first = state;
                    }
                    state = sce_set_first_from(recorded, store->words, sce_u32(state) + 1u);
                }
            } else {
                sce_walk_push(&stack, sce_walk_step(SCE_WALK_EFFECTIVE_DEFAULTS, named, sce_u16(0u), sce_u8(0u)));
            }
        } else if (sce_u32(step.kind) == sce_u32(SCE_WALK_EFFECTIVE_DEFAULTS)) {
            uint16_t count = 0u;
            const sce_target_t *const defaults =
                sce_tables_targets(tables, sce_tables_history_default(tables, step.a), &count);
            if (sce_u32(step.b) < sce_u32(count)) {
                sce_walk_push(&stack, sce_walk_step(SCE_WALK_EFFECTIVE_DEFAULTS, step.a, sce_u16(sce_u32(step.b) + 1u),
                                                    sce_u8(0u)));
                sce_walk_push(&stack,
                              sce_walk_step(SCE_WALK_EFFECTIVE_TARGET, defaults[step.b], sce_u16(0u), sce_u8(0u)));
            }
        } else {
            /* The walk puts down steps of its own kind only. */
            sce_engine_fault();
        }
    }
    return first;
}

/* addDescendantStatesToEnter of the <history> target `history`: whose list
   the walk enters, with the default content it owes put in `entry`. */
SCE_ENGINE_LOCAL uint8_t descend_into_history(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                              sce_history_id_t history, sce_entry_set_t *entry) {
    /* Appendix D's addDescendantStatesToEnter: a history that recorded a
       configuration enters it, with the ancestors between it and the
       history's parent. */
    if (recorded_a_state(store, history)) {
        return SCE_LISTED_RECORDED;
    }
    /* Appendix D's addDescendantStatesToEnter: nothing recorded, so the default
       transition is taken, and its content is owed once the parent is
       entered, keyed by the parent: a later history of the same parent
       replaces it. */
    const sce_state_id_t parent = sce_tables_history_parent(tables, history);
    const uint32_t owed = sce_u32(entry->default_history_count);
    for (uint32_t i = 0u; i < owed; ++i) {
        if (sce_u32(entry->default_history_content[i].parent) == sce_u32(parent)) {
            entry->default_history_content[i].history = history;
            return SCE_LISTED_DEFAULTS;
        }
    }
    if (sce_u32(entry->default_history_count) >= sce_u32(entry->default_history_capacity)) {
        sce_engine_fault();
    }
    entry->default_history_content[entry->default_history_count].parent = parent;
    entry->default_history_content[entry->default_history_count].history = history;
    entry->default_history_count = sce_u16(sce_u32(entry->default_history_count) + 1u);
    return SCE_LISTED_DEFAULTS;
}

/* The first state `history` recorded from `from` on, in document order. */
SCE_ENGINE_LOCAL sce_state_id_t history_recorded_from(const sce_run_store_t *store, sce_history_id_t history,
                                                      sce_state_id_t from) {
    const sce_state_word_t *const recorded = history_value(store, history);
    if (recorded == SCE_ENGINE_NULL) {
        return SCE_ENGINE_ABSENT;
    }
    return sce_set_first_from(recorded, store->words, sce_u32(from));
}

/* What a <history> of `parent` records as `parent` is exited, read off the
   configuration before the first exit: for a deep history the active atomic
   states below `parent`, for a shallow one its active children. */
SCE_ENGINE_LOCAL void recorded_history(const sce_document_tables_t *tables, sce_state_id_t parent, bool deep,
                                       const sce_state_word_t *configuration, sce_state_word_t *recorded,
                                       uint16_t words) {
    sce_set_clear(recorded, words);
    const uint32_t last = sce_u32(sce_tables_last_descendant(tables, parent));
    sce_state_id_t state = sce_set_first_from(configuration, words, sce_u32(parent) + 1u);
    while (!sce_is_absent(state) && (sce_u32(state) <= last)) {
        /* Appendix D's exitStates: `isAtomicState(s0) and isDescendant(s0, s)`
           for a deep history, `s0.parent == s` for a shallow one. */
        const bool records =
            deep ? sce_tables_is_atomic(tables, state) : (sce_u32(sce_tables_parent(tables, state)) == sce_u32(parent));
        if (records) {
            sce_set_add(recorded, state);
        }
        state = sce_set_first_from(configuration, words, sce_u32(state) + 1u);
    }
}

/* exitStates' history half: each <history> whose parent is in `exited`
   records what it records. */
SCE_ENGINE_LOCAL void record_histories(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                       const sce_state_word_t *exited) {
    /* Appendix D's exitStates: every history of every state exited is recorded
       from the configuration as it stood before the first exit. */
    const uint32_t histories = sce_u32(tables->history_count);
    for (uint32_t index = 0u; index < histories; ++index) {
        const sce_history_id_t history = sce_u16(index);
        const sce_state_id_t parent = sce_tables_history_parent(tables, history);
        if (!sce_set_contains(exited, parent)) {
            continue;
        }
        store->recorded[history] = true;
        recorded_history(tables, parent, sce_tables_history_deep(tables, history), store->configuration,
                         store->records + (sce_u32(history) * sce_u32(store->words)), store->words);
    }
}

SCE_ENGINE_TABLE sce_history_procedures_t sce_engine_history = {
    effective_history_targets,
    descend_into_history,
    history_recorded_from,
    record_histories,
};

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_HISTORY_H */
