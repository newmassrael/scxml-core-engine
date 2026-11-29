// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A change of radix, named where it happens (docs/adr/0162, D7).
//!
//! A binary number becomes a decimal by `toDecimal`: its exact value, a finite
//! decimal fraction, rounded once ([`crate::exact::from_binary`], proved). What
//! that proof is stated over is the number's sign, significand and exponent;
//! [`Binary::parts`] reads them out of the number's bits, which Verus does not
//! hold, so it is taken as given in `docs/formal/README.md` and held by a test
//! of every one of the 2^32 binary32 values and by generated binary64 cases.
//!
//! A decimal becomes a binary number by `toFloat64` or `toFloat32`: the
//! nearest binary64 or binary32 to its value, a tie to the even one (IEEE 754,
//! section 5.4.2; Clinger, PLDI 1990). That is the platform's reader of
//! decimal text, which rounds correctly, given the canonical text; it is held
//! by generated cases against Python's `float(Fraction(...))` and an exact
//! rounding of the same fraction to binary32.

use crate::text::{canonical, LONGEST};

/// A binary floating-point number a decimal may be made of.
pub trait Binary: Copy {
    /// The sign, the significand and the exponent of a finite value, whose
    /// value is `(-1)^negative significand 2^exponent`; `None` for a NaN or
    /// an infinity, which no decimal is.
    fn parts(self) -> Option<(bool, u64, i32)>;
}

impl Binary for f64 {
    fn parts(self) -> Option<(bool, u64, i32)> {
        let bits = self.to_bits();
        let negative = bits >> 63 == 1;
        let biased = ((bits >> 52) & 0x7ff) as i32;
        let fraction = bits & 0x000f_ffff_ffff_ffff;
        match biased {
            0x7ff => None,
            0 => Some((negative, fraction, -1074)),
            _ => Some((negative, fraction | (1 << 52), biased - 1075)),
        }
    }
}

impl Binary for f32 {
    fn parts(self) -> Option<(bool, u64, i32)> {
        let bits = self.to_bits();
        let negative = bits >> 31 == 1;
        let biased = ((bits >> 23) & 0xff) as i32;
        let fraction = u64::from(bits & 0x007f_ffff);
        match biased {
            0xff => None,
            0 => Some((negative, fraction, -149)),
            _ => Some((negative, fraction | (1 << 23), biased - 150)),
        }
    }
}

/// The binary64 nearest the decimal of coefficient `coefficient` and scale
/// `scale`, a tie to the even one.
pub fn to_f64(coefficient: i128, scale: u8) -> f64 {
    let mut buffer = [0u8; LONGEST];
    canonical(&mut buffer, coefficient, scale)
        .parse()
        .expect("the canonical text of a decimal is a decimal literal the reader takes")
}

/// The binary32 nearest the decimal of coefficient `coefficient` and scale
/// `scale`, a tie to the even one.
pub fn to_f32(coefficient: i128, scale: u8) -> f32 {
    let mut buffer = [0u8; LONGEST];
    canonical(&mut buffer, coefficient, scale)
        .parse()
        .expect("the canonical text of a decimal is a decimal literal the reader takes")
}
