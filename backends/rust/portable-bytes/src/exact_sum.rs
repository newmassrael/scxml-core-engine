// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The exact sum of floating numbers (docs/adr/0151, D1): every finite term in
//! a long accumulator (Kulisch and Miranker 1981), the infinities and NaNs
//! counted beside it, rounded once, to nearest with ties to even, so a sum is a
//! function of the multiset of its terms. A term taken out is subtracted
//! exactly, so a sum maintained by each change and one computed again from its
//! terms are one sum, bit for bit: what a view's `sum` of floating numbers is,
//! in the reference evaluator and in the runtime that maintains it.

use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::float::{NAN32, NAN64};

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
        self.settle();
    }

    /// Whether no term is held: every term taken in has been taken out.
    pub fn is_empty(&self) -> bool {
        self.positive.is_zero()
            && self.negative.is_zero()
            && self.nans == 0
            && self.positive_infinities == 0
            && self.negative_infinities == 0
    }

    /// The finite part as one signed magnitude: the lesser accumulator taken
    /// from the greater, so a sum maintained over any number of changes holds
    /// no more limbs than its value needs, and an exact zero holds none.
    fn settle(&mut self) {
        match self.positive.compare(&self.negative) {
            Ordering::Equal => {
                self.positive = Natural::default();
                self.negative = Natural::default();
            }
            Ordering::Greater => {
                self.positive = self.positive.minus(&self.negative);
                self.negative = Natural::default();
            }
            Ordering::Less => {
                self.negative = self.negative.minus(&self.positive);
                self.positive = Natural::default();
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
    use super::{ExactSum, Format};
    use crate::float::NAN64;

    fn sum(terms: &[f64], format: Format) -> u64 {
        let mut exact = ExactSum::default();
        for term in terms {
            exact.take(*term, 1);
        }
        exact.rounded(format)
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
        assert!(exact.is_empty());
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
}
