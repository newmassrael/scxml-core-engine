// SCE-GENERATED — DO NOT EDIT
// source-hash: 684d8a4a3fb1f272af7a990763925298d03ba4bf628d48401373b1add6970b7c
// source: sce:std/auth/credential_issued.scxml
// SCE-MAP: credential_issued.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: auth.credential-issued
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CredentialIssued_684d8a4a3fb1f272 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CredentialIssued {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x684d8a4a3fb1f272

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "auth.credential-issued"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `token` holds (the bound its type writes), as this build resolved it.
    public static let tokenMaxSize: UInt32 = 64

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 425

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:credential_issued:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:credential_issued:1\",\"x-sce-source-hash\":\"684d8a4a3fb1f272af7a990763925298d03ba4bf628d48401373b1add6970b7c\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"done\",\"invalid_argument\",\"key_retired\",\"unavailable\"]},\"token\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64}},\"required\":[\"outcome\",\"token\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CredentialIssuedPayload: Equatable, Sendable {
    public var outcome: CredentialOutcome
    public var token: String

    public init(outcome: CredentialOutcome, token: String) {
        self.outcome = outcome
        self.token = token
    }
}
