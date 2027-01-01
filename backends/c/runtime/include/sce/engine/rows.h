/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file rows.h
 * @brief The row macros a C11 table is written with (docs/adr/0224)
 *
 * A C table is a static initializer, which only a macro can compute in, so
 * these take arguments. C++ writes the same names as `constexpr` functions
 * (`sce/engine/tables.h`) and includes nothing of this header, which is why
 * the rule set of docs/adr/0236 (D1), which forbids a macro with arguments,
 * does not reach it: no generated C++ file includes it (the amendment of
 * 2027-01-01 on headers that are also C11).
 */

#ifndef SCE_ENGINE_ROWS_H
#define SCE_ENGINE_ROWS_H

#include <sce/engine/tables.h>

#ifdef __cplusplus
#error "sce/engine/rows.h is the C11 spelling of the rows; C++ reads them from sce/engine/tables.h"
#endif

/** A state row, as the generator writes one. */
#define SCE_STATE_ROW(parent, kind, last_descendant, initial)                                                          \
    {(uint16_t)(parent), (uint16_t)(last_descendant), (uint16_t)(((unsigned)(kind) << 14u) | (unsigned)(initial))}

/** A history row, as the generator writes one; `deep` is 0 or 1. */
#define SCE_HISTORY_ROW(parent, default_transition, deep)                                                              \
    {(uint16_t)((unsigned)(parent) | ((unsigned)(deep) << 15u)), (uint16_t)(default_transition)}

/** A target that names a state. */
#define SCE_TARGET_STATE(state) ((sce_target_t)(state))
/** A target that names a `<history>`. */
#define SCE_TARGET_HISTORY(history) ((sce_target_t)((unsigned)(history) | 0x8000u))
/** A row's targets when they are the list at `position` of the pool. */
#define SCE_TARGET_LIST(position) ((sce_target_t)((unsigned)(position) | 0x4000u))
/** The first entry of a list in the pool: how many targets follow it. */
#define SCE_TARGET_COUNT(count) ((sce_target_t)(count))

/** A transition row, as the generator writes one; `internal` and `has_content` are 0 or 1. */
#define SCE_TRANSITION_ROW(source, targets, internal, has_content)                                                     \
    {(uint16_t)((unsigned)(source) | ((unsigned)(internal) << 15u) | ((unsigned)(has_content) << 14u)),                \
     (sce_target_t)(targets)}

/** One state of an entry path (docs/adr/0125), as the generator writes one; `by_default` is 0 or 1. */
#define SCE_ENTRY_STEP(state, by_default) ((uint16_t)((unsigned)(state) | ((unsigned)(by_default) << 15u)))

#endif /* SCE_ENGINE_ROWS_H */
