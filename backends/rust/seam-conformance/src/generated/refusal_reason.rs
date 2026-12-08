// SCE-GENERATED — DO NOT EDIT
// source-hash: 2ee4d022e28444064b7469ea3244b46ea41eac566e1b12b80475de06fc8b0c1c
// source: refusal_reason.scxml
#![doc = "SCE-MAP: refusal_reason.scxml:17 :: _forge_body"]
// SCE-MAP: refusal_reason.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x2ee4d022e2844406;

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
    CborMalformed = 11,
    CborWrongType = 12,
    CborDuplicateKey = 13,
    CborUnknownVariant = 14,
    CborUnionEntries = 15,
    CborRequiredKeyMissing = 16,
    CborWrongLength = 17,
    CborTooDeep = 18,
    CborOutOfRange = 19,
    LineMalformed = 20,
    LineRequiredMissing = 21,
    LineTooMany = 22,
    LineTooLong = 23,
    LineBadEscape = 24,
    LineBadValue = 25,
    Other = 26,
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
            11 => Some(Self::CborMalformed),
            12 => Some(Self::CborWrongType),
            13 => Some(Self::CborDuplicateKey),
            14 => Some(Self::CborUnknownVariant),
            15 => Some(Self::CborUnionEntries),
            16 => Some(Self::CborRequiredKeyMissing),
            17 => Some(Self::CborWrongLength),
            18 => Some(Self::CborTooDeep),
            19 => Some(Self::CborOutOfRange),
            20 => Some(Self::LineMalformed),
            21 => Some(Self::LineRequiredMissing),
            22 => Some(Self::LineTooMany),
            23 => Some(Self::LineTooLong),
            24 => Some(Self::LineBadEscape),
            25 => Some(Self::LineBadValue),
            26 => Some(Self::Other),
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
