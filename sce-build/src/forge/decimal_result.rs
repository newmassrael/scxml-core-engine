// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The type of a decimal operation's result (docs/adr/0162, D3 and D4).
//!
//! A result's precision is the number of digits of the largest magnitude the
//! operation can return over the values of its operands' types, rounded away
//! from zero where the operation rounds: every mode is monotone and the mode
//! may come from data, so the largest is reached under one of them. The build
//! computes that magnitude here from the operands' extremes, with the proved
//! arithmetic of `sce-decimal` a machine runs, and not from the closed forms
//! the record gives as the usual values: `decimal(1, 0) + decimal(1, 1)` is
//! `decimal(2, 1)`, its largest result `9.9`, where the closed form says
//! `decimal(3, 1)`.
//!
//! Past 38 digits a result has no type of its precision: its type is
//! `decimal(38, s)` and the operation is checked (D3, D5). Where no type holds
//! it as the document wrote it, the operation is refused
//! (`expression/decimal-rounding-undeclared`), naming the operation that
//! says how to round.

use sce_decimal::exact::{self, Failure, Rounding};

use crate::forge::value_type::DecimalType;

/// The scale a rounding names may be at most the most digits a decimal has
/// (docs/adr/0162, D4).
const MOST_DIGITS: u8 = DecimalType::MAX_PRECISION;

/// What the build makes of an operation of decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalResult {
    /// The least type that holds every result: the operation is total by its
    /// types (docs/adr/0162, D5).
    Exact(DecimalType),
    /// Some result has more than 38 digits: the type is `decimal(38, s)`, and
    /// the operation is checked, failing `overflow` where its value has more
    /// (docs/adr/0162, D3).
    Checked(DecimalType),
    /// No type holds the result as the document wrote it.
    Refused(DecimalRefusal),
}

/// Why no type holds a decimal operation's result, each refused as
/// `expression/decimal-rounding-undeclared` naming the operation that rounds
/// (docs/adr/0162, D3, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalRefusal {
    /// A product past 38 fraction digits has no type at all; `roundingMul`
    /// names a scale.
    FractionDigits,
    /// A result capped at 38 digits with fewer integer digits than each of its
    /// operands, so it would fail on the operands' own magnitudes (`5.0 * 3.0`
    /// at `decimal(38, 20) * decimal(38, 18)`); `roundingMul` keeps the
    /// integer digits by rounding the fraction.
    IntegerDigits,
    /// The two arms of a conditional, which no type of 38 digits holds both of;
    /// `quantize` of an arm makes them meet.
    NoCommonType,
    /// The scale a rounding names is past 38 digits.
    Scale,
}

/// The largest coefficient of `ty`, `10^p - 1`, as a coefficient: it is below
/// `10^38 < 2^127`.
fn largest(ty: DecimalType) -> i128 {
    ty.largest_coefficient() as i128
}

/// The type of a result whose largest magnitude the arithmetic answered at
/// `scale`; `past` where it is past 38 digits.
fn holding(
    answer: Result<i128, Failure>,
    scale: u8,
    past: impl FnOnce() -> DecimalResult,
) -> DecimalResult {
    answer
        .ok()
        .and_then(|largest| DecimalType::least_holding(largest.unsigned_abs(), scale))
        .map_or_else(past, DecimalResult::Exact)
}

/// A result of D3 past 38 digits: `decimal(38, scale)`, checked, unless that
/// type has fewer integer digits than each operand.
fn capped(scale: u8, a: DecimalType, b: DecimalType) -> DecimalResult {
    let integer = MOST_DIGITS - scale;
    let integer_of = |ty: DecimalType| ty.precision() - ty.scale();
    if integer < integer_of(a) && integer < integer_of(b) {
        return DecimalResult::Refused(DecimalRefusal::IntegerDigits);
    }
    DecimalType::new(MOST_DIGITS, scale).map_or(
        DecimalResult::Refused(DecimalRefusal::FractionDigits),
        DecimalResult::Checked,
    )
}

/// A result of D4 past 38 digits: `decimal(38, t)`, checked.
fn checked_at(t: u8) -> DecimalResult {
    DecimalType::new(MOST_DIGITS, t).map_or(
        DecimalResult::Refused(DecimalRefusal::Scale),
        DecimalResult::Checked,
    )
}

/// `-a`: of `a`'s type, total.
pub fn negation(a: DecimalType) -> DecimalResult {
    DecimalResult::Exact(a)
}

