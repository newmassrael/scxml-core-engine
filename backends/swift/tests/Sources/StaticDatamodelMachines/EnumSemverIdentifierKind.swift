// SCE-GENERATED — DO NOT EDIT
// source-hash: 3de27246c52868f730ca581f856095d2e0e760d86ce406e31d1570fda29ee829
// source: enum_semver_identifier_kind.scxml
// SCE-MAP: enum_semver_identifier_kind.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `enum_semver_identifier_kind` (sce:kind="enum").
public enum EnumSemverIdentifierKind: UInt8, CaseIterable, Sendable {
    case numeric = 0
    case alphanumeric = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .numeric: return "numeric"
        case .alphanumeric: return "alphanumeric"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: EnumSemverIdentifierKind) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> EnumSemverIdentifierKind? {
        EnumSemverIdentifierKind(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "numeric": self = .numeric
        case "alphanumeric": self = .alphanumeric
        default: return nil
        }
    }
}

extension EnumSemverIdentifierKind {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3de27246c52868f7
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EnumSemverIdentifierKind_3de27246c52868f7 {}
