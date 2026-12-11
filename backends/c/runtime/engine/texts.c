/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The one body every cold text of a program is read through, and the texts
 * every machine shares (docs/adr/0224, sce/engine/texts.h).
 */

#include <sce/engine/texts.h>
#include <sce/text.h>

const char *sce_engine_text_at(const char *texts, uint32_t count, uint32_t index) {
    if (index >= count) {
        return "";
    }
    const char *at = texts;
    for (uint32_t skipped = 0u; skipped < index; ++skipped) {
        at += sce_text_length(at) + 1u;
    }
    return at;
}

bool sce_engine_text_index(const char *texts, uint32_t count, const char *text, uint32_t *index) {
    const char *at = texts;
    for (uint32_t i = 0u; i < count; ++i) {
        if (sce_text_compare(at, text) == 0) {
            *index = i;
            return true;
        }
        at += sce_text_length(at) + 1u;
    }
    return false;
}

/* In the order of their numbers (sce/engine/texts.h). Each text is a literal of
   its own, so a NUL that closes one cannot run into the next. */
static const char k_configuration_rejections[] =
    "accepted\0"
    "the configuration is empty; a machine is never in nothing\0"
    "a state appears twice\0"
    "a state is present whose parent is not, so the set is not ancestor-closed\0"
    "a configuration closes on exactly one root (W3C SCXML 3.11)\0"
    "a compound state holds exactly one active child (W3C SCXML 3.11)\0"
    "a <parallel> holds every region and one is missing (W3C SCXML 3.11)\0"
    "a <parallel> holds every region and nothing else (W3C SCXML 3.11)\0"
    "an atomic state has a child in the set\0"
    "a value outside this document's state enumeration";

const char *sce_engine_configuration_rejection_text(uint32_t rejection) {
    if (rejection >= SCE_ENGINE_CONFIGURATION_REJECTIONS) {
        return "unknown";
    }
    return sce_engine_text_at(k_configuration_rejections, SCE_ENGINE_CONFIGURATION_REJECTIONS, rejection);
}
