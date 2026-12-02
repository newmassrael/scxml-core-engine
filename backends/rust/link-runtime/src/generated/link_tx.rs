// SCE-GENERATED — DO NOT EDIT
// source-hash: 9c3e9e2c19cc1bced42cc903fc23c0bf9bfe0c76748601f91dfd6d1307f88155
// source: link_tx.scxml
#![doc = "SCE-MAP: link_tx.scxml:17 :: _forge_body"]
// SCE-MAP: link_tx.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::init_outcome;
use super::tx_result;

/// A byte string of at most 64 bytes, held in place: every `bytes[64]` of the seam.
pub type LinkTxBytes64 = ::sce_portable_bytes::SceBytes<64, ::sce_portable_bytes::Inline>;

/// The world below the seam `link_tx` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `sent`, `bytes[64]`, initially empty.
pub trait LinkTxWorld {
    /// The handle `frame_buffer`: a value the world gives and takes back.
    /// An implementation, generic over its world, knows it by its name alone, so it neither copies, nor makes, nor computes with one.
    type FrameBuffer;

    /// The world call `transmit`.
    ///
    /// Ensures `result === tx_result.sent ? sent === bytes : sent === old(sent)`.
    fn transmit(&mut self, bytes: &LinkTxBytes64) -> tx_result::TxResult;
}

/// The operations of the seam `link_tx` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait LinkTx<W: LinkTxWorld>: Sized {
    /// The initialisation: `Ok` with the implementation's state, whose abstraction is [`LinkTxState::initial`], or the declared failure the world refused it with.
    ///
    /// Fails with `refused`, a declared failure the caller handles.
    fn init(world: &mut W) -> Result<Self, init_outcome::InitOutcome>;

    /// The operation `tx`.
    ///
    /// Requires `open`.
    ///
    /// Ensures `result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)`.
    fn tx(&mut self, world: &mut W, frame: &LinkTxBytes64) -> tx_result::TxResult;
}

/// The abstract state of the seam `link_tx` (docs/adr/0170, D1), what its
/// contracts read of an implementation's state:
/// - `open`, `bool`, initially `true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTxState {
    pub open: bool,
}

impl LinkTxState {
    /// The abstract state before the first operation, each field's `initial`.
    pub fn initial() -> Self {
        Self { open: true }
    }
}

/// What an implementation of the seam `link_tx` gives its proof (docs/adr/0170,
/// D3): `abs`, the abstract state its own state stands for, and `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait LinkTxAbstraction {
    /// `abs`: the abstract state this state stands for.
    fn abstract_state(&self) -> LinkTxState;

    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}
