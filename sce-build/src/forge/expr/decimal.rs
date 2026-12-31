// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The expressions of a decimal (docs/adr/0162, D3 to D7): how its literals are
//! read, the type of each operation, the operations that round it, and what is
//! refused.
//!
//! A decimal is held exactly, so an expression of it is exact by its type or
//! says how it rounds. Three passes hold it to that:
//!
//! - typing ([`typed_binary`], [`join_arms`], [`typed_operation`]), which
//!   [`super::infer_types`] asks before the lattice of integers and reals: the
//!   type of a result is computed from the extremes of its operands
//!   ([`crate::forge::decimal_result`]), and a literal that meets a decimal
//!   becomes the decimal its text writes ([`adopt`]);
//! - the refusals of an operation no type holds ([`reject_ill_typed`]);
//! - the landing of a value in its place ([`land`]), where a literal is held to
//!   the place by its value, and a value that would be rounded there is refused
//!   by the name of the operation that says how.

use super::decimal_lowering::Step;
use super::{
    is_len_builtin, is_string_concatenation, BinOp, Discharge, ExprKind, Refusal, TypedExpr,
    UnaryOp,
};
use crate::forge::decimal_result::{self, DecimalRefusal, DecimalResult};
use crate::forge::error::ExprError;
use crate::forge::model::SceType;
use crate::forge::quantity::NumericBaseType;
use crate::forge::types::{InferredType, OptionalElem, TypeCtx};
use crate::forge::value_type::DecimalType;

/// An operation of a decimal the author names (docs/adr/0162, D4 and D7). The
/// scale of a rounding is part of the type of its result, so it is in the
/// operation and not among its operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalOp {
    /// `quantize(x, t, mode)`: `x` at the scale `t`, rounded once.
    Quantize(u8),
    /// `roundingMul(a, b, t, mode)`: the exact product, rounded once.
    RoundingMul(u8),
    /// `roundingDiv(a, b, t, mode)`: the exact quotient, rounded once.
    RoundingDiv(u8),
    /// `toDecimal(f, t, mode)`: the exact value of a binary real, rounded once.
    ToDecimal(u8),
    /// `toFloat64(x)`: the nearest binary64, a tie to even.
    ToFloat64,
    /// `toFloat32(x)`: the nearest binary32, a tie to even.
    ToFloat32,
    /// No operation the author names: a step the build wrote over one, or over
    /// an operator or a value that meets a decimal, once the tree was judged
    /// ([`super::decimal_lowering::settle`]), and when it is discharged.
    Settled(Step, Discharge),
}

/// How many operands a named operation takes, its scale among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    /// The numbers it computes from.
    numbers: usize,
    /// Whether a scale and a mode follow them.
    rounds: bool,
}

impl Shape {
    fn arity(self) -> usize {
        self.numbers + if self.rounds { 2 } else { 0 }
    }
}

/// The names the expression vocabulary gives the operations, each with the
/// operation it is at a scale and its shape. A conversion to a real names no
/// scale and ignores the one it is handed.
type Named = (&'static str, fn(u8) -> DecimalOp, Shape);

const NAMED: [Named; 6] = [
    ("quantize", DecimalOp::Quantize, ROUNDS_ONE),
    ("roundingMul", DecimalOp::RoundingMul, ROUNDS_TWO),
    ("roundingDiv", DecimalOp::RoundingDiv, ROUNDS_TWO),
    ("toDecimal", DecimalOp::ToDecimal, ROUNDS_ONE),
    ("toFloat64", |_| DecimalOp::ToFloat64, CONVERTS),
    ("toFloat32", |_| DecimalOp::ToFloat32, CONVERTS),
];

const ROUNDS_ONE: Shape = Shape {
    numbers: 1,
    rounds: true,
};
const ROUNDS_TWO: Shape = Shape {
    numbers: 2,
    rounds: true,
};
const CONVERTS: Shape = Shape {
    numbers: 1,
    rounds: false,
};

/// The five modes a rounding is made in, by the names and the numbers the
/// standard library's enum declares them with
/// (`sce:std/decimal/rounding.scxml`): the rounding-direction attributes of
/// IEEE 754 (section 4.3).
pub const ROUNDINGS: [(&str, i128); 5] = [
    ("ties_to_even", 0),
    ("ties_to_away", 1),
    ("toward_positive", 2),
    ("toward_negative", 3),
    ("toward_zero", 4),
];

/// Whether an enum is the one a rounding takes its mode from: the closed enum
/// `rounding` of an octet that declares exactly [`ROUNDINGS`]. What a run reads
/// of a mode is its number, so an enum that declares each number as the standard
/// library's does names the same modes.
pub fn names_roundings<'v>(
    name: &str,
    underlying: &SceType,
    closed: bool,
    variants: impl IntoIterator<Item = (&'v str, i128)>,
) -> bool {
    name == "rounding"
        && *underlying == SceType::Uint8
        && closed
        && variants.into_iter().eq(ROUNDINGS)
}

impl DecimalOp {
    /// The name the author writes.
    pub fn name(self) -> &'static str {
        match self {
            Self::Quantize(_) => "quantize",
            Self::RoundingMul(_) => "roundingMul",
            Self::RoundingDiv(_) => "roundingDiv",
            Self::ToDecimal(_) => "toDecimal",
            Self::ToFloat64 => "toFloat64",
            Self::ToFloat32 => "toFloat32",
            Self::Settled(step, _) => step.name(),
        }
    }

    /// Whether the last operand is a rounding mode.
    pub fn takes_a_mode(self) -> bool {
        match self {
            Self::Quantize(_)
            | Self::RoundingMul(_)
            | Self::RoundingDiv(_)
            | Self::ToDecimal(_) => true,
            Self::ToFloat64 | Self::ToFloat32 | Self::Settled(..) => false,
        }
    }
}

/// The names of the operations, which join the expression vocabulary
/// (docs/adr/0162, D4; docs/adr/0063, section 4).
pub(crate) fn vocabulary() -> impl Iterator<Item = &'static str> {
    NAMED.into_iter().map(|(name, ..)| name)
}

/// The text `node` was written as in `source`.
fn written(node: &TypedExpr, source: &str) -> Option<String> {
    node.span
        .clone()
        .and_then(|span| source.get(span))
        .map(str::to_string)
}

/// The refusal of `node`, a value that would be rounded, or would lose its
/// integer digits, where no rounding is declared: `what` says which, and `names`
/// is the operation that declares one.
fn undeclared(what: String, names: &str, node: &TypedExpr, source: &str) -> Refusal {
    ExprError::DecimalRoundingUndeclared {
        what,
        names: names.to_string(),
        observed: written(node, source),
    }
    .at(node.span.clone())
}

/// The refusal of `node` where `expected` is.
fn mismatch(expected: String, node: &TypedExpr, source: &str) -> Refusal {
    ExprError::TypeMismatch {
        expected,
        got: node.ty.describe(),
        observed: written(node, source),
    }
    .at(node.span.clone())
}

