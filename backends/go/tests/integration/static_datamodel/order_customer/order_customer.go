// SCE-GENERATED — DO NOT EDIT
// source-hash: 7b35eca6b3f681067b34761a497e6a06a3d23cc753d1cb81844a566ae16a52f6
// source: order_customer.scxml
// SCE-MAP: order_customer.scxml:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: order.customer
// Do not edit — regenerate from the source SCXML file.

package order_customer

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x7b35eca6b3f68106

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "order.customer"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// FullNameMaxSize is the most UTF-8 bytes `full_name` holds (the bound its type writes), as this build resolved it.
const FullNameMaxSize uint32 = 24

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 172

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:order_customer:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:order_customer:1\",\"x-sce-source-hash\":\"7b35eca6b3f681067b34761a497e6a06a3d23cc753d1cb81844a566ae16a52f6\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"full_name\":{\"type\":\"string\",\"maxLength\":24,\"x-sce-max-bytes\":24},\"vip\":{\"type\":\"boolean\"}},\"required\":[\"full_name\",\"vip\"],\"additionalProperties\":false}"

type OrderCustomerPayload struct {
	FullName string
	Vip bool
}
