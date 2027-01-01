// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge per-kind TypeCtx builders.
//
// Each Forge kind (transform, condition, validator, procedure, filter,
// observer, codec, lookup, interpolation, timer) exposes a different set
// of identifiers to its user-written expressions. This module builds the
// correct [`TypeCtx`] for each kind, including cross-file import propagation.
//
// The generator layer calls one of these functions at every expression
// transpilation site, passing the result straight into
// [`crate::forge::expr::transpile_typed`]. There is no path that skips the
// typed context — that would re-introduce the architectural debt this
// refactor is removing.

use crate::forge::import_context::ImportContext;

use crate::forge::model::*;
use crate::forge::quantity::{NumericBaseType, Quantity};
use crate::forge::types::{
    CallCrossing, EnumScope, FuncSig, InferredType, RecordShape, SlotCrossing, TypeCtx,
};
use crate::forge::value_type::DecimalType;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Low-level helpers
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Populate `ctx.vars` with every field from the slice, keyed by the
/// field's `id` and typed via [`InferredType::from_sce_type`].
/// Physical-quantity surface: fields carrying a `quantity` annotation
/// surface in the context as `InferredType::Quantity { base, scale,
/// offset, unit }` so unit propagates through arithmetic inference and
/// unit mismatches collapse to `Unknown` for the post-pass diagnostic.
fn insert_fields<'a>(ctx: &mut TypeCtx<'a>, fields: &'a [ForgeField]) {
    for f in fields {
        ctx.insert_var(f.id.as_str(), forge_field_type(f));
    }
}

/// Map a `ForgeField` to its `InferredType`, wrapping in `Quantity`
/// when the field carries an `sce:quantity=…` annotation.
pub fn forge_field_type(f: &ForgeField) -> InferredType {
    quantified_type(&f.sce_type, f.quantity)
}

/// The one mapping from a declared `sce:type` plus an optional
/// `sce:quantity` to an inferred type, for every field shape that carries
/// the two. A non-numeric base keeps its raw type: a unit means nothing
/// on it, and saying so is validation's job, not inference's.
///
/// ⚠ ONE body. `forge_field_type` and `codec_field_type` each carried a
/// copy of it, identical but for the field type they read.
fn quantified_type(sce_type: &SceType, quantity: Option<Quantity>) -> InferredType {
    let base_ty = InferredType::from_sce_type(sce_type);
    let Some(q) = quantity else {
        return base_ty;
    };
    match base_ty {
        InferredType::Int { signed, bits } => InferredType::Quantity {
            base: NumericBaseType::Int { signed, bits },
            scale: q.scale,
            offset: q.offset,
            unit: q.unit,
        },
        InferredType::Float { bits } => InferredType::Quantity {
            base: NumericBaseType::Float { bits },
            scale: q.scale,
            offset: q.offset,
            unit: q.unit,
        },
        other => other,
    }
}

/// Populate `ctx.funcs` with each cross-file **stateless** import's
/// signature, keyed by the import's user-visible alias. Stateless kinds
/// (Transform, Condition, Lookup, Interpolation) are exposed to expressions
/// as `alias(arg, arg, ...)` calls that desugar to the imported function.
fn insert_stateless_imports<'a>(ctx: &mut TypeCtx<'a>, imports: &'a [ImportContext]) {
    for imp in imports {
        if imp.is_stateful {
            continue;
        }
        if let Some(sig) = imported_callee_sig(
            &imp.param_types,
            imp.ret_type.as_ref(),
            // A document that is no algorithm declares no buffer, the one place
            // an algorithm's text or byte string is written on a backend that
            // hands it a destination (docs/adr/0210, "Consequences").
            imp.destination_only.as_deref().or(imp.host_only.as_deref()),
            imp.may_fail,
        ) {
            ctx.insert_func(imp.alias.as_str(), sig);
        }
        // docs/adr/0175, D11: a generated algorithm is called as its C11
        // signature takes a call, whatever kind calls it.
        if imp.kind == "algorithm" {
            ctx.algorithm_callees.insert(imp.alias.clone());
        }
    }
}

/// The signature an imported stateless callee registers under its alias —
/// the one rule a forge kind and a `sce-static` statechart
/// ([`StaticScope`]) both call an import by.
///
/// An algorithm with a `list<T>` or `record:` slot has no signature to
/// register, and leaving it out would leave its calls unjudged: it is
/// registered as callable only by a host, which is what refuses the call.
/// A callee with no return is not registered — it is no value an expression
/// can take, and the closed scope refuses a call to it by name.
///
/// A `may-fail` callee is registered as one; the call is refused where the
/// failure cannot be received, which is everywhere but a `may-fail`
/// algorithm's body ([`TypeCtx::receives_failures`]).
pub(crate) fn imported_callee_sig(
    params: &[SceType],
    ret: Option<&SceType>,
    host_only: Option<&str>,
    may_fail: bool,
) -> Option<FuncSig> {
    if let Some(slot) = host_only {
        return Some(FuncSig::host_only(slot));
    }
    Some(FuncSig {
        may_fail,
        ..FuncSig::new(
            params.iter().map(InferredType::from_sce_type).collect(),
            InferredType::from_sce_type(ret?),
        )
    })
}

/// A forge document a `sce-static` statechart imports and calls as `Alias(args)`
/// (docs/adr/0048): an algorithm (`<sce:import kind="algorithm">`), or a transform,
/// condition, lookup, interpolation or validator, the kinds that are functions of
/// their inputs. Read where the document is parsed: its alias, the document it
/// names, what kind of callee it is, and its signature as the forge import pass
/// discovers it. Language-free — the name a backend calls it by is the renderer's.
#[derive(Debug, Clone)]
pub struct StaticCallee {
    pub alias: String,
    /// The imported document's own name, from which a backend derives the
    /// symbol it emits.
    pub document_name: String,
    /// What a target calls ([`CalleeKind`]).
    pub kind: CalleeKind,
    /// How the call's value is read from what the function answers: a
    /// validator's validity, the value a lookup whose miss is an error found.
    pub reading: crate::forge::types::CallReading,
    pub params: Vec<SceType>,
    /// The bound each parameter of an algorithm states of what it takes, by
    /// position (docs/adr/0192, D3; docs/adr/0169, D2.4), which each argument
    /// of a call is held to: a text or a byte string where its value is typed
    /// ([`crate::forge::types::FuncSig::bounds`]), a list, a map or a set lent
    /// by its variable where the call is rewritten. Empty for a callee of
    /// another kind, whose parameters state none.
    pub param_bounds: Vec<Option<crate::forge::value_type::Bound>>,
    /// Which of its slots hold a regular expression supplied at run time
    /// ([`crate::forge::types::FuncSig::regexps`]): none for a callee that is no
    /// algorithm.
    pub regexps: crate::forge::regexp_value::RegexpSlots,
    pub ret: Option<SceType>,
    /// The bound its signature states on the text or byte string it returns
    /// (an algorithm's `string[N]` or `bytes[N]` return, the present value's
    /// for an optional one): the bound of the text a call of it answers
    /// ([`crate::forge::types::FuncSig::ret_bound`]). `None` for every other
    /// return.
    pub ret_bound: Option<u32>,
    /// Why only a host may call it (a list or record slot), if so.
    pub host_only: Option<String>,
    /// It declares `may-fail` (SCE_FORGE.md §3.4.1); a statechart does not
    /// receive a failure, so its expressions may not call it.
    pub may_fail: bool,
    /// It takes the seed its own maps are keyed under from its caller: it is
    /// lent no map and returns none, and builds one or calls an algorithm that
    /// takes one, a fixed point over the algorithms its calls reach
    /// (docs/adr/0108, D8, [`crate::forge::static_imports::takes_map_seed`]).
    /// Each call hands it the seed the machine keeps for it
    /// ([`crate::forge::static_lowering::StaticTarget::algorithm_seed`]).
    pub takes_map_seed: bool,
    /// It builds working lists (SCE_FORGE.md §4.12, v2), takes a list whole
    /// from a call, or calls an algorithm that holds work, a fixed point over
    /// the algorithms its calls reach
    /// ([`crate::forge::static_imports::holds_work`]). A C11 call of it hands
    /// the `<symbol>_work_t` the machine holds for them in its scratch, after
    /// the destination or, where it writes into none, after the arguments
    /// (docs/adr/0082, sections 7 and 8).
    pub holds_work: bool,
    /// What a call of it holds on its caller's stack
    /// ([`crate::forge::stack_sum::call_stands`]), which a C++ machine that calls it is
    /// held to its stack budget with (docs/adr/0086, section 16.12, item 4).
    pub stands: crate::forge::stack_sum::CallStands,
    /// The `<sce:import>` element's row, for a refusal of the import itself.
    pub line: Option<u32>,
    /// What it returns when that is a list of numbers or bools and it takes
    /// scalars only: the list a statechart may take, whole, into a list
    /// variable of its own, and nothing else a statechart may do with it.
    pub list_return: Option<StaticListReturn>,
    /// Why a statechart does not take the list it returns whole, when it returns
    /// one and `list_return` is `None`: what a refusal of the assignment says.
    pub list_refusal: Option<String>,
    /// The signature when the algorithm takes or returns a record, a list or a
    /// value of an enum in a way a statechart can call: each record or list slot is
    /// a variable of the statechart's, named at the call, and an enum slot is a
    /// value of an enum the statechart imports (docs/SCE_ACCEPTED_SUBSET.md §2.15).
    /// Set instead of `host_only`; the list of numbers a statechart already takes
    /// whole (`list_return`) is not this.
    pub value: Option<StaticValueSignature>,
    /// Each backend that writes the callee's kind in part
    /// ([`crate::forge::codegen_matrix::ships_in_part`]) and does not lower this
    /// document, with what of it the backend refuses. A statechart that calls the
    /// callee is refused for that backend by the same reason, rather than
    /// generated beside a callee whose own generation is refused.
    pub unlowered_by: Vec<(crate::language::Language, String)>,
    /// The first decimal the callee declares, in its signature or a local
    /// ([`crate::forge::decimal_lanes::first_in`]). A target that holds no
    /// decimal refuses a statechart that calls it by this place, as the callee's
    /// own generation is refused (docs/adr/0162, D12).
    pub decimal: Option<crate::forge::decimal_lanes::DecimalSite>,
}

impl StaticCallee {
    /// The arguments the call `expr` of this callee hands it to write in place
    /// (docs/adr/0108, D6 items 2 and 3): each argument in a parameter declared
    /// `inout` ([`MapSlot::inout`]), written as a bare name, which the judge
    /// holds to the name of a map variable. What a `<sce:call>` writes beside
    /// its location, and nothing it hands over to be read. Empty for an
    /// expression that is no call of this callee, a call of another number of
    /// arguments, and a callee that writes nothing in place.
    pub fn in_place_arguments(&self, expr: &str) -> Vec<String> {
        let Some(value) = self.value.as_ref() else {
            return Vec::new();
        };
        let Some(site) = crate::forge::expr::call_sites(expr, &|name| name == self.alias)
            .ok()
            .and_then(|sites| sites.into_iter().next())
            .filter(|site| site.args.len() == value.params.len())
        else {
            return Vec::new();
        };
        value
            .params
            .iter()
            .zip(site.args)
            .filter(|(slot, _)| slot.written_in_place())
            .filter_map(|(_, arg)| match arg.shape {
                crate::forge::expr::ArgShape::Name(name) => Some(name),
                _ => None,
            })
            .collect()
    }

    /// The map or the set it returns ([`StaticSlot::Map`], docs/adr/0108,
    /// D5), which a statechart takes whole into a map variable that holds its
    /// bound. `None` for a callee that returns no map.
    pub fn returned_map(&self) -> Option<&MapSlot> {
        match self.value.as_ref()?.ret.as_ref()? {
            StaticSlot::Map(map) => Some(map),
            _ => None,
        }
    }

    /// Whether a call of it is handed the seed the machine keeps for its
    /// algorithms after the arguments it is written with (docs/adr/0108, D8,
    /// [`crate::forge::static_lowering::StaticTarget::algorithm_seed`]): it
    /// takes its caller's seed ([`Self::takes_map_seed`]), or it returns a map,
    /// which the call builds in a destination of its own keyed under a seed
    /// drawn from that one before the variable takes it
    /// ([`Self::returned_map`]).
    pub fn handed_map_seed(&self) -> bool {
        self.takes_map_seed || self.returned_map().is_some()
    }

    /// The text or the byte string it returns, `string[N]` or `bytes[N]`, when
    /// it is an algorithm a statechart calls and returns one, as the signature
    /// of a call with scalars only or the one beside a record, a list or an
    /// enum states it: what a call hands back whole, to be taken into a
    /// variable of its type
    /// ([`crate::forge::codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS`]).
    /// `None` for every other callee and return, an optional text among them,
    /// which crosses as it is ([`StaticSlot::Optional`]), and for an algorithm
    /// only a host calls, whose call is refused for that.
    pub fn returned_text(&self) -> Option<&SceType> {
        if !self.kind.is_algorithm() || self.host_only.is_some() {
            return None;
        }
        let ret = match self.value.as_ref() {
            Some(value) => match value.ret.as_ref()? {
                StaticSlot::Scalar(ty) => ty,
                _ => return None,
            },
            None => self.ret.as_ref()?,
        };
        matches!(ret, SceType::String | SceType::Bytes).then_some(ret)
    }

    /// Whether a call of it can fail where it writes the text or the byte
    /// string it returns into a destination of the return's bound
    /// (docs/adr/0184, D1; [`Self::returned_text`]): a text can pass that
    /// bound; a byte string can only where the algorithm declares `may-fail`,
    /// since one that does not has every append proven within the bound
    /// ([`crate::forge::int_ranges::appends_are_proven`]). `false` for every
    /// other callee and return.
    pub fn destination_can_overflow(&self) -> bool {
        self.returned_text().is_some_and(|ret| {
            !crate::forge::int_ranges::appends_are_proven(
                self.may_fail,
                Some(&crate::forge::model::AlgorithmValueType::of_scalar(
                    ret.clone(),
                )),
            )
        })
    }

    /// The index, from 0, of the first byte string parameter of an algorithm a
    /// statechart calls: the slot a call lends the byte string its argument
    /// holds, as the view the parameter takes
    /// ([`crate::forge::codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS`]).
    /// `None` for a callee that takes none, any other kind of callee, and an
    /// algorithm only a host calls.
    pub fn lent_byte_string(&self) -> Option<usize> {
        if !self.kind.is_algorithm() || self.host_only.is_some() {
            return None;
        }
        match self.value.as_ref() {
            Some(value) => value
                .params
                .iter()
                .position(|slot| matches!(slot, StaticSlot::Scalar(SceType::Bytes))),
            None => self
                .params
                .iter()
                .position(|ty| matches!(ty, SceType::Bytes)),
        }
    }
}

/// What a `sce-static` statechart's imported callee is, as a target spells a call
/// of it (docs/adr/0048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalleeKind {
    /// A free function the document emits, called with the arguments as they are:
    /// an algorithm's, a transform's for its one output, a condition's, a lookup's
    /// or an interpolation's, named as a forge kind that imports the document names
    /// it.
    Function(crate::forge::stateless_function::StatelessFunction),
    /// A validator that keeps nothing from one check to the next, built for the call
    /// and asked once ([`crate::forge::unit_names::validator_check_call`]); its
    /// validity is the value ([`crate::forge::types::CallReading::Validity`]).
    Validator,
}

impl CalleeKind {
    /// The kind of the document, as its import names it (`kind="lookup"`).
    pub fn forge_kind(&self) -> ForgeKind {
        match self {
            Self::Function(function) => function.kind(),
            Self::Validator => ForgeKind::Validator,
        }
    }

    /// Whether it is an algorithm: the only callee whose slots may hold a record, a
    /// list or a value of an enum, and the only one the Interpreter lowers.
    pub fn is_algorithm(&self) -> bool {
        matches!(
            self,
            Self::Function(crate::forge::stateless_function::StatelessFunction::Algorithm { .. })
        )
    }
}

