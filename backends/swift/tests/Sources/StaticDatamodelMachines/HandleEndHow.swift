// SCE-GENERATED — DO NOT EDIT
// source-hash: 1565f977bf270e8c1a5786defc05028fb04bcf377329b05319ff7e23bda5848e
// source: sce:std/host/handle_end_how.scxml
// SCE-MAP: handle_end_how.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `handle_end_how` (sce:kind="enum").
public enum HandleEndHow: UInt8, CaseIterable, Sendable {
    case explicit = 0
    case dropped = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .explicit: return "explicit"
        case .dropped: return "dropped"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: HandleEndHow) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> HandleEndHow? {
        HandleEndHow(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "explicit": self = .explicit
        case "dropped": self = .dropped
        default: return nil
        }
    }
}

extension HandleEndHow {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x1565f977bf270e8c
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_HandleEndHow_1565f977bf270e8c {}
