// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operations of a decimal that never fail: those no value of their
//! operands' types makes fail, and those the build proved cannot, each written
//! without a failure (docs/adr/0162, D5). One whose proof was broken stops the
//! program, through the runtime's one stop, as a broken index proof does.

use core::cmp::Ordering;

use crate::algorithm::decimal as checked;
use crate::algorithm::AlgorithmError;
use crate::portable::decimal::{self as exact, Binary, Decimal, Rounding};

/// The value of an operation the build proved has one.
#[inline]
fn held<T>(made: Result<T, AlgorithmError>) -> T {
    match made {
        Ok(value) => value,
        Err(_) => crate::stop::broken(
            "a decimal operation SCE's build proved never fails has failed (docs/adr/0162, D5)",
        ),
    }
}

/// The decimal of `coefficient` at the scale of `R`: a literal, which the build
/// held to `R` (docs/adr/0162, D6).
pub fn literal<R: Decimal>(coefficient: i128) -> R {
    held(R::from_coefficient(coefficient).ok_or(AlgorithmError::Overflow))
}

/// The mode a value of the enum `sce:std/decimal/rounding.scxml` carries: the
/// enum is closed, so a value of it carries one of the five.
pub fn rounding(carrier: u8) -> Rounding {
    held(Rounding::from_carrier(carrier).ok_or(AlgorithmError::Precondition))
}

/// `-a` (docs/adr/0162, D3).
pub fn negate<A: Decimal>(a: A) -> A {
    exact::negate(a)
}

/// The order of the numbers `a` and `b` denote, whatever their types
/// (docs/adr/0162, D2).
pub fn compare<A: Decimal, B: Decimal>(a: A, b: B) -> Ordering {
    exact::compare(a, b)
}

/// Whether two values that may be absent are the same: both absent, or the one
/// number (docs/adr/0162, D2; docs/adr/0055, section 2).
pub fn same<A: Decimal, B: Decimal>(a: Option<A>, b: Option<B>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => exact::compare(a, b) == Ordering::Equal,
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// `toFloat64(a)`: the nearest binary64, a tie to even (docs/adr/0162, D7).
pub fn to_float64<A: Decimal>(a: A) -> f64 {
    exact::to_float64(a)
}

/// `toFloat32(a)`: the nearest binary32, a tie to even (docs/adr/0162, D7).
pub fn to_float32<A: Decimal>(a: A) -> f32 {
    exact::to_float32(a)
}

/// `a + b`, within the digits of `R`.
pub fn sum<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> R {
    held(checked::sum(a, b))
}

/// `a - b`, within the digits of `R`.
pub fn difference<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> R {
    held(checked::difference(a, b))
}

/// `a * b`, within the digits of `R`.
pub fn product<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> R {
    held(checked::product(a, b))
}

/// `quantize(a, t, mode)`, `t` the scale of `R`, within its digits.
pub fn quantize<R: Decimal, A: Decimal>(a: A, mode: Rounding) -> R {
    held(checked::quantize(a, mode))
}

/// `roundingMul(a, b, t, mode)`, `t` the scale of `R`, within its digits.
pub fn rounding_product<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B, mode: Rounding) -> R {
    held(checked::rounding_product(a, b, mode))
}

/// `roundingDiv(a, b, t, mode)`, `t` the scale of `R`, of a `b` that is not zero.
pub fn rounding_quotient<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B, mode: Rounding) -> R {
    held(checked::rounding_quotient(a, b, mode))
}

/// `toDecimal(f, t, mode)`, `t` the scale of `R`, of a finite `f`.
pub fn to_decimal<R: Decimal, F: Binary>(f: F, mode: Rounding) -> R {
    held(checked::to_decimal(f, mode))
}

/// `a` in a place that holds it.
pub fn store<R: Decimal, A: Decimal>(a: A) -> R {
    held(checked::store(a))
}

