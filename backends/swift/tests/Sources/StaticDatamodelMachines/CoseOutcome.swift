// SCE-GENERATED — DO NOT EDIT
// source-hash: 445c10ecf11d9215aacdf5e23b76a757f22aff2410cf3f65e9adb46494b2bb77
// source: sce:std/crypto/cose_outcome.scxml
// SCE-MAP: cose_outcome.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `cose_outcome` (sce:kind="enum").
public enum CoseOutcome: UInt8, CaseIterable, Sendable {
    case verified = 0
    case invalidArgument = 1
    case unknownKey = 2
    case unavailable = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .verified: return "verified"
        case .invalidArgument: return "invalid_argument"
        case .unknownKey: return "unknown_key"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: CoseOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> CoseOutcome? {
        CoseOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "verified": self = .verified
        case "invalid_argument": self = .invalidArgument
        case "unknown_key": self = .unknownKey
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension CoseOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x445c10ecf11d9215
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CoseOutcome_445c10ecf11d9215 {}
