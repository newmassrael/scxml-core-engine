#![doc = "SCE-MAP: every_form:13 :: _forge_body"]
// SCE-MAP: every_form:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::tx_result;
use super::init_outcome;

/// A byte string of at most 16 bytes, held in place: every `bytes[16]` of the seam.
pub type EveryFormBytes16 = ::sce_portable_bytes::SceBytes<16, ::sce_portable_bytes::Inline>;

/// The world below the seam `every_form` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `sent`, `bytes[16]`, initially empty.
/// - `lent`, `uint8`, initially `0`.
pub trait EveryFormWorld {
    /// The handle `frame_buffer`: a value the world gives and takes back.
    /// An implementation, generic over its world, knows it by its name alone, so it neither copies, nor makes, nor computes with one.
    type FrameBuffer;

    /// The world call `borrow`.
    ///
    /// Ensures `lent >= old(lent)`.
    fn borrow(&mut self) -> Option<Self::FrameBuffer>;

    /// The world call `release`.
    ///
    /// Requires `lent > 0`.
    ///
    /// Ensures `lent + 1 === old(lent)`.
    fn release(&mut self, buffer: Self::FrameBuffer);
}

/// The operations of the seam `every_form` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait EveryForm<W: EveryFormWorld>: Sized {
    /// The initialisation: `Ok` with the implementation's state, whose abstraction is [`EveryFormState::initial`], or the declared failure the world refused it with.
    ///
    /// Requires `budget > 0`.
    ///
    /// Ensures `result === init_outcome.ready ? world.lent === 0 : true`.
    ///
    /// Fails with `refused`, a declared failure the caller handles.
    fn init(world: &mut W, budget: u32) -> Result<Self, init_outcome::InitOutcome>;

    /// The operation `tx`.
    ///
    /// Requires `open && len(frame) > 2`.
    ///
    /// Ensures `result === tx_result.sent ? slice(world.sent, 0, 2) === slice(frame, 0, 2) : world.sent === old(world.sent)`.
    /// Ensures `last === result && count === old(count) + 1`.
    ///
    /// Fails with `dropped`, a declared failure the caller handles.
    ///
    /// Returns within 250 us.
    fn tx(&mut self, world: &mut W, frame: &EveryFormBytes16) -> tx_result::TxResult;

    /// The operation `close`.
    ///
    /// Ensures `!open`.
    fn close(&mut self, world: &mut W);
}

/// The abstract state of the seam `every_form` (docs/adr/0170, D1), what its
/// contracts read of an implementation's state:
/// - `open`, `bool`, initially `false`.
/// - `count`, `int16`, initially `-3`.
/// - `last`, `enum:tx_result`, initially `dropped`.
/// - `marks`, `list<uint8>[3..3]`, initially `1, 2, 3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EveryFormState {
    pub open: bool,
    pub count: i16,
    pub last: tx_result::TxResult,
    pub marks: [u8; 3],
}

impl EveryFormState {
    /// The abstract state before the first operation, each field's `initial`.
    pub fn initial() -> Self {
        Self {
            open: false,
            count: -3,
            last: tx_result::TxResult::Dropped,
            marks: [1, 2, 3],
        }
    }
}

/// What an implementation of the seam `every_form` gives its proof (docs/adr/0170,
/// D3): `abs`, the abstract state its own state stands for, and `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait EveryFormAbstraction {
    /// `abs`: the abstract state this state stands for.
    fn abstract_state(&self) -> EveryFormState;

    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}
