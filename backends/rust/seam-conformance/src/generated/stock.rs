// SCE-GENERATED — DO NOT EDIT
// source-hash: 2fd76c2c8d184fcbd2d40b3751182684164152b605acc2556564db05c7f43347
// source: stock.scxml
#![doc = "SCE-MAP: stock.scxml:16 :: _forge_body"]
// SCE-MAP: stock.scxml:16 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// The world below the seam `stock` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
pub trait StockWorld {
    /// The world call `take`.
    ///
    /// Ensures `result <= wanted`.
    fn take(&mut self, wanted: u16) -> u16;

    /// The world call `put`.
    fn put(&mut self, count: u16);
}

/// The operations of the seam `stock` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Stock<W: StockWorld>: Sized {
    /// The operation `reserve`.
    ///
    /// Requires `wanted > 0`.
    ///
    /// Ensures `result <= wanted`.
    fn reserve(&mut self, world: &mut W, wanted: u16) -> u16;

    /// The operation `restock`.
    ///
    /// Requires `count > 0`.
    ///
    /// Returns within 500 us.
    fn restock(&mut self, world: &mut W, count: u16);
}

/// What an implementation of the seam `stock` gives its proof (docs/adr/0170,
/// D3): `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait StockAbstraction {
    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `stock` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockFault {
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
    /// What only [`super::StockCaller`] is, so that no other type answers
    /// [`super::StockCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `stock` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`StockCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait StockCalls: sce_sealed::Sealed {
    /// The operation `reserve`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`StockFault`].
    fn reserve(&mut self, wanted: u16) -> Result<u16, StockFault>;

    /// The operation `restock`, checked at the call: a breach of a clause that reads only its parameters and its result, or a return later than it is due, is a [`StockFault`].
    fn restock(&mut self, count: u16) -> Result<(), StockFault>;
}

/// The checked caller of the seam `stock` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct StockCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> StockCaller<T, W, C>
where
    W: StockWorld,
    T: Stock<W>,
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

impl<T, W, C> sce_sealed::Sealed for StockCaller<T, W, C>
where
    W: StockWorld,
    T: Stock<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> StockCalls for StockCaller<T, W, C>
where
    W: StockWorld,
    T: Stock<W>,
    C: FnMut() -> u64,
{
    fn reserve(&mut self, wanted: u16) -> Result<u16, StockFault> {
        if !((wanted as i128) > 0i128) {
            return Err(StockFault::Contract {
                operation: "reserve",
                clause: "requires wanted > 0",
            });
        }
        let result = self.body.reserve(&mut self.world, wanted);
        if !((result as i128) <= (wanted as i128)) {
            return Err(StockFault::Contract {
                operation: "reserve",
                clause: "ensures result <= wanted",
            });
        }
        Ok(result)
    }

    fn restock(&mut self, count: u16) -> Result<(), StockFault> {
        if !((count as i128) > 0i128) {
            return Err(StockFault::Contract {
                operation: "restock",
                clause: "requires count > 0",
            });
        }
        let sce_started = (self.clock)();
        self.body.restock(&mut self.world, count);
        let sce_took = (self.clock)().saturating_sub(sce_started);
        if sce_took > 500 {
            return Err(StockFault::Timeout {
                operation: "restock",
                within_us: 500,
                took_us: sce_took,
            });
        }
        Ok(())
    }
}
