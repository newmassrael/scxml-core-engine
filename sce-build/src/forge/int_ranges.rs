// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Which integer operations of an algorithm body can fail — the analysis the
// integer arithmetic contract (E12) rests on.
//
// Under that contract an integer `+ - *` or unary `-` whose result leaves its
// type, a `/ %` by zero, a signed `MIN / -1`, and a value stored where its
// type cannot hold it — a local, a record field, the returned value or a
// call's argument of a narrower integer type — and a read `xs[i]` whose
// index is below 0 or not below the collection's length, are failures of the
// algorithm, not values: a wrapped result is a wrong answer delivered in
// silence, which is the one outcome the contract exists to end. So is a shift
// by a count below 0, which has no exact result. Bitwise operations, and a
// shift by any count at least 0, keep the declared width's two's-complement
// meaning and never fail: a shift is its exact result reduced to the width of
// what it shifts, a count at or past the width included.
//
// An algorithm that can reach such an operation must say so in its
// signature; one that cannot keeps an API that does not fail. Which is which
// is not left to a pattern the author has to match: this module proves it,
// by interval analysis over the body. Each integer value is tracked as the
// range it can hold — a parameter as its whole type, a local from its
// initialiser — and narrowed by the conditions that guard it (inside
// `while i < 8`, `i` is at most 7). Beside the ranges it keeps what the
// conditions and stores that reach each point prove of differences, `x - y <= c`
// for `x` and `y` each 0, a name or the length of a collection (a zone,
// docs/adr/0187, the amendment of 2026-12-07): `len(frame) > 1` holds
// `frame[1]` inside `frame` as `i < len(frame)` holds `frame[i]`, along the
// branch, past the early return and through the loop the condition guards, and
// a store to either side ends what it said. A loop is iterated until its ranges
// and bounds stop growing; a range still growing after a few rounds is widened
// to its whole type, which the guarding condition then narrows again, and a
// bound still growing is dropped. So the head of a loop climbs a chain of
// bounded height (each range widened once, each bound held or dropped, every
// join keeping only what both sides hold), and every iteration ends. A loop met
// in a round of the loop around it is not iterated anew from its entry each
// time: it keeps the head it reached the round before and goes on from there
// (the recursive iteration strategy, Bourdoncle 1993), so it costs no round
// where its entry is inside that head and otherwise the rounds that raise it,
// whose number over all of them that height bounds, an entry that raises it
// counted among them; the work of a nest of loops is a polynomial of its depth,
// not a power with the depth as exponent. What such a loop does not write keeps
// at its head what it held at its entry (its frame), and the loop is solved
// whole once, on the reporting pass of the loop around it. What remains is an
// over-approximation: every hazard it reports is an operation the analysis
// could not prove safe, and every one it does not report is proven safe. In a
// body that declares `may-fail` the operations it proves are written as they
// are in one that declares none, and only the others are checked
// (`body_proofs`).
//
// It judges each expression against the same typed tree the emitters lower
// (`expr::judged` over the algorithm's own scope, landed in the place the
// value is stored in), so the width an operation is judged at is the width it
// is emitted at.
//
// The length of each buffer the body appends to is one more term of the zone.
// An append grows it by what it appends, between the least and the most that
// can be (one element of a list, one byte, a literal's bytes, a name's bytes
// as the facts bound its length, and for a call appended whole at most the
// bound its callee's return states, docs/adr/0210, D4), so a guard on the
// length (`while len(out) < 8`), or on a counter the appends move with
// (`taken < 7`, `len(out) - taken` held by the zone), bounds what the buffer
// reaches. A `<sce:foreach>` makes at
// most as many rounds as its source holds elements, by the facts or its
// declared bound, and each round adds at most its share, the most one round
// can add over every path through the body: a counter of rounds that moves by
// one share a round keeps the buffer's length below it, and is held to the
// shares of the rounds before the current one (eight words of four bytes each
// reach 32). An algorithm that returns
// a byte string or a list and does not declare `may-fail` answers the value
// it built and nothing else, so each of its appends is proven within its
// buffer's capacity or the algorithm is refused at it
// ([`appends_are_proven`]); so is each append to a list of a body that
// declares no `may-fail`, whatever it returns ([`list_appends_are_proven`]),
// a list's bound being part of its type. A loop's `max-iter`
// bounds no append: it is a build-time fold's budget, and a backend runs the
// loop as long as its condition holds.
//
// A text put whole in a local holds at most the bound of the local's type past
// the store (docs/adr/0192, the amendment of 2026-12-26), which is what every
// read of the local's length after it is judged by. So the store is judged
// too: the bounds of what the value reads and the facts that reach it prove the
// value within the bound, or the body checks it when it runs, or, declaring no
// failure, is refused at it ([`stores_within_bounds`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::ops::Range;
use std::rc::Rc;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::expr::decimal::{self, DecimalOp};
use crate::forge::expr::{
    is_string_concatenation, judged, BinOp, Expected, ExprKind, TypedExpr, UnaryOp,
};
use crate::forge::model::{AlgorithmStmt, AlgorithmValueType};
use crate::forge::narrowing::{
    after_algorithm_statement, loop_entry, proves_written, Chain, Facts,
};
use crate::forge::ring_ops::{self, RingOp};
use crate::forge::static_enum::present_value_path;
use crate::forge::text_bound::{present_bound, TextBound};
use crate::forge::types::{InferredType, OptionalElem, ShiftCount, ShiftCounts, TypeCtx};
use crate::forge::value_type::DecimalType;

/// Why an operation can fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HazardKind {
    /// `+ - *` or unary `-` whose result can leave its type.
    Overflow,
    /// `/ %` whose divisor can be zero.
    DivideByZero,
    /// A signed `/ %` that can divide its type's minimum by `-1`, whose
    /// quotient its type cannot hold.
    MinDividedByMinusOne,
    /// A value stored in a place whose integer type cannot hold every value
    /// it can take — the place's type is the hazard's `ty`.
    DoesNotFit,
    /// An index that can fall outside its collection: below 0, or not below
    /// the collection's length — the index's type is the hazard's `ty`.
    IndexOutOfRange,
    /// A shift whose count can be below 0, where it has no exact result and
    /// fails `out-of-range` (SCE_FORGE.md §3.4.1, "The width of a shift") —
    /// the count's type is the hazard's `ty`.
    NegativeShiftCount,
    /// An integer appended to a text buffer that can name a code point that is
    /// no Unicode scalar value, a surrogate or one past U+10FFFF, which has no
    /// UTF-8 encoding and fails `out-of-range` (docs/adr/0184, D3) — the
    /// value's type is the hazard's `ty`.
    NotAScalarValue,
    /// A real made a decimal that can be a NaN or an infinity, which no decimal
    /// is, and fails `precondition` (docs/adr/0162, D7): the decimal's type is
    /// the hazard's `ty`.
    NotFinite,
}

/// What the analysis proves of one operation of the integer arithmetic
/// contract (SCE_FORGE.md §3.4.1), each the proof of one rewrite a body that
/// receives failures makes of it in `crate::forge::expr`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Proof {
    /// An integer `+ - * / %` or unary `-` whose result lies in its type,
    /// whose divisor is not 0 and does not divide the minimum by -1.
    Arithmetic,
    /// An index read at least 0 and below its collection's length.
    Index,
    /// An integer value that the place it is stored in, a local, a returned
    /// value or a call's argument, holds: one whose type holds `lo` to `hi`.
    /// The place is part of the proof, so a value proven to fit one place is
    /// never taken as fitting a narrower one the same text is stored in. Of a
    /// decimal the two are coefficients at the scale `scale` of the place
    /// (docs/adr/0162, D5), which an integer's place has none of.
    Fits { lo: i128, hi: i128, scale: u8 },
}

impl Proof {
    /// That a value fits a place of type `place`, `None` for a place of a type
    /// that is neither an integer's nor a decimal's.
    pub(crate) fn fits_in(place: InferredType) -> Option<Self> {
        type_range(place).map(|slot| Self::Fits {
            lo: slot.lo,
            hi: slot.hi,
            scale: scale_of(place),
        })
    }
}

/// Where the reporting pass proved an operation ([`Analysis::safe_at`]):
/// what it proved, the expression it is written in, trimmed, and the start
/// and end of the operation in it.
type ProvenAt = (Proof, String, usize, usize);

/// What the analysis proved of the operations of an algorithm's body, by the
/// expression each is written in, trimmed: the text the expression pipeline
/// lowers, where it finds each operation again at the range the parser placed
/// it at ([`crate::forge::types::TypeCtx::proven_in_body`]).
pub type ProvenInBody = BTreeMap<String, ProvenOperations>;

/// One operation the analysis could not prove safe.
#[derive(Debug, Clone)]
pub struct IntHazard {
    /// The expression it sits in, as written.
    pub expr: String,
    /// Where in `expr` the operation is written, when the parser knows.
    pub span: Option<Range<usize>>,
    /// The attribute `expr` was read from, so a refusal lands on the
    /// operation's own row and column.
    pub spelling: Option<AttributeSpelling>,
    pub kind: HazardKind,
    /// The type the operation computes in; for [`HazardKind::DoesNotFit`],
    /// the type of the place the value is stored in, and for
    /// [`HazardKind::IndexOutOfRange`] and [`HazardKind::NegativeShiftCount`]
    /// the type of the index or the count.
    pub ty: InferredType,
}

impl IntHazard {
    /// The proof this hazard denies the operation it is reported at
    /// ([`ProvenOperations`]): `None` for a kind no emitter discharges by a
    /// proof, a shift's count (which [`ShiftCounts`] holds instead) and a code
    /// point appended to a text buffer.
    fn refutes(&self) -> Option<Proof> {
        match self.kind {
            HazardKind::Overflow
            | HazardKind::DivideByZero
            | HazardKind::MinDividedByMinusOne
            | HazardKind::NotFinite => Some(Proof::Arithmetic),
            HazardKind::IndexOutOfRange => Some(Proof::Index),
            HazardKind::DoesNotFit => Proof::fits_in(self.ty),
            HazardKind::NegativeShiftCount | HazardKind::NotAScalarValue => None,
        }
    }
}

/// One append the analysis could not prove keeps its buffer within the
/// capacity the buffer's type states (SCE_FORGE.md §4.12).
#[derive(Debug, Clone)]
pub(crate) struct UnprovenAppend {
    /// The appended expression, as written.
    pub expr: String,
    /// The attribute `expr` was read from, so a refusal lands on it.
    pub spelling: Option<AttributeSpelling>,
    /// The buffer appended to.
    pub(crate) buffer: String,
    /// What the buffer holds: bytes, or elements of a list.
    pub unit: &'static str,
    /// Whether the buffer is a list, whose every append a body that declares
    /// no `may-fail` proves within its bound ([`list_appends_are_proven`]).
    pub list: bool,
    /// The most the buffer holds, `None` where its bound is no number the
    /// build knows (a generic document's `$N`).
    pub capacity: Option<i128>,
    /// The most the analysis proved the buffer holds once the append is
    /// made, `None` where it proved no bound.
    pub(crate) reached: Option<i128>,
}

/// A place that holds a text, or an optional text or byte string, whole
/// ([`AlgorithmValueType::whole_value_bound`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WholeValue {
    /// A local, by its name: written by its `init` and by each
    /// `<sce:assign>` to it.
    Local(String),
    /// The optional value the algorithm returns.
    Returned,
}

/// One value the analysis could not prove within the bound of the place it is
/// stored in whole (SCE_FORGE.md §3.4.1).
#[derive(Debug, Clone)]
pub(crate) struct UnprovenStore {
    /// The value, as written.
    pub expr: String,
    /// The attribute `expr` was read from, so a refusal lands on it.
    pub spelling: Option<AttributeSpelling>,
    /// The place it is stored in.
    pub(crate) place: WholeValue,
    /// The most bytes the place holds, `None` where its bound is no number
    /// the build knows (a generic document's `$N`).
    pub bound: Option<i128>,
    /// The most bytes the analysis proved the value holds, or why it proved
    /// no bound.
    pub holds: TextBound,
}

/// The values the analysis proved within the bound of the local they are
/// stored in, at every point the body stores them there: each by the local's
/// name and the value as written, trimmed. Every other value stored in such a
/// local is held to its bound when the body runs, in one that declares
/// `may-fail`, and is refused in one that does not ([`stores_within_bounds`]).
pub type HeldStores = BTreeSet<(String, String)>;

/// What the analysis found in a body: every operation it could not prove
/// safe, every append it could not prove within its buffer's capacity, every
/// value it could not prove within the bound of the place it is stored in
/// whole, what it proved of each shift's count, and each operation and each
/// store it proved.
#[derive(Debug)]
pub(crate) struct Judgement {
    pub(crate) hazards: Vec<IntHazard>,
    pub(crate) appends: Vec<UnprovenAppend>,
    pub(crate) stores: Vec<UnprovenStore>,
    pub(crate) held: HeldStores,
    pub shifts: ShiftCounts,
    pub(crate) proven: ProvenInBody,
    /// How many statements the analysis judged, each pass over each counted.
    #[cfg(test)]
    pub steps: u64,
}

/// Whether an algorithm that declares `may_fail` or not, and returns
/// `returned`, has every append of its body proven within its buffer's
/// capacity, or is refused (`algorithm/append-past-capacity`): one that
/// returns a buffer, a byte string or a list
/// ([`AlgorithmValueType::is_append_buffer`]), and does not declare
/// `may-fail`. Such an algorithm answers the value it built and nothing else
/// (SCE_FORGE.md §4.12), so where a backend bounds its buffers (Rust, C11, C++) it
/// is written with no failure to hand on, and its callers call it so. The one
/// answer the analysis, the generator and every caller read.
pub fn appends_are_proven(may_fail: bool, returned: Option<&AlgorithmValueType>) -> bool {
    !may_fail && returned.is_some_and(AlgorithmValueType::is_append_buffer)
}

/// Whether every append to a `list<T>` of a body, the output and each working
/// list alike, is proven within the list's bound, or the algorithm is refused
/// (`algorithm/append-past-capacity`): a body that declares no `may-fail`,
/// whatever it returns, which has no failure to hand its caller. The bound is
/// part of the list's type (SCE_FORGE.md §4.12), so where this is false, in a
/// `may-fail` body, every backend checks each append against it when it runs
/// and fails `capacity-exceeded` at the same append: the bounded backends
/// (Rust, C11, C++) by the list they hold, the backends whose lists grow by the
/// check their append is written with. The one answer the analysis and every
/// backend's append of a list read.
pub fn list_appends_are_proven(may_fail: bool) -> bool {
    !may_fail
}

/// The bound of the optional text or byte string an algorithm that returns
/// `returned` answers, which every caller reads its value at
/// ([`crate::forge::types::FuncSig::ret_bound`]) and no backend holds it to:
/// each value it returns is proven within it, or the algorithm is refused
/// ([`stores_within_bounds`]). `None` for every other return. A plain text is
/// written into its caller's storage by the return itself, which answers a
/// failure for one past the bound (docs/adr/0184, D1).
fn returned_optional_bound(
    returned: Option<&AlgorithmValueType>,
) -> Option<&crate::forge::value_type::Bound> {
    returned
        .filter(|ty| ty.optional_elem().is_some())
        .and_then(AlgorithmValueType::whole_value_bound)
}

/// The number of `bound`, `None` for one of a generic document's parameters,
/// which has none before its instance.
fn number_of(bound: &crate::forge::value_type::Bound) -> Option<i128> {
    bound.expr.is_none().then(|| i128::from(bound.max))
}

/// The most each name of the body `ctx` types is stated to hold
/// ([`TypeCtx::stated_lengths`]), by the path its length is read at: the name
/// itself, and for an optional value the path of its present value. An element
/// of a list, read at an index, has no name a length is known of.
fn stated_lengths(ctx: &TypeCtx<'_>) -> BTreeMap<String, i128> {
    ctx.stated_lengths
        .iter()
        .filter(|(name, _)| !name.ends_with(crate::forge::value_path::ELEMENT))
        .map(|(name, bound)| {
            let read_at = match ctx.lookup_var(name) {
                InferredType::Optional(_) => present_value_path(name),
                _ => name.to_string(),
            };
            (read_at, i128::from(bound.max))
        })
        .collect()
}

/// Every operation of `body` that can fail, given `params` (name and type),
/// `ret` (the declared return type) and `ctx`, the scope the algorithm's
/// expressions are typed in.
///
/// `None` when an expression of `body` is one the typed pipeline refuses: the
/// body is then not judged. That expression has a refusal of its own, raised
/// where it is lowered, and a guard the analysis cannot read would otherwise
/// have it report an operation the guard bounds — naming the wrong failure
/// (a misspelt bound read as an overflow).
pub fn hazards(
    params: &[(String, AlgorithmValueType)],
    ret: Option<&AlgorithmValueType>,
    body: &[AlgorithmStmt],
    ctx: &TypeCtx<'_>,
    arrays: &BTreeMap<String, i128>,
) -> Option<Vec<IntHazard>> {
    judge(params, ret, body, ctx, arrays).map(|judgement| judgement.hazards)
}

/// The analysis of `body` whole, as [`hazards`] runs it: the hazards it
/// found and what it proved of each shift's count ([`ShiftCounts`]). `None`
/// where [`hazards`] is.
pub(crate) fn judge(
    params: &[(String, AlgorithmValueType)],
    ret: Option<&AlgorithmValueType>,
    body: &[AlgorithmStmt],
    ctx: &TypeCtx<'_>,
    arrays: &BTreeMap<String, i128>,
) -> Option<Judgement> {
    let mut analysis = Analysis {
        ctx,
        ret: ret.and_then(held_type),
        returns_by_name: matches!(
            ret,
            Some(AlgorithmValueType::Record { .. } | AlgorithmValueType::Union { .. })
        ),
        arrays: arrays.clone(),
        stated_lengths: stated_lengths(ctx),
        returned: returned_optional_bound(ret).map(number_of),
        found: Vec::new(),
        safe: BTreeSet::new(),
        shifts: ShiftCounts::new(),
        recording: true,
        untyped: std::cell::Cell::new(false),
        proven: Facts::none(),
        capacities: BTreeMap::new(),
        appends: Vec::new(),
        locals: BTreeMap::new(),
        stores: Vec::new(),
        held: BTreeSet::new(),
        walks: 0,
        #[cfg(test)]
        steps: 0,
        iteration: Iteration::default(),
    };
    let mut env = Env::default();
    for (name, ty) in params {
        if let Some(range) = scalar_range(ty) {
            env.vars.insert(name.clone(), range);
        }
    }
    // Every name a length can be taken of — a text, a `bytes` or a
    // `list<T>` parameter or buffer — holds at least 0 elements from the
    // start, so a bound a loop moves (an append, a counter) is related to it
    // at the loop's head. A build-time array's length is its declared one
    // instead. A parameter that states the bound of what it takes, and a text
    // local, holds at most that bound (docs/adr/0192, D3).
    for (name, ty) in &ctx.vars {
        if is_sequence(ty) {
            env.admit(&Term::Len((*name).into()));
        }
    }
    for (name, max) in &analysis.stated_lengths {
        env.constrain(&Term::Len(name.as_str().into()), &Term::Zero, *max);
    }
    analysis.block(body, &mut env);
    let proven = operations_by_expression(&analysis.safe, &analysis.found);
    let mut held = analysis.held;
    held.retain(|(local, value)| {
        !analysis.stores.iter().any(|store| {
            matches!(&store.place, WholeValue::Local(name) if name == local)
                && store.expr.trim() == value
        })
    });
    (!analysis.untyped.get()).then_some(Judgement {
        hazards: analysis.found,
        appends: analysis.appends,
        stores: analysis.stores,
        held,
        shifts: analysis.shifts,
        proven,
        #[cfg(test)]
        steps: analysis.steps,
    })
}

/// A closed integer range. Every width SCE declares fits in `i128`, and so
/// does the product of two of its values but for two `uint64` ones, whose
/// corners [`arith`] holds at `i128`'s bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Interval {
    lo: i128,
    hi: i128,
}

impl Interval {
    fn point(v: i128) -> Self {
        Self { lo: v, hi: v }
    }

    fn join(self, other: Self) -> Self {
        Self {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
        }
    }

    fn contains(self, v: i128) -> bool {
        self.lo <= v && v <= self.hi
    }

    fn within(self, outer: Self) -> bool {
        outer.lo <= self.lo && self.hi <= outer.hi
    }

    /// `self` limited to `outer` — the values an operation that did not fail
    /// can have produced.
    fn clamp(self, outer: Self) -> Self {
        Self {
            lo: self.lo.max(outer.lo),
            hi: self.hi.min(outer.hi),
        }
    }
}

/// Whether every value of `value` is a Unicode scalar value, a code point
/// that is no surrogate (U+D800..U+DFFF) and not past U+10FFFF: what UTF-8
/// encodes (The Unicode Standard, chapter 3, D76), and so what an append to a
/// text buffer takes (docs/adr/0184, D3).
fn is_scalar_value_range(value: Interval) -> bool {
    value.within(Interval { lo: 0, hi: 0xD7FF })
        || value.within(Interval {
            lo: 0xE000,
            hi: 0x10_FFFF,
        })
}

/// Whether `node` is an integer literal as written — a number, negated or
/// not. Its range is the literal check's to judge, not the store's.
fn is_integer_literal(node: &TypedExpr) -> bool {
    match &node.kind {
        ExprKind::NumberLit(_) => true,
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Pos,
            operand,
        } => matches!(operand.kind, ExprKind::NumberLit(_)),
        _ => false,
    }
}

/// Whether a value of `ty` is a sequence `len` counts the elements of and an
/// index reads inside: a text, a byte string or a list, or a buffer of one.
fn is_sequence(ty: &InferredType) -> bool {
    matches!(
        ty,
        InferredType::Str
            | InferredType::Bytes
            | InferredType::BytesBuffer
            | InferredType::TextBuffer
            | InferredType::List(_)
            | InferredType::ListBuffer(_)
    )
}

/// The values an integer type holds, and of a decimal type the coefficients of
/// its values, the numbers at its scale (docs/adr/0162, D5); `None` for any other
/// type. Every range of a decimal here is of coefficients at the scale of the
/// type of the node or of the place it is the range of.
fn type_range(ty: InferredType) -> Option<Interval> {
    if let Some(decimal) = decimal_of(ty) {
        let most = i128::try_from(decimal.largest_coefficient()).ok()?;
        return Some(Interval {
            lo: -most,
            hi: most,
        });
    }
    ty.int_bounds().map(|(lo, hi)| Interval { lo, hi })
}

/// The decimal type `ty` is, of a value that is present.
fn decimal_of(ty: InferredType) -> Option<DecimalType> {
    match ty.strip_quantity() {
        InferredType::Decimal(decimal) => Some(decimal),
        _ => None,
    }
}

/// The scale the range of a value of `ty` is at: a decimal's own, and 0 for an
/// integer.
fn scale_of(ty: InferredType) -> u8 {
    decimal_of(ty).map_or(0, DecimalType::scale)
}

/// The numbers `range` holds at the scale `from`, as whole numbers at the scale
/// `to`, each end moved outward where the change drops digits, so nothing is
/// left out; `None` where an end is past what an `i128` holds.
fn rescaled(range: Interval, from: u32, to: u32) -> Option<Interval> {
    if to >= from {
        let raise = 10i128.checked_pow(to - from)?;
        return Some(Interval {
            lo: range.lo.checked_mul(raise)?,
            hi: range.hi.checked_mul(raise)?,
        });
    }
    // Past the digits of an `i128` every number is below one unit.
    let drop = 10i128.checked_pow(from - to).unwrap_or(i128::MAX);
    let floor = |v: i128| v.div_euclid(drop);
    Some(Interval {
        lo: floor(range.lo),
        hi: floor(range.hi) + i128::from(range.hi.rem_euclid(drop) != 0),
    })
}

/// The range `value` of a value of type `from` where a value of type `to` is: at
/// its scale where one of the two is a decimal, and itself where neither is.
fn landed(value: Interval, from: InferredType, to: InferredType) -> Option<Interval> {
    if decimal_of(from).is_none() && decimal_of(to).is_none() {
        return Some(value);
    }
    rescaled(value, u32::from(scale_of(from)), u32::from(scale_of(to)))
}

/// The type a value stored in a place declared `ty` is held to: one value's,
/// and an optional decimal's, whose present value is held to the decimal's type
/// ([`Analysis::fits`]).
fn held_type(ty: &AlgorithmValueType) -> Option<InferredType> {
    let optional = ty
        .optional_elem()
        .filter(|elem| elem.decimal().is_some())
        .map(|elem| InferredType::Optional(OptionalElem::of_value(elem)));
    optional.or_else(|| InferredType::of_place(ty))
}

fn scalar_range(ty: &AlgorithmValueType) -> Option<Interval> {
    InferredType::of_place(ty).and_then(type_range)
}

/// A value the analysis relates others to: `0`, a tracked name, or the length
/// of a collection (`len(xs)`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Term {
    Zero,
    Name(Rc<str>),
    Len(Rc<str>),
}

/// What is proven of differences: `x - y <= c` for some pairs of terms, a
/// difference-bound matrix (Dill, "Timing Assumptions and Verification of
/// Finite-State Concurrent Systems", 1989), kept closed by what writes it: every
/// bound a sum of two others implies is held.
///
/// One matrix, a row and a column for each term, since the facts of a long body
/// relate most pairs of its terms and a state is copied at every branch and
/// every round: a pair is found by the places of its two terms, and a copy is a
/// copy of numbers.
#[derive(Debug, Clone, Default)]
struct Zone {
    /// The terms the matrix has a row and a column for, in order. A term none
    /// of whose bounds is held is one the zone says nothing of.
    terms: Vec<Term>,
    /// By rows: the bound of `terms[x] - terms[y]` at `x * terms.len() + y`,
    /// [`UNBOUNDED`] where none is held and on the diagonal.
    bounds: Vec<i128>,
}

/// The bound of a pair no bound is held of: no sum of two bounds is below it.
const UNBOUNDED: i128 = i128::MAX;

/// `a + b`, unbounded where either is.
fn through(a: i128, b: i128) -> i128 {
    if a == UNBOUNDED || b == UNBOUNDED {
        UNBOUNDED
    } else {
        a.saturating_add(b)
    }
}

impl Zone {
    /// The place of `term`, where the matrix has one for it.
    fn place(&self, term: &Term) -> Option<usize> {
        self.terms.binary_search(term).ok()
    }

    /// The place of `term`, given one where it had none.
    fn enter(&mut self, term: &Term) -> usize {
        match self.terms.binary_search(term) {
            Ok(at) => at,
            Err(at) => {
                let old = self.terms.len();
                let mut bounds = Vec::with_capacity((old + 1) * (old + 1));
                for x in 0..old {
                    if x == at {
                        bounds.resize(bounds.len() + old + 1, UNBOUNDED);
                    }
                    let row = &self.bounds[x * old..(x + 1) * old];
                    bounds.extend_from_slice(&row[..at]);
                    bounds.push(UNBOUNDED);
                    bounds.extend_from_slice(&row[at..]);
                }
                bounds.resize((old + 1) * (old + 1), UNBOUNDED);
                self.bounds = bounds;
                self.terms.insert(at, term.clone());
                at
            }
        }
    }

    /// The bound held of `a - b`.
    fn bound(&self, a: &Term, b: &Term) -> Option<i128> {
        let held = self.at(self.place(a)?, self.place(b)?);
        (held != UNBOUNDED).then_some(held)
    }

    /// The bound of the terms at two places, [`UNBOUNDED`] where none is held.
    fn at(&self, x: usize, y: usize) -> i128 {
        self.bounds[x * self.terms.len() + y]
    }

    fn set(&mut self, x: usize, y: usize, bound: i128) {
        let terms = self.terms.len();
        self.bounds[x * terms + y] = bound;
    }

    /// Whether any bound names `term`.
    fn mentions(&self, term: &Term) -> bool {
        self.place(term).is_some_and(|at| self.names(at))
    }

    /// Whether any bound names the term at `at`.
    fn names(&self, at: usize) -> bool {
        (0..self.terms.len())
            .any(|other| self.at(at, other) != UNBOUNDED || self.at(other, at) != UNBOUNDED)
    }

    /// The matrix of the terms at `kept`, in their order, which are places of
    /// this one.
    fn of_places(&self, kept: &[usize]) -> Self {
        let mut bounds = Vec::with_capacity(kept.len() * kept.len());
        for &x in kept {
            bounds.extend(kept.iter().map(|&y| self.at(x, y)));
        }
        Self {
            terms: kept.iter().map(|&at| self.terms[at].clone()).collect(),
            bounds,
        }
    }

    /// Every bound naming a term `of` holds of, dropped.
    fn forget(&mut self, of: impl Fn(&Term) -> bool) {
        let kept: Vec<usize> = (0..self.terms.len())
            .filter(|&at| !of(&self.terms[at]))
            .collect();
        if kept.len() < self.terms.len() {
            *self = self.of_places(&kept);
        }
    }

    /// This zone and `other` over the terms both have a place for, in one
    /// order: the places of each term in the two.
    fn shared(&self, other: &Self) -> (Vec<usize>, Vec<usize>) {
        self.terms
            .iter()
            .enumerate()
            .filter_map(|(at, term)| other.place(term).map(|there| (at, there)))
            .unzip()
    }

    /// The bounds that hold in both zones, each at the weaker of its two
    /// values; two closed zones join into a closed one.
    fn join(&self, other: &Self) -> Self {
        let weaker = |mut one: Self, two: &[i128]| {
            for (held, there) in one.bounds.iter_mut().zip(two) {
                *held = (*held).max(*there);
            }
            one
        };
        if self.terms == other.terms {
            return weaker(self.clone(), &other.bounds);
        }
        let (here, there) = self.shared(other);
        weaker(self.of_places(&here), &other.of_places(&there).bounds)
    }

    /// Every bound above what `before` holds of its pair, dropped: the zone's
    /// widening, after which a bound only stays or goes.
    fn widen(&mut self, before: &Self) {
        let places: Vec<Option<usize>> = self.terms.iter().map(|term| before.place(term)).collect();
        for (x, was_x) in places.iter().enumerate() {
            for (y, was_y) in places.iter().enumerate() {
                let was = match (was_x, was_y) {
                    (Some(was_x), Some(was_y)) => before.at(*was_x, *was_y),
                    _ => UNBOUNDED,
                };
                if was == UNBOUNDED || self.at(x, y) > was {
                    self.set(x, y, UNBOUNDED);
                }
            }
        }
    }
}

/// Two zones are one where they hold the same bounds, whichever terms they have
/// places for and say nothing of.
impl PartialEq for Zone {
    fn eq(&self, other: &Self) -> bool {
        if self.terms == other.terms {
            return self.bounds == other.bounds;
        }
        let said = |zone: &Self| -> Vec<usize> {
            (0..zone.terms.len()).filter(|&at| zone.names(at)).collect()
        };
        let (one, two) = (self.of_places(&said(self)), other.of_places(&said(other)));
        one.terms == two.terms && one.bounds == two.bounds
    }
}

/// The range each tracked name holds at one point of the body, or none at a
/// point no execution reaches.
#[derive(Debug, Clone, Default, PartialEq)]
struct Env {
    vars: BTreeMap<String, Interval>,
    /// Names a guard has shown to be non-zero. A range cannot say "any value
    /// but 0" of a signed type, and `if (b !== 0) … a / b` is the idiom a
    /// divisor is guarded by, so the fact is kept beside the range.
    nonzero: std::collections::BTreeSet<String>,
    /// What the conditions and stores that reach this point prove of
    /// differences: `a - b <= c`, for `a` and `b` each 0, a name or a length.
    /// A range cannot hold a relation between two values,
    /// and an index is safe exactly when it is below its collection's length —
    /// so the facts are kept beside the ranges, as `nonzero` is. `i < len(a)`
    /// is `i - len(a) <= -1`, `len(frame) > 1` is `0 - len(frame) <= -2`, and
    /// `n = len(a)` is two bounds of 0 between `n` and `len(a)`.
    rel: Zone,
    /// Pairs `(map, key)` a guard has shown `has(map, key)` of
    /// (docs/adr/0108, D3 and D6): the value read at the key is read inside the
    /// map exactly where it is held, so the fact is kept beside the range, as
    /// a relation to a length is. A write of either name ends it.
    held_keys: std::collections::BTreeSet<(String, String)>,
    unreachable: bool,
}

impl Env {
    fn dead() -> Self {
        Self {
            unreachable: true,
            ..Self::default()
        }
    }

    /// The ranges either of two paths can leave. A name only one path tracks
    /// is dropped: after the join it is known only by its type. A bound on a
    /// difference holds after the join only where it held on both paths, at
    /// the weaker of its two values; two closed zones join into a closed one.
    fn join(&self, other: &Self) -> Self {
        if self.unreachable {
            return other.clone();
        }
        if other.unreachable {
            return self.clone();
        }
        let vars = self
            .vars
            .iter()
            .filter_map(|(k, a)| other.vars.get(k).map(|b| (k.clone(), a.join(*b))))
            .collect();
        Self {
            vars,
            nonzero: self.nonzero.intersection(&other.nonzero).cloned().collect(),
            rel: self.rel.join(&other.rel),
            held_keys: self
                .held_keys
                .intersection(&other.held_keys)
                .cloned()
                .collect(),
            unreachable: false,
        }
    }

    /// Everything known of what the map or set `collection` holds, dropped: it
    /// was written in place — put to, removed from, cleared, or handed to a call
    /// that may write it (docs/adr/0108, D3 and D6) — so no key a guard held is
    /// known held, and its length is not known.
    fn forget_contents(&mut self, collection: &str) {
        self.held_keys.retain(|(held, _)| held != collection);
        self.forget_term(&Term::Len(collection.into()));
    }

    /// The least `c` with `a - b <= c` held, `0` of a term against itself.
    fn bound(&self, a: &Term, b: &Term) -> Option<i128> {
        if a == b {
            return Some(0);
        }
        self.rel.bound(a, b)
    }

