// SCE-GENERATED — DO NOT EDIT
// source-hash: b5f9cfc92fc5f4c1ca653bf939e1ba4400e9c3522cf68095a5df349717e365b2
// source: sce:std/mesh/rpc_status.scxml
// SCE-MAP: rpc_status.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `rpc_status` (sce:kind="enum").
public enum RpcStatus: UInt8, CaseIterable, Sendable {
    case ok = 0
    case cancelled = 1
    case invalidArgument = 3
    case deadlineExceeded = 4
    case notFound = 5
    case unimplemented = 12
    case internalError = 13
    case unavailable = 14

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .ok: return "ok"
        case .cancelled: return "cancelled"
        case .invalidArgument: return "invalidArgument"
        case .deadlineExceeded: return "deadlineExceeded"
        case .notFound: return "notFound"
        case .unimplemented: return "unimplemented"
        case .internalError: return "internalError"
        case .unavailable: return "unavailable"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: RpcStatus) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> RpcStatus? {
        RpcStatus(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "ok": self = .ok
        case "cancelled": self = .cancelled
        case "invalidArgument": self = .invalidArgument
        case "deadlineExceeded": self = .deadlineExceeded
        case "notFound": self = .notFound
        case "unimplemented": self = .unimplemented
        case "internalError": self = .internalError
        case "unavailable": self = .unavailable
        default: return nil
        }
    }
}

extension RpcStatus {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb5f9cfc92fc5f4c1
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RpcStatus_b5f9cfc92fc5f4c1 {}
