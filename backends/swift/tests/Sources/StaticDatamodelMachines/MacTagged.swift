// SCE-GENERATED — DO NOT EDIT
// source-hash: ab8e637206fec64fd94f9729ea0dc760c46f6ee8da7b6aeb7244fab6ba9c816e
// source: sce:std/crypto/mac_tagged.scxml
// SCE-MAP: mac_tagged.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: crypto.mac-tagged
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MacTagged_ab8e637206fec64f {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum MacTagged {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xab8e637206fec64f

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "crypto.mac-tagged"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes `tag` holds (the bound its type writes), as this build resolved it.
    public static let tagMaxSize: UInt32 = 32

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 231

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:mac_tagged:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:mac_tagged:1\",\"x-sce-source-hash\":\"ab8e637206fec64fd94f9729ea0dc760c46f6ee8da7b6aeb7244fab6ba9c816e\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"tagged\",\"invalid_argument\",\"unknown_key\",\"key_retired\",\"unavailable\"]},\"tag\":{\"type\":\"string\",\"maxLength\":32,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}},\"required\":[\"outcome\",\"tag\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct MacTaggedPayload: Equatable, Sendable {
    public var outcome: MacOutcome
    public var tag: [UInt8]

    public init(outcome: MacOutcome, tag: [UInt8]) {
        self.outcome = outcome
        self.tag = tag
    }
}
