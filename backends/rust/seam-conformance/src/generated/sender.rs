// SCE-GENERATED — DO NOT EDIT
// source-hash: 9fdad8477e4b5fa4ba80ceb4284595c7627f2062950cc4e631943c87e965171c
// source: sender.scxml
#![doc = "SCE-MAP: sender.scxml:17 :: _forge_body"]
// SCE-MAP: sender.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::tx_result;

/// A byte string of at most 64 bytes, held in place: every `bytes[frame_max=64]` of the seam.
/// It is named by the limit `frame_max`, not by its number, so code that names it compiles
/// unchanged at every number a deployment gives the limit.
pub type SenderBytesFrameMax =
    ::sce_forge_runtime::portable::SceBytes<64, ::sce_forge_runtime::portable::Inline>;

/// The world below the seam `sender` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
pub trait SenderWorld {
    /// The seam `link_tx` below, imported as `link`: its checked caller, which the world holds by value.
    ///
    /// Each operation of it is a world call: its precondition the implementation keeps, its postcondition what the implementation may assume, and its abstract state and its world state are world state of this seam, which only its operations change.
    fn link(&mut self) -> &mut dyn super::link_tx::LinkTxCalls;
}

/// The operations of the seam `sender` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Sender<W: SenderWorld>: Sized {
    /// The operation `send`.
    ///
    /// Requires `world.link.open`.
    ///
    /// Ensures `result === tx_result.sent ? world.link.world.sent === frame : world.link.world.sent === old(world.link.world.sent)`.
    /// Ensures `result === tx_result.sent ? world.link.world.frames === old(world.link.world.frames) + 1 : world.link.world.frames === old(world.link.world.frames)`.
    fn send(&mut self, world: &mut W, frame: &SenderBytesFrameMax) -> tx_result::TxResult;
}

/// What an implementation of the seam `sender` gives its proof (docs/adr/0170,
/// D3): `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait SenderAbstraction {
    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `sender` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SenderFault {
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
    /// What only [`super::SenderCaller`] is, so that no other type answers
    /// [`super::SenderCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `sender` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`SenderCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait SenderCalls: sce_sealed::Sealed {
    /// The operation `send`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`SenderFault`].
    fn send(&mut self, frame: &SenderBytesFrameMax) -> Result<tx_result::TxResult, SenderFault>;
}

/// The checked caller of the seam `sender` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct SenderCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> SenderCaller<T, W, C>
where
    W: SenderWorld,
    T: Sender<W>,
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

impl<T, W, C> sce_sealed::Sealed for SenderCaller<T, W, C>
where
    W: SenderWorld,
    T: Sender<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> SenderCalls for SenderCaller<T, W, C>
where
    W: SenderWorld,
    T: Sender<W>,
    C: FnMut() -> u64,
{
    fn send(&mut self, frame: &SenderBytesFrameMax) -> Result<tx_result::TxResult, SenderFault> {
        Ok(self.body.send(&mut self.world, frame))
    }
}
