// SCE-GENERATED — DO NOT EDIT
// source-hash: 1dfb8d7b542c9336a9fac49611ad7520389eed666d605f53debea961c1922dd5
// source: job_request.scxml
// SCE-MAP: job_request.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: job.request
// Do not edit — regenerate from the source SCXML file.

package job_request

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x1dfb8d7b542c9336

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "job.request"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 18

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:job_request:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:job_request:1\",\"x-sce-source-hash\":\"1dfb8d7b542c9336a9fac49611ad7520389eed666d605f53debea961c1922dd5\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"job\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"job\"],\"additionalProperties\":false}"

type JobRequestPayload struct {
	Job uint32
}