/// One slot of an imported algorithm's signature, as a `sce-static` statechart
/// hands it a value or takes one back (docs/SCE_ACCEPTED_SUBSET.md §2.15,
/// "State an algorithm takes and gives back").
///
/// A record and a list of records are named by the alias the STATECHART imports
/// their schema under, which is how its own variables are typed: the algorithm
/// names the schema by an alias of its own, and the two are one type only where
/// they come from the same document (SCE_FORGE.md §4.12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaticSlot {
    /// A fixed-width number, a bool, a string or bytes — or `enum:<alias>`, a value
    /// of an enum named, as a record is, by the alias the STATECHART imports the
    /// enum document under ([`Self::enum_alias`]).
    Scalar(SceType),
    /// `record:<alias>`.
    Record(String),
    /// `list<T>` of numbers or bools.
    ScalarList(SceType),
    /// `list<record:<alias>>`.
    RecordList(String),
    /// `list<string[N]>`, a list of texts each of at most `N` bytes, which an
    /// algorithm's parameter alone holds (docs/adr/0223, D6): lent by the name
    /// of a list variable whose element is a text of exactly that bound, where
    /// it stands.
    TextList(u32),
    /// `optional<T>` over a fixed-width number, a `bool` or a text (docs/adr/0055):
    /// a value the statechart hands over as it holds one — an optional variable,
    /// `null`, or a value of `T`, lifted — and takes back into an optional
    /// variable. The same type on both sides, so it crosses as it is.
    Optional(SceType),
    /// `decimal(P, S)` (docs/adr/0162): a value of the one type both sides hold
    /// it in, passed by any expression of it and handed over as it is.
    Decimal(DecimalType),
    /// `optional<decimal(P, S)>`: handed over as it is, as [`Self::Optional`] is.
    OptionalDecimal(DecimalType),
    /// `optional<record:<alias>>` (docs/adr/0055, step 9), named by the alias the
    /// STATECHART imports the schema under: a record the statechart holds in a
    /// variable of its own, passed by the name of that variable — an optional
    /// record, or a record, which is lifted — or by `null`, and taken back whole
    /// into an optional record variable.
    OptionalRecord(String),
    /// `union:<alias>` (docs/adr/0092, section 6.1 item 7), named by the alias
    /// the STATECHART imports the union document under: a union the statechart
    /// holds in a variable of its own, passed by the name of that variable and
    /// taken back whole into one, mapped case by case between the machine's own
    /// sum and the type the union's unit declares, which the algorithm holds.
    Union(UnionSlot),
    /// `map<K, V>` or `set<K>` (docs/adr/0108, D5 and D6): as a parameter, a
    /// map the statechart holds in a variable of its own, lent whole by the name
    /// of that variable and never copied (D6 items 1 and 4); as the return, a
    /// map taken whole into a map variable whose entries are its own and that
    /// holds its bound, as a list returned is taken (D5).
    Map(MapSlot),
}

/// A map or a set an imported algorithm's parameter takes or its return gives
/// back ([`StaticSlot::Map`]): its type, its key and its value named by the
/// aliases the STATECHART imports their documents under, and whether the
/// algorithm writes it in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSlot {
    /// The slot's type. A parameter's states no bound of its own: the map lent
    /// is the argument's, held to the bound the parameter states
    /// ([`StaticCallee::param_bounds`], docs/adr/0169, D2.4). The return's
    /// states the most entries the map it returns holds.
    pub ty: AlgorithmValueType,
    /// `<sce:param inout="true">` (docs/adr/0108, D6 item 2): the algorithm
    /// writes the map it is lent, and the caller sees each write when the call
    /// returns. A call of such an algorithm is a `<sce:call>` statement, never
    /// a value of an expression.
    pub inout: bool,
}

impl MapSlot {
    /// The most entries the slot's map holds, where its type states it: the
    /// return's bound, which the variable that takes the map holds at least
    /// (docs/adr/0108, D5). `None` for a parameter, whose map is the caller's.
    pub fn bound(&self) -> Option<u32> {
        self.ty.stated_outer_bound().map(|bound| bound.max)
    }
}

/// A union an imported algorithm's slot holds, as the statechart that calls it
/// holds the same document ([`StaticSlot::Union`]): what an adapter maps a value
/// by, case by case, read where the import is resolved
/// (`crate::forge::static_imports`), so a target spells the crossing from the
/// slot alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionSlot {
    /// The alias the STATECHART imports the union document under.
    pub alias: String,
    /// The union document's name, which the machine's sum and the type the
    /// union's own unit declares are both named by.
    pub document: String,
    /// The key the union's tag is written under beside a case's fields
    /// (docs/adr/0092, section 2.1).
    pub tag: String,
    /// Each case, in the document's order.
    pub cases: Vec<UnionSlotCase>,
}

/// One case of a [`UnionSlot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionSlotCase {
    /// The declared name of the tag's variant the case is for.
    pub variant: String,
    /// The alias the STATECHART imports the case's record document under, which
    /// the machine names the record's type by; `None` for an empty case, the
    /// tag alone.
    pub record: Option<String>,
}

impl StaticSlot {
    /// Whether the slot holds a value the statechart keeps in a variable of its own
    /// (a record, a union, a list or a map) and so passes by the name of that
    /// variable. A value that may be absent is a value, passed by any expression
    /// of its type.
    pub fn is_state(&self) -> bool {
        !matches!(
            self,
            Self::Scalar(_) | Self::Optional(_) | Self::Decimal(_) | Self::OptionalDecimal(_)
        )
    }

    /// The decimal the slot holds, present or not (docs/adr/0162).
    pub fn decimal(&self) -> Option<DecimalType> {
        match self {
            Self::Decimal(ty) | Self::OptionalDecimal(ty) => Some(*ty),
            Self::Scalar(_)
            | Self::Record(_)
            | Self::ScalarList(_)
            | Self::RecordList(_)
            | Self::TextList(_)
            | Self::Optional(_)
            | Self::OptionalRecord(_)
            | Self::Union(_)
            | Self::Map(_) => None,
        }
    }

    /// The alias the statechart imports the enum under, for a slot that holds a
    /// value of one, or an optional value of one (docs/adr/0055): an argument or
    /// return that crosses by its declared name, which the machine's type and the
    /// algorithm's spell apart.
    pub fn enum_alias(&self) -> Option<&str> {
        match self {
            Self::Scalar(SceType::Enum(reference)) | Self::Optional(SceType::Enum(reference)) => {
                Some(reference.alias.as_str())
            }
            _ => None,
        }
    }

    /// Whether the slot is a map or a set the algorithm writes in place
    /// ([`MapSlot::inout`]).
    pub fn written_in_place(&self) -> bool {
        matches!(self, Self::Map(slot) if slot.inout)
    }
}

/// The signature of an imported algorithm that takes or returns a record, a list or
/// a value of an enum, as a `sce-static` statechart calls it: the slots in order,
/// and for a list returned the most it may hold.
#[derive(Debug, Clone)]
pub struct StaticValueSignature {
    pub params: Vec<StaticSlot>,
    pub ret: Option<StaticSlot>,
    /// `sce:returns-max-size`, when the algorithm returns a list.
    pub max_size: Option<u32>,
    /// The storage of its maps a lane without a heap hands the call beside its
    /// arguments ([`MapStorage`]).
    pub map_storage: MapStorage,
}

/// The storage an algorithm's maps take from its caller on a lane without a
/// heap (docs/adr/0108, D4 "Storage" and D6 item 3; docs/adr/0082): each map
/// local of its own, and each copy a `<sce:foreach>` whose body writes the map
/// it walks walks, is a map's whole bound, which no frame holds. The caller
/// holds it where it holds the rest of a call's storage, the machine's
/// `scratch` on C11.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapStorage {
    /// Whether the algorithm holds a map local, walks a copy of one, or calls
    /// an algorithm that takes its caller's seed and so holds maps of its own:
    /// the struct the algorithm's own unit declares of them, the callee's
    /// within it, which its caller holds whole.
    pub locals: bool,
    /// Each copy of a map the caller lends or takes back that a writing walk
    /// walks, in the order the body states the walks: storage of at least that
    /// map's bound, which only the caller knows.
    pub copies: Vec<MapCopy>,
}

impl MapStorage {
    /// Whether the call takes no storage for maps.
    pub fn is_empty(&self) -> bool {
        !self.locals && self.copies.is_empty()
    }
}

/// The map a copy of [`MapStorage::copies`] is a copy of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapCopy {
    /// The map lent in the parameter of this index.
    Lent(usize),
    /// The map the algorithm returns, built in the caller's storage.
    Returned,
}

impl StaticValueSignature {
    /// Whether a call is made through the adapter a target declares for it: a
    /// parameter is a record or a list the statechart holds, or a value of an
    /// enum, which the machine's type and the algorithm's spell apart and the
    /// adapter maps by declared name, as it does what an enum is returned as; and
    /// so is a union returned, which the adapter maps case by case into the
    /// machine's own sum whatever the parameters are (docs/adr/0092, section 6.1
    /// item 7), and a map returned, which the adapter has the algorithm build in
    /// a destination it holds (docs/adr/0108, D5). So is a record returned, present
    /// or not, and a list of them, whose unit's type is not the machine's record's:
    /// the adapter copies it into the machine's whatever the parameters are.
    pub fn adapted(&self) -> bool {
        self.params
            .iter()
            .any(|slot| slot.is_state() || slot.enum_alias().is_some())
            || self.ret.as_ref().is_some_and(|slot| {
                slot.enum_alias().is_some()
                    || matches!(
                        slot,
                        StaticSlot::Record(_)
                            | StaticSlot::OptionalRecord(_)
                            | StaticSlot::RecordList(_)
                            | StaticSlot::Union(_)
                            | StaticSlot::Map(_)
                    )
            })
    }

    /// Whether a parameter is a map or a set the algorithm writes in place
    /// (docs/adr/0108, D6 item 2): a call of it is a `<sce:call>` statement,
    /// and no expression calls it, since an expression has no effect.
    pub fn writes_in_place(&self) -> bool {
        self.params.iter().any(StaticSlot::written_in_place)
    }
}

/// A list an imported algorithm returns, as a `sce-static` statechart takes it
/// whole ([`StaticCallee::list_return`]).
#[derive(Debug, Clone)]
pub struct StaticListReturn {
    /// The scalar slots it takes, in order.
    pub params: Vec<SceType>,
    /// The type of each element it returns.
    pub elem: SceType,
    /// The most elements it may return (`sce:returns-max-size`).
    pub max_size: u32,
}

/// Populate `ctx.vars` with every **stateful** import's alias as an opaque
/// struct-typed variable, and every publicly accessible member field of
/// that alias under the qualified key `"{alias}.{field}"`.
///
/// **Key namespace invariant**: member field keys MUST be qualified with the
/// alias prefix. An unqualified bare key would collide with any same-named
/// field in the enclosing kind (e.g. a codec named `frame` with field
/// `payload` imported into a procedure whose own input is also called
/// `payload`), silently yielding wrong type inference. The qualification
/// happens at enrichment time (`lib.rs::validate_and_enrich_imports`), so
/// this function simply trusts `imp.member_field_types` keys are already in
/// `"{alias}.{field}"` form.
///
/// The alias itself maps to `Unknown` because our type lattice cannot
/// represent a genuine struct type; downstream emitters must consult the
/// rename map to turn the alias Ident into a target-language member access
/// (e.g. `self.v_frame`, `p.vFrame`, `this->v_frame` — one per language).
///
/// The inference pass in [`crate::forge::expr::infer_types`] looks up these
/// qualified keys via its Member branch: when it sees
/// `Member{object: Ident(obj), property: prop}` it forms `"{obj}.{prop}"`
/// and calls `ctx.lookup_var`, which returns the field's concrete type if
/// registered here.
fn insert_stateful_imports<'a>(ctx: &mut TypeCtx<'a>, imports: &'a [ImportContext]) {
    for imp in imports {
        if !imp.is_stateful {
            continue;
        }
        // The import's fields and methods are the whole of what its alias
        // may be asked for, and both are registered just below.
        ctx.insert_record(imp.alias.as_str(), RecordShape::Closed);
        for (qualified_key, fty) in &imp.member_field_types {
            ctx.insert_var(qualified_key.as_str(), InferredType::from_sce_type(fty));
        }
        for (qualified_key, param_tys, ret_ty) in &imp.member_method_sigs {
            let params = param_tys.iter().map(InferredType::from_sce_type).collect();
            ctx.insert_func(
                qualified_key.as_str(),
                FuncSig::new(params, InferredType::from_sce_type(ret_ty)),
            );
        }
    }
}

/// Register every imported enum under its alias, so an expression's
/// `<alias>.<variant>` can be checked against the declared variants and
/// lowered to this backend's spelling.
///
/// ⚠ Every builder calls this, not only the ones whose kind "uses" enums:
/// which kinds use them is the author's call, and the parser accepts
/// `enum:<alias>` on every field it reads.
///
/// `pub(crate)` for the one kind that builds its context outside this
/// module — the algorithm renderer — so it registers enums through the
/// same code rather than a copy of it.
pub(crate) fn insert_enum_imports<'a>(ctx: &mut TypeCtx<'a>, imports: &'a [ImportContext]) {
    for imp in imports {
        if imp.kind != "enum" {
            continue;
        }
        ctx.insert_enum(
            imp.alias.as_str(),
            EnumScope {
                variants: &imp.enum_variants,
                qualified_type: imp.enum_qualified_type.as_str(),
                source_name: imp.enum_source_name.as_str(),
                carrier: imp
                    .enum_underlying
                    .as_ref()
                    .map_or(InferredType::Unknown, InferredType::from_sce_type),
                to_number: imp.enum_to_number.as_str(),
                from_number: imp.enum_from_number.as_str(),
                open: imp.enum_is_open,
                names_roundings: imp
                    .enum_type
                    .as_ref()
                    .is_some_and(crate::forge::value_type::ScopedEnum::names_roundings),
            },
        );
    }
}

