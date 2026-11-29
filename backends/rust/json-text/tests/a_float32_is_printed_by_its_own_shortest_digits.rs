// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A binary32 is written into JSON text from the fewest digits that read back as the same
//! binary32, of that many the nearest, never from the digits of the binary64 that holds the same
//! value, and placed as ECMAScript places a number (docs/adr/0163, D9). The cases are
//! tests/json_text/float32_text.json, written here into a buffer this frame lends, with no heap;
//! and a sample of the binary32 patterns with every power of two is held to the definition.

use sce_json_text::{write_f32, write_f64, Measure, SliceSink};

const TABLE: &str = include_str!("../../../../tests/json_text/float32_text.json");

/// `value` as the crate writes it, into a buffer of this frame.
fn written(value: f32) -> String {
    let mut room = [0u8; 64];
    let mut sink = SliceSink::new(&mut room);
    write_f32(&mut sink, value).expect("64 bytes hold every binary32's text");
    let text = String::from_utf8(sink.written().to_vec()).expect("a number's text is UTF-8");
    let mut measure = Measure::new();
    write_f32(&mut measure, value).unwrap_or_else(|never| match never {});
    assert_eq!(measure.len(), text.len(), "{text}: measured");
    text
}

#[test]
fn a_float32_is_printed_by_its_own_shortest_digits() {
    let table: serde_json::Value = serde_json::from_str(TABLE).expect("the shared table is JSON");
    let cases = table["cases"].as_array().expect("the table has cases");
    // A floor, not an equality: a case added must not have to touch it, and a table that
    // stopped being read must not pass.
    assert!(cases.len() >= 30, "the table lost cases: {}", cases.len());
    for case in cases {
        let field = |key: &str| {
            case[key]
                .as_str()
                .unwrap_or_else(|| panic!("a case's {key} is a string: {case}"))
        };
        let (name, bits, text) = (field("name"), field("bits"), field("text"));
        // The bits are the value: no parser of a number stands between the table and the writer.
        let value = f32::from_bits(u32::from_str_radix(bits, 16).expect("eight hex digits"));
        assert_eq!(written(value), text, "{name}");
        let read: f32 = text.parse().expect("the text is a number");
        assert_eq!(read, value, "{name}: the text reads back as the value");
    }
}

/// The binary64 that holds a binary32's value has digits of its own, which are not the
/// binary32's.
#[test]
fn a_float32_is_not_printed_by_the_digits_of_the_binary64_that_holds_it() {
    for (value, own, binary64) in [
        (0.1f32, "0.1", "0.10000000149011612"),
        (f32::MAX, "3.4028235e+38", "3.4028234663852886e+38"),
        (1.0f32 / 3.0, "0.33333334", "0.3333333432674408"),
    ] {
        assert_eq!(written(value), own);
        let mut room = [0u8; 64];
        let mut sink = SliceSink::new(&mut room);
        write_f64(&mut sink, f64::from(value)).expect("64 bytes hold the text");
        assert_eq!(sink.written(), binary64.as_bytes());
    }
}

#[test]
fn a_float32_that_is_not_finite_is_spelled_as_ecmascript_spells_it() {
    assert_eq!(written(f32::NAN), "NaN");
    assert_eq!(written(f32::INFINITY), "Infinity");
    assert_eq!(written(f32::NEG_INFINITY), "-Infinity");
}

/// The decimal a number's text writes: its digits, sign, point and leading zeros left out, and
/// the exponent of the last digit. `0.00025` is `("25", -5)`, `1.5e+26` is `("15", 25)` and
/// `100` is `("100", 0)`.
fn decimal(text: &str) -> (String, i32) {
    let (mantissa, exponent) = match text.split_once('e') {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().expect("an exponent")),
        None => (text, 0),
    };
    let fraction = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').to_string();
    (
        digits,
        exponent - i32::try_from(fraction).expect("a short fraction"),
    )
}

/// Whether the decimal `significand * 10^last` reads back as `magnitude`.
fn reads_back(significand: u64, last: i32, magnitude: f32) -> bool {
    format!("{significand}e{last}").parse::<f32>() == Ok(magnitude)
}

/// Every printed text reads back as its value, and no decimal of one digit fewer does: the
/// nearest such decimal and its two neighbours are each read, which covers every one inside
/// the interval that reads as the value. The sample is every 65537th pattern, every power of
/// two and the subnormals at both ends.
#[test]
fn a_sampled_float32_is_printed_in_the_fewest_digits_that_read_back() {
    let strided = (0..=u32::MAX / 65_537).map(|step| step * 65_537);
    let powers = (1u32..255).map(|exponent| exponent << 23);
    let subnormals = [1u32, 2, 3, 0x007F_FFFF, 0x007F_FFFE];
    let mut checked = 0usize;
    for bits in strided.chain(powers).chain(subnormals) {
        let value = f32::from_bits(bits);
        if !value.is_finite() || value == 0.0 {
            continue;
        }
        let text = written(value);
        let read: f32 = text.parse().expect("the text is a number");
        assert_eq!(
            read.to_bits(),
            bits,
            "{text} does not read back as {bits:08x}"
        );

        let magnitude = value.abs();
        // The significant digits: a whole number's zeros past its digits are not among them.
        let count = decimal(&text).0.trim_end_matches('0').len();
        if count > 1 {
            // The nearest decimal of one digit fewer, exactly, from the binary64 that holds the
            // value, and the two beside it on the same grid.
            let nearest = format!("{:.*e}", count - 2, f64::from(magnitude));
            let (digits, last) = decimal(&nearest);
            let shorter: u64 = digits.parse().expect("at most eight digits");
            for candidate in [shorter - 1, shorter, shorter + 1] {
                assert!(
                    candidate == 0 || !reads_back(candidate, last, magnitude),
                    "{text} has {count} digits, and {candidate}e{last} reads back too"
                );
            }
        }
        checked += 1;
    }
    assert!(checked > 60_000, "the sample read only {checked} values");
}
