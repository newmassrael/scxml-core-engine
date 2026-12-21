/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * Appendix D's isInFinalState (docs/adr/0224, sce/engine/procedures.h), a
 * part of its own: a machine asks it only of a `<parallel>`, whose done event
 * waits on every region (`is_in_final_state_of`, c/microstep.jinja2), and the
 * `<parallel>` procedures ask it of each region, so the C image of a machine
 * with no `<parallel>` links none of it.
 */

#ifndef SCE_ENGINE_PROCEDURES_FINAL_STATE_H
#define SCE_ENGINE_PROCEDURES_FINAL_STATE_H

#include <sce/engine/procedures.h>

SCE_ENGINE_BEGIN

SCE_ENGINE_PROC bool sce_engine_in_final_child(const sce_document_tables_t *tables, sce_state_id_t state,
                                               const sce_state_word_t *configuration) {
    const uint32_t last = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, state));
    uint32_t child = SCE_ENGINE_CAST(uint32_t, state) + 1u;
    while (child <= last) {
        if (sce_tables_is_final(tables, SCE_ENGINE_CAST(sce_state_id_t, child)) &&
            sce_set_contains(configuration, SCE_ENGINE_CAST(sce_state_id_t, child))) {
            return true;
        }
        child =
            SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, SCE_ENGINE_CAST(sce_state_id_t, child))) + 1u;
    }
    return false;
}

SCE_ENGINE_PROC bool sce_engine_is_in_final_state(const sce_document_tables_t *tables, sce_state_id_t state,
                                                  const sce_state_word_t *configuration) {
    /* Appendix D's isInFinalState. */
    switch (sce_tables_kind(tables, state)) {
    case SCE_STATE_KIND_COMPOUND:
        return sce_engine_in_final_child(tables, state, configuration);
    case SCE_STATE_KIND_PARALLEL:
        if (tables->parallel == SCE_ENGINE_NULL) {
            sce_engine_fault();
        }
        return tables->parallel->in_final(tables, state, configuration);
    case SCE_STATE_KIND_ATOMIC:
    case SCE_STATE_KIND_FINAL:
    default:
        return false;
    }
}

SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_FINAL_STATE_H */
