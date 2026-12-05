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
//! floating number by totalOrder. An integer met by a floating number is read
//! as a number of that format first. `&&`, `||`, `??` and `?:` are printed
//! as the control flow they are, so an operand they do not reach is not
//! evaluated.

use core::cmp::Ordering;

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
/// remainder is of it (`SCE_FORGE.md` section 3.4.1).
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
        (Atom::Text(mut a), Atom::Text(b)) if op == Arith::Add => {
            a.push_str(&b);
            Atom::Text(a)
        }
        _ => unproven("an operation of its operands"),
    }
}

/// `a` as a number of the floating format of `bits` bits, as a value stored
/// in a floating place is read; an absent value stays absent.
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
        _ => unproven("a number"),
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
