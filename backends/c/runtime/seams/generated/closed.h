// SCE-GENERATED — DO NOT EDIT
// source-hash: 707bf9d7cc2da9f44e29af79d4d155619c4f6e6dc1bc1003a5074c9f5c136220
// source: closed.scxml
// SCE-MAP: closed.scxml:14 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema") */
/* Runtime: none */
/* Event name: link.closed */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_CLOSED_H
#define SCE_C_GENERATED_CLOSED_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_CLOSED 0x707bf9d7cc2da9f4ULL

#include <stdint.h>
#include <stdbool.h>
#include "close_reason.h"

/* The event this schema types (`sce:event-name`), as a host names it. */
#define CLOSED_EVENT_NAME "link.closed"
/* The revision of the schema (`sce:revision`, 1 when the document declares none). */
#define CLOSED_REVISION UINT32_C(1)
/* The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every
 * number at its longest spelling. */
#define CLOSED_DATA_MAX_LEN UINT64_C(42)
/* The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `_JSON_SCHEMA`. */
#define CLOSED_SCHEMA_ID "urn:sce:schema:closed:1"
/* The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved
 * it, a text's in UTF-8 bytes in `x-sce-max-bytes`. Held as its characters, since no string literal of C
 * holds a text of any length. */
static const char CLOSED_JSON_SCHEMA[] = {
    '{', '"', '$', 's', 'c', 'h', 'e', 'm', 'a', '"', ':', '"', 'h', 't', 't', 'p',
    's', ':', '/', '/', 'j', 's', 'o', 'n', '-', 's', 'c', 'h', 'e', 'm', 'a', '.',
    'o', 'r', 'g', '/', 'd', 'r', 'a', 'f', 't', '/', '2', '0', '2', '0', '-', '1',
    '2', '/', 's', 'c', 'h', 'e', 'm', 'a', '"', ',', '"', '$', 'i', 'd', '"', ':',
    '"', 'u', 'r', 'n', ':', 's', 'c', 'e', ':', 's', 'c', 'h', 'e', 'm', 'a', ':',
    'c', 'l', 'o', 's', 'e', 'd', ':', '1', '"', ',', '"', 'x', '-', 's', 'c', 'e',
    '-', 's', 'o', 'u', 'r', 'c', 'e', '-', 'h', 'a', 's', 'h', '"', ':', '"', '7',
    '0', '7', 'b', 'f', '9', 'd', '7', 'c', 'c', '2', 'd', 'a', '9', 'f', '4', '4',
    'e', '2', '9', 'a', 'f', '7', '9', 'd', '4', 'd', '1', '5', '5', '6', '1', '9',
    'c', '4', 'f', '6', 'e', '6', 'd', 'c', '1', 'b', 'c', '1', '0', '0', '3', 'a',
    '5', '0', '7', '4', 'c', '9', 'f', '5', 'c', '1', '3', '6', '2', '2', '0', '"',
    ',', '"', 'd', 'e', 's', 'c', 'r', 'i', 'p', 't', 'i', 'o', 'n', '"', ':', '"',
    'x', '-', 's', 'c', 'e', '-', 'm', 'a', 'x', '-', 'b', 'y', 't', 'e', 's', ' ',
    'b', 'o', 'u', 'n', 'd', 's', ' ', 'a', ' ', 't', 'e', 'x', 't', ' ', 'i', 'n',
    ' ', 'U', 'T', 'F', '-', '8', ' ', 'b', 'y', 't', 'e', 's', ';', ' ', 'm', 'a',
    'x', 'L', 'e', 'n', 'g', 't', 'h', ' ', 'c', 'o', 'u', 'n', 't', 's', ' ', 'c',
    'h', 'a', 'r', 'a', 'c', 't', 'e', 'r', 's', '"', ',', '"', 't', 'y', 'p', 'e',
    '"', ':', '"', 'o', 'b', 'j', 'e', 'c', 't', '"', ',', '"', 'p', 'r', 'o', 'p',
    'e', 'r', 't', 'i', 'e', 's', '"', ':', '{', '"', 'r', 'e', 'a', 's', 'o', 'n',
    '"', ':', '{', '"', 'e', 'n', 'u', 'm', '"', ':', '[', '"', 'a', 's', 'k', 'e',
    'd', '"', ',', '"', 'd', 'i', 's', 'c', 'a', 'r', 'd', 'e', 'd', '"', ',', '"',
    'p', 'e', 'e', 'r', '"', ',', '"', 'h', 'o', 's', 't', '"', ',', '"', 'u', 'n',
    'c', 'l', 'a', 'i', 'm', 'e', 'd', '"', ',', '"', 'r', 'e', 's', 't', 'o', 'r',
    'e', 'd', '"', ',', '"', 'd', 'r', 'o', 'p', 'p', 'e', 'd', '"', ']', '}', ',',
    '"', 'u', 'n', 's', 'e', 'n', 't', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"',
    ':', '"', 'i', 'n', 't', 'e', 'g', 'e', 'r', '"', ',', '"', 'm', 'i', 'n', 'i',
    'm', 'u', 'm', '"', ':', '0', ',', '"', 'm', 'a', 'x', 'i', 'm', 'u', 'm', '"',
    ':', '4', '2', '9', '4', '9', '6', '7', '2', '9', '5', '}', '}', ',', '"', 'r',
    'e', 'q', 'u', 'i', 'r', 'e', 'd', '"', ':', '[', '"', 'r', 'e', 'a', 's', 'o',
    'n', '"', ',', '"', 'u', 'n', 's', 'e', 'n', 't', '"', ']', ',', '"', 'a', 'd',
    'd', 'i', 't', 'i', 'o', 'n', 'a', 'l', 'P', 'r', 'o', 'p', 'e', 'r', 't', 'i',
    'e', 's', '"', ':', 'f', 'a', 'l', 's', 'e', '}', '\0'
};

typedef struct {
    CloseReason_t reason;
    uint32_t unsent;
} ClosedPayload_t;

#endif  /* SCE_C_GENERATED_CLOSED_H */
