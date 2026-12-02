// SCE-GENERATED — DO NOT EDIT
// source-hash: 43d2d1e6b8124344db8c5d8ca46f29188b0d749f20d04a671454ffc1f37f65c6
// source: enum_view_mode.scxml
// SCE-MAP: enum_view_mode.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `enum_view_mode` (sce:kind="enum").
public enum EnumViewMode: UInt8, CaseIterable, Sendable {
    case month = 0
    case week = 1
    case day = 2
    case agendaList = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .month: return "month"
        case .week: return "week"
        case .day: return "day"
        case .agendaList: return "agenda_list"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: EnumViewMode) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> EnumViewMode? {
        EnumViewMode(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "month": self = .month
        case "week": self = .week
        case "day": self = .day
        case "agenda_list": self = .agendaList
        default: return nil
        }
    }
}

extension EnumViewMode {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x43d2d1e6b8124344
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EnumViewMode_43d2d1e6b8124344 {}
