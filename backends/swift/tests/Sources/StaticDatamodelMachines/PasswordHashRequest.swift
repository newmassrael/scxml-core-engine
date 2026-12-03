// SCE-GENERATED — DO NOT EDIT
// source-hash: 36cfa2e01db129509568f713e5e3a87db6d3f44c477a78391b7a1eae237303b7
// source: sce:std/host/password_hash_request.scxml
// SCE-MAP: password_hash_request.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.password.hash.request
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_PasswordHashRequest_36cfa2e01db12950 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum PasswordHashRequest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x36cfa2e01db12950

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.password.hash.request"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `password` holds (the bound its type writes), as this build resolved it.
    public static let passwordMaxSize: UInt32 = 1024

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 6159

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:password_hash_request:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:password_hash_request:1\",\"x-sce-source-hash\":\"36cfa2e01db129509568f713e5e3a87db6d3f44c477a78391b7a1eae237303b7\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"password\":{\"type\":\"string\",\"maxLength\":1024,\"x-sce-max-bytes\":1024}},\"required\":[\"password\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct PasswordHashRequestPayload: Equatable, Sendable {
    public var password: String

    public init(password: String) {
        self.password = password
    }
}