/// Everything a forge kind's expression may name comes from its own
/// declarations and its imports — there is no host behind it. So every
/// forge builder refuses the two mistakes a name can be: a call to
/// something unprovided, and a read of something undeclared.
///
/// `pub(crate)` for the algorithm renderer, as [`insert_enum_imports`] is. It
/// closed only the second half until 2026-12-27, so `expr="thirded(n)"` in an
/// algorithm's body printed a call of a function nothing defines in every
/// language.
pub(crate) fn close_the_scope(ctx: &mut TypeCtx<'_>) {
    ctx.reject_unknown_callees = true;
    ctx.reject_unknown_identifiers = true;
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Per-kind builders
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// TypeCtx for a **Transform** kind: inputs are readable (parameters),
/// and so is a SIBLING OUTPUT — the generator lowers such a read to a
/// call of that output's own function. Each output's own type still
/// drives the `expected` parameter passed to `transpile_typed`.
/// Cross-file imports add function signatures.
///
/// ⚠ THIS USED TO SAY "outputs are not visible to expressions". That was
/// the stated rule and NOTHING ENFORCED IT: measured 2026-09-18, a
/// document whose output read a sibling generated with exit 0 and emitted
/// a body naming an identifier the signature never bound. A rule that is
/// only written down is not a rule. The resolution was to make the read
/// legal and lower it, because prose specifications genuinely name
/// intermediate values that several outputs consume — see
/// [`crate::forge::transform_dep_check`], which refuses the one shape
/// lowering cannot serve.
///
/// `cells` are the fields read through `previous()`
/// ([`crate::forge::previous_value::cells`]): each one's parameter is
/// readable like an input — it IS one, to the function that reads it — and
/// `previous(<field>)` is lowered to it before anything else runs.
pub fn transform<'a>(
    m: &'a TransformModel,
    cells: &'a [crate::forge::previous_value::Cell],
    imports: &'a [ImportContext],
) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    insert_fields(&mut ctx, &m.inputs);
    for cell in cells {
        ctx.insert_var(cell.param.id.as_str(), forge_field_type(&cell.param));
        ctx.previous_cells
            .insert(cell.of.as_str(), cell.param.id.as_str());
    }
    // Outputs AFTER inputs: an id declared on both sides is the author's
    // own collision, and the input spelling is the one a reader expects
    // to win because it is what the signature binds.
    insert_fields(&mut ctx, &m.outputs);
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    // ⚠ A forge kind has no host to call. Everything callable from here was
    // registered three lines up, so a name that is not is a mistake — and
    // before this flag existed it was an ACCEPTED mistake: `expr="round(v)"`
    // generated with exit 0 and emitted C++ that did not compile, as did
    // `expr="totallyMadeUpFn(v)"`. See `TypeCtx::reject_unknown_callees` for
    // why the statechart path must keep the opposite default.
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Condition** kind: inputs are the identifiers visible
/// inside the boolean expression. The overall expected type is
/// [`InferredType::Bool`].
pub fn condition<'a>(m: &'a ConditionModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    insert_fields(&mut ctx, &m.inputs);
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Validator** kind's plausibility expression. The expression
/// sees the inputs plus any rate-of-change helpers as opaque state, so we
/// register only the inputs explicitly.
pub fn validator<'a>(m: &'a ValidatorModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    insert_fields(&mut ctx, &m.inputs);
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Link**'s `<sce:inbound when>` predicate (the link
/// section of the protocol-synthesis RFC): it reads the frame the framer decoded,
/// a record named `decoded` whose members are the framer codec's fields
/// (`decoded_fields`, each keyed `"decoded.<field>"`), and the values of the
/// enums the link imports. Nothing else is in scope: the predicate runs on the
/// receive path, before any event reaches a statechart.
pub fn link_inbound<'a>(
    decoded_fields: &'a [(String, SceType)],
    imports: &'a [ImportContext],
) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    ctx.insert_record(crate::forge::payload_names::DECODED, RecordShape::Closed);
    for (path, ty) in decoded_fields {
        ctx.insert_var(path.as_str(), InferredType::from_sce_type(ty));
    }
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Lookup** kind: single-input function.
pub fn lookup<'a>(m: &'a LookupModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    ctx.insert_var(
        m.input.id.as_str(),
        InferredType::from_sce_type(&m.input.sce_type),
    );
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Filter** kind: the filter expression sees the input
/// field. The output is not visible on the right-hand side.
pub fn filter<'a>(m: &'a FilterModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    ctx.insert_var(
        m.input.id.as_str(),
        InferredType::from_sce_type(&m.input.sce_type),
    );
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for an **Observer** kind's monitor enter/leave expressions. The
/// monitor expressions reference the observer's input fields directly.
pub fn observer<'a>(m: &'a ObserverModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    insert_fields(&mut ctx, &m.inputs);
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// Populate `ctx.funcs` with each declared `<sce:helper>` signature, keyed
/// by the user-visible name. Expressions referencing a declared helper get
/// typed inference on both the argument slots and the return value — which
/// means `computeKey(seed)` in an `sce:payload` attribute can propagate its
/// declared `returns="bytes"` type up through enclosing arithmetic / member
/// access, instead of the old "unknown → emit verbatim" fallback.
fn insert_procedure_helpers<'a>(ctx: &mut TypeCtx<'a>, helpers: &'a [ProcedureHelper]) {
    for h in helpers {
        let params: Vec<InferredType> = h.args.iter().map(InferredType::from_sce_type).collect();
        let ret = InferredType::from_sce_type(&h.returns);
        // A byte string the helper returns is held to its cap, the one it
        // declares or the default a procedure's byte slot takes.
        let ret_bound = matches!(h.returns, SceType::Bytes)
            .then(|| u64::from(crate::forge::limits::resolve_bytes_max(h.returns_max_size)));
        ctx.insert_func(
            h.name.as_str(),
            FuncSig {
                ret_bound,
                ..FuncSig::new(params, ret)
            },
        );
    }
}

/// TypeCtx for a **Procedure** kind. The procedure model exposes inputs
/// and internal state fields to expressions (guards, assigns, sends). The
/// `_event.data` rename that the generator applies before transpile is
/// transparent to the TypeCtx — the caller is responsible for registering
/// the target rename key (e.g. `pendingEventData_`) with the right type
/// via [`TypeCtx::insert_var`] after calling this builder, if that type
/// is statically known. `<sce:helper>` declarations seed `ctx.funcs` via
/// [`insert_procedure_helpers`] so helper call sites are fully typed.
pub fn procedure<'a>(m: &'a ProcedureModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    insert_fields(&mut ctx, &m.inputs);
    insert_fields(&mut ctx, &m.internals);
    insert_procedure_helpers(&mut ctx, &m.helpers);
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    // §scxml-5.10: `_event` is a system variable bound in every data
    // model, and a procedure's transitions read the reply that triggered
    // them through it (`<assign expr="_event.data"/>`). The generator
    // rewrites `_event.data` to the procedure's own payload member AFTER
    // names are checked, so the name the check sees is the author's.
    // A record: its shape is the triggering event's, not this document's,
    // so its members are not this context's to judge.
    ctx.insert_record("_event", RecordShape::Open);
    close_the_scope(&mut ctx);
    ctx
}

/// TypeCtx for a **Codec** kind. Codec expressions are encode/decode bit
/// manipulations that reference byte-level fields. Each field of the codec
/// is exposed by its `id`. Physical-quantity surface: codec fields
/// carrying `sce:quantity=…` surface as `InferredType::Quantity` so
/// downstream expressions (e.g., codec predicate guards referencing a
/// physically-tagged raw field) get the same unit-aware inference as
/// Transform / Condition.
pub fn codec<'a>(m: &'a CodecModel, imports: &'a [ImportContext]) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    for f in &m.fields {
        ctx.insert_var(f.id.as_str(), codec_field_type(f));
    }
    insert_stateless_imports(&mut ctx, imports);
    insert_stateful_imports(&mut ctx, imports);
    insert_enum_imports(&mut ctx, imports);
    close_the_scope(&mut ctx);
    ctx
}

/// Map a `CodecField` to its `InferredType`, wrapping in `Quantity`
/// when the field carries an `sce:quantity=…` annotation.
pub(crate) fn codec_field_type(f: &CodecField) -> InferredType {
    quantified_type(&f.sce_type, f.quantity)
}

/// An enum a statechart imports, as the static data model's scope names it:
/// the import's alias, its variants in the enum document's spelling, the
/// enum document's name, and the backend type an emitter spells it as.
/// Owned, because a [`TypeCtx`] borrows what it registers and the
/// statechart holds its enums as models, not as [`ImportContext`]s.
#[derive(Debug, Clone)]
pub struct StaticEnum {
    pub alias: String,
    pub variants: Vec<String>,
    pub source_name: String,
    pub qualified_type: String,
    /// The integer the enum is carried as ([`EnumScope::carrier`]).
    pub carrier: SceType,
    /// The enum is the one a rounding takes its mode from
    /// ([`EnumScope::names_roundings`]).
    pub names_roundings: bool,
    /// What `<alias>.toNumber` and `<alias>.fromNumber` are lowered to
    /// ([`EnumScope::to_number`], [`EnumScope::from_number`]).
    pub to_number: String,
    pub from_number: String,
    /// The functions a value of the enum crosses through into the type the enum
    /// document declares and back, where a function of another kind the statechart
    /// calls holds it (docs/adr/0051); empty for a target whose machine holds the
    /// document's own type, and for a check that lowers nothing.
    pub to_document: String,
    pub from_document: String,
}

/// How a backend spells an enum a statechart imports: the type it holds a value
/// in, and the functions its two conversions are lowered to
/// ([`StaticEnum::from_imports`]), and the two it crosses into the enum
/// document's own type by ([`StaticEnum::to_document`]).
#[derive(Debug, Clone)]
pub struct StaticEnumSpelling {
    pub qualified_type: String,
    pub to_number: String,
    pub from_number: String,
    pub to_document: String,
    pub from_document: String,
}

impl StaticEnumSpelling {
    /// The spelling of a check that lowers nothing: the alias, and its two
    /// conversions as the document writes them.
    pub fn unlowered(alias: &str) -> Self {
        Self {
            qualified_type: alias.to_string(),
            to_number: format!("{alias}.{}", crate::forge::types::ENUM_TO_NUMBER),
            from_number: format!("{alias}.{}", crate::forge::types::ENUM_FROM_NUMBER),
            to_document: String::new(),
            from_document: String::new(),
        }
    }
}

impl StaticEnum {
    /// One per imported enum, keyed by alias, spelled as the backend spells it
    /// ([`StaticEnumSpelling`]) — [`StaticEnumSpelling::unlowered`] for a check
    /// that lowers nothing.
    pub fn from_imports(
        enums: &std::collections::BTreeMap<String, EnumModel>,
        spelling: impl Fn(&str, &EnumModel) -> StaticEnumSpelling,
    ) -> Vec<Self> {
        enums
            .iter()
            .map(|(alias, model)| {
                let spelled = spelling(alias, model);
                StaticEnum {
                    alias: alias.clone(),
                    variants: model.variants.iter().map(|v| v.name.clone()).collect(),
                    source_name: model.name.clone(),
                    qualified_type: spelled.qualified_type,
                    carrier: model.underlying_type.clone(),
                    names_roundings: model.names_roundings(),
                    to_number: spelled.to_number,
                    from_number: spelled.from_number,
                    to_document: spelled.to_document,
                    from_document: spelled.from_document,
                }
            })
            .collect()
    }
}

/// Each `record:<alias>` variable's fields as the dotted path an expression
/// reads them by, `<id>.<field>`, typed by the schema `alias` names in
/// `records` (the statechart's imports keyed by alias). A variable whose
/// alias names no resolved schema contributes nothing — the parser has
/// already judged the alias against the imports.
fn static_record_paths<'v>(
    variables: impl IntoIterator<Item = &'v crate::model::Variable>,
    records: &std::collections::BTreeMap<String, EntrySchema>,
) -> Vec<(String, InferredType)> {
    let mut paths = Vec::new();
    for var in variables {
        // An element of a `list<record:<alias>>` read by its index, `xs[i].f`, is
        // read through `<id>[].<field>`: the index is a value and the path is
        // not, and a number, a bool, a string, a byte string or an enum is what
        // the element's fields can be read as. An enum field is registered untyped,
        // as a record variable's is: the lattice names no type for an enum, and
        // [`crate::forge::static_enum`] answers which enum the path holds.
        if let Some(alias) = var
            .value_type
            .as_ref()
            .and_then(AlgorithmValueType::list_elem)
            .and_then(AlgorithmValueType::record_alias)
        {
            if let Some(schema) = records.get(alias) {
                for field in &schema.fields {
                    let ty = InferredType::of_field(&field.sce_type);
                    // An optional field is read as the optional value it is
                    // (docs/adr/0055), whatever its element.
                    let readable = match &field.sce_type {
                        EntryType::Scalar(SceType::Enum(_)) | EntryType::Optional { .. } => true,
                        EntryType::Scalar(_) => matches!(
                            ty,
                            InferredType::Int { .. }
                                | InferredType::Float { .. }
                                | InferredType::Bool
                                | InferredType::Str
                                | InferredType::Bytes
                        ),
                    };
                    if readable {
                        paths.push((format!("{}{INDEXED_ELEMENT}{}", var.id, field.id), ty));
                    }
                }
            }
            continue;
        }
        let Some((alias, holder)) = record_holder(var) else {
            continue;
        };
        let Some(schema) = records.get(alias) else {
            continue;
        };
        for field in &schema.fields {
            paths.push((
                format!("{holder}.{}", field.id),
                InferredType::of_field(&field.sce_type),
            ));
        }
    }
    paths
}

/// The alias of the schema a variable holds a record of, and the path the
/// fields of that record are read under: `<id>` for a record variable, and
/// `<id>.value` for an optional record, whose fields are those of its present
/// value (docs/adr/0055, step 9). `None` for any other variable.
pub(crate) fn record_holder(var: &crate::model::Variable) -> Option<(&str, String)> {
    let ty = var.value_type.as_ref()?;
    if let Some(alias) = ty.record_alias() {
        return Some((alias, var.id.clone()));
    }
    let alias = ty
        .optional_elem()
        .and_then(AlgorithmValueType::record_alias)?;
    Some((
        alias,
        crate::forge::static_enum::present_value_path(&var.id),
    ))
}

/// What stands between a list's name and a field's in the path an indexed read
/// of a list of records is typed and spelled by: `days[].dayOfMonth` is the
/// field of `days[i]`, whatever `i` is.
pub const INDEXED_ELEMENT: &str = "[].";

/// The bound, in UTF-8 bytes, of each string field of a `record:<alias>`
/// variable, under the dotted path an expression reads it by, `<id>.<field>`:
/// the `sce:max-size` its schema declares. What a value that joins such a field
/// is sized from, as it is from a string variable's `sce:capacity`
/// ([`TypeCtx::string_capacities`]).
fn static_record_string_bounds<'v>(
    variables: impl IntoIterator<Item = &'v crate::model::Variable>,
    records: &std::collections::BTreeMap<String, EntrySchema>,
) -> Vec<(String, usize)> {
    let mut bounds = Vec::new();
    for var in variables {
        // A string field of the element a list of records is indexed at is bounded
        // by the schema alike, under the path it is typed by (`labels[].label`).
        if let Some(alias) = var
            .value_type
            .as_ref()
            .and_then(AlgorithmValueType::list_elem)
            .and_then(AlgorithmValueType::record_alias)
        {
            if let Some(schema) = records.get(alias) {
                for field in &schema.fields {
                    if let Some(bound) = text_field_bound(field) {
                        bounds.push((format!("{}{INDEXED_ELEMENT}{}", var.id, field.id), bound));
                    }
                }
            }
            continue;
        }
        let Some((alias, holder)) = record_holder(var) else {
            continue;
        };
        let Some(schema) = records.get(alias) else {
            continue;
        };
        for field in &schema.fields {
            if let Some(bound) = text_field_bound(field) {
                bounds.push((format!("{holder}.{}", field.id), bound));
            }
        }
    }
    bounds
}

/// The bound, in UTF-8 bytes, of a string field of a schema: its
/// `sce:max-size`. An optional text is bounded as the value it holds when
/// present is (docs/adr/0055). `None` for a field that is no text, or a text
/// the schema bounds by nothing.
fn text_field_bound(field: &EntryField) -> Option<usize> {
    match (field.sce_type.present_type(), field.max_size) {
        (SceType::String, Some(bound)) => Some(bound as usize),
        _ => None,
    }
}

/// What a `<foreach>` over a list binds in its body (§scxml-4.6): `item`, each
/// element — a value of the list's element type, whose fields, elements and
/// present value are read by walking that type at any depth
/// ([`crate::forge::value_path`]), a record a closed one of its schema's fields
/// — and `index`, its position, a `uint32` as `len` is. One definition for the
/// pass that judges the body and the pass that lowers it, so neither sees a
/// scope the other does not.
pub struct LoopVariables {
    item: String,
    /// The value the item holds, an element of the list the loop walks; `None`
    /// for an element whose type leaves a bound out, which no list holds.
    place: Option<crate::forge::value_path::Place>,
    index: Option<String>,
    /// The bound of each string field of a record item, under `<item>.<field>`.
    string_bounds: Vec<(String, usize)>,
    /// Each field of a record item that is a text and is never absent.
    text_fields: Vec<String>,
    /// The key a loop over a map binds beside its item, the value
    /// (docs/adr/0108, D5): a variable of its own, bound as an item is, with no
    /// index. `None` for a loop over a list or a set, and for one that names no
    /// key.
    key: Option<Box<LoopVariables>>,
}

