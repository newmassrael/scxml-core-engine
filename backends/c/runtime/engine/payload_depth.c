/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The depth a delivery's JSON text opens containers to, and the refusal of one
 * past the depth such a text is read to (docs/adr/0224, section 12,
 * sce/engine/payload_depth.h): linked by the image of a machine whose events
 * carry typed data, and by no other.
 */

#include <sce/engine/payload_depth.h>

#include <stddef.h>

const char sce_payload_refuse_data_too_deep[sizeof(SCE_PAYLOAD_DATA_TOO_DEEP_TEXT)] = SCE_PAYLOAD_DATA_TOO_DEEP_TEXT;

const char *sce_engine_payload_past_depth(const char *text, uint32_t depth) {
    uint32_t open = 0u;
    for (const char *p = text; *p != '\0'; ++p) {
        if (*p == '"') {
            ++p;
            while (*p != '\0' && *p != '"') {
                p += (*p == '\\' && p[1] != '\0') ? 2 : 1;
            }
            if (*p == '\0') {
                return NULL;
            }
        } else if (*p == '{' || *p == '[') {
            if (open >= depth) {
                return p;
            }
            ++open;
        } else if ((*p == '}' || *p == ']') && open > 0u) {
            --open;
        }
    }
    return NULL;
}
