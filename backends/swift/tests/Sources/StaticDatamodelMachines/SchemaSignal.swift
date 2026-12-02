// SCE-GENERATED — DO NOT EDIT
// source-hash: a6959f2507ab21010c436ad97f3b251215f490556992ce77a48ad5ba8d0202b7
// source: schema_signal.scxml
// SCE-MAP: schema_signal.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: signal.raised
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SchemaSignal_a6959f2507ab2101 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum SchemaSignal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa6959f2507ab2101

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "signal.raised"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 2

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 49

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:schema_signal:2"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_signal:2\",\"x-sce-source-hash\":\"a6959f2507ab21010c436ad97f3b251215f490556992ce77a48ad5ba8d0202b7\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"level\":{\"enum\":[\"low\",\"high\",\"critical\"]},\"count\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535},\"urgent\":{\"type\":\"boolean\"}},\"required\":[\"level\",\"count\",\"urgent\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct SchemaSignalPayload: Equatable, Sendable {
    public var level: EnumSignalLevel
    public var count: UInt16
    public var urgent: Bool

    public init(level: EnumSignalLevel, count: UInt16, urgent: Bool) {
        self.level = level
        self.count = count
        self.urgent = urgent
    }
}
