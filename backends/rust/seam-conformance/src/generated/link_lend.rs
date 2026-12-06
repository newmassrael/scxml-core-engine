// SCE-GENERATED — DO NOT EDIT
// source-hash: f69f2d40c0496c71347f24bdb101eba5f0f2cddb72c875fc83e05c5032ce721b
// source: link_lend.scxml
#![doc = "SCE-MAP: link_lend.scxml:43 :: _forge_body"]
// SCE-MAP: link_lend.scxml:43 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::init_outcome;
use super::lend_completion;
use super::lend_outcome;

/// The world below the seam `link_lend` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `accepting`, `bool`, initially `false`.
/// - `frames`, `uint64`, initially `0`.
/// - `sent_slot`, `uint32`, initially `0`.
/// - `sent_generation`, `uint64`, initially `0`.
/// - `sent_length`, `uint32`, initially `0`.
/// - `finished_slot`, `uint32`, initially `0`.
/// - `finished_generation`, `uint64`, initially `0`.
/// - `returned`, `uint64`, initially `0`.
/// - `returned_slot`, `uint32`, initially `0`.
/// - `returned_generation`, `uint64`, initially `0`.
pub trait LinkLendWorld {
    /// The world call `accepts`.
    ///
    /// Ensures `accepting === result`.
    fn accepts(&mut self) -> bool;

    /// The world call `transmit`.
    ///
    /// Ensures `result === lend_outcome.refused ? frames === old(frames) : frames === old(frames) + 1`.
    /// Ensures `result === lend_outcome.refused ? sent_slot === old(sent_slot) && sent_generation === old(sent_generation) && sent_length === old(sent_length) : sent_slot === slot && sent_generation === generation && sent_length === length`.
    /// Ensures `result === lend_outcome.held ? finished_slot === old(finished_slot) && finished_generation === old(finished_generation) : finished_slot === slot && finished_generation === generation`.
    fn transmit(&mut self, slot: u32, generation: u64, length: u32) -> lend_outcome::LendOutcome;

    /// The world call `finished`.
    ///
    /// Ensures `result === lend_outcome.held ? finished_slot === old(finished_slot) && finished_generation === old(finished_generation) : finished_slot === slot && finished_generation === generation`.
    fn finished(&mut self, slot: u32, generation: u64) -> lend_outcome::LendOutcome;

    /// The world call `tx_complete`.
    ///
    /// Requires `finished_slot === slot && finished_generation === generation`.
    ///
    /// Ensures `returned === old(returned) + 1`.
    /// Ensures `returned_slot === slot && returned_generation === generation`.
    fn tx_complete(&mut self, slot: u32, generation: u64);
}

/// The operations of the seam `link_lend` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait LinkLend<W: LinkLendWorld>: Sized {
    /// The initialisation: `Ok` with the implementation's state, whose abstraction is [`LinkLendState::initial`], or the declared failure the world refused it with.
    ///
    /// Fails with `refused`, a declared failure the caller handles.
    fn init(world: &mut W) -> Result<Self, init_outcome::InitOutcome>;

    /// The operation `ready`.
    ///
    /// Ensures `result === (world.accepting && busy < 4)`.
    fn ready(&mut self, world: &mut W) -> bool;

    /// The operation `holds`.
    ///
    /// Ensures `result === (busy > 0)`.
    fn holds(&mut self, world: &mut W) -> bool;

    /// The operation `take`.
    ///
    /// Requires `busy < 4`.
    ///
    /// Ensures `result === lend_outcome.refused ? world.frames === old(world.frames) : world.frames === old(world.frames) + 1`.
    /// Ensures `result === lend_outcome.refused ? world.sent_slot === old(world.sent_slot) && world.sent_generation === old(world.sent_generation) && world.sent_length === old(world.sent_length) : world.sent_slot === slot && world.sent_generation === generation && world.sent_length === length`.
    /// Ensures `result === lend_outcome.held ? world.finished_slot === old(world.finished_slot) && world.finished_generation === old(world.finished_generation) : world.finished_slot === slot && world.finished_generation === generation`.
    /// Ensures `result === lend_outcome.held ? world.returned === old(world.returned) && world.returned_slot === old(world.returned_slot) && world.returned_generation === old(world.returned_generation) : world.returned === old(world.returned) + 1 && world.returned_slot === slot && world.returned_generation === generation`.
    /// Ensures `result === lend_outcome.held ? busy === old(busy) + 1 : busy === old(busy)`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 0 ? slots[0] === slot : slots[0] === old(slots[0])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 1 ? slots[1] === slot : slots[1] === old(slots[1])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 2 ? slots[2] === slot : slots[2] === old(slots[2])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 3 ? slots[3] === slot : slots[3] === old(slots[3])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 0 ? generations[0] === generation : generations[0] === old(generations[0])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 1 ? generations[1] === generation : generations[1] === old(generations[1])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 2 ? generations[2] === generation : generations[2] === old(generations[2])`.
    /// Ensures `result === lend_outcome.held && (old(first) + old(busy)) % 4 === 3 ? generations[3] === generation : generations[3] === old(generations[3])`.
    fn take(
        &mut self,
        world: &mut W,
        slot: u32,
        generation: u64,
        length: u32,
    ) -> lend_outcome::LendOutcome;

    /// The operation `complete`.
    ///
    /// Requires `busy > 0`.
    ///
    /// Ensures `result.slot === old(slots[first]) && result.generation === old(generations[first])`.
    /// Ensures `result.outcome === lend_outcome.held ? busy === old(busy) && first === old(first) : busy === old(busy) - 1 && first === (old(first) + 1) % 4`.
    /// Ensures `result.outcome === lend_outcome.held ? world.finished_slot === old(world.finished_slot) && world.finished_generation === old(world.finished_generation) : world.finished_slot === result.slot && world.finished_generation === result.generation`.
    /// Ensures `result.outcome === lend_outcome.held ? world.returned === old(world.returned) && world.returned_slot === old(world.returned_slot) && world.returned_generation === old(world.returned_generation) : world.returned === old(world.returned) + 1 && world.returned_slot === result.slot && world.returned_generation === result.generation`.
    fn complete(&mut self, world: &mut W) -> lend_completion::LendCompletionPayload;
}

