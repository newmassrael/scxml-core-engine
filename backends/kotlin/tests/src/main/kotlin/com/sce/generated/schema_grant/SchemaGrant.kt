// SCE-GENERATED — DO NOT EDIT
// source-hash: 38a0b84b1b82831f4a34b7d18bcbe3d43afbf8ec5ab63ad8f8ad519fb48dec76
// source: schema_grant.scxml
// SCE-MAP: schema_grant.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: grant.kept
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_grant

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x38a0b84b1b82831fuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_38a0b84b1b82831f: ULong = 0x38a0b84b1b82831fuL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "grant.kept"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most elements `bits` holds (the bound its type writes), as this build resolved it. */
const val BITS_MAX_COUNT: UInt = 2u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 48uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_grant:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_grant:1\",\"x-sce-source-hash\":\"38a0b84b1b82831f4a34b7d18bcbe3d43afbf8ec5ab63ad8f8ad519fb48dec76\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"bits\":{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"maxItems\":2}},\"required\":[\"id\",\"bits\"],\"additionalProperties\":false}"

data class SchemaGrantPayload(    val id: UInt,    val bits: List<UInt>)
