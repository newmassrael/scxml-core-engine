// SCE-GENERATED — DO NOT EDIT
// source-hash: e5d9840157c5d62aef27b425b4d8071b23253eefa4b05c6c7b96768c20252982
// source: order_line.scxml
// SCE-MAP: order_line.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: order.line
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.order_line
import com.sce.generated.paint_color.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xe5d9840157c5d62auL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_e5d9840157c5d62a: ULong = 0xe5d9840157c5d62auL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "order.line"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most UTF-8 bytes `sku` holds (the bound its type writes), as this build resolved it. */
const val SKU_MAX_SIZE: UInt = 16u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 139uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:order_line:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:order_line:1\",\"x-sce-source-hash\":\"e5d9840157c5d62aef27b425b4d8071b23253eefa4b05c6c7b96768c20252982\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"sku\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16},\"quantity\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535},\"color\":{\"enum\":[\"red\",\"green\",\"blue\"]}},\"required\":[\"sku\",\"quantity\",\"color\"],\"additionalProperties\":false}"

data class OrderLinePayload(    val sku: String,    val quantity: UShort,    val color: PaintColor)
