// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operations a view's expressions are printed as (`SCE_FORGE.md` section
//! 3.4), over atoms: the build typed each expression and proved it total
//! (docs/adr/0133), and prints it as calls of these, so the meaning of each
//! operation is written once here and held to the reference evaluator's
//! (`sce-view-reference`) by the conformance kit.
//!
//! Every comparison is D2's (docs/adr/0151): `===` is equality under it, as a
//! join's and a group's equality is, and `<` and the others order by it, a
//! floating number by totalOrder and a decimal by the number it denotes. An
//! integer met by a floating number is read as a number of that format first; a
//! value becomes a decimal of another type only where the build prints it
//! ([`decimal`], docs/adr/0162, D5). `&&`, `||`, `??` and `?:` are printed
//! as the control flow they are, so an operand they do not reach is not
//! evaluated.

use core::cmp::Ordering;

use sce_portable_bytes::decimal::{binary as radix, exact, Binary as _, Rounding};

use super::atom::{compare, unproven, Atom};

/// An operation of two numbers, or of two integers' bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arith {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
}

/// A comparison, by D2's one comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

/// A shift of an integer of a width (`SCE_FORGE.md` section 3.4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    Shl,
    Shr,
    UShr,
}

/// A ring operation an author names with its rule (docs/adr/0063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    Add,
    Sub,
    Mul,
    Neg,
}

/// An operation whose result is rounded once to a scale (docs/adr/0162, D4 and
/// D7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Round {
    /// `quantize(x, t, mode)`.
    Quantize,
    /// `roundingMul(a, b, t, mode)`.
    Product,
    /// `roundingDiv(a, b, t, mode)`.
    Quotient,
    /// `toDecimal(f, t, mode)`.
    OfFloat,
}

/// Whether `atom` is `true`, where the build proved it a truth.
#[track_caller]
pub fn truth(atom: &Atom) -> bool {
    atom.as_truth()
}

/// `!a`.
#[track_caller]
pub fn not(a: Atom) -> Atom {
    Atom::Truth(!a.as_truth())
}

/// `-a`.
#[track_caller]
pub fn negate(a: Atom) -> Atom {
    match a {
        Atom::Integer(n) => Atom::Integer(
            n.checked_neg()
                .unwrap_or_else(|| unproven("a negation within the integers")),
        ),
        Atom::Float32(bits) => Atom::float32(-f32::from_bits(bits)),
        Atom::Float64(bits) => Atom::float64(-f64::from_bits(bits)),
        Atom::Decimal { coefficient, scale } => Atom::Decimal {
            coefficient: -coefficient,
            scale,
        },
        _ => unproven("a number"),
    }
}

/// `~a`.
#[track_caller]
pub fn bit_not(a: Atom) -> Atom {
    match a {
        Atom::Integer(n) => Atom::Integer(!n),
        _ => unproven("an integer"),
    }
}

/// Two numbers brought to one kind: an integer met by a floating number is
/// read as a number of its format, a `float32` met by a `float64` as a
/// `float64`.
fn numbers(left: Atom, right: Atom) -> (Atom, Atom) {
    match (left, right) {
        (Atom::Integer(a), Atom::Float64(b)) => (Atom::float64(a as f64), Atom::Float64(b)),
        (Atom::Float64(a), Atom::Integer(b)) => (Atom::Float64(a), Atom::float64(b as f64)),
        (Atom::Integer(a), Atom::Float32(b)) => (Atom::float32(a as f32), Atom::Float32(b)),
        (Atom::Float32(a), Atom::Integer(b)) => (Atom::Float32(a), Atom::float32(b as f32)),
        (Atom::Float32(a), Atom::Float64(b)) => (
            Atom::float64(f64::from(f32::from_bits(a))),
            Atom::Float64(b),
        ),
        (Atom::Float64(a), Atom::Float32(b)) => (
            Atom::Float64(a),
            Atom::float64(f64::from(f32::from_bits(b))),
        ),
        pair => pair,
    }
}

