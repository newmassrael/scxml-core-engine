// SCE-GENERATED — DO NOT EDIT
// source-hash: d9681cac7332d245c998acc5941fdf6ecfa58e7dd66c8567355afd86b5365c02
// source: schema_grant_set.scxml
// SCE-MAP: schema_grant_set.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: grant.set
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_grant_set

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xd9681cac7332d245uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_d9681cac7332d245: ULong = 0xd9681cac7332d245uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "grant.set"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 56uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_grant_set:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_grant_set:1\",\"x-sce-source-hash\":\"d9681cac7332d245c998acc5941fdf6ecfa58e7dd66c8567355afd86b5365c02\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"first\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"second\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"id\",\"first\",\"second\"],\"additionalProperties\":false}"

data class SchemaGrantSetPayload(    val id: UInt,    val first: UInt,    val second: UInt)
