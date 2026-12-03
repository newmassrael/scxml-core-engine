// SCE-GENERATED — DO NOT EDIT
// source-hash: 60ab1776daa05de2d31f3a59683c1eb50d80aede3a906d16692dc09723333c0b
// source: enum_sort_direction.scxml
// SCE-MAP: enum_sort_direction.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `enum_sort_direction` (sce:kind="enum").
public enum EnumSortDirection: UInt8, CaseIterable, Sendable {
    case asc = 0
    case desc = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .asc: return "asc"
        case .desc: return "desc"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: EnumSortDirection) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> EnumSortDirection? {
        EnumSortDirection(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "asc": self = .asc
        case "desc": self = .desc
        default: return nil
        }
    }
}

extension EnumSortDirection {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x60ab1776daa05de2
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EnumSortDirection_60ab1776daa05de2 {}
