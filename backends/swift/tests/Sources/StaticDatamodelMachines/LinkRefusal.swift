// SCE-GENERATED — DO NOT EDIT
// source-hash: 376c985d814237bd519216eeece2ee133cb973bc7b52ca186b1c6a46af639984
// source: sce:std/link/link_refusal.scxml
// SCE-MAP: link_refusal.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: link.refused
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LinkRefusal_376c985d814237bd {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum LinkRefusal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x376c985d814237bd

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "link.refused"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 90

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:link_refusal:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:link_refusal:1\",\"x-sce-source-hash\":\"376c985d814237bd519216eeece2ee133cb973bc7b52ca186b1c6a46af639984\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"reason\":{\"enum\":[\"oversize\",\"unmatched\",\"needMoreBytes\",\"lengthOutOfRange\",\"tooManyElements\",\"vleWidthOverflow\",\"invalidUtf8\",\"undeclaredEnumValue\",\"capacityExceeded\",\"variantArmNotBuilt\",\"fixedValueMismatch\",\"cborMalformed\",\"cborWrongType\",\"cborDuplicateKey\",\"cborUnknownVariant\",\"cborUnionEntries\",\"cborRequiredKeyMissing\",\"cborWrongLength\",\"cborTooDeep\",\"cborOutOfRange\",\"lineMalformed\",\"lineRequiredMissing\",\"lineTooMany\",\"lineTooLong\",\"lineBadEscape\",\"lineBadValue\",\"other\"]},\"offset\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"closes\":{\"type\":\"boolean\"},\"untold\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"reason\",\"offset\",\"closes\",\"untold\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct LinkRefusalPayload: Equatable, Sendable {
    public var reason: RefusalReason
    public var offset: UInt32
    public var closes: Bool
    public var untold: UInt32

    public init(reason: RefusalReason, offset: UInt32, closes: Bool, untold: UInt32) {
        self.reason = reason
        self.offset = offset
        self.closes = closes
        self.untold = untold
    }
}
