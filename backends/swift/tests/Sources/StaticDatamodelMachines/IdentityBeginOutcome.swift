// SCE-GENERATED — DO NOT EDIT
// source-hash: a7cb28d68bb8654a07ad56c818d4c3c1ef804cefa609574b694c1f3279cc02b7
// source: sce:std/auth/identity_begin_outcome.scxml
// SCE-MAP: identity_begin_outcome.scxml:24 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `identity_begin_outcome` (sce:kind="enum").
public enum IdentityBeginOutcome: UInt8, CaseIterable, Sendable {
    case invalidArgument = 0
    case unknownProvider = 1
    case busy = 2
    case providerUnreachable = 3
    case begun = 4

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .invalidArgument: return "invalid_argument"
        case .unknownProvider: return "unknown_provider"
        case .busy: return "busy"
        case .providerUnreachable: return "provider_unreachable"
        case .begun: return "begun"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: IdentityBeginOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> IdentityBeginOutcome? {
        IdentityBeginOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "invalid_argument": self = .invalidArgument
        case "unknown_provider": self = .unknownProvider
        case "busy": self = .busy
        case "provider_unreachable": self = .providerUnreachable
        case "begun": self = .begun
        default: return nil
        }
    }
}

extension IdentityBeginOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa7cb28d68bb8654a
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_IdentityBeginOutcome_a7cb28d68bb8654a {}
