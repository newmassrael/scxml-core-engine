// SCE-GENERATED — DO NOT EDIT
// source-hash: d4e606cced0024e13a053409d39aeb05ad6e491ec7d53aad3db95f746305e425
// source: schema_channel_restored.scxml
// SCE-MAP: schema_channel_restored.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: channel.restored
// Do not edit — regenerate from the source SCXML file.

package schema_channel_restored

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xd4e606cced0024e1

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "channel.restored"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 14

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:schema_channel_restored:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_channel_restored:1\",\"x-sce-source-hash\":\"d4e606cced0024e13a053409d39aeb05ad6e491ec7d53aad3db95f746305e425\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"camera\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"camera\"],\"additionalProperties\":false}"

type SchemaChannelRestoredPayload struct {
	Camera uint8
}