/// `call` as the operation it names when its callee is one of the vocabulary's,
/// and `call` unchanged otherwise. The number of its operands and its scale are
/// judged here, where the call is read: the scale is a whole-number literal from
/// 0 to 38, since it is part of the type of the result (docs/adr/0162, D4).
pub(super) fn decimal_operation(call: TypedExpr, source: &str) -> Result<TypedExpr, Refusal> {
    let named = match &call.kind {
        ExprKind::Call { callee, args, .. } => match &callee.kind {
            ExprKind::Ident(name) => NAMED
                .iter()
                .find(|(named, ..)| named == name)
                .map(|named| (*named, args.len(), callee.span.clone())),
            _ => None,
        },
        _ => None,
    };
    let Some(((name, at_scale, shape), count, at)) = named else {
        return Ok(call);
    };
    if count != shape.arity() {
        return Err(ExprError::ArgumentCount {
            callee: name.to_string(),
            expected: shape.arity(),
            actual: count,
        }
        .at(at));
    }
    let TypedExpr {
        kind: ExprKind::Call { args, .. },
        ty,
        span,
    } = call
    else {
        unreachable!("matched as a call above");
    };
    let mut operands = args;
    let mut scale = 0;
    if shape.rounds {
        let written_scale = operands.remove(shape.numbers);
        scale = scale_of(&written_scale).ok_or_else(|| {
            undeclared(
                format!(
                    "the scale of {name} is not a whole-number literal from 0 to {}",
                    DecimalType::MAX_PRECISION
                ),
                name,
                &written_scale,
                source,
            )
        })?;
    }
    Ok(TypedExpr {
        kind: ExprKind::Decimal {
            op: at_scale(scale),
            operands,
        },
        ty,
        span,
    })
}

/// The scale `node` writes, or none for anything but a literal of digits from 0
/// to 38.
fn scale_of(node: &TypedExpr) -> Option<u8> {
    match &node.kind {
        ExprKind::NumberLit(text) if text.bytes().all(|b| b.is_ascii_digit()) => text
            .parse()
            .ok()
            .filter(|scale| *scale <= DecimalType::MAX_PRECISION),
        _ => None,
    }
}

/// What the text of a number literal is where a decimal meets it (docs/adr/0162,
/// D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Literal {
    /// A number in positional notation, or an integer in another base: the
    /// coefficient at the scale its text writes, and the type of that text.
    Decimal { coefficient: i128, ty: DecimalType },
    /// It is written with an exponent, so it is a binary real.
    Real,
    /// It has more than 38 digits.
    TooLong,
}

/// Read the text of a number literal, from its spelling and never through a
/// binary number.
fn read_literal(text: &str) -> Literal {
    let based = |digits: &str, base: u32| {
        u128::from_str_radix(digits, base)
            .ok()
            .and_then(|value| DecimalType::least_holding(value, 0).map(|ty| (value, ty)))
    };
    let read = match text.get(..2) {
        Some("0x" | "0X") => based(&text[2..], 16),
        Some("0o" | "0O") => based(&text[2..], 8),
        Some("0b" | "0B") => based(&text[2..], 2),
        _ if text.contains(['e', 'E']) => return Literal::Real,
        _ => {
            let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
            let whole = whole.trim_start_matches('0');
            let digits = whole.len() + fraction.len();
            u8::try_from(digits.max(1))
                .ok()
                .zip(u8::try_from(fraction.len()).ok())
                .and_then(|(precision, scale)| DecimalType::new(precision, scale))
                .and_then(|ty| {
                    let coefficient = format!("0{whole}{fraction}").parse().ok()?;
                    Some((coefficient, ty))
                })
        }
    };
    // Below `10^38`, so within an `i128`.
    match read.and_then(|(value, ty)| Some((i128::try_from(value).ok()?, ty))) {
        Some((coefficient, ty)) => Literal::Decimal { coefficient, ty },
        None => Literal::TooLong,
    }
}

/// The literal `node` is, its leading minus a part of it, with the text of the
/// digits; none for anything else.
fn literal_of(node: &TypedExpr) -> Option<(&str, bool)> {
    match &node.kind {
        ExprKind::NumberLit(text) => Some((text, false)),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match &operand.kind {
            ExprKind::NumberLit(text) => Some((text, true)),
            _ => None,
        },
        _ => None,
    }
}

/// The coefficient of `node` at the scale of its own type, where it is a literal
/// a decimal was made of ([`adopt`], [`land`]), and that type; none for anything
/// else.
pub(crate) fn adopted_literal(node: &TypedExpr) -> Option<(i128, DecimalType)> {
    let InferredType::Decimal(held) = node.ty else {
        return None;
    };
    let (text, negated) = literal_of(node)?;
    let Literal::Decimal { coefficient, ty } = read_literal(text) else {
        return None;
    };
    // The fraction digits past the type's are zeros ([`within`]).
    let kept = coefficient / 10i128.pow(u32::from(ty.scale().saturating_sub(held.scale())));
    Some((if negated { -kept } else { kept }, held))
}

/// The place in [`ROUNDINGS`] of the mode `node` writes, `Rounding.ties_to_even`,
/// or none for any other value of the enum.
pub(super) fn vocabulary_mode(node: &TypedExpr, ctx: &TypeCtx<'_>) -> Option<usize> {
    let ExprKind::Member { object, property } = &node.kind else {
        return None;
    };
    let ExprKind::Ident(alias) = &object.kind else {
        return None;
    };
    ctx.lookup_enum(alias)
        .filter(|scope| scope.names_roundings)?;
    ROUNDINGS.iter().position(|(name, _)| name == property)
}

