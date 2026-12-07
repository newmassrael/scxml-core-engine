// SCE-GENERATED — DO NOT EDIT
// source-hash: 3a6bc4eebb44af05caa353ed21fb657ed741d707e63b1c55d6da31392a76aeae
// source: lend_outcome.scxml
#![doc = "SCE-MAP: lend_outcome.scxml:16 :: _forge_body"]
// SCE-MAP: lend_outcome.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x3a6bc4eebb44af05;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LendOutcome {
    #[default]
    Held = 0,
    Done = 1,
    Refused = 2,
}

#[allow(dead_code)]
impl LendOutcome {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Held),
            1 => Some(Self::Done),
            2 => Some(Self::Refused),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Done => "done",
            Self::Refused => "refused",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for LendOutcome {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
