// SCE-GENERATED — DO NOT EDIT
// source-hash: 8b84c1e3e26814ef0eb10e61b45a303b2c35e5a8a521bf83e088a00a59f7bf58
// source: badge.scxml
#![doc = "SCE-MAP: badge.scxml:18 :: _forge_body"]
// SCE-MAP: badge.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// A UTF-8 text of at most 8 bytes, held in place: every `string[8]` of the seam.
pub type BadgeText8 =
    ::sce_forge_runtime::portable::SceString<8, ::sce_forge_runtime::portable::Inline>;

/// The world below the seam `badge` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
///
/// The world state its contracts read:
/// - `shown`, `string[8]`, initially empty.
pub trait BadgeWorld {
    /// The world call `show`.
    ///
    /// Ensures `shown === text`.
    fn show(&mut self, text: &BadgeText8);
}

/// The operations of the seam `badge` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Badge<W: BadgeWorld>: Sized {
    /// The operation `issue`.
    ///
    /// Requires `len(name) > 0`.
    ///
    /// Ensures `holder === name && world.shown === name`.
    fn issue(&mut self, world: &mut W, name: &BadgeText8);

    /// The operation `read`.
    ///
    /// Ensures `result === old(holder)`.
    fn read(&mut self, world: &mut W) -> BadgeText8;
}

/// The abstract state of the seam `badge` (docs/adr/0170, D1), what its
/// contracts read of an implementation's state:
/// - `holder`, `string[8]`, initially empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeState {
    pub holder: BadgeText8,
}

impl BadgeState {
    /// The abstract state before the first operation, each field's `initial`.
    pub fn initial() -> Self {
        Self {
            holder: BadgeText8::new(),
        }
    }
}

/// What an implementation of the seam `badge` gives its proof (docs/adr/0170,
/// D3): `abs`, the abstract state its own state stands for, and `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait BadgeAbstraction {
    /// `abs`: the abstract state this state stands for.
    fn abstract_state(&self) -> BadgeState;

    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `badge` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeFault {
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
    /// What only [`super::BadgeCaller`] is, so that no other type answers
    /// [`super::BadgeCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `badge` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`BadgeCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait BadgeCalls: sce_sealed::Sealed {
    /// The operation `issue`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`BadgeFault`].
    fn issue(&mut self, name: &BadgeText8) -> Result<(), BadgeFault>;

    /// The operation `read`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`BadgeFault`].
    fn read(&mut self) -> Result<BadgeText8, BadgeFault>;
}

/// The checked caller of the seam `badge` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct BadgeCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> BadgeCaller<T, W, C>
where
    W: BadgeWorld,
    T: Badge<W>,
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

impl<T, W, C> sce_sealed::Sealed for BadgeCaller<T, W, C>
where
    W: BadgeWorld,
    T: Badge<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> BadgeCalls for BadgeCaller<T, W, C>
where
    W: BadgeWorld,
    T: Badge<W>,
    C: FnMut() -> u64,
{
    fn issue(&mut self, name: &BadgeText8) -> Result<(), BadgeFault> {
        if !((name.as_bytes().len() as i128) > 0i128) {
            return Err(BadgeFault::Contract {
                operation: "issue",
                clause: "requires len(name) > 0",
            });
        }
        self.body.issue(&mut self.world, name);
        Ok(())
    }

    fn read(&mut self) -> Result<BadgeText8, BadgeFault> {
        Ok(self.body.read(&mut self.world))
    }
}
