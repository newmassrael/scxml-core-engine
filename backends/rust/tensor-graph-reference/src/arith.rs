// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The helpers of the operation functions over integers: each condition a
//! helper `REQUIRE`s is refused as unpredictable, naming the helper.
//!
//! §tosa-4.7.1: the arithmetic helpers, a sum, a difference, a product and a
//! quotient of a type, the clip of a value read signed or unsigned, the
//! arithmetic and the logical shift right, and the count of leading zeros.
//! §tosa-4.7.2: the type conversions, a value truncated to a narrower type
//! and the bits of a value zero-extended.
//! §tosa-4.7.5: the scaling helpers, a value multiplied and shifted right with
//! rounding by a 32-bit or a 16-bit multiplier.

use crate::tensor::{Clause, DType, Invalid, Operator};

fn require(operator: Operator, condition: &'static str) -> Invalid {
    Invalid::of(operator, Clause::Require, condition)
}

/// The low `width` bits of `value` read unsigned (`zero_extend`).
pub(crate) const fn zero_extend(value: i64, width: u32) -> i64 {
    value & ((1i64 << width) - 1)
}

/// The low `width` bits of `value` read signed, the conversion to a
/// narrower type (`static_cast`, which truncates).
pub(crate) const fn truncate(value: i64, width: u32) -> i64 {
    let above = 64 - width;
    (value << above) >> above
}

/// `a + b` of type `t` (`apply_add_s`), unpredictable where it leaves `t`.
pub(crate) fn apply_add_s(operator: Operator, t: DType, a: i64, b: i64) -> Result<i64, Invalid> {
    if (b > 0 && a > t.maximum_s() - b) || (b < 0 && a < t.minimum_s() - b) {
        return Err(require(operator, "apply_add_s: a + b is a value of in_t"));
    }
    Ok(a + b)
}

/// `a - b` of type `t` (`apply_sub_s`), unpredictable where it leaves `t`.
pub(crate) fn apply_sub_s(operator: Operator, t: DType, a: i64, b: i64) -> Result<i64, Invalid> {
    if (b > 0 && a < t.minimum_s() + b) || (b < 0 && a > t.maximum_s() + b) {
        return Err(require(operator, "apply_sub_s: a - b is a value of in_t"));
    }
    Ok(a - b)
}

/// `a / b` of type `t` rounded toward zero (`apply_intdiv_s`),
/// unpredictable where `b` is 0 or the quotient leaves `t`.
pub(crate) fn apply_intdiv_s(operator: Operator, t: DType, a: i64, b: i64) -> Result<i64, Invalid> {
    if b == 0 {
        return Err(require(operator, "apply_intdiv_s: b != 0"));
    }
    // Every value of an admitted type is above the least i64, so the 64-bit
    // quotient is defined; Rust's division rounds toward zero, as C's does.
    let quotient = a / b;
    if !t.holds(quotient) {
        return Err(require(
            operator,
            "apply_intdiv_s: a / b is a value of in_t",
        ));
    }
    Ok(quotient)
}

/// `a >> b`, the shift right of `a` read signed, which rounds toward
/// negative infinity (`apply_arith_rshift`); `b` is 0 to 63.
pub(crate) const fn apply_arith_rshift(a: i64, b: i64) -> i64 {
    a >> b
}

/// The low `width` bits of `a` read unsigned and shifted right by `b`, read
/// as the type of that width (`apply_logical_rshift`); `b` is 0 to 63.
pub(crate) const fn apply_logical_rshift(a: i64, b: i64, width: u32) -> i64 {
    truncate(zero_extend(a, width) >> b, width)
}

/// The number of zero bits above the highest set bit of the 32 bits of `a`,
/// 32 for 0 (`count_leading_zeros` of a 32-bit type).
pub(crate) const fn count_leading_zeros(a: i64) -> i64 {
    (zero_extend(a, 32) as u32).leading_zeros() as i64
}

