// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A decimal has one text, its canonical spelling, and the reader takes that
//! spelling and nothing else (docs/adr/0162, D9).

use sce_decimal::{coefficient_of, Decimal, Decimal128, Decimal32, Decimal64, TextRefused};

/// The coefficient `text` reads as at `decimal(9, 2)`.
fn amount(text: &str) -> Result<i128, TextRefused> {
    text.parse::<Decimal32<9, 2>>().map(Decimal::coefficient)
}

#[test]
fn a_value_is_written_as_its_coefficient_at_its_scale() {
    let written = |coefficient: i128| {
        Decimal32::<9, 2>::from_coefficient(coefficient)
            .expect("a value")
            .to_string()
    };
    assert_eq!(written(250), "2.50");
    assert_eq!(written(-250), "-2.50");
    assert_eq!(written(0), "0.00");
    assert_eq!(written(5), "0.05");
    assert_eq!(written(-999_999_999), "-9999999.99");
    assert_eq!(
        Decimal32::<4, 1>::from_coefficient(950)
            .expect("a value")
            .to_string(),
        "95.0"
    );
    assert_eq!(
        Decimal32::<5, 3>::from_coefficient(25)
            .expect("a value")
            .to_string(),
        "0.025"
    );
    assert_eq!(
        Decimal32::<5, 0>::from_coefficient(7)
            .expect("a value")
            .to_string(),
        "7"
    );
    assert_eq!(Decimal32::<5, 0>::ZERO.to_string(), "0");
    let least = Decimal128::<38, 38>::from_coefficient(-1).expect("a value");
    assert_eq!(
        least.to_string(),
        "-0.00000000000000000000000000000000000001"
    );
}

/// A build, which has the parameters of a type as numbers, reads a text as the
/// type itself does.
#[test]
fn a_text_is_read_by_the_parameters_of_its_type() {
    for text in [
        "2.50",
        "-9999999.99",
        "0.00",
        "-0.00",
        "2.5",
        "10000000.00",
        "",
    ] {
        assert_eq!(coefficient_of(text, 9, 2), amount(text), "`{text}`");
    }
    assert_eq!(coefficient_of("7", 1, 0), Ok(7));
    assert_eq!(coefficient_of("0.7", 1, 1), Ok(7));
    assert_eq!(coefficient_of("10", 1, 0), Err(TextRefused::OutOfRange));
}

/// A constant of a generated unit is made where it is declared, of each carrier,
/// at either end of its type.
#[test]
fn a_constant_is_the_value_of_its_coefficient() {
    const RATE: Decimal32<4, 3> = Decimal32::constant(-25);
    const MOST: Decimal32<9, 0> = Decimal32::constant(999_999_999);
    const LONG: Decimal64<18, 2> = Decimal64::constant(-999_999_999_999_999_999);
    const LEAST: Decimal128<38, 38> =
        Decimal128::constant(-99_999_999_999_999_999_999_999_999_999_999_999_999);
    assert_eq!(RATE.to_string(), "-0.025");
    assert_eq!(MOST.to_string(), "999999999");
    assert_eq!(LONG.to_string(), "-9999999999999999.99");
    assert_eq!(
        LEAST.to_string(),
        "-0.99999999999999999999999999999999999999"
    );
}

/// Where a constant is evaluated while a crate is built, this is a compile error.
#[test]
#[should_panic(expected = "a constant's coefficient has at most the digits")]
fn a_constant_past_its_type_is_not_made() {
    let _ = Decimal32::<9, 2>::constant(1_000_000_000);
}

#[test]
fn the_canonical_text_is_read_back_to_its_value() {
    for coefficient in [0, 1, -1, 5, 250, -250, 999_999_999, -999_999_999] {
        let value = Decimal32::<9, 2>::from_coefficient(coefficient).expect("a value");
        assert_eq!(amount(&value.to_string()), Ok(coefficient));
    }
    let most = 99_999_999_999_999_999_999_999_999_999_999_999_999_i128;
    for coefficient in [most, -most, 1, -1] {
        let fraction = Decimal128::<38, 38>::from_coefficient(coefficient).expect("a value");
        assert_eq!(
            fraction.to_string().parse::<Decimal128<38, 38>>(),
            Ok(fraction)
        );
        let integer = Decimal128::<38, 0>::from_coefficient(coefficient).expect("a value");
        assert_eq!(
            integer.to_string().parse::<Decimal128<38, 0>>(),
            Ok(integer)
        );
    }
}

#[test]
fn every_other_spelling_is_refused() {
    for text in [
        "2.5", "2.500", "+2.50", "02.50", "-0.00", ".50", "2.", "2.5e1", "2.50e0", " 2.50",
        "2.50 ", "", "-", "--2.50", "2,50", "0x10", "2.5O", "1e3",
    ] {
        assert_eq!(amount(text), Err(TextRefused::NotCanonical), "{text:?}");
    }
    assert_eq!(
        "7.0".parse::<Decimal32<5, 0>>(),
        Err(TextRefused::NotCanonical)
    );
    assert_eq!(
        "7.".parse::<Decimal32<5, 0>>(),
        Err(TextRefused::NotCanonical)
    );
    assert_eq!(
        "-0".parse::<Decimal32<5, 0>>(),
        Err(TextRefused::NotCanonical)
    );
}

#[test]
fn a_number_past_the_type_is_out_of_range() {
    assert_eq!(amount("10000000.00"), Err(TextRefused::OutOfRange));
    assert_eq!(amount("-10000000.00"), Err(TextRefused::OutOfRange));
    assert_eq!(amount("9999999.99"), Ok(999_999_999));
    assert_eq!(
        "1".parse::<Decimal32<1, 1>>(),
        Err(TextRefused::NotCanonical)
    );
    assert_eq!(
        "1.0".parse::<Decimal32<1, 1>>(),
        Err(TextRefused::OutOfRange)
    );
    assert_eq!(
        "123456789012345678901234567890123456789".parse::<Decimal128<38, 0>>(),
        Err(TextRefused::OutOfRange)
    );
}

#[test]
fn a_refusal_says_what_was_refused() {
    assert_eq!(
        TextRefused::NotCanonical.to_string(),
        "is not the canonical text of a decimal of the type's scale"
    );
    assert_eq!(
        TextRefused::OutOfRange.to_string(),
        "is past the largest value of the decimal's type"
    );
}
