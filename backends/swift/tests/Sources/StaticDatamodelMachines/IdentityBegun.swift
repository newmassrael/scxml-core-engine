// SCE-GENERATED — DO NOT EDIT
// source-hash: 12877102906871a8cdf041cbe26c605819d099a81c366bf9be70870a10e897d4
// source: sce:std/auth/identity_begun.scxml
// SCE-MAP: identity_begun.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: auth.identity-begun
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdentityBegun_12877102906871a8 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum IdentityBegun {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x12877102906871a8

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "auth.identity-begun"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most UTF-8 bytes `address` holds (the bound its type writes), as this build resolved it.
    public static let addressMaxSize: UInt32 = 8192

    /// The most UTF-8 bytes `flow_id` holds (the bound its type writes), as this build resolved it.
    public static let flow_idMaxSize: UInt32 = 64

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 49596

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:identity_begun:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:identity_begun:1\",\"x-sce-source-hash\":\"12877102906871a8cdf041cbe26c605819d099a81c366bf9be70870a10e897d4\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"invalid_argument\",\"unknown_provider\",\"busy\",\"provider_unreachable\",\"begun\"]},\"address\":{\"type\":\"string\",\"maxLength\":8192,\"x-sce-max-bytes\":8192},\"flow_id\":{\"type\":\"string\",\"maxLength\":64,\"x-sce-max-bytes\":64}},\"required\":[\"outcome\",\"address\",\"flow_id\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct IdentityBegunPayload: Equatable, Sendable {
    public var outcome: IdentityBeginOutcome
    public var address: String
    public var flow_id: String

    public init(outcome: IdentityBeginOutcome, address: String, flow_id: String) {
        self.outcome = outcome
        self.address = address
        self.flow_id = flow_id
    }
}
