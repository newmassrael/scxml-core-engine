// SCE-GENERATED — DO NOT EDIT
// source-hash: c1115fc35f7c4089ac642d9a1f71264ca633c52764b13c4d4f7c5562288f7b30
// source: link_refusal.scxml
// SCE-MAP: link_refusal.scxml:30 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema") */
/* Runtime: none */
/* Event name: link.refused */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_LINK_REFUSAL_H
#define SCE_C_GENERATED_LINK_REFUSAL_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_LINK_REFUSAL 0xc1115fc35f7c4089ULL

#include <stdint.h>
#include <stdbool.h>
#include "refusal_reason.h"

/* The event this schema types (`sce:event-name`), as a host names it. */
#define LINK_REFUSAL_EVENT_NAME "link.refused"
/* The revision of the schema (`sce:revision`, 1 when the document declares none). */
#define LINK_REFUSAL_REVISION UINT32_C(1)
/* The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every
 * number at its longest spelling. */
#define LINK_REFUSAL_DATA_MAX_LEN UINT64_C(90)
/* The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `_JSON_SCHEMA`. */
#define LINK_REFUSAL_SCHEMA_ID "urn:sce:schema:link_refusal:1"
/* The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved
 * it, a text's in UTF-8 bytes in `x-sce-max-bytes`. Held as its characters, since no string literal of C
 * holds a text of any length. */
