// SCE-GENERATED — DO NOT EDIT
// source-hash: a6ca508e8f1a7a165b67cb1776fddd836d9a9722583e7c4deb88cbe69058371c
// source: enum_admission_target.scxml
// SCE-MAP: enum_admission_target.scxml:6 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `enum_admission_target` (sce:kind="enum").
public enum EnumAdmissionTarget: UInt8, CaseIterable, Sendable {
    case bestMatching = 0
    case all = 1
    case allComplete = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .bestMatching: return "bestMatching"
        case .all: return "all"
        case .allComplete: return "allComplete"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: EnumAdmissionTarget) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> EnumAdmissionTarget? {
        EnumAdmissionTarget(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "bestMatching": self = .bestMatching
        case "all": self = .all
        case "allComplete": self = .allComplete
        default: return nil
        }
    }
}

extension EnumAdmissionTarget {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa6ca508e8f1a7a16
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EnumAdmissionTarget_a6ca508e8f1a7a16 {}
