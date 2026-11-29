// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A decimal changes radix as the generated cases say (docs/adr/0162, D7 and
//! D13): `toFloat64` and `toFloat32` give the binary number nearest the
//! decimal, a tie to the even one, and `toDecimal` the binary number's exact
//! value rounded once by each mode.
//!
//! The cases are `binary_cases.txt`, printed by `gen_binary_cases.py` from the
//! exact values with Python's integers and `fractions.Fraction`, each rounding
//! also asked of Python's `decimal` module; `python3
//! backends/rust/decimal/tests/gen_binary_cases.py --check` holds the file to
//! the generator. The decimals and the binary64 values are drawn at the edges
//! (ties, the least and the largest values, subnormals, a NaN and the
//! infinities) and at random.

use sce_decimal::binary::{to_f32, to_f64};
use sce_decimal::{exact, Binary, Failure, Rounding};

const CASES: &str = include_str!("binary_cases.txt");

/// The answer `toDecimal` gives, as a case writes it: the coefficient,
/// `overflow` or `precondition`.
fn answered(parts: Option<(bool, u64, i32)>, scale: u32, precision: u32, carrier: u8) -> String {
    let mode = Rounding::from_carrier(carrier).expect("a carrier of a mode");
    match parts {
        None => "precondition".to_string(),
        Some((negative, significand, exponent)) => {
            match exact::from_binary(negative, significand, exponent, scale, mode, precision) {
                Ok(coefficient) => coefficient.to_string(),
                Err(Failure::Overflow) => "overflow".to_string(),
                Err(other) => format!("{other:?}"),
            }
        }
    }
}

fn number<T: std::str::FromStr>(field: &str, line: &str) -> T {
    field
        .parse()
        .unwrap_or_else(|_| panic!("{field:?} is no number in {line:?}"))
}

#[test]
fn a_decimal_changes_radix_as_the_cases_say() {
    let mut checked = [0usize; 4];
    for line in CASES.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields.as_slice() {
            ["to_float64", coefficient, scale, bits] => {
                let nearest = to_f64(number(coefficient, line), number(scale, line));
                assert_eq!(format!("{:016x}", nearest.to_bits()), *bits, "{line}");
                checked[0] += 1;
            }
            ["to_float32", coefficient, scale, bits] => {
                let nearest = to_f32(number(coefficient, line), number(scale, line));
                assert_eq!(format!("{:08x}", nearest.to_bits()), *bits, "{line}");
                checked[1] += 1;
            }
            ["to_decimal64", bits, scale, precision, mode, answer] => {
                let value =
                    f64::from_bits(u64::from_str_radix(bits, 16).expect("the bits of a binary64"));
                let given = answered(
                    value.parts(),
                    number(scale, line),
                    number(precision, line),
                    number(mode, line),
                );
                assert_eq!(given, *answer, "{line}");
                checked[2] += 1;
            }
            ["to_decimal32", bits, scale, precision, mode, answer] => {
                let value =
                    f32::from_bits(u32::from_str_radix(bits, 16).expect("the bits of a binary32"));
                let given = answered(
                    value.parts(),
                    number(scale, line),
                    number(precision, line),
                    number(mode, line),
                );
                assert_eq!(given, *answer, "{line}");
                checked[3] += 1;
            }
            _ => panic!("a case of no kind this test reads: {line:?}"),
        }
    }
    assert!(
        checked.iter().all(|&count| count >= 100),
        "each kind of case is drawn at least a hundred times: {checked:?}"
    );
}
