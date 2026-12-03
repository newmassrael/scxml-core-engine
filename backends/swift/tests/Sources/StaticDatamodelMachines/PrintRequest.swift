// SCE-GENERATED — DO NOT EDIT
// source-hash: c246b2d8e22d248b3e1e0113700975ee0fc298fe2ccb89921779646e51778a33
// source: print_request.scxml
// SCE-MAP: print_request.scxml:8 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: print.request
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_PrintRequest_c246b2d8e22d248b {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum PrintRequest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc246b2d8e22d248b

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "print.request"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `body` holds (the bound its type writes), as this build resolved it.
    public static let bodyMaxSize: UInt32 = 256

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 1559

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:print_request:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:print_request:1\",\"x-sce-source-hash\":\"c246b2d8e22d248b3e1e0113700975ee0fc298fe2ccb89921779646e51778a33\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"body\":{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256},\"tries\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":255}},\"required\":[\"body\",\"tries\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct PrintRequestPayload: Equatable, Sendable {
    public var body: String
    public var tries: UInt8

    public init(body: String, tries: UInt8) {
        self.body = body
        self.tries = tries
    }
}
