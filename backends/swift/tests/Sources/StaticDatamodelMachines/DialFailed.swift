// SCE-GENERATED — DO NOT EDIT
// source-hash: 2e0150e99e3bc24c6f61625487a3da96e408794f724416287b768c91593b2ac6
// source: sce:std/link/dial_failed.scxml
// SCE-MAP: dial_failed.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="event-schema")
// Runtime: none
// Event name: link.dial-failed
// Do not edit — regenerate from the source SCXML file.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_DialFailed_2e0150e99e3bc24c {}

/// The event this schema types and its revision, as a host names them. A caseless
/// enum of the module, as an algorithm's is, so two schemas never share a constant.
public enum DialFailed {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x2e0150e99e3bc24c

    /// The event this schema types (`sce:event-name`).
    public static let eventName: String = "link.dial-failed"

    /// The revision of the schema (`sce:revision`, 1 when the document declares none).
    public static let revision: UInt32 = 1

    /// The most bytes the event's `_event.data` JSON text takes: every list full, every text at its
    /// bound, every number at its longest spelling.
    public static let dataMaxLen: UInt64 = 44

    /// The id of the payload's schema, `urn:sce:schema:<document>:<revision>`: the `$id` of
    /// `jsonSchema`.
    public static let schemaID: String = "urn:sce:schema:dial_failed:1"

    /// The payload as a JSON Schema (2020-12): one spelling of each value, every bound as this
    /// build resolved it, a text's in UTF-8 bytes in `x-sce-max-bytes`.
    public static let jsonSchema: String = "{\"$schema\":\"https://json-schema.org/draft/2020-12/schema\",\"$id\":\"urn:sce:schema:dial_failed:1\",\"x-sce-source-hash\":\"2e0150e99e3bc24c6f61625487a3da96e408794f724416287b768c91593b2ac6\",\"description\":\"x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters\",\"type\":\"object\",\"properties\":{\"cause\":{\"enum\":[\"unresolved\",\"unreachable\",\"refused\",\"unsupported\",\"invalidLocator\",\"resources\",\"deadline\",\"other\"]},\"retriable\":{\"type\":\"boolean\"}},\"required\":[\"cause\",\"retriable\"],\"additionalProperties\":false}"
}

/// The payload of the event: a struct of the schema's fields in the schema's order, built
/// whole by its initialiser, every field written: no type has a value nobody wrote
/// (docs/adr/0099, section 4). A value, so a host that reads one holds a copy.
public struct DialFailedPayload: Equatable, Sendable {
    public var cause: DialCause
    public var retriable: Bool

    public init(cause: DialCause, retriable: Bool) {
        self.cause = cause
        self.retriable = retriable
    }
}
