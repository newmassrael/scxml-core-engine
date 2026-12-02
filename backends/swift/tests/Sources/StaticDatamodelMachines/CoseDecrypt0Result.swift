// SCE-GENERATED — DO NOT EDIT
// source-hash: 524df28014b4105fc04ff6fb7975b3a26c90b65e7fabafc9028e0bef1d894898
// source: sce:std/host/cose_decrypt0_result.scxml
// SCE-MAP: cose_decrypt0_result.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.cose.decrypt0.result
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CoseDecrypt0Result_524df28014b4105f {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CoseDecrypt0Result {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x524df28014b4105f

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.cose.decrypt0.result"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `error` holds (the bound its type writes), as this build resolved it.
    public static let errorMaxSize: UInt32 = 24

    /// The most bytes `plaintext` holds (the bound its type writes, named `cose_plaintext`), as this build resolved it.
    public static let plaintextMaxSize: UInt32 = 4352

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 26298

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:cose_decrypt0_result:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:cose_decrypt0_result:1\",\"x-sce-source-hash\":\"524df28014b4105fc04ff6fb7975b3a26c90b65e7fabafc9028e0bef1d894898\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"error\":{\"type\":\"string\",\"maxLength\":24,\"x-sce-max-bytes\":24},\"opened\":{\"type\":\"boolean\"},\"plaintext\":{\"type\":\"string\",\"maxLength\":4352,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}},\"required\":[\"error\",\"opened\",\"plaintext\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CoseDecrypt0ResultPayload: Equatable, Sendable {
    public var error: String
    public var opened: Bool
    public var plaintext: [UInt8]

    public init(error: String, opened: Bool, plaintext: [UInt8]) {
        self.error = error
        self.opened = opened
        self.plaintext = plaintext
    }
}
