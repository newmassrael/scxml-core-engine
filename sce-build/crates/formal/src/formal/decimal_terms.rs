// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What an expression of decimals computes, as the model holds a decimal: its
//! coefficient, the integer `value 10^scale` (docs/adr/0162, D2 and D13).
//!
//! The build settles such an expression into steps before any reader meets it
//! ([`crate::forge::expr::settled`]; docs/adr/0162, D5): each operation at the
//! type of its result, and each value brought to the type of the place it lands
//! in. So nothing here decides a type or a scale. A step is the operator of
//! `docs/formal/Decimal.tla` that computes it over the coefficients, given the
//! digits its result holds and the power of ten each coefficient is multiplied
//! or divided by, and it is written checked whether or not the build proved that
//! it never fails, as an integer operation is.

use crate::forge::expr::{DecimalStep, TypedExpr};
use crate::forge::types::InferredType;
use crate::forge::value_type::DecimalType;

use super::document_model::{Held, Width};
use super::static_terms::{computation, Computation, Operation, Reading, Relation, Untranslated};

/// An operation of `Decimal.tla` on coefficients, each answering `Ok`, `Fail`
/// or `Beyond`, with the numbers the build gives it: `precision`, the digits its
/// result holds, and the power of ten a coefficient is raised or dropped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalOperation {
    /// A number in a place of `precision` digits whose scale is `raise` more.
    Store {
        precision: u8,
        raise: u8,
    },
    Negate,
    /// `a + b`, each raised to the scale of the two that is the greater.
    Sum {
        precision: u8,
        raise: [u8; 2],
    },
    /// `a - b`, aligned as a sum is.
    Difference {
        precision: u8,
        raise: [u8; 2],
    },
    Product {
        precision: u8,
    },
    /// `quantize`: one coefficient at another scale, rounded once where that
    /// scale is the lesser.
    Quantize {
        precision: u8,
        raise: u8,
        drop: u8,
    },
    /// `roundingMul`: the exact product at a scale, rounded once.
    RoundingProduct {
        precision: u8,
        raise: u8,
        drop: u8,
    },
    /// `roundingDiv`: the quotient of the two coefficients, each raised so that
    /// it is at the scale of the result, rounded once.
    RoundingQuotient {
        precision: u8,
        raise: [u8; 2],
    },
}

impl DecimalOperation {
    /// The call of the operator of `Decimal.tla` that computes it of `values`,
    /// the operands written, a rounding's mode the last of them.
    pub(super) fn call(self, values: &[String]) -> String {
        let of = values.join(", ");
        match self {
            Self::Store { precision, raise } => format!("DecimalStore({precision}, {raise}, {of})"),
            Self::Negate => format!("DecimalNegate({of})"),
            Self::Sum {
                precision,
                raise: [left, right],
            } => format!("DecimalSum({precision}, {left}, {right}, {of})"),
            Self::Difference {
                precision,
                raise: [left, right],
            } => format!("DecimalDifference({precision}, {left}, {right}, {of})"),
            Self::Product { precision } => format!("DecimalProduct({precision}, {of})"),
            Self::Quantize {
                precision,
                raise,
                drop,
            } => format!("DecimalQuantize({precision}, {raise}, {drop}, {of})"),
            Self::RoundingProduct {
                precision,
                raise,
                drop,
            } => format!("DecimalRoundingProduct({precision}, {raise}, {drop}, {of})"),
            Self::RoundingQuotient {
                precision,
                raise: [left, right],
            } => format!("DecimalRoundingQuotient({precision}, {left}, {right}, {of})"),
        }
    }
}

/// How far each of two coefficients of the scales `left` and `right` is raised
/// to be at the greater of the two (docs/adr/0162, D3).
pub(super) fn aligned(left: u8, right: u8) -> [u8; 2] {
    let scale = left.max(right);
    [scale - left, scale - right]
}

