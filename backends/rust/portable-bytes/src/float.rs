// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The comparison of floating numbers (docs/adr/0151, D2), beside the one
//! comparison of every other value ([`crate::compare`]): IEEE 754-2019
//! totalOrder (section 5.10), `-0` before `+0` and the one NaN
//! docs/adr/0101 writes after the positive infinity ([`float32`],
//! [`float64`]). Every NaN is that one NaN once it is held ([`canonical32`],
//! [`canonical64`]), so two floating numbers compare equal exactly when their
//! deterministic forms are one. A view orders, ranks and groups floating
//! numbers by it, in its reference evaluator and in the runtime that maintains
//! it.

use core::cmp::Ordering;

use crate::compare::integer;

/// The one NaN of a `float64` (docs/adr/0101): the quiet NaN of no sign and
/// no payload.
pub const NAN64: u64 = 0x7ff8_0000_0000_0000;

/// The one NaN of a `float32` (docs/adr/0101).
pub const NAN32: u32 = 0x7fc0_0000;

/// `x`, a NaN as the one NaN.
pub fn canonical64(x: f64) -> f64 {
    if x.is_nan() {
        f64::from_bits(NAN64)
    } else {
        x
    }
}

/// `x`, a NaN as the one NaN.
pub fn canonical32(x: f32) -> f32 {
    if x.is_nan() {
        f32::from_bits(NAN32)
    } else {
        x
    }
}

/// The integer whose order is totalOrder's of the `float64` of the bits
/// `bits`: a negative number's bits reversed below every positive one's.
fn total_key64(bits: u64) -> i128 {
    let signed = bits as i64;
    i128::from(signed ^ (((signed >> 63) as u64) >> 1) as i64)
}

/// The integer whose order is totalOrder's of the `float32` of the bits `bits`.
fn total_key32(bits: u32) -> i128 {
    let signed = bits as i32;
    i128::from(signed ^ (((signed >> 31) as u32) >> 1) as i32)
}

/// Two `float64`s, by their bits, in IEEE 754-2019 totalOrder: `-0` before
/// `+0`, and a NaN with no sign after the positive infinity.
pub fn float64(a: u64, b: u64) -> Ordering {
    integer(total_key64(a), total_key64(b))
}

/// Two `float32`s, by their bits, in IEEE 754-2019 totalOrder.
pub fn float32(a: u32, b: u32) -> Ordering {
    integer(total_key32(a), total_key32(b))
}

#[cfg(test)]
mod tests {
    use super::{canonical32, canonical64, float32, float64, NAN32, NAN64};
    use core::cmp::Ordering;

    #[test]
    fn total_order_puts_negative_zero_first_and_the_nan_last() {
        let order = [
            f64::NEG_INFINITY,
            -1.0,
            -f64::MIN_POSITIVE / 2.0,
            -0.0,
            0.0,
            f64::MIN_POSITIVE / 2.0,
            1.0,
            f64::INFINITY,
            f64::from_bits(NAN64),
        ];
        for pair in order.windows(2) {
            assert_eq!(
                float64(pair[0].to_bits(), pair[1].to_bits()),
                Ordering::Less,
                "{} before {}",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(
            float32((-0.0f32).to_bits(), 0.0f32.to_bits()),
            Ordering::Less
        );
        assert_eq!(float32(f32::INFINITY.to_bits(), NAN32), Ordering::Less);
    }

    #[test]
    fn every_nan_is_held_as_the_one_nan() {
        assert_eq!(canonical64(-f64::NAN).to_bits(), NAN64);
        assert_eq!(canonical32(-f32::NAN).to_bits(), NAN32);
        assert_eq!(canonical64(-0.0).to_bits(), (-0.0f64).to_bits());
    }
}
