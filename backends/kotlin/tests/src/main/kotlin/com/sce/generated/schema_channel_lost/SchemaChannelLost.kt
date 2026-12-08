// SCE-GENERATED — DO NOT EDIT
// source-hash: e5b2436b19d76fe781f722e17cfd8d05d2df2ab56a96c259c2200a1961157a21
// source: schema_channel_lost.scxml
// SCE-MAP: schema_channel_lost.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: channel.lost
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_channel_lost

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xe5b2436b19d76fe7uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_e5b2436b19d76fe7: ULong = 0xe5b2436b19d76fe7uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "channel.lost"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 14uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_channel_lost:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_channel_lost:1\",\"x-sce-source-hash\":\"e5b2436b19d76fe781f722e17cfd8d05d2df2ab56a96c259c2200a1961157a21\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"camera\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"camera\"],\"additionalProperties\":false}"

data class SchemaChannelLostPayload(    val camera: UByte)