/// What the step `step` of `node` computes of `operands`, or why it has no
/// computation: a binary real has no form here (`Construct::Real`).
pub(super) fn step(
    node: &TypedExpr,
    step: DecimalStep,
    operands: &[TypedExpr],
    reading: &Reading<'_>,
) -> Result<Computation, Untranslated> {
    let unread = |what: &str| {
        Untranslated::Why(format!(
            "the step `{}` of a decimal, which {what}",
            step.name()
        ))
    };
    let operand = |at: usize| {
        operands
            .get(at)
            .ok_or_else(|| unread("lacks an operand"))
            .and_then(|operand| computation(operand, reading))
    };
    // The scale the operand at `at` is written at, an integer's 0.
    let scale = |at: usize| match operands.get(at).map(|operand| numeric(operand.ty)) {
        Some(InferredType::Decimal(ty)) => Ok(ty.scale()),
        Some(InferredType::Int { .. } | InferredType::UntypedInt) => Ok(0),
        _ => Err(unread("takes an operand that is no decimal")),
    };
    let made = || match numeric(node.ty) {
        InferredType::Decimal(ty) => Ok(ty),
        _ => Err(unread("makes no decimal")),
    };
    let applied = |operation: DecimalOperation, ty: DecimalType, operands: Vec<Computation>| {
        Ok(Computation::Decimal {
            operation,
            ty,
            operands,
        })
    };
    // A value that may be absent stays so, and one that is present is taken by
    // the step (docs/adr/0162, D5).
    let present = |value: Computation, take: &dyn Fn(Computation) -> Computation| {
        if operands
            .first()
            .is_some_and(|operand| operand.ty.is_optional())
        {
            Computation::Choose(
                Box::new(Computation::IsPresent(Box::new(value.clone()))),
                Box::new(Computation::Present(Box::new(take(Computation::Value(
                    Box::new(value),
                ))))),
                Box::new(Computation::Absent),
            )
        } else {
            take(value)
        }
    };
    match step {
        DecimalStep::Literal(coefficient) => Ok(Computation::Coefficient(coefficient, made()?)),
        // The reader of a tree that is no emitter is handed the mode as the
        // author wrote it, a value of the enum.
        DecimalStep::Mode(_) | DecimalStep::ModeOf => {
            Err(unread("a tree settled for an emitter holds alone"))
        }
        DecimalStep::Store | DecimalStep::FromInteger => {
            let ty = made()?;
            let from = scale(0)?;
            let raise = ty
                .scale()
                .checked_sub(from)
                .ok_or_else(|| unread("would be rounded"))?;
            Ok(present(operand(0)?, &|value| stored(ty, raise, value)))
        }
        DecimalStep::ToInteger => {
            let Some(width) = Width::of_inferred(numeric(node.ty)) else {
                return Err(unread("makes no integer of a width"));
            };
            Ok(present(operand(0)?, &|value| {
                Computation::Checked(Operation::Store, width, vec![value])
            }))
        }
        DecimalStep::Negate => applied(DecimalOperation::Negate, made()?, vec![operand(0)?]),
        DecimalStep::Sum => {
            let (ty, raise) = (made()?, aligned(scale(0)?, scale(1)?));
            let precision = ty.precision();
            applied(
                DecimalOperation::Sum { precision, raise },
                ty,
                vec![operand(0)?, operand(1)?],
            )
        }
        DecimalStep::Difference => {
            let (ty, raise) = (made()?, aligned(scale(0)?, scale(1)?));
            let precision = ty.precision();
            applied(
                DecimalOperation::Difference { precision, raise },
                ty,
                vec![operand(0)?, operand(1)?],
            )
        }
        DecimalStep::Product => {
            let ty = made()?;
            let precision = ty.precision();
            applied(
                DecimalOperation::Product { precision },
                ty,
                vec![operand(0)?, operand(1)?],
            )
        }
        DecimalStep::Quantize => {
            let ty = made()?;
            let [raise, drop] = aligned(scale(0)?, ty.scale());
            applied(
                DecimalOperation::Quantize {
                    precision: ty.precision(),
                    raise,
                    drop,
                },
                ty,
                vec![operand(0)?, operand(1)?],
            )
        }
        DecimalStep::RoundingProduct => {
            let ty = made()?;
            let [raise, drop] = aligned(scale(0)? + scale(1)?, ty.scale());
            applied(
                DecimalOperation::RoundingProduct {
                    precision: ty.precision(),
                    raise,
                    drop,
                },
                ty,
                vec![operand(0)?, operand(1)?, operand(2)?],
            )
        }
        DecimalStep::RoundingQuotient => {
            let ty = made()?;
            // a / 10^sa over b / 10^sb, times 10^t.
            let [left, right] = aligned(scale(0)?, scale(1)? + ty.scale());
            applied(
                DecimalOperation::RoundingQuotient {
                    precision: ty.precision(),
                    raise: [left, right],
                },
                ty,
                vec![operand(0)?, operand(1)?, operand(2)?],
            )
        }
        DecimalStep::ToDecimal | DecimalStep::ToFloat64 | DecimalStep::ToFloat32 => {
            Err(Untranslated::Real)
        }
        DecimalStep::Compare(op) => {
            let relation = Relation::of(op).ok_or_else(|| unread("compares by no relation"))?;
            super::static_terms::compare(relation, operand(0)?, operand(1)?, reading)
        }
        DecimalStep::Same { equal } => {
            let relation = if equal {
                Relation::Equal
            } else {
                Relation::NotEqual
            };
            super::static_terms::compare(relation, operand(0)?, operand(1)?, reading)
        }
    }
}

