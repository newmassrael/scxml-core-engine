// SCE-GENERATED — DO NOT EDIT
// source-hash: eab9e1d33b94ea2025fde613f4f9a1c3463799d4538264cb365407f7277ba183
// source: measure.scxml
#![doc = "SCE-MAP: measure.scxml:17 :: _forge_body"]
// SCE-MAP: measure.scxml:17 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The world below the seam `measure` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
pub trait MeasureWorld {}

/// The operations of the seam `measure` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Measure<W: MeasureWorld>: Sized {
    /// The operation `span`.
    ///
    /// Requires `low <= high`.
    ///
    /// Ensures `result === high - low`.
    fn span(&mut self, world: &mut W, low: u16, high: u16) -> u16;

    /// The operation `total`.
    ///
    /// Ensures `result === a + b`.
    fn total(&mut self, world: &mut W, a: u8, b: u8) -> u16;
}

/// What an implementation of the seam `measure` gives its proof (docs/adr/0170,
/// D3): `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait MeasureAbstraction {
    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `measure` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureFault {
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
    /// What only [`super::MeasureCaller`] is, so that no other type answers
    /// [`super::MeasureCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `measure` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`MeasureCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait MeasureCalls: sce_sealed::Sealed {
    /// The operation `span`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`MeasureFault`].
    fn span(&mut self, low: u16, high: u16) -> Result<u16, MeasureFault>;

    /// The operation `total`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`MeasureFault`].
    fn total(&mut self, a: u8, b: u8) -> Result<u16, MeasureFault>;
}

/// The checked caller of the seam `measure` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct MeasureCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> MeasureCaller<T, W, C>
where
    W: MeasureWorld,
    T: Measure<W>,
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

impl<T, W, C> sce_sealed::Sealed for MeasureCaller<T, W, C>
where
    W: MeasureWorld,
    T: Measure<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> MeasureCalls for MeasureCaller<T, W, C>
where
    W: MeasureWorld,
    T: Measure<W>,
    C: FnMut() -> u64,
{
    fn span(&mut self, low: u16, high: u16) -> Result<u16, MeasureFault> {
        if !((low as i128) <= (high as i128)) {
            return Err(MeasureFault::Contract {
                operation: "span",
                clause: "requires low <= high",
            });
        }
        let result = self.body.span(&mut self.world, low, high);
        if !((result as i128) == ((high as i128) - (low as i128))) {
            return Err(MeasureFault::Contract {
                operation: "span",
                clause: "ensures result === high - low",
            });
        }
        Ok(result)
    }

    fn total(&mut self, a: u8, b: u8) -> Result<u16, MeasureFault> {
        let result = self.body.total(&mut self.world, a, b);
        if !((result as i128) == ((a as i128) + (b as i128))) {
            return Err(MeasureFault::Contract {
                operation: "total",
                clause: "ensures result === a + b",
            });
        }
        Ok(result)
    }
}
