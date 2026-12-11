// SCE-GENERATED — DO NOT EDIT
// source-hash: d9681cac7332d245c998acc5941fdf6ecfa58e7dd66c8567355afd86b5365c02
// source: schema_grant_set.scxml
// SCE-MAP: schema_grant_set.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: grant.set
// Do not edit — regenerate from the source SCXML file.

package schema_grant_set

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xd9681cac7332d245

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "grant.set"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 56

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:schema_grant_set:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_grant_set:1\",\"x-sce-source-hash\":\"d9681cac7332d245c998acc5941fdf6ecfa58e7dd66c8567355afd86b5365c02\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"first\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"second\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"id\",\"first\",\"second\"],\"additionalProperties\":false}"

type SchemaGrantSetPayload struct {
	Id uint32
	First uint32
	Second uint32
}
