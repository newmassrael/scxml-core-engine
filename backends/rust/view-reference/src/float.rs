// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Floating numbers as a view reads them (docs/adr/0151, D1, D2 and open
//! question 3): ordered by IEEE 754-2019 totalOrder (section 5.10), every NaN
//! the one NaN docs/adr/0101 writes, and summed exactly in a long accumulator
//! (Kulisch and Miranker 1981) rounded once, to nearest with ties to even, so
//! a sum is a function of the multiset of its terms.

use core::cmp::Ordering;

use sce_portable_bytes::compare::integer;

/// The one NaN of a `float64`, the quiet NaN of no sign and no payload.
const NAN64: u64 = 0x7ff8_0000_0000_0000;
/// The one NaN of a `float32`.
const NAN32: u32 = 0x7fc0_0000;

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
fn key64(bits: u64) -> i128 {
    let signed = bits as i64;
    i128::from(signed ^ (((signed >> 63) as u64) >> 1) as i64)
}

/// The integer whose order is totalOrder's of the `float32` of the bits `bits`.
fn key32(bits: u32) -> i128 {
    let signed = bits as i32;
    i128::from(signed ^ (((signed >> 31) as u32) >> 1) as i32)
}

/// Two `float64`s by IEEE 754-2019 totalOrder: `-0` before `+0`, and a NaN
/// with no sign after the positive infinity.
pub fn total_order64(a: u64, b: u64) -> Ordering {
    integer(key64(a), key64(b))
}

/// Two `float32`s by IEEE 754-2019 totalOrder.
pub fn total_order32(a: u32, b: u32) -> Ordering {
    integer(key32(a), key32(b))
}

/// The bits of the binary16 that holds `x` exactly, where one does.
pub fn exact_half(x: f64) -> Option<u16> {
    let bits = x.to_bits();
    let sign = ((bits >> 48) & 0x8000) as u16;
    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & 0x000f_ffff_ffff_ffff;
    if exponent == 0x7ff {
        // An infinity; a NaN is written as the one NaN before this is asked.
        return (fraction == 0).then_some(sign | 0x7c00);
    }
    if exponent == 0 {
        // Zero, or a double too small for any half.
        return (fraction == 0).then_some(sign);
    }
    let unbiased = exponent - 1023;
    if unbiased > 15 {
        return None;
    }
    if unbiased >= -14 {
        // A normal half: ten bits of fraction, the rest of the double's zero.
        if fraction & ((1u64 << 42) - 1) != 0 {
            return None;
        }
        let half_exponent = (unbiased + 15) as u16;
        return Some(sign | (half_exponent << 10) | (fraction >> 42) as u16);
    }
    if unbiased >= -24 {
        // A subnormal half: the significand, its leading one included, in
        // units of 2^-24.
        let significand = fraction | (1u64 << 52);
        let shift = (28 - unbiased) as u32;
        if significand & ((1u64 << shift) - 1) != 0 {
            return None;
        }
        return Some(sign | (significand >> shift) as u16);
    }
    None
}

/// The IEEE 754 binary format a sum is rounded into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Binary32,
    Binary64,
}

impl Format {
    /// The format of `bits` bits: 32 or 64.
    pub fn of_bits(bits: u8) -> Self {
        if bits == 32 {
            Self::Binary32
        } else {
            Self::Binary64
        }
    }

    /// The bits of the significand, its leading one included.
    fn precision(self) -> u32 {
        match self {
            Self::Binary32 => 24,
            Self::Binary64 => 53,
        }
    }

    /// The exponent of the least subnormal's unit.
    fn least_exponent(self) -> i64 {
        match self {
            Self::Binary32 => -149,
            Self::Binary64 => -1074,
        }
    }

    /// The bits of the positive infinity.
    fn infinity(self) -> u64 {
        match self {
            Self::Binary32 => 0x7f80_0000,
            Self::Binary64 => 0x7ff0_0000_0000_0000,
        }
    }

    /// The bit of the sign.
    fn sign(self) -> u64 {
        match self {
            Self::Binary32 => 0x8000_0000,
            Self::Binary64 => 0x8000_0000_0000_0000,
        }
    }

    /// The bits of the one NaN.
    fn nan(self) -> u64 {
        match self {
            Self::Binary32 => u64::from(NAN32),
            Self::Binary64 => NAN64,
        }
    }
}

/// The unit every finite `float64` and `float32` is a whole multiple of: 2^-1074.
const UNIT_EXPONENT: i64 = -1074;

/// A natural number of any size, as 64-bit limbs, the least first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Natural {
    limbs: Vec<u64>,
}

