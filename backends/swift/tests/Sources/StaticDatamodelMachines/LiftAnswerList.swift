// SCE-GENERATED — DO NOT EDIT
// source-hash: 959cbb52145e825ba3ae7d873268e4eb17d0d63fe01a8c94fd1077b456638947
// source: lift_answer_list.scxml
// SCE-MAP: lift_answer_list.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: lift.list
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LiftAnswerList_959cbb52145e825b {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum LiftAnswerList {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x959cbb52145e825b

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "lift.list"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 2

    /// The most UTF-8 bytes `title` holds (the bound its type writes), as this build resolved it.
    public static let titleMaxSize: UInt32 = 16

    /// The most elements `items` holds (the bound its type writes), as this build resolved it.
    public static let itemsMaxCount: UInt32 = 3

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 487

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:lift_answer_list:2"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:lift_answer_list:2\",\"x-sce-source-hash\":\"959cbb52145e825ba3ae7d873268e4eb17d0d63fe01a8c94fd1077b456638947\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"title\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16},\"items\":{\"type\":\"array\",\"items\":{\"$ref\":\"#/$defs/lift_item\"},\"minItems\":1,\"maxItems\":3},\"priority\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"title\",\"items\",\"priority\"],\"additionalProperties\":false,\"$defs\":{\"lift_item\":{\"type\":\"object\",\"properties\":{\"title\":{\"type\":\"string\",\"maxLength\":16,\"x-sce-max-bytes\":16},\"at\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"title\",\"at\"],\"additionalProperties\":false}}}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct LiftAnswerListPayload: Equatable, Sendable {
    public var title: String
    public var items: [LiftItemPayload]
    public var priority: UInt8

    public init(title: String, items: [LiftItemPayload], priority: UInt8) {
        self.title = title
        self.items = items
        self.priority = priority
    }
}
