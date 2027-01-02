// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An expression of a view (`SCE_FORGE.md` section 3.4), as the build typed it
//! and proved it total (docs/adr/0133), and its value over one row.
//!
//! The build hands each expression of a plan as this tree beside its text, so
//! the evaluator reads no text and types nothing: a literal is a value of its
//! type, an enum's variant its declared number, and a shift and a ring
//! operation carry the width of their type; `max` and `min` need none, since
//! their value is one of their operands. A name is a path over the row in
//! scope: an alias's `key` and `row` and a record's fields through them
//! before a projection, a column after it; a name of an absent value, the
//! right side of a left join that met no row, is absent.
//!
//! Every comparison of a view's expressions is D2's (docs/adr/0151): `===` is
//! equality under it, as a join's and a group's equality is, and `<` and the
//! others order by it, a floating number by totalOrder and a decimal by the
//! number it denotes. An integer met by a floating number is read as a number
//! of that format first.
//!
//! An operation of decimals is docs/adr/0162's: a sum, a difference and a
//! product are exact, a rounding is one the tree names with its mode, and the
//! tree says each place a decimal or an integer becomes a decimal of another
//! type ([`Expr::Decimal`]), so nothing here decides a scale.

use std::collections::BTreeMap;

use core::cmp::Ordering;
use sce_portable_bytes::decimal::{binary as radix, exact, Binary as _, Rounding};
use serde::{Deserialize, Serialize};

use crate::value::{compare, Value};

/// The names in scope at one row, each with its value.
pub type Env = BTreeMap<String, Value>;

