// SCE-GENERATED — DO NOT EDIT
// source-hash: 8cfe2f723c9955d0f1684d168c621707d6520eb0bf0ba7bf88e7c2818e0316aa
// source: shape_radius_minimal.scxml
// SCE-MAP: shape_radius_minimal.scxml:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: shape.radius
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.shape_radius_minimal

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x8cfe2f723c9955d0uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_8cfe2f723c9955d0: ULong = 0x8cfe2f723c9955d0uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "shape.radius"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 16uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:shape_radius_minimal:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:shape_radius_minimal:1\",\"x-sce-source-hash\":\"8cfe2f723c9955d0f1684d168c621707d6520eb0bf0ba7bf88e7c2818e0316aa\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"radius\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535}},\"required\":[\"radius\"],\"additionalProperties\":false}"

data class ShapeRadiusMinimalPayload(    val radius: UShort)