/// Whether `node` is made of number literals alone: a literal, a sign, an
/// operation of literals, or a conditional whose arms are.
fn of_literals(node: &TypedExpr) -> bool {
    match &node.kind {
        ExprKind::NumberLit(_) => true,
        ExprKind::Unary {
            op: UnaryOp::Neg | UnaryOp::Pos,
            operand,
        } => of_literals(operand),
        ExprKind::Binary { op, left, right } => {
            op.is_arith() && of_literals(left) && of_literals(right)
        }
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => {
            let arm =
                |node: &TypedExpr| matches!(node.kind, ExprKind::NullLit) || of_literals(node);
            arm(consequent) && arm(alternate) && (of_literals(consequent) || of_literals(alternate))
        }
        ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::NullLit
        | ExprKind::Ident(_)
        | ExprKind::Raw(_)
        | ExprKind::Unary { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::Call { .. }
        | ExprKind::BytesView { .. }
        | ExprKind::Checked { .. }
        | ExprKind::Total { .. }
        | ExprKind::Decimal { .. } => false,
    }
}

/// Type `node` as a decimal where a decimal meets it and it is made of literals
/// alone (docs/adr/0162, D6): each literal is the decimal its text writes, and
/// an operation of them is typed as one of decimals is. Any other node keeps the
/// type it has.
///
/// Read from the text at each call, so a tree typed again is typed alike.
pub(super) fn adopt(node: &mut TypedExpr) {
    if !of_literals(node) {
        return;
    }
    let ty = match &mut node.kind {
        ExprKind::NumberLit(text) => match read_literal(text) {
            Literal::Decimal { ty, .. } => InferredType::Decimal(ty),
            // Each is refused by its own words ([`reject_operand`]).
            Literal::Real | Literal::TooLong => InferredType::UntypedFloat,
        },
        ExprKind::Unary { operand, .. } => {
            adopt(operand);
            operand.ty
        }
        ExprKind::Binary { op, left, right } => {
            adopt(left);
            adopt(right);
            arithmetic(*op, left, right)
                .and_then(held)
                .map_or(InferredType::Unknown, InferredType::Decimal)
        }
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => {
            adopt(consequent);
            adopt(alternate);
            super::join_branches(consequent.ty, alternate.ty)
        }
        _ => return,
    };
    node.ty = ty;
}

/// The decimal `ty` is, a present one or the one an optional value holds.
pub(super) fn decimal_in(ty: InferredType) -> Option<DecimalType> {
    match ty.unwrap_optional().strip_quantity() {
        InferredType::Decimal(decimal) => Some(decimal),
        _ => None,
    }
}

/// The digits of the largest magnitude an integer type holds (docs/adr/0162,
/// D3): what an integer that meets a decimal is a decimal of, at scale 0.
fn integer_digits(signed: bool, bits: u8) -> u8 {
    match (signed, bits) {
        (_, 8) => 3,
        (_, 16) => 5,
        (_, 32) => 10,
        (true, _) => 19,
        (false, _) => 20,
    }
}

/// The decimal every value of an integer type is one of, at scale 0.
pub(crate) fn decimal_of_integer(signed: bool, bits: u8) -> Option<DecimalType> {
    DecimalType::new(integer_digits(signed, bits), 0)
}

/// The type `node` is a decimal of where one meets it: its own, or
/// `decimal(d, 0)` for an integer of a declared type and for a length, which no
/// lane holds in more than 64 bits. None for a real, for an integer whose type
/// only its context gives, and for anything that is no number.
pub(crate) fn operand_type(node: &TypedExpr) -> Option<DecimalType> {
    match (node.ty.strip_quantity(), &node.kind) {
        (InferredType::Decimal(decimal), _) => Some(decimal),
        (InferredType::Int { signed, bits }, _) => decimal_of_integer(signed, bits),
        (InferredType::UntypedInt, ExprKind::Call { callee, args, .. })
            if is_len_builtin(callee, args) =>
        {
            DecimalType::new(integer_digits(false, 64), 0)
        }
        _ => None,
    }
}

/// The result of `left op right`, one of the exact operations, over the
/// decimals the operands are; none where an operand is no decimal, or for an
/// operator that is not offered.
pub(super) fn arithmetic(op: BinOp, left: &TypedExpr, right: &TypedExpr) -> Option<DecimalResult> {
    let of = match op {
        BinOp::Add => decimal_result::sum,
        BinOp::Sub => decimal_result::difference,
        BinOp::Mul => decimal_result::product,
        _ => return None,
    };
    Some(of(operand_type(left)?, operand_type(right)?))
}

/// The type of a result that has one.
fn held(result: DecimalResult) -> Option<DecimalType> {
    match result {
        DecimalResult::Exact(ty) | DecimalResult::Checked(ty) => Some(ty),
        DecimalResult::Refused(_) => None,
    }
}

/// Whether `left op right` is an operation a decimal takes part in.
pub(super) fn meets(op: BinOp, left: &TypedExpr, right: &TypedExpr) -> bool {
    !is_string_concatenation(op, left.ty, right.ty)
        && (decimal_in(left.ty).is_some() || decimal_in(right.ty).is_some())
}

/// The type of `left op right` where one operand is a decimal, the literals of
/// the other made decimals first; none where neither is one, which the lattice
/// of the other numbers types. `Unknown` for an operation no type holds, which
/// [`reject_ill_typed`] says why.
pub(super) fn typed_binary(
    op: BinOp,
    left: &mut TypedExpr,
    right: &mut TypedExpr,
) -> Option<InferredType> {
    if !meets(op, left, right) {
        return None;
    }
    adopt(left);
    adopt(right);
    Some(if op == BinOp::Coalesce {
        super::coalesced(left.ty, right.ty)
    } else if op.is_comparison() || op.is_logical() {
        InferredType::Bool
    } else {
        arithmetic(op, left, right)
            .and_then(held)
            .map_or(InferredType::Unknown, InferredType::Decimal)
    })
}

/// The type of a value that is one of `a` or `b` where one is a decimal, or an
/// optional one: the least decimal that holds both (docs/adr/0162, D3), optional
/// where either may be absent. None where neither is a decimal; `Unknown` where
/// no type holds both, or where the other is no integer and no decimal.
pub(super) fn join_arms(a: InferredType, b: InferredType) -> Option<InferredType> {
    decimal_in(a).or(decimal_in(b))?;
    let absent = |ty: InferredType| ty.is_optional() || ty == InferredType::Null;
    let of = |ty: InferredType| match ty.unwrap_optional().strip_quantity() {
        InferredType::Decimal(decimal) => Some(decimal),
        InferredType::Int { signed, bits } => decimal_of_integer(signed, bits),
        _ => None,
    };
    let joined = match (of(a), of(b)) {
        (Some(a), Some(b)) => held(decimal_result::conditional(a, b)),
        (Some(one), None) if b == InferredType::Null => Some(one),
        (None, Some(one)) if a == InferredType::Null => Some(one),
        _ => None,
    };
    Some(match joined {
        Some(ty) if absent(a) || absent(b) => {
            InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(ty)))
        }
        Some(ty) => InferredType::Decimal(ty),
        None => InferredType::Unknown,
    })
}

/// Whether two values are numbers a decimal is one of and the other a decimal or
/// an integer, either of them possibly absent: values that are compared, or are
/// the two one value may be, whatever their scales (docs/adr/0162, D2 and D3).
pub(super) fn stand_together(a: InferredType, b: InferredType) -> bool {
    let number = |ty: InferredType| {
        matches!(
            ty.unwrap_optional().strip_quantity(),
            InferredType::Decimal(_) | InferredType::Int { .. }
        )
    };
    (decimal_in(a).is_some() || decimal_in(b).is_some()) && number(a) && number(b)
}

