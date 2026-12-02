// SCE-GENERATED — DO NOT EDIT
// source-hash: 9e805a5830a04b72b7fab7ee9d2d94516798993677d83eaf9c70d63bb32d7e55
// source: sce:std/host/notify_cancel_result.scxml
// SCE-MAP: notify_cancel_result.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.notify.cancel.result
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.notify_cancel_result

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x9e805a5830a04b72uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_9e805a5830a04b72: ULong = 0x9e805a5830a04b72uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "host.notify.cancel.result"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most UTF-8 bytes `error` holds (the bound its type writes), as this build resolved it. */
const val ERROR_MAX_SIZE: UInt = 24u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 172uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:notify_cancel_result:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:notify_cancel_result:1\",\"x-sce-source-hash\":\"9e805a5830a04b72b7fab7ee9d2d94516798993677d83eaf9c70d63bb32d7e55\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"error\":{\"type\":\"string\",\"maxLength\":24,\"x-sce-max-bytes\":24},\"existed\":{\"type\":\"boolean\"}},\"required\":[\"error\",\"existed\"],\"additionalProperties\":false}"

data class NotifyCancelResultPayload(    val error: String,    val existed: Boolean)