/// [`store`] of a value that may be absent.
pub fn store_optional<R: Decimal, A: Decimal>(a: Option<A>) -> Option<R> {
    held(checked::store_optional(a))
}

/// An integer in a place that holds it.
pub fn from_integer<R: Decimal>(integer: i128) -> R {
    held(checked::from_integer(integer))
}

/// [`from_integer`] of a value that may be absent.
pub fn from_optional_integer<R: Decimal, I: Into<i128>>(integer: Option<I>) -> Option<R> {
    held(checked::from_optional_integer(integer))
}

/// A decimal of no fraction digits in an integer place that holds it.
pub fn to_integer<I: TryFrom<i128>, A: Decimal>(a: A) -> I {
    held(checked::to_integer(a))
}

/// [`to_integer`] of a value that may be absent.
pub fn to_optional_integer<I: TryFrom<i128>, A: Decimal>(a: Option<A>) -> Option<I> {
    held(checked::to_optional_integer(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portable::decimal::{Decimal128, Decimal32, Decimal64};

    type Cents = Decimal32<9, 2>;

    fn cents(coefficient: i128) -> Cents {
        literal(coefficient)
    }

    #[test]
    fn a_checked_operation_fails_by_the_name_of_what_failed() {
        let most = cents(999_999_999);
        assert_eq!(
            checked::sum::<Decimal64<10, 2>, _, _>(most, most).map(|sum| sum.coefficient()),
            Ok(1_999_999_998)
        );
        assert_eq!(
            checked::store::<Cents, Decimal64<10, 2>>(sum(most, most)),
            Err(AlgorithmError::Overflow)
        );
        assert_eq!(
            checked::rounding_quotient::<Cents, _, _>(most, cents(0), Rounding::TowardZero),
            Err(AlgorithmError::DivideByZero)
        );
        assert_eq!(
            checked::to_decimal::<Decimal128<38, 2>, f64>(f64::NAN, Rounding::TowardZero),
            Err(AlgorithmError::Precondition)
        );
        assert_eq!(
            checked::from_integer::<Cents>(10_000_000),
            Err(AlgorithmError::Overflow)
        );
        assert_eq!(
            checked::to_integer::<u8, Decimal32<3, 0>>(literal(-1)),
            Err(AlgorithmError::Overflow)
        );
    }

    #[test]
    fn a_product_is_rounded_once() {
        let product: Decimal32<4, 2> = rounding_product(
            literal::<Decimal32<4, 3>>(1_005),
            literal::<Decimal32<2, 1>>(11),
            Rounding::TiesToEven,
        );
        // 1.1055, and not the 1.10 of an operand rounded first.
        assert_eq!(product.coefficient(), 111);
    }

    #[test]
    fn a_value_that_may_be_absent_is_compared_and_stored_by_its_number() {
        let half: Decimal32<1, 1> = literal(5);
        assert!(same(Some(cents(50)), Some(half)));
        assert!(!same(Some(cents(51)), Some(half)));
        assert!(!same(None::<Cents>, Some(half)));
        assert!(same(None::<Cents>, None::<Decimal32<1, 1>>));
        assert_eq!(store_optional::<Cents, _>(Some(half)), Some(cents(50)));
        assert_eq!(store_optional::<Cents, Decimal32<1, 1>>(None), None);
        assert_eq!(from_optional_integer(Some(7u8)), Some(cents(700)));
        assert_eq!(
            checked::to_optional_integer::<u8, Decimal32<3, 0>>(Some(literal(256))),
            Err(AlgorithmError::Overflow)
        );
    }

    #[test]
    fn a_mode_is_the_one_its_number_carries() {
        for mode in Rounding::ALL {
            assert_eq!(rounding(mode.carrier()), mode);
        }
    }

    #[test]
    #[should_panic(expected = "proved never fails")]
    fn a_broken_proof_stops_the_program() {
        let _: Decimal32<3, 2> = store(cents(1_000));
    }
}
