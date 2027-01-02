// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How the build computes an expression of a decimal (docs/adr/0162, D5): each
//! operation at its result type, each value brought to the type of the place it
//! meets by a step of its own, and each step either proved here never to fail or
//! checked where it runs; and the Rust each step is printed as.
//!
//! [`settle`] rewrites a judged tree, once the interval analysis has read it as
//! the author wrote it, so what it leaves is typed at every node and an emitter
//! decides nothing but the spelling.

use super::{
    decimal::{
        adopted_literal, arithmetic, decimal_in, land, meets, named_result, operand_type,
        vocabulary_mode, DecimalOp, ROUNDINGS,
    },
    emit_rust, BinOp, Discharge, ExprKind, Refusal, RustExpr, RustUnOp, TypedExpr, UnaryOp,
};
use crate::forge::composed_lowering::rust_decimal_type;
use crate::forge::decimal_result::DecimalResult;
use crate::forge::int_ranges::{Proof, ProvenOperations};
use crate::forge::quantity::NumericBaseType;
use crate::forge::types::{InferredType, OptionalElem, TypeCtx, ENUM_TO_NUMBER};
use crate::forge::value_type::DecimalType;

/// One step of a decimal's computation ([`DecimalOp::Settled`]): the node's
/// `ty` is the type of its result, and its operands are of the types it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The coefficient of a literal, at the scale of the node's type.
    Literal(i128),
    /// A rounding mode the document writes: its place in [`ROUNDINGS`].
    Mode(usize),
    /// The rounding mode the number of a value of the enum carries.
    ModeOf,
    /// A decimal in a place of another decimal type.
    Store,
    /// An integer in a place of a decimal type.
    FromInteger,
    /// A decimal of no fraction digits in a place of an integer type.
    ToInteger,
    Negate,
    Sum,
    Difference,
    Product,
    Quantize,
    RoundingProduct,
    RoundingQuotient,
    ToDecimal,
    ToFloat64,
    ToFloat32,
    /// The comparison of two decimals that are present.
    Compare(BinOp),
    /// The equality of two decimals either of which may be absent, or, where
    /// `equal` is false, its negation.
    Same {
        equal: bool,
    },
}

impl Step {
    /// The name a refusal gives the step: the runtime function it is.
    pub(crate) fn name(self) -> &'static str {
        self.function(false)
    }

    /// The runtime function the step is a call of
    /// (`sce_forge_runtime::algorithm::decimal`).
    fn function(self, optional: bool) -> &'static str {
        match self {
            Self::Literal(_) => "literal",
            Self::Mode(_) | Self::ModeOf => "rounding",
            Self::Store if optional => "store_optional",
            Self::Store => "store",
            Self::FromInteger if optional => "from_optional_integer",
            Self::FromInteger => "from_integer",
            Self::ToInteger if optional => "to_optional_integer",
            Self::ToInteger => "to_integer",
            Self::Negate => "negate",
            Self::Sum => "sum",
            Self::Difference => "difference",
            Self::Product => "product",
            Self::Quantize => "quantize",
            Self::RoundingProduct => "rounding_product",
            Self::RoundingQuotient => "rounding_quotient",
            Self::ToDecimal => "to_decimal",
            Self::ToFloat64 => "to_float64",
            Self::ToFloat32 => "to_float32",
            Self::Compare(_) => "compare",
            Self::Same { .. } => "same",
        }
    }

    /// The type parameters of the function past the one the result is of, or
    /// none for a function whose parameters its arguments give whole.
    fn inferred_parameters(self) -> Option<usize> {
        match self {
            Self::Literal(_) | Self::FromInteger => Some(0),
            Self::Store | Self::ToInteger | Self::Quantize | Self::ToDecimal => Some(1),
            Self::Sum
            | Self::Difference
            | Self::Product
            | Self::RoundingProduct
            | Self::RoundingQuotient => Some(2),
            Self::Mode(_)
            | Self::ModeOf
            | Self::Negate
            | Self::ToFloat64
            | Self::ToFloat32
            | Self::Compare(_)
            | Self::Same { .. } => None,
        }
    }
}