/// `a op b` for a comparison, by D2's one comparison.
pub fn compared(op: Comparison, a: Atom, b: Atom) -> Atom {
    let (a, b) = numbers(a, b);
    let order = compare(&a, &b);
    Atom::Truth(match op {
        Comparison::Eq => order == Ordering::Equal,
        Comparison::Ne => order != Ordering::Equal,
        Comparison::Lt => order == Ordering::Less,
        Comparison::Gt => order == Ordering::Greater,
        Comparison::Le => order != Ordering::Greater,
        Comparison::Ge => order != Ordering::Less,
    })
}

/// `a op b` for an operation of numbers, of integers' bits, or `+` of two
/// texts. An integer operation is exact, and the build proved its result an
/// integer of the language; a quotient is truncated toward zero, and the
/// remainder is of it (`SCE_FORGE.md` section 3.4.1). A sum, a difference and a
/// product of decimals are exact, at the larger of their scales and at the sum of
/// them, and the build proved each of at most 38 digits (docs/adr/0162, D3).
#[track_caller]
pub fn arith(op: Arith, a: Atom, b: Atom) -> Atom {
    match numbers(a, b) {
        (Atom::Integer(a), Atom::Integer(b)) => {
            let exact = match op {
                Arith::Add => a.checked_add(b),
                Arith::Sub => a.checked_sub(b),
                Arith::Mul => a.checked_mul(b),
                Arith::Div => a.checked_div(b),
                Arith::Rem => a.checked_rem(b),
                Arith::BitAnd => Some(a & b),
                Arith::BitOr => Some(a | b),
                Arith::BitXor => Some(a ^ b),
            };
            Atom::Integer(exact.unwrap_or_else(|| unproven("an integer operation of a result")))
        }
        (Atom::Float64(a), Atom::Float64(b)) => {
            let (a, b) = (f64::from_bits(a), f64::from_bits(b));
            Atom::float64(match op {
                Arith::Add => a + b,
                Arith::Sub => a - b,
                Arith::Mul => a * b,
                Arith::Div => a / b,
                Arith::Rem => a % b,
                _ => unproven("an operation of two float64s"),
            })
        }
        (Atom::Float32(a), Atom::Float32(b)) => {
            let (a, b) = (f32::from_bits(a), f32::from_bits(b));
            Atom::float32(match op {
                Arith::Add => a + b,
                Arith::Sub => a - b,
                Arith::Mul => a * b,
                Arith::Div => a / b,
                Arith::Rem => a % b,
                _ => unproven("an operation of two float32s"),
            })
        }
        (
            Atom::Decimal {
                coefficient: a,
                scale: sa,
            },
            Atom::Decimal {
                coefficient: b,
                scale: sb,
            },
        ) => {
            let (wide_a, wide_b) = (u32::from(sa), u32::from(sb));
            match op {
                Arith::Add => proved(exact::sum(a, wide_a, b, wide_b, 38), sa.max(sb)),
                Arith::Sub => proved(exact::difference(a, wide_a, b, wide_b, 38), sa.max(sb)),
                Arith::Mul if wide_a + wide_b <= 38 => proved(exact::product(a, b, 38), sa + sb),
                _ => unproven("an operation of two decimals"),
            }
        }
        (Atom::Text(mut a), Atom::Text(b)) if op == Arith::Add => {
            a.push_str(&b);
            Atom::Text(a)
        }
        _ => unproven("an operation of its operands"),
    }
}

/// `a` as a number of the floating format of `bits` bits, as a value stored
/// in a floating place is read, and the nearest to a decimal, a tie to the even
/// one (docs/adr/0162, D7); an absent value stays absent.
#[track_caller]
pub fn float(bits: u8, a: Atom) -> Atom {
    match (bits, a) {
        (_, Atom::Absent) => Atom::Absent,
        (32, Atom::Integer(n)) => Atom::float32(n as f32),
        (32, Atom::Float64(x)) => Atom::float32(f64::from_bits(x) as f32),
        (32, Atom::Float32(x)) => Atom::Float32(x),
        (_, Atom::Integer(n)) => Atom::float64(n as f64),
        (_, Atom::Float32(x)) => Atom::float64(f64::from(f32::from_bits(x))),
        (_, Atom::Float64(x)) => Atom::Float64(x),
        (32, Atom::Decimal { coefficient, scale }) => {
            Atom::float32(radix::to_f32(coefficient, scale))
        }
        (_, Atom::Decimal { coefficient, scale }) => {
            Atom::float64(radix::to_f64(coefficient, scale))
        }
        _ => unproven("a number"),
    }
}