/// Why an expression has no value: none the build proved total fails, so this
/// names a plan the build did not make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExprError(pub String);

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "expr", rename_all = "kebab-case")]
pub enum Expr {
    Literal {
        value: Value,
    },
    /// A name of the row, `t.row.project` as `["t", "row", "project"]`.
    Name {
        path: Vec<String>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Conditional {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternate: Box<Expr>,
    },
    /// A shift of an integer of `bits` bits, signed or not (`SCE_FORGE.md`
    /// section 3.4.1, "The width of a shift").
    Shift {
        op: ShiftOp,
        signed: bool,
        bits: u8,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A number of the floating format of `bits` bits: the integer or the
    /// floating number of the other format `operand` is, read as one, as a
    /// value stored in a floating place is; or the nearest to the decimal it
    /// is, a tie to the even one (docs/adr/0162, D7).
    Float {
        bits: u8,
        operand: Box<Expr>,
    },
    /// The decimal or the integer `operand` is, as the decimal of
    /// `precision` digits, `scale` of them after the point, that is the same
    /// number (docs/adr/0162, D5 and D7); an absent value stays absent.
    Decimal {
        precision: u8,
        scale: u8,
        operand: Box<Expr>,
    },
    /// The integer the decimal `operand`, of no fraction digits, is
    /// (docs/adr/0162, D7); an absent value stays absent.
    Integer {
        operand: Box<Expr>,
    },
    /// A decimal of `precision` digits, `scale` of them after the point, by an
    /// operation rounded once in the mode whose number `mode` is
    /// (docs/adr/0162, D4 and D7).
    Round {
        op: RoundOp,
        precision: u8,
        scale: u8,
        mode: Box<Expr>,
        left: Box<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        right: Option<Box<Expr>>,
    },
    /// A ring operation an author names with its rule (docs/adr/0063): the
    /// exact result wrapped or saturated into an integer of `bits` bits.
    Ring {
        op: RingOp,
        saturating: bool,
        signed: bool,
        bits: u8,
        left: Box<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        right: Option<Box<Expr>>,
    },
    /// The greater or the lesser of two integers of one type (`SCE_FORGE.md`
    /// section 3.4.2), which is always one of them.
    Lattice {
        op: LatticeOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    /// `x ?? d`: `x` where it is present, `d` where it is absent.
    Coalesce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShiftOp {
    Shl,
    Shr,
    UShr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RingOp {
    Add,
    Sub,
    Mul,
    Neg,
}

/// An operation whose result is rounded to a scale (docs/adr/0162, D4 and D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoundOp {
    /// `quantize(x, t, mode)`: the decimal itself.
    Quantize,
    /// `roundingMul(a, b, t, mode)`: the product of two.
    Product,
    /// `roundingDiv(a, b, t, mode)`: the quotient of two.
    Quotient,
    /// `toDecimal(f, t, mode)`: a floating number.
    OfFloat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LatticeOp {
    Max,
    Min,
}

impl Expr {
    /// The expression that reads the name `path`, dotted.
    pub fn name(path: &str) -> Self {
        Self::Name {
            path: path.split('.').map(str::to_string).collect(),
        }
    }

    /// Its value over the row `env`.
    pub fn eval(&self, env: &Env) -> Result<Value, ExprError> {
        match self {
            Self::Literal { value } => Ok(value.clone()),
            Self::Name { path } => {
                let (first, rest) = path
                    .split_first()
                    .ok_or_else(|| ExprError("an empty name".into()))?;
                let mut value = env
                    .get(first)
                    .cloned()
                    .ok_or_else(|| ExprError(format!("no name {first} is in scope")))?;
                for part in rest {
                    value = value.field(part);
                }
                Ok(value)
            }
            Self::Unary { op, operand } => unary(*op, operand.eval(env)?),
            Self::Binary { op, left, right } => match op {
                BinaryOp::And => {
                    if truth(&left.eval(env)?)? {
                        Ok(Value::Bool(truth(&right.eval(env)?)?))
                    } else {
                        Ok(Value::Bool(false))
                    }
                }
                BinaryOp::Or => {
                    if truth(&left.eval(env)?)? {
                        Ok(Value::Bool(true))
                    } else {
                        Ok(Value::Bool(truth(&right.eval(env)?)?))
                    }
                }
                BinaryOp::Coalesce => {
                    let held = left.eval(env)?;
                    if held.is_present() {
                        Ok(held)
                    } else {
                        right.eval(env)
                    }
                }
                _ => binary(*op, left.eval(env)?, right.eval(env)?),
            },
            Self::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                if truth(&condition.eval(env)?)? {
                    consequent.eval(env)
                } else {
                    alternate.eval(env)
                }
            }
            Self::Shift {
                op,
                signed,
                bits,
                left,
                right,
            } => {
                let value = integer(&left.eval(env)?)?;
                let count = integer(&right.eval(env)?)?;
                shift(*op, *signed, *bits, value, count).map(Value::Int)
            }
            Self::Float { bits, operand } => float(*bits, operand.eval(env)?),
            Self::Decimal {
                precision,
                scale,
                operand,
            } => decimal(*precision, *scale, operand.eval(env)?),
            Self::Integer { operand } => match operand.eval(env)? {
                Value::Absent => Ok(Value::Absent),
                Value::Decimal {
                    coefficient,
                    scale: 0,
                } => Ok(Value::Int(coefficient)),
                other => Err(ExprError(format!(
                    "{other:?} is no decimal of no fraction digits"
                ))),
            },
            Self::Round {
                op,
                precision,
                scale,
                mode,
                left,
                right,
            } => {
                let mode = rounding(&mode.eval(env)?)?;
                let left = left.eval(env)?;
                let right = match right {
                    Some(right) => Some(right.eval(env)?),
                    None => None,
                };
                round(*op, *precision, *scale, mode, &left, right.as_ref())
            }
            Self::Ring {
                op,
                saturating,
                signed,
                bits,
                left,
                right,
            } => {
                let a = integer(&left.eval(env)?)?;
                let b = match right {
                    Some(right) => integer(&right.eval(env)?)?,
                    None => 0,
                };
                Ok(Value::Int(ring(*op, *saturating, *signed, *bits, a, b)))
            }
            Self::Lattice { op, left, right } => {
                let a = integer(&left.eval(env)?)?;
                let b = integer(&right.eval(env)?)?;
                Ok(Value::Int(match op {
                    LatticeOp::Max => a.max(b),
                    LatticeOp::Min => a.min(b),
                }))
            }
        }
    }
}

/// A truth's value, or why the value is none.
pub fn truth(value: &Value) -> Result<bool, ExprError> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(ExprError(format!("{other:?} is no truth"))),
    }
}

fn integer(value: &Value) -> Result<i128, ExprError> {
    match value {
        Value::Int(n) => Ok(*n),
        other => Err(ExprError(format!("{other:?} is no integer"))),
    }
}

/// `value` as a number of the floating format of `bits` bits.
fn float(bits: u8, value: Value) -> Result<Value, ExprError> {
    Ok(match (bits, value) {
        (_, Value::Absent) => Value::Absent,
        (32, Value::Int(n)) => Value::f32(n as f32),
        (32, Value::F64(x)) => Value::f32(f64::from_bits(x) as f32),
        (32, Value::F32(x)) => Value::F32(x),
        (_, Value::Int(n)) => Value::f64(n as f64),
        (_, Value::F32(x)) => Value::f64(f64::from(f32::from_bits(x))),
        (_, Value::F64(x)) => Value::F64(x),
        (32, Value::Decimal { coefficient, scale }) => {
            Value::f32(radix::to_f32(coefficient, scale))
        }
        (_, Value::Decimal { coefficient, scale }) => Value::f64(radix::to_f64(coefficient, scale)),
        (_, other) => return Err(ExprError(format!("{other:?} is no number"))),
    })
}

/// The decimal of coefficient `found` at `scale`, or why an operation the
/// build proved failed.
fn held(found: Result<i128, exact::Failure>, scale: u8) -> Result<Value, ExprError> {
    found
        .map(|coefficient| Value::Decimal { coefficient, scale })
        .map_err(|failure| ExprError(format!("an operation of decimals fails: {failure:?}")))
}

/// The coefficient and the scale of the decimal `value` is.
fn coefficient(value: &Value) -> Result<(i128, u8), ExprError> {
    match value {
        Value::Decimal { coefficient, scale } => Ok((*coefficient, *scale)),
        other => Err(ExprError(format!("{other:?} is no decimal"))),
    }
}

/// `value`, a decimal or an integer, as the decimal of `precision` digits at
/// `scale` that is the same number.
fn decimal(precision: u8, scale: u8, value: Value) -> Result<Value, ExprError> {
    let (coefficient, of) = match value {
        Value::Absent => return Ok(Value::Absent),
        Value::Int(n) if n.unsigned_abs() < exact::ten_to(38) => (n, 0),
        Value::Decimal { coefficient, scale } => (coefficient, scale),
        other => {
            return Err(ExprError(format!("{other:?} is no decimal")));
        }
    };
    if of > scale {
        return Err(ExprError(format!(
            "a decimal of {of} fraction digits is none of {scale} without a rounding"
        )));
    }
    // At a scale no smaller, `quantize` rounds nothing and reads no mode.
    held(
        exact::quantize(
            coefficient,
            u32::from(of),
            u32::from(scale),
            Rounding::TiesToEven,
            u32::from(precision),
        ),
        scale,
    )
}

/// The mode whose number in the standard library's enum `value` is.
fn rounding(value: &Value) -> Result<Rounding, ExprError> {
    u8::try_from(integer(value)?)
        .ok()
        .and_then(Rounding::from_carrier)
        .ok_or_else(|| ExprError(format!("{value:?} is no rounding mode")))
}

/// The result of `op`, rounded once by `mode` to `scale`.
fn round(
    op: RoundOp,
    precision: u8,
    scale: u8,
    mode: Rounding,
    left: &Value,
    right: Option<&Value>,
) -> Result<Value, ExprError> {
    let (t, most) = (u32::from(scale), u32::from(precision));
    let right = || {
        right
            .ok_or_else(|| ExprError(format!("{op:?} has one operand")))
            .and_then(coefficient)
    };
    let found = match op {
        RoundOp::Quantize => {
            let (x, s) = coefficient(left)?;
            exact::quantize(x, u32::from(s), t, mode, most)
        }
        RoundOp::Product => {
            let ((a, sa), (b, sb)) = (coefficient(left)?, right()?);
            exact::rounding_product(a, u32::from(sa), b, u32::from(sb), t, mode, most)
        }
        RoundOp::Quotient => {
            let ((a, sa), (b, sb)) = (coefficient(left)?, right()?);
            exact::rounding_quotient(a, u32::from(sa), b, u32::from(sb), t, mode, most)
        }
        RoundOp::OfFloat => {
            let parts = match left {
                Value::F32(bits) => f32::from_bits(*bits).parts(),
                Value::F64(bits) => f64::from_bits(*bits).parts(),
                other => return Err(ExprError(format!("{other:?} is no floating number"))),
            };
            let (negative, significand, exponent) =
                parts.ok_or_else(|| ExprError(format!("{left:?} is no finite number")))?;
            exact::from_binary(negative, significand, exponent, t, mode, most)
        }
    };
    held(found, scale)
}

fn overflow(what: &str) -> ExprError {
    ExprError(format!(
        "the integer operation {what} leaves every integer the language has"
    ))
}

fn unary(op: UnaryOp, value: Value) -> Result<Value, ExprError> {
    match (op, value) {
        (UnaryOp::Pos, value) => Ok(value),
        (UnaryOp::Not, value) => Ok(Value::Bool(!truth(&value)?)),
        (UnaryOp::Neg, Value::Int(n)) => {
            n.checked_neg().map(Value::Int).ok_or_else(|| overflow("-"))
        }
        (UnaryOp::Neg, Value::F32(bits)) => Ok(Value::f32(-f32::from_bits(bits))),
        (UnaryOp::Neg, Value::F64(bits)) => Ok(Value::f64(-f64::from_bits(bits))),
        (UnaryOp::Neg, Value::Decimal { coefficient, scale }) => Ok(Value::Decimal {
            coefficient: -coefficient,
            scale,
        }),
        (UnaryOp::BitNot, Value::Int(n)) => Ok(Value::Int(!n)),
        (op, value) => Err(ExprError(format!("{op:?} of {value:?}"))),
    }
}

/// Two numbers brought to one kind: an integer met by a floating number is
/// read as a number of its format.
fn numbers(left: Value, right: Value) -> (Value, Value) {
    match (left, right) {
        (Value::Int(a), Value::F64(b)) => (Value::f64(a as f64), Value::F64(b)),
        (Value::F64(a), Value::Int(b)) => (Value::F64(a), Value::f64(b as f64)),
        (Value::Int(a), Value::F32(b)) => (Value::f32(a as f32), Value::F32(b)),
        (Value::F32(a), Value::Int(b)) => (Value::F32(a), Value::f32(b as f32)),
        (Value::F32(a), Value::F64(b)) => (Value::f64(f64::from(f32::from_bits(a))), Value::F64(b)),
        (Value::F64(a), Value::F32(b)) => (Value::F64(a), Value::f64(f64::from(f32::from_bits(b)))),
        pair => pair,
    }
}

fn binary(op: BinaryOp, left: Value, right: Value) -> Result<Value, ExprError> {
    let (left, right) = numbers(left, right);
    let ordered = |test: fn(Ordering) -> bool| Ok(Value::Bool(test(compare(&left, &right))));
    match op {
        BinaryOp::Eq => return ordered(|o| o == Ordering::Equal),
        BinaryOp::Ne => return ordered(|o| o != Ordering::Equal),
        BinaryOp::Lt => return ordered(|o| o == Ordering::Less),
        BinaryOp::Gt => return ordered(|o| o == Ordering::Greater),
        BinaryOp::Le => return ordered(|o| o != Ordering::Greater),
        BinaryOp::Ge => return ordered(|o| o != Ordering::Less),
        _ => {}
    }
    match (&left, &right) {
        (Value::Int(a), Value::Int(b)) => {
            let (a, b) = (*a, *b);
            let n = match op {
                BinaryOp::Add => a.checked_add(b).ok_or_else(|| overflow("+"))?,
                BinaryOp::Sub => a.checked_sub(b).ok_or_else(|| overflow("-"))?,
                BinaryOp::Mul => a.checked_mul(b).ok_or_else(|| overflow("*"))?,
                // A quotient truncated toward zero, and the remainder of it
                // (`SCE_FORGE.md` section 3.4.1).
                BinaryOp::Div => a.checked_div(b).ok_or_else(|| overflow("/"))?,
                BinaryOp::Rem => a.checked_rem(b).ok_or_else(|| overflow("%"))?,
                BinaryOp::BitAnd => a & b,
                BinaryOp::BitOr => a | b,
                BinaryOp::BitXor => a ^ b,
                _ => return Err(ExprError(format!("{op:?} of two integers"))),
            };
            Ok(Value::Int(n))
        }
        (Value::F64(a), Value::F64(b)) => {
            let (a, b) = (f64::from_bits(*a), f64::from_bits(*b));
            Ok(Value::f64(match op {
                BinaryOp::Add => a + b,
                BinaryOp::Sub => a - b,
                BinaryOp::Mul => a * b,
                BinaryOp::Div => a / b,
                BinaryOp::Rem => a % b,
                _ => return Err(ExprError(format!("{op:?} of two float64s"))),
            }))
        }
        (Value::F32(a), Value::F32(b)) => {
            let (a, b) = (f32::from_bits(*a), f32::from_bits(*b));
            Ok(Value::f32(match op {
                BinaryOp::Add => a + b,
                BinaryOp::Sub => a - b,
                BinaryOp::Mul => a * b,
                BinaryOp::Div => a / b,
                BinaryOp::Rem => a % b,
                _ => return Err(ExprError(format!("{op:?} of two float32s"))),
            }))
        }
        // Exact, at the scale of the result, which the build proved of at most
        // 38 digits (docs/adr/0162, D3).
        (
            Value::Decimal {
                coefficient: a,
                scale: sa,
            },
            Value::Decimal {
                coefficient: b,
                scale: sb,
            },
        ) => {
            let (wide_a, wide_b) = (u32::from(*sa), u32::from(*sb));
            match op {
                BinaryOp::Add => held(exact::sum(*a, wide_a, *b, wide_b, 38), *sa.max(sb)),
                BinaryOp::Sub => held(exact::difference(*a, wide_a, *b, wide_b, 38), *sa.max(sb)),
                BinaryOp::Mul if wide_a + wide_b <= 38 => held(exact::product(*a, *b, 38), sa + sb),
                _ => Err(ExprError(format!("{op:?} of two decimals"))),
            }
        }
        (Value::Text(a), Value::Text(b)) if op == BinaryOp::Add => {
            Ok(Value::Text(format!("{a}{b}")))
        }
        _ => Err(ExprError(format!("{op:?} of {left:?} and {right:?}"))),
    }
}

/// The integers of `bits` bits, signed or not.
fn range(signed: bool, bits: u8) -> (i128, i128) {
    let bits = u32::from(bits.min(64));
    if signed {
        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
    } else {
        (0, (1i128 << bits) - 1)
    }
}

/// `n` wrapped into the integers of `bits` bits: the one congruent to it
/// modulo 2^bits.
fn wrapped(n: i128, signed: bool, bits: u8) -> i128 {
    let bits = u32::from(bits.min(64));
    let modulus = 1i128 << bits;
    let low = n.rem_euclid(modulus);
    if signed && low >= modulus / 2 {
        low - modulus
    } else {
        low
    }
}

fn shift(op: ShiftOp, signed: bool, bits: u8, value: i128, count: i128) -> Result<i128, ExprError> {
    if count < 0 {
        return Err(ExprError(format!("a shift by {count}")));
    }
    let width = i128::from(bits.min(64));
    Ok(match op {
        ShiftOp::Shl => {
            if count >= width {
                0
            } else {
                wrapped(wrapped(value, false, bits) << count, signed, bits)
            }
        }
        ShiftOp::Shr => value >> count.min(127),
        ShiftOp::UShr => {
            let pattern = wrapped(value, false, bits);
            let moved = if count >= width { 0 } else { pattern >> count };
            wrapped(moved, signed, bits)
        }
    })
}

fn ring(op: RingOp, saturating: bool, signed: bool, bits: u8, a: i128, b: i128) -> i128 {
    let exact = match op {
        RingOp::Add => a.checked_add(b),
        RingOp::Sub => a.checked_sub(b),
        RingOp::Mul => a.checked_mul(b),
        RingOp::Neg => a.checked_neg(),
    };
    let (low, high) = range(signed, bits);
    match (exact, saturating) {
        (Some(e), true) => e.clamp(low, high),
        (Some(e), false) => wrapped(e, signed, bits),
        // Past 128 bits only a product of two of the widest integers goes:
        // its sign is its operands', and its residue the wrapped product's.
        (None, true) => {
            if (a < 0) == (b < 0) {
                high
            } else {
                low
            }
        }
        (None, false) => {
            let wide = match op {
                RingOp::Mul => a.wrapping_mul(b),
                RingOp::Add => a.wrapping_add(b),
                RingOp::Sub => a.wrapping_sub(b),
                RingOp::Neg => a.wrapping_neg(),
            };
            wrapped(wide, signed, bits)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(value: Value) -> Box<Expr> {
        Box::new(Expr::Literal { value })
    }

    #[test]
    fn a_name_reads_through_a_record_and_an_absent_alias_is_absent() {
        let mut env = Env::new();
        env.insert(
            "t".into(),
            Value::Record(vec![(
                "row".into(),
                Value::Record(vec![("due".into(), Value::Int(7))]),
            )]),
        );
        env.insert("a".into(), Value::Absent);
        assert_eq!(Expr::name("t.row.due").eval(&env), Ok(Value::Int(7)));
        assert_eq!(Expr::name("a.row.name").eval(&env), Ok(Value::Absent));
    }

    #[test]
    fn integer_division_truncates_and_a_comparison_is_d2s() {
        let env = Env::new();
        let div = Expr::Binary {
            op: BinaryOp::Div,
            left: lit(Value::Int(-7)),
            right: lit(Value::Int(2)),
        };
        assert_eq!(div.eval(&env), Ok(Value::Int(-3)));
        let lt = Expr::Binary {
            op: BinaryOp::Lt,
            left: lit(Value::f64(-0.0)),
            right: lit(Value::f64(0.0)),
        };
        assert_eq!(lt.eval(&env), Ok(Value::Bool(true)));
    }

    fn cents(coefficient: i128) -> Value {
        Value::Decimal {
            coefficient,
            scale: 2,
        }
    }

    /// docs/adr/0162, D2 and D3: an exact operation is at the scale its result
    /// has, a comparison is of the numbers, and a sum past 38 digits fails.
    #[test]
    fn an_exact_operation_of_decimals_is_at_the_scale_of_its_result() {
        let env = Env::new();
        let tenth = Value::Decimal {
            coefficient: 3,
            scale: 1,
        };
        let of = |op, left: Value, right: Value| {
            Expr::Binary {
                op,
                left: lit(left),
                right: lit(right),
            }
            .eval(&env)
        };
        let at = |coefficient, scale| Value::Decimal { coefficient, scale };
        // Each result's scale beside its number, which a comparison drops.
        let form = |value: Result<Value, ExprError>| value.map(|value| value.cbor());
        for (op, expected) in [
            (BinaryOp::Add, at(280, 2)),
            (BinaryOp::Sub, at(220, 2)),
            (BinaryOp::Mul, at(750, 3)),
        ] {
            assert_eq!(
                form(of(op, cents(250), tenth.clone())),
                Ok(expected.cbor()),
                "{op:?}"
            );
        }
        assert_eq!(
            of(BinaryOp::Eq, cents(30), tenth.clone()),
            Ok(Value::Bool(true))
        );
        assert_eq!(of(BinaryOp::Lt, cents(29), tenth), Ok(Value::Bool(true)));
        let negated = Expr::Unary {
            op: UnaryOp::Neg,
            operand: lit(cents(250)),
        };
        assert_eq!(negated.eval(&env), Ok(cents(-250)));
        let most = at(10i128.pow(38) - 1, 0);
        assert!(of(BinaryOp::Add, most.clone(), most).is_err());
        assert!(of(BinaryOp::Div, cents(1), cents(1)).is_err());
    }

    /// docs/adr/0162, D5 and D7: a value is brought to another type only as the
    /// same number, and to a floating one as the nearest.
    #[test]
    fn a_decimal_is_brought_to_a_type_as_the_same_number() {
        let env = Env::new();
        let to = |precision, scale, value| {
            Expr::Decimal {
                precision,
                scale,
                operand: lit(value),
            }
            .eval(&env)
            .map(|value| value.cbor())
        };
        let at = |coefficient, scale| Ok(Value::Decimal { coefficient, scale }.cbor());
        assert_eq!(to(9, 4, cents(250)), at(25_000, 4));
        assert_eq!(to(5, 2, Value::Int(7)), at(700, 2));
        assert_eq!(to(5, 2, Value::Absent), Ok(Value::Absent.cbor()));
        assert!(to(9, 1, cents(250)).is_err());
        assert!(to(3, 2, Value::Int(10)).is_err());
        let whole = Expr::Integer {
            operand: lit(Value::Decimal {
                coefficient: -7,
                scale: 0,
            }),
        };
        assert_eq!(whole.eval(&env), Ok(Value::Int(-7)));
        for (bits, expected) in [(64, Value::f64(0.1)), (32, Value::f32(0.1))] {
            let real = Expr::Float {
                bits,
                operand: lit(cents(10)),
            };
            assert_eq!(real.eval(&env), Ok(expected));
        }
    }

    /// docs/adr/0162, D4: each rounding is made once, in the mode whose number
    /// the tree gives.
    #[test]
    fn a_rounding_is_made_once_in_the_mode_it_names() {
        let env = Env::new();
        let round = |op, mode: Rounding, left: Value, right: Option<Value>| {
            Expr::Round {
                op,
                precision: 9,
                scale: 1,
                mode: lit(Value::Int(i128::from(mode.carrier()))),
                left: lit(left),
                right: right.map(lit),
            }
            .eval(&env)
        };
        let tenths = |coefficient| {
            Ok(Value::Decimal {
                coefficient,
                scale: 1,
            })
        };
        let even = Rounding::TiesToEven;
        assert_eq!(round(RoundOp::Quantize, even, cents(25), None), tenths(2));
        assert_eq!(
            round(RoundOp::Quantize, Rounding::TiesToAway, cents(25), None),
            tenths(3)
        );
        // 0.50 * 0.50 is 0.25, rounded once.
        assert_eq!(
            round(RoundOp::Product, even, cents(50), Some(cents(50))),
            tenths(2)
        );
        assert_eq!(
            round(
                RoundOp::Quotient,
                Rounding::TowardPositive,
                cents(100),
                Some(cents(300))
            ),
            tenths(4)
        );
        assert!(round(RoundOp::Quotient, even, cents(100), Some(cents(0))).is_err());
        // The binary number 0.25, a tie, and a NaN, which is no decimal.
        assert_eq!(
            round(RoundOp::OfFloat, even, Value::f64(0.25), None),
            tenths(2)
        );
        assert_eq!(
            round(RoundOp::OfFloat, even, Value::f32(0.25), None),
            tenths(2)
        );
        assert!(round(RoundOp::OfFloat, even, Value::f64(f64::NAN), None).is_err());
        assert!(round(RoundOp::Product, even, cents(1), None).is_err());
    }

    #[test]
    fn a_ring_operation_wraps_or_saturates_into_its_width() {
        assert_eq!(ring(RingOp::Add, false, false, 8, 250, 10), 4);
        assert_eq!(ring(RingOp::Add, true, false, 8, 250, 10), 255);
        assert_eq!(ring(RingOp::Sub, false, true, 8, -128, 1), 127);
        assert_eq!(
            ring(
                RingOp::Mul,
                true,
                false,
                64,
                u64::MAX as i128,
                u64::MAX as i128
            ),
            u64::MAX as i128
        );
        assert_eq!(shift(ShiftOp::Shl, false, 8, 0x81, 1), Ok(2));
        assert_eq!(shift(ShiftOp::UShr, true, 8, -1, 4), Ok(15));
    }

    #[test]
    fn a_lattice_operation_is_the_greater_or_the_lesser_operand() {
        let env = Env::new();
        let of = |op| Expr::Lattice {
            op,
            left: lit(Value::Int(-3)),
            right: lit(Value::Int(7)),
        };
        assert_eq!(of(LatticeOp::Max).eval(&env), Ok(Value::Int(7)));
        assert_eq!(of(LatticeOp::Min).eval(&env), Ok(Value::Int(-3)));
        // Its form in a plan is tagged as every other node is.
        let named = Expr::Lattice {
            op: LatticeOp::Min,
            left: Box::new(Expr::name("a")),
            right: Box::new(Expr::name("b")),
        };
        let form = serde_json::to_value(&named).expect("serialises");
        assert_eq!(form["expr"], "lattice");
        assert_eq!(form["op"], "min");
        let back: Expr = serde_json::from_value(form).expect("reads back");
        assert_eq!(back, named);
    }
}