/// The type of `value ?? fallback` where one of them is a decimal: the least that
/// holds both, optional only where the default may be absent too. None where
/// neither is one, or where `value` is never absent, which is refused as such.
pub(super) fn joined_default(value: InferredType, fallback: InferredType) -> Option<InferredType> {
    let InferredType::Optional(elem) = value else {
        return None;
    };
    if fallback == InferredType::Null || fallback.is_optional() {
        join_arms(value, fallback)
    } else {
        join_arms(elem.present(), fallback)
    }
}

/// Make the literals of a conditional's arm decimals where the other arm is one.
pub(super) fn adopt_arms(consequent: &mut TypedExpr, alternate: &mut TypedExpr) {
    if decimal_in(consequent.ty).is_some() {
        adopt(alternate);
    } else if decimal_in(alternate.ty).is_some() {
        adopt(consequent);
    }
}

/// The result of a named operation over its typed operands; none where an
/// operand is no number it takes, and for a conversion to a real.
pub(super) fn named_result(op: DecimalOp, operands: &[TypedExpr]) -> Option<DecimalResult> {
    let of = |i: usize| operands.get(i).and_then(operand_type);
    match op {
        DecimalOp::Quantize(t) => Some(decimal_result::quantize(of(0)?, t)),
        DecimalOp::RoundingMul(t) => Some(decimal_result::rounding_product(of(0)?, of(1)?, t)),
        DecimalOp::RoundingDiv(t) => Some(decimal_result::rounding_quotient(of(0)?, of(1)?, t)),
        // Of a real no decimal bounds, so of the widest type of its scale, which
        // the conversion is checked against (docs/adr/0162, D7).
        DecimalOp::ToDecimal(t) => {
            DecimalType::new(DecimalType::MAX_PRECISION, t).map(DecimalResult::Checked)
        }
        DecimalOp::ToFloat64 | DecimalOp::ToFloat32 | DecimalOp::Settled(..) => None,
    }
}

/// The type of the named operation `op`, the literals among its numbers made
/// decimals first where it takes decimals.
pub(super) fn typed_operation(op: DecimalOp, operands: &mut [TypedExpr]) -> InferredType {
    match op {
        DecimalOp::ToFloat64 => {
            operands.iter_mut().for_each(adopt);
            InferredType::Float { bits: 64 }
        }
        DecimalOp::ToFloat32 => {
            operands.iter_mut().for_each(adopt);
            InferredType::Float { bits: 32 }
        }
        DecimalOp::ToDecimal(_) => typed(named_result(op, operands)),
        DecimalOp::Quantize(_) | DecimalOp::RoundingMul(_) | DecimalOp::RoundingDiv(_) => {
            // A mode is no number, so nothing of it is a literal of one.
            operands.iter_mut().for_each(adopt);
            typed(named_result(op, operands))
        }
        // Written once the tree is typed, with the type of each step.
        DecimalOp::Settled(..) => InferredType::Unknown,
    }
}

fn typed(result: Option<DecimalResult>) -> InferredType {
    result
        .and_then(held)
        .map_or(InferredType::Unknown, InferredType::Decimal)
}

/// The refusal of an operation whose result no type holds as the document wrote
/// it, by the operation that rounds.
fn no_type(refused: DecimalRefusal, node: &TypedExpr, source: &str) -> Refusal {
    let most = DecimalType::MAX_PRECISION;
    let (what, names) = match refused {
        DecimalRefusal::FractionDigits => (
            format!("the product has more than {most} fraction digits"),
            "roundingMul",
        ),
        DecimalRefusal::IntegerDigits => (
            format!(
                "the {most} digits of the result hold fewer integer digits than each of its \
                 operands"
            ),
            "roundingMul",
        ),
        DecimalRefusal::NoCommonType => (
            format!("no type of {most} digits holds both decimals the value may be"),
            "quantize",
        ),
        DecimalRefusal::Scale => (
            format!("the rounding is to more than {most} fraction digits"),
            "quantize",
        ),
    };
    undeclared(what, names, node, source)
}

/// The refusal of `node` where a number that is a decimal is taken: a literal of
/// more digits than a decimal has, a real, or no number at all. None for a
/// number that is one.
fn reject_operand(node: &TypedExpr, whose: &str, source: &str) -> Result<(), Refusal> {
    if operand_type(node).is_some() {
        return Ok(());
    }
    if let Some((text, negated)) = literal_of(node) {
        if read_literal(text) == Literal::TooLong {
            return Err(too_long(node, text, negated));
        }
    }
    // The node inside that has no type is what the refusal is about.
    if of_literals(node) {
        for child in node.children() {
            if !matches!(child.kind, ExprKind::BoolLit(_) | ExprKind::NullLit) {
                reject_operand(child, whose, source)?;
            }
        }
    }
    Err(mismatch(
        match node.ty {
            InferredType::Float { .. } | InferredType::UntypedFloat => format!(
                "a decimal or an integer {whose} (`toDecimal(x, t, mode)` makes a real one)"
            ),
            _ => format!("a decimal or an integer of a declared type {whose}"),
        },
        node,
        source,
    ))
}

/// The refusal of a literal no decimal holds the digits of.
fn too_long(node: &TypedExpr, text: &str, negated: bool) -> Refusal {
    let most = DecimalType::MAX_PRECISION;
    ExprError::LiteralOutOfRange {
        literal: format!("{}{text}", if negated { "-" } else { "" }),
        ty: format!("a decimal of {most} digits"),
        min: format!("-(10^{most} - 1)"),
        max: format!("10^{most} - 1"),
    }
    .at(node.span.clone())
}

/// Refuse every operation of `ast` a decimal takes part in that has no type
/// (docs/adr/0162, D3, D4 and D7): a quotient, a remainder, a result no type
/// holds, a real beside a decimal, a decimal under an operator of integers or
/// where a truth value stands, and an operand a named operation does not take.
/// Bottom-up, so the innermost is refused.
pub(crate) fn reject_ill_typed(ast: &TypedExpr, source: &str) -> Result<(), Refusal> {
    for child in ast.children() {
        reject_ill_typed(child, source)?;
    }
    match &ast.kind {
        ExprKind::Binary { op, left, right } if meets(*op, left, right) => {
            reject_binary(*op, left, right, ast, source)
        }
        ExprKind::Unary { op, operand } if decimal_in(operand.ty).is_some() => match op {
            UnaryOp::Neg | UnaryOp::Pos if !operand.ty.is_optional() => Ok(()),
            UnaryOp::Neg | UnaryOp::Pos => Err(mismatch(
                "a decimal that is present under a sign".to_string(),
                operand,
                source,
            )),
            UnaryOp::Not => Err(mismatch("bool".to_string(), operand, source)),
            UnaryOp::BitNot => Err(mismatch(
                "an integer operand of `~`".to_string(),
                operand,
                source,
            )),
        },
        ExprKind::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            if decimal_in(condition.ty).is_some() {
                return Err(mismatch("bool".to_string(), condition, source));
            }
            reject_arms(consequent, alternate, ast, source)
        }
        ExprKind::Index { index, .. } if decimal_in(index.ty).is_some() => {
            Err(mismatch("an integer index".to_string(), index, source))
        }
        ExprKind::Decimal { op, operands } => reject_named(*op, operands, ast, source),
        _ => Ok(()),
    }
}

