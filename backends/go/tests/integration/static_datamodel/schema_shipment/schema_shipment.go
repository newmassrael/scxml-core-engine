// SCE-GENERATED — DO NOT EDIT
// source-hash: 7b38cca966f0b50a9b7c43c7e56e376ae07147331e3e94d2de7db5a61e9ed6a3
// source: schema_shipment.scxml
// SCE-MAP: schema_shipment.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: shipment.packed
// Do not edit — regenerate from the source SCXML file.

package schema_shipment
import (
	"github.com/newmassrael/sce-forge-runtime/optional"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x7b38cca966f0b50a

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "shipment.packed"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// CodeMaxSize is the most bytes `code` holds (the bound its type writes), as this build resolved it.
const CodeMaxSize uint32 = 4

// LabelMaxSize is the most UTF-8 bytes `label` holds (the bound its type writes), as this build resolved it.
const LabelMaxSize uint32 = 16

// TagsMaxCount is the most elements `tags` holds (the bound its type writes), as this build resolved it.
const TagsMaxCount uint32 = 4

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 404

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:schema_shipment:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_shipment:1\",\"x-sce-source-hash\":\"7b38cca966f0b50a9b7c43c7e56e376ae07147331e3e94d2de7db5a61e9ed6a3\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"code\":{\"type\":\"string\",\"maxLength\":4,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"},\"label\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16},\"tags\":{\"type\":\"array\",\"items\":{\"type\":\"string\",\"maxLength\":8,\"x-sce-max-bytes\":8},\"maxItems\":4},\"weight\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"due\":{\"anyOf\":[{\"type\":\"string\",\"pattern\":\"^(0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]|1844674407370955161[0-5])$\"},{\"type\":\"null\"}]}},\"required\":[\"code\",\"label\",\"tags\",\"weight\",\"due\"],\"additionalProperties\":false}"

type SchemaShipmentPayload struct {
	Code []byte
	Label string
	Tags []string
	Weight uint32
	Due optional.Of[uint64]
}
