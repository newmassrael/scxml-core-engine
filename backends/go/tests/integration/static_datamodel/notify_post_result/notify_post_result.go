// SCE-GENERATED — DO NOT EDIT
// source-hash: 5f54f29fa590464ff32053032925ec23d30084a426a0c75666dbd94c80fbe541
// source: sce:std/host/notify_post_result.scxml
// SCE-MAP: notify_post_result.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.notify.post.result
// Do not edit — regenerate from the source SCXML file.

package notify_post_result

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x5f54f29fa590464f

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "host.notify.post.result"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// ErrorMaxSize is the most UTF-8 bytes `error` holds (the bound its type writes), as this build resolved it.
const ErrorMaxSize uint32 = 24

// StatusMaxSize is the most UTF-8 bytes `status` holds (the bound its type writes), as this build resolved it.
const StatusMaxSize uint32 = 16

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 264

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:notify_post_result:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:notify_post_result:1\",\"x-sce-source-hash\":\"5f54f29fa590464ff32053032925ec23d30084a426a0c75666dbd94c80fbe541\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"error\":{\"type\":\"string\",\"maxLength\":24,\"x-sce-max-bytes\":24},\"status\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16}},\"required\":[\"error\",\"status\"],\"additionalProperties\":false}"

type NotifyPostResultPayload struct {
	Error string
	Status string
}
