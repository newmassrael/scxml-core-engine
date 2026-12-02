// SCE-GENERATED — DO NOT EDIT
// source-hash: c8dbd7025e6276c104b2cdfc73ad2f4136c50815d80807258fdeded7459f2b79
// source: shape_kind.scxml
// SCE-MAP: shape_kind.scxml:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `shape_kind` (sce:kind="enum").
public enum ShapeKind: UInt8, CaseIterable, Sendable {
    case dot = 0
    case circle = 1
    case rect = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .dot: return "dot"
        case .circle: return "circle"
        case .rect: return "rect"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: ShapeKind) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> ShapeKind? {
        ShapeKind(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "dot": self = .dot
        case "circle": self = .circle
        case "rect": self = .rect
        default: return nil
        }
    }
}

extension ShapeKind {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xc8dbd7025e6276c1
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ShapeKind_c8dbd7025e6276c1 {}
