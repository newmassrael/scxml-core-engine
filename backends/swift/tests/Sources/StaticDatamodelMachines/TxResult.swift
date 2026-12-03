// SCE-GENERATED — DO NOT EDIT
// source-hash: 566a081bff43a6c31ed00a98a7e8d42618ae63a95b964622fdcf096a9e7710a2
// source: sce:std/link/tx_result.scxml
// SCE-MAP: tx_result.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `tx_result` (sce:kind="enum").
public enum TxResult: UInt8, CaseIterable, Sendable {
    case sent = 0
    case dropped = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .sent: return "sent"
        case .dropped: return "dropped"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: TxResult) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> TxResult? {
        TxResult(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "sent": self = .sent
        case "dropped": self = .dropped
        default: return nil
        }
    }
}

extension TxResult {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x566a081bff43a6c3
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TxResult_566a081bff43a6c3 {}
