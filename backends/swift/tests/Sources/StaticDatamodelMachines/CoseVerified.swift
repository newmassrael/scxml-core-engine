// SCE-GENERATED — DO NOT EDIT
// source-hash: c8a00a52e26a4417b0905cfa0efd38751394587c2953536b474d516fbdcea473
// source: sce:std/crypto/cose_verified.scxml
// SCE-MAP: cose_verified.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: crypto.cose-verified
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CoseVerified_c8a00a52e26a4417 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CoseVerified {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc8a00a52e26a4417

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "crypto.cose-verified"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `key_id` holds (the bound its type writes), as this build resolved it.
    public static let key_idMaxSize: UInt32 = 64

    /// The most bytes `payload` holds (the bound its type writes, named `cose_payload`), as this build resolved it.
    public static let payloadMaxSize: UInt32 = 4096

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 25029

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:cose_verified:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:cose_verified:1\",\"x-sce-source-hash\":\"c8a00a52e26a4417b0905cfa0efd38751394587c2953536b474d516fbdcea473\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"verified\",\"invalid_argument\",\"unknown_key\",\"unavailable\"]},\"valid\":{\"type\":\"boolean\"},\"key_id\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64},\"payload\":{\"type\":\"string\",\"maxLength\":4096,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}},\"required\":[\"outcome\",\"valid\",\"key_id\",\"payload\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CoseVerifiedPayload: Equatable, Sendable {
    public var outcome: CoseOutcome
    public var valid: Bool
    public var key_id: String
    public var payload: [UInt8]

    public init(outcome: CoseOutcome, valid: Bool, key_id: String, payload: [UInt8]) {
        self.outcome = outcome
        self.valid = valid
        self.key_id = key_id
        self.payload = payload
    }
}