/// Wrap the mode of every rounding of `ast` in the step that reads it, while the
/// enum and its variants are still the names the author wrote: a variant is the
/// runtime's own mode, and any other value of the enum is read by its number.
pub(super) fn read_modes(ast: &mut TypedExpr, ctx: &TypeCtx<'_>) {
    for child in ast.children_mut() {
        read_modes(child, ctx);
    }
    let ExprKind::Decimal { op, operands } = &mut ast.kind else {
        return;
    };
    if !op.takes_a_mode() {
        return;
    }
    let Some((alias, _)) = ctx.enums.iter().find(|(_, scope)| scope.names_roundings) else {
        return;
    };
    let Some(mode) = operands.last_mut() else {
        return;
    };
    let written = std::mem::replace(mode, TypedExpr::new(ExprKind::NullLit));
    let span = written.span.clone();
    let (step, operands) = match vocabulary_mode(&written, ctx) {
        Some(at) => (Step::Mode(at), Vec::new()),
        None => {
            let named = |kind: ExprKind| TypedExpr {
                kind,
                ty: InferredType::Unknown,
                span: span.clone(),
            };
            let number = TypedExpr {
                kind: ExprKind::Call {
                    callee: Box::new(named(ExprKind::Member {
                        object: Box::new(named(ExprKind::Ident((*alias).to_string()))),
                        property: ENUM_TO_NUMBER.to_string(),
                    })),
                    args: vec![written],
                    params: vec![InferredType::Unknown],
                    fails: false,
                    into_destination: false,
                    storage: None,
                },
                ty: InferredType::Int {
                    signed: false,
                    bits: 8,
                },
                span: span.clone(),
            };
            (Step::ModeOf, vec![number])
        }
    };
    *mode = TypedExpr {
        kind: ExprKind::Decimal {
            op: DecimalOp::Settled(step, Discharge::AtBuild),
            operands,
        },
        ty: InferredType::Unknown,
        span,
    };
}

/// Rewrite every operation of a decimal in `node`, and every value that meets
/// one, into the steps that compute it, and `node` itself into a value of
/// `place` where one is given. A step the types prove never fails is discharged
/// at build, and any other is checked where it runs until [`discharge`] finds it
/// proved.
///
/// `source` is the text `node` was read from, which a refusal of an argument
/// reports as written: a call's arguments land in its parameters here, as the
/// value itself landed in its place where it was judged.
pub(super) fn settle(
    node: &mut TypedExpr,
    place: Option<InferredType>,
    source: &str,
) -> Result<(), Refusal> {
    if let Some((coefficient, ty)) = adopted_literal(node) {
        *node = literal(coefficient, ty, node.span.clone());
    } else {
        settle_operation(node, source)?;
    }
    if let Some(place) = place {
        bring(node, place);
    }
    Ok(())
}

fn literal(coefficient: i128, ty: DecimalType, span: Option<std::ops::Range<usize>>) -> TypedExpr {
    TypedExpr {
        kind: ExprKind::Decimal {
            op: DecimalOp::Settled(Step::Literal(coefficient), Discharge::AtBuild),
            operands: Vec::new(),
        },
        ty: InferredType::Decimal(ty),
        span,
    }
}

/// When a result of `result` is discharged by its type alone (docs/adr/0162,
/// D5).
fn by_type(result: Option<DecimalResult>) -> Discharge {
    match result {
        Some(DecimalResult::Exact(_)) => Discharge::AtBuild,
        Some(DecimalResult::Checked(_) | DecimalResult::Refused(_)) | None => Discharge::AtRun,
    }
}

fn settle_operation(node: &mut TypedExpr, source: &str) -> Result<(), Refusal> {
    let ty = node.ty;
    let held = std::mem::replace(&mut node.kind, ExprKind::NullLit);
    node.kind = match held {
        ExprKind::Binary { op, left, right } if meets(op, &left, &right) => {
            settle_binary(op, *left, *right, ty, source)?
        }
        ExprKind::Unary {
            op: op @ (UnaryOp::Neg | UnaryOp::Pos),
            mut operand,
        } if decimal_in(ty).is_some() => {
            settle(&mut operand, None, source)?;
            match op {
                UnaryOp::Neg => step(Step::Negate, Discharge::AtBuild, vec![*operand]),
                // `+x` is `x`.
                _ => operand.kind,
            }
        }
        ExprKind::Conditional {
            mut condition,
            mut consequent,
            mut alternate,
        } => {
            // Each arm is a value of the type the conditional is, which holds
            // every value of both.
            let arm = decimal_in(ty).map(|_| ty);
            settle(&mut condition, None, source)?;
            settle(&mut consequent, arm, source)?;
            settle(&mut alternate, arm, source)?;
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            }
        }
        ExprKind::Decimal { op, operands } => settle_named(op, operands, source)?,
        ExprKind::Call {
            callee,
            mut args,
            params,
            fails,
            into_destination,
            storage,
        } => {
            for (at, arg) in args.iter_mut().enumerate() {
                let param = params.get(at).copied();
                if let Some(param) = param {
                    land(arg, param, source)?;
                }
                settle(arg, param, source)?;
            }
            ExprKind::Call {
                callee,
                args,
                params,
                fails,
                into_destination,
                storage,
            }
        }
        other => {
            node.kind = other;
            for child in node.children_mut() {
                settle(child, None, source)?;
            }
            return Ok(());
        }
    };
    Ok(())
}