    /// A length the zone does not name yet, entered with what every length
    /// is: at least 0, so at least whatever is at most 0.
    fn admit(&mut self, term: &Term) {
        if !matches!(term, Term::Len(_)) || self.rel.mentions(term) {
            return;
        }
        self.rel.enter(&Term::Zero);
        let length = self.rel.enter(term);
        // Entered first and before it: `Zero` is the least of the terms.
        let zero = 0;
        for x in 0..self.rel.terms.len() {
            let at_most_zero = self.rel.at(x, zero);
            self.rel.set(x, length, at_most_zero);
        }
        self.rel.set(zero, length, 0);
    }

    /// Record `a - b <= c`, closing the zone over it: each `x - y` is at most
    /// `(x - a) + c + (b - y)` besides what it was (the incremental closure of
    /// a difference-bound matrix), and a bound that contradicts one held
    /// (`b - a <= d` with `c + d < 0`) leaves no execution here.
    fn constrain(&mut self, a: &Term, b: &Term, c: i128) {
        if self.unreachable {
            return;
        }
        if a == b {
            if c < 0 {
                *self = Env::dead();
            }
            return;
        }
        self.admit(a);
        self.admit(b);
        if self
            .bound(b, a)
            .is_some_and(|back| back.saturating_add(c) < 0)
        {
            *self = Env::dead();
            return;
        }
        if self.bound(a, b).is_some_and(|known| known <= c) {
            return;
        }
        self.rel.enter(a);
        self.rel.enter(b);
        let place = |term: &Term| {
            self.rel
                .place(term)
                .expect("the zone holds an entered term")
        };
        let (a, b) = (place(a), place(b));
        // Only a path through the new edge can be shorter: from each `x` with
        // a bound to `a` (`a` itself at 0) to each `y` `b` has one to (`b`
        // itself at 0).
        let terms = self.rel.terms.len();
        let from_b: Vec<i128> = (0..terms)
            .map(|y| if y == b { 0 } else { self.rel.at(b, y) })
            .collect();
        for x in 0..terms {
            let into_a = if x == a { 0 } else { self.rel.at(x, a) };
            let into_b = through(into_a, c);
            if into_b == UNBOUNDED {
                continue;
            }
            let row = &mut self.rel.bounds[x * terms..(x + 1) * terms];
            for (y, (held, out_of_b)) in row.iter_mut().zip(&from_b).enumerate() {
                if y != x {
                    *held = (*held).min(through(into_b, *out_of_b));
                }
            }
        }
    }

    /// `term` grew by `k` (`i = i + 1`, one element appended): each bound
    /// it is the left side of grows by `k`, each it is the right side of
    /// shrinks by `k`. A translation keeps the zone closed.
    fn shift(&mut self, term: &Term, k: i128) {
        self.grow(term, k, Some(k));
    }

    /// `term` grew by at least `least` and at most `most`, `None` for an
    /// amount nothing here bounds (an append of a byte string no fact bounds
    /// the length of): each bound it is the left side of grows by `most`, or
    /// is dropped, and each it is the right side of shrinks by `least`. A path
    /// through `term` only weakens, by `most - least`, so every bound held
    /// is still the least one and the zone stays closed.
    fn grow(&mut self, term: &Term, least: i128, most: Option<i128>) {
        self.admit(term);
        let Some(at) = self.rel.place(term) else {
            return;
        };
        for other in 0..self.rel.terms.len() {
            let above = match most {
                Some(most) => through(self.rel.at(at, other), most),
                None => UNBOUNDED,
            };
            self.rel.set(at, other, above);
            let below = through(self.rel.at(other, at), least.saturating_neg());
            self.rel.set(other, at, below);
        }
    }

    /// Every bound naming `term`, dropped: it holds a value nothing here
    /// relates. What is left of a closed zone is closed.
    fn forget_term(&mut self, term: &Term) {
        self.rel.forget(|held| held == term);
    }

    /// Everything known about `name` against another value, about its length,
    /// and about every place inside it ([`is_in`]), dropped: it holds a new
    /// value.
    fn forget_relations(&mut self, name: &str) {
        let of = |term: &Term| match term {
            Term::Zero => false,
            Term::Name(place) | Term::Len(place) => is_in(place, name),
        };
        self.rel.forget(of);
        self.held_keys
            .retain(|(map, key)| !is_in(map, name) && !is_in(key, name));
    }

    /// Everything known of `name` and of every place inside it, its range
    /// among it, dropped: a statement binds it anew, whatever a binding of the
    /// same name held before.
    fn forget(&mut self, name: &str) {
        self.vars.retain(|place, _| !is_in(place, name));
        self.nonzero.retain(|place| !is_in(place, name));
        self.forget_relations(name);
    }

    /// `collection` holds exactly `len` elements: declared empty, say.
    fn length_is(&mut self, collection: &str, len: i128) {
        let term = Term::Len(collection.into());
        self.constrain(&term, &Term::Zero, len);
        self.constrain(&Term::Zero, &term, -len);
    }
}

/// Whether `place` is `name` or a place inside the value `name` holds: the
/// present value of an optional one (`kept.value`), or a field of a record
/// (`frame.size`). A store of `name` writes every one of them, so nothing
/// proven of one before the store holds after it.
fn is_in(place: &str, name: &str) -> bool {
    place
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

struct Analysis<'c, 'a> {
    ctx: &'c TypeCtx<'a>,
    /// The declared return type, when it is a scalar — the place a returned
    /// value is stored in.
    ret: Option<InferredType>,
    /// Whether the declared return is a record or a union, which a return
    /// hands back by the name that holds it (SCE_FORGE.md §4.12;
    /// docs/adr/0092): no value, and nothing in it to judge. A record is
    /// returned as the whole call of an algorithm too, which is judged.
    returns_by_name: bool,
    /// Each build-time array's declared length.
    arrays: BTreeMap<String, i128>,
    /// The most each parameter that states the bound of what it takes
    /// (docs/adr/0192, D3), and each text local, holds: what `len` of it is at
    /// most, by the path it is read at ([`stated_lengths`]).
    stated_lengths: BTreeMap<String, i128>,
    /// The most bytes the optional text or byte string the body returns holds
    /// ([`returned_optional_bound`]), `Some(None)` for a bound the build gives
    /// no number; `None` for a body that returns no such value.
    returned: Option<Option<i128>>,
    found: Vec<IntHazard>,
    /// Where each operation the reporting pass judged unable to fail is
    /// written ([`Self::safe_at`]): an integer `+ - * / %` and unary `-`, an
    /// index read, and an integer value stored in a narrower place. What
    /// [`proven_operations`] and [`ProvenInBody`] discharge, beside the
    /// hazards they do not.
    safe: BTreeSet<ProvenAt>,
    /// What each shift's count is proven to be, at every point the body
    /// reaches it ([`Self::record_shift`]).
    shifts: ShiftCounts,
    /// Off while a loop is iterated towards its fixed point, whose early
    /// rounds see narrower ranges than the loop really reaches; on for the
    /// one pass over the stable ranges, which is the one that reports.
    recording: bool,
    /// Whether an expression the typed pipeline refuses was met — the body is
    /// then not judged ([`hazards`]).
    untyped: std::cell::Cell<bool>,
    /// The subjects proven present where the statement being judged stands
    /// (docs/adr/0055): an expression is typed where they hold, as the
    /// narrowing every reader of a body shares has them
    /// ([`crate::forge::narrowing`]), so a `.value` read a test proves is a
    /// value of its element here too, and the body is judged rather than
    /// passed over as one the pipeline refuses.
    proven: Facts,
    /// The capacity each buffer the body declares states in its type, `None`
    /// for a bound the build gives no number ([`Self::judge_capacity`]).
    capacities: BTreeMap<String, Option<i128>>,
    /// Each append the reporting pass could not prove within its buffer's
    /// capacity, in the order the body makes them.
    appends: Vec<UnprovenAppend>,
    /// The most bytes each local the body declares that holds a text, or an
    /// optional text or byte string, whole, holds
    /// ([`AlgorithmValueType::whole_value_bound`]), `None` for a bound the
    /// build gives no number ([`Self::judge_whole`]).
    locals: BTreeMap<String, Option<i128>>,
    /// Each value the reporting pass could not prove within the bound of the
    /// place it is stored in whole, in the order the body stores them.
    stores: Vec<UnprovenStore>,
    /// Each value it proved within the bound of the local it is stored in, at
    /// a point the body stores it there.
    held: HeldStores,
    /// How many `<sce:foreach>` the statement being judged stands in: what
    /// keeps the rounds counted by one walk apart from those of a walk inside
    /// it ([`Self::counted_rounds`]).
    walks: usize,
    /// How many statements the analysis has judged, each pass over each one
    /// counted: the work it did, which the tests hold to a bound.
    #[cfg(test)]
    steps: u64,
    /// Where the loops met inside the rounds of another keep their heads
    /// ([`Self::kept_head`]).
    iteration: Iteration,
}

/// Which iteration of a loop's head a loop is met in, and the head each loop
/// met inside the rounds of another keeps between them: the recursive
/// iteration strategy of Bourdoncle ("Efficient chaotic iteration strategies
/// with widenings", 1993), where a loop's head is iterated to its fixed point
/// each time the loop around it makes a round, from the head it reached the
/// round before and not from nothing.
#[derive(Default)]
struct Iteration {
    /// Whether a loop's head is being iterated ([`Analysis::fixed_point`]):
    /// a loop met then keeps its head ([`Analysis::kept_head`]); one met on
    /// the reporting pass, or outside every loop, is solved whole.
    active: bool,
    /// The scope the heads kept now belong to: the iteration of a loop
    /// solved whole, one for each of its phases ([`Analysis::fixed_point`]),
    /// or the rounds of a loop met inside one ([`Self::inner`]). On the
    /// reporting pass over a loop's body, the scope that loop was solved in,
    /// where a loop inside it finds what its own iteration reached
    /// ([`Analysis::climbed`]).
    scope: usize,
    /// The scopes made so far.
    scopes: usize,
    /// Each kept head, by its scope, the loop's place in the body and its
    /// phase.
    kept: HashMap<(usize, usize, Phase), Kept>,
    /// The scope the loops inside a loop keep their heads in, by the scope
    /// that loop keeps its own in and its place: one for every phase of the
    /// loop, so the scopes a nest makes grow with its depth, not as a power
    /// of it. A head kept there joins what each phase met it with; what a
    /// loop does not write is held at its entry whatever the join kept
    /// ([`Written::framed`]).
    inner: HashMap<(usize, usize), usize>,
}

/// Which head of a loop is kept: a `<sce:foreach>` iterates one without the
/// counters of its rounds, from which the share of each round is read
/// ([`Analysis::counted_rounds`]), and one with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Phase {
    Counted,
    Rounds,
}

/// The head a loop keeps across the rounds of the loop around it.
struct Kept {
    /// The join of every head it reached in its scope, a post-fixpoint for
    /// the join of every entry it was met with.
    head: Env,
    /// How many rounds raised the head, over every entry: the widening delay
    /// is counted across them, so the head climbs a chain of bounded height
    /// whatever number of times the loop is met.
    raised: usize,
    /// The share of each round of a walk, read from `head` and dropped
    /// when `head` grows ([`Analysis::counted_rounds`]).
    shares: Option<Vec<(String, i128)>>,
    /// The round last made from `head`, which found it stable: what one
    /// more round from it reaches, at most, whatever the loops inside it have
    /// kept since, each of their heads holding every state it held then.
    after: Option<Env>,
    /// The counters a walk's rounds moved and the share each moved by, and
    /// the most rounds the walk makes, which `head` is a post-fixpoint for: a
    /// walk met with others is iterated from its entry again
    /// ([`Analysis::counted_rounds`]).
    with: Rounds,
    /// What the head was reached from, where it is what a loop solved whole
    /// from there reaches ([`Alone`]).
    alone: Option<Alone>,
}

/// The counters a walk's rounds move, each with its share, and the most rounds
/// the walk makes; none of either for a loop that is no walk.
type Rounds = (Vec<(Term, i128)>, Option<i128>);

/// The one state a kept head was reached from: its loop was met with no other
/// entry that raised the head, and the loops inside it had kept nothing before
/// it was. The rounds that reached it are then the rounds of the loop solved
/// whole from the same state, to the first head that is stable, and the reporting
/// pass over the loop around it goes on from there and does not make them
/// again ([`Analysis::climbed`]).
struct Alone {
    entry: Env,
    /// What the analysis knew of the buffers and the locals declared by then,
    /// which the rounds read besides their entry.
    capacities: BTreeMap<String, Option<i128>>,
    locals: BTreeMap<String, Option<i128>>,
}

/// What the rounds of a loop reached: a head one more round of the loop stays
/// inside, what the round from it leaves, and the scope the loops inside the
/// loop kept their heads in.
struct Climbed {
    head: Env,
    after: Env,
    scope: usize,
}

/// Whether the result `attr` of a statement over a graph is a value, an
/// order's `outcome` or the count a prune `removed`, and not a collection
/// (docs/adr/0165, D3).
fn graph_result_is_a_value(attr: &str) -> bool {
    use crate::forge::graph::ResultRole;
    matches!(
        ResultRole::of_attr(attr),
        Some(ResultRole::Outcome | ResultRole::Removed)
    )
}

/// What a loop's body can write: names stored, each with every place inside
/// it ([`is_in`]), and collections whose length or contents it changes. What it
/// cannot write holds at every round the value it held when the loop was
/// entered.
#[derive(Debug, Default)]
struct Written {
    names: BTreeSet<String>,
    contents: BTreeSet<String>,
    /// How many walks the loop stands in: it moves the counters of rounds
    /// of its own walk and of the walks inside it, those of that number or
    /// more ([`Analysis::counted_rounds`]), and no other.
    walks: usize,
}

impl Written {
    /// What `body`, a loop's, can write, with `item` the name a walk binds,
    /// the loop standing in `walks` walks.
    fn of(body: &[AlgorithmStmt], item: Option<&str>, walks: usize) -> Self {
        let mut written = Self {
            walks,
            ..Self::default()
        };
        if let Some(item) = item {
            written.names.insert(item.to_string());
        }
        written.read(body);
        written
    }

    fn read(&mut self, body: &[AlgorithmStmt]) {
        for stmt in body {
            match stmt {
                AlgorithmStmt::Var { name, .. }
                | AlgorithmStmt::Assign { target: name, .. }
                | AlgorithmStmt::RecordVar { name, .. }
                | AlgorithmStmt::RecordFromCall { name, .. }
                | AlgorithmStmt::UnionVar { name, .. }
                | AlgorithmStmt::UnionCopied { name, .. } => {
                    self.names.insert(name.trim().to_string());
                }
                AlgorithmStmt::Append { target, .. } | AlgorithmStmt::Clear { target, .. } => {
                    self.contents.insert(target.trim().to_string());
                }
                AlgorithmStmt::Put {
                    target, outcome, ..
                }
                | AlgorithmStmt::Remove {
                    target, outcome, ..
                } => {
                    self.contents.insert(target.trim().to_string());
                    if let Some(outcome) = outcome {
                        self.names.insert(outcome.trim().to_string());
                    }
                }
                // A map or a set handed to a call can be written in place
                // (docs/adr/0108, D6): every name an argument is counts.
                AlgorithmStmt::Call { args, .. } => {
                    for arg in args {
                        self.contents.insert(arg.expr.trim().to_string());
                    }
                }
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    self.read(then_body);
                    if let Some(body) = else_body {
                        self.read(body);
                    }
                }
                AlgorithmStmt::While { body, .. } => self.read(body),
                AlgorithmStmt::Foreach { item, body, .. } => {
                    self.names.insert(item.trim().to_string());
                    self.read(body);
                }
                // A statement over a graph writes each result whole, a
                // collection's contents or a number, and a prune the tables it
                // sweeps (docs/adr/0165, D2 and D3).
                AlgorithmStmt::GraphSearch(search) => {
                    for result in &search.statement.results {
                        let name = result.variable.trim().to_string();
                        if graph_result_is_a_value(&result.name) {
                            self.names.insert(name);
                        } else {
                            self.contents.insert(name);
                        }
                    }
                    self.contents.extend(
                        search
                            .statement
                            .pruned
                            .iter()
                            .map(|table| table.trim().to_string()),
                    );
                }
                AlgorithmStmt::Return { .. }
                | AlgorithmStmt::Require { .. }
                | AlgorithmStmt::Graph(_)
                | AlgorithmStmt::Static(_) => {}
            }
        }
    }

    /// Whether the body can store `name`: a name it stores, a place inside one
    /// ([`is_in`]), or a counter of the rounds of its own walk or of one inside
    /// it. The mark of where a buffer's length started a round
    /// ([`Analysis::shares_of_a_round`]) is set once before the round and
    /// moved by nothing in it.
    fn name(&self, name: &str) -> bool {
        if let Some(rest) = name.strip_prefix("#rounds") {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            return !digits.parse::<usize>().is_ok_and(|walk| walk < self.walks);
        }
        if name.starts_with("#start#") {
            return false;
        }
        name.starts_with('#')
            || self.names.contains(name)
            || name
                .match_indices('.')
                .any(|(end, _)| self.names.contains(&name[..end]))
    }

    /// Whether the body can change what `collection` holds.
    fn contents(&self, collection: &str) -> bool {
        self.name(collection) || self.contents.contains(collection)
    }

    fn term(&self, term: &Term) -> bool {
        match term {
            Term::Zero => false,
            Term::Name(name) => self.name(name),
            Term::Len(collection) => self.contents(collection),
        }
    }

    /// `head`, a loop's, with what the body cannot write held at what it was
    /// at `entry`: the frame of the loop. Each such value is the one it held
    /// when the loop was entered, at every round, so the facts `entry` holds
    /// of them hold at the head too, whatever a head kept from other entries
    /// says.
    fn framed(&self, mut head: Env, entry: &Env) -> Env {
        if head.unreachable || entry.unreachable {
            return head;
        }
        for (name, range) in &entry.vars {
            if !self.name(name) {
                head.vars.insert(name.clone(), *range);
            }
        }
        for name in &entry.nonzero {
            if !self.name(name) {
                head.nonzero.insert(name.clone());
            }
        }
        for (map, key) in &entry.held_keys {
            if !self.contents(map) && !self.name(key) {
                head.held_keys.insert((map.clone(), key.clone()));
            }
        }
        let kept: Vec<usize> = (0..entry.rel.terms.len())
            .filter(|&at| !self.term(&entry.rel.terms[at]))
            .collect();
        // The head's own places of them, read again when a bound it did not hold
        // gives a term a place.
        let places_in = |head: &Env| -> Vec<Option<usize>> {
            kept.iter()
                .map(|&at| head.rel.place(&entry.rel.terms[at]))
                .collect()
        };
        let mut places = places_in(&head);
        for (i, &x) in kept.iter().enumerate() {
            for (j, &y) in kept.iter().enumerate() {
                let bound = entry.rel.at(x, y);
                if bound == UNBOUNDED {
                    continue;
                }
                if let (Some(x), Some(y)) = (places[i], places[j]) {
                    if head.rel.at(x, y) <= bound {
                        continue;
                    }
                }
                head.constrain(&entry.rel.terms[x], &entry.rel.terms[y], bound);
                if head.unreachable {
                    return head;
                }
                places = places_in(&head);
            }
        }
        head
    }
}

/// Rounds a loop is iterated before its still-growing ranges are widened.
const ROUNDS_BEFORE_WIDENING: usize = 3;

/// Rounds a widened loop head is narrowed by, from its post-fixpoint. One
/// recovers a bound its body's guard imposes; a second lets that bound reach
/// a value computed from the first.
const ROUNDS_OF_NARROWING: usize = 2;

impl Analysis<'_, '_> {
    /// `stmts`, entered with [`Self::proven`]: each statement judged where
    /// what the ones before it prove holds ([`after_algorithm_statement`]), and
    /// nothing the block proves reaching past its end.
    fn block(&mut self, stmts: &[AlgorithmStmt], env: &mut Env) {
        let entry = self.proven.clone();
        for stmt in stmts {
            if env.unreachable {
                break;
            }
            let before = self.proven.clone();
            self.stmt(stmt, env);
            self.proven = after_algorithm_statement(&before, stmt);
        }
        self.proven = entry;
    }