/// The type of a number, of a quantity its base and of a value that may be
/// absent the type it is where it is present.
fn numeric(ty: InferredType) -> InferredType {
    ty.strip_quantity().unwrap_optional().strip_quantity()
}

/// `value`, a number of `raise` fewer fraction digits than `ty`, as a value of
/// `ty`: a literal the coefficient it is there, where the type holds it, and any
/// other value the store that answers `overflow` where the type does not.
fn stored(ty: DecimalType, raise: u8, value: Computation) -> Computation {
    let literal = match value {
        Computation::Coefficient(coefficient, _) | Computation::Integer(coefficient) => coefficient
            .checked_mul(10i128.pow(u32::from(raise)))
            .filter(|raised| raised.unsigned_abs() <= ty.largest_coefficient()),
        _ => None,
    };
    match literal {
        Some(raised) => Computation::Coefficient(raised, ty),
        None => Computation::Decimal {
            operation: DecimalOperation::Store {
                precision: ty.precision(),
                raise,
            },
            ty,
            operands: vec![value],
        },
    }
}

/// `value`, a number of the kind `kind` where it has one and of the type `ty`
/// Snowcat writes, as a value of the place of `place`: itself where the place
/// holds every value of its type as the coefficient it is, and otherwise stored
/// there. None where it is no number, or has more fraction digits than the place,
/// which no store rounds away.
pub(super) fn fitted(
    place: DecimalType,
    value: &Computation,
    kind: Option<&Held>,
    ty: &str,
) -> Option<Computation> {
    if ty != "Int" {
        return None;
    }
    match kind {
        Some(Held::Decimal(from)) => {
            let raise = place.scale().checked_sub(from.scale())?;
            Some(if raise == 0 && from.precision() <= place.precision() {
                value.clone()
            } else {
                stored(place, raise, value.clone())
            })
        }
        Some(Held::Integer(_)) | None => Some(stored(place, place.scale(), value.clone())),
        Some(_) => None,
    }
}

/// How a comparison of a value of the kind `left` with one of `right` raises the
/// two to one scale, where one of them is a decimal: an integer is a decimal of no
/// fraction digits (docs/adr/0162, D3). None where neither is.
pub(super) fn meeting(left: Option<&Held>, right: Option<&Held>) -> Option<[u8; 2]> {
    let scale = |held: Option<&Held>| match held {
        Some(Held::Decimal(ty)) => Some(ty.scale()),
        _ => None,
    };
    match (scale(left), scale(right)) {
        (None, None) => None,
        (left, right) => Some(aligned(left.unwrap_or(0), right.unwrap_or(0))),
    }
}
