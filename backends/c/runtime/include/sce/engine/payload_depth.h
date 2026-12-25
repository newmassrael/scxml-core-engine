/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file payload_depth.h
 * @brief How deep the JSON text of a delivery opens containers, decided by one
 *        walk for every C11 machine of a program (docs/adr/0224, section 12)
 *
 * A machine whose events carry typed data refuses a delivery whose text opens
 * a container past the depth a JSON text is read to, before it says anything
 * else of the text (docs/adr/0087, the amendment of 2026-12-25). The walk that
 * finds the container asks nothing of a schema, and the sentence that refuses
 * it names no field, so both are the same for every machine and stand once in
 * a program, here. The reader that asks for them, `sce/event_payload.h`, is
 * compiled into each machine, and nothing but that reader names them: the
 * image of a machine whose events carry no data links neither.
 *
 * Freestanding and allocation-free (docs/adr/0110).
 */

#ifndef SCE_ENGINE_PAYLOAD_DEPTH_H
#define SCE_ENGINE_PAYLOAD_DEPTH_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** The sentence below, as a literal: what the size of its array is read from. */
#define SCE_PAYLOAD_DATA_TOO_DEEP_TEXT "the event's data opens a container deeper than a JSON text is read to"

/**
 * The refusal of a delivery whose text opens a container past the depth any
 * JSON text is read to (SCE_JSON_MAX_DEPTH, `sce/text.h`), whatever the
 * schema. It is one of the sentences of `sce/event_payload.h`, which are told
 * from one another by their storage; this one's is one in a program.
 */
extern const char sce_payload_refuse_data_too_deep[sizeof(SCE_PAYLOAD_DATA_TOO_DEEP_TEXT)];

/**
 * The bracket of the first container `text` opens inside `depth` others, or
 * NULL when it opens none so deep: the walk `sce_payload_lift_too_deep`
 * (`sce/event_payload.h`) describes, over the brackets alone. The refused
 * container stands in exactly `depth` others.
 */
const char *sce_engine_payload_past_depth(const char *text, uint32_t depth);

#ifdef __cplusplus
}
#endif

#endif /* SCE_ENGINE_PAYLOAD_DEPTH_H */
