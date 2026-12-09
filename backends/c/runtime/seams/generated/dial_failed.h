// SCE-GENERATED — DO NOT EDIT
// source-hash: c27502d1ccc5e4e17bf8f3584732cc3b0e523d07d0909ad0d95f08c341d4f073
// source: dial_failed.scxml
// SCE-MAP: dial_failed.scxml:15 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema") */
/* Runtime: none */
/* Event name: link.dial-failed */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_DIAL_FAILED_H
#define SCE_C_GENERATED_DIAL_FAILED_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_DIAL_FAILED 0xc27502d1ccc5e4e1ULL

#include <stdint.h>
#include <stdbool.h>
#include "dial_cause.h"

/* The event this schema types (`sce:event-name`), as a host names it. */
#define DIAL_FAILED_EVENT_NAME "link.dial-failed"
/* The revision of the schema (`sce:revision`, 1 when the document declares none). */
#define DIAL_FAILED_REVISION UINT32_C(1)
/* The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every
 * number at its longest spelling. */
#define DIAL_FAILED_DATA_MAX_LEN UINT64_C(44)
/* The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `_JSON_SCHEMA`. */
#define DIAL_FAILED_SCHEMA_ID "urn:sce:schema:dial_failed:1"
/* The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved
 * it, a text's in UTF-8 bytes in `x-sce-max-bytes`. Held as its characters, since no string literal of C
 * holds a text of any length. */
static const char DIAL_FAILED_JSON_SCHEMA[] = {
    '{', '"', '$', 's', 'c', 'h', 'e', 'm', 'a', '"', ':', '"', 'h', 't', 't', 'p',
    's', ':', '/', '/', 'j', 's', 'o', 'n', '-', 's', 'c', 'h', 'e', 'm', 'a', '.',
    'o', 'r', 'g', '/', 'd', 'r', 'a', 'f', 't', '/', '2', '0', '2', '0', '-', '1',
    '2', '/', 's', 'c', 'h', 'e', 'm', 'a', '"', ',', '"', '$', 'i', 'd', '"', ':',
    '"', 'u', 'r', 'n', ':', 's', 'c', 'e', ':', 's', 'c', 'h', 'e', 'm', 'a', ':',
    'd', 'i', 'a', 'l', '_', 'f', 'a', 'i', 'l', 'e', 'd', ':', '1', '"', ',', '"',
    'x', '-', 's', 'c', 'e', '-', 's', 'o', 'u', 'r', 'c', 'e', '-', 'h', 'a', 's',
    'h', '"', ':', '"', 'c', '2', '7', '5', '0', '2', 'd', '1', 'c', 'c', 'c', '5',
    'e', '4', 'e', '1', '7', 'b', 'f', '8', 'f', '3', '5', '8', '4', '7', '3', '2',
    'c', 'c', '3', 'b', '0', 'e', '5', '2', '3', 'd', '0', '7', 'd', '0', '9', '0',
    '9', 'a', 'd', '0', 'd', '9', '5', 'f', '0', '8', 'c', '3', '4', '1', 'd', '4',
    'f', '0', '7', '3', '"', ',', '"', 'd', 'e', 's', 'c', 'r', 'i', 'p', 't', 'i',
    'o', 'n', '"', ':', '"', 'x', '-', 's', 'c', 'e', '-', 'm', 'a', 'x', '-', 'b',
    'y', 't', 'e', 's', ' ', 'b', 'o', 'u', 'n', 'd', 's', ' ', 'a', ' ', 't', 'e',
    'x', 't', ' ', 'i', 'n', ' ', 'U', 'T', 'F', '-', '8', ' ', 'b', 'y', 't', 'e',
    's', ';', ' ', 'm', 'a', 'x', 'L', 'e', 'n', 'g', 't', 'h', ' ', 'c', 'o', 'u',
    'n', 't', 's', ' ', 'c', 'h', 'a', 'r', 'a', 'c', 't', 'e', 'r', 's', '"', ',',
    '"', 't', 'y', 'p', 'e', '"', ':', '"', 'o', 'b', 'j', 'e', 'c', 't', '"', ',',
    '"', 'p', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', '{', '"', 'c',
    'a', 'u', 's', 'e', '"', ':', '{', '"', 'e', 'n', 'u', 'm', '"', ':', '[', '"',
    'u', 'n', 'r', 'e', 's', 'o', 'l', 'v', 'e', 'd', '"', ',', '"', 'u', 'n', 'r',
    'e', 'a', 'c', 'h', 'a', 'b', 'l', 'e', '"', ',', '"', 'r', 'e', 'f', 'u', 's',
    'e', 'd', '"', ',', '"', 'u', 'n', 's', 'u', 'p', 'p', 'o', 'r', 't', 'e', 'd',
    '"', ',', '"', 'i', 'n', 'v', 'a', 'l', 'i', 'd', 'L', 'o', 'c', 'a', 't', 'o',
    'r', '"', ',', '"', 'r', 'e', 's', 'o', 'u', 'r', 'c', 'e', 's', '"', ',', '"',
    'd', 'e', 'a', 'd', 'l', 'i', 'n', 'e', '"', ',', '"', 'o', 't', 'h', 'e', 'r',
    '"', ']', '}', ',', '"', 'r', 'e', 't', 'r', 'i', 'a', 'b', 'l', 'e', '"', ':',
    '{', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'b', 'o', 'o', 'l', 'e', 'a', 'n',
    '"', '}', '}', ',', '"', 'r', 'e', 'q', 'u', 'i', 'r', 'e', 'd', '"', ':', '[',
    '"', 'c', 'a', 'u', 's', 'e', '"', ',', '"', 'r', 'e', 't', 'r', 'i', 'a', 'b',
    'l', 'e', '"', ']', ',', '"', 'a', 'd', 'd', 'i', 't', 'i', 'o', 'n', 'a', 'l',
    'P', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', 'f', 'a', 'l', 's',
    'e', '}', '\0'
};

typedef struct {
    DialCause_t cause;
    bool retriable;
} DialFailedPayload_t;

#endif  /* SCE_C_GENERATED_DIAL_FAILED_H */