    fn stmt(&mut self, stmt: &AlgorithmStmt, env: &mut Env) {
        #[cfg(test)]
        {
            self.steps += 1;
        }
        match stmt {
            // docs/adr/0209, D5: what a static statement holds is judged in
            // the forms of its generic, each a document of its own.
            AlgorithmStmt::Static(_) => {}
            // A graph names a relation and writes nothing; its expressions
            // were proved total and in range where the graph was judged
            // ([`crate::forge::algorithm_graph`]).
            AlgorithmStmt::Graph(_) => {}
            // A statement over a graph writes each result whole and a prune
            // the tables it sweeps (docs/adr/0165, D2 and D3): nothing known of
            // them holds past it.
            AlgorithmStmt::GraphSearch(search) => {
                for result in &search.statement.results {
                    let name = result.variable.trim();
                    if graph_result_is_a_value(&result.name) {
                        self.store_unknown(env, name);
                    } else {
                        env.forget_contents(name);
                    }
                }
                for table in &search.statement.pruned {
                    env.forget_contents(table.trim());
                }
            }
            // Past a precondition the body runs only where it held, which is
            // what an `if` gives its then-branch.
            AlgorithmStmt::Require {
                cond,
                cond_spelling,
            } => {
                let tree = self.typed(cond, Some(InferredType::Bool));
                if let Some(tree) = &tree {
                    self.eval(tree, cond, cond_spelling.as_ref(), env);
                }
                *env = self.narrowed(tree.as_ref(), env, true);
            }
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                init_spelling,
                ..
            } => {
                let place = held_type(sce_type);
                let value = init
                    .as_deref()
                    .and_then(|e| self.stored(e, init_spelling.as_ref(), env, place));
                // A local that holds a text whole holds at most the bound its
                // type states; a text buffer, which states no `init`, is held
                // to its own append by append.
                if let Some(bound) = init.as_ref().and(sce_type.whole_value_bound()) {
                    self.locals.insert(name.clone(), number_of(bound));
                }
                let most = init
                    .as_deref()
                    .and_then(|e| self.stored_whole(name, e, init_spelling.as_ref(), env));
                self.store(env, name, scalar_range(sce_type), value);
                match init.as_deref() {
                    Some(e) => self.relate_store(env, name, e),
                    // A buffer, declared empty: a relation to the length it had
                    // where it was declared before (a loop's earlier round)
                    // says nothing of the length it has now, which is 0.
                    None => {
                        env.forget_relations(name);
                        if self.declared_type(name).as_ref().is_some_and(is_sequence) {
                            env.length_is(name, 0);
                        }
                    }
                }
                self.hold_whole(env, name, most);
                // A buffer holds at most the bound its type states, the
                // number its appends are judged against; a bound of a generic
                // document's parameters is no number here.
                if crate::forge::model::is_buffer_local(sce_type, init.as_deref()) {
                    let capacity = sce_type
                        .stated_outer_bound()
                        .filter(|bound| bound.expr.is_none())
                        .map(|bound| i128::from(bound.max));
                    self.capacities.insert(name.clone(), capacity);
                }
            }
            // A union local is built as a record local is, its tag among the
            // fields it gives, each value judged against the type its case
            // declares the field with (docs/adr/0092, section 6.1 item 5).
            AlgorithmStmt::RecordVar { name, fields, .. }
            | AlgorithmStmt::UnionVar { name, fields, .. } => {
                for field in fields {
                    let key = format!("{name}.{}", field.name);
                    let place = self.declared_type(&key);
                    let value = self.stored(&field.expr, field.expr_spelling.as_ref(), env, place);
                    let slot = self.declared_range(&key);
                    self.store(env, &key, slot, value);
                    self.relate_store(env, &key, &field.expr);
                }
            }
            // The call is judged like any expression (its arguments may
            // compute); what it returns is another algorithm's, which no
            // guard here bounds, so every field holds its declared range. A
            // record local copied whole from the element of a list of its
            // record at an index (SCE_FORGE.md §4.12) reads the element as an
            // index reads one, the index judged as any index read is, and the
            // element is the list's, whose fields no guard here bounds either.
            AlgorithmStmt::RecordFromCall {
                name,
                init,
                init_spelling,
                ..
            } => {
                if crate::forge::expr::reads_an_element_whole(init) {
                    match crate::forge::expr::resolve_element_copy(init, self.ctx) {
                        Ok(tree) => {
                            self.eval(&tree, init, init_spelling.as_ref(), env);
                        }
                        Err(_) => self.untyped.set(true),
                    }
                } else {
                    self.stored(init, init_spelling.as_ref(), env, None);
                }
                env.forget(name);
                let prefix = format!("{name}.");
                let fields: Vec<String> = self
                    .ctx
                    .vars
                    .keys()
                    .filter(|k| k.starts_with(&prefix))
                    .map(|k| k.to_string())
                    .collect();
                for key in fields {
                    let slot = self.declared_range(&key);
                    self.store(env, &key, slot, None);
                }
            }
            // The index is judged like any expression; the element copied is
            // the list's, whose fields no guard here bounds, and each is read
            // at its declared range (docs/adr/0099, section 5.2).
            AlgorithmStmt::UnionCopied {
                name,
                init,
                init_spelling,
                ..
            } => {
                self.stored(init, init_spelling.as_ref(), env, None);
                env.forget(name);
            }
            AlgorithmStmt::Assign {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                let key = target.trim().to_string();
                let place = self.declared_type(&key);
                let value = self.stored(expr, expr_spelling.as_ref(), env, place);
                let most = self.stored_whole(&key, expr, expr_spelling.as_ref(), env);
                let slot = self.declared_range(&key);
                self.store(env, &key, slot, value);
                self.relate_store(env, &key, expr);
                self.hold_whole(env, &key, most);
            }
            AlgorithmStmt::Append {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                // A `list<T>` element lands in `T`; a byte buffer takes a
                // `uint8`, a `bytes` or a `string`, and a wider value is
                // refused where the append is lowered.
                let target = target.trim();
                let place = match self.declared_type(target) {
                    Some(InferredType::List(elem) | InferredType::ListBuffer(elem)) => {
                        Some(elem.element_type())
                    }
                    _ => None,
                };
                // A record or a union is appended by the name that holds it
                // (SCE_FORGE.md §4.12; docs/adr/0099), which is no value: there
                // is nothing in it to judge, and the typed pipeline, which
                // refuses a record used as a value, would leave the whole body
                // unjudged.
                let by_name = matches!(
                    self.declared_type(target),
                    Some(InferredType::List(elem) | InferredType::ListBuffer(elem))
                        if elem.is_record() || elem.union_alias().is_some()
                );
                let value = if by_name {
                    None
                } else {
                    self.stored(expr, expr_spelling.as_ref(), env, place)
                };
                // An integer appended to a text buffer is the code point it names,
                // which fails where it is no Unicode scalar value
                // (docs/adr/0184, D3): one the range does not prove a scalar value
                // is a hazard, as an index the range does not prove in bounds is.
                // Only a value the buffer takes as a code point is asked for the
                // proof: one of another type is refused by its type where the
                // append is lowered, and its range says nothing of it.
                if self.declared_type(target) == Some(InferredType::TextBuffer) {
                    let code_point = self
                        .typed(expr, None)
                        .filter(|tree| tree.ty.is_code_point());
                    if let Some(tree) = code_point {
                        if !value.is_some_and(is_scalar_value_range) {
                            self.hazard(
                                &tree,
                                expr,
                                expr_spelling.as_ref(),
                                HazardKind::NotAScalarValue,
                            );
                        }
                    }
                }
                // The buffer grew: what was below its length still is. It
                // grew by what the append adds, at least and at most
                // ([`Self::appended_length`]): one element of a list, or a
                // byte a byte buffer takes, moves every bound on its length by
                // one — a name at most its length before is below it after:
                // the append either wrote the element or ended the body. An
                // append nothing here bounds leaves no bound above it.
                let (least, most) = self.appended_length(target, expr, value, env);
                env.grow(&Term::Len(target.into()), least, most);
                self.judge_capacity(target, expr, expr_spelling.as_ref(), env);
            }
            // A map's key and value are judged like any expression
            // (docs/adr/0108, D3): each lands in an entry whose type no guard
            // here bounds, and the outcome is a value of an enum, which holds
            // no range.
            // The map is written, so no key a guard held is known held after
            // it, nothing known of its length holds, and the outcome holds a
            // new value.
            AlgorithmStmt::Put {
                target,
                key,
                key_spelling,
                expr,
                expr_spelling,
                outcome,
                ..
            } => {
                self.stored(key, key_spelling.as_ref(), env, None);
                if let Some(e) = expr {
                    self.stored(e, expr_spelling.as_ref(), env, None);
                }
                env.forget_contents(target.trim());
                if let Some(outcome) = outcome {
                    self.store_unknown(env, outcome.trim());
                }
            }
            AlgorithmStmt::Remove {
                target,
                key,
                key_spelling,
                outcome,
                ..
            } => {
                self.stored(key, key_spelling.as_ref(), env, None);
                env.forget_contents(target.trim());
                if let Some(outcome) = outcome {
                    self.store_unknown(env, outcome.trim());
                }
            }
            AlgorithmStmt::Clear { target, .. } => env.forget_contents(target.trim()),
            AlgorithmStmt::Return {
                expr,
                expr_spelling,
            } => {
                // A buffer is returned by its name, which is no value
                // (SCE_FORGE.md §4.12; docs/adr/0184, D3): there is nothing in it
                // to judge, and the typed pipeline, which refuses a buffer used
                // as a value, would leave the whole body unjudged.
                // A record or a union is returned by name as well; a record
                // returned as the whole call of an algorithm is judged as any
                // call is, its arguments computing as a record local's init
                // from a call does.
                let by_name = |e: &&str| {
                    (self.returns_by_name && crate::forge::expr::whole_call_callee(e).is_none())
                        || self.ctx.names_buffer(e)
                };
                if let Some(e) = expr.as_deref().filter(|e| !by_name(e)) {
                    self.stored(e, expr_spelling.as_ref(), env, self.ret);
                    if let Some(bound) = self.returned {
                        self.judge_whole(
                            WholeValue::Returned,
                            bound,
                            e,
                            expr_spelling.as_ref(),
                            env,
                        );
                    }
                }
                *env = Env::dead();
            }
            AlgorithmStmt::Call { target, args, .. } => {
                // Each argument lands in its parameter, as an argument of the
                // expression form does ([`Self::eval`]).
                let params = self
                    .ctx
                    .funcs
                    .get(target.trim())
                    .filter(|sig| sig.host_only.is_none())
                    .map(|sig| sig.params.clone())
                    .unwrap_or_default();
                // A list lent to a parameter that takes one holds no integer,
                // and is judged where the call is lowered.
                let lent: Vec<bool> = self
                    .ctx
                    .funcs
                    .get(target.trim())
                    .map(|sig| sig.lists.iter().map(Option::is_some).collect())
                    .unwrap_or_default();
                for (i, arg) in args.iter().enumerate() {
                    if lent.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    let place = params.get(i).copied();
                    self.stored(&arg.expr, arg.spelling.as_ref(), env, place);
                }
                // A map or a set handed to a call can be one it writes in
                // place (docs/adr/0108, D6 item 2), and the signature here does
                // not say which parameter is `inout`: each one handed over is
                // written, so no key a guard held is known held past the call
                // and nothing is known of its length. Nothing else an argument
                // names is written: a list is lent as a view, and a text, a
                // byte string or a number is handed by value.
                for arg in args {
                    let name = arg.expr.trim();
                    if self.is_keyed(name) {
                        env.forget_contents(name);
                    }
                }
            }
            AlgorithmStmt::If {
                cond,
                cond_spelling,
                then_body,
                else_body,
                else_location: _,
            } => {
                let tree = self.typed(cond, Some(InferredType::Bool));
                if let Some(tree) = &tree {
                    self.eval(tree, cond, cond_spelling.as_ref(), env);
                }
                let outer = self.proven.clone();
                let chain = Chain::of(&outer, &[cond.as_str()]);
                let mut then_env = self.narrowed(tree.as_ref(), env, true);
                self.proven = chain.block(0);
                self.block(then_body, &mut then_env);
                let mut else_env = self.narrowed(tree.as_ref(), env, false);
                if let Some(body) = else_body {
                    self.proven = chain.otherwise();
                    self.block(body, &mut else_env);
                }
                self.proven = outer;
                *env = then_env.join(&else_env);
            }
            AlgorithmStmt::While {
                cond,
                cond_spelling,
                body,
                ..
            } => {
                // The condition is read where every turn starts, and the body
                // where it held besides.
                let outer = self.proven.clone();
                let turn = loop_entry(&outer, body);
                self.proven = turn.clone();
                let tree = self.typed(cond, Some(InferredType::Bool));
                self.proven = turn.and(&proves_written(cond, true));
                let round = |this: &mut Self, head: &Env| {
                    let mut inner = this.narrowed(tree.as_ref(), head, true);
                    this.block(body, &mut inner);
                    inner
                };
                let head = if self.iteration.active {
                    // Met inside the rounds of a loop around it: its head is
                    // kept from the round before, and nothing is reported.
                    let written = Written::of(body, None, self.walks);
                    self.kept_head(place_of(stmt), Phase::Rounds, env, &written, round)
                } else {
                    let at = (place_of(stmt), Phase::Rounds);
                    let (head, solved) = self.fixed_point(at, env, &Rounds::default(), round);
                    // The reporting pass, over the ranges the loop really
                    // reaches.
                    if let Some(tree) = &tree {
                        self.eval(tree, cond, cond_spelling.as_ref(), &head);
                    }
                    let mut inner = self.narrowed(tree.as_ref(), &head, true);
                    let outer_scope = std::mem::replace(&mut self.iteration.scope, solved);
                    self.block(body, &mut inner);
                    self.iteration.scope = outer_scope;
                    head
                };
                self.proven = outer;
                *env = self.narrowed(tree.as_ref(), &head, false);
            }
            AlgorithmStmt::Foreach {
                item, source, body, ..
            } => {
                // A source no walk takes is refused where the walk is lowered
                // (`algorithm/foreach-source-not-iterable`), as an expression
                // the typed pipeline refuses is: the body is not judged.
                if !self.ctx.walks(source) {
                    self.untyped.set(true);
                }
                // The item holds any element of the source, and the body runs
                // once for each element the source holds when the walk starts:
                // any number of times, or at most the length the facts or the
                // source's declared bound give it.
                // The element is read to learn its range alone: one no index
                // reads (a record's) holds none, and leaves the body judged.
                let item_range = self
                    .typed_aside(&format!("{source}[0]"), None)
                    .and_then(|t| type_range(t.ty))
                    .or(Some(Interval { lo: 0, hi: 255 }));
                let rounds = self.walked_length(source, env);
                // A fact holds in the body only where nothing in it ends it.
                let outer = self.proven.clone();
                self.proven = loop_entry(&outer, body);
                let mut entry = env.clone();
                let written = Written::of(body, Some(item), self.walks);
                let place = place_of(stmt);
                let counted = match rounds {
                    Some(_) => {
                        self.counted_rounds(place, &written, &mut entry, item, item_range, body)
                    }
                    None => Vec::new(),
                };
                // A head kept with other shares, or another most of rounds,
                // holds counters moved and held by other amounts: it is no
                // post-fixpoint of these rounds.
                let kept = (self.iteration.scope, place, Phase::Rounds);
                if self
                    .iteration
                    .kept
                    .get(&kept)
                    .is_some_and(|held| held.with.0 != counted || held.with.1 != rounds)
                {
                    self.iteration.kept.remove(&kept);
                }
                self.walks += 1;
                let round = |this: &mut Self, head: &Env| {
                    this.walk_round(head, item, item_range, body, &counted, rounds)
                };
                let mut after = if self.iteration.active {
                    // Met inside the rounds of a loop around it: the head
                    // kept is one round past itself already (a post-fixpoint
                    // narrowed once), so it holds what the walk leaves.
                    self.kept_head(place, Phase::Rounds, &entry, &written, round)
                } else {
                    let at = (place, Phase::Rounds);
                    let with = (counted.clone(), rounds);
                    let (head, solved) = self.fixed_point(at, &entry, &with, round);
                    // The reporting pass, over the ranges the walk really
                    // reaches.
                    let outer_scope = std::mem::replace(&mut self.iteration.scope, solved);
                    let inner = self.walk_round(&head, item, item_range, body, &counted, rounds);
                    self.iteration.scope = outer_scope;
                    head.join(&inner)
                };
                self.walks -= 1;
                if let Some(held) = self.iteration.kept.get_mut(&kept) {
                    held.with = (counted.clone(), rounds);
                }
                self.proven = outer;
                // Every round the walk made added at most its share: no more
                // than the rounds the source's length allows.
                if let Some(n) = rounds {
                    for (counter, per_round) in &counted {
                        after.constrain(counter, &Term::Zero, per_round.saturating_mul(n));
                    }
                }
                *env = after;
            }
        }
    }

    /// One round of a `<sce:foreach>` from `head`: the body, with `item` at
    /// `item_range`. Where the walk makes at most `rounds` rounds, each
    /// counter of `counted` ([`Self::counted_rounds`]) is held, as the round
    /// starts, to what the rounds before it can have added (at most
    /// `rounds - 1` of them, each its share), and moved by one share as it
    /// ends: so a buffer that grows by at most its share a round stays as far
    /// below its counter as it was when the walk began.
    fn walk_round(
        &mut self,
        head: &Env,
        item: &str,
        item_range: Option<Interval>,
        body: &[AlgorithmStmt],
        counted: &[(Term, i128)],
        rounds: Option<i128>,
    ) -> Env {
        let mut inner = head.clone();
        if let Some(n) = rounds {
            for (counter, per_round) in counted {
                inner.constrain(
                    counter,
                    &Term::Zero,
                    per_round.saturating_mul(n.saturating_sub(1)),
                );
            }
        }
        if let Some(r) = item_range {
            inner.vars.insert(item.to_string(), r);
        }
        self.block(body, &mut inner);
        inner.vars.remove(item);
        for (counter, per_round) in counted {
            inner.shift(counter, *per_round);
        }
        inner
    }

    /// The most rounds a walk of `source` makes from `env`: the elements the
    /// source holds when the walk starts, at most the length the facts at
    /// `env` prove or the bound the source's type declares, whichever is
    /// less. `None` where neither is known.
    ///
    /// The collection is named by its length, `len(source)`, the one reading
    /// of a buffer as a whole the typed pipeline takes: a buffer named alone
    /// is no value and does not type.
    fn walked_length(&self, source: &str, env: &Env) -> Option<i128> {
        let name = match self
            .typed_aside(&format!("len({source})"), None)
            .as_ref()
            .and_then(linear_form)
        {
            Some((Term::Len(name), 0)) => name,
            _ => return None,
        };
        let proven = entailed(env, &Term::Len(name.clone()), &Term::Zero);
        let declared = self
            .capacities
            .get(&*name)
            .copied()
            .flatten()
            .or_else(|| self.arrays.get(&*name).copied());
        match (proven, declared) {
            (Some(proven), Some(declared)) => Some(proven.min(declared)),
            (proven, declared) => proven.or(declared),
        }
    }

    /// The rounds of a walk counted against each buffer its body appends to,
    /// entered into `entry` at 0: for each buffer, a counter and the most one
    /// round adds to the buffer's length, its share. A round's share is read
    /// over every path through the body, from every state a round can start
    /// in: the head the walk reaches with no counter, from which a round's
    /// length less the one it started with is bounded by the zone. A buffer
    /// that grows by no bound a round knows (an append of a byte string of
    /// unbounded length, a loop whose growth was widened away) has no share
    /// and is counted by nothing.
    fn counted_rounds(
        &mut self,
        place: usize,
        written: &Written,
        entry: &mut Env,
        item: &str,
        item_range: Option<Interval>,
        body: &[AlgorithmStmt],
    ) -> Vec<(Term, i128)> {
        let buffers: Vec<String> = self.capacities.keys().cloned().collect();
        if buffers.is_empty() {
            return Vec::new();
        }
        let round =
            |this: &mut Self, head: &Env| this.walk_round(head, item, item_range, body, &[], None);
        let shares = if self.iteration.active {
            // Met inside the rounds of a loop around it: the shares are read
            // from the head the walk keeps, which every state a round starts
            // in from this entry lies in, and read again only when that head
            // grows.
            self.kept_head(place, Phase::Counted, entry, written, round);
            let key = (self.iteration.scope, place, Phase::Counted);
            let kept = self.iteration.kept.get(&key);
            match kept.and_then(|kept| kept.shares.clone()) {
                Some(shares) => shares,
                None => {
                    let head = kept.map_or_else(|| entry.clone(), |kept| kept.head.clone());
                    let scope = self.inner_scope(place);
                    let shares =
                        self.shares_of_a_round(scope, &head, &buffers, item, item_range, body);
                    if let Some(kept) = self.iteration.kept.get_mut(&key) {
                        kept.shares = Some(shares.clone());
                    }
                    shares
                }
            }
        } else {
            let at = (place, Phase::Counted);
            let (head, _) = self.fixed_point(at, entry, &Rounds::default(), round);
            let scope = self.new_scope();
            self.shares_of_a_round(scope, &head, &buffers, item, item_range, body)
        };
        let walks = self.walks;
        shares
            .into_iter()
            .map(|(buffer, share)| {
                let counter = Term::Name(format!("#rounds{walks}#{buffer}").into());
                entry.forget_term(&counter);
                entry.constrain(&counter, &Term::Zero, 0);
                entry.constrain(&Term::Zero, &counter, 0);
                (counter, share)
            })
            .collect()
    }

    /// The most one round of a walk adds to each of `buffers` from any state
    /// `head` holds, by the buffer, where it is more than nothing: its length
    /// at the round's end less the one it started with, bounded by the zone.
    /// The round is judged as one of the iteration, its loops keeping their
    /// heads in `scope`.
    fn shares_of_a_round(
        &mut self,
        scope: usize,
        head: &Env,
        buffers: &[String],
        item: &str,
        item_range: Option<Interval>,
        body: &[AlgorithmStmt],
    ) -> Vec<(String, i128)> {
        let start_of = |buffer: &str| Term::Name(format!("#start#{buffer}").into());
        let mut start = head.clone();
        for buffer in buffers {
            let (mark, length) = (start_of(buffer), Term::Len(buffer.as_str().into()));
            start.forget_term(&mark);
            start.constrain(&mark, &length, 0);
            start.constrain(&length, &mark, 0);
        }
        let recording = std::mem::replace(&mut self.recording, false);
        let active = std::mem::replace(&mut self.iteration.active, true);
        let outer_scope = std::mem::replace(&mut self.iteration.scope, scope);
        let end = self.walk_round(&start, item, item_range, body, &[], None);
        self.iteration.scope = outer_scope;
        self.iteration.active = active;
        self.recording = recording;
        if end.unreachable {
            return Vec::new();
        }
        buffers
            .iter()
            .filter_map(|buffer| {
                let share = entailed(&end, &Term::Len(buffer.as_str().into()), &start_of(buffer))?;
                (share > 0).then(|| (buffer.clone(), share))
            })
            .collect()
    }

    /// The loop-head ranges a loop whose one round is `round` reaches from
    /// `entry`: iterated without reporting, then widened, then narrowed. A
    /// loop met inside a round keeps its head from one round to the next in a
    /// scope of this iteration's own ([`Self::kept_head`]), so each round
    /// costs the loops inside it what raises their heads, not their whole
    /// iteration again.
    ///
    /// `at` is the loop's place in the body and which of its heads this is,
    /// and `with` what a walk's rounds count. Where the iteration of the loop
    /// around it climbed from this very state already, the climb is taken from
    /// there ([`Self::climbed`]). The scope the loops inside kept their heads in
    /// is handed back with the head: the reporting pass over the body finds
    /// their climbs in it.
    fn fixed_point(
        &mut self,
        at: (usize, Phase),
        entry: &Env,
        with: &Rounds,
        mut round: impl FnMut(&mut Self, &Env) -> Env,
    ) -> (Env, usize) {
        let recording = std::mem::replace(&mut self.recording, false);
        let active = std::mem::replace(&mut self.iteration.active, true);
        let climbed = self.climbed(at, entry, with);
        let scope = match &climbed {
            Some(climbed) => climbed.scope,
            None => self.new_scope(),
        };
        let outer_scope = std::mem::replace(&mut self.iteration.scope, scope);
        let (mut head, mut after) = match climbed {
            Some(climbed) => (climbed.head, climbed.after),
            None => {
                let mut head = entry.clone();
                let mut rounds = 0;
                let mut after = round(self, &head);
                loop {
                    let next = head.join(&after);
                    if next == head {
                        break;
                    }
                    rounds += 1;
                    head = if rounds < ROUNDS_BEFORE_WIDENING {
                        next
                    } else {
                        self.widened(&head, &next)
                    };
                    after = round(self, &head);
                }
                (head, after)
            }
        };
        // Narrowing: a widened head holds every value the loop can reach but
        // usually more — a counter guarded by `run < 254` was widened to its
        // whole type, and read AFTER the loop it would still be. `head` is a
        // post-fixpoint (one more round from it stays inside it), so a round
        // from it joined with the entry is inside it too and still holds
        // every reachable value; keeping it while it shrinks is sound. The
        // guard in the body is what brings the counter back to 0..254.
        // `after` is the round from `head` already, the first narrowing's.
        let mut narrowed = 0;
        loop {
            let refined = entry.join(&after);
            if refined == head || head.join(&refined) != head {
                break;
            }
            head = refined;
            narrowed += 1;
            if narrowed == ROUNDS_OF_NARROWING {
                break;
            }
            after = round(self, &head);
        }
        self.iteration.scope = outer_scope;
        self.iteration.active = active;
        self.recording = recording;
        (head, scope)
    }

    /// The climb of the loop `at` from `entry`, made while the loop around it
    /// was iterated: the head the loop kept in the scope now, where that head
    /// was reached from this state alone ([`Alone`]) and with the same rounds
    /// counted. The rounds that reached it read the entry, the shares, the
    /// buffers and the locals known, and what the loops inside kept, which was
    /// nothing, so they are the rounds [`Self::fixed_point`] would make, and the
    /// loop comes out with the ranges it would have without them.
    ///
    /// Without it a nest of loops is solved from the start at each of its
    /// depths, the work of which grows with the square of the depth however
    /// little the loops do.
    fn climbed(
        &self,
        (place, phase): (usize, Phase),
        entry: &Env,
        with: &Rounds,
    ) -> Option<Climbed> {
        #[cfg(test)]
        if tests::EVERY_LOOP_AFRESH.get() {
            return None;
        }
        let outer = self.iteration.scope;
        let scope = *self.iteration.inner.get(&(outer, place))?;
        let kept = self.iteration.kept.get(&(outer, place, phase))?;
        let alone = kept.alone.as_ref()?;
        let same = alone.entry == *entry
            && alone.capacities == self.capacities
            && alone.locals == self.locals
            && kept.with == *with;
        if !same {
            return None;
        }
        Some(Climbed {
            head: kept.head.clone(),
            after: kept.after.clone()?,
            scope,
        })
    }

    /// A scope no head is kept in yet.
    fn new_scope(&mut self) -> usize {
        self.iteration.scopes += 1;
        self.iteration.scopes
    }

    /// The scope the loops inside the loop at `place` keep their heads in,
    /// that loop met in the scope now.
    fn inner_scope(&mut self, place: usize) -> usize {
        let key = (self.iteration.scope, place);
        if let Some(scope) = self.iteration.inner.get(&key) {
            return *scope;
        }
        let scope = self.new_scope();
        self.iteration.inner.insert(key, scope);
        scope
    }

    /// The head of the loop at `place`, whose one round is `round`, met
    /// from `entry` inside a round of a loop around it, in `phase`.
    ///
    /// The head the loop reached the last time it was met in this scope is
    /// kept: the entry is joined to it and the iteration goes on from there,
    /// so a loop met again with an entry its stable head holds already costs
    /// no round: the round that found the head stable stands. Its widening
    /// delay is counted over every rise of the head, an entry's among them,
    /// so the kept head climbs a chain of bounded height (each range widened
    /// once to its type, each bound held or dropped), and the rounds a loop
    /// makes in a scope are at most that height and one more for each rise.
    /// The round that found the head stable narrows it
    /// once towards this entry, as [`Self::fixed_point`] does, and what the
    /// body cannot write is held at what it was at the entry
    /// ([`Written::framed`]): the precision a head iterated from this entry
    /// alone would have of it. Nothing is reported here: the loop is judged
    /// on the reporting pass of the loop around it, where it is solved whole.
    fn kept_head(
        &mut self,
        place: usize,
        phase: Phase,
        entry: &Env,
        written: &Written,
        mut round: impl FnMut(&mut Self, &Env) -> Env,
    ) -> Env {
        let key = (self.iteration.scope, place, phase);
        let mut kept = match self.iteration.kept.remove(&key) {
            Some(kept) => kept,
            None => {
                // A walk's two heads are iterated over one scope of the loops
                // inside it, so of a walk that counts its rounds neither head
                // stands alone.
                let alone = phase == Phase::Rounds
                    && !self
                        .iteration
                        .inner
                        .contains_key(&(self.iteration.scope, place));
                Kept {
                    head: entry.clone(),
                    raised: 0,
                    shares: None,
                    after: None,
                    with: Rounds::default(),
                    alone: alone.then(|| Alone {
                        entry: entry.clone(),
                        capacities: self.capacities.clone(),
                        locals: self.locals.clone(),
                    }),
                }
            }
        };
        let joined = kept.head.join(entry);
        let (head, after) = match kept.after.take() {
            // An entry the stable head holds already: the round that found it
            // stable stands, and the loop costs no round.
            Some(after) if joined == kept.head => (joined, after),
            _ => {
                // An entry that raises the head counts as a round that does:
                // the widening delay is over every rise, whatever raised it.
                let mut head = if joined == kept.head {
                    joined
                } else {
                    kept.alone = None;
                    kept.raised += 1;
                    if kept.raised < ROUNDS_BEFORE_WIDENING {
                        joined
                    } else {
                        self.widened(&kept.head, &joined)
                    }
                };
                let inner = self.inner_scope(place);
                let outer_scope = std::mem::replace(&mut self.iteration.scope, inner);
                let mut after = round(self, &head);
                loop {
                    let next = head.join(&after);
                    if next == head {
                        break;
                    }
                    kept.raised += 1;
                    head = if kept.raised < ROUNDS_BEFORE_WIDENING {
                        next
                    } else {
                        self.widened(&head, &next)
                    };
                    after = round(self, &head);
                }
                self.iteration.scope = outer_scope;
                if head != kept.head {
                    kept.shares = None;
                }
                (head, after)
            }
        };
        let refined = entry.join(&after);
        let narrowed = if head.join(&refined) == head {
            refined
        } else {
            head.clone()
        };
        kept.head = head;
        kept.after = Some(after);
        self.iteration.kept.insert(key, kept);
        written.framed(narrowed, entry)
    }

    /// `next` with every range that grew from `prev` widened to its whole
    /// type, and every bound on a difference that grew dropped — the step that
    /// ends a loop whose ranges would grow for as many rounds as its type has
    /// values.
    fn widened(&self, prev: &Env, next: &Env) -> Env {
        let mut out = next.clone();
        for (name, range) in out.vars.iter_mut() {
            if prev.vars.get(name) != Some(range) {
                if let Some(full) = self.declared_range(name) {
                    *range = full;
                }
            }
        }
        // A bound on a difference that grew is dropped, so the loop ends.
        out.rel.widen(&prev.rel);
        out
    }

    /// Store `value` in `name`, whose declared type holds `slot`. A value the
    /// slot cannot hold was reported where it was computed ([`Self::stored`]);
    /// an execution that goes on stored one the slot holds.
    fn store(&self, env: &mut Env, name: &str, slot: Option<Interval>, value: Option<Interval>) {
        // A new value keeps no fact a guard proved of the old one, nor of a
        // place inside it.
        env.nonzero.retain(|place| !is_in(place, name));
        env.vars.retain(|place, _| !is_in(place, name));
        match (slot, value) {
            (Some(slot), Some(v)) if v.within(slot) => {
                env.vars.insert(name.to_string(), v);
            }
            (Some(slot), Some(v)) if v.lo <= slot.hi && slot.lo <= v.hi => {
                env.vars.insert(name.to_string(), v.clamp(slot));
            }
            (Some(slot), _) => {
                env.vars.insert(name.to_string(), slot);
            }
            (None, _) => {}
        }
    }

    /// Store in `name` a value a statement answers and nothing here bounds: any
    /// its declared type holds, related to no other.
    fn store_unknown(&self, env: &mut Env, name: &str) {
        self.store(env, name, self.declared_range(name), None);
        env.forget_relations(name);
    }

    /// The range `name`'s declared type holds, from the scope.
    fn declared_range(&self, name: &str) -> Option<Interval> {
        self.declared_type(name).and_then(type_range)
    }

    /// `name`'s declared type, from the scope: a name it declares, or a place
    /// it walks a value's type to, which in an algorithm is a field of a union
    /// parameter or local, typed over every case that declares it
    /// (docs/adr/0092, section 6.1).
    fn declared_type(&self, name: &str) -> Option<InferredType> {
        match self.ctx.lookup_var(name) {
            InferredType::Unknown => None,
            ty => Some(ty),
        }
    }

    /// Judge `expr`, stored in a place of type `place`, recording its hazards
    /// — a value `place` cannot hold among them — and return the range of its
    /// value when it is an integer or a decimal, as `place` holds it.
    fn stored(
        &mut self,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
        place: Option<InferredType>,
    ) -> Option<Interval> {
        let tree = self.typed(expr, place)?;
        let value = self.eval(&tree, expr, spelling, env);
        self.fits(&tree, expr, spelling, value, place);
        match place {
            Some(place) => value.and_then(|value| landed(value, tree.ty, place)),
            None => value,
        }
    }

    /// Record a [`HazardKind::DoesNotFit`] when `value`, the range of `node`,
    /// reaches past what `place` holds, and that the store fits
    /// ([`Proof::Fits`]) where it does not reach past it.
    fn fits(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        value: Option<Interval>,
        place: Option<InferredType>,
    ) {
        let Some(mut place) = place else {
            return;
        };
        let mut value = value;
        // A decimal that may be absent, or lands where one may be, is held to the
        // place by its present value (docs/adr/0162, D5).
        let present = node.ty.unwrap_optional();
        if decimal_of(present).is_some() || decimal_of(place.unwrap_optional()).is_some() {
            place = place.unwrap_optional();
            value = value.or_else(|| type_range(present));
        }
        let (Some(value), Some(slot)) = (value, type_range(place)) else {
            return;
        };
        let value = landed(value, present, place);
        // A literal the place cannot hold is not a store that MAY fail but
        // one that always would: it is refused where it is lowered, as
        // `expression/literal-out-of-range` naming the literal ([`typed`]'s
        // rule for a literal inside an expression, here for one that is the
        // whole value). Reported as a hazard it would tell the author to
        // declare `may-fail`, after which the store fails on every call.
        if is_integer_literal(node) {
            return;
        }
        if value.is_some_and(|value| value.within(slot)) {
            let proof = Proof::Fits {
                lo: slot.lo,
                hi: slot.hi,
                scale: scale_of(place),
            };
            self.safe_at(node, expr, proof);
        } else {
            self.hazard_in(node, expr, spelling, HazardKind::DoesNotFit, place);
        }
    }

    /// `expr` as the typed tree the emitters lower, or `None` for one the
    /// typed pipeline refuses — that refusal is reported where it is lowered.
    ///
    /// Refused is what the validator path refuses before any backend lowers
    /// it ([`judged`]): a name nothing declares, and a literal the type it
    /// takes cannot hold. Either is a refusal of its own, and read as a value
    /// it would make the analysis report an operation it only failed to read
    /// (`reading + 300` is a literal out of `uint8`'s range, not an
    /// overflow).
    ///
    /// `place` is the type the value lands in, as it is where the value is
    /// lowered: an operation of literals takes its type from there
    /// (`expr::land_integers`), so `(1 << m) - 1` stored in a `uint64` is a
    /// `uint64` subtraction here as it is in every backend.
    fn typed(&self, expr: &str, place: Option<InferredType>) -> Option<TypedExpr> {
        let tree = self.typed_aside(expr, place);
        if tree.is_none() {
            self.untyped.set(true);
        }
        tree
    }

    /// `expr` typed as [`Self::typed`] types it, or `None` where the typed
    /// pipeline refuses it, the body still judged: for an expression the
    /// analysis writes itself to learn a range, which no author wrote and whose
    /// refusal is no refusal of the body. The element `xs[0]` of a list of
    /// records a `<sce:foreach>` walks is one: a record element is never read
    /// whole by index, and its item holds no integer range.
    fn typed_aside(&self, expr: &str, place: Option<InferredType>) -> Option<TypedExpr> {
        // Where the body has proven a value present, the expression is typed
        // with that fact ([`Self::proven`]); a scope that proves nothing is the
        // algorithm's own, read as it is.
        let proving;
        let ctx = if self.proven.is_empty() {
            self.ctx
        } else {
            proving = self.ctx.proving(self.proven.clone());
            &proving
        };
        let landing = Expected::Hint(place.unwrap_or(InferredType::Unknown));
        judged(expr, ctx, landing).ok()
    }

    fn hazard(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        kind: HazardKind,
    ) {
        self.hazard_in(node, expr, spelling, kind, node.ty);
    }

    /// Record `kind` at `node`, judged in `ty`.
    fn hazard_in(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        kind: HazardKind,
        ty: InferredType,
    ) {
        if !self.recording {
            return;
        }
        let already = self
            .found
            .iter()
            .any(|h| h.expr == expr && h.span == node.span && h.kind == kind);
        if !already {
            self.found.push(IntHazard {
                expr: expr.to_string(),
                span: node.span.clone(),
                spelling: spelling.cloned(),
                kind,
                ty,
            });
        }
    }

    /// Record that the operation `node` of `expr` cannot fail, on the
    /// reporting pass, as `proof` says ([`Proof`]): an arithmetic result
    /// lies in its type and, for a `/` or a `%`, its divisor is not 0 and
    /// does not divide the minimum by -1; an index lies inside its
    /// collection; a stored value lies in its place's type. An operation the
    /// parser placed nowhere is not recorded, and is never proven.
    fn safe_at(&mut self, node: &TypedExpr, expr: &str, proof: Proof) {
        if !self.recording {
            return;
        }
        if let Some(span) = &node.span {
            self.safe
                .insert((proof, expr.trim().to_string(), span.start, span.end));
        }
    }

    /// Record what `count`, the range of the count of the shift `node`,
    /// proves of it against the width of what it shifts — the least of what
    /// every pass over the stable ranges proved, as a hazard is recorded only
    /// on that pass. A shift the parser placed nowhere is not recorded: the
    /// emitters cannot find it, and judge it by its count's type.
    fn record_shift(&mut self, node: &TypedExpr, expr: &str, count: Interval) {
        if !self.recording {
            return;
        }
        let (Some(span), InferredType::Int { bits, .. }) =
            (node.span.clone(), node.ty.strip_quantity())
        else {
            return;
        };
        let known = if count.lo < 0 {
            ShiftCount::MayBeNegative
        } else if count.hi < i128::from(bits) {
            ShiftCount::BelowWidth
        } else {
            ShiftCount::NonNegative
        };
        let held = self
            .shifts
            .entry((expr.trim().to_string(), span.start, span.end))
            .or_insert(known);
        *held = (*held).min(known);
    }

    /// The range of the value of `node` where it is a literal of a decimal or an
    /// operation of decimals, recording every hazard in it (docs/adr/0162, D5):
    /// its coefficient at the scale of its type. An operation whose exact range
    /// this arithmetic cannot hold is not proven. `None` for any other node, a
    /// decimal that is a name or one of two values among them, which
    /// [`Self::eval`] reads as it reads an integer.
    fn eval_decimal(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) -> Option<Interval> {
        let ty = decimal_of(node.ty)?;
        let own = type_range(node.ty)?;
        if let Some((coefficient, _)) = decimal::adopted_literal(node) {
            return Some(Interval::point(coefficient));
        }
        let scale = u32::from(ty.scale());
        let mut proven = true;
        let exact = match &node.kind {
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => {
                let (v, _) = self.eval_number(operand, expr, spelling, env)?;
                Some(Interval {
                    lo: -v.hi,
                    hi: -v.lo,
                })
            }
            ExprKind::Binary {
                op: op @ (BinOp::Add | BinOp::Sub | BinOp::Mul),
                left,
                right,
            } => {
                let l = self.eval_number(left, expr, spelling, env)?;
                let r = self.eval_number(right, expr, spelling, env)?;
                if *op == BinOp::Mul {
                    product(l.0, r.0)
                } else {
                    rescaled(l.0, l.1, scale)
                        .zip(rescaled(r.0, r.1, scale))
                        .and_then(|(l, r)| {
                            let r = if *op == BinOp::Sub {
                                Interval {
                                    lo: -r.hi,
                                    hi: -r.lo,
                                }
                            } else {
                                r
                            };
                            Some(Interval {
                                lo: l.lo.checked_add(r.lo)?,
                                hi: l.hi.checked_add(r.hi)?,
                            })
                        })
                }
            }
            ExprKind::Decimal { op, operands } => match (op, operands.as_slice()) {
                (DecimalOp::Quantize(_), [x, ..]) => {
                    let (x, at) = self.eval_number(x, expr, spelling, env)?;
                    rescaled(x, at, scale)
                }
                (DecimalOp::RoundingMul(_), [a, b, ..]) => {
                    let (a, of_a) = self.eval_number(a, expr, spelling, env)?;
                    let (b, of_b) = self.eval_number(b, expr, spelling, env)?;
                    product(a, b).and_then(|exact| rescaled(exact, of_a + of_b, scale))
                }
                (DecimalOp::RoundingDiv(_), [a, b, ..]) => {
                    let (dividend, of_a) = self.eval_number(a, expr, spelling, env)?;
                    let (divisor, of_b) = self.eval_number(b, expr, spelling, env)?;
                    let guarded = name_of(b).is_some_and(|key| env.nonzero.contains(&key));
                    if divisor.contains(0) && !guarded {
                        self.hazard(node, expr, spelling, HazardKind::DivideByZero);
                        proven = false;
                    }
                    rounded_quotient(dividend, divisor, of_a, of_b, scale)
                }
                (DecimalOp::ToDecimal(_), [real, ..]) => {
                    self.eval(real, expr, spelling, env);
                    self.hazard(node, expr, spelling, HazardKind::NotFinite);
                    None
                }
                _ => return None,
            },
            _ => return None,
        };
        match exact {
            Some(range) if range.within(own) => {
                if proven {
                    self.safe_at(node, expr, Proof::Arithmetic);
                }
                Some(range)
            }
            _ => {
                self.hazard(node, expr, spelling, HazardKind::Overflow);
                Some(
                    exact
                        .map(|range| range.clamp(own))
                        .filter(|held| held.lo <= held.hi)
                        .unwrap_or(own),
                )
            }
        }
    }

    /// The range of `node`, an operand of an operation of decimals, and the scale
    /// it is at: a decimal's own, and 0 for an integer, which is the decimal of
    /// scale 0 its value is (docs/adr/0162, D3).
    fn eval_number(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) -> Option<(Interval, u32)> {
        let whole = type_range(InferredType::Decimal(decimal::operand_type(node)?))?;
        let value = self.eval(node, expr, spelling, env).unwrap_or(whole);
        Some((value, u32::from(scale_of(node.ty))))
    }

    /// The range of `node`'s value when it is an integer, recording every
    /// hazard in it.
    fn eval(
        &mut self,
        node: &TypedExpr,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) -> Option<Interval> {
        if let Some(range) = self.eval_decimal(node, expr, spelling, env) {
            return Some(range);
        }
        let own = type_range(node.ty);
        match &node.kind {
            ExprKind::NumberLit(text) => integer_literal(text).or(own),
            // A leading minus is part of the literal (SCE_FORGE.md §3.4): `-128`
            // is a value, though untyped, so a guard against it bounds what it
            // compares, as one against `127` does.
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } if is_integer_literal(node) => {
                let ExprKind::NumberLit(text) = &operand.kind else {
                    unreachable!("an integer literal's operand is its number");
                };
                integer_literal(text)
                    .map(|v| Interval {
                        lo: -v.hi,
                        hi: -v.lo,
                    })
                    .or(own)
            }
            ExprKind::Ident(name) | ExprKind::Raw(name) => env.vars.get(name).copied().or(own),
            // A field of an element read at an index, `xs[i].f` (SCE_FORGE.md
            // §4.12), is no name the analysis tracks: its value is its type's,
            // and the index it is read at is judged as any index is.
            ExprKind::Member { object, .. } if member_key(node).is_none() => {
                self.eval(object, expr, spelling, env);
                own
            }
            ExprKind::Member { .. } => member_key(node)
                .and_then(|k| env.vars.get(&k).copied())
                .or(own),
            ExprKind::Unary { op, operand } => {
                let v = self.eval(operand, expr, spelling, env);
                match op {
                    UnaryOp::Neg => {
                        let (Some(v), Some(own)) = (v, own) else {
                            return own;
                        };
                        let r = Interval {
                            lo: -v.hi,
                            hi: -v.lo,
                        };
                        if r.within(own) {
                            self.safe_at(node, expr, Proof::Arithmetic);
                        } else {
                            self.hazard(node, expr, spelling, HazardKind::Overflow);
                        }
                        Some(r.clamp(own))
                    }
                    UnaryOp::Pos => v.or(own),
                    UnaryOp::Not | UnaryOp::BitNot => own,
                }
            }
            // `a && b` evaluates `b` only where `a` held, and `a || b` only
            // where it did not: `(q < n) && data[q] !== 0` reads `data[q]`
            // under `q < n`.
            ExprKind::Binary {
                op: op @ (BinOp::And | BinOp::Or),
                left,
                right,
            } => {
                self.eval(left, expr, spelling, env);
                let right_env = self.narrowed(Some(left), env, *op == BinOp::And);
                if !right_env.unreachable {
                    self.eval(right, expr, spelling, &right_env);
                }
                own
            }
            ExprKind::Binary { op, left, right } => {
                let l = self.eval(left, expr, spelling, env);
                let r = self.eval(right, expr, spelling, env);
                let (Some(l), Some(r), Some(own)) = (l, r, own) else {
                    return own;
                };
                match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul => {
                        let mut result = arith(*op, l, r);
                        // A difference the ranges of its sides let leave its
                        // type is as narrow as what the facts that reach here
                        // prove of it: past `a <= b ||`, `a - b` is at least
                        // 1, whatever ranges `a` and `b` hold.
                        if *op == BinOp::Sub && !result.within(own) {
                            result = difference(env, left, right)
                                .map(|proven| result.clamp(proven))
                                .filter(|narrowed| narrowed.lo <= narrowed.hi)
                                .unwrap_or(result);
                        }
                        if result.within(own) {
                            self.safe_at(node, expr, Proof::Arithmetic);
                        } else {
                            self.hazard(node, expr, spelling, HazardKind::Overflow);
                        }
                        Some(result.clamp(own))
                    }
                    BinOp::Div | BinOp::Mod => {
                        let guarded = name_of(right).is_some_and(|k| env.nonzero.contains(&k));
                        let by_zero = r.contains(0) && !guarded;
                        let min_by_minus_one = own.lo < 0 && l.contains(own.lo) && r.contains(-1);
                        if by_zero {
                            self.hazard(node, expr, spelling, HazardKind::DivideByZero);
                        }
                        if min_by_minus_one {
                            self.hazard(node, expr, spelling, HazardKind::MinDividedByMinusOne);
                        }
                        if !by_zero && !min_by_minus_one {
                            self.safe_at(node, expr, Proof::Arithmetic);
                        }
                        Some(if *op == BinOp::Mod {
                            modulo_range(l, r).clamp(own)
                        } else {
                            quotient_range(l, r).map_or(own, |q| q.clamp(own))
                        })
                    }
                    // `x & m` with either side non-negative lies between 0 and
                    // that side: a masked value (`… & 0xFF`) stays in the mask.
                    BinOp::BitAnd if l.lo >= 0 || r.lo >= 0 => {
                        let hi = match (l.lo >= 0, r.lo >= 0) {
                            (true, true) => l.hi.min(r.hi),
                            (true, false) => l.hi,
                            _ => r.hi,
                        };
                        Some(Interval { lo: 0, hi }.clamp(own))
                    }
                    // A shift by a count at least 0 is its exact result
                    // reduced to the width of what it shifts and never fails
                    // (SCE_FORGE.md §3.4.1, "The width of a shift"); a count
                    // below 0 has no exact result, and fails as a divisor of
                    // 0 does. What the count is proven to be is kept for the
                    // emitters, which print the language's own operator only
                    // where it is proven below the width.
                    BinOp::Shl | BinOp::Shr | BinOp::UShr => {
                        if r.lo < 0 {
                            self.hazard_in(
                                node,
                                expr,
                                spelling,
                                HazardKind::NegativeShiftCount,
                                right.ty,
                            );
                        }
                        self.record_shift(node, expr, r);
                        // A right shift of a value at least 0 by a count at
                        // least 0 is the floor of the value over 2 to the
                        // count: it lies between the lowest value shifted by
                        // the most and the highest shifted by the least, and
                        // never past the value, so no reduction to the width
                        // moves it. A left shift, or a negative operand, is
                        // the whole type.
                        if matches!(op, BinOp::Shr | BinOp::UShr) && l.lo >= 0 && r.lo >= 0 {
                            let by = |count: i128| u32::try_from(count.min(127)).unwrap_or(127);
                            Some(
                                Interval {
                                    lo: l.lo >> by(r.hi),
                                    hi: l.hi >> by(r.lo),
                                }
                                .clamp(own),
                            )
                        } else {
                            Some(own)
                        }
                    }
                    // Bitwise operations keep the declared width's meaning and
                    // never fail; their value is the whole type.
                    _ => Some(own),
                }
            }
            // The value is one branch's, and each branch is reached only
            // where the test says so: `y >= 0 ? y : y - 399` subtracts from a
            // negative `y` alone. A branch no value reaches contributes
            // nothing — neither a range nor a hazard.
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.eval(condition, expr, spelling, env);
                let mut value: Option<Interval> = None;
                let mut every_branch_integer = true;
                for (branch, truth) in [(consequent, true), (alternate, false)] {
                    let branch_env = self.narrowed(Some(condition), env, truth);
                    if branch_env.unreachable {
                        continue;
                    }
                    let range = self
                        .eval(branch, expr, spelling, &branch_env)
                        .and_then(|v| landed(v, branch.ty, node.ty));
                    match range {
                        Some(v) => value = Some(value.map_or(v, |acc| acc.join(v))),
                        None => every_branch_integer = false,
                    }
                }
                match (value, own) {
                    (Some(v), Some(own)) if every_branch_integer => Some(v.clamp(own)),
                    // A conditional whose branches are untyped literals
                    // (`v === 62 ? 45 : 95`) has no type of its own: its value
                    // is the join of its branches, as a literal's is the literal,
                    // and a conditional around it reads that join, not nothing.
                    (Some(v), None) if every_branch_integer => Some(v),
                    _ => own,
                }
            }
            ExprKind::Call { callee, args, .. } if matches!(&callee.kind, ExprKind::Ident(n) | ExprKind::Raw(n) if n == "len") =>
            {
                for arg in args {
                    self.eval(arg, expr, spelling, env);
                }
                // The length contract (SCE_FORGE.md §3.4.1): no sequence an
                // algorithm reads holds more than `u32::MAX` elements, on
                // every backend, whatever width its own length type has. A
                // parameter that states the bound of what it takes, and a text
                // local, holds at most that bound (docs/adr/0192, D3).
                let stated = match args.as_slice() {
                    [arg] => collection_name_of(arg)
                        .and_then(|name| self.stated_lengths.get(&name).copied()),
                    _ => None,
                };
                let contract = Interval {
                    lo: 0,
                    hi: stated.unwrap_or(i128::from(u32::MAX)),
                };
                // What the conditions that reach here prove of the length
                // narrows it further: past `len(frame) >= 2`, it is at least 2.
                let known = match args.as_slice() {
                    [arg] => collection_name_of(arg).map(|c| {
                        let length = Term::Len(c.into());
                        let lo = entailed(env, &Term::Zero, &length)
                            .map_or(contract.lo, i128::saturating_neg);
                        let hi = entailed(env, &length, &Term::Zero).unwrap_or(contract.hi);
                        Interval { lo, hi }
                    }),
                    _ => None,
                }
                .map(|known| known.clamp(contract))
                .filter(|known| known.lo <= known.hi)
                .unwrap_or(contract);
                Some(own.map_or(known, |own| known.clamp(own)))
            }
            // A wrapping or saturating operation never fails (docs/adr/0063,
            // section 5): its value is the image of its operands' ranges
            // under the reduction it names, and only its operands can hold a
            // hazard. `max` and `min` never fail either: theirs is the
            // greater or the lesser of the operands' ranges, corner by corner.
            ExprKind::Total { op, left, right } => {
                let l = self.eval(left, expr, spelling, env);
                let r = right
                    .as_deref()
                    .map(|right| self.eval(right, expr, spelling, env));
                let own = own?;
                let l = l.unwrap_or(own);
                let r = match r {
                    Some(r) => r.unwrap_or(own),
                    None => Interval::point(0),
                };
                let (lo, hi) = op.image((own.lo, own.hi), (l.lo, l.hi), (r.lo, r.hi));
                Some(Interval { lo, hi })
            }
            // A decimal is no integer, and neither is what a conversion of one
            // makes; an operand of it may hold a hazard of its own.
            ExprKind::Decimal { operands, .. } => {
                for operand in operands {
                    self.eval(operand, expr, spelling, env);
                }
                None
            }
            // Each argument lands in its parameter's type, as a value lands
            // in a local's.
            // An index reads inside its collection only where it is at least
            // 0 and below the length: a build-time array's declared one, or
            // a length the facts that reach here hold the index below
            // ([`within_length`]): `i < len(a)` for `a[i]`,
            // `len(frame) > 1` for `frame[1]`, `n > 0` with `n = len(a)` for
            // `a[n - 1]`.
            ExprKind::Index { object, index } => {
                self.eval(object, expr, spelling, env);
                let i = self.eval(index, expr, spelling, env);
                let in_range = match collection_name_of(object) {
                    // A value read at a key of a map is read inside it where a
                    // guard holds the key (docs/adr/0108, D3 and D6).
                    Some(m) if self.is_keyed(&m) => {
                        name_of(index).is_some_and(|k| env.held_keys.contains(&(m.clone(), k)))
                    }
                    Some(c) => match self.arrays.get(&c) {
                        Some(len) => i.is_some_and(|i| i.lo >= 0 && i.hi < *len),
                        None => within_length(index, i, &c, env),
                    },
                    None => false,
                };
                if in_range {
                    self.safe_at(node, expr, Proof::Index);
                } else {
                    self.hazard_in(node, expr, spelling, HazardKind::IndexOutOfRange, index.ty);
                }
                own
            }
            ExprKind::Call { args, params, .. } if !params.is_empty() => {
                for (arg, param) in args.iter().zip(params) {
                    let value = self.eval(arg, expr, spelling, env);
                    self.fits(arg, expr, spelling, value, Some(*param));
                }
                own
            }
            _ => {
                for child in node.children() {
                    self.eval(child, expr, spelling, env);
                }
                own
            }
        }
    }

    /// `env` with the names `cond` compares narrowed to the ranges that make
    /// it `truth`, or a dead environment when no value can.
    fn narrowed(&mut self, cond: Option<&TypedExpr>, env: &Env, truth: bool) -> Env {
        let Some(cond) = cond else {
            return env.clone();
        };
        let recording = std::mem::replace(&mut self.recording, false);
        let (held, failed) = self.branches(cond, env);
        self.recording = recording;
        if truth {
            held
        } else {
            failed
        }
    }

    /// `env` where `cond` holds and where it does not, each narrowed to what
    /// the condition says there, or dead where no value can make it so. A
    /// conjunction holds where both sides do, its right side judged where the
    /// left held, and fails where the left failed or, past a left that held,
    /// where the right failed; a disjunction is its dual, and a negation swaps
    /// the two. Each side is read once, so a chain of `&&` costs its length.
    fn branches(&mut self, cond: &TypedExpr, env: &Env) -> (Env, Env) {
        if env.unreachable {
            return (env.clone(), env.clone());
        }
        match &cond.kind {
            ExprKind::Unary {
                op: UnaryOp::Not,
                operand,
            } => {
                let (held, failed) = self.branches(operand, env);
                (failed, held)
            }
            ExprKind::Binary {
                op: BinOp::And,
                left,
                right,
            } => {
                let (left_held, left_failed) = self.branches(left, env);
                let (held, right_failed) = self.branches(right, &left_held);
                (held, left_failed.join(&right_failed))
            }
            ExprKind::Binary {
                op: BinOp::Or,
                left,
                right,
            } => {
                let (left_held, left_failed) = self.branches(left, env);
                let (right_held, failed) = self.branches(right, &left_failed);
                (left_held.join(&right_held), failed)
            }
            _ => (
                self.narrow_atom(cond, env, true),
                self.narrow_atom(cond, env, false),
            ),
        }
    }

    /// `env` narrowed to where `cond`, a comparison or a `has()`, is `truth`;
    /// `env` itself for any other condition, which says nothing the analysis
    /// keeps.
    fn narrow_atom(&mut self, cond: &TypedExpr, env: &Env, truth: bool) -> Env {
        let mut out = env.clone();
        match &cond.kind {
            ExprKind::Binary {
                op:
                    op @ (BinOp::Lt
                    | BinOp::LtEq
                    | BinOp::Gt
                    | BinOp::GtEq
                    | BinOp::StrictEq
                    | BinOp::StrictNeq),
                left,
                right,
            } => {
                let op = if truth { *op } else { negate(*op) };
                // Narrow whichever side names a tracked value, against
                // the range of the other.
                // A decimal is compared by its number (docs/adr/0162, D2), so
                // the range is read at the scale of the side it narrows.
                let mut against = |this: &mut Self, side: &TypedExpr, other: &TypedExpr, op| {
                    let bound = name_of(side).zip(this.eval(other, "", None, &out));
                    if let Some((key, bound)) = bound {
                        if let Some(bound) = landed(bound, other.ty, side.ty) {
                            restrict(&mut out, &key, op, bound);
                        }
                    }
                };
                against(self, left, right, op);
                against(self, right, left, flip(op));
                if !out.unreachable {
                    compare(&mut out, left, op, right);
                }
            }
            // `has(m, k)` where it is true: the value at `k` is held by `m`
            // (docs/adr/0108, D3), so a read of `m[k]` there reads inside it.
            ExprKind::Call { callee, args, .. } if truth && args.len() == 2 => {
                let is_has = matches!(&callee.kind, ExprKind::Ident(n) if n == "has");
                let held = name_of(&args[0])
                    .filter(|map| self.is_keyed(map))
                    .zip(name_of(&args[1]));
                if let (true, Some(pair)) = (is_has, held) {
                    out.held_keys.insert(pair);
                }
            }
            _ => {}
        }
        out
    }

    /// Whether `name` is a map or a set the scope holds (docs/adr/0108, D5).
    fn is_keyed(&self, name: &str) -> bool {
        self.ctx
            .value_of(name)
            .is_some_and(|place| place.is_keyed())
    }

    /// Record what storing `expr` in `name` makes `name` against the values
    /// the zone relates — computed from the facts that held before the store,
    /// which then stop holding of `name`. A store of `name` plus a constant
    /// (`i = i + 1`) moves every bound on it by that constant; a store of
    /// another term plus a constant (`n = len(a)`, `back = t - 16`) makes
    /// `name` exactly that; any other value is related to nothing. A
    /// collection stored anew holds a length nothing here relates but that it
    /// is at least 0.
    fn relate_store(&mut self, env: &mut Env, name: &str, expr: &str) {
        // A decimal is no whole number, so it is related to nothing, an integer
        // stored in one among them.
        let place = self.declared_type(name);
        let form = if place.is_some_and(|ty| decimal_of(ty.unwrap_optional()).is_some()) {
            None
        } else {
            self.typed(expr, place).and_then(|tree| linear_form(&tree))
        };
        let me = Term::Name(name.into());
        match form {
            Some((term, k)) if term == me => {
                env.shift(&me, k);
                env.held_keys
                    .retain(|(map, key)| map != name && key != name);
            }
            form => {
                env.forget_relations(name);
                if let Some((term, k)) = form {
                    env.constrain(&me, &term, k);
                    if let Some(minus_k) = k.checked_neg() {
                        env.constrain(&term, &me, minus_k);
                    }
                }
                if self.declared_type(name).as_ref().is_some_and(is_sequence) {
                    env.admit(&Term::Len(name.into()));
                }
            }
        }
    }

    /// Judge `expr`, stored whole in the local `local`, as [`Self::judge_whole`]
    /// judges it at `env`, the facts before the store, and answer the most
    /// bytes the local then holds: its bound, which a value not proven within
    /// it is held to when the body runs or refused by, or less where the value
    /// is proven shorter. `None` for a local that holds no text whole, a
    /// field of a record among them.
    fn stored_whole(
        &mut self,
        local: &str,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) -> Option<i128> {
        let bound = *self.locals.get(local)?;
        let place = WholeValue::Local(local.to_string());
        let most = self.judge_whole(place, bound, expr, spelling, env);
        match (bound, most) {
            (Some(bound), Some(most)) => Some(bound.min(most)),
            (bound, most) => bound.or(most),
        }
    }

    /// Hold the length of the value the local `local` was just given to
    /// `most` ([`Self::stored_whole`]): a text's own, or the present value's
    /// of an optional local, an absent one having none.
    fn hold_whole(&self, env: &mut Env, local: &str, most: Option<i128>) {
        let Some(most) = most else {
            return;
        };
        let held = match self.declared_type(local) {
            Some(InferredType::Optional(_)) => present_value_path(local),
            _ => local.to_string(),
        };
        env.constrain(&Term::Len(held.into()), &Term::Zero, most);
    }

    /// The most bytes the value `expr` holds at `env` ([`Self::most_bytes`]),
    /// `None` where nothing bounds it, and, on the reporting pass, whether that
    /// is within `bound`, the most the place `place` it is stored in whole
    /// holds: recorded where it is not proven to be, and, for a local, where
    /// it is ([`HeldStores`]).
    fn judge_whole(
        &mut self,
        place: WholeValue,
        bound: Option<i128>,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) -> Option<i128> {
        let landing = match &place {
            WholeValue::Local(name) => self.declared_type(name),
            WholeValue::Returned => None,
        };
        let tree = self.typed(expr, landing)?;
        let holds = self.most_bytes(&tree, env);
        let most = holds.bounded().map(i128::from);
        if !self.recording || env.unreachable {
            return most;
        }
        let proven = bound.zip(most).is_some_and(|(bound, most)| most <= bound);
        match place {
            WholeValue::Local(name) if proven => {
                self.held.insert((name, expr.trim().to_string()));
            }
            WholeValue::Returned if proven => {}
            place => {
                let already = self
                    .stores
                    .iter()
                    .any(|store| store.place == place && store.expr == expr);
                if !already {
                    self.stores.push(UnprovenStore {
                        expr: expr.to_string(),
                        spelling: spelling.cloned(),
                        place,
                        bound,
                        holds,
                    });
                }
            }
        }
        most
    }

    /// The most bytes the text or byte string `node` denotes at `env`, the
    /// present one of an optional value, an absent one holding none: the bound
    /// its places, literals and calls give it ([`present_bound`]), or what the
    /// facts at `env` prove of the length of the name it reads, whichever is
    /// less. A conditional holds what the arm its test takes does, each read
    /// where the test took it; a concatenation, and `x ?? d`, what their
    /// operands do, so a fact about one bounds the whole.
    fn most_bytes(&mut self, node: &TypedExpr, env: &Env) -> TextBound {
        match &node.kind {
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let mut most = TextBound::Bounded(0);
                for (arm, truth) in [(consequent, true), (alternate, false)] {
                    let taken = self.narrowed(Some(condition), env, truth);
                    if !taken.unreachable {
                        most = most.larger(self.most_bytes(arm, &taken));
                    }
                }
                most
            }
            ExprKind::Binary {
                op: BinOp::Coalesce,
                left,
                right,
            } => self
                .most_bytes(left, env)
                .larger(self.most_bytes(right, env)),
            ExprKind::Binary { op, left, right }
                if is_string_concatenation(*op, left.ty, right.ty) =>
            {
                self.most_bytes(left, env).plus(self.most_bytes(right, env))
            }
            ExprKind::NullLit => TextBound::Bounded(0),
            _ => {
                let read = match node.ty {
                    InferredType::Optional(_) => {
                        name_of(node).map(|name| present_value_path(&name))
                    }
                    _ => collection_name_of(node),
                };
                let proven = read
                    .and_then(|name| entailed(env, &Term::Len(name.into()), &Term::Zero))
                    .and_then(|most| u64::try_from(most.max(0)).ok());
                // The present value a test proves is read of the element it
                // is, as [`Self::typed_aside`] types it.
                let proving;
                let ctx = if self.proven.is_empty() {
                    self.ctx
                } else {
                    proving = self.ctx.proving(self.proven.clone());
                    &proving
                };
                match (present_bound(node, ctx), proven) {
                    (TextBound::Bounded(stated), Some(proven)) => {
                        TextBound::Bounded(stated.min(proven))
                    }
                    (TextBound::Unbounded(_), Some(proven)) => TextBound::Bounded(proven),
                    (stated, None) => stated,
                }
            }
        }
    }

    /// How much an append of `expr`, of the range `value` where it is an
    /// integer, adds to `target` at `env`, at least and at most (`None`
    /// where nothing here bounds it): one element of a list; one byte of a
    /// byte buffer for a byte; the UTF-8 bytes of a code point a text buffer
    /// takes, one to four as its range says; and the bytes of a text or a
    /// byte string, appended whole ([`byte_length`]), at most the bound its
    /// callee's return states where it is the value a call answers
    /// (docs/adr/0210, D4; the encode of a codec, docs/adr/0205). What the
    /// buffer does not take is refused by its type where the append is
    /// lowered, and adds nothing known here.
    fn appended_length(
        &self,
        target: &str,
        expr: &str,
        value: Option<Interval>,
        env: &Env,
    ) -> (i128, Option<i128>) {
        let buffer = self.declared_type(target);
        if matches!(
            buffer,
            Some(InferredType::List(_) | InferredType::ListBuffer(_))
        ) {
            return (1, Some(1));
        }
        let Some(tree) = self.typed(expr, None) else {
            return (0, None);
        };
        match (buffer, tree.ty) {
            (
                Some(InferredType::BytesBuffer),
                InferredType::Int { .. } | InferredType::UntypedInt,
            ) => (1, Some(1)),
            (Some(InferredType::TextBuffer), ty) if ty.is_code_point() => {
                (1, Some(value.map_or(4, |v| utf8_width(v.hi))))
            }
            (
                Some(InferredType::BytesBuffer | InferredType::TextBuffer),
                InferredType::Str | InferredType::Bytes,
            ) => match crate::forge::text_bound::called_bound(&tree, self.ctx) {
                // A callee builds at most the bound its return states and
                // may build nothing, so that is all a call adds, whatever
                // room the lowering hands the callee.
                Some(most) => (0, Some(i128::from(most))),
                None => byte_length(&tree, env),
            },
            _ => (0, None),
        }
    }

    /// On the reporting pass, record the append of `expr` to `buffer` where
    /// the length the buffer reaches at `env`, past the append, is not proven
    /// within the capacity its type states (SCE_FORGE.md §4.12). A buffer the
    /// body does not declare is no buffer, and is refused where the append is
    /// lowered (`algorithm/append-target-not-buffer`).
    fn judge_capacity(
        &mut self,
        buffer: &str,
        expr: &str,
        spelling: Option<&AttributeSpelling>,
        env: &Env,
    ) {
        if !self.recording || env.unreachable {
            return;
        }
        let Some(capacity) = self.capacities.get(buffer).copied() else {
            return;
        };
        let reached = entailed(env, &Term::Len(buffer.into()), &Term::Zero);
        if capacity
            .zip(reached)
            .is_some_and(|(capacity, reached)| reached <= capacity)
        {
            return;
        }
        if self
            .appends
            .iter()
            .any(|append| append.expr == expr && append.buffer == buffer)
        {
            return;
        }
        let list = matches!(
            self.declared_type(buffer),
            Some(InferredType::List(_) | InferredType::ListBuffer(_))
        );
        let unit = if list { "elements" } else { "bytes" };
        self.appends.push(UnprovenAppend {
            expr: expr.to_string(),
            spelling: spelling.cloned(),
            buffer: buffer.to_string(),
            unit,
            list,
            capacity,
            reached,
        });
    }
}

