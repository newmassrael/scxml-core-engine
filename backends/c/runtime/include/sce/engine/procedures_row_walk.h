/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The row walk (docs/adr/0224, sce/engine/procedures.h; the Rust runtime's
 * `ROW_WALK`), for a document with no `<history>`, no `<parallel>` and no
 * transition of more than one target. Such a document fixes its microsteps'
 * sets itself (docs/adr/0125): what a transition enters is one path down the
 * tree, which the generator computed by the appendix's own procedures and the
 * tables hold as the transition's entry row, and what it exits is every
 * active state below its domain, the parent of the path's first state. Its
 * selection is read from the candidate rows (docs/adr/0135): the
 * configuration holds one atomic state, and the transitions the appendix
 * tries from it are a list the rows name for the event.
 */

#ifndef SCE_ENGINE_PROCEDURES_ROW_WALK_H
#define SCE_ENGINE_PROCEDURES_ROW_WALK_H

#include <sce/engine/procedures.h>

SCE_ENGINE_BEGIN

/* The transitions the selection tries for `event` in a configuration whose
   atomic state is `atomic`, in order, with their count in `*count`: a
   binary search of the state's cells, which are in ascending order of the
   event. */
SCE_ENGINE_LOCAL const uint16_t *candidates_of(const sce_document_tables_t *tables, sce_state_id_t atomic,
                                               sce_event_id_t event, uint16_t *count) {
    const sce_candidate_rows_t *const rows = tables->candidates;
    if (rows == SCE_ENGINE_NULL) {
        sce_engine_fault();
    }
    uint32_t low = rows->first_cell[atomic];
    uint32_t high = rows->first_cell[SCE_ENGINE_CAST(uint32_t, atomic) + 1u];
    while (low < high) {
        const uint32_t middle = low + (high - low) / 2u;
        const sce_candidate_cell_t cell = rows->cells[middle];
        if (cell.event == event) {
            *count = rows->candidates[cell.list];
            return &rows->candidates[SCE_ENGINE_CAST(uint32_t, cell.list) + 1u];
        }
        if (cell.event < event) {
            low = middle + 1u;
        } else {
            high = middle;
        }
    }
    *count = 0u;
    return SCE_ENGINE_NULL;
}

SCE_ENGINE_LOCAL void select_transition_from_rows(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                  sce_event_id_t event, sce_transition_list_t *enabled,
                                                  const sce_workspace_t *workspace) {
    (void)workspace;
    enabled->count = 0u;
    /* The configuration's one atomic state is its last: every other active
       state is one of its ancestors, numbered before it. The empty
       configuration selects nothing. */
    const sce_state_id_t atomic = sce_set_last_to(behaviour->store.configuration, behaviour->store.words, SCE_SET_END);
    if (atomic == SCE_ENGINE_ABSENT) {
        return;
    }
    uint16_t count;
    const uint16_t *const candidates = candidates_of(tables, atomic, event, &count);
    for (uint16_t i = 0u; i < count; ++i) {
        if (sce_engine_guard_holds(behaviour, candidates[i])) {
            sce_engine_add_once(enabled, candidates[i]);
            return;
        }
    }
}

SCE_ENGINE_LOCAL void exit_states_from_rows(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                            const sce_transition_id_t *transitions, uint16_t count,
                                            const sce_workspace_t *workspace) {
    (void)workspace;
    for (uint16_t i = 0u; i < count; ++i) {
        uint16_t length;
        const uint16_t *const path = sce_tables_entry_path(tables, transitions[i], &length);
        if (length == 0u) {
            /* No target: it exits nothing. */
            continue;
        }
        /* Every active state below the domain, or the whole document's when
           the path starts at a top-level state: one range, one call. */
        const sce_state_id_t domain = sce_tables_parent(tables, sce_entry_step_state(path[0]));
        if (domain == SCE_ENGINE_ABSENT) {
            sce_engine_exit_active(behaviour, 0u, SCE_SET_END);
        } else {
            sce_engine_exit_active(behaviour, SCE_ENGINE_CAST(uint32_t, domain) + 1u,
                                   SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, domain)));
        }
    }
}

SCE_ENGINE_LOCAL sce_entered_t enter_states_from_rows(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                      const sce_transition_id_t *transitions, uint16_t count,
                                                      const sce_workspace_t *workspace) {
    (void)workspace;
    sce_entered_t entered;
    entered.states = 0u;
    entered.current = SCE_ENGINE_ABSENT;
    entered.ended_in = SCE_ENGINE_ABSENT;
    for (uint16_t i = 0u; i < count; ++i) {
        uint16_t length;
        const uint16_t *const path = sce_tables_entry_path(tables, transitions[i], &length);
        for (uint16_t step = 0u; step < length; ++step) {
            const sce_state_id_t end = sce_engine_enter_one(tables, behaviour, sce_entry_step_state(path[step]),
                                                            sce_entry_step_by_default(path[step]));
            if (end != SCE_ENGINE_ABSENT) {
                entered.ended_in = end;
            }
        }
        /* The path ends at the atomic state the transition brings the machine
           into, which the general walk reads down the configuration. */
        if (length != 0u) {
            entered.current = sce_entry_step_state(path[length - 1u]);
        }
        entered.states = SCE_ENGINE_CAST(uint16_t, entered.states + length);
    }
    return entered;
}

SCE_ENGINE_TABLE sce_walk_procedures_t sce_engine_row_walk = {
    select_transition_from_rows,
    exit_states_from_rows,
    enter_states_from_rows,
};

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_ROW_WALK_H */
