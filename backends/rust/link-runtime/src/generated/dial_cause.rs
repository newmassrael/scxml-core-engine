// SCE-GENERATED — DO NOT EDIT
// source-hash: cec5c87c753d0a676a172d0b04dfb5525cbcc213cef436ba3ae30448af97fbf6
// source: dial_cause.scxml
#![doc = "SCE-MAP: dial_cause.scxml:20 :: _forge_body"]
// SCE-MAP: dial_cause.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0xcec5c87c753d0a67;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DialCause {
    #[default]
    Unresolved = 0,
    Unreachable = 1,
    Refused = 2,
    Unsupported = 3,
    InvalidLocator = 4,
    Resources = 5,
    Deadline = 6,
    Other = 7,
}

#[allow(dead_code)]
impl DialCause {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Unresolved),
            1 => Some(Self::Unreachable),
            2 => Some(Self::Refused),
            3 => Some(Self::Unsupported),
            4 => Some(Self::InvalidLocator),
            5 => Some(Self::Resources),
            6 => Some(Self::Deadline),
            7 => Some(Self::Other),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Unresolved => "unresolved",
            Self::Unreachable => "unreachable",
            Self::Refused => "refused",
            Self::Unsupported => "unsupported",
            Self::InvalidLocator => "invalidLocator",
            Self::Resources => "resources",
            Self::Deadline => "deadline",
            Self::Other => "other",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for DialCause {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