/// How many bytes the text or byte string `node` holds at `env`, at least
/// and at most (`None` where nothing here bounds it): a literal's own, a
/// name's as the facts bound its length (the bytes `len` of a text counts,
/// docs/adr/0187, D1), and the fewest and the most of the two arms of a
/// conditional.
fn byte_length(node: &TypedExpr, env: &Env) -> (i128, Option<i128>) {
    let exactly = |n: usize| {
        let n = i128::try_from(n).unwrap_or(i128::MAX);
        (n, Some(n))
    };
    match &node.kind {
        ExprKind::StringLit { value } => exactly(value.len()),
        ExprKind::BytesLit { bytes } => exactly(bytes.len()),
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => {
            let (least_then, most_then) = byte_length(consequent, env);
            let (least_else, most_else) = byte_length(alternate, env);
            (
                least_then.min(least_else),
                most_then.zip(most_else).map(|(a, b)| a.max(b)),
            )
        }
        _ => match collection_name_of(node) {
            Some(name) => {
                let length = Term::Len(name.into());
                let least =
                    entailed(env, &Term::Zero, &length).map_or(0, |d| d.saturating_neg().max(0));
                (least, entailed(env, &length, &Term::Zero))
            }
            None => (0, None),
        },
    }
}

/// How many bytes UTF-8 encodes a code point of at most `most` in: one below
/// U+0080, two below U+0800, three below U+10000 and four past it (RFC 3629,
/// section 3). A code point that is no scalar value fails, or, where the
/// analysis proved none is met, is written as U+FFFD, three bytes, which no
/// bound here undercounts.
fn utf8_width(most: i128) -> i128 {
    if most < 0x80 {
        1
    } else if most < 0x800 {
        2
    } else if most < 0x1_0000 {
        3
    } else {
        4
    }
}

/// Where `stmt` stands in the body the analysis judges, which a loop's kept
/// head is found by ([`Analysis::kept_head`]): the body is borrowed for the
/// whole analysis, so each statement keeps its place.
fn place_of(stmt: &AlgorithmStmt) -> usize {
    std::ptr::from_ref(stmt) as usize
}

/// `node` as a term plus a constant, when it is one: an integer literal is
/// `0` plus itself, a name or `len(xs)` is itself plus 0, and `e + k`,
/// `k + e` and `e - k`, `k` a constant, move `e`'s constant by `k`. The
/// form is the exact value wherever the operations in it did not fail, which
/// is every place a value of it is read: one that can fail is a hazard of its
/// own.
fn linear_form(node: &TypedExpr) -> Option<(Term, i128)> {
    if !node.ty.is_integer_like() {
        return None;
    }
    match &node.kind {
        ExprKind::NumberLit(text) => integer_literal(text).map(|v| (Term::Zero, v.lo)),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match &operand.kind {
            ExprKind::NumberLit(text) => integer_literal(text)?
                .lo
                .checked_neg()
                .map(|v| (Term::Zero, v)),
            _ => None,
        },
        ExprKind::Unary {
            op: UnaryOp::Pos,
            operand,
        } => linear_form(operand),
        ExprKind::Ident(_) | ExprKind::Raw(_) | ExprKind::Member { .. } => {
            name_of(node).map(|name| (Term::Name(name.into()), 0))
        }
        ExprKind::Call { callee, args, .. } if matches!(&callee.kind, ExprKind::Ident(n) | ExprKind::Raw(n) if n == "len") => {
            match args.as_slice() {
                [arg] => collection_name_of(arg).map(|c| (Term::Len(c.into()), 0)),
                _ => None,
            }
        }
        ExprKind::Binary {
            op: BinOp::Add,
            left,
            right,
        } => match (linear_form(left)?, linear_form(right)?) {
            ((Term::Zero, k), (term, j)) | ((term, j), (Term::Zero, k)) => {
                Some((term, j.checked_add(k)?))
            }
            _ => None,
        },
        ExprKind::Binary {
            op: BinOp::Sub,
            left,
            right,
        } => match (linear_form(left)?, linear_form(right)?) {
            ((term, j), (Term::Zero, k)) => Some((term, j.checked_sub(k)?)),
            _ => None,
        },
        _ => None,
    }
}

/// A bound no execution reaches: what the facts of a point that contradict one
/// another prove of a difference, below every bound of values an execution
/// holds and with room to be added to.
const CONTRADICTED: i128 = i128::MIN / 4;

/// The least bound the facts at `env` prove on `a - b`, `None` when none
/// does: the shortest path to `a` from `b` (Bellman-Ford), each bound
/// `x - y <= c` of the zone an edge from `y` to `x` of weight `c`, and each
/// tracked name's range two edges against 0 — so a range and a bound combine
/// (`i` in `0..3` and `len(a) >= 4` prove `i - len(a) <= -1`). A point the
/// zone and the ranges together contradict is reached by no execution, and
/// what is answered there is never wrong.
fn entailed(env: &Env, a: &Term, b: &Term) -> Option<i128> {
    if a == b {
        return Some(0);
    }
    let zone = &env.rel;
    let terms = zone.terms.len();
    let range_of = |term: &Term| match term {
        Term::Name(name) => env.vars.get(&**name).copied(),
        Term::Zero | Term::Len(_) => None,
    };
    // A node for each term of the zone, and one for 0 where the zone has no
    // place for it. A name the zone has no place for is related to 0 alone, by
    // its range, so it is a node only where the path starts or ends.
    let zero = zone.place(&Term::Zero).unwrap_or(terms);
    let ranges: Vec<(usize, Interval)> = zone
        .terms
        .iter()
        .enumerate()
        .filter_map(|(at, term)| range_of(term).map(|range| (at, range)))
        .collect();
    let node = |term: &Term| match term {
        Term::Zero => Some(zero),
        Term::Name(_) | Term::Len(_) => zone.place(term),
    };
    let mut reached = vec![UNBOUNDED; terms + 1];
    match node(b) {
        Some(at) => reached[at] = 0,
        None => reached[zero] = range_of(b)?.lo.saturating_neg(),
    }
    // One round over every edge, each bound no lower than `least`: whether it
    // lowered one, which is then `lowered(it)`.
    let round = |reached: &mut Vec<i128>, lowered: &dyn Fn(i128) -> i128| {
        let mut changed = false;
        let mut step = |reached: &mut Vec<i128>, from: usize, to: usize, weight: i128| {
            let found = through(reached[from], weight).max(CONTRADICTED);
            if found < reached[to] {
                reached[to] = lowered(found);
                changed = true;
            }
        };
        for to in 0..terms {
            for from in 0..terms {
                step(reached, from, to, zone.at(to, from));
            }
        }
        for &(name, range) in &ranges {
            step(reached, zero, name, range.hi);
            step(reached, name, zero, range.lo.saturating_neg());
        }
        changed
    };
    // A shortest path visits each term once, so the rounds that lower a bound are
    // no more than the terms; the zone is closed but for what a widening
    // dropped, so most paths are a hop or two and the rounds stop as soon as
    // one changes nothing. A bound still lowered past them lies on a cycle that
    // lowers it for ever, where the facts contradict one another, and so does
    // every bound reached from it.
    let mut settled = false;
    for _ in 0..=terms {
        if !round(&mut reached, &|found| found) {
            settled = true;
            break;
        }
    }
    if !settled {
        while round(&mut reached, &|_| CONTRADICTED) {}
    }
    let held = match node(a) {
        Some(at) => reached[at],
        None => through(reached[zero], range_of(a)?.hi),
    };
    (held != UNBOUNDED).then_some(held)
}

/// What the facts at `env` prove of `left - right` where each side is a term
/// plus a constant ([`linear_form`]): at most the bound the zone and the
/// ranges entail on the difference of the terms, and at least the negation of
/// the one on its reverse, each moved by the constants. An end nothing bounds
/// is the widest an `i128` holds. `None` where neither side is such a form.
fn difference(env: &Env, left: &TypedExpr, right: &TypedExpr) -> Option<Interval> {
    let ((lt, lk), (rt, rk)) = (linear_form(left)?, linear_form(right)?);
    let shift = lk.checked_sub(rk)?;
    let hi = entailed(env, &lt, &rt).and_then(|d| d.checked_add(shift));
    let lo = entailed(env, &rt, &lt)
        .and_then(i128::checked_neg)
        .and_then(|d| d.checked_add(shift));
    (hi.is_some() || lo.is_some()).then_some(Interval {
        lo: lo.unwrap_or(i128::MIN),
        hi: hi.unwrap_or(i128::MAX),
    })
}

/// Whether `index`, whose range is `range`, is proven inside `collection` at
/// `env`: at least 0, and below `len(collection)` by what the facts entail —
/// for an index that is a term plus a constant (`i`, `1`, `t - 16`), by the
/// bound on that term against the length; for any other, by the top of its
/// range against the least the length is known to hold.
fn within_length(index: &TypedExpr, range: Option<Interval>, collection: &str, env: &Env) -> bool {
    let length = Term::Len(collection.into());
    let at_least_zero = range.is_some_and(|r| r.lo >= 0);
    match linear_form(index) {
        Some((term, k)) => {
            let below = entailed(env, &term, &length).is_some_and(|d| d.saturating_add(k) <= -1);
            let non_negative =
                at_least_zero || entailed(env, &Term::Zero, &term).is_some_and(|d| d <= k);
            below && non_negative
        }
        None => {
            at_least_zero
                && range.is_some_and(|r| {
                    entailed(env, &Term::Zero, &length)
                        .is_some_and(|d| r.hi.saturating_add(d) <= -1)
                })
        }
    }
}

/// Record what the comparison `left op right`, held, says of the difference
/// of its sides when each is a term plus a constant ([`linear_form`]): `l - r`
/// is at most -1 under `<`, at most 0 under `<=`, at least 1 under `>`, at
/// least 0 under `>=`, and 0 under `===`; under `!==`, a side already known
/// at least the other is above it (`len(a) !== 0` makes `len(a)` at least
/// 1). Both operand orders, and `k + 1` forms, are one difference.
fn compare(env: &mut Env, left: &TypedExpr, op: BinOp, right: &TypedExpr) {
    let (Some((lt, lk)), Some((rt, rk))) = (linear_form(left), linear_form(right)) else {
        return;
    };
    // `l - r <= d` is `lt - rt <= d - lk + rk`, and `l - r >= d` is
    // `rt - lt <= lk - rk - d`.
    let at_most = |env: &mut Env, d: i128| {
        if let Some(c) = d.checked_sub(lk).and_then(|c| c.checked_add(rk)) {
            env.constrain(&lt, &rt, c);
        }
    };
    let at_least = |env: &mut Env, d: i128| {
        if let Some(c) = lk.checked_sub(rk).and_then(|c| c.checked_sub(d)) {
            env.constrain(&rt, &lt, c);
        }
    };
    match op {
        BinOp::Lt => at_most(env, -1),
        BinOp::LtEq => at_most(env, 0),
        BinOp::Gt => at_least(env, 1),
        BinOp::GtEq => at_least(env, 0),
        BinOp::StrictEq => {
            at_most(env, 0);
            at_least(env, 0);
        }
        BinOp::StrictNeq => {
            // `r - l` is at most `(rt - lt) + rk - lk`, and `l - r` at most
            // `(lt - rt) + lk - rk`.
            let at_most_zero = |d: i128, plus: i128, minus: i128| {
                d.saturating_add(plus).saturating_sub(minus) <= 0
            };
            if entailed(env, &rt, &lt).is_some_and(|d| at_most_zero(d, rk, lk)) {
                at_least(env, 1);
            } else if entailed(env, &lt, &rt).is_some_and(|d| at_most_zero(d, lk, rk)) {
                at_most(env, -1);
            }
        }
        _ => {}
    }
}

/// The exact range of `l op r` for `+ - *`, a superset of it where a
/// product of two `uint64` ranges leaves `i128` ([`ring_ops::exact_range`]).
fn arith(op: BinOp, l: Interval, r: Interval) -> Interval {
    let op = match op {
        BinOp::Add => RingOp::Add,
        BinOp::Sub => RingOp::Sub,
        _ => RingOp::Mul,
    };
    let (lo, hi) = ring_ops::exact_range(op, (l.lo, l.hi), (r.lo, r.hi));
    Interval { lo, hi }
}

/// The exact range of the products of two coefficients, which is one of the
/// products of the ends; `None` where one is past what an `i128` holds.
fn product(l: Interval, r: Interval) -> Option<Interval> {
    let mut ends = [(l.lo, r.lo), (l.lo, r.hi), (l.hi, r.lo), (l.hi, r.hi)]
        .into_iter()
        .map(|(a, b)| a.checked_mul(b));
    let first = Interval::point(ends.next()??);
    ends.try_fold(first, |range, end| Some(range.join(Interval::point(end?))))
}

