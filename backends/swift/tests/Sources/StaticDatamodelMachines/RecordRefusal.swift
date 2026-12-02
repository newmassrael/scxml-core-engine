// SCE-GENERATED — DO NOT EDIT
// source-hash: 19a127f54c9deebd5f70030e23e03228c6cca2b28c17631c421836bbc812839a
// source: sce:std/shared/record_refusal.scxml
// SCE-MAP: record_refusal.scxml:39 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `record_refusal` (sce:kind="enum").
public enum RecordRefusal: UInt8, CaseIterable, Sendable {
    case notWriter = 1
    case noRoomForValue = 2
    case noRoomForHistory = 3
    case noRoomForDigest = 4
    case changeTooLarge = 6
    case registerNamedTwice = 7
    case clockExhausted = 8
    case peerRefused = 9

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .notWriter: return "notWriter"
        case .noRoomForValue: return "noRoomForValue"
        case .noRoomForHistory: return "noRoomForHistory"
        case .noRoomForDigest: return "noRoomForDigest"
        case .changeTooLarge: return "changeTooLarge"
        case .registerNamedTwice: return "registerNamedTwice"
        case .clockExhausted: return "clockExhausted"
        case .peerRefused: return "peerRefused"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: RecordRefusal) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> RecordRefusal? {
        RecordRefusal(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "notWriter": self = .notWriter
        case "noRoomForValue": self = .noRoomForValue
        case "noRoomForHistory": self = .noRoomForHistory
        case "noRoomForDigest": self = .noRoomForDigest
        case "changeTooLarge": self = .changeTooLarge
        case "registerNamedTwice": self = .registerNamedTwice
        case "clockExhausted": self = .clockExhausted
        case "peerRefused": self = .peerRefused
        default: return nil
        }
    }
}

extension RecordRefusal {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x19a127f54c9deebd
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RecordRefusal_19a127f54c9deebd {}
