// SCE-GENERATED — DO NOT EDIT
// source-hash: 0fe3cc044e2865f6378b3709ec9d0e1c36b0ef0fe40357df28d7ca41b803805b
// source: sce:std/time/civil_date.scxml
// SCE-MAP: civil_date.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: time.civil_date
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CivilDate_0fe3cc044e2865f6 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CivilDate {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x0fe3cc044e2865f6

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "time.civil_date"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 42

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:civil_date:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:civil_date:1\",\"x-sce-source-hash\":\"0fe3cc044e2865f6378b3709ec9d0e1c36b0ef0fe40357df28d7ca41b803805b\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"year\":{\"type\":\"integer\",\"minimum\":-2147483648,\"maximum\":2147483647},\"month\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\"day\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"year\",\"month\",\"day\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CivilDatePayload: Equatable, Sendable {
    public var year: Int32
    public var month: UInt8
    public var day: UInt8

    public init(year: Int32, month: UInt8, day: UInt8) {
        self.year = year
        self.month = month
        self.day = day
    }
}
