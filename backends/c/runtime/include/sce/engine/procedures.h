/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file procedures.h
 * @brief The engine's procedures, whole (docs/adr/0224; docs/adr/0242, the
 *        amendment of 2026-12-21)
 *
 * What the parts share is `sce/engine/procedures_shared.h`. C compiles each
 * part in a unit of its own, so a C unit that includes this header reads the
 * shared declarations alone. C++ reads the body whole: every part, whichever
 * of them a unit names, so each procedure a part calls of another is defined
 * in every unit that calls it. The parts are included here and not at the end
 * of the shared header, since no file includes after code (docs/adr/0236, D1).
 */

#ifndef SCE_ENGINE_PROCEDURES_H
#define SCE_ENGINE_PROCEDURES_H

#include <sce/engine/procedures_shared.h>

#ifdef __cplusplus
#include <sce/engine/procedures_final_state.h>
#include <sce/engine/procedures_general_walk.h>
#include <sce/engine/procedures_history.h>
#include <sce/engine/procedures_microstep.h>
#include <sce/engine/procedures_parallel.h>
#include <sce/engine/procedures_row_walk.h>
#endif

#endif /* SCE_ENGINE_PROCEDURES_H */
