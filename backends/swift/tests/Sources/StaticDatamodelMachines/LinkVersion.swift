// SCE-GENERATED — DO NOT EDIT
// source-hash: f80219ffa6d3e3b6b19ee51a56e0d0cced1763c5d209286a0ed5da2bbe413693
// source: sce:std/mesh/link_version.scxml
// SCE-MAP: link_version.scxml:21 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `link_version` (sce:kind="enum").
public enum LinkVersion: UInt8, CaseIterable, Sendable {
    case bare = 1
    case framed = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .bare: return "bare"
        case .framed: return "framed"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: LinkVersion) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> LinkVersion? {
        LinkVersion(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "bare": self = .bare
        case "framed": self = .framed
        default: return nil
        }
    }
}

extension LinkVersion {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xf80219ffa6d3e3b6
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_LinkVersion_f80219ffa6d3e3b6 {}
