// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operations of a decimal that can fail when they run (docs/adr/0162, D5),
//! each failing by a name of the integer arithmetic contract (SCE_FORGE.md
//! §3.4.1): the proved arithmetic of [`crate::portable::decimal`], its failure
//! an [`AlgorithmError`]. An operation the build proved never fails, and one
//! no value makes fail, is [`super::proven::decimal`]'s.

use super::AlgorithmError;
use crate::portable::decimal::{self as exact, Binary, Decimal, Failure};

pub use crate::portable::decimal::Rounding;

impl From<Failure> for AlgorithmError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Overflow => AlgorithmError::Overflow,
            Failure::DivideByZero => AlgorithmError::DivideByZero,
            Failure::Precondition => AlgorithmError::Precondition,
        }
    }
}

/// `a + b`, or `Overflow` past the digits of `R` (docs/adr/0162, D3).
pub fn sum<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, AlgorithmError> {
    Ok(exact::sum(a, b)?)
}

/// `a - b`, or `Overflow` past the digits of `R` (docs/adr/0162, D3).
pub fn difference<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, AlgorithmError> {
    Ok(exact::difference(a, b)?)
}

/// `a * b`, or `Overflow` past the digits of `R` (docs/adr/0162, D3).
pub fn product<R: Decimal, A: Decimal, B: Decimal>(a: A, b: B) -> Result<R, AlgorithmError> {
    Ok(exact::product(a, b)?)
}

/// `quantize(a, t, mode)`, `t` the scale of `R`, or `Overflow` past its digits
/// (docs/adr/0162, D4).
pub fn quantize<R: Decimal, A: Decimal>(a: A, mode: Rounding) -> Result<R, AlgorithmError> {
    Ok(exact::quantize(a, mode)?)
}

/// `roundingMul(a, b, t, mode)`, `t` the scale of `R`, or `Overflow` past its
/// digits (docs/adr/0162, D4).
pub fn rounding_product<R: Decimal, A: Decimal, B: Decimal>(
    a: A,
    b: B,
    mode: Rounding,
) -> Result<R, AlgorithmError> {
    Ok(exact::rounding_product(a, b, mode)?)
}

/// `roundingDiv(a, b, t, mode)`, `t` the scale of `R`: `DivideByZero` where `b`
/// is zero, or `Overflow` past the digits of `R` (docs/adr/0162, D4).
pub fn rounding_quotient<R: Decimal, A: Decimal, B: Decimal>(
    a: A,
    b: B,
    mode: Rounding,
) -> Result<R, AlgorithmError> {
    Ok(exact::rounding_quotient(a, b, mode)?)
}

/// `toDecimal(f, t, mode)`, `t` the scale of `R`: `Precondition` for a NaN or an
/// infinity, or `Overflow` past the digits of `R` (docs/adr/0162, D7).
pub fn to_decimal<R: Decimal, F: Binary>(f: F, mode: Rounding) -> Result<R, AlgorithmError> {
    Ok(exact::to_decimal(f, mode)?)
}

/// `a` in a place of type `R`, or `Overflow` where it has more integer digits
/// than the place (docs/adr/0162, D5).
pub fn store<R: Decimal, A: Decimal>(a: A) -> Result<R, AlgorithmError> {
    Ok(exact::store(a)?)
}

/// [`store`] of a value that may be absent.
pub fn store_optional<R: Decimal, A: Decimal>(a: Option<A>) -> Result<Option<R>, AlgorithmError> {
    a.map(store).transpose()
}

/// An integer in a place of type `R`, or `Overflow` where it has more digits
/// than the place's integer part (docs/adr/0162, D7).
pub fn from_integer<R: Decimal>(integer: i128) -> Result<R, AlgorithmError> {
    Ok(exact::from_integer(integer)?)
}

/// [`from_integer`] of a value that may be absent.
pub fn from_optional_integer<R: Decimal, I: Into<i128>>(
    integer: Option<I>,
) -> Result<Option<R>, AlgorithmError> {
    integer.map(|held| from_integer(held.into())).transpose()
}

/// A decimal of no fraction digits in a place of the integer type `I`, or
/// `Overflow` where the type does not hold it (docs/adr/0162, D7).
pub fn to_integer<I: TryFrom<i128>, A: Decimal>(a: A) -> Result<I, AlgorithmError> {
    I::try_from(exact::to_integer(a)).map_err(|_| AlgorithmError::Overflow)
}

/// [`to_integer`] of a value that may be absent.
pub fn to_optional_integer<I: TryFrom<i128>, A: Decimal>(
    a: Option<A>,
) -> Result<Option<I>, AlgorithmError> {
    a.map(to_integer).transpose()
}
