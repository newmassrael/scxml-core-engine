// SCE-GENERATED — DO NOT EDIT
// source-hash: cb656f3e20c92866acf63f7f0e7434680842099a7534898966258de45b967767
// source: sce:std/link/refusal_reason.scxml
// SCE-MAP: refusal_reason.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A closed enum over the document's own carrier (`sce:underlying-type="uint8"`),
// a file of the module that names it: each case holds the number the document
// declares for it, which is not the variant's position. An algorithm and an event
// schema of the module hold a value of it by this type, and a `sce-static` machine
// holds the same enum under a name of its own, written by the same function.

/// The enum `refusal_reason` (sce:kind="enum").
public enum RefusalReason: UInt8, CaseIterable, Sendable {
    case oversize = 0
    case unmatched = 1
    case needMoreBytes = 2
    case lengthOutOfRange = 3
    case tooManyElements = 4
    case vleWidthOverflow = 5
    case invalidUtf8 = 6
    case undeclaredEnumValue = 7
    case capacityExceeded = 8
    case variantArmNotBuilt = 9
    case fixedValueMismatch = 10
    case cborMalformed = 11
    case cborWrongType = 12
    case cborDuplicateKey = 13
    case cborUnknownVariant = 14
    case cborUnionEntries = 15
    case cborRequiredKeyMissing = 16
    case cborWrongLength = 17
    case cborTooDeep = 18
    case cborOutOfRange = 19
    case lineMalformed = 20
    case lineRequiredMissing = 21
    case lineTooMany = 22
    case lineTooLong = 23
    case lineBadEscape = 24
    case lineBadValue = 25
    case other = 26

    /// The name the enum document declares for the value.
    public var declaredName: String {
        switch self {
        case .oversize: return "oversize"
        case .unmatched: return "unmatched"
        case .needMoreBytes: return "needMoreBytes"
        case .lengthOutOfRange: return "lengthOutOfRange"
        case .tooManyElements: return "tooManyElements"
        case .vleWidthOverflow: return "vleWidthOverflow"
        case .invalidUtf8: return "invalidUtf8"
        case .undeclaredEnumValue: return "undeclaredEnumValue"
        case .capacityExceeded: return "capacityExceeded"
        case .variantArmNotBuilt: return "variantArmNotBuilt"
        case .fixedValueMismatch: return "fixedValueMismatch"
        case .cborMalformed: return "cborMalformed"
        case .cborWrongType: return "cborWrongType"
        case .cborDuplicateKey: return "cborDuplicateKey"
        case .cborUnknownVariant: return "cborUnknownVariant"
        case .cborUnionEntries: return "cborUnionEntries"
        case .cborRequiredKeyMissing: return "cborRequiredKeyMissing"
        case .cborWrongLength: return "cborWrongLength"
        case .cborTooDeep: return "cborTooDeep"
        case .cborOutOfRange: return "cborOutOfRange"
        case .lineMalformed: return "lineMalformed"
        case .lineRequiredMissing: return "lineRequiredMissing"
        case .lineTooMany: return "lineTooMany"
        case .lineTooLong: return "lineTooLong"
        case .lineBadEscape: return "lineBadEscape"
        case .lineBadValue: return "lineBadValue"
        case .other: return "other"
        }
    }

    /// The number the enum document declares for the value.
    public static func toUnderlying(_ value: RefusalReason) -> UInt8 {
        value.rawValue
    }

    /// The variant that declares `raw`, and nil for a number no variant declares.
    public static func fromUnderlying(_ raw: UInt8) -> RefusalReason? {
        RefusalReason(rawValue: raw)
    }

    /// The variant the enum document gives `name`, and nil for a name it does not
    /// declare.
    public init?(declaredName: String) {
        switch declaredName {
        case "oversize": self = .oversize
        case "unmatched": self = .unmatched
        case "needMoreBytes": self = .needMoreBytes
        case "lengthOutOfRange": self = .lengthOutOfRange
        case "tooManyElements": self = .tooManyElements
        case "vleWidthOverflow": self = .vleWidthOverflow
        case "invalidUtf8": self = .invalidUtf8
        case "undeclaredEnumValue": self = .undeclaredEnumValue
        case "capacityExceeded": self = .capacityExceeded
        case "variantArmNotBuilt": self = .variantArmNotBuilt
        case "fixedValueMismatch": self = .fixedValueMismatch
        case "cborMalformed": self = .cborMalformed
        case "cborWrongType": self = .cborWrongType
        case "cborDuplicateKey": self = .cborDuplicateKey
        case "cborUnknownVariant": self = .cborUnknownVariant
        case "cborUnionEntries": self = .cborUnionEntries
        case "cborRequiredKeyMissing": self = .cborRequiredKeyMissing
        case "cborWrongLength": self = .cborWrongLength
        case "cborTooDeep": self = .cborTooDeep
        case "cborOutOfRange": self = .cborOutOfRange
        case "lineMalformed": self = .lineMalformed
        case "lineRequiredMissing": self = .lineRequiredMissing
        case "lineTooMany": self = .lineTooMany
        case "lineTooLong": self = .lineTooLong
        case "lineBadEscape": self = .lineBadEscape
        case "lineBadValue": self = .lineBadValue
        case "other": self = .other
        default: return nil
        }
    }
}

extension RefusalReason {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xcb656f3e20c92866
}

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RefusalReason_cb656f3e20c92866 {}