impl LoopVariables {
    /// The variables a loop over a list variable of `elem` binds. A record's
    /// fields are read from `schemas`, the document's imports by alias.
    pub fn new(
        item: &str,
        index: Option<&str>,
        elem: &AlgorithmValueType,
        schemas: &std::collections::BTreeMap<String, EntrySchema>,
    ) -> Self {
        let place = elem
            .clone()
            .bounded()
            .ok()
            .map(crate::forge::value_path::Place::of);
        let record = elem.record_alias().and_then(|alias| schemas.get(alias));
        Self::of_place(item, index, place, record)
    }

    /// The variables a loop binds whose item holds `place`, an element of the
    /// list it walks wherever that list is held: a variable, the payload, an
    /// enclosing loop's item. `record` is the schema of a record item, as the
    /// statechart reads it one entry per field, where it reads one so.
    pub fn of_place(
        item: &str,
        index: Option<&str>,
        place: Option<crate::forge::value_path::Place>,
        record: Option<&EntrySchema>,
    ) -> Self {
        let fields = record.into_iter().flat_map(|schema| &schema.fields);
        let string_bounds = fields
            .clone()
            .filter_map(|field| {
                text_field_bound(field).map(|bound| (format!("{item}.{}", field.id), bound))
            })
            .collect();
        // A field that may be absent is read as the optional value it is, not
        // as the text of the buffer (docs/adr/0055).
        let text_fields = fields
            .filter(|field| {
                matches!(field.sce_type, EntryType::Scalar(SceType::String))
                    && text_field_bound(field).is_some()
            })
            .map(|field| field.id.clone())
            .collect();
        Self {
            item: item.to_string(),
            place,
            index: index.map(str::to_string),
            string_bounds,
            text_fields,
            key: None,
        }
    }

    /// These variables with `key` bound beside the item: the key of each entry
    /// of the map the loop walks, the item being its value (docs/adr/0108,
    /// D5). `key` is built as an item is ([`Self::of_place`]), with no index.
    pub fn with_key(mut self, key: LoopVariables) -> Self {
        self.key = Some(Box::new(key));
        self
    }

    /// [`Self::bind`] for a loop over a list a place holds rather than a list
    /// variable (docs/adr/0086, section 6.1): its item is a part of a composed
    /// value too ([`TypeCtx::place_items`]).
    pub fn bind_item_of_a_place<'s, 'c: 's>(&'s self, ctx: &TypeCtx<'c>) -> TypeCtx<'s> {
        let mut inner = self.bind(ctx);
        inner.place_items.insert(self.item.as_str());
        inner
    }

    /// `ctx` with the loop's variables added: the scope of its body. The item
    /// is a value of the loop's own, which hides a part of a composed value an
    /// enclosing loop named alike ([`Self::bind_item_of_a_place`]); so is the
    /// key of a loop over a map.
    pub fn bind<'s, 'c: 's>(&'s self, ctx: &TypeCtx<'c>) -> TypeCtx<'s> {
        let mut inner: TypeCtx<'s> = ctx.clone();
        self.bind_into(&mut inner);
        inner
    }

    /// The loop's variables added to `inner`: the item, its index, and the key
    /// a loop over a map binds ([`Self::with_key`]). A name of an enclosing
    /// loop's that held a map's record where the map holds it
    /// ([`TypeCtx::unit_held_names`]) is hidden by it too.
    fn bind_into<'s>(&'s self, inner: &mut TypeCtx<'s>) {
        inner.place_items.remove(self.item.as_str());
        inner.unit_held_names.remove(self.item.as_str());
        match &self.place {
            // Its fields are read through its type, and are the whole of what
            // it may be asked for.
            Some(place)
                if matches!(place.ty, crate::forge::value_type::ValueType::Record { .. }) =>
            {
                inner.insert_record(self.item.as_str(), RecordShape::Closed)
            }
            Some(place) => inner.insert_var(self.item.as_str(), InferredType::of_value(&place.ty)),
            None => inner.insert_var(self.item.as_str(), InferredType::Unknown),
        }
        if let Some(place) = &self.place {
            inner.insert_value(self.item.as_str(), place.clone());
        }
        for (path, bound) in &self.string_bounds {
            inner.insert_string_capacity(path.as_str(), *bound);
        }
        if let Some(index) = &self.index {
            inner.insert_var(
                index.as_str(),
                InferredType::from_sce_type(&SceType::Uint32),
            );
        }
        if let Some(key) = &self.key {
            key.bind_into(inner);
        }
    }

    /// The fields of a record item that are strings, each bounded by the
    /// `sce:max-size` its schema declares: what a target that reads such a field
    /// through the buffer that holds it names (`<item>.<field>`).
    pub fn string_fields(&self) -> impl Iterator<Item = &str> {
        self.text_fields.iter().map(String::as_str)
    }
}

/// A `sce-static` statechart's typed scope (docs/SCE_ACCEPTED_SUBSET.md
/// §2.15), gathered once for every pass that judges or lowers one of its
/// expressions — validation, the host-action signature check, the Kotlin
/// lowering and the host-action call it renders — so that none of them can
/// see a scope the others do not.
///
/// Owned rather than borrowed from the model: the lowering passes rewrite
/// the model while they read this.
pub struct StaticScope {
    /// Every variable, the document's and each state's.
    pub variables: Vec<crate::model::Variable>,
    /// The scope every place of the statechart is typed in
    /// ([`crate::forge::value_path::statechart_scope`]).
    pub type_scope: crate::forge::value_type::TypeScope,
    /// What `_event.data` is on a transition taken on the event of each
    /// imported schema, by the schema's name
    /// ([`crate::forge::value_path::payload_place`]).
    payload_places: Vec<(String, crate::forge::value_path::Place)>,
    /// The name of the schema each event that carries one carries, by the
    /// event: an EventSchema the document imports, the record a row of a link
    /// it imports raises, the end of a host handle, each whole, whatever its
    /// fields hold ([`crate::model::SCXMLModel::imported_event_schemas`]).
    payload_schemas: std::collections::BTreeMap<String, String>,
    /// Each record variable's `<id>.<field>` ([`static_record_paths`]): the
    /// names the lowerings spell a field of a record by. A path is typed by
    /// walking the record's type ([`TypeCtx::values`]), not by this.
    record_paths: Vec<(String, InferredType)>,
    /// The bound of each string field of those ([`static_record_string_bounds`]).
    record_string_bounds: Vec<(String, usize)>,
    /// `<id>.value` of each optional record variable (docs/adr/0055, step 9): the
    /// closed record its present value's fields are read under.
    optional_record_values: Vec<String>,
    /// Every imported callee, an algorithm or a function of another kind
    /// ([`StaticCallee`]), callable as `Alias(args)`.
    pub callees: Vec<StaticCallee>,
    /// Each name a call of an algorithm with state in a slot can take
    /// ([`StateCallName`]), registered with the signature the call is judged by.
    state_calls: Vec<StateCallName>,
    /// Each bound the statechart names ([`Self::limits`]).
    limits: Vec<(String, BuildLimit)>,
    /// The alias of the record the statechart reads the person an instance acts for as
    /// (`<scxml sce:principal>`, docs/adr/0116, D3): what `_x.principal` and `_x.quoted` are
    /// optional records of. `None` for a statechart that reads no person.
    pub principal: Option<String>,
    /// The buffer every context over this scope writes a join of strings into
    /// (docs/adr/0175, D11): read by a C11 machine, which holds it as long as
    /// the most any one statement takes
    /// ([`crate::forge::types::JoinBuffers::held`]).
    pub joins: crate::forge::types::JoinBuffers,
}

/// One step from a map or set variable to the place a statement writes through
/// it ([`StaticScope::map_place`], docs/adr/0108, D12 rule 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceStep {
    /// `[key]`: the value at a key of the map `map`, the place the step is
    /// taken from; the key as written, evaluated once before anything is
    /// written.
    Key {
        key: String,
        /// Boxed: a place carries a whole type, so held here it would make
        /// every step the size of one.
        map: Box<crate::forge::value_path::Place>,
    },
    /// `.field`: a field of a record value.
    Field(String),
}

/// The place a statement writes through a map or set variable
/// ([`StaticScope::map_place`]). It is compared by what it means, its
/// variable's id and its steps, and not as a whole: the variable is borrowed
/// from the scope, and a declaration has no equality of its own.
#[derive(Debug, Clone)]
pub struct MapPlace<'s> {
    /// The variable the place starts at, which holds a map or a set.
    pub variable: &'s crate::model::Variable,
    /// Each step from the variable to the place, in order; none for the
    /// variable itself.
    pub steps: Vec<PlaceStep>,
    /// The place written, typed by walking the variable's type.
    pub place: crate::forge::value_path::Place,
}

impl MapPlace<'_> {
    /// The text of each key the place reads, in the order the steps take them.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.steps.iter().filter_map(|step| match step {
            PlaceStep::Key { key, .. } => Some(key.as_str()),
            PlaceStep::Field(_) => None,
        })
    }
}

/// What a build gives a bound a document names (`sce:limit`): the number every
/// element that names it resolved to, or the first two numbers two of them resolved
/// to when they disagree, which is no one value a constant or a read could have.
pub type BuildLimit = Result<u32, (u32, u32)>;

/// The bounds `named` (each a `sce:limit` name with the number the build resolved
/// its element to) as one value per name, in the order of the names
/// ([`BuildLimit`]).
pub(crate) fn named_limits<'n>(
    named: impl IntoIterator<Item = (&'n str, u32)>,
) -> Vec<(String, BuildLimit)> {
    let mut limits: std::collections::BTreeMap<String, BuildLimit> = Default::default();
    for (name, value) in named {
        let entry = limits.entry(name.to_string()).or_insert(Ok(value));
        if let Ok(held) = *entry {
            if held != value {
                *entry = Err((held, value));
            }
        }
    }
    limits.into_iter().collect()
}

/// How a state argument — a record or a list a statechart hands an algorithm — is held
/// where the call is, which decides how the call spells it: `v` a variable of the
/// machine, `p` the payload of the event the transition is on (`_event.data`), `i` the
/// item of a `<foreach>` over records.
pub const STATE_CODES: [char; 3] = ['v', 'p', 'i'];

/// How an argument of an optional record slot can be held, beside
/// [`STATE_CODES`]: `n` the literal `null`, which holds no variable and no
/// value, and is spelled as the absent value the slot's type has, and `o` a
/// variable that is an optional record itself, which `v`, a record variable that
/// is lifted into one, is not: the two are values of different types on a
/// backend that does not convert one into the other where a call is made, so each
/// is the argument of an adapter of its own (docs/adr/0055, step 9).
pub const OPTIONAL_RECORD_CODES: [char; 5] = ['v', 'p', 'i', 'n', 'o'];

/// The names the arguments of a call of an algorithm with state in a slot take in the
/// expression a lowering reads instead of the one the author wrote (docs/SCE_ACCEPTED_SUBSET.md
/// §2.15). There are as many as a call has state arguments in one expression.
pub const STATE_PLACEHOLDERS: [&str; 8] = [
    "__st0", "__st1", "__st2", "__st3", "__st4", "__st5", "__st6", "__st7",
];

/// A call of an algorithm with state in a slot, by the name the rewritten expression
/// gives it: the algorithm's alias and one code per state slot that says how its
/// argument is held, so that each way an argument is held has the one adapter a
/// target writes it (`AddEntry__v`, `AmountOf__p`).
#[derive(Debug, Clone)]
pub struct StateCallName {
    pub name: String,
    pub alias: String,
    /// One code ([`STATE_CODES`]) per state parameter, in order.
    pub codes: Vec<char>,
}

/// One state argument of a call, as the rewrite names it.
#[derive(Debug, Clone)]
pub struct StateArg {
    /// The name the rewritten expression holds in its place ([`STATE_PLACEHOLDERS`]).
    pub placeholder: String,
    pub code: char,
    /// What the author wrote: a variable's or a loop item's name, or `_event.data`.
    pub written: String,
    pub slot: StaticSlot,
    /// The alias of the algorithm it is an argument of.
    pub callee: String,
}

/// An expression with its state calls rewritten ([`StaticScope::rewrite_state_calls`]).
#[derive(Debug, Clone, Default)]
pub struct StateRewrite {
    /// The expression a judge and a lowering read: each state argument replaced by its
    /// placeholder and each such callee by its [`StateCallName`].
    pub text: String,
    pub args: Vec<StateArg>,
    /// The [`StateCallName`]s the expression calls.
    pub calls: Vec<String>,
}

/// A call of an algorithm with state in a slot that the statechart cannot make, and why.
#[derive(Debug, Clone)]
pub struct StateCallRefusal {
    pub callee: String,
    pub reason: String,
}

/// Where a state argument may come from besides a variable of the machine.
pub struct StateContext<'a> {
    /// The record items of the `<foreach>`es the expression is inside, each with the
    /// alias of the schema it holds.
    pub loop_records: &'a [(String, String)],
    /// The alias of the schema the triggering event carries, if it carries one — what
    /// `_event.data` is a record of, whatever its fields hold.
    pub payload_alias: Option<String>,
    /// Whether a field of that schema holds a text
    /// ([`crate::forge::value_path::record_holds_text`]). A payload's text is held to the
    /// bound its schema declares where the delivery is read (docs/adr/0086, section
    /// 4.4), but the Rust payload struct of a schema of entries holds it in the
    /// engine's own text type, where an algorithm's record holds the field's bounded
    /// text, so a payload that carries text is not handed to an algorithm whole
    /// until that struct holds the bounded text too (section 7.4); a record variable
    /// does (docs/SCE_ACCEPTED_SUBSET.md §2.15, "A record's string field").
    pub payload_holds_text: bool,
}

impl<'a> StateContext<'a> {
    /// The context of an expression read inside the `<foreach>`es whose record items
    /// `loop_records` names, on a transition whose `_event.data` holds `payload`
    /// ([`StaticScope::paths`]; `None` where no payload is in scope), its records read
    /// in `scope`. The payload is typed as every place is, by its value type: a record
    /// of the schema its event declares whatever the schema's fields hold, so the
    /// judge and the lowering read one answer of which record it is and whether it
    /// holds text.
    pub fn of(
        scope: &crate::forge::value_type::TypeScope,
        loop_records: &'a [(String, String)],
        payload: Option<&crate::forge::value_path::Place>,
    ) -> Self {
        let payload_alias = payload.and_then(|place| {
            let crate::forge::value_type::ValueType::Record { alias } = &place.ty else {
                return None;
            };
            Some(alias.clone())
        });
        let payload_holds_text = payload
            .is_some_and(|place| crate::forge::value_path::record_holds_text(Some(scope), place));
        Self {
            loop_records,
            payload_alias,
            payload_holds_text,
        }
    }
}

/// The signature a call of `callee` is judged by when its slots are scalars, a record or
/// a list: a state slot is typed `Unknown` (the argument is replaced by a placeholder
/// before the call is judged, and was checked against the slot when it was), a scalar
/// slot as the algorithm declares it, and the return as what the judge needs of it.
fn value_func_sig(callee: &StaticCallee) -> Option<FuncSig> {
    value_sig(callee, None)
}

/// `sig`, the signature a statechart calls `callee` by its own alias, as a
/// call of an algorithm that returns a text or a byte string reads it
/// (docs/adr/0184, D1): the algorithm writes what it returns into a destination
/// the call hands it, of the return's bound, and the call answers whether it
/// was written, a failure past that bound whether or not the algorithm declares
/// `may-fail`, but for a byte string whose appends are proven within it
/// ([`StaticCallee::destination_can_overflow`]). `sig` as it is for every
/// other callee.
fn into_destination(callee: &StaticCallee, sig: FuncSig) -> FuncSig {
    if callee.returned_text().is_none() {
        return sig;
    }
    FuncSig {
        may_fail: sig.may_fail || callee.destination_can_overflow(),
        reading: crate::forge::types::CallReading::IntoDestination,
        ..sig
    }
}

