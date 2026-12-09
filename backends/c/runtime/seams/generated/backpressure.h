// SCE-GENERATED — DO NOT EDIT
// source-hash: c2c4fa2cf44944c74cba78d1c883208ea408073a45d10a3f583606b04a293a14
// source: backpressure.scxml
// SCE-MAP: backpressure.scxml:21 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema") */
/* Runtime: none */
/* Event name: link.backpressure */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_C_GENERATED_BACKPRESSURE_H
#define SCE_C_GENERATED_BACKPRESSURE_H

/* The digest of the document this unit is generated from (docs/adr/0174): a unit
 * that names this header by its path is held to it where the two are compiled. */
#define SCE_DOCUMENT_DIGEST_BACKPRESSURE 0xc2c4fa2cf44944c7ULL

#include <stdint.h>
#include <stdbool.h>

/* The event this schema types (`sce:event-name`), as a host names it. */
#define BACKPRESSURE_EVENT_NAME "link.backpressure"
/* The revision of the schema (`sce:revision`, 1 when the document declares none). */
#define BACKPRESSURE_REVISION UINT32_C(1)
/* The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every
 * number at its longest spelling. */
#define BACKPRESSURE_DATA_MAX_LEN UINT64_C(19)
/* The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `_JSON_SCHEMA`. */
#define BACKPRESSURE_SCHEMA_ID "urn:sce:schema:backpressure:1"
/* The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved
 * it, a text's in UTF-8 bytes in `x-sce-max-bytes`. Held as its characters, since no string literal of C
 * holds a text of any length. */
static const char BACKPRESSURE_JSON_SCHEMA[] = {
    '{', '"', '$', 's', 'c', 'h', 'e', 'm', 'a', '"', ':', '"', 'h', 't', 't', 'p',
    's', ':', '/', '/', 'j', 's', 'o', 'n', '-', 's', 'c', 'h', 'e', 'm', 'a', '.',
    'o', 'r', 'g', '/', 'd', 'r', 'a', 'f', 't', '/', '2', '0', '2', '0', '-', '1',
    '2', '/', 's', 'c', 'h', 'e', 'm', 'a', '"', ',', '"', '$', 'i', 'd', '"', ':',
    '"', 'u', 'r', 'n', ':', 's', 'c', 'e', ':', 's', 'c', 'h', 'e', 'm', 'a', ':',
    'b', 'a', 'c', 'k', 'p', 'r', 'e', 's', 's', 'u', 'r', 'e', ':', '1', '"', ',',
    '"', 'x', '-', 's', 'c', 'e', '-', 's', 'o', 'u', 'r', 'c', 'e', '-', 'h', 'a',
    's', 'h', '"', ':', '"', 'c', '2', 'c', '4', 'f', 'a', '2', 'c', 'f', '4', '4',
    '9', '4', '4', 'c', '7', '4', 'c', 'b', 'a', '7', '8', 'd', '1', 'c', '8', '8',
    '3', '2', '0', '8', 'e', 'a', '4', '0', '8', '0', '7', '3', 'a', '4', '5', 'd',
    '1', '0', 'a', '3', 'f', '5', '8', '3', '6', '0', '6', 'b', '0', '4', 'a', '2',
    '9', '3', 'a', '1', '4', '"', ',', '"', 'd', 'e', 's', 'c', 'r', 'i', 'p', 't',
    'i', 'o', 'n', '"', ':', '"', 'x', '-', 's', 'c', 'e', '-', 'm', 'a', 'x', '-',
    'b', 'y', 't', 'e', 's', ' ', 'b', 'o', 'u', 'n', 'd', 's', ' ', 'a', ' ', 't',
    'e', 'x', 't', ' ', 'i', 'n', ' ', 'U', 'T', 'F', '-', '8', ' ', 'b', 'y', 't',
    'e', 's', ';', ' ', 'm', 'a', 'x', 'L', 'e', 'n', 'g', 't', 'h', ' ', 'c', 'o',
    'u', 'n', 't', 's', ' ', 'c', 'h', 'a', 'r', 'a', 'c', 't', 'e', 'r', 's', '"',
    ',', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'o', 'b', 'j', 'e', 'c', 't', '"',
    ',', '"', 'p', 'r', 'o', 'p', 'e', 'r', 't', 'i', 'e', 's', '"', ':', '{', '"',
    'l', 'o', 's', 't', '"', ':', '{', '"', 't', 'y', 'p', 'e', '"', ':', '"', 'i',
    'n', 't', 'e', 'g', 'e', 'r', '"', ',', '"', 'm', 'i', 'n', 'i', 'm', 'u', 'm',
    '"', ':', '0', ',', '"', 'm', 'a', 'x', 'i', 'm', 'u', 'm', '"', ':', '4', '2',
    '9', '4', '9', '6', '7', '2', '9', '5', '}', '}', ',', '"', 'r', 'e', 'q', 'u',
    'i', 'r', 'e', 'd', '"', ':', '[', '"', 'l', 'o', 's', 't', '"', ']', ',', '"',
    'a', 'd', 'd', 'i', 't', 'i', 'o', 'n', 'a', 'l', 'P', 'r', 'o', 'p', 'e', 'r',
    't', 'i', 'e', 's', '"', ':', 'f', 'a', 'l', 's', 'e', '}', '\0'
};

typedef struct {
    uint32_t lost;
} BackpressurePayload_t;

#endif  /* SCE_C_GENERATED_BACKPRESSURE_H */
