// SCE-GENERATED — DO NOT EDIT
// source-hash: 941f6a5df50e9572cca0f9ff27509772724eed0bca9864beec3b5926816f1559
// source: tx_outcome.scxml
#![doc = "SCE-MAP: tx_outcome.scxml:31 :: _forge_body"]
// SCE-MAP: tx_outcome.scxml:31 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="enum")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The digest of the document this unit is generated from (docs/adr/0174): a unit
/// that names this one by its path is held to it where the two are compiled.
#[allow(dead_code)]
pub const SCE_DOCUMENT_DIGEST: u64 = 0x941f6a5df50e9572;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TxOutcome {
    #[default]
    Ok = 0,
    SlotFull = 1,
    PoolExhausted = 2,
    PastLimit = 3,
    SlotShort = 4,
    EncodeRefused = 5,
    NoOpenBatch = 6,
    BatchOpen = 7,
    StaleLink = 8,
    NotLower = 9,
    LimitShort = 10,
}

#[allow(dead_code)]
impl TxOutcome {
    /// The carrier value this variant declares.
    pub const fn to_underlying(self) -> u8 {
        self as u8
    }

    /// The variant `raw` declares, or `None` — the declared set is closed,
    /// so a value outside it is not a value of this type.
    pub const fn from_underlying(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Ok),
            1 => Some(Self::SlotFull),
            2 => Some(Self::PoolExhausted),
            3 => Some(Self::PastLimit),
            4 => Some(Self::SlotShort),
            5 => Some(Self::EncodeRefused),
            6 => Some(Self::NoOpenBatch),
            7 => Some(Self::BatchOpen),
            8 => Some(Self::StaleLink),
            9 => Some(Self::NotLower),
            10 => Some(Self::LimitShort),
            _ => None,
        }
    }

    /// The name the document declares for this variant.
    pub const fn declared_name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::SlotFull => "slotFull",
            Self::PoolExhausted => "poolExhausted",
            Self::PastLimit => "pastLimit",
            Self::SlotShort => "slotShort",
            Self::EncodeRefused => "encodeRefused",
            Self::NoOpenBatch => "noOpenBatch",
            Self::BatchOpen => "batchOpen",
            Self::StaleLink => "staleLink",
            Self::NotLower => "notLower",
            Self::LimitShort => "limitShort",
        }
    }
}

/// docs/adr/0108, D1: a value of this enum is a key of a map by the number its
/// document declares for it.
impl ::sce_forge_runtime::portable::MapKey for TxOutcome {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> ::sce_forge_runtime::portable::KeyAtom<'_> {
        ::sce_forge_runtime::portable::KeyAtom::Integer(::core::convert::From::from(
            self.to_underlying(),
        ))
    }
}
