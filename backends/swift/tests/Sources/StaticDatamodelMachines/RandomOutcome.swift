// SCE-GENERATED — DO NOT EDIT
// source-hash: d18b003e733e678cd4dd7814a2848b498405993dabcb462f868424452fba84bb
// source: sce:std/crypto/random_outcome.scxml
// SCE-MAP: random_outcome.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `random_outcome` (sce:kind="enum").
public enum RandomOutcome: UInt8, CaseIterable, Sendable {
    case drawn = 0
    case invalidArgument = 1
    case unavailable = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .drawn: return "drawn"
        case .invalidArgument: return "invalid_argument"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: RandomOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> RandomOutcome? {
        RandomOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "drawn": self = .drawn
        case "invalid_argument": self = .invalidArgument
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension RandomOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xd18b003e733e678c
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RandomOutcome_d18b003e733e678c {}