static const char LINK_REFUSAL_JSON_SCHEMA[] = {
    '{', '"', '$', 's', 'c', 'h', 'e', 'm', 'a', '"', ':', '"', 'h', 't', 't', 'p',
    's', ':', '/', '/', 'j', 's', 'o', 'n', '-', 's', 'c', 'h', 'e', 'm', 'a', '.',
    'o', 'r', 'g', '/', 'd', 'r', 'a', 'f', 't', '/', '2', '0', '2', '0', '-', '1',
    '2', '/', 's', 'c', 'h', 'e', 'm', 'a', '"', ',', '"', '$', 'i', 'd', '"', ':',
    '"', 'u', 'r', 'n', ':', 's', 'c', 'e', ':', 's', 'c', 'h', 'e', 'm', 'a', ':',
    'l', 'i', 'n', 'k', '_', 'r', 'e', 'f', 'u', 's', 'a', 'l', ':', '1', '"', ',',
    '"', 'x', '-', 's', 'c', 'e', '-', 's', 'o', 'u', 'r', 'c', 'e', '-', 'h', 'a',
    's', 'h', '"', ':', '"', 'c', '1', '1', '1', '5', 'f', 'c', '3', '5', 'f', '7',
    'c', '4', '0', '8', '9', 'a', 'c', '6', '4', '2', 'd', '9', 'a', '1', 'f', '7',
    '1', '2', '6', '4', 'c', 'a', '6', '3', '3', 'c', '5', '2', '7', '6', '4', 'b',
    '1', '3', 'c', '4', 'd', '4', 'f', '7', 'c', '5', '5', '6', '2', '2', '8', '8',
    'f', '7', 'b', '3', '0', '"', ',', '"', 'd', 'e', 's', 'c', 'r', 'i', 'p', 't',
    'i', 'o', 'n', '"', ':', '"', 'x', '-', 's', 'c', 'e', '-', 'm', 'a', 'x', '-',
    'b', 'y', 't', 'e', 's', ' ', 'b', 'o', 'u', 'n', 'd', 's', ' ', 'a', ' ', 't',
    'e', 'x', 't', ' ', 'i', 'n', ' ', 'U', 'T', 'F', '-', '8', ' ', 'b', 'y', 't',
    'e', 's', ';', ' ', 'm', 'a', 'x', 'L', 'e', 'n', 'g', 't', 'h', ' ', 'c', 'o',
    'u', 'n', 't', 's', ' ', 'c', 'h', 'a', 'r', 'a', 'c', 't', 'e', 'r', 's', '"',
    ',', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'o', 'b', 'j', 'e', 'c', 't', '"',
    ',', '"', 'p', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', '{', '"',
    'r', 'e', 'a', 's', 'o', 'n', '"', ':', '{', '"', 'e', 'n', 'u', 'm', '"', ':',
    '[', '"', 'o', 'v', 'e', 'r', 's', 'i', 'z', 'e', '"', ',', '"', 'u', 'n', 'm',
    'a', 't', 'c', 'h', 'e', 'd', '"', ',', '"', 'n', 'e', 'e', 'd', 'M', 'o', 'r',
    'e', 'B', 'y', 't', 'e', 's', '"', ',', '"', 'l', 'e', 'n', 'g', 't', 'h', 'O',
    'u', 't', 'O', 'f', 'R', 'a', 'n', 'g', 'e', '"', ',', '"', 't', 'o', 'o', 'M',
    'a', 'n', 'y', 'E', 'l', 'e', 'm', 'e', 'n', 't', 's', '"', ',', '"', 'v', 'l',
    'e', 'W', 'i', 'd', 't', 'h', 'O', 'v', 'e', 'r', 'f', 'l', 'o', 'w', '"', ',',
    '"', 'i', 'n', 'v', 'a', 'l', 'i', 'd', 'U', 't', 'f', '8', '"', ',', '"', 'u',
    'n', 'd', 'e', 'c', 'l', 'a', 'r', 'e', 'd', 'E', 'n', 'u', 'm', 'V', 'a', 'l',
    'u', 'e', '"', ',', '"', 'c', 'a', 'p', 'a', 'c', 'i', 't', 'y', 'E', 'x', 'c',
    'e', 'e', 'd', 'e', 'd', '"', ',', '"', 'v', 'a', 'r', 'i', 'a', 'n', 't', 'A',
    'r', 'm', 'N', 'o', 't', 'B', 'u', 'i', 'l', 't', '"', ',', '"', 'f', 'i', 'x',
    'e', 'd', 'V', 'a', 'l', 'u', 'e', 'M', 'i', 's', 'm', 'a', 't', 'c', 'h', '"',
    ',', '"', 'v', 'a', 'l', 'u', 'e', 'O', 'u', 't', 'O', 'f', 'R', 'a', 'n', 'g',
    'e', '"', ',', '"', 'b', 'y', 't', 'e', 's', 'A', 'l', 'l', 'Z', 'e', 'r', 'o',
    '"', ',', '"', 'c', 'b', 'o', 'r', 'M', 'a', 'l', 'f', 'o', 'r', 'm', 'e', 'd',
    '"', ',', '"', 'c', 'b', 'o', 'r', 'W', 'r', 'o', 'n', 'g', 'T', 'y', 'p', 'e',
    '"', ',', '"', 'c', 'b', 'o', 'r', 'D', 'u', 'p', 'l', 'i', 'c', 'a', 't', 'e',
    'K', 'e', 'y', '"', ',', '"', 'c', 'b', 'o', 'r', 'U', 'n', 'k', 'n', 'o', 'w',
    'n', 'V', 'a', 'r', 'i', 'a', 'n', 't', '"', ',', '"', 'c', 'b', 'o', 'r', 'U',
    'n', 'i', 'o', 'n', 'E', 'n', 't', 'r', 'i', 'e', 's', '"', ',', '"', 'c', 'b',
    'o', 'r', 'R', 'e', 'q', 'u', 'i', 'r', 'e', 'd', 'K', 'e', 'y', 'M', 'i', 's',
    's', 'i', 'n', 'g', '"', ',', '"', 'c', 'b', 'o', 'r', 'W', 'r', 'o', 'n', 'g',
    'L', 'e', 'n', 'g', 't', 'h', '"', ',', '"', 'c', 'b', 'o', 'r', 'T', 'o', 'o',
    'D', 'e', 'e', 'p', '"', ',', '"', 'c', 'b', 'o', 'r', 'O', 'u', 't', 'O', 'f',
    'R', 'a', 'n', 'g', 'e', '"', ',', '"', 'l', 'i', 'n', 'e', 'M', 'a', 'l', 'f',
    'o', 'r', 'm', 'e', 'd', '"', ',', '"', 'l', 'i', 'n', 'e', 'R', 'e', 'q', 'u',
    'i', 'r', 'e', 'd', 'M', 'i', 's', 's', 'i', 'n', 'g', '"', ',', '"', 'l', 'i',
    'n', 'e', 'T', 'o', 'o', 'M', 'a', 'n', 'y', '"', ',', '"', 'l', 'i', 'n', 'e',
    'T', 'o', 'o', 'L', 'o', 'n', 'g', '"', ',', '"', 'l', 'i', 'n', 'e', 'B', 'a',
    'd', 'E', 's', 'c', 'a', 'p', 'e', '"', ',', '"', 'l', 'i', 'n', 'e', 'B', 'a',
    'd', 'V', 'a', 'l', 'u', 'e', '"', ',', '"', 'o', 't', 'h', 'e', 'r', '"', ',',
    '"', 't', 'a', 'g', 'R', 'e', 'f', 'u', 's', 'e', 'd', '"', ',', '"', 't', 'a',
    'g', 'U', 'n', 'm', 'a', 't', 'c', 'h', 'e', 'd', '"', ']', '}', ',', '"', 'o',
    'f', 'f', 's', 'e', 't', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"', ':', '"',
    'i', 'n', 't', 'e', 'g', 'e', 'r', '"', ',', '"', 'm', 'i', 'n', 'i', 'm', 'u',
    'm', '"', ':', '0', ',', '"', 'm', 'a', 'x', 'i', 'm', 'u', 'm', '"', ':', '4',
    '2', '9', '4', '9', '6', '7', '2', '9', '5', '}', ',', '"', 'c', 'l', 'o', 's',
    'e', 's', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'b', 'o', 'o',
    'l', 'e', 'a', 'n', '"', '}', ',', '"', 'u', 'n', 't', 'o', 'l', 'd', '"', ':',
    '{', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'i', 'n', 't', 'e', 'g', 'e', 'r',
    '"', ',', '"', 'm', 'i', 'n', 'i', 'm', 'u', 'm', '"', ':', '0', ',', '"', 'm',
    'a', 'x', 'i', 'm', 'u', 'm', '"', ':', '4', '2', '9', '4', '9', '6', '7', '2',
    '9', '5', '}', '}', ',', '"', 'r', 'e', 'q', 'u', 'i', 'r', 'e', 'd', '"', ':',
    '[', '"', 'r', 'e', 'a', 's', 'o', 'n', '"', ',', '"', 'o', 'f', 'f', 's', 'e',
    't', '"', ',', '"', 'c', 'l', 'o', 's', 'e', 's', '"', ',', '"', 'u', 'n', 't',
    'o', 'l', 'd', '"', ']', ',', '"', 'a', 'd', 'd', 'i', 't', 'i', 'o', 'n', 'a',
    'l', 'P', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', 'f', 'a', 'l',
    's', 'e', '}', '\0'
};

typedef struct {
    RefusalReason_t reason;
    uint32_t offset;
    bool closes;
    uint32_t untold;
} LinkRefusalPayload_t;

#endif  /* SCE_C_GENERATED_LINK_REFUSAL_H */
