// SCE-GENERATED — DO NOT EDIT
// source-hash: c21c9ccdb8fbccbf9c7d136074028287c5abecbce3ed83ca550b83e5c9af8736
// source: refusal_reason.scxml
#![doc = "SCE-MAP: refusal_reason.scxml:17 :: _forge_body"]
// SCE-MAP: refusal_reason.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xc21c9ccdb8fbccbf;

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
    CborMalformed = 10,
    CborWrongType = 11,
    CborDuplicateKey = 12,
    CborUnknownVariant = 13,
    CborUnionEntries = 14,
    CborRequiredKeyMissing = 15,
    CborWrongLength = 16,
    CborTooDeep = 17,
    CborOutOfRange = 18,
    LineMalformed = 19,
    LineRequiredMissing = 20,
    LineTooMany = 21,
    LineTooLong = 22,
    LineBadEscape = 23,
    LineBadValue = 24,
    Other = 25,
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
            10 => Some(Self::CborMalformed),
            11 => Some(Self::CborWrongType),
            12 => Some(Self::CborDuplicateKey),
            13 => Some(Self::CborUnknownVariant),
            14 => Some(Self::CborUnionEntries),
            15 => Some(Self::CborRequiredKeyMissing),
            16 => Some(Self::CborWrongLength),
            17 => Some(Self::CborTooDeep),
            18 => Some(Self::CborOutOfRange),
            19 => Some(Self::LineMalformed),
            20 => Some(Self::LineRequiredMissing),
            21 => Some(Self::LineTooMany),
            22 => Some(Self::LineTooLong),
            23 => Some(Self::LineBadEscape),
            24 => Some(Self::LineBadValue),
            25 => Some(Self::Other),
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