fn step(step: Step, discharge: Discharge, operands: Vec<TypedExpr>) -> ExprKind {
    ExprKind::Decimal {
        op: DecimalOp::Settled(step, discharge),
        operands,
    }
}

fn settle_binary(
    op: BinOp,
    mut left: TypedExpr,
    mut right: TypedExpr,
    ty: InferredType,
    source: &str,
) -> Result<ExprKind, Refusal> {
    let written = |left: TypedExpr, right: TypedExpr| ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    };
    Ok(match op {
        BinOp::Coalesce => {
            // The value stays one that may be absent, of the type the whole is
            // where it is present; the default is of the whole's own.
            let present = match ty {
                InferredType::Decimal(ty) => {
                    InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(ty)))
                }
                ty => ty,
            };
            settle(&mut left, Some(present), source)?;
            settle(&mut right, Some(ty), source)?;
            written(left, right)
        }
        BinOp::Add | BinOp::Sub | BinOp::Mul => {
            let discharge = by_type(arithmetic(op, &left, &right));
            let of = match op {
                BinOp::Add => Step::Sum,
                BinOp::Sub => Step::Difference,
                _ => Step::Product,
            };
            settle_number(&mut left, source)?;
            settle_number(&mut right, source)?;
            step(of, discharge, vec![left, right])
        }
        _ if op.is_comparison() => {
            // A test of absence compares no number.
            if [&left, &right]
                .into_iter()
                .any(|side| matches!(side.kind, ExprKind::NullLit))
            {
                settle(&mut left, None, source)?;
                settle(&mut right, None, source)?;
                return Ok(written(left, right));
            }
            let of = if left.ty.is_optional() || right.ty.is_optional() {
                Step::Same {
                    equal: op == BinOp::StrictEq,
                }
            } else {
                Step::Compare(op)
            };
            settle_number(&mut left, source)?;
            settle_number(&mut right, source)?;
            step(of, Discharge::AtBuild, vec![left, right])
        }
        _ => {
            settle(&mut left, None, source)?;
            settle(&mut right, None, source)?;
            written(left, right)
        }
    })
}

fn settle_named(
    op: DecimalOp,
    mut operands: Vec<TypedExpr>,
    source: &str,
) -> Result<ExprKind, Refusal> {
    let discharge = by_type(named_result(op, &operands));
    let (of, discharge) = match op {
        DecimalOp::Quantize(_) => (Step::Quantize, discharge),
        DecimalOp::RoundingMul(_) => (Step::RoundingProduct, discharge),
        // A divisor may be zero, whatever type the quotient is of.
        DecimalOp::RoundingDiv(_) => (Step::RoundingQuotient, Discharge::AtRun),
        DecimalOp::ToDecimal(_) => (Step::ToDecimal, discharge),
        DecimalOp::ToFloat64 => (Step::ToFloat64, Discharge::AtBuild),
        DecimalOp::ToFloat32 => (Step::ToFloat32, Discharge::AtBuild),
        DecimalOp::Settled(..) => {
            for operand in &mut operands {
                settle(operand, None, source)?;
            }
            return Ok(ExprKind::Decimal { op, operands });
        }
    };
    for operand in &mut operands {
        settle_number(operand, source)?;
    }
    Ok(step(of, discharge, operands))
}

