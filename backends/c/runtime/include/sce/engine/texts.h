/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file texts.h
 * @brief The cold texts of every C11 machine of a program, read through one
 *        body (docs/adr/0224)
 *
 * A text a machine hands its host only when asked (a state's name, an event's
 * name in a trace, why a configuration was refused) is cold: no macrostep
 * reads it. Each machine used to print one `switch` that returned a literal
 * for each case, a body per text and a copy of every body in every machine.
 * The texts are now data: a machine packs its own (the names of its states and
 * its events) into one array, each text closed by a NUL, and reads the one it
 * wants at its number through the body below; the texts every machine shares
 * (the rejections of a configuration) are packed once, here. The warning of a
 * clock the host does not own is written once too, but beside the polling
 * (`sce/engine/loop.h`), the only unit whose machines have the door that
 * gives it.
 *
 * Freestanding and allocation-free (docs/adr/0110).
 */

#ifndef SCE_ENGINE_TEXTS_H
#define SCE_ENGINE_TEXTS_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * The text at `index` of the `count` texts packed in `texts`, each closed by
 * a NUL; the empty text when `index` is past the last.
 */
const char *sce_engine_text_at(const char *texts, uint32_t count, uint32_t index);

/**
 * The index of the first of the `count` texts packed in `texts` that is
 * `text`, written to `*index`; false, and `*index` untouched, when none is.
 */
bool sce_engine_text_index(const char *texts, uint32_t count, const char *text, uint32_t *index);

/**
 * The rejections of a configuration every machine shares (the rules of a
 * legal configuration the specification states, and a state outside the
 * document's enumeration), by the
 * number a machine's `_configuration_rejection_t` gives them: 0 accepted, 1
 * empty, 2 a duplicate, 3 an ancestor missing, 4 the root count, 5 a compound
 * state's child count, 6 a region missing, 7 a `<parallel>`'s child count, 8
 * an atomic state with a child, 9 an unknown state. A machine numbers its own
 * rejections from `SCE_ENGINE_CONFIGURATION_REJECTIONS` on.
 */
#define SCE_ENGINE_CONFIGURATION_REJECTIONS 10u

/**
 * The text of the shared rejection `rejection`; "unknown" for a number past
 * them, which no machine gives one of its own without its own text.
 */
const char *sce_engine_configuration_rejection_text(uint32_t rejection);

#ifdef __cplusplus
}
#endif

#endif /* SCE_ENGINE_TEXTS_H */
