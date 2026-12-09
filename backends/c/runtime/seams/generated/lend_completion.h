// SCE-GENERATED — DO NOT EDIT
// source-hash: bea17dcbe78b6d342ef7d779fe25a0c4f35138544116778b39fdaa433d19b4f8
// source: lend_completion.scxml
// SCE-MAP: lend_completion.scxml:12 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema") */
/* Runtime: none */
/* Event name: link.lend-completion */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_LEND_COMPLETION_H
#define SCE_C_GENERATED_LEND_COMPLETION_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_LEND_COMPLETION 0xbea17dcbe78b6d34ULL

#include <stdint.h>
#include <stdbool.h>
#include "lend_outcome.h"

/* The event this schema types (`sce:event-name`), as a host names it. */
#define LEND_COMPLETION_EVENT_NAME "link.lend-completion"
/* The revision of the schema (`sce:revision`, 1 when the document declares none). */
#define LEND_COMPLETION_REVISION UINT32_C(1)
/* The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every
 * number at its longest spelling. */
#define LEND_COMPLETION_DATA_MAX_LEN UINT64_C(75)
/* The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `_JSON_SCHEMA`. */
#define LEND_COMPLETION_SCHEMA_ID "urn:sce:schema:lend_completion:1"
/* The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved
 * it, a text's in UTF-8 bytes in `x-sce-max-bytes`. Held as its characters, since no string literal of C
 * holds a text of any length. */