/// The range of `dividend / divisor` rounded to the scale `to` by any mode, the
/// two at the scales `of_dividend` and `of_divisor` (docs/adr/0162, D4): no
/// further from zero than the largest dividend over the least divisor that is
/// not zero. `None` where that is past what an `i128` holds.
fn rounded_quotient(
    dividend: Interval,
    divisor: Interval,
    of_dividend: u32,
    of_divisor: u32,
    to: u32,
) -> Option<Interval> {
    let largest = dividend.lo.abs().max(dividend.hi.abs());
    let least = if divisor.contains(0) {
        1
    } else {
        divisor.lo.abs().min(divisor.hi.abs())
    };
    // The coefficients' quotient times 10 to the raise, less the drop.
    let (raise, drop) = (to + of_divisor, of_dividend);
    let (over, under) = if raise >= drop {
        let raised = 10i128
            .checked_pow(raise - drop)
            .and_then(|power| largest.checked_mul(power))?;
        (raised, least)
    } else {
        let dropped = 10i128
            .checked_pow(drop - raise)
            .and_then(|power| least.checked_mul(power))
            .unwrap_or(i128::MAX);
        (largest, dropped)
    };
    let most = over / under + i128::from(over % under != 0);
    let positive = dividend.lo >= 0 && divisor.lo >= 0;
    Some(Interval {
        lo: if positive { 0 } else { -most },
        hi: most,
    })
}

/// The exact range of the truncated quotient `l / r`, or `None` when the
/// divisor's range holds zero.
///
/// With the divisor's sign fixed, the quotient moves monotonically with
/// each operand, so its extremes are at the corners. A divisor range that
/// holds zero (a guarded one, which may still hold both signs) has no such
/// corners, and the caller keeps the whole type.
fn quotient_range(l: Interval, r: Interval) -> Option<Interval> {
    if r.contains(0) {
        return None;
    }
    let quotients = [l.lo / r.lo, l.lo / r.hi, l.hi / r.lo, l.hi / r.hi];
    Some(Interval {
        lo: *quotients.iter().min()?,
        hi: *quotients.iter().max()?,
    })
}

/// A range the remainder `l % r` lies in: less than the largest divisor in
/// magnitude, with the dividend's sign (truncated division, as every backend
/// performs it).
fn modulo_range(l: Interval, r: Interval) -> Interval {
    let m = r.lo.abs().max(r.hi.abs()).max(1) - 1;
    let lo = if l.lo < 0 { -m.min(-l.lo) } else { 0 };
    let hi = if l.hi > 0 { m.min(l.hi) } else { 0 };
    Interval { lo, hi }
}

/// An integer literal's value; `None` for a real one.
fn integer_literal(text: &str) -> Option<Interval> {
    let t = text.replace('_', "");
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i128::from_str_radix(h, 16).ok()?
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i128::from_str_radix(b, 2).ok()?
    } else if let Some(o) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        i128::from_str_radix(o, 8).ok()?
    } else {
        t.parse::<i128>().ok()?
    };
    Some(Interval::point(v))
}

/// The key a tracked value is stored under: a bare name, or `object.field`.
fn name_of(node: &TypedExpr) -> Option<String> {
    match &node.kind {
        ExprKind::Ident(n) | ExprKind::Raw(n) => Some(n.clone()),
        ExprKind::Member { .. } => member_key(node),
        _ => None,
    }
}

/// The name of the collection an index reads: the name of a list, a byte
/// string or a table, and of a text read at an index through its byte view,
/// which is as long as the bytes `len` of the text counts (docs/adr/0187, D1),
/// so an index proved below that length is inside the view.
fn collection_name_of(node: &TypedExpr) -> Option<String> {
    match &node.kind {
        ExprKind::BytesView { source, .. } => name_of(source),
        _ => name_of(node),
    }
}

fn member_key(node: &TypedExpr) -> Option<String> {
    let ExprKind::Member { object, property } = &node.kind else {
        return None;
    };
    Some(format!("{}.{property}", name_of(object)?))
}

fn negate(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::GtEq,
        BinOp::LtEq => BinOp::Gt,
        BinOp::Gt => BinOp::LtEq,
        BinOp::GtEq => BinOp::Lt,
        BinOp::StrictEq => BinOp::StrictNeq,
        BinOp::StrictNeq => BinOp::StrictEq,
        other => other,
    }
}

/// `a op b` restated as `b op' a`.
fn flip(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::LtEq => BinOp::GtEq,
        BinOp::Gt => BinOp::Lt,
        BinOp::GtEq => BinOp::LtEq,
        other => other,
    }
}

/// Narrow `key` to the values for which `key op bound` can hold.
fn restrict(env: &mut Env, key: &str, op: BinOp, bound: Interval) {
    if op == BinOp::StrictNeq && bound == Interval::point(0) {
        env.nonzero.insert(key.to_string());
    }
    let Some(cur) = env.vars.get(key).copied() else {
        return;
    };
    let next = match op {
        BinOp::Lt => Interval {
            lo: cur.lo,
            hi: cur.hi.min(bound.hi - 1),
        },
        BinOp::LtEq => Interval {
            lo: cur.lo,
            hi: cur.hi.min(bound.hi),
        },
        BinOp::Gt => Interval {
            lo: cur.lo.max(bound.lo + 1),
            hi: cur.hi,
        },
        BinOp::GtEq => Interval {
            lo: cur.lo.max(bound.lo),
            hi: cur.hi,
        },
        BinOp::StrictEq => cur.clamp(bound),
        // `!==` narrows only a bound equal to an end of the range.
        BinOp::StrictNeq if bound.lo == bound.hi => {
            if bound.lo == cur.lo {
                Interval {
                    lo: cur.lo + 1,
                    hi: cur.hi,
                }
            } else if bound.hi == cur.hi {
                Interval {
                    lo: cur.lo,
                    hi: cur.hi - 1,
                }
            } else {
                cur
            }
        }
        _ => cur,
    };
    if next.lo > next.hi {
        *env = Env::dead();
    } else {
        env.vars.insert(key.to_string(), next);
    }
}

impl HazardKind {
    /// What the operation can do, as the refusal says it.
    pub(crate) fn described(self) -> &'static str {
        match self {
            HazardKind::Overflow => "overflow",
            HazardKind::DivideByZero => "divide by zero",
            HazardKind::MinDividedByMinusOne => "divide the minimum by -1",
            HazardKind::DoesNotFit => "leave the type it is stored in",
            HazardKind::IndexOutOfRange => "read outside its collection",
            HazardKind::NegativeShiftCount => "shift by a count below 0",
            HazardKind::NotAScalarValue => "append a code point that is no Unicode scalar value",
            HazardKind::NotFinite => "take a value that is no finite number",
        }
    }
}

/// The integer arithmetic contract, enforced (SCE_FORGE.md §3.4.1): an
/// algorithm that does not declare `may-fail` is refused at the first
/// operation the analysis cannot prove safe, and then at the first append to a
/// list it cannot prove within the list's bound, or, where it returns a byte
/// string, at the first append to any buffer it cannot prove within the
/// buffer's capacity ([`appends_within_capacity`]), and then at the first text
/// it stores whole and cannot prove within the bound of the place
/// ([`stores_within_bounds`]).
///
/// Judged before any backend renders, against the scope the renderer lowers
/// the body in ([`AlgorithmTypes`](crate::forge::algorithm_types::AlgorithmTypes)), so
/// every backend and `check` refuse the same documents, and the renderer asks
/// the same judgement and is given it ([`INT_RANGES`]). A `may-fail`
/// algorithm is refused at an optional text or byte string it returns alone:
/// an operation or a store of its body the analysis could not prove is checked
/// when it runs, and one it proved keeps the form it has in a body that
/// declares no failure ([`body_proofs`]).
pub(crate) fn check(
    m: &crate::forge::model::AlgorithmModel,
    imports: &[crate::forge::import_context::ImportContext],
) -> Result<(), crate::forge::error::ForgeError> {
    use crate::forge::error::ValidationError;
    use crate::forge::expression_site::ExpressionSite;
    if m.signature.may_fail && returned_optional_bound(m.signature.return_type.as_ref()).is_none() {
        return Ok(());
    }
    let types = crate::forge::algorithm_types::AlgorithmTypes::collect(m, imports)?;
    let ctx = types.type_ctx(m, imports);
    // A body the typed pipeline refuses somewhere is not judged here: its
    // refusal is raised where that expression is lowered.
    let Some(judgement) = judge_algorithm(m, &ctx) else {
        return Ok(());
    };
    if m.signature.may_fail {
        return stores_within_bounds(m, &judgement.stores);
    }
    let Some(first) = judgement.hazards.first() else {
        appends_within_capacity(m, &judgement.appends)?;
        return stores_within_bounds(m, &judgement.stores);
    };
    let at = ExpressionSite::new(&first.expr, first.spelling.as_ref()).locate(first.span.clone());
    // The operation as written; the parsed text of it when the attribute
    // cannot say (text over several rows), and the whole expression when
    // the parser recorded no range.
    let trimmed = first.expr.trim();
    let operation = at.observed().unwrap_or_else(|| {
        first
            .span
            .clone()
            .and_then(|span| trimmed.get(span))
            .unwrap_or(trimmed)
            .to_string()
    });
    let refusal: crate::forge::error::ForgeError =
        ValidationError::AlgorithmUndeclaredIntegerFailure {
            algorithm: m.name.clone(),
            operation,
            hazard: first.kind.described().to_string(),
            ty: first.ty.describe(),
            observed: at.observed(),
        }
        .into();
    Err(at.place(refusal))
}

/// The byte-buffer-build contract, enforced (SCE_FORGE.md §4.12): an
/// algorithm that returns a byte string or a list and does not declare
/// `may-fail` ([`appends_are_proven`]) is refused at the first of `unproven`, the
/// appends of its body the analysis could not prove within their buffer's
/// capacity, and any algorithm that does not declare it at the first of them
/// that appends to a list ([`list_appends_are_proven`]), placed at the
/// appended expression as written. Its signature states no failure, so no
/// backend may answer one: every such append is proven, or the algorithm is
/// not written.
fn appends_within_capacity(
    m: &crate::forge::model::AlgorithmModel,
    unproven: &[UnprovenAppend],
) -> Result<(), crate::forge::error::ForgeError> {
    use crate::forge::error::ValidationError;
    use crate::forge::expression_site::ExpressionSite;
    let every = appends_are_proven(m.signature.may_fail, m.signature.return_type.as_ref());
    let lists = list_appends_are_proven(m.signature.may_fail);
    let Some(first) = unproven
        .iter()
        .find(|append| every || (lists && append.list))
    else {
        return Ok(());
    };
    let appended = first.expr.trim();
    let at =
        ExpressionSite::new(&first.expr, first.spelling.as_ref()).locate(Some(0..appended.len()));
    let capacity = match first.capacity {
        Some(n) => format!("its {n} {}", first.unit),
        None => "its bound, which the build gives no number".to_string(),
    };
    let reached = match first.reached {
        Some(n) => format!("it can reach {n} {}", first.unit),
        None => "no bound on the length it reaches is proven".to_string(),
    };
    let refusal: crate::forge::error::ForgeError = ValidationError::AlgorithmAppendPastCapacity {
        algorithm: m.name.clone(),
        buffer: first.buffer.clone(),
        appended: appended.to_string(),
        capacity,
        reached,
        observed: at.observed(),
    }
    .into();
    Err(at.place(refusal))
}

/// A text held whole is held to its bound (SCE_FORGE.md §3.4.1): the algorithm
/// `m` is refused at the first of `unproven`, the values of its body the
/// analysis could not prove within the bound of the place they are stored in,
/// that has no failure to become. That is every one of an algorithm that does
/// not declare `may-fail`, whose signature states no failure, and, whatever it
/// declares, an optional value it returns, which no backend holds to the bound
/// its callers read it at. A local of a `may-fail` algorithm is held to its
/// bound when the body runs, and fails `capacity-exceeded` past it.
fn stores_within_bounds(
    m: &crate::forge::model::AlgorithmModel,
    unproven: &[UnprovenStore],
) -> Result<(), crate::forge::error::ForgeError> {
    use crate::forge::error::ValidationError;
    use crate::forge::expression_site::ExpressionSite;
    let Some(first) = unproven
        .iter()
        .find(|store| !m.signature.may_fail || store.place == WholeValue::Returned)
    else {
        return Ok(());
    };
    let value = first.expr.trim();
    let at = ExpressionSite::new(&first.expr, first.spelling.as_ref()).locate(Some(0..value.len()));
    let bound = match first.bound {
        Some(n) => format!("the {n} bytes"),
        None => "the bound, which the build gives no number,".to_string(),
    };
    let holds = match &first.holds {
        TextBound::Bounded(n) => format!("it can hold {n} bytes"),
        TextBound::Unbounded(why) => why.describe(&first.expr),
    };
    let (place, repair) = match &first.place {
        WholeValue::Local(name) => (
            format!("the local `{name}`"),
            "declare <sce:return may-fail=\"true\">, under which a longer value fails \
             `capacity-exceeded` when the body runs, or guard the store by the value's `len`",
        ),
        WholeValue::Returned => (
            "the value it returns".to_string(),
            "return a local of the return's own type, which an algorithm that declares \
             <sce:return may-fail=\"true\"> holds to its bound when the body runs, or guard the \
             return by the value's `len`",
        ),
    };
    let refusal: crate::forge::error::ForgeError = ValidationError::AlgorithmValuePastBound {
        algorithm: m.name.clone(),
        value: value.to_string(),
        place,
        bound,
        holds,
        repair: repair.to_string(),
        observed: at.observed(),
    }
    .into();
    Err(at.place(refusal))
}

/// The fact the analysis of an algorithm's body is (docs/adr/0189, D3): asked
/// by the pass that refuses the algorithm ([`check`]) and by the renderer that
/// writes what it proved ([`body_proofs`]), and computed once for the two.
const INT_RANGES: &str = "int-ranges";

/// One asking of [`INT_RANGES`]: the algorithm, by name, for the fault that
/// names a kept fact, and the digest of all that [`judge`] is handed, the scope
/// it reads the body in whole among it. A renderer that judged the body in a
/// scope of its own would ask another question here and be answered it.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Asked {
    algorithm: String,
    given: crate::query::Digest,
}

/// The analysis of the algorithm `m`'s body, in `ctx`, the scope its
/// renderer lowers it in: its parameters at their declared ranges, its
/// build-time arrays at their declared lengths. Kept under [`INT_RANGES`].
fn judge_algorithm(
    m: &crate::forge::model::AlgorithmModel,
    ctx: &TypeCtx<'_>,
) -> Option<Rc<Judgement>> {
    let params: Vec<(String, AlgorithmValueType)> = m
        .signature
        .params
        .iter()
        .map(|p| (p.name.clone(), p.written_type()))
        .collect();
    let arrays: BTreeMap<String, i128> = m
        .consts
        .iter()
        .filter_map(|c| match c.sce_type {
            crate::forge::model::AlgorithmConstType::Array { len, .. } => {
                Some((c.name.clone(), i128::from(len)))
            }
            // Read at the range of its type, as a parameter of it is.
            crate::forge::model::AlgorithmConstType::Scalar(_)
            | crate::forge::model::AlgorithmConstType::Decimal { .. } => None,
        })
        .collect();
    let ret = m.signature.return_type.as_ref();
    let asked = Asked {
        algorithm: m.name.clone(),
        given: crate::query::digest_of(&(&params, ret, &m.body, ctx, &arrays)),
    };
    crate::query::get(INT_RANGES, asked, || {
        Ok::<_, Infallible>(judge(&params, ret, &m.body, ctx, &arrays).map(Rc::new))
    })
    .unwrap_or_else(|never| match never {})
}

/// What the analysis proved in the body of `m`, judged in `ctx`, the scope
/// its renderer lowers it in: each shift's count ([`TypeCtx::shift_counts`]),
/// each integer operation, index read and narrowing store it proved
/// unable to fail ([`TypeCtx::proven_in_body`]), and each value it proved
/// within the bound of the text local it is stored in ([`HeldStores`]). Empty
/// for a body the typed pipeline refuses somewhere, whose refusal is raised
/// where that expression is lowered.
///
/// In an algorithm that does not declare `may-fail` every count is proven at
/// least 0 and every operation proven, or the algorithm was refused
/// (`check`); what this adds there is which counts are proven below the
/// width, where every language's own operator computes the shift. In one that
/// declares `may-fail` it is what keeps each proven operation the form it has
/// in a body that declares no failure (SCE_FORGE.md §3.4.1): only an
/// operation the analysis could not prove is checked when it runs.
///
/// [`TypeCtx::proven_in_body`]: crate::forge::types::TypeCtx::proven_in_body
pub fn body_proofs(m: &crate::forge::model::AlgorithmModel, ctx: &TypeCtx<'_>) -> BodyProofs {
    judge_algorithm(m, ctx)
        .map(|judgement| BodyProofs {
            shifts: judgement.shifts.clone(),
            operations: judgement.proven.clone(),
            held: judgement.held.clone(),
        })
        .unwrap_or_default()
}

/// What [`body_proofs`] answers.
#[derive(Debug, Default)]
pub struct BodyProofs {
    /// What each shift's count is proven to be.
    pub shifts: ShiftCounts,
    /// Each operation proven unable to fail, by the expression it is in.
    pub operations: ProvenInBody,
    /// Each value proven within the bound of the local it is stored in whole.
    pub held: HeldStores,
}

/// The operations of one expression that cannot fail, by what is proven of
/// each ([`Proof`]) and where the parser placed it: the integer `+ - * / %`
/// and unary `-` [`proven_operations`] proves of a statechart's expression,
/// and those, the index reads and the narrowing stores the analysis of an
/// algorithm's body proves ([`ProvenInBody`]).
#[derive(Debug, Default, Clone)]
pub struct ProvenOperations {
    /// Each operation the analysis judged unable to fail.
    safe: BTreeSet<(Proof, usize, usize)>,
    /// Each operation it reported a hazard at ([`IntHazard::refutes`]).
    failing: BTreeSet<(Proof, usize, usize)>,
}

impl ProvenOperations {
    /// Whether the integer `+ - * / %` or unary `-` `node` is proven unable
    /// to fail ([`Self::holds_as`]).
    pub fn holds(&self, node: &TypedExpr) -> bool {
        self.holds_as(Proof::Arithmetic, node)
    }

    /// Whether `proof` holds of the operation `node`: judged so where the
    /// parser placed it, and no hazard that denies it reported there. An
    /// expression the body holds at several points is proven only where every
    /// point the analysis reached proved it. Two operations the passes before
    /// emission placed at one range are proven together or not at all, and one
    /// placed nowhere is never proven.
    pub(crate) fn holds_as(&self, proof: Proof, node: &TypedExpr) -> bool {
        node.span.as_ref().is_some_and(|span| {
            let at = (proof, span.start, span.end);
            self.safe.contains(&at) && !self.failing.contains(&at)
        })
    }
}

/// The operations `safe` records proven and `found` reports hazards at,
/// gathered by the expression each is written in, trimmed.
fn operations_by_expression(safe: &BTreeSet<ProvenAt>, found: &[IntHazard]) -> ProvenInBody {
    let mut by: ProvenInBody = BTreeMap::new();
    for (proof, expr, start, end) in safe {
        by.entry(expr.clone())
            .or_default()
            .safe
            .insert((*proof, *start, *end));
    }
    for hazard in found {
        let (Some(proof), Some(span)) = (hazard.refutes(), hazard.span.as_ref()) else {
            continue;
        };
        by.entry(hazard.expr.trim().to_string())
            .or_default()
            .failing
            .insert((proof, span.start, span.end));
    }
    by
}

/// The integer operations of `tree` that cannot fail when every value it reads
/// holds any value of its declared type (docs/adr/0133): the rule a
/// `sce-static` statechart's expression is judged by, whose variables and
/// payload fields hold, at any point of a run, exactly the values their types
/// declare. `tree` is typed as it is emitted, so each operation is judged at
/// the width it is computed at; a name read where a condition of the same
/// expression holds is read at the range that condition leaves it
/// (`n > 0 ? n - 1 : 0`), as a guard narrows a name in an algorithm's body.
///
/// An index read and a store into a narrower type are not discharged by it: a
/// list's declared bound holds its length from above and never from below, so
/// an index can always miss, and a narrowing is judged by the types alone
/// where the expression is lowered.
///
/// `renames` is how `tree` spells the names `ctx` declares, empty for a tree
/// as the author wrote it: a range is declared for the author's name and read
/// off the tree by the target's.
pub(crate) fn proven_operations(
    tree: &TypedExpr,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
) -> ProvenOperations {
    let (mut analysis, env) = statechart_analysis(tree, ctx, renames);
    analysis.eval(tree, "", None, &env);
    operations_by_expression(&analysis.safe, &analysis.found)
        .remove("")
        .unwrap_or_default()
}

