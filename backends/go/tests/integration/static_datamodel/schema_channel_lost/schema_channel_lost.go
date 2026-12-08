// SCE-GENERATED — DO NOT EDIT
// source-hash: e5b2436b19d76fe781f722e17cfd8d05d2df2ab56a96c259c2200a1961157a21
// source: schema_channel_lost.scxml
// SCE-MAP: schema_channel_lost.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: channel.lost
// Do not edit — regenerate from the source SCXML file.

package schema_channel_lost

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xe5b2436b19d76fe7

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "channel.lost"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 14

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:schema_channel_lost:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_channel_lost:1\",\"x-sce-source-hash\":\"e5b2436b19d76fe781f722e17cfd8d05d2df2ab56a96c259c2200a1961157a21\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"camera\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"camera\"],\"additionalProperties\":false}"

type SchemaChannelLostPayload struct {
	Camera uint8
}
