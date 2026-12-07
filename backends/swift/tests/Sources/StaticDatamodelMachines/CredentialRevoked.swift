// SCE-GENERATED — DO NOT EDIT
// source-hash: 69a5c5d83d1481dcb6906318f04d3701da31a53f1e86205656ce28aa0883c380
// source: sce:std/auth/credential_revoked.scxml
// SCE-MAP: credential_revoked.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: auth.credential-revoked
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CredentialRevoked_69a5c5d83d1481dc {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum CredentialRevoked {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x69a5c5d83d1481dc

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "auth.credential-revoked"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 51

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:credential_revoked:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:credential_revoked:1\",\"x-sce-source-hash\":\"69a5c5d83d1481dcb6906318f04d3701da31a53f1e86205656ce28aa0883c380\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"done\",\"invalid_argument\",\"key_retired\",\"unavailable\"]},\"revoked\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"outcome\",\"revoked\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct CredentialRevokedPayload: Equatable, Sendable {
    public var outcome: CredentialOutcome
    public var revoked: UInt32

    public init(outcome: CredentialOutcome, revoked: UInt32) {
        self.outcome = outcome
        self.revoked = revoked
    }
}
