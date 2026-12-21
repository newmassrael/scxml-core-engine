/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The procedures of Appendix D that only a `<parallel>` reaches
 * (docs/adr/0224, sce/engine/procedures.h; the Rust runtime's `PARALLEL`),
 * carried by the tables of a document that has one and reached through them
 * alone, so a C program none of whose documents has a `<parallel>` links none
 * of this part.
 */

#ifndef SCE_ENGINE_PROCEDURES_PARALLEL_H
#define SCE_ENGINE_PROCEDURES_PARALLEL_H

#include <sce/engine/procedures.h>

SCE_ENGINE_BEGIN

/* The step SCE_WALK_REGIONS of `parallel` from child `next` on: the first
   region `states_to_enter` does not go into is entered by default, with a
   step for the regions after it put down first. */
SCE_ENGINE_LOCAL void default_regions(const sce_document_tables_t *tables, sce_state_id_t parallel, sce_state_id_t next,
                                      sce_walk_stack_t *stack, const sce_state_word_t *states_to_enter) {
    /* Section 3.4: every child of an active <parallel> is active, so a region
       nothing on the set descends into is entered by default. */
    const uint16_t words = SCE_ENGINE_CAST(uint16_t, SCE_ENGINE_STATE_WORDS(tables->state_count));
    const uint32_t last = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, parallel));
    uint32_t child = next;
    while (child <= last) {
        const uint32_t child_last =
            SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, SCE_ENGINE_CAST(sce_state_id_t, child)));
        const uint32_t after = child_last + 1u;
        if (!sce_set_meets(states_to_enter, words, child + 1u, child_last)) {
            if (after <= last) {
                sce_walk_push(stack, sce_walk_step(SCE_WALK_REGIONS, parallel, SCE_ENGINE_CAST(uint16_t, after), 0u));
            }
            sce_walk_push(stack, sce_walk_step(SCE_WALK_DESCENDANTS, SCE_TARGET_STATE(child), 0u, 0u));
            return;
        }
        child = after;
    }
}

/* Whether `state` lies strictly below `ancestor`, both sources of
   transitions: the <scxml> element is below nothing. */
SCE_ENGINE_LOCAL bool descends(const sce_document_tables_t *tables, sce_state_id_t state, sce_state_id_t ancestor) {
    return state != SCE_ENGINE_ABSENT && ancestor != SCE_ENGINE_ABSENT &&
           sce_tables_is_descendant(tables, state, ancestor);
}

/* Appendix D's removeConflictingTransitions over `enabled` itself: what
   remains in it is the filtered set, in selection order. The kept
   transitions are the front of the list the candidates are read from, and a
   candidate is read before the slot a kept one is written to. */
SCE_ENGINE_LOCAL void remove_conflicting_transitions(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                                     sce_transition_list_t *enabled, const sce_workspace_t *workspace) {
    const sce_state_word_t *const configuration = store->configuration;
    sce_state_word_t *const effective = workspace->sets;
    uint16_t kept = 0u;
    for (uint16_t candidate = 0u; candidate < enabled->count; ++candidate) {
        const sce_transition_id_t t1 = enabled->items[candidate];
        /* A kept transition's exit set is asked for again for each later one
           held against it rather than stored beside it. */
        const uint16_t t1_exits = sce_engine_compute_exit_set(tables, store, t1, effective, workspace);
        const sce_state_id_t t1_source = sce_tables_source(tables, t1);
        /* Appendix D's removeConflictingTransitions: t1 is preempted by any kept
           transition it conflicts with whose source it does not descend
           from; one that exits nothing conflicts with nothing. */
        bool preempted = false;
        for (uint16_t index = 0u; index < kept; ++index) {
            const sce_transition_id_t t2 = enabled->items[index];
            const uint16_t t2_exits = sce_engine_compute_exit_set(tables, store, t2, effective, workspace);
            if (sce_engine_scopes_meet(tables, t1_exits, t2_exits, configuration, store->words) &&
                !descends(tables, t1_source, sce_tables_source(tables, t2))) {
                preempted = true;
                break;
            }
        }
        if (preempted) {
            continue;
        }
        /* Not preempted: every kept transition t1 conflicts with has a source
           t1 descends from, and the appendix removes exactly those. */
        uint16_t surviving = 0u;
        for (uint16_t index = 0u; index < kept; ++index) {
            const sce_transition_id_t t2 = enabled->items[index];
            const uint16_t t2_exits = sce_engine_compute_exit_set(tables, store, t2, effective, workspace);
            if (!sce_engine_scopes_meet(tables, t1_exits, t2_exits, configuration, store->words)) {
                enabled->items[surviving] = t2;
                surviving = SCE_ENGINE_CAST(uint16_t, surviving + 1u);
            }
        }
        enabled->items[surviving] = t1;
        kept = SCE_ENGINE_CAST(uint16_t, surviving + 1u);
    }
    enabled->count = kept;
}

/* isInFinalState of the <parallel> `state`: every region in a final state,
   a nested <parallel>'s regions being the next ids, in one pass over the
   subtree that skips each region it has answered for. */
SCE_ENGINE_LOCAL bool parallel_in_final_state(const sce_document_tables_t *tables, sce_state_id_t state,
                                              const sce_state_word_t *configuration) {
    const uint32_t last = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, state));
    uint32_t next = SCE_ENGINE_CAST(uint32_t, state) + 1u;
    while (next <= last) {
        const sce_state_id_t region = SCE_ENGINE_CAST(sce_state_id_t, next);
        switch (sce_tables_kind(tables, region)) {
        case SCE_STATE_KIND_PARALLEL:
            next += 1u;
            break;
        case SCE_STATE_KIND_COMPOUND:
            if (!sce_engine_in_final_child(tables, region, configuration)) {
                return false;
            }
            next = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, region)) + 1u;
            break;
        case SCE_STATE_KIND_ATOMIC:
        case SCE_STATE_KIND_FINAL:
        default:
            return false;
        }
    }
    return true;
}

SCE_ENGINE_TABLE sce_parallel_procedures_t sce_engine_parallel = {
    default_regions,
    remove_conflicting_transitions,
    parallel_in_final_state,
};

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_PARALLEL_H */
