// SCE-GENERATED — DO NOT EDIT
// source-hash: 381fc3ff26f6dafd9233aeb3119d4fa3c2748595bf17f58ff51bc0b2a1358fff
// source: sce:std/host/kv_next_key_request.scxml
// SCE-MAP: kv_next_key_request.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.kv.next_key.request
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_KvNextKeyRequest_381fc3ff26f6dafd {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum KvNextKeyRequest {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x381fc3ff26f6dafd

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.kv.next_key.request"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `after` holds (the bound its type writes), as this build resolved it.
    public static let afterMaxSize: UInt32 = 256

    /// The most UTF-8 bytes `prefix` holds (the bound its type writes), as this build resolved it.
    public static let prefixMaxSize: UInt32 = 256

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 3096

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:kv_next_key_request:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:kv_next_key_request:1\",\"x-sce-source-hash\":\"381fc3ff26f6dafd9233aeb3119d4fa3c2748595bf17f58ff51bc0b2a1358fff\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"after\":{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256},\"prefix\":{\"type\":\"string\",\"maxLength\":256,\"x-sce-max-bytes\":256}},\"required\":[\"after\",\"prefix\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct KvNextKeyRequestPayload: Equatable, Sendable {
    public var after: String
    public var prefix: String

    public init(after: String, prefix: String) {
        self.after = after
        self.prefix = prefix
    }
}
