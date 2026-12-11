// SCE-GENERATED — DO NOT EDIT
// source-hash: 38a0b84b1b82831f4a34b7d18bcbe3d43afbf8ec5ab63ad8f8ad519fb48dec76
// source: schema_grant.scxml
// SCE-MAP: schema_grant.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: grant.kept
// Do not edit — regenerate from the source SCXML file.

package schema_grant

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x38a0b84b1b82831f

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "grant.kept"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// BitsMaxCount is the most elements `bits` holds (the bound its type writes), as this build resolved it.
const BitsMaxCount uint32 = 2

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 48

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:schema_grant:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_grant:1\",\"x-sce-source-hash\":\"38a0b84b1b82831f4a34b7d18bcbe3d43afbf8ec5ab63ad8f8ad519fb48dec76\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"bits\":{\"type\":\"array\",\"items\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"maxItems\":2}},\"required\":[\"id\",\"bits\"],\"additionalProperties\":false}"

type SchemaGrantPayload struct {
	Id uint32
	Bits []uint32
}
