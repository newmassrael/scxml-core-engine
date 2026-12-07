#![doc = "SCE-MAP: every_form:13 :: _forge_body"]
// SCE-MAP: every_form:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::tx_result;
use super::init_outcome;

/// A byte string of at most 16 bytes, held in place: every `bytes[16]` of the seam.
pub type EveryFormBytes16 = ::sce_forge_runtime::portable::SceBytes<16, ::sce_forge_runtime::portable::Inline>;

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

/// A breach of the contract of the seam `every_form` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EveryFormFault {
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
    /// What only [`super::EveryFormCaller`] is, so that no other type answers
    /// [`super::EveryFormCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `every_form` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`EveryFormCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait EveryFormCalls: sce_sealed::Sealed {
    /// The operation `tx`, checked at the call: a breach of a clause that reads only its parameters and its result, or a return later than it is due, is a [`EveryFormFault`].
    fn tx(&mut self, frame: &EveryFormBytes16) -> Result<tx_result::TxResult, EveryFormFault>;

    /// The operation `close`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`EveryFormFault`].
    fn close(&mut self) -> Result<(), EveryFormFault>;
}

/// The checked caller of the seam `every_form` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct EveryFormCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> EveryFormCaller<T, W, C>
where
    W: EveryFormWorld,
    T: EveryForm<W>,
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

impl<T, W, C> sce_sealed::Sealed for EveryFormCaller<T, W, C>
where
    W: EveryFormWorld,
    T: EveryForm<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> EveryFormCalls for EveryFormCaller<T, W, C>
where
    W: EveryFormWorld,
    T: EveryForm<W>,
    C: FnMut() -> u64,
{
    fn tx(&mut self, frame: &EveryFormBytes16) -> Result<tx_result::TxResult, EveryFormFault> {
        let sce_started = (self.clock)();
        let result = self.body.tx(&mut self.world, frame);
        let sce_took = (self.clock)().saturating_sub(sce_started);
        if sce_took > 250 {
            return Err(EveryFormFault::Timeout {
                operation: "tx",
                within_us: 250,
                took_us: sce_took,
            });
        }
        Ok(result)
    }

    fn close(&mut self) -> Result<(), EveryFormFault> {
        self.body.close(&mut self.world);
        Ok(())
    }
}
