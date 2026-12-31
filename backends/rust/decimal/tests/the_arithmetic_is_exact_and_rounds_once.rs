// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The arithmetic of decimals is exact, and rounds once where an operation
//! names how (docs/adr/0162, D2 to D4 and D7): each operation of
//! `sce_decimal::exact` on the values that take each of its branches, and the
//! typed operations a Rust unit calls.

use core::cmp::Ordering;

use sce_decimal::exact;
use sce_decimal::{
    compare, difference, from_integer, negate, product, quantize, rounding_product,
    rounding_quotient, store, sum, to_decimal, to_float32, to_float64, to_integer, Decimal,
    Decimal128, Decimal32, Decimal64, Failure, Rounding,
};

/// `10^38 - 1`, the largest coefficient.
const MOST: i128 = 99_999_999_999_999_999_999_999_999_999_999_999_999;

/// The same answer under each mode, in the order of their carriers.
fn under_each_mode(
    answer: impl Fn(Rounding) -> Result<i128, Failure>,
) -> [Result<i128, Failure>; 5] {
    Rounding::ALL.map(answer)
}

#[test]
fn the_default_of_a_decimal_is_zero() {
    assert_eq!(Decimal32::<9, 2>::default().coefficient(), 0);
    assert_eq!(Decimal64::<18, 2>::default().coefficient(), 0);
    assert_eq!(Decimal128::<38, 25>::default().coefficient(), 0);
}

#[test]
fn a_sum_is_exact_at_the_larger_scale() {
    // 0.1 + 0.2 is 0.3.
    assert_eq!(exact::sum(1, 1, 2, 1, 2), Ok(3));
    // 2.5 + 2.50 is 5.00.
    assert_eq!(exact::sum(25, 1, 250, 2, 4), Ok(500));
    // Of two signs, the larger magnitude's sign: -2.50 + 100 is 97.50, and
    // 2.50 + -100 is -97.50.
    assert_eq!(exact::sum(-250, 2, 100, 0, 5), Ok(9750));
    assert_eq!(exact::sum(250, 2, -100, 0, 5), Ok(-9750));
    // -3.00 + 1 is -2.00: the first operand is the larger.
    assert_eq!(exact::sum(-300, 2, 1, 0, 5), Ok(-200));
    // 10^37 + (-10^37 + 0.5) is 0.5.
    assert_eq!(
        exact::sum(10_i128.pow(37), 0, -(10_i128.pow(38) - 5), 1, 1),
        Ok(5)
    );
}

#[test]
fn a_sum_past_its_precision_is_overflow_and_no_intermediate_overflows() {
    assert_eq!(exact::sum(99, 0, 1, 0, 2), Err(Failure::Overflow));
    // `decimal(38, 0)` aligned to scale 1 passes 128 bits; the sum is still
    // judged, as overflow, not wrapped.
    assert_eq!(exact::sum(MOST, 0, -MOST, 1, 38), Err(Failure::Overflow));
    assert_eq!(exact::sum(MOST, 0, MOST, 38, 38), Err(Failure::Overflow));
    assert_eq!(exact::sum(-MOST, 0, -MOST, 0, 38), Err(Failure::Overflow));
}

#[test]
fn a_difference_is_the_sum_of_the_negated_subtrahend() {
    assert_eq!(exact::difference(25, 1, 250, 2, 3), Ok(0));
    assert_eq!(exact::difference(1, 0, -1, 0, 1), Ok(2));
    assert_eq!(
        exact::difference(-MOST, 0, MOST, 0, 38),
        Err(Failure::Overflow)
    );
}

#[test]
fn a_product_is_exact_at_the_sum_of_the_scales() {
    // 2.5 * 0.4 is 1.00.
    assert_eq!(exact::product(25, 4, 3), Ok(100));
    assert_eq!(exact::product(-3, 7, 2), Ok(-21));
    assert_eq!(exact::product(-3, -7, 2), Ok(21));
    assert_eq!(exact::product(0, -7, 1), Ok(0));
    assert_eq!(exact::product(-MOST, MOST, 38), Err(Failure::Overflow));
}

