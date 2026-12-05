// SCE-GENERATED — DO NOT EDIT
// source-hash: 3f04dee985f81714c385eedbb7f82a56e9c26034bdb1c1724c4ea8cba7f9d505
// source: sce:std/link/close_reason.scxml
// SCE-MAP: close_reason.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `close_reason` (sce:kind="enum").
public enum CloseReason: UInt8, CaseIterable, Sendable {
    case asked = 0
    case discarded = 1
    case peer = 2
    case host = 3
    case unclaimed = 4
    case restored = 5
    case dropped = 6

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .asked: return "asked"
        case .discarded: return "discarded"
        case .peer: return "peer"
        case .host: return "host"
        case .unclaimed: return "unclaimed"
        case .restored: return "restored"
        case .dropped: return "dropped"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: CloseReason) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> CloseReason? {
        CloseReason(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "asked": self = .asked
        case "discarded": self = .discarded
        case "peer": self = .peer
        case "host": self = .host
        case "unclaimed": self = .unclaimed
        case "restored": self = .restored
        case "dropped": self = .dropped
        default: return nil
        }
    }
}

extension CloseReason {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x3f04dee985f81714
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_CloseReason_3f04dee985f81714 {}
