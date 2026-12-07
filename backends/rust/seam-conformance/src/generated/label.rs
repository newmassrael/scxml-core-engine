// SCE-GENERATED — DO NOT EDIT
// source-hash: 889403af1905608c7393595952620b83cbbdc81eaa1b3463518817459bdde2aa
// source: label.scxml
#![doc = "SCE-MAP: label.scxml:19 :: _forge_body"]
// SCE-MAP: label.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

/// A byte string of at most 4 bytes, held in place: every `bytes[4]` of the seam.
pub type LabelBytes4 =
    ::sce_forge_runtime::portable::SceBytes<4, ::sce_forge_runtime::portable::Inline>;

/// A UTF-8 text of at most 8 bytes, held in place: every `string[8]` of the seam.
pub type LabelText8 =
    ::sce_forge_runtime::portable::SceString<8, ::sce_forge_runtime::portable::Inline>;

/// A UTF-8 text of at most 16 bytes, held in place: every `string[16]` of the seam.
pub type LabelText16 =
    ::sce_forge_runtime::portable::SceString<16, ::sce_forge_runtime::portable::Inline>;

/// The world below the seam `label` (docs/adr/0170, D1 and D2): the calls an
/// implementation makes, each a precondition it keeps and a postcondition it may
/// assume. A deployment implements it by an adapter to its stack, below the seam.
pub trait LabelWorld {
    /// The world call `print`.
    ///
    /// Ensures `len(result) >= len(name)`.
    fn print(&mut self, name: &LabelText8, code: &LabelBytes4) -> LabelText16;

    /// The world call `read`.
    fn read(&mut self, name: &LabelText8) -> LabelBytes4;

    /// The world call `put`.
    fn put(&mut self, title: &LabelText16, code: &LabelBytes4);
}

/// The operations of the seam `label` (docs/adr/0170, D1 and D2), which an
/// implementation gives over any world `W`: generic over it, a body holds a
/// handle by its name alone. A body's fields are handles, `Option`s of handles,
/// fixed arrays of them and values of the abstract state's bounded types.
pub trait Label<W: LabelWorld>: Sized {
    /// The operation `title`.
    ///
    /// Requires `len(name) > 0`.
    ///
    /// Ensures `len(result) >= len(name)`.
    fn title(&mut self, world: &mut W, name: &LabelText8, code: &LabelBytes4) -> LabelText16;

    /// The operation `scan`.
    fn scan(&mut self, world: &mut W, name: &LabelText8) -> LabelBytes4;

    /// The operation `file`.
    ///
    /// Returns within 500 us.
    fn file(&mut self, world: &mut W, title: &LabelText16, code: &LabelBytes4);
}

/// What an implementation of the seam `label` gives its proof (docs/adr/0170,
/// D3): `inv`,
/// the representation invariant every state a run of it reaches keeps. Each reads
/// only fields of the production build.
pub trait LabelAbstraction {
    /// `inv`: whether this state is one a run of the implementation reaches;
    /// true, unless an implementation needs a stronger one.
    fn invariant(&self) -> bool {
        true
    }
}

/// A breach of the contract of the seam `label` at a call (docs/adr/0170,
/// the amendment of order step 6, item 5), which the machine that made the call
/// raises as `error.seam.contract` or `error.seam.timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelFault {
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
    /// What only [`super::LabelCaller`] is, so that no other type answers
    /// [`super::LabelCalls`].
    pub trait Sealed {}
}

/// The operations of the seam `label` as a machine calls them
/// (docs/adr/0170, the amendment of order step 6, item 7): every operation, each
/// checked at the call by [`LabelCaller`], its one implementation. An
/// operation's parameters and result are values; a handle is the world's, and
/// only a body's own code holds one.
pub trait LabelCalls: sce_sealed::Sealed {
    /// The operation `title`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LabelFault`].
    fn title(&mut self, name: &LabelText8, code: &LabelBytes4) -> Result<LabelText16, LabelFault>;

    /// The operation `scan`, checked at the call: a breach of a clause that reads only its parameters and its result is a [`LabelFault`].
    fn scan(&mut self, name: &LabelText8) -> Result<LabelBytes4, LabelFault>;

    /// The operation `file`, checked at the call: a breach of a clause that reads only its parameters and its result, or a return later than it is due, is a [`LabelFault`].
    fn file(&mut self, title: &LabelText16, code: &LabelBytes4) -> Result<(), LabelFault>;
}

/// The checked caller of the seam `label` (docs/adr/0170, the amendment
/// of order step 6, items 5 and 7): a body `T` over its world `W`, each call
/// timed by `clock`, the deployment's clock in microseconds. Before the body runs
/// it checks each precondition that reads only the parameters, and after, each
/// postcondition that reads only the parameters and the result, and the time
/// the call took against the operation's `<sce:returns within>`. A clause that
/// reads the abstract state or the world is the body's proof's (D4).
pub struct LabelCaller<T, W, C> {
    body: T,
    world: W,
    clock: C,
}

impl<T, W, C> LabelCaller<T, W, C>
where
    W: LabelWorld,
    T: Label<W>,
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

impl<T, W, C> sce_sealed::Sealed for LabelCaller<T, W, C>
where
    W: LabelWorld,
    T: Label<W>,
    C: FnMut() -> u64,
{
}

#[allow(clippy::nonminimal_bool, clippy::needless_as_bytes)]
impl<T, W, C> LabelCalls for LabelCaller<T, W, C>
where
    W: LabelWorld,
    T: Label<W>,
    C: FnMut() -> u64,
{
    fn title(&mut self, name: &LabelText8, code: &LabelBytes4) -> Result<LabelText16, LabelFault> {
        if !((name.as_bytes().len() as i128) > 0i128) {
            return Err(LabelFault::Contract {
                operation: "title",
                clause: "requires len(name) > 0",
            });
        }
        let result = self.body.title(&mut self.world, name, code);
        if !((result.as_bytes().len() as i128) >= (name.as_bytes().len() as i128)) {
            return Err(LabelFault::Contract {
                operation: "title",
                clause: "ensures len(result) >= len(name)",
            });
        }
        Ok(result)
    }

    fn scan(&mut self, name: &LabelText8) -> Result<LabelBytes4, LabelFault> {
        Ok(self.body.scan(&mut self.world, name))
    }

    fn file(&mut self, title: &LabelText16, code: &LabelBytes4) -> Result<(), LabelFault> {
        let sce_started = (self.clock)();
        self.body.file(&mut self.world, title, code);
        let sce_took = (self.clock)().saturating_sub(sce_started);
        if sce_took > 500 {
            return Err(LabelFault::Timeout {
                operation: "file",
                within_us: 500,
                took_us: sce_took,
            });
        }
        Ok(())
    }
}
