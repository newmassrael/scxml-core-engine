// SCE-GENERATED — DO NOT EDIT
// source-hash: 1b3e780bf76724faf5a03e72b525d2e800a4f57fe2c17d9faca4023e2b53c306
// source: sce:std/crypto/random_drawn.scxml
// SCE-MAP: random_drawn.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: crypto.random-drawn
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RandomDrawn_1b3e780bf76724fa {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum RandomDrawn {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x1b3e780bf76724fa

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "crypto.random-drawn"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes `bytes` holds (the bound its type writes, named `random_bytes`), as this build resolved it.
    public static let bytesMaxSize: UInt32 = 256

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 1577

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:random_drawn:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:random_drawn:1\",\"x-sce-source-hash\":\"1b3e780bf76724faf5a03e72b525d2e800a4f57fe2c17d9faca4023e2b53c306\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"outcome\":{\"enum\":[\"drawn\",\"invalid_argument\",\"unavailable\"]},\"bytes\":{\"type\":\"string\",\"maxLength\":256,\"pattern\":\"^[\\\\u0000-\\\\u00ff]*$\"}},\"required\":[\"outcome\",\"bytes\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct RandomDrawnPayload: Equatable, Sendable {
    public var outcome: RandomOutcome
    public var bytes: [UInt8]

    public init(outcome: RandomOutcome, bytes: [UInt8]) {
        self.outcome = outcome
        self.bytes = bytes
    }
}
