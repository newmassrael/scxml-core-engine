// SCE-GENERATED — DO NOT EDIT
// source-hash: 92343e883e825f9bb49d3bbc5b11f1648377e0849b2f7a1449a3035ceb453845
// source: refusal_reason.scxml
#![doc = "SCE-MAP: refusal_reason.scxml:22 :: _forge_body"]
// SCE-MAP: refusal_reason.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x92343e883e825f9b;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RefusalReason {
    #[default]
    Oversize = 0,
    Unmatched = 1,
    NeedMoreBytes = 2,
    LengthOutOfRange = 3,
    TooManyElements = 4,
    VleWidthOverflow = 5,
    InvalidUtf8 = 6,
    UndeclaredEnumValue = 7,
    CapacityExceeded = 8,
    VariantArmNotBuilt = 9,
    FixedValueMismatch = 10,
    ValueOutOfRange = 11,
    BytesAllZero = 12,
    CborMalformed = 13,
    CborWrongType = 14,
    CborDuplicateKey = 15,
    CborUnknownVariant = 16,
    CborUnionEntries = 17,
    CborRequiredKeyMissing = 18,
    CborWrongLength = 19,
    CborTooDeep = 20,
    CborOutOfRange = 21,
    LineMalformed = 22,
    LineRequiredMissing = 23,
    LineTooMany = 24,
    LineTooLong = 25,
    LineBadEscape = 26,
    LineBadValue = 27,
    Other = 28,
    TagRefused = 29,
    TagUnmatched = 30,
}

#[allow(dead_code)]
impl RefusalReason {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Oversize),
            1 => Some(Self::Unmatched),
            2 => Some(Self::NeedMoreBytes),
            3 => Some(Self::LengthOutOfRange),
            4 => Some(Self::TooManyElements),
            5 => Some(Self::VleWidthOverflow),
            6 => Some(Self::InvalidUtf8),
            7 => Some(Self::UndeclaredEnumValue),
            8 => Some(Self::CapacityExceeded),
            9 => Some(Self::VariantArmNotBuilt),
            10 => Some(Self::FixedValueMismatch),
            11 => Some(Self::ValueOutOfRange),
            12 => Some(Self::BytesAllZero),
            13 => Some(Self::CborMalformed),
            14 => Some(Self::CborWrongType),
            15 => Some(Self::CborDuplicateKey),
            16 => Some(Self::CborUnknownVariant),
            17 => Some(Self::CborUnionEntries),
            18 => Some(Self::CborRequiredKeyMissing),
            19 => Some(Self::CborWrongLength),
            20 => Some(Self::CborTooDeep),
            21 => Some(Self::CborOutOfRange),
            22 => Some(Self::LineMalformed),
            23 => Some(Self::LineRequiredMissing),
            24 => Some(Self::LineTooMany),
            25 => Some(Self::LineTooLong),
            26 => Some(Self::LineBadEscape),
            27 => Some(Self::LineBadValue),
            28 => Some(Self::Other),
            29 => Some(Self::TagRefused),
            30 => Some(Self::TagUnmatched),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Oversize => "oversize",
            Self::Unmatched => "unmatched",
            Self::NeedMoreBytes => "needMoreBytes",
            Self::LengthOutOfRange => "lengthOutOfRange",
            Self::TooManyElements => "tooManyElements",
            Self::VleWidthOverflow => "vleWidthOverflow",
            Self::InvalidUtf8 => "invalidUtf8",
            Self::UndeclaredEnumValue => "undeclaredEnumValue",
            Self::CapacityExceeded => "capacityExceeded",
            Self::VariantArmNotBuilt => "variantArmNotBuilt",
            Self::FixedValueMismatch => "fixedValueMismatch",
            Self::ValueOutOfRange => "valueOutOfRange",
            Self::BytesAllZero => "bytesAllZero",
            Self::CborMalformed => "cborMalformed",
            Self::CborWrongType => "cborWrongType",
            Self::CborDuplicateKey => "cborDuplicateKey",
            Self::CborUnknownVariant => "cborUnknownVariant",
            Self::CborUnionEntries => "cborUnionEntries",
            Self::CborRequiredKeyMissing => "cborRequiredKeyMissing",
            Self::CborWrongLength => "cborWrongLength",
            Self::CborTooDeep => "cborTooDeep",
            Self::CborOutOfRange => "cborOutOfRange",
            Self::LineMalformed => "lineMalformed",
            Self::LineRequiredMissing => "lineRequiredMissing",
            Self::LineTooMany => "lineTooMany",
            Self::LineTooLong => "lineTooLong",
            Self::LineBadEscape => "lineBadEscape",
            Self::LineBadValue => "lineBadValue",
            Self::Other => "other",
            Self::TagRefused => "tagRefused",
            Self::TagUnmatched => "tagUnmatched",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for RefusalReason {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
