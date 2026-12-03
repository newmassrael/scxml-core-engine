// SCE-GENERATED — DO NOT EDIT
// source-hash: ef04f711424b6d740c6b8886aded7b810bcfeb1218c170880df5c1149fcd7b1d
// source: event_schema_device_facts.scxml
// SCE-MAP: event_schema_device_facts.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: device.facts
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EventSchemaDeviceFacts_ef04f711424b6d74 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum EventSchemaDeviceFacts {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xef04f711424b6d74

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "device.facts"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `hostName` holds (the bound its type writes), as this build resolved it.
    public static let hostNameMaxSize: UInt32 = 255

    /// The most UTF-8 bytes `osName` holds (the bound its type writes), as this build resolved it.
    public static let osNameMaxSize: UInt32 = 64

    /// The most UTF-8 bytes `osVersion` holds (the bound its type writes), as this build resolved it.
    public static let osVersionMaxSize: UInt32 = 64

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 2386

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:event_schema_device_facts:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:event_schema_device_facts:1\",\"x-sce-source-hash\":\"ef04f711424b6d740c6b8886aded7b810bcfeb1218c170880df5c1149fcd7b1d\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"hostName\":{\"type\":\"string\",\"maxLength\":255,\"x-sce-max-bytes\":255},\"osName\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64},\"osVersion\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64},\"cores\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":65535},\"memory\":{\"type\":\"string\",\"pattern\":\"^(0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]|1844674407370955161[0-5])$\"}},\"required\":[\"hostName\",\"osName\",\"osVersion\",\"cores\",\"memory\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct EventSchemaDeviceFactsPayload: Equatable, Sendable {
    public var hostName: String
    public var osName: String
    public var osVersion: String
    public var cores: UInt16
    public var memory: UInt64

    public init(hostName: String, osName: String, osVersion: String, cores: UInt16, memory: UInt64) {
        self.hostName = hostName
        self.osName = osName
        self.osVersion = osVersion
        self.cores = cores
        self.memory = memory
    }
}