#[test]
fn a_comparison_is_the_order_of_the_numbers() {
    // 2.5 and 2.50 are one number.
    assert_eq!(exact::compare(25, 1, 250, 2), Ordering::Equal);
    assert_eq!(exact::compare(-1, 0, 0, 5), Ordering::Less);
    assert_eq!(exact::compare(1, 0, -1, 0), Ordering::Greater);
    // -2.5 is above -2.51.
    assert_eq!(exact::compare(-25, 1, -251, 2), Ordering::Greater);
    // 5 is above 1.0, which compared unaligned would be 5 below 10.
    assert_eq!(exact::compare(5, 0, 10, 1), Ordering::Greater);
    assert_eq!(exact::compare(0, 0, 0, 38), Ordering::Equal);
    assert_eq!(exact::compare(MOST, 0, MOST, 38), Ordering::Greater);
}

#[test]
fn a_quantize_to_more_digits_is_exact() {
    assert_eq!(exact::quantize(25, 1, 3, Rounding::TiesToEven, 5), Ok(2500));
    assert_eq!(exact::quantize(-25, 1, 1, Rounding::TowardZero, 2), Ok(-25));
    assert_eq!(
        exact::quantize(MOST, 0, 1, Rounding::TiesToEven, 38),
        Err(Failure::Overflow)
    );
}

#[test]
fn a_quantize_to_fewer_digits_rounds_once_by_each_mode() {
    // 9.99 to one digit is 10.0 under ties_to_even: the rounding carries.
    assert_eq!(exact::quantize(999, 2, 1, Rounding::TiesToEven, 3), Ok(100));
    assert_eq!(
        exact::quantize(999, 2, 1, Rounding::TiesToEven, 2),
        Err(Failure::Overflow)
    );
    // 2.5 and -2.5 to an integer, by ties_to_even, ties_to_away,
    // toward_positive, toward_negative and toward_zero.
    assert_eq!(
        under_each_mode(|mode| exact::quantize(25, 1, 0, mode, 1)),
        [Ok(2), Ok(3), Ok(3), Ok(2), Ok(2)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::quantize(-25, 1, 0, mode, 1)),
        [Ok(-2), Ok(-3), Ok(-2), Ok(-3), Ok(-2)]
    );
    // 3.5 goes to the even 4.
    assert_eq!(exact::quantize(35, 1, 0, Rounding::TiesToEven, 1), Ok(4));
    // 2.45 and -2.45 to one digit: a tie at 2.4.
    assert_eq!(
        under_each_mode(|mode| exact::quantize(245, 2, 1, mode, 2)),
        [Ok(24), Ok(25), Ok(25), Ok(24), Ok(24)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::quantize(-245, 2, 1, mode, 2)),
        [Ok(-24), Ok(-25), Ok(-24), Ok(-25), Ok(-24)]
    );
    // 2.46 and 2.44 are no tie.
    assert_eq!(
        under_each_mode(|mode| exact::quantize(246, 2, 1, mode, 2)),
        [Ok(25), Ok(25), Ok(25), Ok(24), Ok(24)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::quantize(244, 2, 1, mode, 2)),
        [Ok(24), Ok(24), Ok(25), Ok(24), Ok(24)]
    );
    // An exact value is no rounding under any mode.
    assert_eq!(
        under_each_mode(|mode| exact::quantize(-2400, 3, 1, mode, 2)),
        [Ok(-24), Ok(-24), Ok(-24), Ok(-24), Ok(-24)]
    );
}

#[test]
fn a_rounding_past_nineteen_digits_reads_every_digit_it_sheds() {
    // 38 digits shed in two steps of at most 19.
    assert_eq!(exact::quantize(MOST, 38, 0, Rounding::TiesToEven, 1), Ok(1));
    assert_eq!(exact::quantize(MOST, 38, 0, Rounding::TowardZero, 1), Ok(0));
    let half = 5 * 10_i128.pow(37);
    // 0.5 exactly is a tie; one unit more, in the digits the first step
    // shed, is above it.
    assert_eq!(exact::quantize(half, 38, 0, Rounding::TiesToEven, 1), Ok(0));
    assert_eq!(exact::quantize(half, 38, 0, Rounding::TiesToAway, 1), Ok(1));
    assert_eq!(
        exact::quantize(half + 1, 38, 0, Rounding::TiesToEven, 1),
        Ok(1)
    );
    assert_eq!(
        exact::quantize(half - 1, 38, 0, Rounding::TiesToAway, 1),
        Ok(0)
    );
    assert_eq!(
        exact::quantize(1, 38, 0, Rounding::TowardPositive, 1),
        Ok(1)
    );
    assert_eq!(
        exact::quantize(-1, 38, 0, Rounding::TowardNegative, 1),
        Ok(-1)
    );
}