/// The decimal of the coefficient `found` at `scale`, the result of an operation
/// the build proved.
#[track_caller]
fn proved(found: Result<i128, exact::Failure>, scale: u8) -> Atom {
    match found {
        Ok(coefficient) => Atom::Decimal { coefficient, scale },
        Err(_) => unproven("an operation of decimals of a result"),
    }
}

/// The coefficient and the scale of the decimal `a` is.
#[track_caller]
fn coefficient(a: &Atom) -> (i128, u32) {
    match a {
        Atom::Decimal { coefficient, scale } => (*coefficient, u32::from(*scale)),
        _ => unproven("a decimal"),
    }
}

/// `a`, a decimal or an integer, as the decimal of `precision` digits at
/// `scale`, no fewer fraction digits than its own, that is the same number
/// (docs/adr/0162, D5 and D7); an absent value stays absent.
#[track_caller]
pub fn decimal(precision: u8, scale: u8, a: Atom) -> Atom {
    let (coefficient, of) = match a {
        Atom::Absent => return Atom::Absent,
        Atom::Integer(n) if n.unsigned_abs() < exact::ten_to(38) => (n, 0),
        Atom::Decimal { coefficient, scale } => (coefficient, scale),
        _ => unproven("a decimal"),
    };
    if of > scale {
        unproven("a decimal at a scale that holds its fraction")
    }
    // At a scale no smaller, `quantize` rounds nothing and reads no mode.
    proved(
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

/// The integer the decimal `a`, of no fraction digits, is (docs/adr/0162, D7);
/// an absent value stays absent.
#[track_caller]
pub fn integer(a: Atom) -> Atom {
    match a {
        Atom::Absent => Atom::Absent,
        Atom::Decimal {
            coefficient,
            scale: 0,
        } => Atom::Integer(coefficient),
        _ => unproven("a decimal of no fraction digits"),
    }
}

/// The decimal of `precision` digits at `scale` that `op` gives of `a`, and of
/// `b` for a product and a quotient, rounded once in the mode whose number in the
/// standard library's enum `mode` is (docs/adr/0162, D4).
#[track_caller]
pub fn round(op: Round, precision: u8, scale: u8, mode: Atom, a: Atom, b: Option<Atom>) -> Atom {
    let mode = match mode {
        Atom::Integer(n) => u8::try_from(n).ok().and_then(Rounding::from_carrier),
        _ => None,
    }
    .unwrap_or_else(|| unproven("a rounding mode"));
    let (t, most) = (u32::from(scale), u32::from(precision));
    let second = || match &b {
        Some(b) => coefficient(b),
        None => unproven("an operation of two decimals"),
    };
    proved(
        match op {
            Round::Quantize => {
                let (x, s) = coefficient(&a);
                exact::quantize(x, s, t, mode, most)
            }
            Round::Product => {
                let ((a, sa), (b, sb)) = (coefficient(&a), second());
                exact::rounding_product(a, sa, b, sb, t, mode, most)
            }
            Round::Quotient => {
                let ((a, sa), (b, sb)) = (coefficient(&a), second());
                exact::rounding_quotient(a, sa, b, sb, t, mode, most)
            }
            Round::OfFloat => {
                let parts = match a {
                    Atom::Float32(bits) => f32::from_bits(bits).parts(),
                    Atom::Float64(bits) => f64::from_bits(bits).parts(),
                    _ => unproven("a floating number"),
                };
                let (negative, significand, exponent) =
                    parts.unwrap_or_else(|| unproven("a finite number"));
                exact::from_binary(negative, significand, exponent, t, mode, most)
            }
        },
        scale,
    )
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

/// `a op b` for a shift of an integer of `bits` bits, signed or not
/// (`SCE_FORGE.md` section 3.4.1, "The width of a shift"): a left shift by
/// the width or more is zero, an arithmetic right shift keeps the sign, a
/// logical one reads the integer's bits.
#[track_caller]
pub fn shift(op: Shift, signed: bool, bits: u8, a: Atom, b: Atom) -> Atom {
    let (Atom::Integer(value), Atom::Integer(count)) = (a, b) else {
        unproven("a shift of an integer by an integer")
    };
    if count < 0 {
        unproven("a shift by a count of at least zero")
    }
    let width = i128::from(bits.min(64));
    Atom::Integer(match op {
        Shift::Shl => {
            if count >= width {
                0
            } else {
                wrapped(wrapped(value, false, bits) << count, signed, bits)
            }
        }
        Shift::Shr => value >> count.min(127),
        Shift::UShr => {
            let pattern = wrapped(value, false, bits);
            let moved = if count >= width { 0 } else { pattern >> count };
            wrapped(moved, signed, bits)
        }
    })
}

/// `a op b` for a ring operation of integers of `bits` bits (docs/adr/0063):
/// the exact result wrapped or saturated into the width; a negation has no
/// `b`.
#[track_caller]
pub fn ring(op: Ring, saturating: bool, signed: bool, bits: u8, a: Atom, b: Option<Atom>) -> Atom {
    let Atom::Integer(a) = a else {
        unproven("a ring operation of integers")
    };
    let b = match b {
        Some(Atom::Integer(b)) => b,
        None => 0,
        Some(_) => unproven("a ring operation of integers"),
    };
    let exact = match op {
        Ring::Add => a.checked_add(b),
        Ring::Sub => a.checked_sub(b),
        Ring::Mul => a.checked_mul(b),
        Ring::Neg => a.checked_neg(),
    };
    let (low, high) = range(signed, bits);
    Atom::Integer(match (exact, saturating) {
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
                Ring::Mul => a.wrapping_mul(b),
                Ring::Add => a.wrapping_add(b),
                Ring::Sub => a.wrapping_sub(b),
                Ring::Neg => a.wrapping_neg(),
            };
            wrapped(wide, signed, bits)
        }
    })
}

/// The greater (`max`) or the lesser of two integers of one type, which is
/// always one of them (`SCE_FORGE.md` section 3.4.2).
#[track_caller]
pub fn lattice(max: bool, a: Atom, b: Atom) -> Atom {
    match (a, b) {
        (Atom::Integer(a), Atom::Integer(b)) => {
            Atom::Integer(if max { a.max(b) } else { a.min(b) })
        }
        _ => unproven("a lattice operation of integers"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_division_truncates_and_a_comparison_is_d2s() {
        assert_eq!(
            arith(Arith::Div, Atom::Integer(-7), Atom::Integer(2)),
            Atom::Integer(-3)
        );
        assert_eq!(
            compared(Comparison::Lt, Atom::float64(-0.0), Atom::float64(0.0)),
            Atom::Truth(true)
        );
        // An integer met by a floating number is read as one of its format.
        assert_eq!(
            compared(Comparison::Eq, Atom::Integer(2), Atom::float64(2.0)),
            Atom::Truth(true)
        );
        assert_eq!(
            compared(Comparison::Lt, Atom::Absent, Atom::Integer(0)),
            Atom::Truth(true)
        );
    }

    #[test]
    fn a_ring_operation_wraps_or_saturates_into_its_width() {
        let ring8 = |op, saturating, signed, a: i128, b: i128| {
            ring(
                op,
                saturating,
                signed,
                8,
                Atom::Integer(a),
                Some(Atom::Integer(b)),
            )
        };
        assert_eq!(ring8(Ring::Add, false, false, 250, 10), Atom::Integer(4));
        assert_eq!(ring8(Ring::Add, true, false, 250, 10), Atom::Integer(255));
        assert_eq!(ring8(Ring::Sub, false, true, -128, 1), Atom::Integer(127));
        assert_eq!(
            shift(Shift::Shl, false, 8, Atom::Integer(0x81), Atom::Integer(1)),
            Atom::Integer(2)
        );
        assert_eq!(
            shift(Shift::UShr, true, 8, Atom::Integer(-1), Atom::Integer(4)),
            Atom::Integer(15)
        );
    }

    /// The scale a comparison of atoms drops, beside the coefficient.
    fn parts(atom: Atom) -> (i128, u8) {
        match atom {
            Atom::Decimal { coefficient, scale } => (coefficient, scale),
            other => panic!("{other:?} is no decimal"),
        }
    }

    fn cents(coefficient: i128) -> Atom {
        Atom::Decimal {
            coefficient,
            scale: 2,
        }
    }

    /// docs/adr/0162, D2, D3 and D7: each operation of decimals at the scale of
    /// its result, and a value made a decimal of another type the same number.
    #[test]
    fn an_operation_of_decimals_is_exact_at_the_scale_of_its_result() {
        let tenths = Atom::Decimal {
            coefficient: 3,
            scale: 1,
        };
        let of = |op| parts(arith(op, cents(250), tenths.clone()));
        assert_eq!(of(Arith::Add), (280, 2));
        assert_eq!(of(Arith::Sub), (220, 2));
        assert_eq!(of(Arith::Mul), (750, 3));
        assert_eq!(parts(negate(cents(250))), (-250, 2));
        assert_eq!(
            compared(Comparison::Eq, cents(30), tenths.clone()),
            Atom::Truth(true)
        );
        assert_eq!(
            compared(Comparison::Gt, cents(29), tenths),
            Atom::Truth(false)
        );
        assert_eq!(parts(decimal(9, 4, cents(250))), (25_000, 4));
        assert_eq!(parts(decimal(5, 2, Atom::Integer(7))), (700, 2));
        assert_eq!(decimal(5, 2, Atom::Absent), Atom::Absent);
        assert_eq!(integer(decimal(5, 0, Atom::Integer(-7))), Atom::Integer(-7));
        assert_eq!(integer(Atom::Absent), Atom::Absent);
        assert_eq!(float(64, cents(10)), Atom::float64(0.1));
        assert_eq!(float(32, cents(10)), Atom::float32(0.1));
    }

    /// docs/adr/0162, D4: a rounding is made once, in the mode whose number it is
    /// handed.
    #[test]
    fn a_rounding_is_made_once_in_its_mode() {
        let of = |op, mode: i128, a, b| parts(round(op, 9, 1, Atom::Integer(mode), a, b));
        assert_eq!(of(Round::Quantize, 0, cents(25), None), (2, 1));
        assert_eq!(of(Round::Quantize, 1, cents(25), None), (3, 1));
        // 0.50 * 0.50 is 0.25, rounded once.
        assert_eq!(of(Round::Product, 0, cents(50), Some(cents(50))), (2, 1));
        assert_eq!(of(Round::Quotient, 2, cents(100), Some(cents(300))), (4, 1));
        assert_eq!(of(Round::OfFloat, 0, Atom::float64(0.25), None), (2, 1));
        assert_eq!(of(Round::OfFloat, 1, Atom::float32(0.25), None), (3, 1));
    }

    #[test]
    #[should_panic(expected = "a decimal at a scale that holds its fraction was not")]
    fn a_decimal_brought_to_fewer_fraction_digits_is_unreachable() {
        let _ = decimal(9, 1, cents(250));
    }

    #[test]
    fn a_floating_operation_holds_the_one_nan() {
        assert_eq!(
            arith(
                Arith::Sub,
                Atom::float64(f64::INFINITY),
                Atom::float64(f64::INFINITY)
            ),
            Atom::float64(f64::NAN)
        );
        assert_eq!(float(32, Atom::Integer(3)), Atom::float32(3.0));
        assert_eq!(float(64, Atom::Absent), Atom::Absent);
    }
}