/// The values `tree`, an integer expression of a `sce-static` statechart, can
/// take when every value it reads holds any value of its declared type: the
/// range the rule of [`proven_operations`] judges it at, an operation that
/// wraps or saturates kept to the image its operands' ranges have under it.
/// `None` for a tree that is no integer, or one with an expression the typed
/// pipeline refuses, which is not judged. `tree` names what it reads as the
/// author wrote it.
pub(crate) fn proven_range(tree: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<(i128, i128)> {
    if decimal_of(tree.ty).is_some() {
        return None;
    }
    let (mut analysis, env) = statechart_analysis(tree, ctx, &HashMap::new());
    let range = analysis.eval(tree, "", None, &env)?;
    (!analysis.untyped.get()).then_some((range.lo, range.hi))
}

/// The analysis a `sce-static` statechart's expression `tree` is judged by
/// (docs/adr/0133), in `ctx`, and each name `tree` reads at the range its
/// type holds, or an input at the range it declares (docs/adr/0172, D1a), found
/// by the name `renames` gives it in `tree`: one setting for
/// [`proven_operations`] and [`proven_range`].
fn statechart_analysis<'c, 'a>(
    tree: &TypedExpr,
    ctx: &'c TypeCtx<'a>,
    renames: &HashMap<&str, &str>,
) -> (Analysis<'c, 'a>, Env) {
    let analysis = Analysis {
        ctx,
        ret: None,
        returns_by_name: false,
        arrays: BTreeMap::new(),
        stated_lengths: BTreeMap::new(),
        returned: None,
        found: Vec::new(),
        safe: BTreeSet::new(),
        shifts: ShiftCounts::new(),
        recording: true,
        untyped: std::cell::Cell::new(false),
        proven: Facts::none(),
        capacities: BTreeMap::new(),
        appends: Vec::new(),
        locals: BTreeMap::new(),
        stores: Vec::new(),
        held: BTreeSet::new(),
        walks: 0,
        #[cfg(test)]
        steps: 0,
        iteration: Iteration::default(),
    };
    let narrowed: HashMap<&str, (i128, i128)> = ctx
        .input_ranges
        .iter()
        .map(|(name, range)| (renames.get(name).copied().unwrap_or(name), *range))
        .collect();
    let mut env = Env::default();
    declared_ranges(tree, &narrowed, &mut env);
    (analysis, env)
}

/// Each name `node` reads, at the range its type holds, into `env`: the start
/// a condition of the expression narrows from, as a parameter's declared range
/// is an algorithm's. A name `narrowed` declares a narrower range for, an input
/// that declares one (docs/adr/0172, D1a, [`TypeCtx::input_ranges`]) by the name
/// the tree gives it, is read at that range, held within its type's.
fn declared_ranges(node: &TypedExpr, narrowed: &HashMap<&str, (i128, i128)>, env: &mut Env) {
    if let (Some(key), Some(range)) = (name_of(node), type_range(node.ty)) {
        let declared = narrowed
            .get(key.as_str())
            .map_or(range, |&(lo, hi)| Interval { lo, hi }.clamp(range));
        env.vars.entry(key).or_insert(declared);
    }
    for child in node.children() {
        declared_ranges(child, narrowed, env);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::SceType;

    fn u8t() -> AlgorithmValueType {
        AlgorithmValueType::Scalar(SceType::Uint8)
    }

    fn var(name: &str, ty: AlgorithmValueType, init: &str) -> AlgorithmStmt {
        AlgorithmStmt::Var {
            name: name.into(),
            name_spelling: None,
            sce_type: ty,
            init: Some(init.into()),
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        }
    }

    fn assign(target: &str, expr: &str) -> AlgorithmStmt {
        AlgorithmStmt::Assign {
            target: target.into(),
            target_spelling: None,
            expr: expr.into(),
            expr_spelling: None,
        }
    }

    fn while_(cond: &str, max_iter: u32, body: Vec<AlgorithmStmt>) -> AlgorithmStmt {
        AlgorithmStmt::While {
            cond: cond.into(),
            cond_spelling: None,
            body,
            max_iter: crate::forge::iteration_bound::IterationBound::of(max_iter),
        }
    }

    fn if_(cond: &str, then_body: Vec<AlgorithmStmt>) -> AlgorithmStmt {
        AlgorithmStmt::If {
            cond: cond.into(),
            cond_spelling: None,
            then_body,
            else_body: None,
            else_location: None,
        }
    }

    fn ret(expr: &str) -> AlgorithmStmt {
        AlgorithmStmt::Return {
            expr: Some(expr.into()),
            expr_spelling: None,
        }
    }

    /// The hazards of `body`, every name in `names` typed as given.
    fn analyse(
        params: &[(&str, SceType)],
        locals: &[(&str, SceType)],
        body: &[AlgorithmStmt],
    ) -> Vec<(String, HazardKind)> {
        analyse_returning(params, locals, None, body)
    }

    /// [`analyse`] of an algorithm that declares it returns `ret`.
    fn analyse_returning(
        params: &[(&str, SceType)],
        locals: &[(&str, SceType)],
        ret: Option<SceType>,
        body: &[AlgorithmStmt],
    ) -> Vec<(String, HazardKind)> {
        let mut ctx = TypeCtx::new();
        for (n, t) in params.iter().chain(locals) {
            ctx.insert_var(n, InferredType::from_sce_type(t));
        }
        let params: Vec<(String, AlgorithmValueType)> = params
            .iter()
            .map(|(n, t)| (n.to_string(), AlgorithmValueType::of_scalar(t.clone())))
            .collect();
        let ret = ret.map(AlgorithmValueType::of_scalar);
        hazards(&params, ret.as_ref(), body, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .into_iter()
            .map(|h| (h.expr, h.kind))
            .collect()
    }

    /// A wider value stored in a narrower local is not wrapped into it: it
    /// is an operation that can fail, like an overflowing sum.
    #[test]
    fn a_value_its_local_cannot_hold_is_a_hazard() {
        let body = [
            var("v", AlgorithmValueType::Scalar(SceType::Int32), "x"),
            ret("v"),
        ];
        assert_eq!(
            analyse(&[("x", SceType::Int64)], &[("v", SceType::Int32)], &body),
            vec![("x".to_string(), HazardKind::DoesNotFit)]
        );
    }

    /// The range, not the type, decides: a remainder folded into 0..6 fits
    /// a uint8 whatever int64 it came from.
    #[test]
    fn a_value_proven_to_fit_a_narrower_local_is_not_a_hazard() {
        let body = [var("w", u8t(), "(x % 7 + 11) % 7"), ret("w")];
        assert!(analyse(&[("x", SceType::Int64)], &[("w", SceType::Uint8)], &body).is_empty());
    }

    /// The returned value lands in the declared return type.
    #[test]
    fn a_returned_value_its_return_type_cannot_hold_is_a_hazard() {
        let body = [ret("x")];
        assert_eq!(
            analyse_returning(&[("x", SceType::Int64)], &[], Some(SceType::Uint8), &body),
            vec![("x".to_string(), HazardKind::DoesNotFit)]
        );
        let guarded = [if_("x >= 0 && x <= 255", vec![ret("x")]), ret("0")];
        assert!(
            analyse_returning(
                &[("x", SceType::Int64)],
                &[],
                Some(SceType::Uint8),
                &guarded
            )
            .is_empty(),
            "a guard that bounds the value proves it fits"
        );
    }

    /// A right shift of a value at least 0 lies between the lowest value
    /// shifted by the most and the highest shifted by the least: the high half
    /// of a uint64 (`x >> 32`, the length word of sce:std/hash/sha256.scxml,
    /// FIPS 180-4 section 5.1.1) fits a uint32, one bit less does not, and a
    /// left shift is still the whole type.
    #[test]
    fn a_right_shift_is_as_narrow_as_its_count_makes_it() {
        let high = |expr: &str| {
            let body = [
                var("high", AlgorithmValueType::Scalar(SceType::Uint32), expr),
                ret("high"),
            ];
            analyse(
                &[("x", SceType::Uint64)],
                &[("high", SceType::Uint32)],
                &body,
            )
        };
        assert!(high("x >> 32").is_empty());
        assert_eq!(
            high("x >> 31"),
            vec![("x >> 31".to_string(), HazardKind::DoesNotFit)]
        );
        assert_eq!(
            high("x << 32"),
            vec![("x << 32".to_string(), HazardKind::DoesNotFit)]
        );
    }

    /// A value masked by a non-negative constant stays inside the mask, so
    /// it fits a place as wide as the mask whatever it came from.
    #[test]
    fn a_masked_value_stays_within_its_mask() {
        let body = [var("low", u8t(), "x & 0xFF"), ret("low")];
        assert!(analyse(&[("x", SceType::Uint16)], &[("low", SceType::Uint8)], &body).is_empty());
        let unmasked = [var("low", u8t(), "x | 1"), ret("low")];
        assert_eq!(
            analyse(
                &[("x", SceType::Uint16)],
                &[("low", SceType::Uint8)],
                &unmasked
            ),
            vec![("x | 1".to_string(), HazardKind::DoesNotFit)],
            "an `|` is not bounded by its constant"
        );
    }

    /// `a && b` evaluates `b` only where `a` held: the increment below
    /// cannot reach 256, and without the guard it can.
    #[test]
    fn the_right_side_of_and_is_judged_where_the_left_side_held() {
        let guarded = [if_("x < 255 && x + 1 > 3", vec![ret("1")]), ret("0")];
        assert!(analyse(&[("x", SceType::Uint8)], &[], &guarded).is_empty());
        let unguarded = [if_("x > 3 && x + 1 > 3", vec![ret("1")]), ret("0")];
        assert_eq!(
            analyse(&[("x", SceType::Uint8)], &[], &unguarded),
            vec![("x > 3 && x + 1 > 3".to_string(), HazardKind::Overflow)]
        );
    }

    /// An assignment and a record field are places too.
    #[test]
    fn an_assigned_value_its_target_cannot_hold_is_a_hazard() {
        let body = [var("n", u8t(), "0"), assign("n", "x"), ret("n")];
        assert_eq!(
            analyse(&[("x", SceType::Uint16)], &[("n", SceType::Uint8)], &body),
            vec![("x".to_string(), HazardKind::DoesNotFit)]
        );
    }

    #[test]
    fn a_counter_bounded_by_its_loop_condition_cannot_overflow() {
        // `i < 8` keeps `i` at most 7 inside the body, so `i + 1` is at most
        // 8 — widening the loop head to the whole of uint8 does not lose it,
        // because the condition narrows it again.
        let body = [
            var("i", u8t(), "0"),
            while_("i < 8", 8, vec![assign("i", "i + 1")]),
            ret("i"),
        ];
        assert!(analyse(&[], &[("i", SceType::Uint8)], &body).is_empty());
    }

    #[test]
    fn a_conditional_is_as_wide_as_the_branches_its_test_lets_through() {
        // `y` holds an int32 widened to int64. `y - 399` is taken only when
        // `y` is negative, and the value is one branch's, so what follows
        // is judged against the union of the two — not the whole of int64.
        let i64t = AlgorithmValueType::Scalar(SceType::Int64);
        let body = [
            var("y", i64t.clone(), "year"),
            var("era", i64t.clone(), "(y >= 0 ? y : y - 399) / 400"),
            ret("era * 146097"),
        ];
        assert!(analyse(
            &[("year", SceType::Int32)],
            &[("y", SceType::Int64), ("era", SceType::Int64)],
            &body
        )
        .is_empty());
    }

    #[test]
    fn a_hazard_in_a_branch_its_test_excludes_is_not_reported() {
        // `x - 1` is taken only when `x` is above 0, where it cannot pass
        // below uint8's range.
        let body = [ret("x > 0 ? x - 1 : x")];
        assert!(analyse(&[("x", SceType::Uint8)], &[], &body).is_empty());
        // Unguarded, it can.
        let body = [ret("x >= 0 ? x - 1 : x")];
        assert_eq!(
            analyse(&[("x", SceType::Uint8)], &[], &body),
            vec![("x >= 0 ? x - 1 : x".to_string(), HazardKind::Overflow)]
        );
    }

    #[test]
    fn a_quotient_by_a_divisor_of_one_sign_keeps_its_bound() {
        // `x / 400` of an int32 stays within an int32 over 400, so a
        // product of it that the whole of int64 would overflow does not.
        let body = [ret("x / 400 * 146097")];
        assert!(analyse(&[("x", SceType::Int64)], &[], &body).len() == 1);
        let i64t = AlgorithmValueType::Scalar(SceType::Int64);
        let body = [var("w", i64t, "x"), ret("w / 400 * 146097")];
        assert!(analyse(&[("x", SceType::Int32)], &[("w", SceType::Int64)], &body).is_empty());
    }

    #[test]
    fn an_unbounded_increment_of_a_parameter_can_overflow() {
        // The HLC counter: `prev + 1` for any uint32 `prev` passes 2^32 - 1.
        let body = [ret("prev + 1")];
        assert_eq!(
            analyse(&[("prev", SceType::Uint32)], &[], &body),
            vec![("prev + 1".to_string(), HazardKind::Overflow)]
        );
    }

    #[test]
    fn a_body_with_an_expression_that_does_not_type_is_not_judged() {
        // `limt` is misspelt: the guard cannot be read, so `i + 1` would look
        // unbounded. The misspelling has its own refusal where the guard is
        // lowered; the analysis declines rather than name an overflow.
        let mut ctx = TypeCtx::new();
        ctx.insert_var("i", InferredType::from_sce_type(&SceType::Uint16));
        ctx.reject_unknown_identifiers = true;
        let body = [
            var("i", AlgorithmValueType::Scalar(SceType::Uint16), "0"),
            while_("i < limt", 8, vec![assign("i", "i + 1")]),
            ret("i"),
        ];
        assert!(hazards(&[], None, &body, &ctx, &BTreeMap::new()).is_none());
    }

    /// A walk of a source no walk takes, a name nothing declares or a number,
    /// leaves the body unjudged: the lowering of the walk refuses the source
    /// by name (`algorithm/foreach-source-not-iterable`), and `acc + 1` over
    /// rounds nothing counts is not refused before it. A list and a bounded
    /// collection's alias are walked, and the body is judged.
    #[test]
    fn a_walk_of_a_source_no_walk_takes_is_not_judged() {
        let judged = |source: &str| {
            let uint16 = InferredType::from_sce_type(&SceType::Uint16);
            let mut ctx = TypeCtx::new();
            ctx.insert_var("acc", uint16);
            ctx.insert_var("reading", uint16);
            ctx.insert_var("b", uint16);
            ctx.insert_var(
                "readings",
                InferredType::List(
                    crate::forge::types::ListElem::of(&SceType::Uint16)
                        .expect("uint16 is a list element"),
                ),
            );
            ctx.walked_collections.insert("entries".to_string());
            ctx.reject_unknown_identifiers = true;
            let body = [
                var("acc", AlgorithmValueType::Scalar(SceType::Uint16), "0"),
                AlgorithmStmt::Foreach {
                    item: "b".into(),
                    source: source.into(),
                    source_spelling: None,
                    key: None,
                    key_spelling: None,
                    body: vec![assign("acc", "acc + 1")],
                },
                ret("acc"),
            ];
            hazards(&[], None, &body, &ctx, &BTreeMap::new()).is_some()
        };
        assert!(!judged("readngs"), "a name nothing declares");
        assert!(!judged("reading"), "a number");
        assert!(judged("readings"), "a list");
        assert!(judged("entries"), "a bounded collection's alias");
    }

    #[test]
    fn a_counter_read_after_its_loop_keeps_the_bound_its_guard_imposes() {
        // Widening takes `i` to all of uint8; narrowing brings it back to
        // 0..200, the most the guarded increment reaches, so `i + 50` after
        // the loop is at most 250 — safe. Without narrowing it would be
        // reported, the COBS encoder's `run + 1` being the case that showed it.
        let body = [
            var("i", u8t(), "0"),
            while_("i < 200", 256, vec![assign("i", "i + 1")]),
            ret("i + 50"),
        ];
        assert!(analyse(&[], &[("i", SceType::Uint8)], &body).is_empty());
        // A bound the guard does not impose is still not assumed.
        let body = [
            var("i", u8t(), "0"),
            while_("i < 200", 256, vec![assign("i", "i + 1")]),
            ret("i + 56"),
        ];
        assert_eq!(
            analyse(&[], &[("i", SceType::Uint8)], &body),
            vec![("i + 56".to_string(), HazardKind::Overflow)]
        );
    }

    #[test]
    fn an_index_bounded_by_a_length_follows_the_length_contract() {
        // `i < len(a)` holds `i` below `u32::MAX` under the length contract,
        // so a uint32 index steps safely; a uint8 index still passes 255.
        let scan = |ty: SceType| {
            let body = [
                var("i", AlgorithmValueType::of_scalar(ty.clone()), "0"),
                while_("i < len(a)", 64, vec![assign("i", "i + 1")]),
                ret("i"),
            ];
            analyse(&[("a", SceType::Bytes)], &[("i", ty)], &body)
        };
        assert!(scan(SceType::Uint32).is_empty());
        assert_eq!(
            scan(SceType::Uint8),
            vec![("i + 1".to_string(), HazardKind::Overflow)]
        );
    }

    /// The hazards of `body` whose build-time arrays have the given lengths.
    fn analyse_with_arrays(
        params: &[(&str, SceType)],
        locals: &[(&str, SceType)],
        arrays: &[(&str, i128)],
        body: &[AlgorithmStmt],
    ) -> Vec<(String, HazardKind)> {
        let mut ctx = TypeCtx::new();
        for (n, t) in params.iter().chain(locals) {
            if arrays.iter().any(|(array, _)| array == n) {
                // A build-time array's name is no value, as the algorithm
                // renderer registers it: only an element read through an
                // index has a type, and it is the table's.
                ctx.insert_var(n, InferredType::Unknown);
                ctx.insert_array_elem(n, InferredType::from_sce_type(t));
            } else {
                ctx.insert_var(n, InferredType::from_sce_type(t));
            }
        }
        let params: Vec<(String, AlgorithmValueType)> = params
            .iter()
            .map(|(n, t)| (n.to_string(), AlgorithmValueType::of_scalar(t.clone())))
            .collect();
        let arrays: BTreeMap<String, i128> =
            arrays.iter().map(|(n, l)| (n.to_string(), *l)).collect();
        hazards(&params, None, body, &ctx, &arrays)
            .expect("every expression of a unit-test body types")
            .into_iter()
            .map(|h| (h.expr, h.kind))
            .collect()
    }

    /// An index read inside a loop bounded by the collection's length is
    /// proven; the same read with nothing relating it to the length is not.
    #[test]
    fn an_index_below_its_collections_length_is_proven() {
        let scan = |cond: &str| {
            let body = [
                var("i", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
                var("s", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
                while_(
                    cond,
                    64,
                    vec![assign("s", "s ^ a[i]"), assign("i", "i + 1")],
                ),
                ret("s"),
            ];
            analyse(
                &[("a", SceType::Bytes)],
                &[("i", SceType::Uint32), ("s", SceType::Uint32)],
                &body,
            )
        };
        assert!(scan("i < len(a)").is_empty());
        assert_eq!(
            scan("i < 16"),
            vec![("s ^ a[i]".to_string(), HazardKind::IndexOutOfRange)],
            "a bound that is not the length proves nothing about it"
        );
    }

    /// The range analysis asks a scalar-value proof only of what a text buffer
    /// takes as a code point (docs/adr/0184, D3): a signed integer appended to
    /// one is refused by its type where the append is lowered, and its range
    /// is no hazard here; an unsigned one the range does not bound is.
    #[test]
    fn only_a_code_point_appended_to_a_text_buffer_is_asked_for_a_scalar_value() {
        let append = |expr: &str| AlgorithmStmt::Append {
            target: "out".into(),
            target_spelling: None,
            expr: expr.into(),
            expr_spelling: None,
        };
        let mut ctx = TypeCtx::new();
        ctx.insert_var("n", InferredType::from_sce_type(&SceType::Int16));
        ctx.insert_var("cp", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("out", InferredType::TextBuffer);
        let params = vec![
            ("n".to_string(), AlgorithmValueType::Scalar(SceType::Int16)),
            (
                "cp".to_string(),
                AlgorithmValueType::Scalar(SceType::Uint32),
            ),
        ];
        let kinds = |body: &[AlgorithmStmt]| -> Vec<(String, HazardKind)> {
            hazards(&params, None, body, &ctx, &BTreeMap::new())
                .expect("the body types")
                .into_iter()
                .map(|h| (h.expr, h.kind))
                .collect()
        };
        assert!(
            kinds(&[append("n")]).is_empty(),
            "a signed value is judged by its type"
        );
        assert_eq!(
            kinds(&[append("cp")]),
            vec![("cp".to_string(), HazardKind::NotAScalarValue)]
        );
    }

    /// A code point chosen by nested conditionals whose innermost one picks
    /// between two untyped literals is the join of what each test lets
    /// through: the base64url alphabet of sce:std/text/base64url.scxml
    /// (RFC 4648 section 5) is proven a scalar value, and a literal past one is
    /// still found.
    #[test]
    fn a_conditional_of_literals_is_as_wide_as_its_literals() {
        let append = |expr: &str| AlgorithmStmt::Append {
            target: "out".into(),
            target_spelling: None,
            expr: expr.into(),
            expr_spelling: None,
        };
        let mut ctx = TypeCtx::new();
        ctx.insert_var("v", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("out", InferredType::TextBuffer);
        let params = vec![("v".to_string(), AlgorithmValueType::Scalar(SceType::Uint32))];
        let kinds = |body: &[AlgorithmStmt]| -> Vec<(String, HazardKind)> {
            hazards(&params, None, body, &ctx, &BTreeMap::new())
                .expect("the body types")
                .into_iter()
                .map(|h| (h.expr, h.kind))
                .collect()
        };
        let alphabet =
            "v < 26 ? 65 + v : (v < 52 ? 71 + v : (v < 62 ? v - 4 : (v === 62 ? 45 : 95)))";
        assert!(kinds(&[append(alphabet)]).is_empty());
        let surrogate = "v < 26 ? 65 + v : (v === 26 ? 45 : 55296)";
        assert_eq!(
            kinds(&[append(surrogate)]),
            vec![(surrogate.to_string(), HazardKind::NotAScalarValue)]
        );
    }

    /// A buffer is returned by its name (SCE_FORGE.md §4.12; docs/adr/0184,
    /// D3): the return reads no value, and the body around it is judged, so an
    /// overflow in a body that returns its byte, list or text buffer is found
    /// and not left unjudged as a body the typed pipeline refuses.
    #[test]
    fn a_body_that_returns_its_buffer_is_judged() {
        let int64 =
            crate::forge::types::ListElem::of(&SceType::Int64).expect("int64 is a list element");
        for buffer in [
            InferredType::BytesBuffer,
            InferredType::ListBuffer(int64),
            InferredType::TextBuffer,
        ] {
            let mut ctx = TypeCtx::new();
            ctx.insert_var("x", InferredType::from_sce_type(&SceType::Uint8));
            ctx.insert_var("y", InferredType::from_sce_type(&SceType::Uint8));
            ctx.insert_var("out", buffer);
            let params = vec![("x".to_string(), u8t())];
            let body = [var("y", u8t(), "x + 1"), ret("out")];
            let found = hazards(&params, None, &body, &ctx, &BTreeMap::new())
                .unwrap_or_else(|| panic!("a body that returns its {buffer:?} is judged"));
            assert!(
                found
                    .iter()
                    .any(|h| h.expr == "x + 1" && h.kind == HazardKind::Overflow),
                "{buffer:?}: {found:?}"
            );
        }
    }

    /// `n = len(data)` carries the length to a guard on `n`, and a loop below
    /// a position at most the length reads inside too — the shape
    /// `algorithm_cobs_encode` scans with.
    #[test]
    fn a_length_reaches_an_index_through_a_name_and_a_nested_bound() {
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let body = [
            var("n", u32t(), "len(data)"),
            var("q", u32t(), "0"),
            var("s", u32t(), "0"),
            while_("q < n && data[q] !== 0", 64, vec![assign("q", "q + 1")]),
            var("k", u32t(), "0"),
            while_(
                "k < q",
                64,
                vec![assign("s", "s ^ data[k]"), assign("k", "k + 1")],
            ),
            ret("s"),
        ];
        assert!(analyse(
            &[("data", SceType::Bytes)],
            &[
                ("n", SceType::Uint32),
                ("q", SceType::Uint32),
                ("s", SceType::Uint32),
                ("k", SceType::Uint32)
            ],
            &body
        )
        .is_empty());
    }

    /// The message schedule of SHA-256 (FIPS 180-4, section 6.2.2, step 1):
    /// each round appends one word to the list it reads back, so the round's
    /// counter is at most the list's length where the round starts, and a word
    /// read a literal number of rounds back is inside it. The proof needs both
    /// steps: an append of one element makes a name at most the length below
    /// it, and `t - k` is below a length `t` is at most.
    #[test]
    fn a_word_read_back_from_a_list_one_round_appends_to_is_proven() {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint32).expect("uint32 is a list element");
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let append = |target: &str| AlgorithmStmt::Append {
            target: target.into(),
            target_spelling: None,
            expr: "x".into(),
            expr_spelling: None,
        };
        let schedule = |back: &str, appended: &str| {
            let mut ctx = TypeCtx::new();
            for (name, ty) in [
                ("x", SceType::Uint32),
                ("t", SceType::Uint32),
                ("s", SceType::Uint32),
                ("back", SceType::Uint32),
            ] {
                ctx.insert_var(name, InferredType::from_sce_type(&ty));
            }
            ctx.insert_var("w", InferredType::ListBuffer(words));
            ctx.insert_var("other", InferredType::ListBuffer(words));
            let params = vec![("x".to_string(), u32t())];
            let body = [
                var("t", u32t(), "0"),
                var("s", u32t(), "0"),
                while_(
                    "t < 64",
                    64,
                    vec![
                        if_(
                            "t >= 16",
                            vec![var("back", u32t(), back), assign("s", "s ^ w[back]")],
                        ),
                        append(appended),
                        assign("t", "t + 1"),
                    ],
                ),
                ret("s"),
            ];
            hazards(&params, None, &body, &ctx, &BTreeMap::new())
                .expect("the body types")
                .into_iter()
                .map(|h| (h.expr, h.kind))
                .collect::<Vec<_>>()
        };
        assert!(schedule("t - 16", "w").is_empty());
        assert!(schedule("t - 1", "w").is_empty());
        assert_eq!(
            schedule("t", "w"),
            vec![("s ^ w[back]".to_string(), HazardKind::IndexOutOfRange)],
            "the counter itself is at most the length, not below it"
        );
        assert_eq!(
            schedule("t - 16", "other"),
            vec![("s ^ w[back]".to_string(), HazardKind::IndexOutOfRange)],
            "a list the round does not append to does not grow with the counter"
        );
    }

    /// A buffer declared again (in a loop's next round) is empty: what was
    /// known below its length in the round before is not known of it now.
    #[test]
    fn a_buffer_declared_again_forgets_what_was_below_its_length() {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint32).expect("uint32 is a list element");
        let list = AlgorithmValueType::algorithm_from_attr("list<uint32>[8]")
            .expect("a list of uint32 is an algorithm's local");
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let mut ctx = TypeCtx::new();
        for name in ["x", "i", "s"] {
            ctx.insert_var(name, InferredType::from_sce_type(&SceType::Uint32));
        }
        ctx.insert_var("w", InferredType::ListBuffer(words));
        let params = vec![("x".to_string(), u32t())];
        let declared = AlgorithmStmt::Var {
            name: "w".into(),
            name_spelling: None,
            sce_type: list,
            init: None,
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        };
        let body = [
            declared.clone(),
            AlgorithmStmt::Append {
                target: "w".into(),
                target_spelling: None,
                expr: "x".into(),
                expr_spelling: None,
            },
            var("i", u32t(), "0"),
            var("s", u32t(), "0"),
            if_("i < len(w)", vec![declared, assign("s", "w[i]")]),
            ret("s"),
        ];
        let found: Vec<_> = hazards(&params, None, &body, &ctx, &BTreeMap::new())
            .expect("the body types")
            .into_iter()
            .map(|h| (h.expr, h.kind))
            .collect();
        assert_eq!(
            found,
            vec![("w[i]".to_string(), HazardKind::IndexOutOfRange)]
        );
    }

    /// A store of an optional local writes its present value with it, so what a
    /// guard proved of `kept.value` ends at the store: the divisor it held above
    /// zero and the index it held below a length are judged again of the new
    /// value, which only its type bounds. Without the store both hold.
    #[test]
    fn what_a_guard_proved_of_a_present_value_ends_where_its_optional_is_stored() {
        use crate::forge::types::OptionalElem;
        let optional = InferredType::Optional(OptionalElem::of_value(&u8t()));
        let mut ctx = TypeCtx::new();
        ctx.insert_var("kept", optional);
        ctx.insert_var("other", optional);
        ctx.insert_var("msg", InferredType::Bytes);
        let guarded = |cond: &str, stored: bool, read: &str| {
            let read = if_("kept !== null", vec![ret(read)]);
            let then = if stored {
                vec![assign("kept", "other"), read]
            } else {
                vec![read]
            };
            let body = [if_(cond, then), ret("0")];
            hazards(&[], Some(&u8t()), &body, &ctx, &BTreeMap::new())
                .expect("the body types")
                .into_iter()
                .map(|h| (h.expr, h.kind))
                .collect::<Vec<_>>()
        };
        for (cond, read, kind) in [
            (
                "kept !== null && kept.value !== 0",
                "10 / kept.value",
                HazardKind::DivideByZero,
            ),
            (
                "kept !== null && kept.value < len(msg)",
                "msg[kept.value]",
                HazardKind::IndexOutOfRange,
            ),
        ] {
            assert!(guarded(cond, false, read).is_empty(), "{read}");
            assert_eq!(
                guarded(cond, true, read),
                vec![(read.to_string(), kind)],
                "{read}"
            );
        }
    }

    /// An index one below a length, read where a guard holds the length above
    /// 0, reads inside its collection: the index is judged by what a store of
    /// it would record, and its range says it is at least 0. The length itself
    /// is not below the length, and where a guard leaves the length possibly 0,
    /// `n - 1` can leave its type before it is read as an index.
    #[test]
    fn an_index_one_below_a_length_a_guard_holds_above_zero_is_proven() {
        let run = |guard: &str, read: &str| {
            let body = [
                var("n", AlgorithmValueType::Scalar(SceType::Uint32), "len(a)"),
                var("s", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
                if_(guard, vec![assign("s", read)]),
                ret("s"),
            ];
            analyse(
                &[("a", SceType::Bytes)],
                &[("n", SceType::Uint32), ("s", SceType::Uint32)],
                &body,
            )
        };
        assert!(run("n > 0", "a[n - 1]").is_empty());
        assert!(run("n > 1", "a[n - 2]").is_empty());
        assert_eq!(
            run("n > 0", "a[n]"),
            vec![("a[n]".to_string(), HazardKind::IndexOutOfRange)],
            "the length itself is not below the length"
        );
        assert_eq!(
            run("s < 1", "a[n - 1]"),
            vec![("a[n - 1]".to_string(), HazardKind::Overflow)],
            "where the length can be 0, `n - 1` can leave its type"
        );
    }

    /// Two collections a guard showed equally long share what is below one.
    #[test]
    fn an_index_below_one_length_reads_inside_an_equally_long_collection() {
        let body = |guard: &str| {
            vec![
                if_(guard, vec![ret("0")]),
                var("i", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
                var("s", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
                while_(
                    "i < len(a)",
                    64,
                    vec![assign("s", "s ^ b[i]"), assign("i", "i + 1")],
                ),
                ret("s"),
            ]
        };
        let run = |guard: &str| {
            analyse(
                &[("a", SceType::Bytes), ("b", SceType::Bytes)],
                &[("i", SceType::Uint32), ("s", SceType::Uint32)],
                &body(guard),
            )
        };
        assert!(run("len(a) !== len(b)").is_empty());
        assert_eq!(
            run("len(a) === len(b)"),
            vec![("s ^ b[i]".to_string(), HazardKind::IndexOutOfRange)],
            "past a guard that returned when they WERE equal, they are not"
        );
    }

    /// The hazards of a body of the parameters `frame` and `other`, two byte
    /// strings, and `x`, a `uint32`, with the locals `i` (`uint32`) and `b`
    /// (`uint8`), returning a `uint8`.
    fn framed(body: &[AlgorithmStmt]) -> Vec<(String, HazardKind)> {
        analyse_returning(
            &[
                ("frame", SceType::Bytes),
                ("other", SceType::Bytes),
                ("x", SceType::Uint32),
            ],
            &[("i", SceType::Uint32), ("b", SceType::Uint8)],
            Some(SceType::Uint8),
            body,
        )
    }

    fn if_else(
        cond: &str,
        then_body: Vec<AlgorithmStmt>,
        else_body: Vec<AlgorithmStmt>,
    ) -> AlgorithmStmt {
        AlgorithmStmt::If {
            cond: cond.into(),
            cond_spelling: None,
            then_body,
            else_body: Some(else_body),
            else_location: None,
        }
    }

    /// A guard on a collection's length holds a literal index inside it, as
    /// `i < len(frame)` holds `frame[i]`: the comparison is a bound on a
    /// difference whichever way it is written, and it holds along the branch,
    /// past an early return, inside a nested initialiser, through a loop it
    /// guards and on either side of a `&&`.
    #[test]
    fn a_literal_index_under_a_length_guard_is_proven() {
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        for (cond, read) in [
            ("len(frame) > 0", "frame[0]"),
            ("0 < len(frame)", "frame[0]"),
            ("len(frame) >= 2", "frame[1]"),
            ("len(frame) >= 2", "frame[0]"),
            ("2 <= len(frame)", "frame[1]"),
            ("len(frame) > 1 && x > 0", "frame[1]"),
            ("x > 0 && 1 < len(frame)", "frame[1]"),
            ("!(len(frame) < 2)", "frame[1]"),
            ("len(frame) !== 0", "frame[0]"),
            ("len(frame) >= len(other) && len(other) > 3", "frame[3]"),
        ] {
            assert!(
                framed(&[if_(cond, vec![ret(read)]), ret("0")]).is_empty(),
                "{read} under {cond}"
            );
        }
        let nested = [
            if_(
                "len(frame) >= 2",
                vec![var("b", u8t(), "frame[1]"), ret("b")],
            ),
            ret("0"),
        ];
        assert!(framed(&nested).is_empty(), "a nested initialiser");
        for early in ["len(frame) < 2", "len(frame) <= 1", "1 >= len(frame)"] {
            let body = [if_(early, vec![ret("0")]), ret("frame[1]")];
            assert!(framed(&body).is_empty(), "past {early}");
        }
        let emptiness = [if_("len(frame) === 0", vec![ret("0")]), ret("frame[0]")];
        assert!(framed(&emptiness).is_empty(), "past an empty frame");
        let either = [
            if_("len(frame) < 2 || x > 0", vec![ret("0")]),
            ret("frame[1]"),
        ];
        assert!(
            framed(&either).is_empty(),
            "past a disjunction, every side of it failed"
        );
        let shifted = [
            var("i", u32t(), "x"),
            if_(
                "i < 100 && i + 1 < len(frame)",
                vec![var("b", u8t(), "frame[i]"), ret("frame[i + 1]")],
            ),
            ret("0"),
        ];
        assert!(framed(&shifted).is_empty(), "an index plus one");
        let looped = [
            var("i", u32t(), "0"),
            var("b", u8t(), "0"),
            while_(
                "len(frame) > 3 && i < 4",
                4,
                vec![assign("b", "frame[3]"), assign("i", "i + 1")],
            ),
            ret("b"),
        ];
        assert!(
            framed(&looped).is_empty(),
            "inside the loop the guard holds"
        );
    }

    /// A guard proves nothing of an index it does not hold inside: one on
    /// another collection, one in the other branch, one a store to the
    /// collection or to the index ended, one a disjunction or a failed
    /// conjunction does not keep, and `len(frame) > k` for `frame[k + 1]`.
    #[test]
    fn a_literal_index_no_guard_holds_inside_is_refused() {
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let refused = |label: &str, body: &[AlgorithmStmt], read: &str| {
            assert_eq!(
                framed(body),
                vec![(read.to_string(), HazardKind::IndexOutOfRange)],
                "{label}"
            );
        };
        refused(
            "a guard on another collection",
            &[if_("len(other) > 0", vec![ret("frame[0]")]), ret("0")],
            "frame[0]",
        );
        refused(
            "a guard in the other branch",
            &[if_else(
                "len(frame) > 0",
                vec![ret("0")],
                vec![ret("frame[0]")],
            )],
            "frame[0]",
        );
        refused(
            "len(frame) > k guarding frame[k + 1]",
            &[if_("len(frame) > 1", vec![ret("frame[2]")]), ret("0")],
            "frame[2]",
        );
        refused(
            "i < len(frame) guarding frame[i + 1]",
            &[
                var("i", u32t(), "0"),
                if_("i < len(frame)", vec![ret("frame[i + 1]")]),
                ret("0"),
            ],
            "frame[i + 1]",
        );
        refused(
            "a guard a store to the index ended",
            &[
                var("i", u32t(), "0"),
                if_("i < len(frame)", vec![assign("i", "x"), ret("frame[i]")]),
                ret("0"),
            ],
            "frame[i]",
        );
        refused(
            "a guard an increment of the index ended",
            &[
                var("i", u32t(), "0"),
                if_(
                    "i < len(frame)",
                    vec![assign("i", "i + 1"), ret("frame[i]")],
                ),
                ret("0"),
            ],
            "frame[i]",
        );
        refused(
            "a guard a store to the collection ended",
            &[
                if_(
                    "len(frame) > 0",
                    vec![assign("frame", "other"), ret("frame[0]")],
                ),
                ret("0"),
            ],
            "frame[0]",
        );
        refused(
            "a disjunction",
            &[
                if_("len(frame) > 1 || x > 0", vec![ret("frame[1]")]),
                ret("0"),
            ],
            "frame[1]",
        );
        refused(
            "past a conjunction that failed",
            &[
                if_("len(frame) > 1 && x > 0", vec![ret("0")]),
                ret("frame[1]"),
            ],
            "frame[1]",
        );
    }

    /// A branch two guards on one length contradict is reached by no
    /// execution, and nothing in it is judged.
    #[test]
    fn a_branch_two_length_guards_contradict_is_not_judged() {
        let body = [
            if_(
                "len(frame) < 1",
                vec![if_("len(frame) > 0", vec![ret("frame[5]")])],
            ),
            ret("0"),
        ];
        assert!(framed(&body).is_empty());
        let reachable = [
            if_(
                "len(frame) < 2",
                vec![if_("len(frame) > 0", vec![ret("frame[5]")])],
            ),
            ret("0"),
        ];
        assert_eq!(
            framed(&reachable),
            vec![("frame[5]".to_string(), HazardKind::IndexOutOfRange)]
        );
    }

    /// What a guard proves of a length bounds `len` itself: past
    /// `len(frame) >= 2`, `len(frame) - 2` cannot pass below 0.
    #[test]
    fn a_length_a_guard_bounds_from_below_is_read_at_that_bound() {
        let run = |cond: &str| {
            framed(&[
                if_(
                    cond,
                    vec![var(
                        "i",
                        AlgorithmValueType::Scalar(SceType::Uint32),
                        "len(frame) - 2",
                    )],
                ),
                ret("0"),
            ])
        };
        assert!(run("len(frame) >= 2").is_empty());
        assert_eq!(
            run("len(other) >= 2"),
            vec![("len(frame) - 2".to_string(), HazardKind::Overflow)]
        );
    }

    /// An analysis of no body, in `ctx`: what a test hands one statement to.
    fn bare_analysis<'c, 'a>(ctx: &'c TypeCtx<'a>) -> Analysis<'c, 'a> {
        Analysis {
            ctx,
            ret: None,
            returns_by_name: false,
            arrays: BTreeMap::new(),
            stated_lengths: BTreeMap::new(),
            returned: None,
            found: Vec::new(),
            safe: BTreeSet::new(),
            shifts: ShiftCounts::new(),
            recording: true,
            untyped: std::cell::Cell::new(false),
            proven: Facts::none(),
            capacities: BTreeMap::new(),
            appends: Vec::new(),
            locals: BTreeMap::new(),
            stores: Vec::new(),
            held: BTreeSet::new(),
            walks: 0,
            #[cfg(test)]
            steps: 0,
            iteration: Iteration::default(),
        }
    }

    /// A map written in place — put, removed from, cleared, or handed to a
    /// call that can write it (docs/adr/0108, D6) — keeps nothing a guard said
    /// of what it holds: neither a key `has` showed held nor its length.
    #[test]
    fn a_written_map_keeps_nothing_known_of_what_it_holds() {
        use crate::forge::model::CallArg;
        use crate::forge::value_path::Place;
        use crate::forge::value_type::{Bound, ValueType};
        let mut ctx = TypeCtx::new();
        ctx.insert_value(
            "m",
            Place::of(ValueType::Map {
                key: Box::new(ValueType::Scalar(SceType::Uint8)),
                value: Box::new(ValueType::Scalar(SceType::Uint8)),
                max: Bound::of(8),
                order: crate::forge::value_type::MapOrder::Put,
                lookup: crate::forge::value_type::MapLookup::Hashed,
            }),
        );
        ctx.insert_var("k", InferredType::from_sce_type(&SceType::Uint8));
        let writes = [
            AlgorithmStmt::Put {
                target: "m".into(),
                target_spelling: None,
                key: "k".into(),
                key_spelling: None,
                expr: Some("k".into()),
                expr_spelling: None,
                outcome: None,
                outcome_spelling: None,
            },
            AlgorithmStmt::Remove {
                target: "m".into(),
                target_spelling: None,
                key: "k".into(),
                key_spelling: None,
                outcome: None,
                outcome_spelling: None,
            },
            AlgorithmStmt::Clear {
                target: "m".into(),
                target_spelling: None,
            },
            AlgorithmStmt::Call {
                target: "fill".into(),
                target_spelling: None,
                args: vec![CallArg {
                    expr: "m".into(),
                    spelling: None,
                }],
                args_spelling: None,
            },
        ];
        let length = Term::Len("m".into());
        let held = ("m".to_string(), "k".to_string());
        let elsewhere = ("n".to_string(), "k".to_string());
        for written in &writes {
            let mut analysis = bare_analysis(&ctx);
            let mut env = Env::default();
            env.constrain(&Term::Zero, &length, -4);
            env.held_keys.insert(held.clone());
            env.held_keys.insert(elsewhere.clone());
            assert_eq!(entailed(&env, &Term::Zero, &length), Some(-4));
            analysis.stmt(written, &mut env);
            assert_eq!(entailed(&env, &Term::Zero, &length), None, "{written:?}");
            assert!(!env.held_keys.contains(&held), "{written:?}");
            assert!(
                env.held_keys.contains(&elsewhere),
                "a map nothing wrote keeps its keys: {written:?}"
            );
        }
    }

    /// A build-time array's length is its declared one: a masked index fits
    /// a 256-entry table, an unmasked uint16 does not.
    #[test]
    fn an_index_into_a_build_time_array_is_judged_by_its_length() {
        let body = |index: &str| {
            vec![
                var("idx", AlgorithmValueType::Scalar(SceType::Uint16), index),
                ret("TABLE[idx]"),
            ]
        };
        let run = |index: &str| {
            analyse_with_arrays(
                &[("x", SceType::Uint16)],
                &[("idx", SceType::Uint16), ("TABLE", SceType::Uint16)],
                &[("TABLE", 256)],
                &body(index),
            )
        };
        assert!(run("x & 0xFF").is_empty());
        assert_eq!(
            run("x"),
            vec![("TABLE[idx]".to_string(), HazardKind::IndexOutOfRange)]
        );
    }

    #[test]
    fn a_guard_that_excludes_the_maximum_makes_the_increment_safe() {
        let body = [
            var("n", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
            if_("prev < 4294967295", vec![assign("n", "prev + 1")]),
            ret("n"),
        ];
        assert!(analyse(
            &[("prev", SceType::Uint32)],
            &[("n", SceType::Uint32)],
            &body
        )
        .is_empty());
    }

    #[test]
    fn a_divisor_that_can_be_zero_is_a_hazard_and_a_nonzero_one_is_not() {
        let body = [ret("a / b")];
        assert_eq!(
            analyse(
                &[("a", SceType::Uint16), ("b", SceType::Uint16)],
                &[],
                &body
            ),
            vec![("a / b".to_string(), HazardKind::DivideByZero)]
        );
        let guarded = [if_("b !== 0", vec![ret("a / b")]), ret("0")];
        assert!(analyse(
            &[("a", SceType::Uint16), ("b", SceType::Uint16)],
            &[],
            &guarded
        )
        .is_empty());
    }

    #[test]
    fn a_signed_division_that_can_take_min_by_minus_one_is_a_hazard() {
        let body = [if_("b !== 0", vec![ret("a / b")]), ret("0")];
        assert_eq!(
            analyse(&[("a", SceType::Int32), ("b", SceType::Int32)], &[], &body),
            vec![("a / b".to_string(), HazardKind::MinDividedByMinusOne)]
        );
    }

    #[test]
    fn bitwise_operations_and_shifts_never_fail() {
        // CRC arithmetic: a shift that drops the high bit is the declared
        // width's meaning, not an overflow.
        let body = [ret("(crc << 1) ^ 4129")];
        assert!(analyse(&[("crc", SceType::Uint16)], &[], &body).is_empty());
    }

    /// A shift by a count at least 0 is its exact result reduced to its width,
    /// a count at or past the width included, and never fails; a count below 0
    /// has no exact result (SCE_FORGE.md §3.4.1, "The width of a shift"). A
    /// count of an unsigned type is at least 0 by its type, a signed one by a
    /// guard the analysis reads.
    #[test]
    fn a_shift_by_a_count_that_can_be_below_zero_is_a_hazard() {
        let params = [
            ("x", SceType::Uint32),
            ("n", SceType::Uint8),
            ("k", SceType::Int32),
        ];
        assert!(analyse(&params, &[], &[ret("x << n")]).is_empty());
        assert_eq!(
            analyse(&params, &[], &[ret("x << k")]),
            vec![("x << k".to_string(), HazardKind::NegativeShiftCount)]
        );
        assert_eq!(
            analyse(&params, &[], &[ret("x >> -1")]),
            vec![("x >> -1".to_string(), HazardKind::NegativeShiftCount)]
        );
        let guarded = [if_("k >= 0", vec![ret("x >>> k")]), ret("0")];
        assert!(analyse(&params, &[], &guarded).is_empty());
    }

    /// The shifts of `body` and what the analysis proved of each count, by the
    /// expression each is written in.
    fn shift_counts_of(
        params: &[(&str, SceType)],
        body: &[AlgorithmStmt],
    ) -> Vec<(String, ShiftCount)> {
        let mut ctx = TypeCtx::new();
        for (n, t) in params {
            ctx.insert_var(n, InferredType::from_sce_type(t));
        }
        let params: Vec<(String, AlgorithmValueType)> = params
            .iter()
            .map(|(n, t)| (n.to_string(), AlgorithmValueType::of_scalar(t.clone())))
            .collect();
        let ret = AlgorithmValueType::of_scalar(SceType::Uint32);
        judge(&params, Some(&ret), body, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .shifts
            .into_iter()
            .map(|((expr, _, _), known)| (expr, known))
            .collect()
    }

    /// Each shift's count is recorded against the width of what it shifts, so
    /// an emitter prints the language's own operator only where the count is
    /// proven below it; a shift reached at several points holds the least any
    /// of them proved.
    #[test]
    fn the_count_of_each_shift_is_judged_against_its_width() {
        let params = [("x", SceType::Uint32), ("n", SceType::Uint8)];
        let body = [if_("n < 32", vec![ret("x << n")]), ret("x >> n")];
        assert_eq!(
            shift_counts_of(&params, &body),
            vec![
                ("x << n".to_string(), ShiftCount::BelowWidth),
                ("x >> n".to_string(), ShiftCount::NonNegative),
            ]
        );
        let twice = [
            if_("n < 8", vec![ret("x << n")]),
            if_("n < 200", vec![ret("x << n")]),
            ret("x << 31"),
        ];
        assert_eq!(
            shift_counts_of(&params, &twice),
            vec![
                ("x << 31".to_string(), ShiftCount::BelowWidth),
                ("x << n".to_string(), ShiftCount::NonNegative),
            ]
        );
        let signed = [("x", SceType::Uint32), ("k", SceType::Int32)];
        assert_eq!(
            shift_counts_of(&signed, &[ret("x << k")]),
            vec![("x << k".to_string(), ShiftCount::MayBeNegative)]
        );
    }

    /// An operation of literals is judged at the type of the place it is
    /// stored in, as every backend computes it (SCE_FORGE.md §3.4.1, "The
    /// width of a shift"): `(1 << m) - 1` stored in a `uint64` is a `uint64`
    /// subtraction from a shift that may be 0, and so may fail, where the
    /// bitwise `prev | (1 << m)` never does.
    #[test]
    fn an_operation_of_literals_is_judged_in_the_place_it_is_stored() {
        let u64t = || AlgorithmValueType::Scalar(SceType::Uint64);
        let body = [
            var("low", u64t(), "(1 << m) - 1"),
            var("set", u64t(), "prev | (1 << m)"),
            ret("set"),
        ];
        assert_eq!(
            analyse(
                &[("prev", SceType::Uint64), ("m", SceType::Uint8)],
                &[("low", SceType::Uint64), ("set", SceType::Uint64)],
                &body
            ),
            vec![("(1 << m) - 1".to_string(), HazardKind::Overflow)]
        );
    }

    #[test]
    fn an_accumulator_growing_each_round_is_widened_and_found() {
        // `sum` grows every round with no guard that bounds it: widening
        // takes it to the whole of uint16, and `sum + i` can then pass it.
        let body = [
            var("sum", AlgorithmValueType::Scalar(SceType::Uint16), "0"),
            var("i", u8t(), "0"),
            while_(
                "i < 200",
                200,
                vec![assign("sum", "sum + i"), assign("i", "i + 1")],
            ),
            ret("sum"),
        ];
        assert_eq!(
            analyse(
                &[],
                &[("sum", SceType::Uint16), ("i", SceType::Uint8)],
                &body
            ),
            vec![("sum + i".to_string(), HazardKind::Overflow)]
        );
    }

    #[test]
    fn a_negation_of_a_signed_minimum_is_a_hazard() {
        let body = [ret("-x")];
        assert_eq!(
            analyse(&[("x", SceType::Int8)], &[], &body),
            vec![("-x".to_string(), HazardKind::Overflow)]
        );
    }

    /// A guard against a negative literal bounds the value it compares: the
    /// minus is part of the literal, so `x >= -128` is as much a bound as
    /// `x <= 127`, and an `int32` they enclose fits an `int8`.
    #[test]
    fn a_guard_against_a_negative_literal_bounds_its_value() {
        let i8t = AlgorithmValueType::Scalar(SceType::Int8);
        let body = [
            if_(
                "x >= -128 && x <= 127",
                vec![var("w", i8t.clone(), "x"), ret("w")],
            ),
            ret("0"),
        ];
        assert!(analyse(&[("x", SceType::Int32)], &[("w", SceType::Int8)], &body).is_empty());
        let loose = [
            if_("x >= -129 && x <= 127", vec![var("w", i8t, "x"), ret("w")]),
            ret("0"),
        ];
        assert_eq!(
            analyse(&[("x", SceType::Int32)], &[("w", SceType::Int8)], &loose),
            vec![("x".to_string(), HazardKind::DoesNotFit)]
        );
    }

    /// The request docs/adr/0063 answers: a tick counter that wraps, in a body
    /// that does not declare `may-fail`. The subtraction is the case the
    /// function exists for, and a total operation records no hazard.
    #[test]
    fn a_wrapping_subtraction_of_two_parameters_is_not_a_hazard() {
        let params = [
            ("now", SceType::Uint32),
            ("last", SceType::Uint32),
            ("period", SceType::Uint32),
        ];
        assert!(analyse(&params, &[], &[ret("wrappingSub(now, last) >= period")]).is_empty());
        assert!(analyse_returning(
            &params,
            &[],
            Some(SceType::Uint32),
            &[ret("saturatingSub(period, wrappingSub(now, last))")]
        )
        .is_empty());
        // The same subtraction as written can fail, which is why it is refused.
        assert_eq!(
            analyse(&params, &[], &[ret("now - last >= period")]),
            vec![("now - last >= period".to_string(), HazardKind::Overflow)]
        );
    }

    /// A hazard inside an operand is still reported: the operand is an
    /// operation of its own.
    #[test]
    fn a_hazard_inside_a_total_operand_is_reported() {
        let body = [ret("wrappingAdd(x + 1, 0)")];
        assert_eq!(
            analyse(&[("x", SceType::Uint8)], &[], &body),
            vec![("wrappingAdd(x + 1, 0)".to_string(), HazardKind::Overflow)]
        );
        assert!(analyse(&[("x", SceType::Uint8)], &[], &[ret("wrappingAdd(x, 1)")]).is_empty());
    }

    /// A wrap that moves the whole range keeps it exact, so the value fits a
    /// narrower place it lands in; a saturated one is clamped to its bounds.
    #[test]
    fn a_total_operation_keeps_the_exact_range_it_can() {
        // x in 0..=3: x - 10 wraps every value into 246..=249, not a uint8.
        let wrapped = [
            if_(
                "x <= 3",
                vec![var("w", u8t(), "wrappingSub(x, 10) - 246"), ret("w")],
            ),
            ret("0"),
        ];
        assert!(analyse(&[("x", SceType::Uint8)], &[("w", SceType::Uint8)], &wrapped).is_empty());
        // A range that crosses the wrap point is the whole type, and the
        // subtraction below it can fail.
        let crossing = [ret("wrappingSub(x, 10) - 246")];
        assert_eq!(
            analyse(&[("x", SceType::Uint8)], &[], &crossing),
            vec![("wrappingSub(x, 10) - 246".to_string(), HazardKind::Overflow)]
        );
        // saturatingSub(x, 200) is 0..=55: adding 200 stays in uint8.
        let clamped = [ret("saturatingSub(x, 200) + 200")];
        assert!(analyse(&[("x", SceType::Uint8)], &[], &clamped).is_empty());
    }

    /// `max` and `min` take the greater or the lesser of their operands'
    /// ranges, corner by corner: a remaining time held at least 1 is at least
    /// 1, so 1 less than it is proven.
    #[test]
    fn a_lattice_operation_keeps_the_range_of_its_operands() {
        let params = [("timeout", SceType::Uint32), ("spent", SceType::Uint32)];
        assert!(analyse(
            &params,
            &[],
            &[ret("max(saturatingSub(timeout, spent), 1) - 1")]
        )
        .is_empty());
        // Without the floor, 0 - 1 can fail.
        assert_eq!(
            analyse(&params, &[], &[ret("saturatingSub(timeout, spent) - 1")]),
            vec![(
                "saturatingSub(timeout, spent) - 1".to_string(),
                HazardKind::Overflow
            )]
        );
        // min(x, 200) is 0..=200 on a uint8: 55 more stays in it, 56 does not.
        assert!(analyse(&[("x", SceType::Uint8)], &[], &[ret("min(x, 200) + 55")]).is_empty());
        assert_eq!(
            analyse(&[("x", SceType::Uint8)], &[], &[ret("min(x, 200) + 56")]),
            vec![("min(x, 200) + 56".to_string(), HazardKind::Overflow)]
        );
    }

    /// The exact range of a product of two `uint64` values passes `i128`; the
    /// analysis holds it at `i128`'s bound rather than overflowing.
    #[test]
    fn a_product_of_two_uint64_values_is_judged_without_overflowing_the_analysis() {
        let body = [ret("a * b")];
        assert_eq!(
            analyse(
                &[("a", SceType::Uint64), ("b", SceType::Uint64)],
                &[],
                &body
            ),
            vec![("a * b".to_string(), HazardKind::Overflow)]
        );
        let total = [ret("wrappingMul(a, b)")];
        assert!(analyse(
            &[("a", SceType::Uint64), ("b", SceType::Uint64)],
            &[],
            &total
        )
        .is_empty());
    }

    /// Whether every integer `+ - * / %` and unary `-` of `written` is proven
    /// unable to fail by the declared types of the names it reads
    /// ([`proven_operations`]), each name typed as `names` gives and the value
    /// landing in `place`. Panics on an expression that holds none, so a case
    /// cannot pass for want of an operation to judge.
    fn proven(names: &[(&str, SceType)], place: SceType, written: &str) -> bool {
        fn operations<'t>(node: &'t TypedExpr, out: &mut Vec<&'t TypedExpr>) {
            let arithmetic = matches!(
                &node.kind,
                ExprKind::Binary {
                    op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
                    ..
                }
            ) || (matches!(
                &node.kind,
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    ..
                }
            ) && !is_integer_literal(node));
            if arithmetic && matches!(node.ty, InferredType::Int { .. }) {
                out.push(node);
            }
            for child in node.children() {
                operations(child, out);
            }
        }
        let mut ctx = TypeCtx::new();
        for (name, ty) in names {
            ctx.insert_var(name, InferredType::from_sce_type(ty));
        }
        let tree = judged(
            written,
            &ctx,
            Expected::Hint(InferredType::from_sce_type(&place)),
        )
        .expect("the expression types");
        let mut found = Vec::new();
        operations(&tree, &mut found);
        assert!(!found.is_empty(), "`{written}` holds no integer operation");
        let proof = proven_operations(&tree, &ctx, &HashMap::new());
        found.iter().all(|node| proof.holds(node))
    }

    /// docs/adr/0133: a sum of two `uint8` values computed as a `uint8` can
    /// pass 255, so it is not proven, whatever it is stored into.
    #[test]
    fn a_sum_that_can_pass_its_type_is_not_proven() {
        let names = [("a", SceType::Uint8), ("b", SceType::Uint8)];
        assert!(!proven(&names, SceType::Uint8, "a + b"));
        assert!(!proven(&names, SceType::Uint8, "a + 1"));
        assert!(!proven(&names, SceType::Uint8, "a - b"));
    }

    /// docs/adr/0133: an operation whose result the declared ranges of its
    /// operands hold in its type is proven, so a halved `uint8` plus one is.
    #[test]
    fn an_operation_the_declared_ranges_keep_in_its_type_is_proven() {
        let names = [("a", SceType::Uint8), ("wide", SceType::Uint32)];
        assert!(proven(&names, SceType::Uint8, "a / 2 + 1"));
        assert!(proven(&names, SceType::Uint32, "wide % 10"));
        assert!(proven(&names, SceType::Uint32, "wide / 3 * 2"));
    }

    /// docs/adr/0172, D1a: an operation over an input is judged at the range the
    /// input declares, in a tree that spells the input as its target does too.
    /// Red if the range is looked up by the author's name in a renamed tree.
    #[test]
    fn an_input_is_read_at_its_declared_range_by_the_name_the_target_gives_it() {
        let uint64 = InferredType::Int {
            signed: false,
            bits: 64,
        };
        let mut ctx = TypeCtx::new();
        ctx.insert_var("lease", uint64);
        ctx.insert_input_range("lease", (1, 1000));
        let written =
            judged("lease + 1", &ctx, Expected::Hint(uint64)).expect("the expression types");
        assert!(proven_operations(&written, &ctx, &HashMap::new()).holds(&written));

        let renames = HashMap::from([("lease", "self.inputs.lease")]);
        let mut spelled = written.clone();
        let ExprKind::Binary { left, .. } = &mut spelled.kind else {
            panic!("a sum");
        };
        left.kind = ExprKind::Raw("self.inputs.lease".to_string());
        assert!(proven_operations(&spelled, &ctx, &renames).holds(&spelled));
        assert!(
            !proven_operations(&spelled, &ctx, &HashMap::new()).holds(&spelled),
            "a name no range is declared for holds any value of its type"
        );
    }

    /// docs/adr/0133: a divisor the declared type lets be 0 is not proven,
    /// and one a condition of the same expression keeps from 0 is.
    #[test]
    fn a_divisor_that_can_be_zero_is_not_proven_unless_the_expression_rules_it_out() {
        let names = [("a", SceType::Uint8), ("b", SceType::Uint8)];
        assert!(!proven(&names, SceType::Uint8, "a / b"));
        assert!(!proven(&names, SceType::Uint8, "a % b"));
        assert!(proven(&names, SceType::Uint8, "b !== 0 ? a / b : 0"));
    }

    /// docs/adr/0133: a name read where a condition of the expression holds is
    /// read at the range the condition leaves it, as a guard narrows a name in
    /// an algorithm's body.
    #[test]
    fn a_condition_of_the_expression_narrows_what_its_branch_reads() {
        let names = [("n", SceType::Uint8)];
        assert!(proven(&names, SceType::Uint8, "n > 0 ? n - 1 : 0"));
        assert!(!proven(&names, SceType::Uint8, "n >= 0 ? n - 1 : 0"));
        assert!(proven(&names, SceType::Uint8, "n < 255 ? n + 1 : n"));
    }

    /// docs/adr/0133: the signed minimum has no negation and no quotient by -1
    /// in its type, so neither is proven over a declared signed range.
    #[test]
    fn a_signed_negation_or_division_by_minus_one_is_not_proven() {
        let names = [("x", SceType::Int16)];
        assert!(!proven(&names, SceType::Int16, "-x"));
        assert!(!proven(&names, SceType::Int16, "x / -1"));
        assert!(proven(&names, SceType::Int16, "x / 2"));
    }

    /// An append the analysis could not prove within its buffer: what was
    /// appended, to which buffer, the buffer's capacity and the length the
    /// append can reach.
    type Unproven = (String, String, Option<i128>, Option<i128>);

    /// `<sce:append target="{target}" expr="{expr}"/>`.
    fn append_to(target: &str, expr: &str) -> AlgorithmStmt {
        AlgorithmStmt::Append {
            target: target.into(),
            target_spelling: None,
            expr: expr.into(),
            expr_spelling: None,
        }
    }

    /// `<sce:var name="{name}" type="bytes[{bound}]"/>`: a byte buffer,
    /// declared empty.
    fn byte_buffer(name: &str, bound: u32) -> AlgorithmStmt {
        AlgorithmStmt::Var {
            name: name.into(),
            name_spelling: None,
            sce_type: AlgorithmValueType::algorithm_from_attr(&format!("bytes[{bound}]"))
                .expect("a byte buffer is an algorithm's local"),
            init: None,
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        }
    }

    /// `name`, of type `ty`, holds at most the bound its type states, where it
    /// states one, in `ctx`, as the scope of an algorithm's body has it of a
    /// parameter and a text local ([`TypeCtx::stated_lengths`]).
    fn state_bound<'a>(ctx: &mut TypeCtx<'a>, name: &'a str, ty: &AlgorithmValueType) {
        if let Some(bound) = ty.stated_outer_bound() {
            ctx.stated_lengths.insert(name, bound.clone());
        }
    }

    /// The appends of `body` to its byte buffer `out` the analysis could not
    /// prove within the buffer's bound, as `(appended, buffer, capacity,
    /// reached)`: each of `params` and `locals` typed as spelled.
    fn unproven_appends(
        params: &[(&str, &str)],
        locals: &[(&str, &str)],
        body: &[AlgorithmStmt],
    ) -> Vec<Unproven> {
        unproven_appends_calling(params, locals, &[], body)
    }

    /// [`unproven_appends`] of a body that calls `callees`, each a name and
    /// the signature it is registered under.
    fn unproven_appends_calling(
        params: &[(&str, &str)],
        locals: &[(&str, &str)],
        callees: &[(&str, crate::forge::types::FuncSig)],
        body: &[AlgorithmStmt],
    ) -> Vec<Unproven> {
        let typed = |spelled: &str| {
            AlgorithmValueType::algorithm_from_attr(spelled)
                .unwrap_or_else(|| panic!("`{spelled}` is an algorithm's type"))
        };
        let mut ctx = TypeCtx::new();
        for (n, spelled) in params.iter().chain(locals) {
            let ty = typed(spelled);
            let scalar = ty
                .scalar()
                .unwrap_or_else(|| panic!("`{spelled}` is a number, a text or a byte string"));
            ctx.insert_var(n, InferredType::from_sce_type(scalar));
            state_bound(&mut ctx, n, &ty);
        }
        ctx.insert_var("out", InferredType::BytesBuffer);
        for (name, signature) in callees {
            ctx.insert_func(name, signature.clone());
        }
        let params: Vec<(String, AlgorithmValueType)> = params
            .iter()
            .map(|(n, spelled)| (n.to_string(), typed(spelled)))
            .collect();
        judge(&params, None, body, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .appends
            .into_iter()
            .map(|append| (append.expr, append.buffer, append.capacity, append.reached))
            .collect()
    }

    /// The four bytes of a frame's header, then a pad byte while the frame is
    /// shorter than its 8: the guard holds the length at most 7 where the
    /// pad is appended, so every append is proven within the 8 bytes. The
    /// loop's `max-iter` plays no part: the analysis reads the guard alone.
    #[test]
    fn an_append_a_length_guard_holds_below_the_bound_is_proven() {
        let bytes = [
            ("b0", "uint8"),
            ("bs", "uint8"),
            ("stmin", "uint8"),
            ("pad", "uint8"),
        ];
        let body = [
            byte_buffer("out", 8),
            append_to("out", "b0"),
            append_to("out", "bs"),
            append_to("out", "stmin"),
            while_("len(out) < 8", 5, vec![append_to("out", "pad")]),
            ret("out"),
        ];
        let found = unproven_appends(&bytes, &[], &body);
        assert!(found.is_empty(), "{found:?}");
    }

    /// A message copied a byte a round while fewer than 7 are taken, after
    /// one byte, then padded to 8: the copy's length stays at most one past
    /// the count it has taken (`len(out) - taken <= 1`, kept by a round that
    /// moves both by one and through the loop's widening), so the guard on
    /// the count bounds the buffer, and the pad's own guard bounds the rest.
    #[test]
    fn an_append_a_counter_moving_with_the_length_bounds_is_proven() {
        let params = [("b0", "uint8"), ("pad", "uint8"), ("msg", "bytes")];
        let locals = [("i", "uint32"), ("taken", "uint32")];
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let body = [
            byte_buffer("out", 8),
            append_to("out", "b0"),
            var("i", u32t(), "0"),
            var("taken", u32t(), "0"),
            while_(
                "(i < len(msg)) && (taken < 7)",
                7,
                vec![
                    append_to("out", "msg[i]"),
                    assign("i", "i + 1"),
                    assign("taken", "taken + 1"),
                ],
            ),
            while_("len(out) < 8", 7, vec![append_to("out", "pad")]),
            ret("out"),
        ];
        let found = unproven_appends(&params, &locals, &body);
        assert!(found.is_empty(), "{found:?}");
    }

    /// Three bytes, then six pads counted by a counter: the length is at
    /// most three past the counter, the counter at most 5 where a pad is
    /// appended, so the ninth byte of an 8-byte buffer is reachable and the
    /// append is named with the 9 the analysis found it can reach.
    #[test]
    fn an_append_that_can_pass_the_bound_is_named_with_what_it_reaches() {
        let bytes = [
            ("b0", "uint8"),
            ("bs", "uint8"),
            ("stmin", "uint8"),
            ("pad", "uint8"),
        ];
        let body = [
            byte_buffer("out", 8),
            append_to("out", "b0"),
            append_to("out", "bs"),
            append_to("out", "stmin"),
            var("k", AlgorithmValueType::Scalar(SceType::Uint32), "0"),
            while_(
                "k < 6",
                6,
                vec![append_to("out", "pad"), assign("k", "k + 1")],
            ),
            ret("out"),
        ];
        assert_eq!(
            unproven_appends(&bytes, &[("k", "uint32")], &body),
            vec![("pad".to_string(), "out".to_string(), Some(8), Some(9))]
        );
    }

    /// A loop nothing about the buffer's length guards (a flag ends it)
    /// grows the buffer past every bound the widening keeps: the append is
    /// named with no length proven.
    #[test]
    fn an_append_no_guard_bounds_is_named_with_no_length_proven() {
        let body = [
            byte_buffer("out", 8),
            var("go", AlgorithmValueType::Scalar(SceType::Bool), "true"),
            while_(
                "go",
                3,
                vec![append_to("out", "pad"), assign("go", "pad > 3")],
            ),
            ret("out"),
        ];
        assert_eq!(
            unproven_appends(&[("pad", "uint8")], &[("go", "bool")], &body),
            vec![("pad".to_string(), "out".to_string(), Some(8), None)]
        );
    }

    /// The body of a walk of the list `digest`, `body`, after eight words
    /// are appended to it, and a byte buffer `out` of `bound` bytes declared
    /// before it: the appends the analysis could not prove within `out`, as
    /// [`unproven_appends`] reads them.
    fn walked(bound: u32, body: Vec<AlgorithmStmt>) -> Vec<Unproven> {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint64).expect("uint64 is a list element");
        let mut ctx = TypeCtx::new();
        for name in ["h", "v"] {
            ctx.insert_var(name, InferredType::from_sce_type(&SceType::Uint64));
        }
        for name in ["b0", "b3"] {
            ctx.insert_var(name, InferredType::from_sce_type(&SceType::Uint8));
        }
        ctx.insert_var("digest", InferredType::ListBuffer(words));
        ctx.insert_var("out", InferredType::BytesBuffer);
        let params = vec![("h".to_string(), AlgorithmValueType::Scalar(SceType::Uint64))];
        let mut stmts = vec![AlgorithmStmt::Var {
            name: "digest".into(),
            name_spelling: None,
            sce_type: AlgorithmValueType::algorithm_from_attr("list<uint64>[8]")
                .expect("a list of uint64 is an algorithm's local"),
            init: None,
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        }];
        stmts.extend((0..8).map(|_| append_to("digest", "h")));
        stmts.push(byte_buffer("out", bound));
        stmts.push(AlgorithmStmt::Foreach {
            item: "v".into(),
            source: "digest".into(),
            source_spelling: None,
            key: None,
            key_spelling: None,
            body,
        });
        stmts.push(ret("out"));
        judge(&params, None, &stmts, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .appends
            .into_iter()
            .map(|append| (append.expr, append.buffer, append.capacity, append.reached))
            .collect()
    }

    /// The eight words of a digest written four bytes each by a walk of the
    /// list that holds them (sce:std/hash/sha256.scxml): the walk makes at
    /// most eight rounds, the list's length, and each round adds four bytes,
    /// so 32 bytes hold every append, and in 31 the last append of the last
    /// round is named with the 32 it can reach.
    #[test]
    fn a_walk_adds_at_most_its_rounds_shares() {
        let four_bytes = || {
            vec![
                var("b3", u8t(), "(v >> 24) & 255"),
                var("b0", u8t(), "v & 255"),
                append_to("out", "b3"),
                append_to("out", "b0"),
                append_to("out", "b3"),
                append_to("out", "b0"),
            ]
        };
        let found = walked(32, four_bytes());
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            walked(31, four_bytes()),
            vec![("b0".to_string(), "out".to_string(), Some(31), Some(32))]
        );
    }

    /// A round's share is the most any path through the body adds: two bytes
    /// where a branch appends them, none where it does not, so eight rounds
    /// reach 16.
    #[test]
    fn a_walks_share_is_the_most_a_path_through_its_round_adds() {
        let two_bytes = || {
            vec![
                var("b0", u8t(), "v & 255"),
                if_(
                    "v > 3",
                    vec![append_to("out", "b0"), append_to("out", "b0")],
                ),
            ]
        };
        let found = walked(16, two_bytes());
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            walked(15, two_bytes()),
            vec![("b0".to_string(), "out".to_string(), Some(15), Some(16))]
        );
    }

    /// A text appended whole adds its bytes as far as its bound states them:
    /// a literal of two and a parameter of at most 14 fill 16 exactly, and a
    /// parameter of at most 15 can reach 17.
    #[test]
    fn a_text_appended_whole_adds_the_bytes_its_bound_states() {
        let body = [
            byte_buffer("out", 16),
            append_to("out", "'K-'"),
            append_to("out", "label"),
            ret("out"),
        ];
        let found = unproven_appends(&[("label", "string[14]")], &[], &body);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            unproven_appends(&[("label", "string[15]")], &[], &body),
            vec![("label".to_string(), "out".to_string(), Some(16), Some(17))]
        );
    }

    /// docs/adr/0210, D4: a call appended whole adds at most the bound its
    /// callee's return states, whatever room the lowering hands the callee,
    /// so two calls of a callee that returns `bytes[8]` fit a buffer of 16
    /// bytes and a third can reach 24. A callee whose signature states no
    /// bound adds a length nothing here knows.
    #[test]
    fn a_call_appended_whole_adds_the_bytes_its_callees_return_states() {
        use crate::forge::types::FuncSig;
        let callee = |ret_bound: Option<u64>| FuncSig {
            ret_bound,
            ..FuncSig::new(
                vec![InferredType::from_sce_type(&SceType::Uint32)],
                InferredType::Bytes,
            )
        };
        let twice = [
            byte_buffer("out", 16),
            append_to("out", "U32(a)"),
            append_to("out", "U32(b)"),
            ret("out"),
        ];
        let params = [("a", "uint32"), ("b", "uint32"), ("c", "uint32")];
        let found = unproven_appends_calling(&params, &[], &[("U32", callee(Some(8)))], &twice);
        assert!(found.is_empty(), "{found:?}");
        let thrice = [
            byte_buffer("out", 16),
            append_to("out", "U32(a)"),
            append_to("out", "U32(b)"),
            append_to("out", "U32(c)"),
            ret("out"),
        ];
        assert_eq!(
            unproven_appends_calling(&params, &[], &[("U32", callee(Some(8)))], &thrice),
            vec![("U32(c)".to_string(), "out".to_string(), Some(16), Some(24))]
        );
        assert_eq!(
            unproven_appends_calling(&params, &[], &[("U32", callee(None))], &twice),
            vec![
                ("U32(a)".to_string(), "out".to_string(), Some(16), None),
                ("U32(b)".to_string(), "out".to_string(), Some(16), None),
            ]
        );
    }

    /// Whether `proof` holds of the root of `written`, an expression of
    /// `body`, by what the analysis of `body` proved ([`ProvenInBody`]): every
    /// name in `names` typed as given, the first `params` of them parameters,
    /// and `written` typed in the place `place` as the renderer lowers it.
    fn proven_in_body(
        names: &[(&str, SceType)],
        params: usize,
        body: &[AlgorithmStmt],
        written: &str,
        place: SceType,
        proof: Proof,
    ) -> bool {
        let mut ctx = TypeCtx::new();
        for (n, t) in names {
            ctx.insert_var(n, InferredType::from_sce_type(t));
        }
        let signature: Vec<(String, AlgorithmValueType)> = names[..params]
            .iter()
            .map(|(n, t)| (n.to_string(), AlgorithmValueType::of_scalar(t.clone())))
            .collect();
        let ret = AlgorithmValueType::of_scalar(SceType::Uint8);
        let proven = judge(&signature, Some(&ret), body, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .proven;
        let tree = judged(
            written,
            &ctx,
            Expected::Hint(InferredType::from_sce_type(&place)),
        )
        .expect("the expression types");
        proven
            .get(written)
            .is_some_and(|operations| operations.holds_as(proof, &tree))
    }

    /// An operation a guard proves is proven where the body writes it once,
    /// and an expression written at two points is proven only where both are:
    /// `x + 1` under `x < 10` is, and the same text unguarded beside it can
    /// pass 255, so neither is (a `may-fail` body checks both).
    #[test]
    fn an_expression_is_proven_only_where_every_point_of_it_is() {
        let names = [("x", SceType::Uint8), ("y", SceType::Uint8)];
        let guarded = vec![
            var("y", u8t(), "0"),
            if_("x < 10", vec![assign("y", "x + 1")]),
            ret("y"),
        ];
        assert!(proven_in_body(
            &names,
            1,
            &guarded,
            "x + 1",
            SceType::Uint8,
            Proof::Arithmetic
        ));
        let mut twice = guarded.clone();
        twice.insert(2, assign("y", "x + 1"));
        assert!(!proven_in_body(
            &names,
            1,
            &twice,
            "x + 1",
            SceType::Uint8,
            Proof::Arithmetic
        ));
    }

    /// A value stored in a place is proven to fit where its range lies in the
    /// place's type, and the place is part of the proof: `w & 255` fits a
    /// `uint8`; `w` fits the `uint32` it is stored in at one point and not the
    /// `uint8` it is stored in at another, each judged apart.
    #[test]
    fn a_store_is_proven_to_fit_where_its_range_lies_in_its_place() {
        let names = [
            ("w", SceType::Uint32),
            ("low", SceType::Uint8),
            ("high", SceType::Uint8),
            ("same", SceType::Uint32),
        ];
        let body = [
            var("low", u8t(), "w & 255"),
            var("high", u8t(), "w"),
            var("same", AlgorithmValueType::Scalar(SceType::Uint32), "w"),
            ret("low ^ high"),
        ];
        let into = |place: SceType| {
            Proof::fits_in(InferredType::from_sce_type(&place)).expect("an integer place")
        };
        assert!(proven_in_body(
            &names,
            1,
            &body,
            "w & 255",
            SceType::Uint8,
            into(SceType::Uint8)
        ));
        assert!(!proven_in_body(
            &names,
            1,
            &body,
            "w",
            SceType::Uint8,
            into(SceType::Uint8)
        ));
        assert!(proven_in_body(
            &names,
            1,
            &body,
            "w",
            SceType::Uint32,
            into(SceType::Uint32)
        ));
    }

    /// A nest of `depth` walks, each of a list of its own: a counter of its
    /// rounds, an accumulator and an append to one list in each, the shape of a
    /// body that joins several lists by scanning them. Its analysis, as
    /// [`judge`] runs it.
    fn walks_nested(depth: usize) -> Judgement {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint32).expect("uint32 is a list element");
        let names: Vec<[String; 3]> = (0..depth)
            .map(|level| {
                [
                    format!("xs{level}"),
                    format!("v{level}"),
                    format!("k{level}"),
                ]
            })
            .collect();
        let mut ctx = TypeCtx::new();
        ctx.insert_var("n", InferredType::from_sce_type(&SceType::Uint64));
        ctx.insert_var("out", InferredType::ListBuffer(words));
        let mut params = Vec::new();
        for [list, item, counter] in &names {
            ctx.insert_var(list, InferredType::List(words));
            ctx.insert_var(item, InferredType::from_sce_type(&SceType::Uint32));
            ctx.insert_var(counter, InferredType::from_sce_type(&SceType::Uint32));
            let ty = AlgorithmValueType::algorithm_from_attr("list<uint32>[64]")
                .expect("a list of uint32 is a parameter");
            state_bound(&mut ctx, list, &ty);
            params.push((list.clone(), ty));
        }
        let mut inner: Vec<AlgorithmStmt> = Vec::new();
        for level in (0..depth).rev() {
            let mut body = vec![var(
                &format!("k{level}"),
                AlgorithmValueType::Scalar(SceType::Uint32),
                "0",
            )];
            body.append(&mut inner);
            body.push(if_(
                &format!("v{level} > 3"),
                vec![assign("n", "n + 1"), append_to("out", &format!("v{level}"))],
            ));
            body.push(assign(&format!("k{level}"), &format!("k{level} + 1")));
            inner = vec![AlgorithmStmt::Foreach {
                item: format!("v{level}"),
                source: format!("xs{level}"),
                source_spelling: None,
                key: None,
                key_spelling: None,
                body,
            }];
        }
        let mut stmts = vec![
            AlgorithmStmt::Var {
                name: "out".into(),
                name_spelling: None,
                sce_type: AlgorithmValueType::algorithm_from_attr("list<uint32>[4096]")
                    .expect("a list of uint32 is an algorithm's local"),
                init: None,
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            },
            var("n", AlgorithmValueType::Scalar(SceType::Uint64), "0"),
        ];
        stmts.append(&mut inner);
        stmts.push(ret("n"));
        judge(&params, None, &stmts, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
    }

    /// A nest of `depth` counted loops, each guarded by its own counter.
    fn whiles_nested(depth: usize) -> Judgement {
        let counters: Vec<String> = (0..depth).map(|level| format!("i{level}")).collect();
        let mut ctx = TypeCtx::new();
        ctx.insert_var("n", InferredType::from_sce_type(&SceType::Uint64));
        for counter in &counters {
            ctx.insert_var(counter, InferredType::from_sce_type(&SceType::Uint8));
        }
        let mut inner: Vec<AlgorithmStmt> = vec![assign("n", "n + 1")];
        for level in (0..depth).rev() {
            let i = format!("i{level}");
            let mut body = inner;
            body.push(assign(&i, &format!("{i} + 1")));
            inner = vec![var(&i, u8t(), "0"), while_(&format!("{i} < 10"), 16, body)];
        }
        let mut stmts = vec![var("n", AlgorithmValueType::Scalar(SceType::Uint64), "0")];
        stmts.append(&mut inner);
        stmts.push(ret("n"));
        judge(&[], None, &stmts, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
    }

    thread_local! {
        /// Whether the analysis of this thread solves every loop from the
        /// start, and takes no climb from the iteration around it
        /// ([`Analysis::climbed`]): what the test of that compares with.
        pub(super) static EVERY_LOOP_AFRESH: std::cell::Cell<bool> =
            const { std::cell::Cell::new(false) };
    }

    /// A nest of `depth` walks of one list, each storing a number of its own
    /// before the next begins: no loop leaves a state the one around it did not
    /// meet the next with.
    fn stores_nested(depth: usize) -> Judgement {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint32).expect("uint32 is a list element");
        let u32t = AlgorithmValueType::Scalar(SceType::Uint32);
        let list = AlgorithmValueType::algorithm_from_attr("list<uint32>[4]")
            .expect("a list of uint32 is a parameter");
        let mut ctx = TypeCtx::new();
        ctx.insert_var("held", InferredType::List(words));
        ctx.insert_var("b", InferredType::from_sce_type(&SceType::Uint32));
        state_bound(&mut ctx, "held", &list);
        let items: Vec<String> = (0..depth).map(|level| format!("v{level}")).collect();
        for item in &items {
            ctx.insert_var(item, InferredType::from_sce_type(&SceType::Uint32));
        }
        let mut inner = Vec::new();
        for (level, item) in items.iter().enumerate().rev() {
            let mut body = vec![assign("b", &(1000 + level).to_string())];
            body.append(&mut inner);
            inner = vec![walk_of(item, "held", body)];
        }
        let mut stmts = vec![var("b", u32t, "0")];
        stmts.append(&mut inner);
        stmts.push(ret("b"));
        judge(
            &[("held".to_string(), list)],
            None,
            &stmts,
            &ctx,
            &BTreeMap::new(),
        )
        .expect("every expression of a unit-test body types")
    }

    /// The reporting pass over a loop goes on from where the iteration of that
    /// loop left the ones inside it, so a nest whose loops are met with one
    /// state each is judged in work that grows as the nest does. Solved from
    /// the start at each depth it grew with the square: 40 walks judged
    /// more than ten times what 10 did.
    #[test]
    fn a_nest_of_walks_met_with_one_state_each_is_judged_in_work_linear_in_its_depth() {
        let of = |depth| stores_nested(depth).steps;
        let (ten, forty) = (of(10), of(40));
        assert!(forty <= 5 * ten, "10 walks took {ten}, 40 took {forty}");
    }

    /// A climb taken from the iteration around a loop changes nothing of what
    /// is judged: each nest comes out as it does with every loop solved from
    /// the start.
    #[test]
    fn a_climb_taken_from_the_loop_around_judges_as_one_made_afresh() {
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        // Loops of a value the loop around moves, of one it holds, and one
        // whose condition a round of the loop around decides.
        let mixed = |capacity: u32| {
            nested_appends(capacity, &|| {
                vec![
                    var("i", u32t(), "0"),
                    walk_of(
                        "x",
                        "xs",
                        vec![
                            var("k", u32t(), "0"),
                            while_(
                                "k < 4",
                                8,
                                vec![
                                    walk_of("y", "ys", vec![append_to("out", "y")]),
                                    assign("k", "k + 1"),
                                ],
                            ),
                            walk_of("y", "ys", vec![assign("i", "k")]),
                            append_to("out", "i"),
                        ],
                    ),
                ]
            })
        };
        let judged = || {
            let mut said = vec![format!("{:?} {:?}", mixed(8), mixed(200))];
            for depth in 1..=5 {
                for nest in [stores_nested, whiles_nested, walks_nested] {
                    let j = nest(depth);
                    said.push(format!(
                        "{:?} {:?} {:?} {:?} {:?} {:?}",
                        j.hazards, j.appends, j.stores, j.held, j.shifts, j.proven
                    ));
                }
            }
            said
        };
        let taken = judged();
        EVERY_LOOP_AFRESH.set(true);
        let afresh = judged();
        let steps = stores_nested(5).steps;
        EVERY_LOOP_AFRESH.set(false);
        assert_eq!(taken, afresh);
        assert!(stores_nested(5).steps < steps, "no climb was taken");
    }

    /// A short-circuit guard is read by the operation it guards, as far as
    /// what it says of a difference: in `a || b`, `b` is judged where `a`
    /// failed, in `a && b` where `a` held, and each branch of a conditional
    /// where its test says so. `v <= top || v - top !== 1` subtracts only
    /// where `v` is above `top`, which no range of either says.
    #[test]
    fn a_difference_a_short_circuit_guard_holds_positive_is_proven() {
        let names = [("v", SceType::Uint32), ("top", SceType::Uint32)];
        for guarded in [
            "v <= top || v - top !== 1",
            "v > top && v - top === 1",
            "v < top || v - top > 3",
            "!(v <= top) && v - top - 1 < 9",
        ] {
            let body = [if_(guarded, vec![ret("v")]), ret("top")];
            assert!(analyse(&names, &[], &body).is_empty(), "{guarded}");
        }
        let body = [ret("v > top ? v - top : 0")];
        assert!(
            analyse_returning(&names, &[], Some(SceType::Uint32), &body).is_empty(),
            "a conditional's branch"
        );
        // Where nothing holds `v` at least `top`, the difference can fall
        // below 0, and is refused.
        for unguarded in ["v - top !== 1", "v >= 1 && v - top !== 1"] {
            let body = [if_(unguarded, vec![ret("v")]), ret("top")];
            assert!(
                analyse(&names, &[], &body)
                    .iter()
                    .any(|(expr, kind)| expr == unguarded && *kind == HazardKind::Overflow),
                "{unguarded}"
            );
        }
    }

    /// A counter guarded by the loop around an inner loop keeps, after both,
    /// the bound its guard imposes: the inner loop met in each round of the
    /// outer one keeps its head between them, and holds what it does not
    /// write, the outer counter among it, at what it was when it was entered.
    #[test]
    fn a_counter_read_after_a_loop_with_a_loop_inside_keeps_its_bound() {
        let nested = |returned: &str| {
            [
                var("i", u8t(), "0"),
                while_(
                    "i < 200",
                    256,
                    vec![
                        var("j", u8t(), "0"),
                        while_("j < 10", 16, vec![assign("j", "j + 1")]),
                        assign("i", "i + 1"),
                    ],
                ),
                ret(returned),
            ]
        };
        let locals = [("i", SceType::Uint8), ("j", SceType::Uint8)];
        assert!(analyse(&[], &locals, &nested("i + 50")).is_empty());
        assert_eq!(
            analyse(&[], &locals, &nested("i + 56")),
            vec![("i + 56".to_string(), HazardKind::Overflow)]
        );
    }

    /// The appends of a nest over `xs` (at most 8) and `ys` (at most 4)
    /// into `out` of `capacity`, as `(appended, reached)`.
    fn nested_appends(
        capacity: u32,
        nest: &dyn Fn() -> Vec<AlgorithmStmt>,
    ) -> Vec<(String, Option<i128>)> {
        let words =
            crate::forge::types::ListElem::of(&SceType::Uint32).expect("uint32 is a list element");
        let mut ctx = TypeCtx::new();
        ctx.insert_var("xs", InferredType::List(words));
        ctx.insert_var("ys", InferredType::List(words));
        ctx.insert_var("x", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("y", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("k", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("i", InferredType::from_sce_type(&SceType::Uint32));
        ctx.insert_var("out", InferredType::ListBuffer(words));
        let list = |spelled: &str| {
            AlgorithmValueType::algorithm_from_attr(spelled).expect("a list of uint32 is a type")
        };
        let (eight, four) = (list("list<uint32>[8]"), list("list<uint32>[4]"));
        state_bound(&mut ctx, "xs", &eight);
        state_bound(&mut ctx, "ys", &four);
        let params = vec![("xs".to_string(), eight), ("ys".to_string(), four)];
        let mut stmts = vec![AlgorithmStmt::Var {
            name: "out".into(),
            name_spelling: None,
            sce_type: list(&format!("list<uint32>[{capacity}]")),
            init: None,
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        }];
        stmts.extend(nest());
        stmts.push(ret("out"));
        judge(&params, None, &stmts, &ctx, &BTreeMap::new())
            .expect("every expression of a unit-test body types")
            .appends
            .into_iter()
            .map(|append| (append.expr, append.reached))
            .collect()
    }

    fn walk_of(item: &str, source: &str, body: Vec<AlgorithmStmt>) -> AlgorithmStmt {
        AlgorithmStmt::Foreach {
            item: item.into(),
            source: source.into(),
            source_spelling: None,
            key: None,
            key_spelling: None,
            body,
        }
    }

    /// An append to a walk's buffer beside a loop inside the walk, and one a
    /// guard on the buffer's length bounds around a walk, keep the proofs a
    /// loop alone has: the loop inside, met in each round of the walk, keeps
    /// its head between rounds and holds what it does not write, the
    /// buffer's length and the walk's counter of rounds, at what they were
    /// when it was entered.
    #[test]
    fn an_append_beside_a_loop_inside_a_walk_keeps_its_proof() {
        let u32t = || AlgorithmValueType::Scalar(SceType::Uint32);
        let beside_a_walk = || {
            vec![walk_of(
                "x",
                "xs",
                vec![
                    append_to("out", "x"),
                    walk_of("y", "ys", vec![assign("k", "y")]),
                ],
            )]
        };
        assert!(nested_appends(8, &beside_a_walk).is_empty());
        assert_eq!(
            nested_appends(7, &beside_a_walk),
            vec![("x".to_string(), Some(8))]
        );
        let after_a_while = || {
            vec![walk_of(
                "x",
                "xs",
                vec![
                    var("k", u32t(), "0"),
                    while_("k < 4", 8, vec![assign("k", "k + 1")]),
                    append_to("out", "x"),
                ],
            )]
        };
        assert!(nested_appends(8, &after_a_while).is_empty());
        let walk_in_a_guarded_while = || {
            vec![while_(
                "len(out) < 8",
                16,
                vec![walk_of("y", "ys", vec![append_to("out", "y")])],
            )]
        };
        assert!(nested_appends(40, &walk_in_a_guarded_while).is_empty());
    }

    /// The work of judging a nest of loops is a polynomial of its depth: a
    /// loop met in each round of the loop around it keeps its head from the
    /// round before ([`Analysis::kept_head`]), so it costs no round where its
    /// entry is inside that head and otherwise the rounds that raise it, a
    /// bounded number over all of them; it is solved whole once, on the
    /// reporting pass. Solved whole in every round of the loop around it, a
    /// nest of walks costs ten times as much for each level and one of
    /// counted loops seven times (a depth of 2: 908 and 123 statements judged,
    /// a depth of 4: 68157 and 6003), past both bounds below from a depth of 2.
    #[test]
    fn a_nest_of_loops_is_judged_in_work_polynomial_in_its_depth() {
        for depth in 1..=8_u64 {
            let walks = walks_nested(depth as usize);
            assert!(
                walks.steps <= 64 * depth.pow(3),
                "a nest of {depth} walks judged {} statements",
                walks.steps
            );
            // What the nest proves is what one level of it does: every
            // round adds to `n`, which no guard bounds.
            assert_eq!(
                walks
                    .hazards
                    .iter()
                    .map(|h| (h.expr.as_str(), h.kind))
                    .collect::<Vec<_>>(),
                vec![("n + 1", HazardKind::Overflow)]
            );
        }
        for depth in 1..=8_u64 {
            let whiles = whiles_nested(depth as usize);
            assert!(
                whiles.steps <= 16 * depth.pow(2),
                "a nest of {depth} counted loops judged {} statements",
                whiles.steps
            );
            assert_eq!(
                whiles
                    .hazards
                    .iter()
                    .map(|h| (h.expr.as_str(), h.kind))
                    .collect::<Vec<_>>(),
                vec![("n + 1", HazardKind::Overflow)]
            );
        }
    }

    /// The type an algorithm's slot writes as `written`.
    fn slot(written: &str) -> AlgorithmValueType {
        AlgorithmValueType::algorithm_from_attr(written).expect("a type an algorithm holds")
    }

    /// What [`judge`] says of `body`, whose algorithm takes `tag`, a
    /// `string[16]`, `long`, a `string[512]`, `given`, an
    /// `optional<string[512]>`, and `flag`, holds `held`, a `string[16]`, and
    /// `kept`, an `optional<string[16]>`, and returns `returned`.
    fn stored(returned: &str, body: &[AlgorithmStmt]) -> Judgement {
        use crate::forge::types::OptionalElem;
        let types: Vec<(&str, AlgorithmValueType)> = [
            ("tag", "string[16]"),
            ("long", "string[512]"),
            ("given", "optional<string[512]>"),
            ("held", "string[16]"),
            ("kept", "optional<string[16]>"),
        ]
        .into_iter()
        .map(|(name, written)| (name, slot(written)))
        .collect();
        let mut ctx = TypeCtx::new();
        ctx.insert_var("flag", InferredType::Bool);
        for (name, ty) in &types {
            let held = match ty.optional_elem() {
                Some(elem) => InferredType::Optional(OptionalElem::of_value(elem)),
                None => InferredType::Str,
            };
            ctx.insert_var(name, held);
            let bound = ty.whole_value_bound().expect("each states a bound");
            ctx.stated_lengths.insert(name, bound.clone());
        }
        judge(&[], Some(&slot(returned)), body, &ctx, &BTreeMap::new()).expect("the body types")
    }

    /// [`stored`] of a body that stores `value` in `held` where `guard` holds,
    /// and returns the length of `held`.
    fn stored_under(guard: &str, value: &str) -> Judgement {
        stored(
            "uint8",
            &[
                var("held", slot("string[16]"), "''"),
                if_(guard, vec![assign("held", value)]),
                ret("len(held)"),
            ],
        )
    }

    /// A value put whole in a text local is proven within its bound by what it
    /// reads and by what a guard holds of a length: a literal of 16 bytes, a
    /// parameter of the same bound, one of a wider bound under a guard, and
    /// either arm of a conditional where its test took it, a default and the
    /// operands of a concatenation. Each is held at the store, so nothing
    /// checks it when the body runs.
    #[test]
    fn a_text_stored_whole_is_proven_by_its_bounds_and_its_guards() {
        for (guard, value) in [
            ("flag", "'sixteen bytes ok'"),
            ("flag", "'éééééééé'"),
            ("flag", "tag"),
            ("flag", "flag ? tag : 'none'"),
            ("flag", "len(long) <= 16 ? long : tag"),
            ("len(long) <= 16", "long"),
            ("len(long) < 9", "long + '.' + 'seven..'"),
            ("given !== null && len(given.value) <= 16", "given.value"),
            ("given !== null && len(given.value) <= 16", "given ?? tag"),
        ] {
            let judgement = stored_under(guard, value);
            assert!(
                judgement.stores.is_empty(),
                "`{value}` under `{guard}`: {:?}",
                judgement.stores
            );
            assert!(
                judgement
                    .held
                    .contains(&("held".to_string(), value.to_string())),
                "`{value}` under `{guard}` is held: {:?}",
                judgement.held
            );
        }
    }

    /// A value the analysis cannot prove within the bound of the local it is
    /// put in is named with the local, its bound and the most the value can
    /// hold, and is held nowhere it is stored.
    #[test]
    fn a_text_stored_past_its_locals_bound_is_named_with_what_it_can_hold() {
        for (guard, value, most) in [
            ("flag", "'seventeen bytes!!'", 17),
            ("flag", "'ééééééééé'", 18),
            ("flag", "tag + '.'", 17),
            ("flag", "long", 512),
            ("flag", "flag ? tag : long", 512),
            ("flag", "given ?? tag", 512),
            ("len(long) <= 17", "long", 17),
        ] {
            let judgement = stored_under(guard, value);
            assert_eq!(judgement.stores.len(), 1, "`{value}` under `{guard}`");
            let store = &judgement.stores[0];
            assert_eq!(store.expr, value);
            assert_eq!(store.place, WholeValue::Local("held".to_string()));
            assert_eq!(store.bound, Some(16));
            assert_eq!(store.holds, TextBound::Bounded(most), "`{value}`");
            assert_eq!(
                judgement.held.iter().collect::<Vec<_>>(),
                vec![&("held".to_string(), "''".to_string())],
                "the init alone is held"
            );
        }
    }

    /// A value written the same at two places of the body is held only where
    /// each is proven: the lowering finds it by what is written and stored
    /// where, so one place no guard reaches leaves both checked.
    #[test]
    fn a_text_stored_at_two_places_is_held_only_where_each_is_proven() {
        let body = |second: AlgorithmStmt| {
            [
                var("held", slot("string[16]"), "''"),
                if_("len(long) <= 16", vec![assign("held", "long")]),
                second,
                ret("0"),
            ]
        };
        let long = ("held".to_string(), "long".to_string());
        let both = stored(
            "uint8",
            &body(if_("len(long) < 8", vec![assign("held", "long")])),
        );
        assert!(both.held.contains(&long) && both.stores.is_empty());
        let one = stored("uint8", &body(assign("held", "long")));
        assert!(!one.held.contains(&long));
        assert_eq!(one.stores.len(), 1);
    }

    /// Past a store the local holds at most its bound, whatever was put in it,
    /// and at most what the value holds where that is less: `20 - len(held)`
    /// cannot leave its type past the store of a longer text, which failed
    /// there or was refused, and `10 - len(held)` only where the value is
    /// proven of 10 bytes or fewer.
    #[test]
    fn a_text_local_holds_at_most_its_bound_past_a_store() {
        let read = |value: &str, from: u32| {
            stored(
                "uint32",
                &[
                    var("held", slot("string[16]"), value),
                    ret(&format!("{from} - len(held)")),
                ],
            )
            .hazards
            .into_iter()
            .map(|h| h.kind)
            .collect::<Vec<_>>()
        };
        assert!(read("long", 20).is_empty());
        assert!(read("'ten bytes.'", 10).is_empty());
        assert_eq!(read("tag", 10), vec![HazardKind::Overflow]);
        assert_eq!(read("long", 10), vec![HazardKind::Overflow]);
    }

    /// An optional local holds its present value to the bound its type states,
    /// an absent one holding none, and past the store the present value is
    /// read at that bound.
    #[test]
    fn an_optional_text_stored_whole_is_judged_by_its_present_value() {
        let run = |value: &str| {
            stored(
                "uint32",
                &[
                    var("kept", slot("optional<string[16]>"), value),
                    if_("kept !== null", vec![ret("20 - len(kept.value)")]),
                    ret("0"),
                ],
            )
        };
        for value in ["null", "tag", "'none'", "flag ? tag : null"] {
            let judgement = run(value);
            assert!(judgement.stores.is_empty(), "`{value}`");
            assert!(
                judgement
                    .held
                    .contains(&("kept".to_string(), value.to_string())),
                "`{value}`"
            );
        }
        for value in ["given", "long", "flag ? long : null"] {
            let judgement = run(value);
            assert_eq!(judgement.stores.len(), 1, "`{value}`");
            assert_eq!(
                judgement.stores[0].holds,
                TextBound::Bounded(512),
                "`{value}`"
            );
            assert!(judgement.hazards.is_empty(), "`{value}`");
        }
    }

    /// An optional text an algorithm returns is judged by the bound its return
    /// states, the bound a caller reads it at; a local of the type is within
    /// it, since each store of the local is held to it.
    #[test]
    fn an_optional_text_returned_is_judged_by_the_returns_bound() {
        let run = |value: &str| stored("optional<string[16]>", &[ret(value)]).stores;
        for value in ["null", "tag", "kept", "'none'"] {
            assert!(run(value).is_empty(), "`{value}`");
        }
        for value in ["given", "long"] {
            let stores = run(value);
            assert_eq!(stores.len(), 1, "`{value}`");
            assert_eq!(stores[0].place, WholeValue::Returned);
            assert_eq!(stores[0].bound, Some(16));
        }
    }

    /// The bounds of a zone written out pair by pair, and each step on them as
    /// its definition says it: what [`Zone`] and [`entailed`] are held to.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct Pairs(BTreeMap<(Term, Term), i128>);

    impl Pairs {
        fn of(zone: &Zone) -> Self {
            let terms = &zone.terms;
            let pair = |x: &Term, y: &Term| {
                let bound = zone.bound(x, y)?;
                Some(((x.clone(), y.clone()), bound))
            };
            Self(
                terms
                    .iter()
                    .flat_map(|x| terms.iter().filter_map(move |y| pair(x, y)))
                    .collect(),
            )
        }

        fn bound(&self, x: &Term, y: &Term) -> Option<i128> {
            if x == y {
                return Some(0);
            }
            self.0.get(&(x.clone(), y.clone())).copied()
        }

        fn terms(&self) -> BTreeSet<Term> {
            self.0
                .keys()
                .flat_map(|(x, y)| [x.clone(), y.clone()])
                .collect()
        }

        fn admit(&mut self, term: &Term) {
            if matches!(term, Term::Len(_)) && !self.terms().contains(term) {
                for x in self.terms() {
                    if let Some(c) = self.bound(&x, &Term::Zero) {
                        self.0.insert((x, term.clone()), c);
                    }
                }
                self.0.insert((Term::Zero, term.clone()), 0);
            }
        }

        /// Whether `a - b <= c` leaves an execution.
        fn constrain(&mut self, a: &Term, b: &Term, c: i128) -> bool {
            if a == b {
                return c >= 0;
            }
            self.admit(a);
            self.admit(b);
            if self.bound(b, a).is_some_and(|back| back + c < 0) {
                return false;
            }
            let held = self.clone();
            let mut terms = self.terms();
            terms.extend([a.clone(), b.clone()]);
            for x in &terms {
                for y in &terms {
                    let through = held
                        .bound(x, a)
                        .zip(held.bound(b, y))
                        .map(|(to, from)| to + c + from);
                    let least = held.bound(x, y).into_iter().chain(through).min();
                    if let (true, Some(least)) = (x != y, least) {
                        self.0.insert((x.clone(), y.clone()), least);
                    }
                }
            }
            true
        }

        fn grow(&mut self, term: &Term, least: i128, most: Option<i128>) {
            self.admit(term);
            self.0.retain(|(x, _), _| most.is_some() || x != term);
            for ((x, y), c) in &mut self.0 {
                if x == term {
                    *c += most.unwrap_or(0);
                } else if y == term {
                    *c -= least;
                }
            }
        }

        /// The least bound of `a - b` the pairs and the ranges `vars` prove
        /// together, over every path (Floyd-Warshall), or `Err` where they
        /// contradict one another.
        fn entailed(
            &self,
            vars: &BTreeMap<String, Interval>,
            every: &[Term],
        ) -> Result<BTreeMap<(Term, Term), i128>, ()> {
            let mut least = self.0.clone();
            for term in every {
                least.insert((term.clone(), term.clone()), 0);
            }
            for (name, range) in vars {
                let name = Term::Name(name.as_str().into());
                for (pair, c) in [
                    ((name.clone(), Term::Zero), range.hi),
                    ((Term::Zero, name.clone()), -range.lo),
                ] {
                    let held = least.entry(pair).or_insert(c);
                    *held = (*held).min(c);
                }
            }
            for by in every {
                for x in every {
                    for y in every {
                        let to = least.get(&(x.clone(), by.clone())).copied();
                        let from = least.get(&(by.clone(), y.clone())).copied();
                        if let Some((to, from)) = to.zip(from) {
                            let held = least.entry((x.clone(), y.clone())).or_insert(i128::MAX);
                            *held = (*held).min(to + from);
                        }
                    }
                }
            }
            if every.iter().any(|x| least[&(x.clone(), x.clone())] < 0) {
                return Err(());
            }
            Ok(least)
        }
    }

    /// Turns red if a step of the matrix answers another bound than the pairs
    /// written out do: a row left unmoved, a term dropped with a bound it names,
    /// a join or a widening that reads one matrix by the places of the other,
    /// or a path the entailment does not follow.
    #[test]
    fn a_zone_holds_the_bounds_its_pairs_written_out_hold() {
        let name = |n: &str| Term::Name(n.into());
        let len = |n: &str| Term::Len(n.into());
        let every = [
            Term::Zero,
            name("i"),
            name("j"),
            name("k"),
            len("a"),
            len("b"),
            len("i"),
        ];
        // A linear congruential generator: the same steps at every run.
        let mut state: u64 = 20261227;
        let mut below = |n: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % n
        };
        let (mut env, mut pairs) = (Env::default(), Pairs::default());
        let (mut env_before, mut pairs_before) = (env.clone(), pairs.clone());
        let (mut dead, mut contradicted, mut entailments) = (0, 0, 0);
        for step in 0..6000 {
            let a = every[below(7) as usize].clone();
            let b = every[below(7) as usize].clone();
            match below(12) {
                0..=5 => {
                    let c = i128::from(below(12)) - 4;
                    env.constrain(&a, &b, c);
                    if !pairs.constrain(&a, &b, c) {
                        assert!(env.unreachable, "step {step}: {a:?} - {b:?} <= {c}");
                        dead += 1;
                        (env, pairs) = (env_before.clone(), pairs_before.clone());
                    }
                }
                6 | 7 => {
                    let least = i128::from(below(3));
                    let most = (below(4) > 0).then(|| least + i128::from(below(3)));
                    if a != Term::Zero {
                        env.grow(&a, least, most);
                        pairs.grow(&a, least, most);
                    }
                }
                8 => {
                    if a != Term::Zero {
                        env.forget_term(&a);
                        pairs.0.retain(|(x, y), _| *x != a && *y != a);
                    }
                }
                9 => {
                    env = env.join(&env_before);
                    pairs.0 = pairs
                        .0
                        .iter()
                        .filter_map(|(pair, c)| {
                            let other = pairs_before.0.get(pair)?;
                            Some((pair.clone(), *c.max(other)))
                        })
                        .collect();
                }
                10 => {
                    env.rel.widen(&env_before.rel);
                    pairs.0.retain(|pair, c| {
                        pairs_before.0.get(pair).is_some_and(|before| *c <= *before)
                    });
                }
                _ => (env_before, pairs_before) = (env.clone(), pairs.clone()),
            }
            assert!(!env.unreachable, "step {step}");
            assert_eq!(Pairs::of(&env.rel), pairs, "step {step}");
            assert_eq!(
                env.rel == env_before.rel,
                pairs == pairs_before,
                "step {step}"
            );
            env.vars.clear();
            for named in ["i", "j", "k"] {
                if below(2) == 0 {
                    let lo = i128::from(below(9)) - 4;
                    let hi = lo + i128::from(below(9));
                    env.vars.insert(named.to_string(), Interval { lo, hi });
                }
            }
            match pairs.entailed(&env.vars, &every) {
                Ok(least) => {
                    entailments += 1;
                    for x in &every {
                        for y in &every {
                            let held = least.get(&(x.clone(), y.clone())).copied();
                            assert_eq!(entailed(&env, x, y), held, "step {step}: {x:?} - {y:?}");
                        }
                    }
                }
                Err(()) => {
                    contradicted += 1;
                    for x in &every {
                        for y in &every {
                            // It is answered, whatever is answered.
                            let _ = entailed(&env, x, y);
                        }
                    }
                }
            }
        }
        assert!(
            dead > 50 && contradicted > 50 && entailments > 1000,
            "the steps reach each case: {dead}, {contradicted}, {entailments}"
        );
    }

    /// Where the facts of a point contradict one another, a bound every value
    /// an execution could hold there is below is proven, whatever it is asked
    /// of: no execution reaches the point.
    #[test]
    fn what_contradicts_itself_proves_any_bound() {
        let (i, length) = (Term::Name("i".into()), Term::Len("a".into()));
        let mut env = Env::default();
        // `len(a) <= i` and `len(a) >= 9` where `i` is at most 3.
        env.constrain(&length, &i, 0);
        env.constrain(&Term::Zero, &length, -9);
        env.vars.insert("i".to_string(), Interval { lo: 0, hi: 3 });
        let far = i128::from(i64::MIN);
        assert!(entailed(&env, &i, &length).is_some_and(|d| d < far));
        assert!(entailed(&env, &Term::Zero, &i).is_some_and(|d| d < far));
        // A term nothing relates to them is still related to nothing.
        assert_eq!(entailed(&env, &Term::Len("b".into()), &i), None);
    }

    /// The hazards of a body over `amount` and `other`, each a `decimal(9, 2)`,
    /// `wide`, a `decimal(38, 2)`, `n`, an `int32`, and `real`, a `float64`,
    /// that returns the value written `expr` as a `returned` where `guard` holds
    /// and zero where it does not.
    fn decimal_hazards(guard: &str, expr: &str, returned: &str) -> Vec<(String, HazardKind)> {
        let types: Vec<(String, AlgorithmValueType)> = [
            ("amount", "decimal(9, 2)"),
            ("other", "decimal(9, 2)"),
            ("wide", "decimal(38, 2)"),
            ("n", "int32"),
            ("real", "float64"),
        ]
        .into_iter()
        .map(|(name, written)| {
            let ty = AlgorithmValueType::read(written).expect("a type of the grammar");
            (name.to_string(), ty)
        })
        .collect();
        let returned = AlgorithmValueType::read(returned).expect("a type of the grammar");
        let inferred = |ty: &AlgorithmValueType| {
            InferredType::of_value(&ty.clone().bounded().expect("a type that states its bounds"))
        };
        let modes = ["ties_to_even".to_string()];
        let mut ctx = TypeCtx::new();
        for (name, ty) in &types {
            ctx.insert_var(name, inferred(ty));
        }
        ctx.insert_enum(
            "Rounding",
            crate::forge::types::EnumScope {
                variants: &modes,
                qualified_type: "Rounding",
                source_name: "Rounding",
                carrier: InferredType::Int {
                    signed: false,
                    bits: 8,
                },
                to_number: "rounding_number",
                from_number: "rounding_of",
                open: false,
                names_roundings: true,
            },
        );
        let body = [if_(guard, vec![ret(expr)]), ret("0")];
        hazards(&types, Some(&returned), &body, &ctx, &BTreeMap::new())
            .expect("the body types")
            .into_iter()
            .map(|h| (h.expr, h.kind))
            .collect()
    }

    /// docs/adr/0162, D5: an operation of decimals is judged over the coefficients
    /// of its operands, at the scale of its result, and a store over the numbers
    /// at the scale of its place.
    #[test]
    fn an_operation_of_decimals_is_proven_by_its_coefficients() {
        for (guard, expr, returned) in [
            ("true", "amount + other", "decimal(10, 2)"),
            ("true", "amount * other", "decimal(18, 4)"),
            ("wide < 100 && wide > -100", "wide + wide", "decimal(5, 2)"),
            ("wide <= 9.99 && wide >= 0", "wide * 1.5", "decimal(5, 3)"),
            ("n < 100 && n >= 0", "n", "decimal(4, 2)"),
            (
                "other !== 0",
                "roundingDiv(amount, other, 0, Rounding.ties_to_even)",
                "decimal(9, 0)",
            ),
            (
                "other >= 1",
                "roundingDiv(amount, other, 2, Rounding.ties_to_even)",
                "decimal(9, 2)",
            ),
        ] {
            assert_eq!(
                decimal_hazards(guard, expr, returned),
                vec![],
                "{expr} where {guard}"
            );
        }
    }

    /// ... and one nothing proves is a hazard at what it can do.
    #[test]
    fn an_unproven_operation_of_decimals_is_a_hazard() {
        let one = |expr: &str, kind: HazardKind| vec![(expr.to_string(), kind)];
        for (guard, expr, returned, hazards) in [
            (
                "true",
                "amount + other",
                "decimal(9, 2)",
                one("amount + other", HazardKind::DoesNotFit),
            ),
            (
                "true",
                "wide + 1",
                "decimal(38, 2)",
                one("wide + 1", HazardKind::Overflow),
            ),
            (
                "n < 100",
                "n",
                "decimal(4, 2)",
                one("n", HazardKind::DoesNotFit),
            ),
            (
                "true",
                "toDecimal(real, 2, Rounding.ties_to_even)",
                "decimal(38, 2)",
                // A binary64 is also held past thirty-eight digits.
                [HazardKind::NotFinite, HazardKind::Overflow]
                    .map(|kind| {
                        (
                            "toDecimal(real, 2, Rounding.ties_to_even)".to_string(),
                            kind,
                        )
                    })
                    .to_vec(),
            ),
            (
                "true",
                "amount",
                "optional<decimal(8, 2)>",
                one("amount", HazardKind::DoesNotFit),
            ),
        ] {
            assert_eq!(
                decimal_hazards(guard, expr, returned),
                hazards,
                "{expr} where {guard}"
            );
        }
        let divided = decimal_hazards(
            "true",
            "roundingDiv(amount, other, 0, Rounding.ties_to_even)",
            "decimal(38, 0)",
        );
        assert!(
            divided
                .iter()
                .any(|(_, kind)| *kind == HazardKind::DivideByZero),
            "{divided:?}"
        );
    }

    /// A range moved to fewer digits holds every number it held.
    #[test]
    fn a_range_moved_to_fewer_digits_leaves_nothing_out() {
        let range = |lo, hi| Interval { lo, hi };
        for (given, from, to, moved) in [
            (range(-125, 125), 2, 1, range(-13, 13)),
            (range(-120, 120), 2, 1, range(-12, 12)),
            (range(1, 9), 2, 0, range(0, 1)),
            (range(-1, 1), 0, 2, range(-100, 100)),
        ] {
            assert_eq!(rescaled(given, from, to), Some(moved), "{given:?}");
        }
        assert_eq!(rescaled(range(0, i128::MAX), 0, 1), None);
    }
}
