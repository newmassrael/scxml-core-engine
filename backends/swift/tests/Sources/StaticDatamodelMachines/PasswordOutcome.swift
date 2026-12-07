// SCE-GENERATED — DO NOT EDIT
// source-hash: 5da4aea034eb3dcce34c143ddee1fd18d0fa0784014328dd3e1db07fb1c20330
// source: sce:std/auth/password_outcome.scxml
// SCE-MAP: password_outcome.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `password_outcome` (sce:kind="enum").
public enum PasswordOutcome: UInt8, CaseIterable, Sendable {
    case checked = 0
    case invalidArgument = 1
    case busy = 2
    case unavailable = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .checked: return "checked"
        case .invalidArgument: return "invalid_argument"
        case .busy: return "busy"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: PasswordOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> PasswordOutcome? {
        PasswordOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "checked": self = .checked
        case "invalid_argument": self = .invalidArgument
        case "busy": self = .busy
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension PasswordOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x5da4aea034eb3dcc
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_PasswordOutcome_5da4aea034eb3dcc {}
