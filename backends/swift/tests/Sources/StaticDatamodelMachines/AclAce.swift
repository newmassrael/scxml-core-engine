// SCE-GENERATED — DO NOT EDIT
// source-hash: c9841871abc9fb524f43ed4a306a74eb001729c787933895e53d085f93f25851
// source: sce:std/acl/acl_ace.scxml
// SCE-MAP: acl_ace.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: acl.ace
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AclAce_c9841871abc9fb52 {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum AclAce {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc9841871abc9fb52

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "acl.ace"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 47

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:acl_ace:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:acl_ace:1\",\"x-sce-source-hash\":\"c9841871abc9fb524f43ed4a306a74eb001729c787933895e53d085f93f25851\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"principal\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"privilege\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"principal\",\"privilege\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct AclAcePayload: Equatable, Sendable {
    public var principal: UInt32
    public var privilege: UInt32

    public init(principal: UInt32, privilege: UInt32) {
        self.principal = principal
        self.privilege = privilege
    }
}
