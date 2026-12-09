// SCE-GENERATED — DO NOT EDIT
// source-hash: ec5047e0f8f1b05ed7b613dad9c6b821a1fbfeae16da9aede0d0c591537ee76b
// source: sce:std/mesh/value_page.scxml
// SCE-MAP: value_page.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `value_page` (sce:kind="enum").
public enum ValuePage: UInt8, CaseIterable, Sendable {
    case more = 1
    case last = 2

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .more: return "more"
        case .last: return "last"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: ValuePage) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> ValuePage? {
        ValuePage(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "more": self = .more
        case "last": self = .last
        default: return nil
        }
    }
}

extension ValuePage {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xec5047e0f8f1b05e
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_ValuePage_ec5047e0f8f1b05e {}
