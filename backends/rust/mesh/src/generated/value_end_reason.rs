// SCE-GENERATED — DO NOT EDIT
// source-hash: 7e7926158079232aae88d6fc9074ef51de0496839cbbf31a19af8d2ce72b5245
// source: value_end_reason.scxml
#![doc = "SCE-MAP: value_end_reason.scxml:12 :: _forge_body"]
// SCE-MAP: value_end_reason.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x7e7926158079232a;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueEndReason {
    #[default]
    EndedByClient = 1,
    NotInAudience = 2,
    NotSigned = 3,
    BoundReached = 4,
    NumberUsed = 5,
    ValueGone = 6,
}

#[allow(dead_code)]
impl ValueEndReason {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::EndedByClient),
            2 => Some(Self::NotInAudience),
            3 => Some(Self::NotSigned),
            4 => Some(Self::BoundReached),
            5 => Some(Self::NumberUsed),
            6 => Some(Self::ValueGone),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::EndedByClient => "endedByClient",
            Self::NotInAudience => "notInAudience",
            Self::NotSigned => "notSigned",
            Self::BoundReached => "boundReached",
            Self::NumberUsed => "numberUsed",
            Self::ValueGone => "valueGone",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for ValueEndReason {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
