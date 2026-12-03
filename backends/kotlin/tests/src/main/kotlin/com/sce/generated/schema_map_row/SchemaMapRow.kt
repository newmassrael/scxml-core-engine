// SCE-GENERATED — DO NOT EDIT
// source-hash: e43cb835c96e37c04b78c1bf38d51ba4977a8fddd0c5fa48d036f9f0fd9b3004
// source: schema_map_row.scxml
// SCE-MAP: schema_map_row.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: row.listed
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_map_row

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xe43cb835c96e37c0uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_e43cb835c96e37c0: ULong = 0xe43cb835c96e37c0uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "row.listed"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most elements `tags` holds (the bound its type writes), as this build resolved it. */
const val TAGS_MAX_COUNT: UInt = 2u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 38uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_map_row:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_map_row:1\",\"x-sce-source-hash\":\"e43cb835c96e37c04b78c1bf38d51ba4977a8fddd0c5fa48d036f9f0fd9b3004\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"tags\":{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535},\"maxItems\":2}},\"required\":[\"id\",\"tags\"],\"additionalProperties\":false}"

data class SchemaMapRowPayload(    val id: UInt,    val tags: List<UShort>)
