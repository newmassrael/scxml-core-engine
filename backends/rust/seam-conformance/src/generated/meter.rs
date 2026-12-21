// SCE-GENERATED — DO NOT EDIT
// source-hash: 4e7f7a0eb56dd36e0916ab29f7fd7c37ad65eb24dfeb96283d0deea9e58795b5
// source: meter.scxml
#![doc = "SCE-MAP: meter.scxml:18 :: _forge_body"]
// SCE-MAP: meter.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// A byte string of at most 4 bytes, held in place: every `bytes[4]` of the seam.
pub type MeterBytes4 =
    ::sce_forge_runtime::portable::SceBytes<4, ::sce_forge_runtime::portable::Inline>;

/// The world below the seam `meter` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
pub trait MeterWorld {
    /// The world call `put`.
    fn put(&mut self, seal: &Option<MeterBytes4>);
}

/// The operations of the seam `meter` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Meter<W: MeterWorld>: Sized {
    /// The operation `tagged`.
    ///
    /// Ensures `result === null || len(result.value) > 0`.
    fn tagged(&mut self, world: &mut W) -> Option<MeterBytes4>;

    /// The operation `sealed`.
    ///
    /// Ensures `seal !== null ? result === len(seal.value) : result === 0`.
    fn sealed(&mut self, world: &mut W, seal: &Option<MeterBytes4>) -> u8;

    /// The operation `stamp`.
    fn stamp(&mut self, world: &mut W, seal: &Option<MeterBytes4>);
}

/// What an implementation of the seam `meter` gives its proof (docs/adr/0170,
/// D3): `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait MeterAbstraction {
    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `meter` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterFault {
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
    /// What only [`super::MeterCaller`] is, so that no other type answers
    /// [`super::MeterCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `meter` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`MeterCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait MeterCalls: sce_sealed::Sealed {
    /// The operation `tagged`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`MeterFault`].
    fn tagged(&mut self) -> Result<Option<MeterBytes4>, MeterFault>;

    /// The operation `sealed`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`MeterFault`].
    fn sealed(&mut self, seal: &Option<MeterBytes4>) -> Result<u8, MeterFault>;

    /// The operation `stamp`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`MeterFault`].
    fn stamp(&mut self, seal: &Option<MeterBytes4>) -> Result<(), MeterFault>;
}

/// The checked caller of the seam `meter` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct MeterCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> MeterCaller<T, W, C>
where
    W: MeterWorld,
    T: Meter<W>,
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

impl<T, W, C> sce_sealed::Sealed for MeterCaller<T, W, C>
where
    W: MeterWorld,
    T: Meter<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> MeterCalls for MeterCaller<T, W, C>
where
    W: MeterWorld,
    T: Meter<W>,
    C: FnMut() -> u64,
{
    fn tagged(&mut self) -> Result<Option<MeterBytes4>, MeterFault> {
        let result = self.body.tagged(&mut self.world);
        if !(result.is_none()
            || (((match result.as_ref() {
                Some(sce_v) => sce_v.as_slice(),
                None => unreachable!(
                    "the value of a value that may be absent is read where it is present"
                ),
            })
            .len() as i128)
                > 0i128))
        {
            return Err(MeterFault::Contract {
                operation: "tagged",
                clause: "ensures result === null || len(result.value) > 0",
            });
        }
        Ok(result)
    }

    fn sealed(&mut self, seal: &Option<MeterBytes4>) -> Result<u8, MeterFault> {
        let result = self.body.sealed(&mut self.world, seal);
        if !(if seal.is_some() {
            (result as i128)
                == ((match seal.as_ref() {
                    Some(sce_v) => sce_v.as_slice(),
                    None => unreachable!(
                        "the value of a value that may be absent is read where it is present"
                    ),
                })
                .len() as i128)
        } else {
            (result as i128) == 0i128
        }) {
            return Err(MeterFault::Contract {
                operation: "sealed",
                clause: "ensures seal !== null ? result === len(seal.value) : result === 0",
            });
        }
        Ok(result)
    }

    fn stamp(&mut self, seal: &Option<MeterBytes4>) -> Result<(), MeterFault> {
        self.body.stamp(&mut self.world, seal);
        Ok(())
    }
}
