// SCE-GENERATED — DO NOT EDIT
// source-hash: 8cf28f026631227f9b4a96d706833eaeaf3365f2bd61ab39edcaa756ff3f3cef
// source: schema_i2c_row.scxml
// SCE-MAP: schema_i2c_row.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: i2c.row
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SchemaI2cRow_8cf28f026631227f {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum SchemaI2cRow {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x8cf28f026631227f

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "i2c.row"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 51

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:schema_i2c_row:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:schema_i2c_row:1\",\"x-sce-source-hash\":\"8cf28f026631227f9b4a96d706833eaeaf3365f2bd61ab39edcaa756ff3f3cef\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"chip\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\"reg\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535},\"bits\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255},\"wait_ms\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535}},\"required\":[\"chip\",\"reg\",\"bits\",\"wait_ms\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct SchemaI2cRowPayload: Equatable, Sendable {
    public var chip: UInt8
    public var reg: UInt16
    public var bits: UInt8
    public var wait_ms: UInt16

    public init(chip: UInt8, reg: UInt16, bits: UInt8, wait_ms: UInt16) {
        self.chip = chip
        self.reg = reg
        self.bits = bits
        self.wait_ms = wait_ms
    }
}
