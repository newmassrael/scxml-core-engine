// SCE-GENERATED — DO NOT EDIT
// source-hash: 06283aef1316d9d2dadf79801acbee33749029841f2d21eaa79f15d45c293736
// source: enum_content_line_role.scxml
// SCE-MAP: enum_content_line_role.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint16"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `enum_content_line_role` (sce:kind="enum").
public enum EnumContentLineRole: UInt16, CaseIterable, Sendable {
    case chair = 10
    case participant = 300
    case observer = 4000

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .chair: return "chair"
        case .participant: return "participant"
        case .observer: return "observer"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: EnumContentLineRole) -> UInt16 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt16) -> EnumContentLineRole? {
        EnumContentLineRole(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "chair": self = .chair
        case "participant": self = .participant
        case "observer": self = .observer
        default: return nil
        }
    }
}

extension EnumContentLineRole {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x06283aef1316d9d2
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_EnumContentLineRole_06283aef1316d9d2 {}
