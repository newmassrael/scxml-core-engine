// SCE-GENERATED — DO NOT EDIT
// source-hash: a6dc9d4b8a8cd6d133008746a173d430a88860b8fae4210b5546c08546f023d1
// source: card_payment.scxml
// SCE-MAP: card_payment.scxml:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: payment.card
// Do not edit — regenerate from the source SCXML file.

package card_payment

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0xa6dc9d4b8a8cd6d1

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "payment.card"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// Last4MaxSize is the most UTF-8 bytes `last4` holds (the bound its type writes), as this build resolved it.
const Last4MaxSize uint32 = 4

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 56

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:card_payment:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:card_payment:1\",\"x-sce-source-hash\":\"a6dc9d4b8a8cd6d133008746a173d430a88860b8fae4210b5546c08546f023d1\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"last4\":{\"type\":\"string\",\"maxLength\":4,\"x-sce-max-bytes\":4},\"amount\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"last4\",\"amount\"],\"additionalProperties\":false}"

type CardPaymentPayload struct {
	Last4 string
	Amount uint32
}