fn reject_binary(
    op: BinOp,
    left: &TypedExpr,
    right: &TypedExpr,
    node: &TypedExpr,
    source: &str,
) -> Result<(), Refusal> {
    let whose = format!("beside a decimal under `{}`", op.token());
    match op {
        BinOp::Coalesce => reject_arms(left, right, node, source),
        BinOp::Div | BinOp::Mod => Err(undeclared(
            format!("`{}` on a decimal would round its result", op.token()),
            "roundingDiv",
            node,
            source,
        )),
        BinOp::Add | BinOp::Sub | BinOp::Mul => {
            reject_operand(left, &whose, source)?;
            reject_operand(right, &whose, source)?;
            match arithmetic(op, left, right) {
                Some(DecimalResult::Refused(refused)) => Err(no_type(refused, node, source)),
                Some(DecimalResult::Exact(_) | DecimalResult::Checked(_)) | None => Ok(()),
            }
        }
        _ if op.is_comparison() => {
            // Equality is total over an optional value and `null`
            // (docs/adr/0055); an order of an absent value is refused where
            // every optional value is.
            for side in [left, right] {
                if side.ty == InferredType::Null || decimal_in(side.ty).is_some() {
                    continue;
                }
                reject_operand(side, &whose, source)?;
            }
            Ok(())
        }
        _ if op.is_logical() => {
            let decimal = if decimal_in(left.ty).is_some() {
                left
            } else {
                right
            };
            Err(mismatch("bool".to_string(), decimal, source))
        }
        _ => {
            let decimal = if decimal_in(left.ty).is_some() {
                left
            } else {
                right
            };
            Err(mismatch(
                format!("an integer operand of `{}`", op.token()),
                decimal,
                source,
            ))
        }
    }
}

/// Refuse a value that is one of `a` or `b`, one of them a decimal, where no
/// type holds both.
fn reject_arms(
    a: &TypedExpr,
    b: &TypedExpr,
    node: &TypedExpr,
    source: &str,
) -> Result<(), Refusal> {
    if join_arms(a.ty, b.ty) != Some(InferredType::Unknown) {
        return Ok(());
    }
    for arm in [a, b] {
        if arm.ty == InferredType::Null || decimal_in(arm.ty).is_some() {
            continue;
        }
        reject_operand(arm, "beside the decimal the value may be", source)?;
    }
    Err(no_type(DecimalRefusal::NoCommonType, node, source))
}

fn reject_named(
    op: DecimalOp,
    operands: &[TypedExpr],
    node: &TypedExpr,
    source: &str,
) -> Result<(), Refusal> {
    let whose = format!("as an operand of {}", op.name());
    let (numbers, mode) = match operands.split_last() {
        Some((mode, numbers)) if op.takes_a_mode() => (numbers, Some(mode)),
        _ => (operands, None),
    };
    for number in numbers {
        if matches!(op, DecimalOp::ToDecimal(_)) {
            if !matches!(
                number.ty,
                InferredType::Float { .. } | InferredType::UntypedFloat
            ) {
                return Err(mismatch(
                    format!("a real {whose}, which makes a real a decimal"),
                    number,
                    source,
                ));
            }
        } else {
            reject_operand(number, &whose, source)?;
        }
    }
    // A value of an enum is of no type here ([`InferredType::from_sce_type`]);
    // that it is of the enum of the modes is [`crate::forge::static_enum`]'s.
    if let Some(mode) = mode.filter(|mode| mode.ty != InferredType::Unknown) {
        return Err(mismatch(
            format!(
                "a rounding mode {whose}, a value of the enum \
                 `sce:std/decimal/rounding.scxml`"
            ),
            mode,
            source,
        ));
    }
    match named_result(op, operands) {
        Some(DecimalResult::Refused(refused)) => Err(no_type(refused, node, source)),
        _ => Ok(()),
    }
}

/// Land `ast` in a place of `slot`, where one of the two is a decimal
/// (docs/adr/0162, D4, D6 and D7): a literal is held to the place by its value,
/// each value a conditional or a default may be is landed on its own, and a value
/// that would be rounded is refused by the name of the operation that says how.
/// What this admits, [`super::slot_admits`] judges after it as any other value.
pub(super) fn land(ast: &mut TypedExpr, slot: InferredType, source: &str) -> Result<(), Refusal> {
    match slot.unwrap_optional() {
        InferredType::Decimal(place) => land_in_decimal(ast, place, source),
        InferredType::Int { .. } | InferredType::UntypedInt => match decimal_in(ast.ty) {
            Some(held) if held.scale() > 0 => Err(undeclared(
                format!(
                    "a {} where {} is declared would be rounded",
                    ast.ty.describe(),
                    slot.describe()
                ),
                "quantize",
                ast,
                source,
            )),
            _ => Ok(()),
        },
        InferredType::Float { bits } if decimal_in(ast.ty).is_some() => Err(mismatch(
            format!(
                "{} (`toFloat{bits}(x)` makes a decimal one)",
                slot.describe()
            ),
            ast,
            source,
        )),
        _ => Ok(()),
    }
}

fn land_in_decimal(ast: &mut TypedExpr, place: DecimalType, source: &str) -> Result<(), Refusal> {
    if let Some((text, negated)) = literal_of(ast) {
        return match read_literal(text) {
            Literal::TooLong => Err(too_long(ast, text, negated)),
            Literal::Real => Err(mismatch(
                format!("{place}, which a literal with an exponent is not"),
                ast,
                source,
            )),
            Literal::Decimal { coefficient, ty } if holds(place, coefficient, ty) => {
                ast.ty = InferredType::Decimal(within(place, coefficient, ty));
                Ok(())
            }
            Literal::Decimal { .. } => {
                let (min, max) = extremes(place);
                Err(ExprError::LiteralOutOfRange {
                    literal: format!("{}{text}", if negated { "-" } else { "" }),
                    ty: place.to_string(),
                    min,
                    max,
                }
                .at(ast.span.clone()))
            }
        };
    }
    adopt(ast);
    match &mut ast.kind {
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => {
            land_in_decimal(consequent, place, source)?;
            land_in_decimal(alternate, place, source)?;
            ast.ty = super::join_branches(consequent.ty, alternate.ty);
            return Ok(());
        }
        ExprKind::Binary {
            op: BinOp::Coalesce,
            left,
            right,
        } => {
            land_in_decimal(left, place, source)?;
            land_in_decimal(right, place, source)?;
            ast.ty = super::coalesced(left.ty, right.ty);
            return Ok(());
        }
        _ => {}
    }
    match ast.ty.unwrap_optional() {
        InferredType::Decimal(held) if held.scale() > place.scale() => Err(undeclared(
            format!("a {held} where {place} is declared would be rounded"),
            "quantize",
            ast,
            source,
        )),
        InferredType::Float { .. } | InferredType::UntypedFloat => {
            // An operation of literals one of which is no decimal is refused at
            // that literal.
            if of_literals(ast) {
                reject_operand(ast, "in a place of a decimal", source)?;
            }
            Err(undeclared(
                format!("a real where {place} is declared would be rounded"),
                "toDecimal",
                ast,
                source,
            ))
        }
        InferredType::Unknown if of_literals(ast) => reject_ill_typed(ast, source),
        _ => Ok(()),
    }
}

