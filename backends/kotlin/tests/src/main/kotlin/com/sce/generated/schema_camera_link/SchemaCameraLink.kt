// SCE-GENERATED — DO NOT EDIT
// source-hash: 6ea007f6de0389333ff6c2f30af8cd58f5aaaaa18e43c5835e76ef7cf7e1f3f5
// source: schema_camera_link.scxml
// SCE-MAP: schema_camera_link.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: camera.link
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.schema_camera_link

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x6ea007f6de038933uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_6ea007f6de038933: ULong = 0x6ea007f6de038933uL

/** The event this schema types (`sce:event-name`), as a host names it. */
const val EVENT_NAME: String = "camera.link"

/** The revision of the schema (`sce:revision`, 1 when the document declares none). */
const val REVISION: UInt = 1u

/** The most bytes the event's `_event.data` JSON text takes: every list full, every text at its bound, every number at its longest spelling. */
const val DATA_MAX_LEN: ULong = 25uL

/** The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of `JSON_SCHEMA`. */
const val SCHEMA_ID: String = "urn:sce:schema:schema_camera_link:1"

/** The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`. */
const val JSON_SCHEMA: String = "{\"\$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"\$id\":\"urn:sce:schema:schema_camera_link:1\",\"x-sce-source-hash\":\"6ea007f6de0389333ff6c2f30af8cd58f5aaaaa18e43c5835e76ef7cf7e1f3f5\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"camera\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\"up\":{\"type\":\"boolean\"}},\"required\":[\"camera\",\"up\"],\"additionalProperties\":false}"

data class SchemaCameraLinkPayload(    val camera: UByte,    val up: Boolean)