static const char LEND_COMPLETION_JSON_SCHEMA[] = {
    '{', '"', '$', 's', 'c', 'h', 'e', 'm', 'a', '"', ':', '"', 'h', 't', 't', 'p',
    's', ':', '/', '/', 'j', 's', 'o', 'n', '-', 's', 'c', 'h', 'e', 'm', 'a', '.',
    'o', 'r', 'g', '/', 'd', 'r', 'a', 'f', 't', '/', '2', '0', '2', '0', '-', '1',
    '2', '/', 's', 'c', 'h', 'e', 'm', 'a', '"', ',', '"', '$', 'i', 'd', '"', ':',
    '"', 'u', 'r', 'n', ':', 's', 'c', 'e', ':', 's', 'c', 'h', 'e', 'm', 'a', ':',
    'l', 'e', 'n', 'd', '_', 'c', 'o', 'm', 'p', 'l', 'e', 't', 'i', 'o', 'n', ':',
    '1', '"', ',', '"', 'x', '-', 's', 'c', 'e', '-', 's', 'o', 'u', 'r', 'c', 'e',
    '-', 'h', 'a', 's', 'h', '"', ':', '"', 'b', 'e', 'a', '1', '7', 'd', 'c', 'b',
    'e', '7', '8', 'b', '6', 'd', '3', '4', '2', 'e', 'f', '7', 'd', '7', '7', '9',
    'f', 'e', '2', '5', 'a', '0', 'c', '4', 'f', '3', '5', '1', '3', '8', '5', '4',
    '4', '1', '1', '6', '7', '7', '8', 'b', '3', '9', 'f', 'd', 'a', 'a', '4', '3',
    '3', 'd', '1', '9', 'b', '4', 'f', '8', '"', ',', '"', 'd', 'e', 's', 'c', 'r',
    'i', 'p', 't', 'i', 'o', 'n', '"', ':', '"', 'x', '-', 's', 'c', 'e', '-', 'm',
    'a', 'x', '-', 'b', 'y', 't', 'e', 's', ' ', 'b', 'o', 'u', 'n', 'd', 's', ' ',
    'a', ' ', 't', 'e', 'x', 't', ' ', 'i', 'n', ' ', 'U', 'T', 'F', '-', '8', ' ',
    'b', 'y', 't', 'e', 's', ';', ' ', 'm', 'a', 'x', 'L', 'e', 'n', 'g', 't', 'h',
    ' ', 'c', 'o', 'u', 'n', 't', 's', ' ', 'c', 'h', 'a', 'r', 'a', 'c', 't', 'e',
    'r', 's', '"', ',', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'o', 'b', 'j', 'e',
    'c', 't', '"', ',', '"', 'p', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"',
    ':', '{', '"', 'o', 'u', 't', 'c', 'o', 'm', 'e', '"', ':', '{', '"', 'e', 'n',
    'u', 'm', '"', ':', '[', '"', 'h', 'e', 'l', 'd', '"', ',', '"', 'd', 'o', 'n',
    'e', '"', ',', '"', 'r', 'e', 'f', 'u', 's', 'e', 'd', '"', ']', '}', ',', '"',
    's', 'l', 'o', 't', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'i',
    'n', 't', 'e', 'g', 'e', 'r', '"', ',', '"', 'm', 'i', 'n', 'i', 'm', 'u', 'm',
    '"', ':', '0', ',', '"', 'm', 'a', 'x', 'i', 'm', 'u', 'm', '"', ':', '4', '2',
    '9', '4', '9', '6', '7', '2', '9', '5', '}', ',', '"', 'g', 'e', 'n', 'e', 'r',
    'a', 't', 'i', 'o', 'n', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"', ':', '"',
    's', 't', 'r', 'i', 'n', 'g', '"', ',', '"', 'p', 'a', 't', 't', 'e', 'r', 'n',
    '"', ':', '"', '^', '(', '0', '|', '[', '1', '-', '9', ']', '[', '0', '-', '9',
    ']', '{', '0', ',', '1', '8', '}', '|', '1', '[', '0', '-', '7', ']', '[', '0',
    '-', '9', ']', '{', '1', '8', '}', '|', '1', '8', '[', '0', '-', '3', ']', '[',
    '0', '-', '9', ']', '{', '1', '7', '}', '|', '1', '8', '4', '[', '0', '-', '3',
    ']', '[', '0', '-', '9', ']', '{', '1', '6', '}', '|', '1', '8', '4', '4', '[',
    '0', '-', '5', ']', '[', '0', '-', '9', ']', '{', '1', '5', '}', '|', '1', '8',
    '4', '4', '6', '[', '0', '-', '6', ']', '[', '0', '-', '9', ']', '{', '1', '4',
    '}', '|', '1', '8', '4', '4', '6', '7', '[', '0', '-', '3', ']', '[', '0', '-',
    '9', ']', '{', '1', '3', '}', '|', '1', '8', '4', '4', '6', '7', '4', '[', '0',
    '-', '3', ']', '[', '0', '-', '9', ']', '{', '1', '2', '}', '|', '1', '8', '4',
    '4', '6', '7', '4', '4', '0', '[', '0', '-', '6', ']', '[', '0', '-', '9', ']',
    '{', '1', '0', '}', '|', '1', '8', '4', '4', '6', '7', '4', '4', '0', '7', '[',
    '0', '-', '2', ']', '[', '0', '-', '9', ']', '{', '9', '}', '|', '1', '8', '4',
    '4', '6', '7', '4', '4', '0', '7', '3', '[', '0', '-', '6', ']', '[', '0', '-',
    '9', ']', '{', '8', '}', '|', '1', '8', '4', '4', '6', '7', '4', '4', '0', '7',
    '3', '7', '0', '[', '0', '-', '8', ']', '[', '0', '-', '9', ']', '{', '6', '}',
    '|', '1', '8', '4', '4', '6', '7', '4', '4', '0', '7', '3', '7', '0', '9', '[',
    '0', '-', '4', ']', '[', '0', '-', '9', ']', '{', '5', '}', '|', '1', '8', '4',
    '4', '6', '7', '4', '4', '0', '7', '3', '7', '0', '9', '5', '[', '0', '-', '4',
    ']', '[', '0', '-', '9', ']', '{', '4', '}', '|', '1', '8', '4', '4', '6', '7',
    '4', '4', '0', '7', '3', '7', '0', '9', '5', '5', '0', '[', '0', '-', '9', ']',
    '{', '3', '}', '|', '1', '8', '4', '4', '6', '7', '4', '4', '0', '7', '3', '7',
    '0', '9', '5', '5', '1', '[', '0', '-', '5', ']', '[', '0', '-', '9', ']', '{',
    '2', '}', '|', '1', '8', '4', '4', '6', '7', '4', '4', '0', '7', '3', '7', '0',
    '9', '5', '5', '1', '6', '0', '[', '0', '-', '9', ']', '|', '1', '8', '4', '4',
    '6', '7', '4', '4', '0', '7', '3', '7', '0', '9', '5', '5', '1', '6', '1', '[',
    '0', '-', '5', ']', ')', '$', '"', '}', '}', ',', '"', 'r', 'e', 'q', 'u', 'i',
    'r', 'e', 'd', '"', ':', '[', '"', 'o', 'u', 't', 'c', 'o', 'm', 'e', '"', ',',
    '"', 's', 'l', 'o', 't', '"', ',', '"', 'g', 'e', 'n', 'e', 'r', 'a', 't', 'i',
    'o', 'n', '"', ']', ',', '"', 'a', 'd', 'd', 'i', 't', 'i', 'o', 'n', 'a', 'l',
    'P', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', 'f', 'a', 'l', 's',
    'e', '}', '\0'
};

typedef struct {
    LendOutcome_t outcome;
    uint32_t slot;
    uint64_t generation;
} LendCompletionPayload_t;

#endif  /* SCE_C_GENERATED_LEND_COMPLETION_H */
