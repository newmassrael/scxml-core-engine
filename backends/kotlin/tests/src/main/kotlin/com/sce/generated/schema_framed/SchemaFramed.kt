// SCE-GENERATED — DO NOT EDIT
// source-hash: a6025a07d491dd33a6485dc324be55198236613196f5cd47416ccb38d7267626
// source: schema_framed.scxml
// SCE-MAP: schema_framed.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: framed.taken
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_framed

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xa6025a07d491dd33uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_a6025a07d491dd33: ULong = 0xa6025a07d491dd33uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "framed.taken"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes `frame` holds (the bound its type writes), as this build resolved it. */
const val FRAME_MAX_SIZE: UInt = 8u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 73uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_framed:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_framed:1\",\"x-sce-source-hash\":\"a6025a07d491dd33a6485dc324be55198236613196f5cd47416ccb38d7267626\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"sensor\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\"frame\":{\"type\":\"string\",\"maxLength\":8,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*\$\"}},\"required\":[\"sensor\",\"frame\"],\"additionalProperties\":false}"

data class SchemaFramedPayload(    val sensor: UByte,    val frame: ByteArray)
