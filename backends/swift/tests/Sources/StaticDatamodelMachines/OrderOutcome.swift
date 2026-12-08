// SCE-GENERATED — DO NOT EDIT
// source-hash: 6b6c52124c59b04fe0d904dc15556a24b8d4a20b8242c8d11842169698897500
// source: sce:std/graph/order_outcome.scxml
// SCE-MAP: order_outcome.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `order_outcome` (sce:kind="enum").
public enum OrderOutcome: UInt8, CaseIterable, Sendable {
    case acyclic = 0
    case cyclic = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .acyclic: return "acyclic"
        case .cyclic: return "cyclic"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: OrderOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> OrderOutcome? {
        OrderOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "acyclic": self = .acyclic
        case "cyclic": self = .cyclic
        default: return nil
        }
    }
}

extension OrderOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x6b6c52124c59b04f
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OrderOutcome_6b6c52124c59b04f {}
