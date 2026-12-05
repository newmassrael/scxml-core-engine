// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Floating numbers as a view reads them (docs/adr/0151, D1, D2 and open
//! question 3): ordered by IEEE 754-2019 totalOrder (section 5.10), every NaN
//! the one NaN docs/adr/0101 writes, and summed exactly in a long accumulator
//! (Kulisch and Miranker 1981) rounded once, to nearest with ties to even, so
//! a sum is a function of the multiset of its terms.
//!
//! The order and the sum are written once, in `sce-portable-bytes`
//! (`float` and `exact_sum`), and read here as the runtime that maintains
//! a view reads them: what the specification holds a lane to is the structure
//! of a plan's evaluation, and two lanes that each wrote IEEE 754's order would
//! be two definitions of D2. `tests/forge/conformance/view_model.py` computes
//! both again with exact rationals, so the cases hold this definition to a
//! second one.

pub use sce_portable_bytes::exact_sum::{ExactSum, Format};
pub use sce_portable_bytes::float::{
    canonical32, canonical64, float32 as total_order32, float64 as total_order64,
};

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

#[cfg(test)]
mod tests {
    use super::*;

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