impl Natural {
    fn trim(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// Add `value` times 2^`shift`.
    fn add_shifted(&mut self, value: u64, shift: u32) {
        let limb = (shift / 64) as usize;
        let within = shift % 64;
        let wide = u128::from(value) << within;
        let parts = [wide as u64, (wide >> 64) as u64];
        if self.limbs.len() < limb + 3 {
            self.limbs.resize(limb + 3, 0);
        }
        let mut carry = 0u128;
        let mut at = limb;
        for part in parts {
            let sum = u128::from(self.limbs[at]) + u128::from(part) + carry;
            self.limbs[at] = sum as u64;
            carry = sum >> 64;
            at += 1;
        }
        while carry != 0 {
            if at == self.limbs.len() {
                self.limbs.push(0);
            }
            let sum = u128::from(self.limbs[at]) + carry;
            self.limbs[at] = sum as u64;
            carry = sum >> 64;
            at += 1;
        }
        self.trim();
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.limbs
            .len()
            .cmp(&other.limbs.len())
            .then_with(|| self.limbs.iter().rev().cmp(other.limbs.iter().rev()))
    }

    /// `self - other`, where `other` is at most `self`.
    fn minus(&self, other: &Self) -> Self {
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i128;
        for (at, limb) in self.limbs.iter().enumerate() {
            let taken = i128::from(*other.limbs.get(at).unwrap_or(&0));
            let mut digit = i128::from(*limb) - taken - borrow;
            borrow = 0;
            if digit < 0 {
                digit += 1i128 << 64;
                borrow = 1;
            }
            limbs.push(digit as u64);
        }
        let mut difference = Self { limbs };
        difference.trim();
        difference
    }

    /// The count of its bits: the position of its highest one, plus one.
    fn bit_length(&self) -> u64 {
        match self.limbs.last() {
            None => 0,
            Some(top) => (self.limbs.len() as u64 - 1) * 64 + u64::from(64 - top.leading_zeros()),
        }
    }

    fn bit(&self, at: u64) -> bool {
        let limb = (at / 64) as usize;
        self.limbs
            .get(limb)
            .is_some_and(|word| (word >> (at % 64)) & 1 == 1)
    }

    /// The bits from `from` up to `from + count`, `count` at most 64, as a number.
    fn bits(&self, from: u64, count: u32) -> u64 {
        let mut out = 0u64;
        for offset in (0..u64::from(count)).rev() {
            out = (out << 1) | u64::from(self.bit(from + offset));
        }
        out
    }

    /// Whether any bit below `end` is one.
    fn any_below(&self, end: u64) -> bool {
        (0..end).any(|at| self.bit(at))
    }
}

/// The exact sum of floating numbers: the finite ones in a long accumulator,
/// in units of 2^-1074, the positive and the negative apart, and the
/// infinities and NaNs counted beside it (docs/adr/0151, D1). A term taken
/// out is subtracted exactly, so the sum is a function of the multiset of its
/// terms, maintained or recomputed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExactSum {
    positive: Natural,
    negative: Natural,
    nans: i64,
    positive_infinities: i64,
    negative_infinities: i64,
}

impl ExactSum {
    /// Take in the term `x` with the weight `weight`: +1 to add it, -1 to take it out.
    pub fn take(&mut self, x: f64, weight: i64) {
        if x.is_nan() {
            self.nans += weight;
            return;
        }
        if x.is_infinite() {
            if x > 0.0 {
                self.positive_infinities += weight;
            } else {
                self.negative_infinities += weight;
            }
            return;
        }
        if x == 0.0 {
            return;
        }
        let bits = x.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i64;
        let fraction = bits & 0x000f_ffff_ffff_ffff;
        // x = significand * 2^(scale - 1074), scale at least 0.
        let (significand, scale) = if exponent == 0 {
            (fraction, 0)
        } else {
            (fraction | (1u64 << 52), exponent - 1)
        };
        let negative = x < 0.0;
        let into_positive = negative == (weight < 0);
        for _ in 0..weight.unsigned_abs() {
            if into_positive {
                self.positive.add_shifted(significand, scale as u32);
            } else {
                self.negative.add_shifted(significand, scale as u32);
            }
        }
    }

    /// The sum, rounded once into `format`, to nearest with ties to even: the
    /// NaN if a NaN or both infinities are counted, an infinity if one is, and
    /// the rounded accumulator otherwise. An exact zero is `+0`.
    pub fn rounded(&self, format: Format) -> u64 {
        if self.nans > 0 || (self.positive_infinities > 0 && self.negative_infinities > 0) {
            return format.nan();
        }
        if self.positive_infinities > 0 {
            return format.infinity();
        }
        if self.negative_infinities > 0 {
            return format.sign() | format.infinity();
        }
        let (magnitude, negative) = match self.positive.compare(&self.negative) {
            Ordering::Equal => return 0,
            Ordering::Greater => (self.positive.minus(&self.negative), false),
            Ordering::Less => (self.negative.minus(&self.positive), true),
        };
        let bits = round(&magnitude, format);
        if negative {
            format.sign() | bits
        } else {
            bits
        }
    }
}

