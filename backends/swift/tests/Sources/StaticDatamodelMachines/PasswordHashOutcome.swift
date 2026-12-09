// SCE-GENERATED — DO NOT EDIT
// source-hash: ccf4dd635f1fd439253628f4296f1ea3c1b5256a1075de6f3b8cc7bef23cf1a3
// source: sce:std/auth/password_hash_outcome.scxml
// SCE-MAP: password_hash_outcome.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `password_hash_outcome` (sce:kind="enum").
public enum PasswordHashOutcome: UInt8, CaseIterable, Sendable {
    case hashed = 0
    case invalidArgument = 1
    case busy = 2
    case unavailable = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .hashed: return "hashed"
        case .invalidArgument: return "invalid_argument"
        case .busy: return "busy"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: PasswordHashOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> PasswordHashOutcome? {
        PasswordHashOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "hashed": self = .hashed
        case "invalid_argument": self = .invalidArgument
        case "busy": self = .busy
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension PasswordHashOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xccf4dd635f1fd439
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_PasswordHashOutcome_ccf4dd635f1fd439 {}
