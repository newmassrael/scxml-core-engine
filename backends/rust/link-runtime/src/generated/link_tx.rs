// SCE-GENERATED — DO NOT EDIT
// source-hash: 5b7baf262fbf6739ca6b597dd20dd0452b3dc6433a557b7334b3d49056c34b03
// source: link_tx.scxml
#![doc = "SCE-MAP: link_tx.scxml:22 :: _forge_body"]
// SCE-MAP: link_tx.scxml:22 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::init_outcome;
use super::tx_result;

/// A byte string of at most 64 bytes, held in place: every `bytes[frame_max=64]` of the seam.
/// It is named by the limit `frame_max`, not by its number, so code that names it compiles
/// unchanged at every number a deployment gives the limit.
pub type LinkTxBytesFrameMax =
    ::sce_forge_runtime::portable::SceBytes<64, ::sce_forge_runtime::portable::Inline>;

/// The world below the seam `link_tx` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `sent`, `bytes[frame_max=64]`, initially empty.
/// - `frames`, `uint64`, initially `0`.
pub trait LinkTxWorld {
    /// The handle `frame_buffer`: a value the world gives and takes back.
    /// An implementation, generic over its world, knows it by its name alone, so it neither copies, nor makes, nor computes with one.
    type FrameBuffer;

    /// The world call `transmit`.
    ///
    /// Ensures `result === tx_result.sent ? sent === bytes : sent === old(sent)`.
    /// Ensures `result === tx_result.sent ? frames === old(frames) + 1 : frames === old(frames)`.
    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> tx_result::TxResult;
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
    /// Ensures `result === tx_result.sent ? world.frames === old(world.frames) + 1 : world.frames === old(world.frames)`.
    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> tx_result::TxResult;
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

/// A breach of the contract of the seam `link_tx` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkTxFault {
    /// A clause of the operation `operation` that reads only its parameters and
    /// its result did not hold of the call: `clause` is the clause as the
    /// document writes it, after `requires` or `ensures`.
    Contract {
        operation: &'static str,
        clause: &'static str,
    },
    /// The operation `operation` returned `took_us` microseconds after it was
    /// called, later than the `within_us` its `<sce:returns within>` allows.
    Timeout {
        operation: &'static str,
        within_us: u64,
        took_us: u64,
    },
}

mod sce_sealed {
    /// What only [`super::LinkTxCaller`] is, so that no other type answers
    /// [`super::LinkTxCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `link_tx` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`LinkTxCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait LinkTxCalls: sce_sealed::Sealed {
    /// The operation `tx`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LinkTxFault`].
    fn tx(&mut self, frame: &LinkTxBytesFrameMax) -> Result<tx_result::TxResult, LinkTxFault>;
}

/// The checked caller of the seam `link_tx` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct LinkTxCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> LinkTxCaller<T, W, C>
where
    W: LinkTxWorld,
    T: LinkTx<W>,
    C: FnMut() -> u64,
{
    /// The caller of `body` over `world`, its calls timed by `clock`.
    pub fn new(body: T, world: W, clock: C) -> Self {
        Self { body, world, clock }
    }

    /// The body the caller calls.
    pub fn body(&self) -> &T {
        &self.body
    }

    /// The world the body calls.
    pub fn world(&self) -> &W {
        &self.world
    }

    /// The body, its world and the clock, given back.
    pub fn into_parts(self) -> (T, W, C) {
        (self.body, self.world, self.clock)
    }
}

impl<T, W, C> sce_sealed::Sealed for LinkTxCaller<T, W, C>
where
    W: LinkTxWorld,
    T: LinkTx<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> LinkTxCalls for LinkTxCaller<T, W, C>
where
    W: LinkTxWorld,
    T: LinkTx<W>,
    C: FnMut() -> u64,
{
    fn tx(&mut self, frame: &LinkTxBytesFrameMax) -> Result<tx_result::TxResult, LinkTxFault> {
        Ok(self.body.tx(&mut self.world, frame))
    }
}