/// The signature a `<sce:call>` statement of `callee` is judged by
/// (docs/adr/0108, D6 item 2): its slots as [`value_func_sig`] types them, and,
/// for an algorithm that returns nothing, an answer the statement drops and no
/// one reads. An expression never calls such an algorithm, since it has no
/// value, so this signature is asked only where the statement is judged.
pub fn statement_sig(callee: &StaticCallee) -> Option<FuncSig> {
    value_sig(callee, Some(InferredType::Unknown))
}

/// [`value_func_sig`], with `nothing` the type of what a call of an algorithm
/// that returns nothing answers, or `None` where no such call is judged.
fn value_sig(callee: &StaticCallee, nothing: Option<InferredType>) -> Option<FuncSig> {
    let value = callee.value.as_ref()?;
    let optional = |t: &SceType| InferredType::Optional(crate::forge::types::OptionalElem::of(t));
    let optional_decimal = |t: &DecimalType| {
        InferredType::Optional(crate::forge::types::OptionalElem::of_value(
            &AlgorithmValueType::Decimal(*t),
        ))
    };
    let params = value
        .params
        .iter()
        .map(|slot| match slot {
            StaticSlot::Scalar(t) => InferredType::from_sce_type(t),
            StaticSlot::Optional(t) => optional(t),
            StaticSlot::Decimal(t) => InferredType::Decimal(*t),
            StaticSlot::OptionalDecimal(t) => optional_decimal(t),
            StaticSlot::Record(_)
            | StaticSlot::OptionalRecord(_)
            | StaticSlot::ScalarList(_)
            | StaticSlot::RecordList(_)
            | StaticSlot::TextList(_)
            | StaticSlot::Union(_)
            | StaticSlot::Map(_) => InferredType::Unknown,
        })
        .collect();
    let Some(returned) = value.ret.as_ref() else {
        return nothing.map(|ret| FuncSig {
            may_fail: callee.may_fail,
            bounds: callee.param_bounds.clone(),
            regexps: callee.regexps.clone(),
            ..FuncSig::new(params, ret)
        });
    };
    let ret = match returned {
        StaticSlot::Scalar(t) => InferredType::from_sce_type(t),
        StaticSlot::Optional(t) => optional(t),
        StaticSlot::Decimal(t) => InferredType::Decimal(*t),
        StaticSlot::OptionalDecimal(t) => optional_decimal(t),
        // A union is taken back whole into a union variable, as a record is,
        // and a map into a map variable (docs/adr/0108, D5).
        StaticSlot::Record(_) | StaticSlot::Union(_) | StaticSlot::Map(_) => InferredType::Unknown,
        StaticSlot::OptionalRecord(_) => {
            InferredType::Optional(crate::forge::types::OptionalElem::Record)
        }
        StaticSlot::ScalarList(t) => InferredType::List(crate::forge::types::ListElem::of(t)?),
        StaticSlot::RecordList(alias) => InferredType::List(
            crate::forge::types::ListElem::of_value(&crate::forge::value_type::ValueType::Record {
                alias: alias.clone(),
            }),
        ),
        // No algorithm returns a list of texts: a parameter alone holds one.
        StaticSlot::TextList(_) => return None,
    };
    Some(FuncSig {
        // A text or a byte string returned is written into a destination of
        // the return's bound, which fails past it (docs/adr/0184, D1): the call,
        // through an adapter or not, answers that failure, but for a byte
        // string whose appends are proven within the bound.
        may_fail: callee.may_fail || callee.destination_can_overflow(),
        ret_bound: callee.ret_bound.map(u64::from),
        bounds: callee.param_bounds.clone(),
        regexps: callee.regexps.clone(),
        ..FuncSig::new(params, ret)
    })
}

/// Whether the map or set `held` has the entries of the map or set `slot`: the
/// same constructor, a key and a value of the same type ([`same_type`]), and
/// one order (docs/adr/0207, D1: a map is taken whole only into a place of its
/// own order, and lent only to a slot of it), whatever bound either states on
/// itself ([`StaticScope::map_argument`]). The slot names its order by the
/// alias the statechart imports the comparison's document under
/// (`crate::forge::static_imports`), so one alias is one comparison.
fn same_entries(held: &AlgorithmValueType, slot: &AlgorithmValueType) -> bool {
    match (held, slot) {
        (
            AlgorithmValueType::Map {
                key,
                value,
                order,
                lookup,
                ..
            },
            AlgorithmValueType::Map {
                key: slot_key,
                value: slot_value,
                order: slot_order,
                lookup: slot_lookup,
                ..
            },
        ) => {
            same_type(key, slot_key)
                && same_type(value, slot_value)
                && order == slot_order
                && lookup == slot_lookup
        }
        (
            AlgorithmValueType::Set {
                key, order, lookup, ..
            },
            AlgorithmValueType::Set {
                key: slot_key,
                order: slot_order,
                lookup: slot_lookup,
                ..
            },
        ) => same_type(key, slot_key) && order == slot_order && lookup == slot_lookup,
        _ => false,
    }
}

/// Whether `a` and `b` are one type: one constructor at every depth, one
/// alias for a record, a union and an enum, and each bound the same number of
/// bytes or elements, whichever name a build moves it by.
fn same_type(a: &AlgorithmValueType, b: &AlgorithmValueType) -> bool {
    let bound = |stated: &Option<crate::forge::value_type::Bound>| {
        stated.as_ref().map(|bound| (bound.max, bound.min))
    };
    match (a, b) {
        (AlgorithmValueType::Scalar(a), AlgorithmValueType::Scalar(b)) => a == b,
        (AlgorithmValueType::Text { max: a }, AlgorithmValueType::Text { max: b })
        | (AlgorithmValueType::Regexp { max: a }, AlgorithmValueType::Regexp { max: b })
        | (AlgorithmValueType::Bytes { max: a }, AlgorithmValueType::Bytes { max: b }) => {
            bound(a) == bound(b)
        }
        (AlgorithmValueType::Optional { elem: a }, AlgorithmValueType::Optional { elem: b }) => {
            same_type(a, b)
        }
        (AlgorithmValueType::Record { alias: a }, AlgorithmValueType::Record { alias: b })
        | (AlgorithmValueType::Union { alias: a }, AlgorithmValueType::Union { alias: b }) => {
            a == b
        }
        (
            AlgorithmValueType::List { elem: a, max },
            AlgorithmValueType::List {
                elem: b,
                max: other,
            },
        ) => same_type(a, b) && bound(max) == bound(other),
        // docs/adr/0207, D1: one order too, as a bound is part of the type.
        (
            AlgorithmValueType::Map {
                key: a,
                value,
                max,
                order,
                lookup,
            },
            AlgorithmValueType::Map {
                key: b,
                value: other_value,
                max: other,
                order: other_order,
                lookup: other_lookup,
            },
        ) => {
            same_type(a, b)
                && same_type(value, other_value)
                && bound(max) == bound(other)
                && order == other_order
                && lookup == other_lookup
        }
        (
            AlgorithmValueType::Set {
                key: a,
                max,
                order,
                lookup,
            },
            AlgorithmValueType::Set {
                key: b,
                max: other,
                order: other_order,
                lookup: other_lookup,
            },
        ) => {
            same_type(a, b)
                && bound(max) == bound(other)
                && order == other_order
                && lookup == other_lookup
        }
        // docs/adr/0162, D1: one type, of one precision and one scale.
        (AlgorithmValueType::Decimal(a), AlgorithmValueType::Decimal(b)) => a == b,
        _ => false,
    }
}

/// The name of a call of `alias` whose state arguments are held as `codes`.
pub fn state_call_name(alias: &str, codes: &[char]) -> String {
    format!("{alias}__{}", codes.iter().collect::<String>())
}

/// Every way the state parameters of `value` can be held: a record parameter by
/// a variable, a payload or a loop's item, a list or a union parameter by a
/// variable.
fn state_code_combinations(value: &StaticValueSignature) -> Vec<Vec<char>> {
    let mut combos: Vec<Vec<char>> = vec![Vec::new()];
    for slot in value.params.iter().filter(|s| s.is_state()) {
        let options: &[char] = match slot {
            StaticSlot::Record(_) => &STATE_CODES,
            StaticSlot::OptionalRecord(_) => &OPTIONAL_RECORD_CODES,
            _ => &['v'],
        };
        combos = combos
            .into_iter()
            .flat_map(|prefix| {
                options.iter().map(move |code| {
                    let mut next = prefix.clone();
                    next.push(*code);
                    next
                })
            })
            .collect();
    }
    combos
}

impl StaticScope {
    /// The scope of `model`; `None` for a document under any other data model.
    pub fn of(model: &crate::model::SCXMLModel) -> Option<Self> {
        if model.datamodel != crate::model::Datamodel::SceStatic {
            return None;
        }
        let variables: Vec<crate::model::Variable> = model
            .variables
            .iter()
            .chain(model.states.values().flat_map(|s| s.datamodel.iter()))
            .cloned()
            .collect();
        // The records of entries a variable names. A variable that names a
        // record holding a composition, `record:R` or `optional<record:R>`
        // where a lowering holds one (docs/adr/0087, Landing order item 8 and
        // "Decided while landing item 8", decision 10), is typed by walking its
        // type in `type_scope`, as a union variable is.
        let records = model.entry_records();
        let record_paths = static_record_paths(variables.iter(), &records);
        let record_string_bounds = static_record_string_bounds(variables.iter(), &records);
        let optional_record_values = variables
            .iter()
            .filter(|v| {
                v.value_type
                    .as_ref()
                    .and_then(AlgorithmValueType::optional_elem)
                    .is_some_and(|elem| elem.record_alias().is_some())
            })
            .map(|v| crate::forge::static_enum::present_value_path(&v.id))
            .collect();
        // The bounds of the transport the host serves an operation of the
        // machine over, whether or not a record names them (docs/adr/0150, D1).
        let transport_bounds = crate::forge::standard_host::transport_bounds_of(
            crate::forge::standard_host::types_used_by(model)
                .iter()
                .map(String::as_str),
        );
        let host_entries = crate::forge::typed_invoke::composed_records_entries(model);
        let limits = named_limits(
            variables
                .iter()
                .filter_map(|v| Some((v.limit()?, v.capacity()?)))
                .chain(records.values().flat_map(|schema| {
                    schema
                        .fields
                        .iter()
                        .filter_map(|f| Some((f.limit.as_deref()?, f.max_size?)))
                }))
                // ... and those of a host-run record that holds a reference to a
                // blob or a decimal beside them (docs/adr/0150, D1).
                .chain(host_entries.iter().flat_map(|schema| {
                    schema
                        .fields
                        .iter()
                        .filter_map(|f| Some((f.limit.as_deref()?, f.max_size?)))
                }))
                .chain(transport_bounds.iter().map(|(name, value)| (*name, *value)))
                // docs/adr/0153, D7: the bounds of the blobs a value of the
                // machine's types may name, its variables' own and those of
                // every field they reach.
                .chain(
                    variables
                        .iter()
                        .filter_map(|v| v.blob.as_ref())
                        .chain(crate::forge::blob_ref::bounds_reached(
                            &model.imported_type_scope,
                        ))
                        .map(|blob| (blob.limit.as_str(), blob.max)),
                ),
        );
        let callees = model.imported_callees.clone();
        let state_calls = callees
            .iter()
            .filter_map(|callee| Some((callee, callee.value.as_ref()?)))
            .filter(|(_, value)| value.adapted())
            .flat_map(|(callee, value)| {
                state_code_combinations(value)
                    .into_iter()
                    .map(move |codes| StateCallName {
                        name: state_call_name(&callee.alias, &codes),
                        alias: callee.alias.clone(),
                        codes,
                    })
            })
            .collect();
        let payload_places = model
            .imported_event_schemas
            .values()
            .filter_map(|schema| {
                crate::forge::value_path::payload_place(model, &schema.name)
                    .map(|place| (schema.name.clone(), place))
            })
            .collect();
        let payload_schemas = model
            .imported_event_schemas
            .iter()
            .map(|(event, schema)| (event.clone(), schema.name.clone()))
            .collect();
        Some(Self {
            variables,
            type_scope: crate::forge::value_path::statechart_scope(model),
            payload_places,
            payload_schemas,
            record_paths,
            record_string_bounds,
            optional_record_values,
            callees,
            state_calls,
            limits,
            principal: model.principal.clone(),
            joins: crate::forge::types::JoinBuffers::default(),
        })
    }

    /// Each bound the statechart names (`sce:limit`) with the number the build
    /// resolved it to, by name ([`named_limits`]): what a generated machine declares a
    /// constant for and what `_x.limits.<name>` reads (docs/adr/0050).
    pub fn limits(&self) -> &[(String, BuildLimit)] {
        &self.limits
    }

    /// The call `alias` names in this scope, when it is of an algorithm whose slots
    /// are scalars, a record or a list.
    pub fn value_callee(&self, alias: &str) -> Option<&StaticCallee> {
        self.callees
            .iter()
            .find(|c| c.alias == alias && c.value.is_some())
    }

    /// The imported callee `expr` is, taken whole, a call of — when its slots are
    /// scalars, a record or a list ([`StaticCallee::value`]).
    pub fn whole_value_call(&self, expr: &str) -> Option<&StaticCallee> {
        let (whole, _) = crate::forge::expr::called_names(expr).ok()?;
        self.value_callee(&whole?)
    }

    /// Whether `callee` returns a record or a list: a value that is the right side of
    /// an assignment to a variable of its type and nothing else. An optional record
    /// is one too (docs/adr/0055, step 9): taken whole into an optional record
    /// variable; and so is a union (docs/adr/0092, section 6.1 item 7), taken whole
    /// into a union variable, and a map or a set (docs/adr/0108, D5), taken whole
    /// into a map variable.
    pub fn returns_state(callee: &StaticCallee) -> bool {
        callee.value.as_ref().is_some_and(|v| {
            matches!(
                v.ret,
                Some(
                    StaticSlot::Record(_)
                        | StaticSlot::OptionalRecord(_)
                        | StaticSlot::ScalarList(_)
                        | StaticSlot::RecordList(_)
                        | StaticSlot::Union(_)
                        | StaticSlot::Map(_)
                )
            )
        })
    }

    /// The alias of a callee that returns a record or a list when `expr` calls one
    /// anywhere but as its whole: such a value is held by an assignment and read from
    /// the variable, never an operand, an argument or a condition.
    pub fn state_returning_call_used_as_value(&self, expr: &str) -> Option<String> {
        let (_, others) = crate::forge::expr::called_names(expr).ok()?;
        others
            .into_iter()
            .find(|name| self.value_callee(name).is_some_and(Self::returns_state))
    }

    /// The call of an algorithm with state in a slot that `name` ([`state_call_name`])
    /// stands for.
    pub fn state_call(&self, name: &str) -> Option<&StateCallName> {
        self.state_calls.iter().find(|c| c.name == name)
    }

    /// Every call of an algorithm with state in a slot the document makes, each way of
    /// making one once ([`state_call_name`]).
    pub fn state_calls(&self) -> &[StateCallName] {
        &self.state_calls
    }

