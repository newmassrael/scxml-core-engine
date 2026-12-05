// SCE-GENERATED — DO NOT EDIT
// source-hash: 472840b343a1159ff53c186c500e64251568517aee3ce0b3af09a0b336df2699
// source: sce:std/link/tx_outcome.scxml
// SCE-MAP: tx_outcome.scxml:31 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `tx_outcome` (sce:kind="enum").
public enum TxOutcome: UInt8, CaseIterable, Sendable {
    case ok = 0
    case slotFull = 1
    case poolExhausted = 2
    case pastLimit = 3
    case slotShort = 4
    case encodeRefused = 5
    case noOpenBatch = 6
    case batchOpen = 7
    case staleLink = 8
    case notLower = 9
    case limitShort = 10

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .ok: return "ok"
        case .slotFull: return "slotFull"
        case .poolExhausted: return "poolExhausted"
        case .pastLimit: return "pastLimit"
        case .slotShort: return "slotShort"
        case .encodeRefused: return "encodeRefused"
        case .noOpenBatch: return "noOpenBatch"
        case .batchOpen: return "batchOpen"
        case .staleLink: return "staleLink"
        case .notLower: return "notLower"
        case .limitShort: return "limitShort"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: TxOutcome) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> TxOutcome? {
        TxOutcome(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "ok": self = .ok
        case "slotFull": self = .slotFull
        case "poolExhausted": self = .poolExhausted
        case "pastLimit": self = .pastLimit
        case "slotShort": self = .slotShort
        case "encodeRefused": self = .encodeRefused
        case "noOpenBatch": self = .noOpenBatch
        case "batchOpen": self = .batchOpen
        case "staleLink": self = .staleLink
        case "notLower": self = .notLower
        case "limitShort": self = .limitShort
        default: return nil
        }
    }
}

extension TxOutcome {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x472840b343a1159f
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TxOutcome_472840b343a1159f {}
