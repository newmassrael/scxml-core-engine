// SCE-GENERATED — DO NOT EDIT
// source-hash: e34bfb8c933175a5c25b35b1c182c0594126578753ab37a837f5e3b5fa99e51d
// source: sce:std/host/key_import_request.scxml
// SCE-MAP: key_import_request.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.key.import.request
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_KeyImportRequest_e34bfb8c933175a5 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum KeyImportRequest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xe34bfb8c933175a5

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.key.import.request"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes `material` holds (the bound its type writes), as this build resolved it.
    public static let materialMaxSize: UInt32 = 64

    /// The most UTF-8 bytes `label` holds (the bound its type writes), as this build resolved it.
    public static let labelMaxSize: UInt32 = 64

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 820

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:key_import_request:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:key_import_request:1\",\"x-sce-source-hash\":\"e34bfb8c933175a5c25b35b1c182c0594126578753ab37a837f5e3b5fa99e51d\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"algorithm\":{\"enum\":[\"hmac_sha256\",\"hmac_sha1\"]},\"material\":{\"type\":\"string\",\"maxLength\":64,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"},\"label\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64}},\"required\":[\"algorithm\",\"material\",\"label\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct KeyImportRequestPayload: Equatable, Sendable {
    public var algorithm: KeyAlgorithm
    public var material: [UInt8]
    public var label: String

    public init(algorithm: KeyAlgorithm, material: [UInt8], label: String) {
        self.algorithm = algorithm
        self.material = material
        self.label = label
    }
}