/// The type of a literal `place` holds: the one its text writes, without the
/// fraction digits past the place's, which are zeros (`2.50` is a
/// `decimal(2, 1)` in a place of one fraction digit).
fn within(place: DecimalType, coefficient: i128, ty: DecimalType) -> DecimalType {
    let Some(dropped) = ty.scale().checked_sub(place.scale()).filter(|d| *d > 0) else {
        return ty;
    };
    let kept = coefficient.unsigned_abs() / 10u128.pow(u32::from(dropped));
    DecimalType::least_holding(kept, place.scale()).unwrap_or(place)
}

/// Whether the number `coefficient` at the scale of `ty` is a value of `place`,
/// exactly: `2.50` is one of `decimal(9, 1)`, and `2.505` none of
/// `decimal(9, 2)` (docs/adr/0162, D6).
fn holds(place: DecimalType, coefficient: i128, ty: DecimalType) -> bool {
    let largest = place.largest_coefficient();
    let ten_to = |digits: u8| 10u128.pow(u32::from(digits));
    let magnitude = coefficient.unsigned_abs();
    if ty.scale() <= place.scale() {
        magnitude
            .checked_mul(ten_to(place.scale() - ty.scale()))
            .is_some_and(|aligned| aligned <= largest)
    } else {
        let dropped = ten_to(ty.scale() - place.scale());
        magnitude.is_multiple_of(dropped) && magnitude / dropped <= largest
    }
}

/// The least and the largest value of `place`, as their canonical texts
/// (docs/adr/0162, D9).
pub(crate) fn extremes(place: DecimalType) -> (String, String) {
    let digits = "9".repeat(usize::from(place.precision()));
    let (whole, fraction) = digits.split_at(usize::from(place.precision() - place.scale()));
    let whole = if whole.is_empty() { "0" } else { whole };
    let largest = if fraction.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{fraction}")
    };
    (format!("-{largest}"), largest)
}

/// The text of the number `coefficient` times `10^-scale`, in the canonical form
/// (docs/adr/0162, D9).
pub(crate) fn number_text(coefficient: i128, scale: u32) -> String {
    let scale = scale as usize;
    let digits = format!("{:0>1$}", coefficient.unsigned_abs(), scale + 1);
    let (whole, fraction) = digits.split_at(digits.len() - scale);
    let sign = if coefficient < 0 { "-" } else { "" };
    let point = if scale == 0 { "" } else { "." };
    format!("{sign}{whole}{point}{fraction}")
}

/// Whether anything in `ast` is a decimal or an operation of one: what an
/// emitter that has no decimal refuses the expression by.
pub(super) fn first_of(ast: &TypedExpr) -> Option<&TypedExpr> {
    if decimal_in(ast.ty).is_some() || matches!(ast.kind, ExprKind::Decimal { .. }) {
        return Some(ast);
    }
    ast.children().into_iter().find_map(first_of)
}