/// Settle an operand of a step, an integer made the decimal it is; a real and a
/// mode stay what they are.
fn settle_number(node: &mut TypedExpr, source: &str) -> Result<(), Refusal> {
    let ty = match node.ty.strip_quantity() {
        InferredType::Int { .. } | InferredType::UntypedInt => {
            operand_type(node).map(InferredType::Decimal)
        }
        InferredType::Optional(elem) => match elem.present().strip_quantity() {
            InferredType::Int { signed, bits } => super::decimal::decimal_of_integer(signed, bits)
                .map(|ty| {
                    InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(ty)))
                }),
            _ => None,
        },
        _ => None,
    };
    settle(node, ty, source)
}

/// Bring `node`, a settled value, to the type of the place it lands in, where one
/// of the two is a decimal: a value that may be absent stays so, and one that is
/// present is lifted into an optional place by the emitter, as every value is.
fn bring(node: &mut TypedExpr, place: InferredType) {
    let (of, discharge, to) = match (
        node.ty.strip_quantity().unwrap_optional(),
        place.strip_quantity().unwrap_optional(),
    ) {
        (InferredType::Decimal(from), InferredType::Decimal(to)) => {
            if from == to {
                return;
            }
            if let ExprKind::Decimal {
                op: DecimalOp::Settled(Step::Literal(coefficient), _),
                ..
            } = node.kind
            {
                if let Some(rescaled) = rescaled(coefficient, from, to) {
                    *node = literal(rescaled, to, node.span.clone());
                    return;
                }
            }
            (
                Step::Store,
                holds_every(to, from),
                InferredType::Decimal(to),
            )
        }
        (InferredType::Int { signed, bits }, InferredType::Decimal(to)) => {
            let Some(from) = super::decimal::decimal_of_integer(signed, bits) else {
                return;
            };
            (
                Step::FromInteger,
                holds_every(to, from),
                InferredType::Decimal(to),
            )
        }
        // A length, which no lane holds in more than 64 bits.
        (InferredType::UntypedInt, InferredType::Decimal(to)) => {
            let Some(from) = operand_type(node) else {
                return;
            };
            (
                Step::FromInteger,
                holds_every(to, from),
                InferredType::Decimal(to),
            )
        }
        (InferredType::Decimal(from), to @ InferredType::Int { .. }) => {
            let largest = i128::try_from(from.largest_coefficient()).unwrap_or(i128::MAX);
            let holds = to
                .int_bounds()
                .is_some_and(|(lo, hi)| lo <= -largest && largest <= hi);
            let discharge = if holds {
                Discharge::AtBuild
            } else {
                Discharge::AtRun
            };
            (Step::ToInteger, discharge, to)
        }
        _ => return,
    };
    let ty = match OptionalElem::lifting(to) {
        Some(elem) if node.ty.is_optional() => InferredType::Optional(elem),
        _ => to,
    };
    let span = node.span.clone();
    let value = std::mem::replace(node, TypedExpr::new(ExprKind::NullLit));
    *node = TypedExpr {
        kind: step(of, discharge, vec![value]),
        ty,
        span,
    };
}

/// Whether `place` holds every value of `from` by the two types (docs/adr/0162,
/// D5), as when its discharge is.
fn holds_every(place: DecimalType, from: DecimalType) -> Discharge {
    if place.holds_every(from) {
        Discharge::AtBuild
    } else {
        Discharge::AtRun
    }
}

/// The coefficient `coefficient` of `from` at the scale of `to`, where `to` holds
/// the number.
fn rescaled(coefficient: i128, from: DecimalType, to: DecimalType) -> Option<i128> {
    let raise = to.scale().checked_sub(from.scale())?;
    coefficient
        .checked_mul(10i128.pow(u32::from(raise)))
        .filter(|raised| raised.unsigned_abs() <= to.largest_coefficient())
}

/// Discharge at build every step of `node` that is checked where it runs and that
/// `proven` holds, or every one where `proven` is none: the body of an algorithm
/// that declares no `may-fail`, which was refused unless each is proved.
pub(super) fn discharge(node: &mut TypedExpr, proven: Option<&ProvenOperations>) {
    for child in node.children_mut() {
        discharge(child, proven);
    }
    let ExprKind::Decimal {
        op: DecimalOp::Settled(of, Discharge::AtRun),
        ..
    } = &node.kind
    else {
        return;
    };
    let of = *of;
    let proof = match of {
        Step::Store | Step::FromInteger | Step::ToInteger => {
            Proof::fits_in(node.ty.unwrap_optional())
        }
        _ => Some(Proof::Arithmetic),
    };
    let holds = proven.is_none_or(|proven| proof.is_some_and(|proof| proven.holds_as(proof, node)));
    if holds {
        if let ExprKind::Decimal { op, .. } = &mut node.kind {
            *op = DecimalOp::Settled(of, Discharge::AtBuild);
        }
    }
}