    /// The enum each slot of the call `name` holds — `name` the callee's alias, or the
    /// name a rewrite gave its call ([`state_call_name`]) — what
    /// [`crate::forge::static_enum`] holds an argument and the value of the call to.
    /// `None` for a name that is no call of an imported algorithm this scope reads.
    pub(crate) fn call_enums(&self, name: &str) -> Option<crate::forge::static_enum::CallEnums> {
        let alias = self
            .state_call(name)
            .map_or(name, |call| call.alias.as_str());
        if let Some(value) = self.value_callee(alias).and_then(|c| c.value.as_ref()) {
            // A slot of a value of an enum, or of an optional value of one
            // (docs/adr/0055), which an argument and the call are held to.
            let held = |slot: &StaticSlot| {
                slot.enum_alias()
                    .map(|alias| crate::forge::static_enum::EnumSlot {
                        alias: alias.to_string(),
                        optional: matches!(slot, StaticSlot::Optional(_)),
                    })
            };
            return Some(crate::forge::static_enum::CallEnums {
                callee: alias.to_string(),
                params: value.params.iter().map(held).collect(),
                ret: value.ret.as_ref().and_then(held),
            });
        }
        // A function of another kind whose slot holds a value of an enum the
        // statechart imports (docs/adr/0051): its slots are the statechart's own.
        let callee = self
            .callees
            .iter()
            .find(|c| c.alias == alias && !c.kind.is_algorithm())?;
        let held = |ty: &SceType| match ty {
            SceType::Enum(reference) => Some(crate::forge::static_enum::EnumSlot::present(
                reference.alias.clone(),
            )),
            _ => None,
        };
        let params: Vec<Option<crate::forge::static_enum::EnumSlot>> =
            callee.params.iter().map(held).collect();
        let ret = callee.ret.as_ref().and_then(held);
        (ret.is_some() || params.iter().any(Option::is_some)).then(|| {
            crate::forge::static_enum::CallEnums {
                callee: alias.to_string(),
                params,
                ret,
            }
        })
    }

    /// Whether the list, map or set variable `name`, lent to the slot `slot`,
    /// holds at most `taken`, the bound the parameter states of what it takes
    /// (docs/adr/0169, D2.4): the variable's own bound fits it, as a value's
    /// bound fits a place's. A slot of any other kind is held where its value
    /// is typed ([`crate::forge::types::FuncSig::bounds`]).
    fn state_arg_within(
        &self,
        slot: &StaticSlot,
        name: &str,
        taken: &crate::forge::value_type::Bound,
    ) -> Result<(), String> {
        use crate::forge::value_type::{bound_order, BoundOrder};
        let unit = match slot {
            StaticSlot::ScalarList(_) | StaticSlot::RecordList(_) | StaticSlot::TextList(_) => {
                "elements"
            }
            StaticSlot::Map(_) => "entries",
            StaticSlot::Record(_)
            | StaticSlot::OptionalRecord(_)
            | StaticSlot::Union(_)
            | StaticSlot::Scalar(_)
            | StaticSlot::Optional(_)
            | StaticSlot::Decimal(_)
            | StaticSlot::OptionalDecimal(_) => return Ok(()),
        };
        let held = self
            .variables
            .iter()
            .find(|v| v.id == name.trim())
            .and_then(|v| v.value_type.as_ref())
            .and_then(AlgorithmValueType::stated_outer_bound);
        match held {
            Some(held) if bound_order(held, taken, &|_| 1) == BoundOrder::Fits => Ok(()),
            Some(held) => Err(format!(
                "`{name}` holds at most {} {unit}, and the algorithm takes at most {}",
                held.upper(),
                taken.upper()
            )),
            None => Err(format!(
                "`{name}` states no bound, and the algorithm takes at most {} {unit}",
                taken.upper()
            )),
        }
    }

    /// How the argument `shape` of a call is held, when it is one the slot `slot` takes.
    fn classify_state_arg(
        &self,
        slot: &StaticSlot,
        shape: &crate::forge::expr::ArgShape,
        context: &StateContext<'_>,
    ) -> Result<char, String> {
        use crate::forge::expr::ArgShape;
        let variable = |name: &str| self.variables.iter().find(|v| v.id == name);
        match (slot, shape) {
            // An optional record takes `null`, an optional record variable of its
            // schema, and a record of its schema as a present value lifted
            // (docs/adr/0055, step 9): the three ways a record is held that are not
            // a record slot's own are an optional variable and the literal.
            (StaticSlot::OptionalRecord(_), ArgShape::Null) => Ok('n'),
            (StaticSlot::OptionalRecord(alias), shape) => {
                if let ArgShape::Name(name) = shape {
                    let held = variable(name)
                        .and_then(|v| v.value_type.as_ref())
                        .and_then(AlgorithmValueType::optional_elem)
                        .and_then(AlgorithmValueType::record_alias);
                    match held {
                        Some(held) if held == alias => return Ok('o'),
                        Some(held) => {
                            return Err(format!(
                                "`{name}` is an optional record of `{held}`, and the algorithm \
                                 takes an optional record of `{alias}`"
                            ))
                        }
                        None => {}
                    }
                }
                self.classify_state_arg(&StaticSlot::Record(alias.clone()), shape, context)
            }
            (StaticSlot::Record(alias), ArgShape::Name(name)) => {
                if let Some(var) = variable(name) {
                    return match var
                        .value_type
                        .as_ref()
                        .and_then(AlgorithmValueType::record_alias)
                    {
                        Some(held) if held == alias => Ok('v'),
                        Some(held) => Err(format!(
                            "`{name}` is a record of `{held}`, and the algorithm takes a record \
                             of `{alias}`"
                        )),
                        None => Err(format!("`{name}` is not a record variable")),
                    };
                }
                match context.loop_records.iter().find(|(item, _)| item == name) {
                    Some((_, held)) if held == alias => Ok('i'),
                    Some((_, held)) => Err(format!(
                        "`{name}` is a record of `{held}`, and the algorithm takes a record of \
                         `{alias}`"
                    )),
                    None => Err(format!(
                        "`{name}` is neither a record variable nor the item of a <foreach> over \
                         records"
                    )),
                }
            }
            (StaticSlot::Record(_), ArgShape::EventData) if context.payload_holds_text => Err(
                "the payload of the event holds text, which the Rust payload struct holds in \
                 the engine's own text type and an algorithm's record in the bounded text of \
                 its field, so the call would copy it across a conversion the payload's type \
                 does not prove fits: assign `_event.data` to a record variable, which holds \
                 the text in that bounded type, and hand the algorithm that"
                    .to_string(),
            ),
            (StaticSlot::Record(alias), ArgShape::EventData) => match &context.payload_alias {
                Some(held) if held == alias => Ok('p'),
                Some(held) => Err(format!(
                    "the payload of the event is a record of `{held}`, and the algorithm takes a \
                     record of `{alias}`"
                )),
                None => Err("the event this transition is on carries no schema, so \
                             `_event.data` is no record"
                    .to_string()),
            },
            (StaticSlot::ScalarList(elem), ArgShape::Name(name)) => {
                self.scalar_list_argument(elem, name).map(|()| 'v')
            }
            (StaticSlot::RecordList(alias), ArgShape::Name(name)) => {
                self.record_list_argument(alias, name).map(|()| 'v')
            }
            // A list of texts is lent where it stands, so its element is the
            // parameter's own: a text of exactly the bound the parameter states
            // (docs/adr/0223, D6).
            (StaticSlot::TextList(bound), ArgShape::Name(name)) => {
                self.text_list_argument(*bound, name).map(|()| 'v')
            }
            // A union is handed over by the name of the variable that holds it, of
            // the same union document (docs/adr/0092, section 6.1 item 7); the
            // present value of an optional one is put into a union variable first.
            (StaticSlot::Union(union), ArgShape::Name(name)) => {
                let written = variable(name).and_then(|v| v.value_type.as_ref());
                match written.and_then(AlgorithmValueType::union_alias) {
                    Some(held) if held == union.alias => Ok('v'),
                    Some(held) => Err(format!(
                        "`{name}` is a union of `{held}`, and the algorithm takes a union of \
                         `{}`",
                        union.alias
                    )),
                    None if written
                        .and_then(AlgorithmValueType::optional_elem)
                        .and_then(AlgorithmValueType::union_alias)
                        .is_some() =>
                    {
                        Err(format!(
                            "`{name}` may be absent, and the algorithm takes a union of `{}` \
                             that is present: put its present value into a variable of \
                             union:{} where a test proves it present, and hand the algorithm \
                             that",
                            union.alias, union.alias
                        ))
                    }
                    None => Err(format!("`{name}` is not a union variable")),
                }
            }
            // A map or a set is lent by the name of the variable that holds it
            // (docs/adr/0108, D5), whose entries are the slot's
            // ([`Self::map_argument`]).
            (StaticSlot::Map(slot), ArgShape::Name(name)) => {
                self.map_argument(slot, name).map(|()| 'v')
            }
            (StaticSlot::Map(_), _) => Err(
                "a map or a set is lent by the name of the variable that holds it, and not by \
                 an expression that computes one"
                    .to_string(),
            ),
            _ => Err(
                "a record, a union or a list is handed over by the name of the variable that \
                 holds it, or `_event.data` for the payload of a record event, and not by an \
                 expression that computes one"
                    .to_string(),
            ),
        }
    }

    /// `expr` with each call of an algorithm that takes a record or a list rewritten
    /// into the call the judge and the lowering read: the argument in a state slot is
    /// replaced by a placeholder ([`STATE_PLACEHOLDERS`]), checked to be the name of a
    /// variable of the right type, and the callee takes the name that says how the
    /// argument is held ([`state_call_name`]). An expression that calls no such
    /// algorithm is returned as it is.
    pub fn rewrite_state_calls(
        &self,
        expr: &str,
        context: &StateContext<'_>,
    ) -> Result<StateRewrite, StateCallRefusal> {
        let wanted = |name: &str| {
            self.value_callee(name)
                .and_then(|c| c.value.as_ref())
                .is_some_and(StaticValueSignature::adapted)
        };
        // A parse error is the judge's to report, in its own words.
        let Ok(sites) = crate::forge::expr::call_sites(expr, &wanted) else {
            return Ok(StateRewrite {
                text: expr.to_string(),
                ..StateRewrite::default()
            });
        };
        let mut rewrite = StateRewrite::default();
        let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        for site in sites {
            let callee = self
                .value_callee(&site.callee)
                .and_then(|c| c.value.as_ref())
                .expect("call_sites answers a callee `wanted` accepted");
            let refuse = |reason: String| StateCallRefusal {
                callee: site.callee.clone(),
                reason,
            };
            if site.args.len() != callee.params.len() {
                return Err(refuse(format!(
                    "it takes {} arguments, and the call gives {}",
                    callee.params.len(),
                    site.args.len()
                )));
            }
            // The bound each parameter states of what it takes (docs/adr/0169,
            // D2.4), which a list, a map or a set lent to it is held to.
            let taken = self
                .value_callee(&site.callee)
                .map(|c| c.param_bounds.as_slice())
                .unwrap_or_default();
            let mut codes = Vec::new();
            for (index, (slot, arg)) in callee.params.iter().zip(&site.args).enumerate() {
                if !slot.is_state() {
                    continue;
                }
                let code = self
                    .classify_state_arg(slot, &arg.shape, context)
                    .map_err(refuse)?;
                if let (Some(bound), crate::forge::expr::ArgShape::Name(name)) =
                    (taken.get(index).and_then(Option::as_ref), &arg.shape)
                {
                    self.state_arg_within(slot, name, bound).map_err(refuse)?;
                }
                let Some(placeholder) = STATE_PLACEHOLDERS.get(rewrite.args.len()) else {
                    return Err(refuse(format!(
                        "an expression hands at most {} records or lists to algorithms",
                        STATE_PLACEHOLDERS.len()
                    )));
                };
                edits.push((arg.span.clone(), (*placeholder).to_string()));
                rewrite.args.push(StateArg {
                    placeholder: (*placeholder).to_string(),
                    code,
                    written: expr[arg.span.clone()].trim().to_string(),
                    slot: slot.clone(),
                    callee: site.callee.clone(),
                });
                codes.push(code);
            }
            let name = state_call_name(&site.callee, &codes);
            edits.push((site.callee_span.clone(), name.clone()));
            rewrite.calls.push(name);
        }
        edits.sort_by_key(|edit| std::cmp::Reverse(edit.0.start));
        let mut text = expr.to_string();
        for (span, replacement) in edits {
            text.replace_range(span, &replacement);
        }
        rewrite.text = text;
        Ok(rewrite)
    }

