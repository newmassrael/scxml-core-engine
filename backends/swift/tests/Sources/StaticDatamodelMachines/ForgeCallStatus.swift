// SCE-GENERATED — DO NOT EDIT
// source-hash: 218c5210fb10888e5b7855520aab700c03b51bcae12c4520a03033abe9d85cf0
// source: forge_call_status.scxml
// SCE-MAP: forge_call_status.scxml:7 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `forge_call_status` (sce:kind="enum").
public enum ForgeCallStatus: UInt8, CaseIterable, Sendable {
    case open = 1
    case held = 2
    case done = 3

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .open: return "open"
        case .held: return "held"
        case .done: return "done"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: ForgeCallStatus) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> ForgeCallStatus? {
        ForgeCallStatus(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "open": self = .open
        case "held": self = .held
        case "done": self = .done
        default: return nil
        }
    }
}

extension ForgeCallStatus {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x218c5210fb10888e
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ForgeCallStatus_218c5210fb10888e {}