/// The abstract state of the seam `link_lend` (docs/adr/0170, D1), what its
/// contracts read of an implementation's state:
/// - `busy`, `uint32`, initially `0`.
/// - `first`, `uint32`, initially `0`.
/// - `slots`, `list<uint32>[4..4]`, initially `0, 0, 0, 0`.
/// - `generations`, `list<uint64>[4..4]`, initially `0, 0, 0, 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkLendState {
    pub busy: u32,
    pub first: u32,
    pub slots: [u32; 4],
    pub generations: [u64; 4],
}

impl LinkLendState {
    /// The abstract state before the first operation, each field's `initial`.
    pub fn initial() -> Self {
        Self {
            busy: 0,
            first: 0,
            slots: [0, 0, 0, 0],
            generations: [0, 0, 0, 0],
        }
    }
}

/// What an implementation of the seam `link_lend` gives its proof (docs/adr/0170,
/// D3): `abs`, the abstract state its own state stands for, and `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait LinkLendAbstraction {
    /// `abs`: the abstract state this state stands for.
    fn abstract_state(&self) -> LinkLendState;

    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `link_lend` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkLendFault {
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
    /// What only [`super::LinkLendCaller`] is, so that no other type answers
    /// [`super::LinkLendCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `link_lend` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`LinkLendCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait LinkLendCalls: sce_sealed::Sealed {
    /// The operation `ready`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LinkLendFault`].
    fn ready(&mut self) -> Result<bool, LinkLendFault>;

    /// The operation `holds`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LinkLendFault`].
    fn holds(&mut self) -> Result<bool, LinkLendFault>;

    /// The operation `take`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LinkLendFault`].
    fn take(
        &mut self,
        slot: u32,
        generation: u64,
        length: u32,
    ) -> Result<lend_outcome::LendOutcome, LinkLendFault>;

    /// The operation `complete`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LinkLendFault`].
    fn complete(&mut self) -> Result<lend_completion::LendCompletionPayload, LinkLendFault>;
}

/// The checked caller of the seam `link_lend` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct LinkLendCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> LinkLendCaller<T, W, C>
where
    W: LinkLendWorld,
    T: LinkLend<W>,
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

impl<T, W, C> sce_sealed::Sealed for LinkLendCaller<T, W, C>
where
    W: LinkLendWorld,
    T: LinkLend<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> LinkLendCalls for LinkLendCaller<T, W, C>
where
    W: LinkLendWorld,
    T: LinkLend<W>,
    C: FnMut() -> u64,
{
    fn ready(&mut self) -> Result<bool, LinkLendFault> {
        Ok(self.body.ready(&mut self.world))
    }

    fn holds(&mut self) -> Result<bool, LinkLendFault> {
        Ok(self.body.holds(&mut self.world))
    }

    fn take(
        &mut self,
        slot: u32,
        generation: u64,
        length: u32,
    ) -> Result<lend_outcome::LendOutcome, LinkLendFault> {
        Ok(self.body.take(&mut self.world, slot, generation, length))
    }

    fn complete(&mut self) -> Result<lend_completion::LendCompletionPayload, LinkLendFault> {
        Ok(self.body.complete(&mut self.world))
    }
}