/// The bits of the number `magnitude` * 2^-1074, not zero, rounded to the
/// nearest of `format`, ties to even, an infinity past the largest finite one.
fn round(magnitude: &Natural, format: Format) -> u64 {
    debug_assert!(!magnitude.is_zero());
    let precision = format.precision();
    let length = magnitude.bit_length() as i64;
    // The exponent of the highest one, and of the unit of the result's last place.
    let top = length - 1 + UNIT_EXPONENT;
    let unit = (top - i64::from(precision) + 1).max(format.least_exponent());
    let shift = (unit - UNIT_EXPONENT) as u64;
    let kept = magnitude.bits(shift, (length as u64).saturating_sub(shift).min(64) as u32);
    let rounded_up = shift > 0 && magnitude.bit(shift - 1) && {
        let tie = !magnitude.any_below(shift - 1);
        !tie || kept & 1 == 1
    };
    let significand = kept + u64::from(rounded_up);
    // The bits of a format are its biased exponent and its fraction, one after
    // the other, so the significand carries into the exponent where it rounds
    // past the precision.
    let biased = (unit - format.least_exponent()) as u64;
    let bits = (biased << (precision - 1)) + significand;
    bits.min(format.infinity())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(terms: &[f64], format: Format) -> u64 {
        let mut exact = ExactSum::default();
        for term in terms {
            exact.take(*term, 1);
        }
        exact.rounded(format)
    }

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
                total_order64(pair[0].to_bits(), pair[1].to_bits()),
                Ordering::Less,
                "{} before {}",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(
            total_order32((-0.0f32).to_bits(), 0.0f32.to_bits()),
            Ordering::Less
        );
    }

    #[test]
    fn a_sum_is_exact_and_rounded_once() {
        // Rounded at each addition, 1e16 + 1 + 1 is 1e16; exactly, 1e16 + 2.
        assert_eq!(
            f64::from_bits(sum(&[1e16, 1.0, 1.0], Format::Binary64)),
            1e16 + 2.0
        );
        // The order of the terms does not move the sum.
        assert_eq!(
            sum(&[1.0, 1e16, -1e16], Format::Binary64),
            sum(&[1e16, -1e16, 1.0], Format::Binary64)
        );
        assert_eq!(
            f64::from_bits(sum(&[1.0, 1e16, -1e16], Format::Binary64)),
            1.0
        );
        assert_eq!(
            f64::from_bits(sum(&[0.1, 0.2], Format::Binary64)),
            0.30000000000000004
        );
        assert_eq!(
            f64::from_bits(sum(&[f64::MAX, f64::MAX], Format::Binary64)),
            f64::INFINITY
        );
        assert_eq!(
            f64::from_bits(sum(&[5e-324, 5e-324], Format::Binary64)),
            1e-323
        );
        assert_eq!(
            f32::from_bits(sum(&[0.1, 0.2], Format::Binary32) as u32),
            0.3f32
        );
    }

    #[test]
    fn a_tie_rounds_to_even() {
        // 2^53 + 1 lies halfway between 2^53 and 2^53 + 2.
        let two53 = 9007199254740992.0f64;
        assert_eq!(f64::from_bits(sum(&[two53, 1.0], Format::Binary64)), two53);
        assert_eq!(
            f64::from_bits(sum(&[two53, 3.0], Format::Binary64)),
            two53 + 4.0
        );
    }

    #[test]
    fn a_term_taken_out_is_subtracted_exactly() {
        let mut exact = ExactSum::default();
        exact.take(1e16, 1);
        exact.take(1.0, 1);
        exact.take(1e16, -1);
        assert_eq!(f64::from_bits(exact.rounded(Format::Binary64)), 1.0);
        exact.take(1.0, -1);
        assert_eq!(exact.rounded(Format::Binary64), 0);
    }

    #[test]
    fn infinities_and_nans_are_counted_beside_the_sum() {
        assert_eq!(
            sum(&[f64::INFINITY, 1.0], Format::Binary64),
            Format::Binary64.infinity()
        );
        assert_eq!(
            sum(&[f64::INFINITY, f64::NEG_INFINITY], Format::Binary64),
            NAN64
        );
        assert_eq!(sum(&[f64::NAN, 1.0], Format::Binary64), NAN64);
    }

    #[test]
    fn a_half_holds_what_it_holds_exactly() {
        assert_eq!(exact_half(1.5), Some(0x3e00));
        assert_eq!(exact_half(65504.0), Some(0x7bff));
        assert_eq!(exact_half(65536.0), None);
        assert_eq!(exact_half(5.960464477539063e-8), Some(0x0001));
        assert_eq!(exact_half(1.1), None);
        assert_eq!(exact_half(-0.0), Some(0x8000));
    }
}