    /// The `(owner, field)` of each string field of a record variable: the places a
    /// target that holds a string in a buffer of its own reads through it. `owner`
    /// is the path of the record the field is a member of — `<id>` for a record
    /// variable, and `<id>.value` for the present value of an optional record
    /// (docs/adr/0055, step 9) — so that `<owner>.<field>` is the path an expression
    /// reads it by.
    ///
    /// A field that may be absent is none of these: it is read as the optional value
    /// it is, and its text, once proven present, as `<owner>.<field>.value`.
    pub fn record_string_fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.record_string_bounds
            .iter()
            .filter(|(path, _)| !path.contains(INDEXED_ELEMENT))
            .filter(|(path, _)| {
                self.record_paths
                    .iter()
                    .any(|(held, ty)| held == path && *ty == InferredType::Str)
            })
            .filter_map(|(path, _)| path.rsplit_once('.'))
    }

    /// Whether the field at `path`, as [`Self::indexed_record_fields`] gives it, is a
    /// string: the one a target that holds a string in a buffer of its own reads
    /// through that buffer.
    pub fn indexed_field_is_string(&self, path: &str) -> bool {
        self.record_string_bounds
            .iter()
            .any(|(held, _)| held == path)
    }

    /// Each field of the element a list of records is indexed at, as the path it
    /// is typed by (`days[].dayOfMonth`) and the field's own id — what a target
    /// spells with the name it gives a record's field.
    pub fn indexed_record_fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.record_paths.iter().filter_map(|(path, _)| {
            path.split_once(INDEXED_ELEMENT)
                .map(|(_, field)| (path.as_str(), field))
        })
    }

    /// The name of the schema `_event.data` is a record of on a transition
    /// taken on the event `trigger`
    /// ([`crate::model::Transition::payload_event`]); `None` for an event that
    /// carries no schema.
    pub fn payload_schema(&self, trigger: &str) -> Option<&str> {
        self.payload_schemas.get(trigger).map(String::as_str)
    }

    /// What `_event.data` is where an expression stands: on a transition
    /// taken on the event `trigger`, the record of the schema that event
    /// carries ([`Self::payload_schema`]), whole, whatever its fields hold; and
    /// nothing in content no event is in scope of (`None`), or on a transition
    /// whose event carries no schema.
    ///
    /// The one answer every reader of a transition asks: the judge of its
    /// `cond` and of its content ([`crate::forge::static_datamodel::check`]),
    /// the check of a host action's arguments and the call rendered from them
    /// (`crate::forge::native_action`), each backend's lowering
    /// ([`crate::forge::static_lowering`]) and the document's formal model, so
    /// an expression one of them types is typed alike by the others.
    pub fn event_data(
        &self,
        trigger: Option<&str>,
    ) -> Vec<(String, crate::forge::value_path::Place)> {
        self.paths(trigger.and_then(|trigger| self.payload_schema(trigger)))
    }

    /// The names an expression may read a value through beside the
    /// statechart's variables: `_event.data`, a record of the schema named
    /// `payload`, when the expression sits on a transition whose event carries
    /// one. Every field, element and present value of it, at any depth, is
    /// typed by walking that record's type ([`TypeCtx::values`]), as a
    /// variable's is. A transition asks [`Self::event_data`], which names the
    /// schema by the transition's event; a reader that holds the schema's name
    /// with no event of the document's asks this.
    pub fn paths(&self, payload: Option<&str>) -> Vec<(String, crate::forge::value_path::Place)> {
        payload
            .and_then(|schema| self.payload_places.iter().find(|(name, _)| name == schema))
            .map(|(_, place)| {
                (
                    crate::forge::event_schema_check::EVENT_DATA_PATH.to_string(),
                    place.clone(),
                )
            })
            .into_iter()
            .collect()
    }

    /// The first list variable `expr` reads as a value — anywhere but as
    /// `len(…)`'s argument — or `None`. The one test every pass that judges a
    /// `sce-static` expression applies, so a list is refused alike in a
    /// guard, an assignment and a host action's argument.
    pub fn list_read_as_value(&self, expr: &str) -> Option<String> {
        crate::forge::expr::identifiers_read_as_values(expr)
            .ok()?
            .into_iter()
            .find(|name| {
                self.variables.iter().any(|v| {
                    v.id == *name
                        && v.value_type
                            .as_ref()
                            .and_then(AlgorithmValueType::list_elem)
                            .is_some()
                })
            })
    }

    /// The first map or set variable `expr` reads as a value — anywhere but as
    /// the first argument of `len(…)` or `has(…)`, or the map `m[k]` reads the
    /// value at a key of — or `None` (docs/adr/0108, D2 and D3). Two maps are
    /// not compared and a map is no operand, as a list is not
    /// ([`Self::list_read_as_value`]), so a map is refused alike wherever it is
    /// read as one.
    pub fn map_read_as_value(&self, expr: &str) -> Option<String> {
        crate::forge::expr::identifiers_read_as_values(expr)
            .ok()?
            .into_iter()
            .find(|name| self.map_variable(name).is_some())
    }

    /// The map or set variable `name` names, with its type, if it names one
    /// (docs/adr/0108): a variable whose type is a map or a set itself.
    pub fn map_variable(
        &self,
        name: &str,
    ) -> Option<(&crate::model::Variable, &AlgorithmValueType)> {
        self.variables.iter().find_map(|v| {
            let ty = v.value_type.as_ref()?;
            (v.id == name.trim() && ty.map_key().is_some()).then_some((v, ty))
        })
    }

    /// The place a statement writes through the map or set variable `target`
    /// starts at (docs/adr/0108, D12 rule 1): the variable, each step from it to
    /// the place written, and that place, typed. A step is `[key]`, the value at a
    /// key of a map, or `.field`, a field of a record a step reached; the place
    /// written may be the variable itself, of no step. `None` where `target` is
    /// no place that starts at a map or set variable, which a statement refuses as
    /// naming none; `Err` says which step reaches nothing a statement writes
    /// through: an index of a list (a list has no index step in a target, so a
    /// map held inside a list stays refused), a key of a set or of a value that
    /// is no map, a field of a value that is no record, or a field its record
    /// does not declare.
    pub fn map_place(&self, target: &str) -> Option<Result<MapPlace<'_>, String>> {
        use crate::forge::expr::WrittenStep;
        use crate::forge::value_type::ValueType;
        let (root, written) = crate::forge::expr::written_steps(target)?;
        let (variable, _) = self.map_variable(&root)?;
        let mut place = crate::forge::value_path::variable_place(variable)?;
        let mut reached = root;
        let mut steps = Vec::with_capacity(written.len());
        for step in written {
            match step {
                WrittenStep::Index(key) => {
                    let value = match &place.ty {
                        ValueType::Map { .. } => place.map_value(),
                        ValueType::Scalar(_)
                        | ValueType::Text { .. }
                        | ValueType::Regexp { .. }
                        | ValueType::Bytes { .. }
                        | ValueType::Optional { .. }
                        | ValueType::Record { .. }
                        | ValueType::Union { .. }
                        | ValueType::List { .. }
                        | ValueType::Set { .. }
                        | ValueType::Decimal(_)
                        | ValueType::Param { .. }
                        | ValueType::JsonObject(_)
                        | ValueType::Inductive { .. } => None,
                    };
                    let Some(value) = value else {
                        let why = match &place.ty {
                            ValueType::List { .. } => format!(
                                "`{reached}` is a list, which has no index step in a target: \
                                 a statement writes through the value at a key of a map and a \
                                 field of a record"
                            ),
                            ValueType::Set { .. } => format!(
                                "`{reached}` is a set, whose keys carry no value to write \
                                 through"
                            ),
                            other @ (ValueType::Scalar(_)
                            | ValueType::Text { .. }
                            | ValueType::Regexp { .. }
                            | ValueType::Bytes { .. }
                            | ValueType::Optional { .. }
                            | ValueType::Record { .. }
                            | ValueType::Union { .. }
                            | ValueType::Map { .. }
                            | ValueType::Decimal(_)
                            | ValueType::Param { .. }
                            | ValueType::JsonObject(_)
                            | ValueType::Inductive { .. }) => format!(
                                "`{reached}` is a value of `{other}`, which holds no entry at a \
                                 key"
                            ),
                        };
                        return Some(Err(why));
                    };
                    reached = format!("{reached}[{key}]");
                    steps.push(PlaceStep::Key {
                        key,
                        map: Box::new(place),
                    });
                    place = value;
                }
                WrittenStep::Field(name) => {
                    if !matches!(place.ty, ValueType::Record { .. }) {
                        return Some(Err(format!(
                            "`{reached}` is a value of `{}`, which has no field `{name}`",
                            place.ty
                        )));
                    }
                    let Some(field) = crate::forge::value_path::walk(
                        Some(&self.type_scope),
                        &place,
                        &[crate::forge::value_path::Step::Field(&name)],
                    ) else {
                        return Some(Err(format!(
                            "`{reached}` is a value of `{}`, whose schema declares no field \
                             `{name}`",
                            place.ty
                        )));
                    };
                    reached = format!("{reached}.{name}");
                    steps.push(PlaceStep::Field(name));
                    place = field;
                }
            }
        }
        Some(Ok(MapPlace {
            variable,
            steps,
            place,
        }))
    }

    /// Whether `name` is a variable the map slot `slot` takes: a map or a set
    /// variable whose key and value are the slot's own types, each bound by the
    /// same number, whatever bound the variable states. The slot is a view of
    /// the argument and states none (docs/adr/0108, D5), and it lends the
    /// variable's own storage, which holds each entry in its key's and its
    /// value's types (D6 item 4), so a key or a value of any other type is no
    /// map it can lend. `Err` says why not, as a refusal of the call words it.
    pub fn map_argument(&self, slot: &MapSlot, name: &str) -> Result<(), String> {
        let Some((_, held)) = self.map_variable(name) else {
            return Err(format!("`{name}` is not a map or a set variable"));
        };
        if same_entries(held, &slot.ty) {
            Ok(())
        } else {
            Err(format!(
                "`{name}` is of type {}, and the algorithm takes {}",
                held.as_attr(),
                slot.ty.as_attr()
            ))
        }
    }

    /// Whether `name` is a variable the slot of a list of the numbers or bools
    /// `elem` takes: a list variable of that element, whatever bound it states.
    /// The one rule both the call's judge and the bound of the view a target
    /// lends the list through are read from, as [`Self::record_list_argument`]
    /// is. `Err` says why not, as a refusal of the call words it.
    pub fn scalar_list_argument(&self, elem: &SceType, name: &str) -> Result<(), String> {
        let held = self
            .variables
            .iter()
            .find(|v| v.id == name)
            .and_then(|v| v.value_type.as_ref())
            .and_then(AlgorithmValueType::list_elem);
        match held {
            Some(AlgorithmValueType::Scalar(held)) if held == elem => Ok(()),
            Some(AlgorithmValueType::Record { .. }) => Err(format!(
                "`{name}` is a list of records, not of {}",
                elem.as_attr()
            )),
            Some(held) => Err(format!(
                "`{name}` is a list of {}, and the algorithm takes a list of {}",
                held.as_attr(),
                elem.as_attr()
            )),
            None => Err(format!("`{name}` is not a list variable")),
        }
    }

    /// Whether `name` is a variable the slot of a list of the records `alias`
    /// takes: a list variable of those records, whatever bound it states, among
    /// every variable of the scope, a value the deployment supplies with them
    /// (docs/adr/0109, D12), which is read as a list of the machine's own is. An
    /// input is never a list (docs/adr/0172, D1). The one rule both the call's
    /// judge and the storage a target copies a lent list into are read from, so
    /// the storage holds every list a call can lend. `Err` says why not, as a
    /// refusal of the call words it.
    pub fn record_list_argument(&self, alias: &str, name: &str) -> Result<(), String> {
        let held = self
            .variables
            .iter()
            .find(|v| v.id == name)
            .and_then(|v| v.value_type.as_ref())
            .and_then(AlgorithmValueType::list_elem);
        match held {
            Some(AlgorithmValueType::Record { alias: held }) if held == alias => Ok(()),
            Some(AlgorithmValueType::Record { alias: held }) => Err(format!(
                "`{name}` is a list of `{held}`, and the algorithm takes a list of `{alias}`"
            )),
            Some(_) => Err(format!("`{name}` is a list of numbers, not of records")),
            None => Err(format!("`{name}` is not a list variable")),
        }
    }

    /// Whether the variable `name` is a list a call may lend to a parameter that
    /// takes a list of texts of at most `bound` bytes each (docs/adr/0223, D6): a
    /// list of texts whose element states exactly that bound. The list is lent
    /// where it stands, its elements never copied into another bound, so the
    /// element is the parameter's own and not one that fits it.
    pub fn text_list_argument(&self, bound: u32, name: &str) -> Result<(), String> {
        let held = self
            .variables
            .iter()
            .find(|v| v.id == name)
            .and_then(|v| v.value_type.as_ref())
            .and_then(AlgorithmValueType::list_elem);
        match held {
            Some(AlgorithmValueType::Text { max: Some(held) }) if held.max == bound => Ok(()),
            Some(held) => Err(format!(
                "`{name}` is a list of {}, and the algorithm takes a list of string[{bound}], \
                 which a list of texts is lent to only by a list of the same element",
                held.as_attr()
            )),
            None => Err(format!("`{name}` is not a list variable")),
        }
    }

    /// The imported callee `expr` is, taken whole, a call of — and that returns a
    /// list a statechart may take into a list variable — or `None`.
    pub fn whole_list_call(&self, expr: &str) -> Option<&StaticCallee> {
        let (whole, _) = crate::forge::expr::called_names(expr).ok()?;
        let whole = whole?;
        self.callees
            .iter()
            .find(|c| c.alias == whole && c.list_return.is_some())
    }

    /// The imported algorithm `expr` is, taken whole, a call of, when it returns a
    /// text or a byte string ([`StaticCallee::returned_text`]): what an `<assign>`
    /// to a variable of its type takes whole (docs/adr/0184, D1), and no value
    /// anywhere else ([`Self::text_returning_call_used_as_value`]).
    pub fn whole_text_call(&self, expr: &str) -> Option<&StaticCallee> {
        let (whole, _) = crate::forge::expr::called_names(expr).ok()?;
        let whole = whole?;
        self.callees
            .iter()
            .find(|c| c.alias == whole && c.returned_text().is_some())
    }

    /// An imported algorithm that returns a text or a byte string when `expr`
    /// calls one anywhere but as its whole: an operand, an argument, a guard or an
    /// object read through, none of which takes the call whole into a variable
    /// that holds it (docs/adr/0184, D1), the rule a list returned is held to
    /// ([`Self::list_returning_call_used_as_value`]).
    pub fn text_returning_call_used_as_value(&self, expr: &str) -> Option<&StaticCallee> {
        let (_, others) = crate::forge::expr::called_names(expr).ok()?;
        others.into_iter().find_map(|name| {
            self.callees
                .iter()
                .find(|c| c.alias == name && c.returned_text().is_some())
        })
    }

    /// The imported algorithm no statechart calls that `expr` hands a list, a
    /// map or a set variable by its name, with why no statechart calls it
    /// ([`StaticCallee::host_only`]): a slot the statechart cannot fill, the
    /// order of a map among them where the statechart does not import the
    /// comparison the algorithm names it by (docs/adr/0207, D6), and a record
    /// a map holds whose document it does not import (docs/adr/0108, D6 item
    /// 4). The name is what a call that crossed would take whole, so it is the
    /// call that is refused, and the name is no value read where none is
    /// ([`Self::list_read_as_value`], [`Self::map_read_as_value`]). `None` for
    /// an expression that hands no such algorithm such a name, and for one
    /// that does not parse, which the judge refuses in its own words.
    pub fn state_handed_to_no_callee(&self, expr: &str) -> Option<(&StaticCallee, &str)> {
        use crate::forge::expr::ArgShape;
        let sites =
            crate::forge::expr::call_sites(expr, &|name| self.uncalled(name).is_some()).ok()?;
        sites
            .iter()
            .find(|site| {
                site.args.iter().any(|arg| match &arg.shape {
                    ArgShape::Name(name) => self.held_whole(name),
                    ArgShape::EventData | ArgShape::Null | ArgShape::Other => false,
                })
            })
            .and_then(|site| self.uncalled(&site.callee))
    }

    /// The imported algorithm `alias` names that no statechart calls, with why
    /// ([`StaticCallee::host_only`]).
    fn uncalled(&self, alias: &str) -> Option<(&StaticCallee, &str)> {
        self.callees
            .iter()
            .find(|callee| callee.alias == alias && callee.kind.is_algorithm())
            .and_then(|callee| callee.host_only.as_deref().map(|why| (callee, why)))
    }

    /// Whether `name` is a variable that is a list, a map or a set: one an
    /// expression names whole only where a call or an `<assign>` takes it.
    fn held_whole(&self, name: &str) -> bool {
        self.variables.iter().any(|variable| {
            variable.id == name
                && variable
                    .value_type
                    .as_ref()
                    .is_some_and(|ty| ty.list_elem().is_some() || ty.map_key().is_some())
        })
    }

    /// The imported callee `expr` is, taken whole, a call of that returns a list a
    /// statechart does not take — and why not, as [`StaticCallee::list_refusal`] words it.
    pub fn refused_list_call(&self, expr: &str) -> Option<(&StaticCallee, &str)> {
        let (whole, _) = crate::forge::expr::called_names(expr).ok()?;
        let whole = whole?;
        self.callees
            .iter()
            .find(|c| c.alias == whole)
            .and_then(|c| c.list_refusal.as_deref().map(|reason| (c, reason)))
    }

    /// The alias of a callee that returns a list when `expr` calls one anywhere
    /// but as its whole: a list a call returns is a value only as the right side
    /// of an assignment to a list variable, never an operand, an argument, a
    /// guard or an index's object — the rule a list variable is held to
    /// ([`Self::list_read_as_value`]).
    pub fn list_returning_call_used_as_value(&self, expr: &str) -> Option<String> {
        let (_, others) = crate::forge::expr::called_names(expr).ok()?;
        others.into_iter().find(|name| {
            self.callees
                .iter()
                .any(|c| &c.alias == name && c.list_return.is_some())
        })
    }

    /// The [`TypeCtx`] over this scope with `paths` ([`Self::paths`]) in it.
    pub fn ctx<'a>(
        &'a self,
        paths: &'a [(String, crate::forge::value_path::Place)],
        enums: &'a [StaticEnum],
    ) -> TypeCtx<'a> {
        let mut ctx = static_statechart(
            self.variables.iter(),
            paths,
            enums,
            &self.type_scope,
            &self.joins,
        );
        for (path, bound) in &self.record_string_bounds {
            ctx.insert_string_capacity(path.as_str(), *bound);
        }
        // The present value of an optional record is a closed record of the
        // schema's fields (`paths` types each as `<id>.value.<field>`), so a
        // member it does not declare is `expression/unknown-member`.
        for name in &self.optional_record_values {
            ctx.insert_record(name.as_str(), RecordShape::Closed);
        }
        // What `_x.limits.<name>` reads (`_x` is the system variable a session
        // reserves for what a platform adds): the bounds the statechart names.
        for (name, value) in &self.limits {
            ctx.limits.insert(name.as_str(), *value);
        }
        // What `_x.now_ms` reads (docs/adr/0172, D3): the instant the turn
        // opened at, a `uint64` on the machine's clock, which every expression
        // of the statechart reads and no statement writes. `_x` is a record
        // whose members are the platform's variables the document reads by
        // name.
        ctx.insert_record(
            crate::forge::principal::SYSTEM_VARIABLE,
            RecordShape::Closed,
        );
        ctx.insert_var(
            crate::forge::expr::TURN_INSTANT,
            InferredType::Int {
                signed: false,
                bits: 64,
            },
        );
        // What `_x.position` reads (docs/adr/0116, "Amendment of 2026-12-25",
        // item 9): the greatest position of the entries the session has taken
        // in, a `uint64` as every position is. A target whose machine is told
        // none refuses the document that reads it
        // (`crate::forge::static_lowering::refuse_position`).
        ctx.insert_var(
            crate::forge::expr::SESSION_POSITION,
            InferredType::Int {
                signed: false,
                bits: 64,
            },
        );
        // What `_x.principal` and `_x.quoted` read (docs/adr/0116, D3 and D4): an
        // optional record of the declared schema each, read as an optional record
        // variable is, beside the numbers `_x` holds by name (`_x.limits.<name>`
        // is a number by then).
        if let Some(place) = self
            .principal
            .as_deref()
            .and_then(crate::forge::principal::place)
        {
            ctx.insert_record(
                crate::forge::principal::SYSTEM_VARIABLE,
                RecordShape::Closed,
            );
            for (name, value) in [
                (
                    crate::forge::principal::PRINCIPAL,
                    crate::forge::principal::PRINCIPAL_VALUE,
                ),
                (
                    crate::forge::principal::QUOTED,
                    crate::forge::principal::QUOTED_VALUE,
                ),
            ] {
                ctx.insert_value(name, place.clone());
                ctx.insert_var(
                    name,
                    InferredType::Optional(crate::forge::types::OptionalElem::Record),
                );
                ctx.insert_record(value, RecordShape::Closed);
            }
        }
        // The names a record or a list handed to an algorithm takes in the expression
        // read instead of the author's ([`Self::rewrite_state_calls`]): the placeholders,
        // which stand for a value of the machine the call is lowered with, and each way
        // of calling an algorithm that takes one.
        for placeholder in STATE_PLACEHOLDERS {
            ctx.insert_var(placeholder, InferredType::Unknown);
        }
        for call in &self.state_calls {
            if let Some(sig) = self
                .callees
                .iter()
                .find(|c| c.alias == call.alias)
                .and_then(value_func_sig)
            {
                ctx.insert_func(call.name.as_str(), sig);
            }
        }
        for callee in &self.callees {
            // An algorithm that takes no record or list and returns a list of scalars
            // is called by its own alias, and the whole of the call is the right side
            // of an assignment. One with state or a value of an enum in a slot, or
            // that returns a record, is called through its adapter, by the name its
            // rewrite gives it ([`StaticValueSignature::adapted`]).
            if callee.value.as_ref().is_some_and(|v| !v.adapted()) {
                if let Some(sig) = value_func_sig(callee) {
                    ctx.insert_func(callee.alias.as_str(), into_destination(callee, sig));
                }
            }
            // docs/adr/0175, D11: an algorithm called by its own alias is called
            // as its C11 signature takes a call; one called through its adapter
            // is the adapter's to call.
            if callee.kind.is_algorithm() && !callee.value.as_ref().is_some_and(|v| v.adapted()) {
                ctx.algorithm_callees.insert(callee.alias.clone());
            }
            // A validator's check and a lookup whose miss is an error answer
            // something other than the value: the call is read as the callee says
            // ([`crate::forge::types::CallReading`]).
            if let Some(sig) = imported_callee_sig(
                &callee.params,
                callee.ret.as_ref(),
                callee.host_only.as_deref(),
                callee.may_fail,
            ) {
                ctx.insert_func(
                    callee.alias.as_str(),
                    into_destination(
                        callee,
                        FuncSig {
                            reading: callee.reading,
                            ret_bound: callee.ret_bound.map(u64::from),
                            bounds: callee.param_bounds.clone(),
                            regexps: callee.regexps.clone(),
                            ..sig
                        },
                    ),
                );
            }
            // A callee returning a list a statechart takes whole is typed by what
            // it takes and returns, so the one place it may stand —
            // the right side of an assignment to a list variable — is judged and
            // lowered as any call is. Anywhere else the judge refuses it
            // ([`Self::list_returning_call_used_as_value`]).
            if let Some(returned) = &callee.list_return {
                if let Some(elem) = crate::forge::types::ListElem::of(&returned.elem) {
                    ctx.insert_func(
                        callee.alias.as_str(),
                        FuncSig {
                            // Only an algorithm that declares `may-fail` is taken
                            // ([`StatelessSignature::list_return`]), so the call hands
                            // its caller a failure to receive.
                            may_fail: true,
                            // The list is written into a destination the call hands
                            // in where the backend's algorithm takes one
                            // (docs/adr/0082).
                            reading: crate::forge::types::CallReading::IntoDestination,
                            ..FuncSig::new(
                                returned
                                    .params
                                    .iter()
                                    .map(InferredType::from_sce_type)
                                    .collect(),
                                InferredType::List(elem),
                            )
                        },
                    );
                }
            }
        }
        // How each argument of a call of a function of another kind, and the value
        // it answers, cross between the machine and the function (docs/adr/0051): a
        // value of an enum through the functions the target declares for it, a text
        // as the target lends one.
        for callee in self.callees.iter().filter(|c| !c.kind.is_algorithm()) {
            let params: Vec<SlotCrossing<'a>> = callee
                .params
                .iter()
                .map(|ty| match ty {
                    SceType::Enum(reference) => {
                        enum_crossing_function(enums, &reference.alias, Crossing::ToDocument)
                            .map_or(SlotCrossing::AsIs, SlotCrossing::Enum)
                    }
                    SceType::String => SlotCrossing::Taken,
                    _ => SlotCrossing::AsIs,
                })
                .collect();
            let ret = match callee.ret.as_ref() {
                Some(SceType::Enum(reference)) => {
                    enum_crossing_function(enums, &reference.alias, Crossing::FromDocument)
                }
                _ => None,
            };
            if ret.is_some() || params.iter().any(|p| *p != SlotCrossing::AsIs) {
                ctx.crossings
                    .insert(callee.alias.as_str(), CallCrossing { params, ret });
            }
        }
        // ... and an algorithm's text parameter, which takes the view its
        // signature declares (`&str` in Rust) of the text the machine holds, lent as
        // a function of another kind is lent one: called by its alias, or through
        // its adapter by the name each rewrite of a call gives it, whose parameter
        // is the same view ([`crate::forge::payload_fields::algorithm_scalar_param_type`]).
        // A byte string parameter is lent the same way, as the `&[u8]` view of
        // the machine's byte string (docs/adr/0184, D2).
        //
        // ⚠ Until 2026-11-23 no algorithm's text was lent, and a Rust machine
        // handed its `SceString` where the algorithm takes `&str`: every call of an
        // algorithm with a text parameter generated a Rust machine that did not
        // compile, and `check` said nothing.
        let lent = |texts: Vec<bool>| CallCrossing {
            params: texts
                .into_iter()
                .map(|text| {
                    if text {
                        SlotCrossing::Lent
                    } else {
                        SlotCrossing::AsIs
                    }
                })
                .collect(),
            ret: None,
        };
        for callee in self.callees.iter().filter(|c| c.kind.is_algorithm()) {
            match callee.value.as_ref() {
                None => {
                    let texts: Vec<bool> = callee
                        .params
                        .iter()
                        .map(|ty| matches!(ty, SceType::String | SceType::Bytes))
                        .collect();
                    if texts.contains(&true) {
                        ctx.crossings.insert(callee.alias.as_str(), lent(texts));
                    }
                }
                Some(value) => {
                    let texts: Vec<bool> = value
                        .params
                        .iter()
                        .map(|slot| {
                            matches!(slot, StaticSlot::Scalar(SceType::String | SceType::Bytes))
                        })
                        .collect();
                    if !texts.contains(&true) {
                        continue;
                    }
                    if !value.adapted() {
                        ctx.crossings
                            .insert(callee.alias.as_str(), lent(texts.clone()));
                    }
                    for call in self.state_calls.iter().filter(|c| c.alias == callee.alias) {
                        ctx.crossings
                            .insert(call.name.as_str(), lent(texts.clone()));
                    }
                }
            }
        }
        // E12 D5: a machine receives the failures of what it runs — an
        // integer operation that overflows, a call of a callee that declares
        // `may-fail` — as `error.execution`, so every integer operation that
        // can fail is checked and such a call is admitted (SCE_FORGE.md
        // §3.4.1). An operation that cannot, every value it reads holding any
        // value of its declared type, is discharged where the document is
        // built and raises nothing (docs/adr/0133).
        ctx.receives_failures = true;
        ctx.proves_operations = true;
        ctx
    }
}

