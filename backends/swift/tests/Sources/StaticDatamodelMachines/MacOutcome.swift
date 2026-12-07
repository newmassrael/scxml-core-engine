// SCE-GENERATED — DO NOT EDIT
// source-hash: 274352ff210c5acf8d5e11d7822d82e1a251067fb8d199b528e968429a135150
// source: sce:std/crypto/mac_outcome.scxml
// SCE-MAP: mac_outcome.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `mac_outcome` (sce:kind="enum").
public enum MacOutcome: UInt8, CaseIterable, Sendable {
    case tagged = 0
    case invalidArgument = 1
    case unknownKey = 2
    case keyRetired = 3
    case unavailable = 4

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .tagged: return "tagged"
        case .invalidArgument: return "invalid_argument"
        case .unknownKey: return "unknown_key"
        case .keyRetired: return "key_retired"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: MacOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> MacOutcome? {
        MacOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "tagged": self = .tagged
        case "invalid_argument": self = .invalidArgument
        case "unknown_key": self = .unknownKey
        case "key_retired": self = .keyRetired
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension MacOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x274352ff210c5acf
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_MacOutcome_274352ff210c5acf {}
