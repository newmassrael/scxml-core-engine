// SCE-GENERATED — DO NOT EDIT
// source-hash: 3d83c29e31bf23c808375a5078ab6fe95294612eaee1394e2c9b317a0f16ecd7
// source: sce:std/link/lend_outcome.scxml
// SCE-MAP: lend_outcome.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `lend_outcome` (sce:kind="enum").
public enum LendOutcome: UInt8, CaseIterable, Sendable {
    case held = 0
    case done = 1
    case refused = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .held: return "held"
        case .done: return "done"
        case .refused: return "refused"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: LendOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> LendOutcome? {
        LendOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "held": self = .held
        case "done": self = .done
        case "refused": self = .refused
        default: return nil
        }
    }
}

extension LendOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3d83c29e31bf23c8
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LendOutcome_3d83c29e31bf23c8 {}