/// Which way [`enum_crossing_function`] crosses.
#[derive(Debug, Clone, Copy)]
enum Crossing {
    ToDocument,
    FromDocument,
}

/// The function a value of the enum `alias` crosses through, into the type its
/// document declares or back, as the target spells it ([`StaticEnum::to_document`]);
/// `None` where the target names none, since its machine holds the document's own
/// type, or the scope does not import the enum.
fn enum_crossing_function<'e>(
    enums: &'e [StaticEnum],
    alias: &str,
    crossing: Crossing,
) -> Option<&'e str> {
    let held = enums.iter().find(|e| e.alias == alias)?;
    let function = match crossing {
        Crossing::ToDocument => held.to_document.as_str(),
        Crossing::FromDocument => held.from_document.as_str(),
    };
    (!function.is_empty()).then_some(function)
}

/// TypeCtx for a statechart's expression under `datamodel="sce-static"`
/// (docs/SCE_ACCEPTED_SUBSET.md §2.15): every declared variable at its
/// `sce:type` — a `record:<alias>` one as a closed record — the names `paths`
/// holds values under, the imported enums, and `In(<state id>)`.
///
/// Every variable and every name of `paths` (the triggering event's
/// `_event.data` when its event carries a schema, [`StaticScope::paths`]) holds
/// a value of the one value type, and every member, element and present value
/// read through one is typed by walking that type in `scope`, at any depth
/// ([`TypeCtx::values`], docs/adr/0086 section 6.2). `paths` is owned by the
/// caller because a [`TypeCtx`] borrows its keys.
///
/// The scope is closed, as every forge kind's is: the model is defined so
/// that a document needs no script engine, so there is no host behind a
/// name nothing declares. `_event` is an open record for the reason the
/// procedure kind gives — its members beyond the typed payload are the
/// triggering event's, not this document's to judge.
fn static_statechart<'a>(
    variables: impl IntoIterator<Item = &'a crate::model::Variable>,
    paths: &'a [(String, crate::forge::value_path::Place)],
    enums: &'a [StaticEnum],
    scope: &'a crate::forge::value_type::TypeScope,
    joins: &'a crate::forge::types::JoinBuffers,
) -> TypeCtx<'a> {
    let mut ctx = TypeCtx::new();
    ctx.value_scope = Some(scope);
    // A statechart reads the text of a join in the statement that computes it
    // — a delay, an event name, an id, a request's source — so a part of the
    // machine's buffer for joins, taken for that one statement, is all it needs.
    ctx.join_buffers = Some(joins);
    // A text stands where a byte string is held, as the bytes of its UTF-8
    // (SCE_FORGE.md §3.4, "Typing convention"): a field of bytes written from
    // a text holds them.
    ctx.texts_stand_as_bytes = true;
    // A length is a `uint32` (SCE Accepted Subset §2.15), so arithmetic over
    // one is checked like any other integer operation.
    ctx.lengths_are_uint32 = true;
    for var in variables {
        let Some(value_type) = var.value_type.as_ref() else {
            ctx.insert_var(var.id.as_str(), InferredType::Unknown);
            continue;
        };
        if let Some(place) = crate::forge::value_path::variable_place(var) {
            ctx.insert_value(var.id.as_str(), place);
        }
        if value_type.record_alias().is_some() {
            // Its fields are read through its type, and they are the whole of
            // what it may be asked for — the rule an algorithm's record local
            // keeps.
            ctx.insert_record(var.id.as_str(), RecordShape::Closed);
            continue;
        }
        // A union is a declared name with no operand type of its own, as a
        // record is, and is read through its value: its tag, and a field of the
        // cases a test leaves (docs/adr/0092, section 6.1), as a payload's is.
        // An `optional<union:U>` is declared below, as the optional value it is.
        if matches!(
            value_type,
            crate::forge::model::AlgorithmValueType::Union { .. }
        ) {
            ctx.insert_var(var.id.as_str(), InferredType::Unknown);
            continue;
        }
        if let Some(elem) = value_type.list_elem() {
            // Typed as a list so `len(…)` measures it and `xs[i]` reads one
            // element, as a value of the element's own type; the static data
            // model's judge refuses it anywhere it would be read as a value.
            // A record element has no operand type — `xs[i]` alone is refused
            // ([`crate::forge::expr`]'s unnamed-record-element rule).
            if let Some(list_elem) = crate::forge::types::ListElem::of_list(elem) {
                ctx.insert_var(var.id.as_str(), InferredType::List(list_elem));
            }
            if let Some(scalar) = elem.scalar() {
                ctx.insert_array_elem(var.id.as_str(), InferredType::from_sce_type(scalar));
            }
            continue;
        }
        // An optional variable is the optional value it holds (docs/adr/0055).
        let ty = match value_type.optional_elem() {
            Some(elem) => InferredType::Optional(crate::forge::types::OptionalElem::of_value(elem)),
            None => InferredType::of_place(value_type).unwrap_or(InferredType::Unknown),
        };
        ctx.insert_var(var.id.as_str(), ty);
        // docs/adr/0172, D1a: an input that declares its range holds a value of
        // it alone, which its host cannot hand past it, and is read at it; so
        // does an open value, whose open checks its range and which nothing
        // writes after (docs/adr/0206, D1 and D3).
        if let Some(range) = var.input_range.or(var.open_range) {
            ctx.insert_input_range(var.id.as_str(), (range.min, range.max));
        }
        // The bound a string is held to is what a value that joins it is sized
        // from, on a target that stores a string in a buffer of its own.
        if let (InferredType::Str, Some(capacity)) = (ty, var.capacity()) {
            ctx.insert_string_capacity(var.id.as_str(), capacity as usize);
        }
    }
    for (path, place) in paths {
        ctx.insert_value(path.as_str(), place.clone());
    }
    for e in enums {
        ctx.insert_enum(
            e.alias.as_str(),
            EnumScope {
                variants: &e.variants,
                qualified_type: e.qualified_type.as_str(),
                source_name: e.source_name.as_str(),
                carrier: InferredType::from_sce_type(&e.carrier),
                to_number: e.to_number.as_str(),
                from_number: e.from_number.as_str(),
                // A statechart holds a closed enum only: an open one is refused
                // where a variable or a field declares it.
                open: false,
                names_roundings: e.names_roundings,
            },
        );
    }
    // `In(stateID)` is the one predicate every data model provides. Its
    // signature is declared here so the closed scope admits it; lowering it
    // is each backend's.
    ctx.insert_func(
        "In",
        FuncSig::new(vec![InferredType::Str], InferredType::Bool),
    );
    ctx.insert_record("_event", RecordShape::Open);
    // The `_event` system variable's `origin` is a URI the processor that delivered the
    // event accepts as a `<send>` target, a string in every data model: what a
    // document answers the sender at (`targetexpr="_event.origin"`), and, for an
    // instance of an open machine, the one address of that instance
    // (docs/adr/0113, D2). A lane that holds no origin refuses a document that
    // reads it, by its name.
    ctx.insert_var("_event.origin", InferredType::Str);
    // Its `invokeid` is the id of the request the event is (SCE_MESH.md section
    // 10.7), the RFC 4122 text of a wire id, or the id of the invocation it came
    // from: a string, which a document keeps to name later the request it
    // answers (`<send sce:answers>`, docs/adr/0240). A lane that holds no
    // invokeid refuses a document that reads it, by its name.
    ctx.insert_var("_event.invokeid", InferredType::Str);
    close_the_scope(&mut ctx);
    ctx
}

/// Empty context — no variables, no functions. Used for expressions that
/// have no access to named identifiers (e.g. default-value initializers
/// for internal fields that are pure literal constants).
pub fn empty() -> TypeCtx<'static> {
    TypeCtx::new()
}