/// `tree`, a judged expression, as the steps that compute it in a place of
/// `place` where it is stored ([`settle`]): for a reader of a typed tree that
/// is no emitter, which then decides no type and no scale. A mode stays the
/// expression the author wrote.
pub(crate) fn settled(
    tree: &TypedExpr,
    place: Option<InferredType>,
    source: &str,
) -> Result<TypedExpr, Refusal> {
    let mut settled = tree.clone();
    settle(&mut settled, place, source)?;
    Ok(settled)
}

/// A step that may fail, and the bytes of the expression it is written at, where
/// it is the document's and not one the build added.
pub(crate) type UnprovenStep = (Step, Option<std::ops::Range<usize>>);

/// The first step of `tree`, a judged expression, that neither its types nor
/// `proven` show never to fail (docs/adr/0162, D5), and where it is written.
pub(crate) fn unproven_step(
    tree: &TypedExpr,
    proven: &ProvenOperations,
    source: &str,
) -> Result<Option<UnprovenStep>, Refusal> {
    fn first(node: &TypedExpr) -> Option<UnprovenStep> {
        if let ExprKind::Decimal {
            op: DecimalOp::Settled(of, Discharge::AtRun),
            ..
        } = &node.kind
        {
            return Some((*of, node.span.clone()));
        }
        node.children().into_iter().find_map(first)
    }
    let mut steps = settled(tree, None, source)?;
    discharge(&mut steps, Some(proven));
    Ok(first(&steps))
}