/// `a + b`: at the larger scale, its largest magnitude the sum of the
/// largest of each.
pub fn sum(a: DecimalType, b: DecimalType) -> DecimalResult {
    let scale = a.scale().max(b.scale());
    holding(
        exact::sum(
            largest(a),
            u32::from(a.scale()),
            largest(b),
            u32::from(b.scale()),
            u32::from(MOST_DIGITS),
        ),
        scale,
        || capped(scale, a, b),
    )
}

/// `a - b`: at the larger scale, its largest magnitude the largest of `a`
/// less the least of `b`.
pub fn difference(a: DecimalType, b: DecimalType) -> DecimalResult {
    let scale = a.scale().max(b.scale());
    holding(
        exact::difference(
            largest(a),
            u32::from(a.scale()),
            -largest(b),
            u32::from(b.scale()),
            u32::from(MOST_DIGITS),
        ),
        scale,
        || capped(scale, a, b),
    )
}

/// `a * b`: at the sum of the scales, its largest magnitude the product of
/// the largest of each; refused past 38 fraction digits.
pub fn product(a: DecimalType, b: DecimalType) -> DecimalResult {
    let scale = a.scale() + b.scale();
    if scale > MOST_DIGITS {
        return DecimalResult::Refused(DecimalRefusal::FractionDigits);
    }
    holding(
        exact::product(largest(a), largest(b), u32::from(MOST_DIGITS)),
        scale,
        || capped(scale, a, b),
    )
}

/// `c ? a : b`: the least type that holds both arms, at the larger scale.
pub fn conditional(a: DecimalType, b: DecimalType) -> DecimalResult {
    let scale = a.scale().max(b.scale());
    let arm = |ty: DecimalType| {
        exact::quantize(
            largest(ty),
            u32::from(ty.scale()),
            u32::from(scale),
            Rounding::TowardPositive,
            u32::from(MOST_DIGITS),
        )
    };
    match (arm(a), arm(b)) {
        (Ok(x), Ok(y)) => holding(Ok(x.max(y)), scale, || {
            DecimalResult::Refused(DecimalRefusal::NoCommonType)
        }),
        _ => DecimalResult::Refused(DecimalRefusal::NoCommonType),
    }
}

/// `quantize(a, t, mode)`: at `t`, its largest magnitude the largest of `a`
/// at `t`, rounded up where `t` has fewer digits (`9.99` to `10.0`).
pub fn quantize(a: DecimalType, t: u8) -> DecimalResult {
    if t > MOST_DIGITS {
        return DecimalResult::Refused(DecimalRefusal::Scale);
    }
    holding(
        exact::quantize(
            largest(a),
            u32::from(a.scale()),
            u32::from(t),
            Rounding::TowardPositive,
            u32::from(MOST_DIGITS),
        ),
        t,
        || checked_at(t),
    )
}

/// `roundingMul(a, b, t, mode)`: at `t`, its largest magnitude the exact
/// product of the largest of each, rounded up.
pub fn rounding_product(a: DecimalType, b: DecimalType, t: u8) -> DecimalResult {
    if t > MOST_DIGITS {
        return DecimalResult::Refused(DecimalRefusal::Scale);
    }
    holding(
        exact::rounding_product(
            largest(a),
            u32::from(a.scale()),
            largest(b),
            u32::from(b.scale()),
            u32::from(t),
            Rounding::TowardPositive,
            u32::from(MOST_DIGITS),
        ),
        t,
        || checked_at(t),
    )
}

/// `roundingDiv(a, b, t, mode)`: at `t`, its largest magnitude the largest of
/// `a` over the least divisor that is not zero, the coefficient 1 of `b`'s
/// scale, rounded up. That quotient is `a`'s largest coefficient at the scale
/// `a`'s less `b`'s: a `quantize` to `t` where that scale is not negative,
/// and an integer `10^(sb - sa)` times it where it is, exact at `t`.
pub fn rounding_quotient(a: DecimalType, b: DecimalType, t: u8) -> DecimalResult {
    if t > MOST_DIGITS {
        return DecimalResult::Refused(DecimalRefusal::Scale);
    }
    let answer = match a.scale().checked_sub(b.scale()) {
        Some(scale) => exact::quantize(
            largest(a),
            u32::from(scale),
            u32::from(t),
            Rounding::TowardPositive,
            u32::from(MOST_DIGITS),
        ),
        None => {
            let places = u32::from(b.scale() - a.scale()) + u32::from(t);
            if places > u32::from(MOST_DIGITS) {
                Err(Failure::Overflow)
            } else {
                exact::quantize(
                    largest(a),
                    0,
                    places,
                    Rounding::TowardPositive,
                    u32::from(MOST_DIGITS),
                )
            }
        }
    };
    holding(answer, t, || checked_at(t))
}