#[test]
fn a_product_is_rounded_once() {
    // 1.005 * 1.1 is 1.1055, which is 1.11; rounding the operand first gives
    // 1.10.
    assert_eq!(
        exact::rounding_product(1005, 3, 11, 1, 2, Rounding::TiesToEven, 3),
        Ok(111)
    );
    // Two and a half percent of 123.45 is 3.08625, rounded to cents 3.09.
    assert_eq!(
        exact::rounding_product(25, 3, 12345, 2, 2, Rounding::TiesToEven, 9),
        Ok(309)
    );
    // At a scale no smaller than the product's, the product is exact.
    assert_eq!(
        exact::rounding_product(25, 1, 4, 1, 3, Rounding::TowardZero, 5),
        Ok(1000)
    );
    assert_eq!(
        exact::rounding_product(-25, 1, 4, 1, 3, Rounding::TowardZero, 5),
        Ok(-1000)
    );
}

#[test]
fn a_rounded_product_past_its_precision_is_overflow() {
    // Past 38 digits before the scale is reached.
    assert_eq!(
        exact::rounding_product(MOST, 0, MOST, 0, 0, Rounding::TiesToEven, 38),
        Err(Failure::Overflow)
    );
    // Past 38 digits after one digit is shed.
    assert_eq!(
        exact::rounding_product(MOST, 0, MOST, 1, 0, Rounding::TowardZero, 38),
        Err(Failure::Overflow)
    );
    // Within 38 digits, past the result's precision.
    assert_eq!(
        exact::rounding_product(99, 1, 99, 1, 1, Rounding::TiesToEven, 2),
        Err(Failure::Overflow)
    );
    // The product of two coefficients of 38 digits, 76 digits, shed to
    // 38: (10^38 - 1)^2 / 10^38 is 10^38 - 2 and a remainder above half.
    assert_eq!(
        exact::rounding_product(MOST, 19, MOST, 19, 0, Rounding::TiesToEven, 38),
        Ok(MOST - 1)
    );
}

#[test]
fn a_quotient_is_rounded_once_by_long_division() {
    // 1 / 3 to two digits.
    assert_eq!(
        under_each_mode(|mode| exact::rounding_quotient(1, 0, 3, 0, 2, mode, 3)),
        [Ok(33), Ok(33), Ok(34), Ok(33), Ok(33)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::rounding_quotient(-1, 0, 3, 0, 2, mode, 3)),
        [Ok(-33), Ok(-33), Ok(-33), Ok(-34), Ok(-33)]
    );
    // 1 / 8 is 0.125, a tie at two digits; and of the other sign.
    assert_eq!(
        under_each_mode(|mode| exact::rounding_quotient(1, 0, 8, 0, 2, mode, 3)),
        [Ok(12), Ok(13), Ok(13), Ok(12), Ok(12)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::rounding_quotient(1, 0, -8, 0, 2, mode, 3)),
        [Ok(-12), Ok(-13), Ok(-12), Ok(-13), Ok(-12)]
    );
    // 7 / 2 is 3.5: the dividend passes the divisor before a digit is taken.
    assert_eq!(
        exact::rounding_quotient(7, 0, 2, 0, 1, Rounding::TiesToEven, 3),
        Ok(35)
    );
    // 0.01 / 0.3 is 0.0333..., at three digits 0.033.
    assert_eq!(
        exact::rounding_quotient(1, 2, 3, 1, 3, Rounding::TiesToEven, 4),
        Ok(33)
    );
    // A divisor aligned past 38 digits: 1 / (10^38 - 1) at scale 38 is
    // 10^-38 and a little, so 1 unit, or 2 rounded up.
    assert_eq!(
        exact::rounding_quotient(1, 0, MOST, 0, 38, Rounding::TiesToEven, 38),
        Ok(1)
    );
    assert_eq!(
        exact::rounding_quotient(1, 0, MOST, 0, 38, Rounding::TowardPositive, 38),
        Ok(2)
    );
}