/// `a * b` computed in 64 bits and converted to `t` (`apply_mul_s`), which
/// requires nothing and truncates.
pub(crate) fn apply_mul_s(t: DType, a: i64, b: i64) -> i64 {
    let product = (i128::from(a) * i128::from(b)) as i64;
    truncate(product, t.width())
}

/// `value` clipped to `[min_val, max_val]`, each read signed
/// (`apply_clip_s`).
pub(crate) fn apply_clip_s(
    operator: Operator,
    value: i64,
    min_val: i64,
    max_val: i64,
) -> Result<i64, Invalid> {
    if min_val > max_val {
        return Err(require(operator, "apply_clip_s: min_val <= max_val"));
    }
    Ok(value.max(min_val).min(max_val))
}

/// The 32-bit `value` clipped to `[min_val, max_val]`, each read unsigned
/// (`apply_clip_u<i32_t>`): `apply_max_u` and `apply_min_u` compare the
/// zero-extended bits, so a value whose sign bit is set reads as at least
/// `1 << 31`.
pub(crate) fn apply_clip_u32(
    operator: Operator,
    value: i64,
    min_val: i64,
    max_val: i64,
) -> Result<i64, Invalid> {
    let unsigned = |of: i64| zero_extend(of, 32);
    if unsigned(min_val) > unsigned(max_val) {
        return Err(require(operator, "apply_clip_u: min_val <= max_val"));
    }
    let above = if unsigned(value) >= unsigned(min_val) {
        value
    } else {
        min_val
    };
    Ok(if unsigned(above) < unsigned(max_val) {
        above
    } else {
        max_val
    })
}

/// `value * multiplier / 2^shift` rounded, with a 32-bit multiplier
/// (`apply_scale_32`): half rounds up, and with `double_round` a shift past
/// 31 rounds as if shifted by 31 and rounded, then shifted by the rest and
/// rounded again.
pub(crate) fn apply_scale_32(
    operator: Operator,
    value: i64,
    multiplier: i64,
    shift: i64,
    double_round: bool,
) -> Result<i64, Invalid> {
    if multiplier < 0 {
        return Err(require(operator, "apply_scale_32: multiplier >= 0"));
    }
    if !(2..=62).contains(&shift) {
        return Err(require(
            operator,
            "apply_scale_32: 2 <= shift && shift <= 62",
        ));
    }
    let half = 1i64 << (shift - 1);
    if !(-half..half).contains(&value) {
        return Err(require(
            operator,
            "apply_scale_32: value >= (-1 << (shift - 1)) && value < (1 << (shift - 1))",
        ));
    }
    let mut round = half;
    if double_round && shift > 31 {
        if value >= 0 {
            round += 1 << 30;
        } else {
            round -= 1 << 30;
        }
    }
    let result = (i128::from(value) * i128::from(multiplier) + i128::from(round)) >> shift;
    // The bound on `value` keeps the result within 32 bits.
    Ok(result as i64)
}

/// `value * multiplier / 2^shift` rounded, half up, with a 16-bit multiplier
/// (`apply_scale_16`), unpredictable where the result leaves 32 bits.
pub(crate) fn apply_scale_16(
    operator: Operator,
    value: i64,
    multiplier: i64,
    shift: i64,
) -> Result<i64, Invalid> {
    if multiplier < 0 {
        return Err(require(operator, "apply_scale_16: multiplier >= 0"));
    }
    if !(2..=62).contains(&shift) {
        return Err(require(
            operator,
            "apply_scale_16: 2 <= shift && shift <= 62",
        ));
    }
    let round = 1i128 << (shift - 1);
    let result = (i128::from(value) * i128::from(multiplier) + round) >> shift;
    if !(i128::from(i32::MIN)..=i128::from(i32::MAX)).contains(&result) {
        return Err(require(
            operator,
            "apply_scale_16: result >= minimum<int32_t> && result <= maximum<int32_t>",
        ));
    }
    Ok(result as i64)
}
