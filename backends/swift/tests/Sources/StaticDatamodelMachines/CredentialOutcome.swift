// SCE-GENERATED — DO NOT EDIT
// source-hash: b5516951a8f8e6d0d3a0ba6a60fe1e10ba746dad86d7b82f02d80408e56980e9
// source: sce:std/auth/credential_outcome.scxml
// SCE-MAP: credential_outcome.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `credential_outcome` (sce:kind="enum").
public enum CredentialOutcome: UInt8, CaseIterable, Sendable {
    case done = 0
    case invalidArgument = 1
    case keyRetired = 2
    case unavailable = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .done: return "done"
        case .invalidArgument: return "invalid_argument"
        case .keyRetired: return "key_retired"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: CredentialOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> CredentialOutcome? {
        CredentialOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "done": self = .done
        case "invalid_argument": self = .invalidArgument
        case "key_retired": self = .keyRetired
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension CredentialOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb5516951a8f8e6d0
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CredentialOutcome_b5516951a8f8e6d0 {}