#[test]
fn a_quotient_by_zero_or_past_its_precision_fails_by_name() {
    assert_eq!(
        exact::rounding_quotient(1, 0, 0, 0, 2, Rounding::TiesToEven, 3),
        Err(Failure::DivideByZero)
    );
    // The quotient of the dividend alone passes the precision.
    assert_eq!(
        exact::rounding_quotient(MOST, 0, 1, 0, 0, Rounding::TiesToEven, 2),
        Err(Failure::Overflow)
    );
    // It passes it at a digit the division takes.
    assert_eq!(
        exact::rounding_quotient(99, 0, 1, 0, 1, Rounding::TiesToEven, 2),
        Err(Failure::Overflow)
    );
    // It reaches the precision only by its rounding: 99.95 to one digit.
    assert_eq!(
        exact::rounding_quotient(9995, 2, 1, 0, 1, Rounding::TiesToAway, 3),
        Err(Failure::Overflow)
    );
}

#[test]
fn a_binary_number_is_made_a_decimal_from_its_exact_value() {
    // A zero of either sign is 0.
    assert_eq!(
        exact::from_binary(true, 0, -1074, 2, Rounding::TowardNegative, 5),
        Ok(0)
    );
    // 3 * 2^2 at scale 2.
    assert_eq!(
        exact::from_binary(false, 3, 2, 2, Rounding::TiesToEven, 5),
        Ok(1200)
    );
    assert_eq!(
        exact::from_binary(true, 3, 2, 2, Rounding::TiesToEven, 5),
        Ok(-1200)
    );
    // The binary64 nearest 0.1 is 0.1000000000000000055511151231257827...
    let (negative, significand, exponent) = (false, 7_205_759_403_792_794, -56);
    assert_eq!(
        exact::from_binary(
            negative,
            significand,
            exponent,
            20,
            Rounding::TiesToEven,
            38
        ),
        Ok(10_000_000_000_000_000_555)
    );
    assert_eq!(
        exact::from_binary(
            negative,
            significand,
            exponent,
            20,
            Rounding::TowardPositive,
            38
        ),
        Ok(10_000_000_000_000_000_556)
    );
    // The least binary64, 2^-1074, is below half a unit at every scale.
    assert_eq!(
        under_each_mode(|mode| exact::from_binary(false, 1, -1074, 38, mode, 1)),
        [Ok(0), Ok(0), Ok(1), Ok(0), Ok(0)]
    );
    assert_eq!(
        under_each_mode(|mode| exact::from_binary(true, 1, -1074, 38, mode, 1)),
        [Ok(0), Ok(0), Ok(0), Ok(-1), Ok(0)]
    );
}

#[test]
fn a_binary_number_past_the_precision_is_overflow() {
    assert_eq!(
        exact::from_binary(false, 1, 127, 0, Rounding::TiesToEven, 38),
        Err(Failure::Overflow)
    );
    assert_eq!(
        exact::from_binary(false, u64::MAX, 100, 0, Rounding::TiesToEven, 38),
        Err(Failure::Overflow)
    );
    // 0.5 at scale 38 is 5 10^37, past one digit.
    assert_eq!(
        exact::from_binary(false, 1, -1, 38, Rounding::TiesToEven, 1),
        Err(Failure::Overflow)
    );
}

#[test]
fn a_mode_is_carried_by_its_number() {
    for mode in Rounding::ALL {
        assert_eq!(Rounding::from_carrier(mode.carrier()), Some(mode));
    }
    assert_eq!(Rounding::TowardZero.carrier(), 4);
    assert_eq!(Rounding::from_carrier(5), None);
}