/// The refusal of a decimal by an emitter that does not lower it.
pub(super) fn unlowered(node: &TypedExpr, backend: &str) -> ExprError {
    let construct = match &node.kind {
        ExprKind::Decimal { op, .. } => format!("{} on the {backend} backend", op.name()),
        _ => format!("a decimal on the {backend} backend"),
    };
    ExprError::UnsupportedConstruct {
        construct: format!("{construct} (docs/adr/0162)"),
        observed: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{judged, resolve, transpile_typed, Expected, ExprTarget};
    use super::*;
    use crate::forge::static_enum::{value_enum, CallEnums, EnumReading};
    use crate::forge::text_bound::{text_bound_of, TextBound};
    use crate::forge::types::{EnumScope, TypeCtx};
    use std::collections::HashMap;

    fn decimal(precision: u8, scale: u8) -> InferredType {
        InferredType::Decimal(DecimalType::new(precision, scale).expect("a type of the grammar"))
    }

    fn optional(precision: u8, scale: u8) -> InferredType {
        let ty = DecimalType::new(precision, scale).expect("a type of the grammar");
        InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(ty)))
    }

    /// An amount in cents, a rate, a wide and a small decimal, an optional amount,
    /// numbers of the other kinds, a text, a mode and two enums, one of them the
    /// roundings'.
    fn scope(modes: &[String]) -> TypeCtx<'_> {
        let mut ctx = TypeCtx::new();
        ctx.reject_unknown_identifiers = true;
        ctx.reject_unknown_callees = true;
        for (name, ty) in [
            ("amount", decimal(9, 2)),
            ("rate", decimal(5, 4)),
            ("whole", decimal(9, 0)),
            ("wide", decimal(38, 20)),
            ("fine", decimal(38, 18)),
            ("tail", decimal(38, 38)),
            ("due", optional(9, 2)),
            (
                "count",
                InferredType::Int {
                    signed: false,
                    bits: 8,
                },
            ),
            ("real", InferredType::Float { bits: 64 }),
            ("flag", InferredType::Bool),
            ("note", InferredType::Str),
            ("mode", InferredType::Unknown),
        ] {
            ctx.insert_var(name, ty);
        }
        for (alias, names_roundings) in [("Rounding", true), ("Colour", false)] {
            ctx.insert_enum(
                alias,
                EnumScope {
                    variants: modes,
                    qualified_type: alias,
                    source_name: alias,
                    carrier: InferredType::Int {
                        signed: false,
                        bits: 8,
                    },
                    to_number: "to_number",
                    from_number: "from_number",
                    open: false,
                    names_roundings,
                },
            );
        }
        ctx
    }

    fn modes() -> Vec<String> {
        ROUNDINGS.map(|(name, _)| name.to_string()).to_vec()
    }

    fn typed_as(text: &str) -> InferredType {
        resolve(text, &scope(&modes())).expect(text).ty
    }

    fn refused(text: &str) -> ExprError {
        resolve(text, &scope(&modes())).expect_err(text).error
    }

    fn stored(text: &str, place: InferredType) -> Result<TypedExpr, ExprError> {
        judged(text, &scope(&modes()), Expected::Slot(place)).map_err(|refusal| refusal.error)
    }

    /// The operation a refusal of an undeclared rounding names, and the value it
    /// reports.
    fn names(error: ExprError) -> (String, String) {
        match error {
            ExprError::DecimalRoundingUndeclared {
                names, observed, ..
            } => (names, observed.unwrap_or_default()),
            other => panic!("an undeclared rounding, and not {other:?}"),
        }
    }

    /// D3 and D4: each operation is of the least type that holds its largest
    /// result, an integer operand the decimal of its type's digits.
    #[test]
    fn an_operation_is_typed_by_its_largest_result() {
        for (text, ty) in [
            ("-amount", decimal(9, 2)),
            ("amount + amount", decimal(10, 2)),
            ("amount - rate", decimal(12, 4)),
            ("amount * rate", decimal(14, 6)),
            // 9999999.99 + 999
            ("amount + count", decimal(10, 2)),
            ("count * amount", decimal(12, 2)),
            ("wide + 1", decimal(38, 20)),
            ("flag ? amount : rate", decimal(11, 4)),
            ("flag ? amount : count", decimal(9, 2)),
            ("flag ? amount : null", optional(9, 2)),
            ("due ?? amount", decimal(9, 2)),
            ("due ?? 0.125", decimal(10, 3)),
            // A rounding may carry into one more digit.
            ("quantize(amount, 1, Rounding.ties_to_even)", decimal(9, 1)),
            ("quantize(count, 2, mode)", decimal(5, 2)),
            ("roundingMul(rate, amount, 2, mode)", decimal(10, 2)),
            ("roundingDiv(amount, whole, 2, mode)", decimal(9, 2)),
            ("toDecimal(real, 3, mode)", decimal(38, 3)),
            ("toFloat64(amount)", InferredType::Float { bits: 64 }),
            ("toFloat32(0.1)", InferredType::Float { bits: 32 }),
            ("note + amount", InferredType::Str),
            ("amount >= 95.0", InferredType::Bool),
            ("due ?? rate", decimal(11, 4)),
            ("due ?? due", optional(9, 2)),
            ("due === null", InferredType::Bool),
            ("due !== 1.5", InferredType::Bool),
            ("due === rate", InferredType::Bool),
            ("amount !== 0.125", InferredType::Bool),
        ] {
            assert_eq!(typed_as(text), ty, "{text}");
        }
    }

    /// D6: a literal is the decimal its text writes, in every base, and one that
    /// meets no decimal is the number it was.
    #[test]
    fn a_literal_is_read_from_its_text() {
        let read = |text: &str| match read_literal(text) {
            Literal::Decimal { coefficient, ty } => Some((coefficient, ty.precision(), ty.scale())),
            Literal::Real | Literal::TooLong => None,
        };
        assert_eq!(read("95.0"), Some((950, 3, 1)));
        assert_eq!(read("0.025"), Some((25, 3, 3)));
        assert_eq!(read("0"), Some((0, 1, 0)));
        assert_eq!(read("0.0"), Some((0, 1, 1)));
        assert_eq!(read("007"), Some((7, 1, 0)));
        assert_eq!(read("0x10"), Some((16, 2, 0)));
        assert_eq!(read("0b101"), Some((5, 1, 0)));
        assert_eq!(read("0o17"), Some((15, 2, 0)));
        assert_eq!(read_literal("1.5e3"), Literal::Real);
        let most = "9".repeat(38);
        assert_eq!(read(&most), Some((10i128.pow(38) - 1, 38, 0)));
        assert_eq!(read_literal(&format!("1{most}")), Literal::TooLong);
        assert_eq!(read_literal(&format!("0.{most}9")), Literal::TooLong);

        assert_eq!(typed_as("0.5"), InferredType::UntypedFloat);
        assert_eq!(typed_as("2 + 3"), InferredType::UntypedInt);
        assert_eq!(typed_as("amount * 0.025"), decimal(12, 5));
        assert_eq!(typed_as("amount + (0.1 + 0.2)"), decimal(10, 2));
    }

    /// D6: a literal is held to its place by its value, wherever in the value it
    /// stands, and an operation of literals is of the decimals they write.
    #[test]
    fn a_literal_is_held_to_its_place_by_its_value() {
        for (text, place) in [
            ("2.50", decimal(9, 1)),
            ("-9999999.99", decimal(9, 2)),
            ("7", decimal(9, 2)),
            ("0.1 + 0.2", decimal(9, 1)),
            ("flag ? 0.5 : amount", decimal(9, 2)),
            ("flag ? 1.500 : amount", decimal(9, 2)),
            ("flag ? 0.5 : null", optional(9, 2)),
            ("null", optional(9, 2)),
            ("due ?? 0", decimal(9, 2)),
        ] {
            assert!(stored(text, place).is_ok(), "{text}");
        }
        assert_eq!(
            stored("0.1 + 0.2", decimal(9, 1)).expect("typed").ty,
            decimal(2, 1)
        );
        for (text, place, literal) in [
            ("2.505", decimal(9, 2), "2.505"),
            ("10000000", decimal(9, 2), "10000000"),
            ("-10000000", decimal(9, 2), "-10000000"),
            ("flag ? 0.005 : amount", decimal(9, 2), "0.005"),
            ("due ?? 0.005", decimal(9, 2), "0.005"),
        ] {
            match stored(text, place).expect_err(text) {
                ExprError::LiteralOutOfRange {
                    literal: of,
                    ty,
                    min,
                    max,
                } => {
                    assert_eq!(of, literal, "{text}");
                    assert_eq!(ty, "decimal(9, 2)", "{text}");
                    assert_eq!(
                        (min.as_str(), max.as_str()),
                        ("-9999999.99", "9999999.99"),
                        "{text}"
                    );
                }
                other => panic!("{text}: {other:?}"),
            }
        }
        let long = format!("amount + 0.{}", "1".repeat(39));
        assert!(matches!(
            refused(&long),
            ExprError::LiteralOutOfRange { .. }
        ));
    }

    /// D3 and D4: what no type holds, and a scale that is no literal, is refused
    /// by the operation that declares the rounding.
    #[test]
    fn a_rounding_nobody_declared_is_refused_by_the_operation_that_declares_it() {
        for (text, named, at) in [
            ("amount / 2", "roundingDiv", "amount / 2"),
            ("amount % 2", "roundingDiv", "amount % 2"),
            // `5.0 * 3.0` would fail at run time.
            ("wide * fine", "roundingMul", "wide * fine"),
            ("wide * wide", "roundingMul", "wide * wide"),
            ("flag ? tail : whole", "quantize", "flag ? tail : whole"),
            ("quantize(amount, 39, mode)", "quantize", "39"),
            ("quantize(amount, count, mode)", "quantize", "count"),
            ("roundingMul(amount, rate, -1, mode)", "roundingMul", "-1"),
            ("toDecimal(real, 2.0, mode)", "toDecimal", "2.0"),
        ] {
            assert_eq!(names(refused(text)), (named.into(), at.into()), "{text}");
        }
        for (text, place, named) in [
            ("rate", decimal(9, 2), "quantize"),
            ("due ?? rate", decimal(9, 2), "quantize"),
            ("flag ? rate : amount", decimal(9, 2), "quantize"),
            ("real", decimal(9, 2), "toDecimal"),
            (
                "amount",
                InferredType::Int {
                    signed: true,
                    bits: 64,
                },
                "quantize",
            ),
        ] {
            let (names, _) = names(stored(text, place).expect_err(text));
            assert_eq!(names, named, "{text}");
        }
    }

    /// D5 and D7: a decimal of no fraction digits and an integer stand for each
    /// other, and so does a decimal of fewer fraction digits for its place.
    #[test]
    fn a_value_of_no_more_fraction_digits_stands_in_its_place() {
        let int64 = InferredType::Int {
            signed: true,
            bits: 64,
        };
        for (text, place) in [
            ("whole", int64),
            ("quantize(amount, 0, Rounding.toward_zero)", int64),
            ("count", decimal(9, 2)),
            ("amount + amount", decimal(9, 2)),
            ("whole", decimal(9, 2)),
            ("toFloat64(amount)", InferredType::Float { bits: 64 }),
        ] {
            assert!(stored(text, place).is_ok(), "{text}");
        }
    }

    /// D3 and D7: a real beside a decimal, a decimal where a real is declared, and
    /// a decimal under an operator of integers or where a truth value stands.
    #[test]
    fn a_decimal_and_a_real_do_not_meet() {
        for text in [
            "amount + real",
            "real * amount",
            "amount >= real",
            "real === amount",
            "amount + 1.5e3",
            "flag ? amount : real",
            "due ?? real",
            "quantize(real, 2, mode)",
            "toFloat64(real)",
            "toDecimal(amount, 2, mode)",
            "toDecimal(real, 2, 1)",
            "amount & 1",
            "count << amount",
            "~amount",
            "!amount",
            "amount && flag",
            "amount ? 1 : 2",
            "-due",
            "due + 1",
            "amount + flag",
            "amount === note",
        ] {
            assert!(
                matches!(refused(text), ExprError::TypeMismatch { .. }),
                "{text}: {:?}",
                refused(text)
            );
        }
        for (text, place) in [
            ("amount", InferredType::Float { bits: 64 }),
            ("1.5e3", decimal(9, 2)),
            ("flag", decimal(9, 2)),
        ] {
            assert!(
                matches!(
                    stored(text, place).expect_err(text),
                    ExprError::TypeMismatch { .. }
                ),
                "{text}"
            );
        }
        let refused = stored("amount", InferredType::Float { bits: 64 }).expect_err("a real");
        assert!(refused.to_string().contains("`toFloat64(x)`"), "{refused}");
    }

    /// D4: a named operation takes its own number of operands.
    #[test]
    fn a_named_operation_takes_its_own_number_of_operands() {
        for (text, arity) in [
            ("quantize(amount, 2)", 3),
            ("roundingMul(amount, 2, mode)", 4),
            ("roundingDiv(amount, 2, mode)", 4),
            ("toDecimal(real)", 3),
            ("toFloat64(amount, 2)", 1),
            ("toFloat32()", 1),
        ] {
            assert!(
                matches!(refused(text), ExprError::ArgumentCount { expected, .. } if expected == arity),
                "{text}"
            );
        }
    }

    /// D4: the mode is a value of the enum of the modes and of no other, and no
    /// other operand is a value of an enum.
    #[test]
    fn a_mode_is_a_value_of_the_enum_of_the_modes() {
        let modes = modes();
        let ctx = scope(&modes);
        let var_alias = |path: &str| (path == "mode").then(|| "Rounding".to_string());
        let calls = |_: &str| None::<CallEnums>;
        let reading = EnumReading {
            var_alias: &var_alias,
            calls: &calls,
        };
        let held = |text: &str| value_enum(text, &ctx, &reading);
        for text in [
            "quantize(amount, 1, Rounding.ties_to_even)",
            "quantize(amount, 1, mode)",
            "roundingMul(amount, rate, 2, flag ? mode : Rounding.toward_zero)",
            "toFloat64(amount)",
        ] {
            assert_eq!(held(text).expect(text), None, "{text}");
        }
        for text in [
            "quantize(amount, 1, Colour.ties_to_even)",
            "quantize(amount, 1, amount)",
            "quantize(mode, 1, mode)",
            "toFloat64(mode)",
        ] {
            assert!(held(text).is_err(), "{text}");
        }
    }

    /// The standard library's document declares the modes the operations read, by
    /// the names and the numbers of [`ROUNDINGS`].
    #[test]
    fn the_standard_document_is_the_enum_of_the_roundings() {
        let (_, text) = crate::forge::stdlib::documents()
            .find(|(path, _)| *path == "sce:std/decimal/rounding.scxml")
            .expect("the document is in the standard library");
        let label = crate::document_source::DocumentLabel {
            identifier: "rounding",
            diagnostic_label: "rounding",
        };
        match crate::forge::parser::parse_forge(text, label) {
            Ok(Some(crate::forge::model::ForgeDocument::Enum(modes))) => {
                assert!(modes.names_roundings());
                let mut open = modes.clone();
                open.strict_variants = false;
                assert!(!open.names_roundings());
                let mut fewer = modes;
                fewer.variants.pop();
                assert!(!fewer.names_roundings());
            }
            other => panic!("the standard enum parses as an enum: {other:?}"),
        }
    }

    /// D9: a decimal's text is its canonical text, which has a longest one.
    #[test]
    fn a_decimals_text_is_bounded_by_its_type() {
        let ctx_modes = modes();
        let ctx = scope(&ctx_modes);
        // `-9999999.99`
        assert_eq!(
            text_bound_of("amount", &ctx).expect("bounded"),
            TextBound::Bounded(11)
        );
    }

    /// Every lane refuses a decimal, and an operation of one, by name until it
    /// lowers it.
    #[test]
    fn every_lane_refuses_what_it_does_not_lower_by_name() {
        for target in [
            ExprTarget::Cpp,
            ExprTarget::Kotlin,
            ExprTarget::Rust,
            ExprTarget::Go,
            ExprTarget::Swift,
            ExprTarget::Python,
            ExprTarget::C,
            ExprTarget::Js,
        ] {
            for (text, construct) in [
                ("amount + 1", "a decimal on the "),
                ("amount > 1", "a decimal on the "),
                ("toFloat64(0.1)", "toFloat64 on the "),
            ] {
                let modes = modes();
                let refusal = transpile_typed(
                    text,
                    target,
                    &scope(&modes),
                    &HashMap::new(),
                    InferredType::Unknown,
                )
                .expect_err(text);
                assert!(
                    refusal.error.to_string().contains(construct),
                    "{text}: {}",
                    refusal.error
                );
            }
        }
    }
}
