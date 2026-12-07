// SCE-GENERATED — DO NOT EDIT
// source-hash: 696e82704fd9bc1caee10734cff84e5b17aecfdf974958adef65f6d9af98252e
// source: close_cause.scxml
#![doc = "SCE-MAP: close_cause.scxml:14 :: _forge_body"]
// SCE-MAP: close_cause.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x696e82704fd9bc1c;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloseCause {
    #[default]
    Peer = 0,
    Host = 1,
}

#[allow(dead_code)]
impl CloseCause {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Peer),
            1 => Some(Self::Host),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Peer => "peer",
            Self::Host => "host",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for CloseCause {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
