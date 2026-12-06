// SCE-GENERATED — DO NOT EDIT
// source-hash: ae400ea8f0106b7e51c49eb0923505b8a44bd6e4c36e20c7760a4ef679f51fe9
// source: sce:std/link/dial_cause.scxml
// SCE-MAP: dial_cause.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `dial_cause` (sce:kind="enum").
public enum DialCause: UInt8, CaseIterable, Sendable {
    case unresolved = 0
    case unreachable = 1
    case refused = 2
    case unsupported = 3
    case invalidLocator = 4
    case resources = 5
    case deadline = 6
    case other = 7

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .unresolved: return "unresolved"
        case .unreachable: return "unreachable"
        case .refused: return "refused"
        case .unsupported: return "unsupported"
        case .invalidLocator: return "invalidLocator"
        case .resources: return "resources"
        case .deadline: return "deadline"
        case .other: return "other"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: DialCause) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> DialCause? {
        DialCause(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "unresolved": self = .unresolved
        case "unreachable": self = .unreachable
        case "refused": self = .refused
        case "unsupported": self = .unsupported
        case "invalidLocator": self = .invalidLocator
        case "resources": self = .resources
        case "deadline": self = .deadline
        case "other": self = .other
        default: return nil
        }
    }
}

extension DialCause {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xae400ea8f0106b7e
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_DialCause_ae400ea8f0106b7e {}