/// The Rust of the step `of` of `node` over `operands` (docs/adr/0162, D5 and
/// D12): a call of the forge runtime's `algorithm::proven::decimal` where the
/// build discharged it, or of its `algorithm::decimal`, whose failure `?` hands
/// on.
pub(super) fn rust(
    node: &TypedExpr,
    of: Step,
    discharge: Discharge,
    operands: &[TypedExpr],
) -> Result<RustExpr, Refusal> {
    let optional = operands.first().is_some_and(|first| first.ty.is_optional());
    if let Step::Mode(at) = of {
        return Ok(RustExpr::atom(format!(
            "sce_forge_runtime::algorithm::decimal::Rounding::{}",
            crate::letter_case::to_pascal_case(ROUNDINGS[at].0.to_string())
        )));
    }
    let mut args = Vec::with_capacity(operands.len());
    match of {
        Step::Literal(coefficient) => args.push(RustExpr::atom(coefficient.to_string())),
        Step::FromInteger if !optional => {
            args.push(emit_rust(&operands[0], operands[0].ty)?.cast("i128"));
        }
        // Each side as a value that may be absent.
        Step::Same { .. } => {
            for side in operands {
                let ty = match OptionalElem::lifting(side.ty) {
                    Some(elem) => InferredType::Optional(elem),
                    None => side.ty,
                };
                args.push(emit_rust(side, ty)?);
            }
        }
        // A real literal takes the type the runtime reads one in.
        Step::ToDecimal => {
            args.push(match operands[0].ty {
                InferredType::UntypedFloat => {
                    emit_rust(&operands[0], InferredType::Float { bits: 64 })?.cast("f64")
                }
                ty => emit_rust(&operands[0], ty)?,
            });
            args.push(emit_rust(&operands[1], InferredType::Unknown)?);
        }
        _ => {
            for operand in operands {
                args.push(emit_rust(operand, operand.ty)?);
            }
        }
    }
    let mut function = of.function(optional).to_string();
    // The one parameter an argument does not give is the result's type.
    if let Some(inferred) = of.inferred_parameters() {
        let made = match node.ty.unwrap_optional() {
            InferredType::Decimal(ty) => rust_decimal_type(ty),
            InferredType::Int { signed, bits } => super::rust_int_type(signed, bits).to_string(),
            _ => "_".to_string(),
        };
        // An integer that may be absent is converted by its own type.
        let inferred = inferred + usize::from(of == Step::FromInteger && optional);
        function.push_str(&format!("::<{made}{}>", ", _".repeat(inferred)));
    }
    let call = match discharge {
        Discharge::AtRun => RustExpr::path_call(
            format!("sce_forge_runtime::algorithm::decimal::{function}"),
            args,
        )
        .tried(),
        Discharge::AtBuild | Discharge::Total => RustExpr::path_call(
            format!("sce_forge_runtime::algorithm::proven::decimal::{function}"),
            args,
        ),
    };
    Ok(match of {
        Step::Compare(op) => call.method(
            match op {
                BinOp::Lt => "is_lt",
                BinOp::LtEq => "is_le",
                BinOp::Gt => "is_gt",
                BinOp::GtEq => "is_ge",
                BinOp::StrictNeq => "is_ne",
                _ => "is_eq",
            },
            Vec::new(),
        ),
        Step::Same { equal: false } => call.prefixed(RustUnOp::Not),
        _ => call,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{transpile_into, transpile_into_receiving, ExprTarget};
    use super::*;
    use crate::forge::types::EnumScope;
    use std::collections::HashMap;

    fn decimal(precision: u8, scale: u8) -> InferredType {
        InferredType::Decimal(DecimalType::new(precision, scale).expect("a type of the grammar"))
    }

    fn modes() -> Vec<String> {
        ROUNDINGS.map(|(name, _)| name.to_string()).to_vec()
    }

    /// The scope of a statechart's expression: what fails is raised, and an
    /// operation its declared types prove is not checked.
    fn scope(modes: &[String]) -> TypeCtx<'_> {
        let mut ctx = TypeCtx::new();
        ctx.receives_failures = true;
        ctx.proves_operations = true;
        let cents = DecimalType::new(9, 2).expect("a type of the grammar");
        for (name, ty) in [
            ("amount", decimal(9, 2)),
            ("rate", decimal(5, 4)),
            ("whole", decimal(9, 0)),
            ("wide", decimal(38, 2)),
            (
                "due",
                InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(cents))),
            ),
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
        ctx.insert_enum(
            "Rounding",
            EnumScope {
                variants: modes,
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
        ctx
    }

    /// The Rust of `text` in a place of `place`, the runtime's paths shortened,
    /// and whether it can fail.
    fn rust(text: &str, place: InferredType) -> (String, bool) {
        let modes = modes();
        let written = transpile_into_receiving(
            text,
            ExprTarget::Rust,
            &scope(&modes),
            &HashMap::new(),
            place,
        )
        .expect(text);
        let short = written
            .text
            .replace(
                "sce_forge_runtime::algorithm::proven::decimal::",
                "proven::",
            )
            .replace("sce_forge_runtime::algorithm::decimal::", "checked::")
            .replace("::sce_forge_runtime::portable::decimal::", "");
        (short, written.can_fail)
    }

    /// D5: what the types prove, and what the declared ranges prove, is written
    /// without a failure; anything else is checked where it runs.
    #[test]
    fn a_step_is_checked_only_where_nothing_proves_it() {
        let int32 = InferredType::Int {
            signed: true,
            bits: 32,
        };
        for (text, place, written, fails) in [
            (
                "amount + amount",
                decimal(10, 2),
                "proven::sum::<Decimal64<10, 2>, _, _>(amount, amount)",
                false,
            ),
            // The same sum in a place of fewer digits than it may have.
            (
                "amount + amount",
                decimal(9, 2),
                "checked::store::<Decimal32<9, 2>, _>(proven::sum::<Decimal64<10, 2>, _, _>(amount, amount))?",
                true,
            ),
            (
                "wide + 0.5",
                decimal(38, 2),
                "checked::sum::<Decimal128<38, 2>, _, _>(wide, proven::literal::<Decimal32<1, 1>>(5))?",
                true,
            ),
            (
                "wide < 100 && wide > 0 ? wide + 0.5 : 0",
                decimal(38, 2),
                "if proven::compare(wide, proven::literal::<Decimal32<3, 0>>(100)).is_lt() && \
                 proven::compare(wide, proven::literal::<Decimal32<1, 0>>(0)).is_gt() { \
                 proven::sum::<Decimal128<38, 2>, _, _>(wide, proven::literal::<Decimal32<1, 1>>(5)) \
                 } else { proven::literal::<Decimal128<38, 2>>(0) }",
                false,
            ),
            (
                "roundingDiv(amount, whole, 2, Rounding.toward_zero)",
                decimal(9, 2),
                "checked::rounding_quotient::<Decimal32<9, 2>, _, _>(amount, whole, checked::Rounding::TowardZero)?",
                true,
            ),
            (
                "whole !== 0 ? roundingDiv(amount, whole, 2, Rounding.toward_zero) : amount",
                decimal(9, 2),
                "if proven::compare(whole, proven::literal::<Decimal32<1, 0>>(0)).is_ne() { \
                 proven::rounding_quotient::<Decimal32<9, 2>, _, _>(amount, whole, checked::Rounding::TowardZero) \
                 } else { amount }",
                false,
            ),
            (
                "toDecimal(real, 2, mode)",
                decimal(38, 2),
                "checked::to_decimal::<Decimal128<38, 2>, _>(real, proven::rounding(rounding_number(mode)))?",
                true,
            ),
            (
                "quantize(amount, 0, Rounding.ties_to_even)",
                int32,
                "proven::to_integer::<i32, _>(proven::quantize::<Decimal32<8, 0>, _>(amount, checked::Rounding::TiesToEven))",
                false,
            ),
            (
                "whole",
                InferredType::Int {
                    signed: false,
                    bits: 32,
                },
                "checked::to_integer::<u32, _>(whole)?",
                true,
            ),
            (
                "count",
                decimal(9, 2),
                "proven::from_integer::<Decimal32<9, 2>>(count as i128)",
                false,
            ),
            (
                "count",
                decimal(4, 2),
                "checked::from_integer::<Decimal32<4, 2>>(count as i128)?",
                true,
            ),
        ] {
            assert_eq!(
                rust(text, place),
                (written.to_string(), fails),
                "{text} in {}",
                place.describe()
            );
        }
    }

    /// D2, D3, D6 and D9: each value is brought to the type it meets, a literal by
    /// its coefficient at the scale of its place.
    #[test]
    fn a_value_is_brought_to_the_type_it_meets() {
        let optional = InferredType::Optional(OptionalElem::Number(NumericBaseType::Decimal(
            DecimalType::new(9, 2).expect("a type of the grammar"),
        )));
        for (text, place, written) in [
            ("95.0", decimal(9, 2), "proven::literal::<Decimal32<9, 2>>(9500)"),
            ("-2.50", decimal(9, 1), "proven::literal::<Decimal32<9, 1>>(-25)"),
            (
                "flag ? amount : rate",
                decimal(38, 4),
                "proven::store::<Decimal128<38, 4>, _>(if flag { \
                 proven::store::<Decimal64<11, 4>, _>(amount) } else { \
                 proven::store::<Decimal64<11, 4>, _>(rate) })",
            ),
            (
                "due ?? amount",
                decimal(9, 2),
                "match due { Some(sce_present) => sce_present, None => amount }",
            ),
            (
                "due ?? rate",
                decimal(11, 4),
                "match proven::store_optional::<Decimal64<11, 4>, _>(due) { \
                 Some(sce_present) => sce_present, \
                 None => proven::store::<Decimal64<11, 4>, _>(rate) }",
            ),
            ("due === null", InferredType::Bool, "due.is_none()"),
            (
                "due !== rate",
                InferredType::Bool,
                "!proven::same(due, Some(rate))",
            ),
            (
                "count >= amount",
                InferredType::Bool,
                "proven::compare(proven::from_integer::<Decimal32<3, 0>>(count as i128), amount).is_ge()",
            ),
            ("0.5", optional, "Some(proven::literal::<Decimal32<9, 2>>(50))"),
            (
                "toFloat64(-amount)",
                InferredType::Float { bits: 64 },
                "proven::to_float64(proven::negate(amount))",
            ),
            ("note + amount", InferredType::Str, "format!(\"{note}{amount}\")"),
        ] {
            assert_eq!(rust(text, place), (written.to_string(), false), "{text}");
        }
    }

    /// An algorithm that declares no failure was refused unless each step of it is
    /// proved, so each is written without one.
    #[test]
    fn a_body_that_declares_no_failure_writes_none() {
        let modes = modes();
        let mut ctx = scope(&modes);
        ctx.receives_failures = false;
        ctx.proves_operations = false;
        ctx.integers_proven = true;
        let written = transpile_into(
            "roundingDiv(amount, whole, 2, Rounding.toward_zero)",
            ExprTarget::Rust,
            &ctx,
            &HashMap::new(),
            decimal(9, 2),
        )
        .expect("a proved body");
        assert!(
            written.starts_with("sce_forge_runtime::algorithm::proven::decimal::rounding_quotient"),
            "{written}"
        );
    }
}
