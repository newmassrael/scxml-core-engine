// SCE-GENERATED — DO NOT EDIT
// source-hash: 28bedb1e2eece9b90308e1a5e44e4b4c4ed1d411f306f33dbe140ca90a2e1676
// source: todo_room.scxml
// SCE-MAP: todo_room.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: todo.room
// Do not edit — regenerate from the source SCXML file.

package todo_room

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x28bedb1e2eece9b9

// EventName is the event this schema types (`sce:event-name`), as a host names it.
const EventName string = "todo.room"

// Revision is the revision of the schema (`sce:revision`, 1 when the document declares none).
const Revision uint32 = 1

// DataMaxLen is the most bytes the event's `_event.data` JSON text takes: every list
// full, every text at its bound, every number at its longest spelling.
const DataMaxLen uint64 = 21

// SchemaID is the id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the
// `$id` of JSONSchema.
const SchemaID string = "urn:sce:schema:todo_room:1"

// JSONSchema is the payload as a JSON Schema (2020-12): one spelling of each value, every
// bound as this build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
const JSONSchema string = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:todo_room:1\",\"x-sce-source-hash\":\"28bedb1e2eece9b90308e1a5e44e4b4c4ed1d411f306f33dbe140ca90a2e1676\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"values\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"values\"],\"additionalProperties\":false}"

type TodoRoomPayload struct {
	Values uint32
}
