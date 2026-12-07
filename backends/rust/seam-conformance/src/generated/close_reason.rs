// SCE-GENERATED — DO NOT EDIT
// source-hash: 325870f2428c8f8665b2ca191a63b47a7fd11a2f55400942bac30ab29be203f0
// source: close_reason.scxml
#![doc = "SCE-MAP: close_reason.scxml:22 :: _forge_body"]
// SCE-MAP: close_reason.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x325870f2428c8f86;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloseReason {
    #[default]
    Asked = 0,
    Discarded = 1,
    Peer = 2,
    Host = 3,
    Unclaimed = 4,
    Restored = 5,
    Dropped = 6,
}

#[allow(dead_code)]
impl CloseReason {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Asked),
            1 => Some(Self::Discarded),
            2 => Some(Self::Peer),
            3 => Some(Self::Host),
            4 => Some(Self::Unclaimed),
            5 => Some(Self::Restored),
            6 => Some(Self::Dropped),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Discarded => "discarded",
            Self::Peer => "peer",
            Self::Host => "host",
            Self::Unclaimed => "unclaimed",
            Self::Restored => "restored",
            Self::Dropped => "dropped",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for CloseReason {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
