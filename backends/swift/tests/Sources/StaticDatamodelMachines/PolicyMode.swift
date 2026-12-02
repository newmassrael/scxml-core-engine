// SCE-GENERATED — DO NOT EDIT
// source-hash: 91777514784ff049197bb4be13d8217c48c06091dd66e59ef0127df9e6b93b19
// source: policy_mode.scxml
// SCE-MAP: policy_mode.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `policy_mode` (sce:kind="enum").
public enum PolicyMode: UInt8, CaseIterable, Sendable {
    case relaxed = 0
    case strict = 1

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .relaxed: return "relaxed"
        case .strict: return "strict"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: PolicyMode) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> PolicyMode? {
        PolicyMode(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "relaxed": self = .relaxed
        case "strict": self = .strict
        default: return nil
        }
    }
}

extension PolicyMode {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x91777514784ff049
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_PolicyMode_91777514784ff049 {}
