// SCE-GENERATED — DO NOT EDIT
// source-hash: b782743d856cc23e8d2d12295823ec4b1405a989e8ea6dcaf2e7d8258591bbca
// source: presence_expire.scxml
// SCE-MAP: presence_expire.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: presence.expire
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.presence_expire

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xb782743d856cc23euL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_b782743d856cc23e: ULong = 0xb782743d856cc23euL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "presence.expire"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 18uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:presence_expire:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:presence_expire:1\",\"x-sce-source-hash\":\"b782743d856cc23e8d2d12295823ec4b1405a989e8ea6dcaf2e7d8258591bbca\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"gen\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"gen\"],\"additionalProperties\":false}"

data class PresenceExpirePayload(    val gen: UInt)