#[test]
fn a_value_holds_its_type() {
    type Amount = Decimal32<9, 2>;
    assert_eq!(Amount::PRECISION, 9);
    assert_eq!(Amount::SCALE, 2);
    assert_eq!(
        Amount::from_coefficient(999_999_999).map(Decimal::coefficient),
        Some(999_999_999)
    );
    assert_eq!(Amount::from_coefficient(1_000_000_000), None);
    assert_eq!(Amount::ZERO.coefficient(), 0);
    assert_eq!(
        Decimal64::<18, 0>::from_coefficient(-1).map(Decimal::coefficient),
        Some(-1)
    );
    assert_eq!(
        Decimal128::<38, 38>::from_coefficient(MOST).map(Decimal::coefficient),
        Some(MOST)
    );
    assert_eq!(Decimal128::<38, 38>::from_coefficient(MOST + 1), None);
}

#[test]
fn the_typed_operations_call_the_one_arithmetic() {
    let amount: Decimal32<9, 2> = "2.50".parse().expect("a canonical text");
    let rate: Decimal32<5, 3> = "0.025".parse().expect("a canonical text");
    let total: Decimal64<11, 3> = sum(amount, rate).expect("within its type");
    assert_eq!(total.to_string(), "2.525");
    let less: Decimal64<11, 3> = difference(amount, rate).expect("within its type");
    assert_eq!(less.to_string(), "2.475");
    let times: Decimal64<14, 5> = product(amount, rate).expect("within its type");
    assert_eq!(times.to_string(), "0.06250");
    let cents: Decimal32<9, 2> =
        rounding_product(amount, rate, Rounding::TiesToEven).expect("within its type");
    assert_eq!(cents.to_string(), "0.06");
    let share: Decimal32<9, 2> =
        rounding_quotient(amount, rate, Rounding::TiesToEven).expect("within its type");
    assert_eq!(share.to_string(), "100.00");
    let whole: Decimal32<8, 0> = quantize(amount, Rounding::TiesToAway).expect("within its type");
    assert_eq!(whole.to_string(), "3");
    assert_eq!(negate(amount).to_string(), "-2.50");
    assert_eq!(compare(amount, rate), Ordering::Greater);
    let wider: Decimal64<12, 4> = store(amount).expect("within its type");
    assert_eq!(wider.to_string(), "2.5000");
    let narrow: Result<Decimal32<3, 2>, Failure> =
        store(Decimal32::<5, 2>::from_coefficient(10_000).expect("a value"));
    assert_eq!(narrow, Err(Failure::Overflow));
    let seven: Decimal32<5, 2> = from_integer(7).expect("within its type");
    assert_eq!(seven.to_string(), "7.00");
    assert_eq!(
        from_integer::<Decimal32<5, 2>>(1000),
        Err(Failure::Overflow)
    );
    assert_eq!(
        from_integer::<Decimal128<38, 0>>(i128::MAX),
        Err(Failure::Overflow)
    );
    assert_eq!(
        to_integer(Decimal32::<5, 0>::from_coefficient(-42).expect("a value")),
        -42
    );
}

#[test]
fn a_change_of_radix_is_named_in_both_directions() {
    let tenth: Decimal32<1, 1> = "0.1".parse().expect("a canonical text");
    assert_eq!(to_float64(tenth).to_bits(), 0.1_f64.to_bits());
    assert_eq!(to_float32(tenth).to_bits(), 0.1_f32.to_bits());
    let back: Decimal32<1, 1> = to_decimal(0.1_f64, Rounding::TiesToEven).expect("within its type");
    assert_eq!(back, tenth);
    let narrow: Decimal32<1, 1> =
        to_decimal(0.1_f32, Rounding::TiesToEven).expect("within its type");
    assert_eq!(narrow, tenth);
    let zero: Decimal32<3, 2> = to_decimal(-0.0_f64, Rounding::TowardNegative).expect("zero");
    assert_eq!(zero.to_string(), "0.00");
    assert_eq!(
        to_decimal::<Decimal32<3, 2>, f64>(f64::NAN, Rounding::TiesToEven),
        Err(Failure::Precondition)
    );
    assert_eq!(
        to_decimal::<Decimal32<3, 2>, f32>(f32::NEG_INFINITY, Rounding::TiesToEven),
        Err(Failure::Precondition)
    );
    assert_eq!(
        to_decimal::<Decimal32<3, 2>, f64>(1e10, Rounding::TiesToEven),
        Err(Failure::Overflow)
    );
}
