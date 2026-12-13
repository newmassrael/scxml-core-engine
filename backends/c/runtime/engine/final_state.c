/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * Appendix D's isInFinalState (docs/adr/0224), a unit of its own: a machine
 * asks it only of a `<parallel>`, whose done event waits on every region
 * (`is_in_final_state_of`, c/microstep.jinja2), and the `<parallel>`
 * procedures ask it of each region, so the image of a machine with no
 * `<parallel>` links none of it.
 */

#include "engine_internal.h"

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
