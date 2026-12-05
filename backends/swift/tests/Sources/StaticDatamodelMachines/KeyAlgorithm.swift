// SCE-GENERATED — DO NOT EDIT
// source-hash: 02cc1a267173de3aa28d8c48bfc0191339dbda20b306c0d15670adfdc9e33738
// source: sce:std/host/key_algorithm.scxml
// SCE-MAP: key_algorithm.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `key_algorithm` (sce:kind="enum").
public enum KeyAlgorithm: UInt8, CaseIterable, Sendable {
    case hmacSha256 = 0
    case hmacSha1 = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .hmacSha256: return "hmac_sha256"
        case .hmacSha1: return "hmac_sha1"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: KeyAlgorithm) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> KeyAlgorithm? {
        KeyAlgorithm(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "hmac_sha256": self = .hmacSha256
        case "hmac_sha1": self = .hmacSha1
        default: return nil
        }
    }
}

extension KeyAlgorithm {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x02cc1a267173de3a
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_KeyAlgorithm_02cc1a267173de3a {}
