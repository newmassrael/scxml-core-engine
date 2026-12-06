// SCE-GENERATED — DO NOT EDIT
// source-hash: 4dbdabd8d5f9554e2e79e8ae25d70b3ef177d0d521c1cfe2fa2ef50a0fd6ce44
// source: tx_slot.scxml
#![doc = "SCE-MAP: tx_slot.scxml:35 :: _forge_body"]
// SCE-MAP: tx_slot.scxml:35 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::slot_outcome;

/// The world below the seam `tx_slot` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `lent`, `bool`, initially `false`.
/// - `lent_slot`, `uint32`, initially `0`.
/// - `lent_size`, `uint16`, initially `0`.
/// - `frames`, `uint64`, initially `0`.
/// - `sent_slot`, `uint32`, initially `0`.
/// - `sent_length`, `uint16`, initially `0`.
/// - `returned`, `uint64`, initially `0`.
pub trait TxSlotWorld {
    /// The world call `lend`.
    ///
    /// Ensures `result === !old(lent)`.
    /// Ensures `lent`.
    /// Ensures `result ? lent_size > 0 : lent_slot === old(lent_slot) && lent_size === old(lent_size)`.
    fn lend(&mut self) -> bool;

    /// The world call `which`.
    ///
    /// Ensures `result === old(lent_slot)`.
    fn which(&mut self) -> u32;

    /// The world call `capacity`.
    ///
    /// Ensures `old(lent) && slot === old(lent_slot) ? result === old(lent_size) : result === 0`.
    fn capacity(&mut self, slot: u32) -> u16;

    /// The world call `transmit`.
    ///
    /// Ensures `result === (old(lent) && slot === old(lent_slot) && length <= old(lent_size))`.
    /// Ensures `result ? frames === old(frames) + 1 && sent_slot === slot && sent_length === length && !lent : frames === old(frames) && sent_slot === old(sent_slot) && sent_length === old(sent_length) && lent === old(lent)`.
    fn transmit(&mut self, slot: u32, length: u16) -> bool;

    /// The world call `release`.
    ///
    /// Ensures `result === (old(lent) && slot === old(lent_slot))`.
    /// Ensures `result ? returned === old(returned) + 1 && !lent : returned === old(returned) && lent === old(lent)`.
    fn release(&mut self, slot: u32) -> bool;
}

/// The operations of the seam `tx_slot` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait TxSlot<W: TxSlotWorld>: Sized {
    /// The operation `acquire`.
    ///
    /// Ensures `result === slot_outcome.done ? !old(world.lent) : old(world.lent)`.
    /// Ensures `world.lent && held === world.lent_slot`.
    /// Ensures `result === slot_outcome.done ? world.lent_size > 0 : world.lent_slot === old(world.lent_slot) && world.lent_size === old(world.lent_size)`.
    fn acquire(&mut self, world: &mut W) -> slot_outcome::SlotOutcome;

    /// The operation `storage`.
    ///
    /// Ensures `old(world.lent) && old(held) === old(world.lent_slot) ? result === old(world.lent_size) : result === 0`.
    fn storage(&mut self, world: &mut W) -> u16;

    /// The operation `send`.
    ///
    /// Ensures `result === slot_outcome.done ? old(world.lent) && old(held) === old(world.lent_slot) && length <= old(world.lent_size) : !(old(world.lent) && old(held) === old(world.lent_slot) && length <= old(world.lent_size))`.
    /// Ensures `result === slot_outcome.done ? world.frames === old(world.frames) + 1 && world.sent_slot === old(held) && world.sent_length === length && !world.lent : world.frames === old(world.frames) && world.sent_slot === old(world.sent_slot) && world.sent_length === old(world.sent_length) && world.lent === old(world.lent)`.
    fn send(&mut self, world: &mut W, length: u16) -> slot_outcome::SlotOutcome;

    /// The operation `abort`.
    ///
    /// Ensures `result === slot_outcome.done ? old(world.lent) && old(held) === old(world.lent_slot) : !(old(world.lent) && old(held) === old(world.lent_slot))`.
    /// Ensures `result === slot_outcome.done ? world.returned === old(world.returned) + 1 && !world.lent : world.returned === old(world.returned) && world.lent === old(world.lent)`.
    fn abort(&mut self, world: &mut W) -> slot_outcome::SlotOutcome;
}

/// The abstract state of the seam `tx_slot` (docs/adr/0170, D1), what its
/// contracts read of an implementation's state:
/// - `held`, `uint32`, initially `0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxSlotState {
    pub held: u32,
}

impl TxSlotState {
    /// The abstract state before the first operation, each field's `initial`.
    pub fn initial() -> Self {
        Self { held: 0 }
    }
}

/// What an implementation of the seam `tx_slot` gives its proof (docs/adr/0170,
/// D3): `abs`, the abstract state its own state stands for, and `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait TxSlotAbstraction {
    /// `abs`: the abstract state this state stands for.
    fn abstract_state(&self) -> TxSlotState;

    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `tx_slot` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxSlotFault {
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
    /// What only [`super::TxSlotCaller`] is, so that no other type answers
    /// [`super::TxSlotCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `tx_slot` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`TxSlotCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait TxSlotCalls: sce_sealed::Sealed {
    /// The operation `acquire`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`TxSlotFault`].
    fn acquire(&mut self) -> Result<slot_outcome::SlotOutcome, TxSlotFault>;

    /// The operation `storage`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`TxSlotFault`].
    fn storage(&mut self) -> Result<u16, TxSlotFault>;

    /// The operation `send`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`TxSlotFault`].
    fn send(&mut self, length: u16) -> Result<slot_outcome::SlotOutcome, TxSlotFault>;

    /// The operation `abort`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`TxSlotFault`].
    fn abort(&mut self) -> Result<slot_outcome::SlotOutcome, TxSlotFault>;
}

/// The checked caller of the seam `tx_slot` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct TxSlotCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> TxSlotCaller<T, W, C>
where
    W: TxSlotWorld,
    T: TxSlot<W>,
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

impl<T, W, C> sce_sealed::Sealed for TxSlotCaller<T, W, C>
where
    W: TxSlotWorld,
    T: TxSlot<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> TxSlotCalls for TxSlotCaller<T, W, C>
where
    W: TxSlotWorld,
    T: TxSlot<W>,
    C: FnMut() -> u64,
{
    fn acquire(&mut self) -> Result<slot_outcome::SlotOutcome, TxSlotFault> {
        Ok(self.body.acquire(&mut self.world))
    }

    fn storage(&mut self) -> Result<u16, TxSlotFault> {
        Ok(self.body.storage(&mut self.world))
    }

    fn send(&mut self, length: u16) -> Result<slot_outcome::SlotOutcome, TxSlotFault> {
        Ok(self.body.send(&mut self.world, length))
    }

    fn abort(&mut self) -> Result<slot_outcome::SlotOutcome, TxSlotFault> {
        Ok(self.body.abort(&mut self.world))
    }
}
