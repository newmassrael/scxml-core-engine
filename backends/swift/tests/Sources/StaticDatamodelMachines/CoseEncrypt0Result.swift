// SCE-GENERATED — DO NOT EDIT
// source-hash: 6793bc4cda9999e24fe901f73cf66529ca72142cbfa5a4176be51c25bf0a73e3
// source: sce:std/host/cose_encrypt0_result.scxml
// SCE-MAP: cose_encrypt0_result.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.cose.encrypt0.result
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CoseEncrypt0Result_6793bc4cda9999e2 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CoseEncrypt0Result {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6793bc4cda9999e2

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.cose.encrypt0.result"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `error` holds (the bound its type writes), as this build resolved it.
    public static let errorMaxSize: UInt32 = 24

    /// The most bytes `cose` holds (the bound its type writes, named `cose_sealed`), as this build resolved it.
    public static let coseMaxSize: UInt32 = 4480

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 27046

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:cose_encrypt0_result:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:cose_encrypt0_result:1\",\"x-sce-source-hash\":\"6793bc4cda9999e24fe901f73cf66529ca72142cbfa5a4176be51c25bf0a73e3\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"error\":{\"type\":\"string\",\"maxLength\":24,\"x-sce-max-bytes\":24},\"cose\":{\"type\":\"string\",\"maxLength\":4480,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}},\"required\":[\"error\",\"cose\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CoseEncrypt0ResultPayload: Equatable, Sendable {
    public var error: String
    public var cose: [UInt8]

    public init(error: String, cose: [UInt8]) {
        self.error = error
        self.cose = cose
    }
}
