// SCE-GENERATED — DO NOT EDIT
// source-hash: 8a20ffe475aed31d351358d3a91189e147d4ab795befac73e43b5d53368ff4af
// source: sce:std/host/handle_end.scxml
// SCE-MAP: handle_end.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: host.handle-end
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_HandleEnd_8a20ffe475aed31d {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum HandleEnd {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x8a20ffe475aed31d

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "host.handle-end"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 103

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:handle_end:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:handle_end:1\",\"x-sce-source-hash\":\"8a20ffe475aed31d351358d3a91189e147d4ab795befac73e43b5d53368ff4af\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"handle\":{\"$ref\":\"#/$defs/slot_index\"},\"how\":{\"enum\":[\"explicit\",\"dropped\"]},\"scoped\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295}},\"required\":[\"handle\",\"how\",\"scoped\"],\"additionalProperties\":false,\"$defs\":{\"slot_index\":{\"type\":\"object\",\"properties\":{\"slot\":{\"type\":\"integer\",\"minimum\":0,\"maximum\":4294967295},\"generation\":{\"type\":\"string\",\"pattern\":\"^(0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}|18446744073709550[0-9]{3}|18446744073709551[0-5][0-9]{2}|1844674407370955160[0-9]|1844674407370955161[0-5])$\"}},\"required\":[\"slot\",\"generation\"],\"additionalProperties\":false}}}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct HandleEndPayload: Equatable, Sendable {
    public var handle: SlotIndexPayload
    public var how: HandleEndHow
    public var scoped: UInt32

    public init(handle: SlotIndexPayload, how: HandleEndHow, scoped: UInt32) {
        self.handle = handle
        self.how = how
        self.scoped = scoped
    }
}
