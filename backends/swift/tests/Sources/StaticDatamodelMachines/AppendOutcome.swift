// SCE-GENERATED — DO NOT EDIT
// source-hash: 93df4a62ff3d6de312397ee42a12643d536da9e79ae3ea652ccb1e6799c06517
// source: sce:std/collection/append_outcome.scxml
// SCE-MAP: append_outcome.scxml:24 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `append_outcome` (sce:kind="enum").
public enum AppendOutcome: UInt8, CaseIterable, Sendable {
    case appended = 0
    case full = 1
    case dropped = 2
    case evicted = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .appended: return "appended"
        case .full: return "full"
        case .dropped: return "dropped"
        case .evicted: return "evicted"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: AppendOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> AppendOutcome? {
        AppendOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "appended": self = .appended
        case "full": self = .full
        case "dropped": self = .dropped
        case "evicted": self = .evicted
        default: return nil
        }
    }
}

extension AppendOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x93df4a62ff3d6de3
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AppendOutcome_93df4a62ff3d6de3 {}
