// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A decimal of declared precision and scale, `decimal(P, S)`, held exactly
//! (docs/adr/0162): the numbers of at most `P` significant digits of which `S`
//! follow the point, each held as its coefficient, the integer `value 10^S`.
//!
//! - [`exact`] is the arithmetic over coefficients, written once and proved by
//!   Verus (D13): the exact sum, difference and product, the comparison of the
//!   numbers whatever their scales, `quantize`, `roundingMul` and
//!   `roundingDiv` rounded once by a mode the caller names, and a binary
//!   number made a decimal. It takes scales and precisions as numbers, so the
//!   build computes with it what a document's constants and result types are.
//! - [`Decimal32`], [`Decimal64`] and [`Decimal128`] are the values a Rust unit
//!   holds (D12): the coefficient in the narrowest of `i32` (`P <= 9`), `i64`
//!   (`P <= 18`) and `i128`, the precision and the scale parameters of the
//!   type, so a value outside them cannot be built. Equality, order and hash
//!   are the coefficient's; [`core::fmt::Display`] writes the canonical text and
//!   [`core::str::FromStr`] reads it and nothing else (D9), as [`write_coefficient`]
//!   and [`coefficient_of`] do for a build and for the record codec, which have
//!   the parameters as numbers. The operations on
//!   them ([`sum`], [`compare`], [`quantize`], ...) call [`exact`], and each
//!   result type is the caller's, which the build computes (D3, D4); a result
//!   type of the wrong scale does not compile.
//! - [`binary`] is the change of radix (D7): a binary number's sign,
//!   significand and exponent, which [`exact::from_binary`] makes a decimal,
//!   and the nearest binary number to a decimal, read by the platform's
//!   correctly rounded reader from the canonical text.
//!
//! `no_std`, no heap and no dependency; `sce-portable-bytes` re-exports the
//! crate as `sce_portable_bytes::decimal`, the name a generated unit uses.

#![no_std]

pub mod binary;
pub mod exact;
mod text;
mod value;

pub use binary::Binary;
pub use exact::{Failure, Rounding};
pub use text::{coefficient_of, write_coefficient, TextRefused};
pub use value::{
    compare, difference, from_integer, negate, product, quantize, rounding_product,
    rounding_quotient, store, sum, to_decimal, to_float32, to_float64, to_integer, Decimal,
    Decimal128, Decimal32, Decimal64,
};

impl Rounding {
    /// Every mode, in the order of its carrier.
    pub const ALL: [Rounding; 5] = [
        Rounding::TiesToEven,
        Rounding::TiesToAway,
        Rounding::TowardPositive,
        Rounding::TowardNegative,
        Rounding::TowardZero,
    ];

    /// The carrier of the mode in the standard library's `enum:Rounding`
    /// (docs/adr/0162, D4): `ties_to_even` 0, `ties_to_away` 1,
    /// `toward_positive` 2, `toward_negative` 3, `toward_zero` 4.
    pub const fn carrier(self) -> u8 {
        match self {
            Rounding::TiesToEven => 0,
            Rounding::TiesToAway => 1,
            Rounding::TowardPositive => 2,
            Rounding::TowardNegative => 3,
            Rounding::TowardZero => 4,
        }
    }

    /// The mode whose carrier is `carrier`, or `None` for a number no mode
    /// carries.
    pub const fn from_carrier(carrier: u8) -> Option<Rounding> {
        match carrier {
            0 => Some(Rounding::TiesToEven),
            1 => Some(Rounding::TiesToAway),
            2 => Some(Rounding::TowardPositive),
            3 => Some(Rounding::TowardNegative),
            4 => Some(Rounding::TowardZero),
            _ => None,
        }
    }
}
