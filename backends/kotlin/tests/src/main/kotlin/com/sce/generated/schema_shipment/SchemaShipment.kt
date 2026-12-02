// SCE-GENERATED — DO NOT EDIT
// source-hash: 7b38cca966f0b50a9b7c43c7e56e376ae07147331e3e94d2de7db5a61e9ed6a3
// source: schema_shipment.scxml
// SCE-MAP: schema_shipment.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: shipment.packed
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_shipment

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x7b38cca966f0b50auL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_7b38cca966f0b50a: ULong = 0x7b38cca966f0b50auL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "shipment.packed"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes `code` holds (the bound its type writes), as this build resolved it. */
const val CODE_MAX_SIZE: UInt = 4u

/** The most UTF-8 bytes `label` holds (the bound its type writes), as this build resolved it. */
const val LABEL_MAX_SIZE: UInt = 16u

/** The most elements `tags` holds (the bound its type writes), as this build resolved it. */
const val TAGS_MAX_COUNT: UInt = 4u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 404uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_shipment:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_shipment:1\",\"x-sce-source-hash\":\"7b38cca966f0b50a9b7c43c7e56e376ae07147331e3e94d2de7db5a61e9ed6a3\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"code\":{\"type\":\"string\",\"maxLength\":4,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*\$\"},\"label\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16},\"tags\":{\"type\":\"array\",\"items\":{\"type\":\"string\",\"maxLength\":8,\"x-sce-max-bytes\":8},\"maxItems\":4},\"weight\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"due\":{\"anyOf\":[{\"type\":\"string\",\"pattern\":\"^(0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]|1844674407370955161[0-5])\$\"},{\"type\":\"null\"}]}},\"required\":[\"code\",\"label\",\"tags\",\"weight\",\"due\"],\"additionalProperties\":false}"

data class SchemaShipmentPayload(    val code: ByteArray,    val label: String,    val tags: List<String>,    val weight: UInt,    val due: ULong?)
