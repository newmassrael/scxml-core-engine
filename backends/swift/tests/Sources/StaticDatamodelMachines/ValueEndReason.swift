// SCE-GENERATED — DO NOT EDIT
// source-hash: 9a67a29e3cd31b706ec51241d2a95de5233d22203e088296c9764ea32e9f7627
// source: sce:std/mesh/value_end_reason.scxml
// SCE-MAP: value_end_reason.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `value_end_reason` (sce:kind="enum").
public enum ValueEndReason: UInt8, CaseIterable, Sendable {
    case endedByClient = 1
    case notInAudience = 2
    case notSigned = 3
    case boundReached = 4
    case numberUsed = 5
    case valueGone = 6

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .endedByClient: return "endedByClient"
        case .notInAudience: return "notInAudience"
        case .notSigned: return "notSigned"
        case .boundReached: return "boundReached"
        case .numberUsed: return "numberUsed"
        case .valueGone: return "valueGone"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: ValueEndReason) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> ValueEndReason? {
        ValueEndReason(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "endedByClient": self = .endedByClient
        case "notInAudience": self = .notInAudience
        case "notSigned": self = .notSigned
        case "boundReached": self = .boundReached
        case "numberUsed": self = .numberUsed
        case "valueGone": self = .valueGone
        default: return nil
        }
    }
}

extension ValueEndReason {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x9a67a29e3cd31b70
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ValueEndReason_9a67a29e3cd31b70 {}
