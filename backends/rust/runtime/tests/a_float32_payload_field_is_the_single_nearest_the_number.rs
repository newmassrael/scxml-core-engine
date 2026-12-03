// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//! A payload field a schema declares `float32` is the binary32 nearest the
//! number the payload carries (docs/SCE_ACCEPTED_SUBSET.md §2.15, "A 32-bit
//! real").
//!
//! The decimal is rounded once, correctly, into binary32 (docs/adr/0163, D9),
//! never through a binary64 first, and a number at or past the binary32
//! overflow threshold does not fit the field, as a whole number past its
//! width does not. `static_record_real32` holds the generated machine to the
//! same numbers; the cases here pin the reader itself, and
//! tests/json_text/float32_text.json's reading cases are the ones every reader
//! is held to.
#![cfg(feature = "std")]

use sce_rust_runtime::event_payload::{PayloadFields, RefusalCode};
use sce_rust_runtime::json::{parse, Value};

/// The shared table of how a binary32 is written and read.
const TABLE: &str = include_str!("../../../../tests/json_text/float32_text.json");

/// The reading cases the shared table holds, and the least of them a reader
/// that still reads the table finds.
const MIN_READING_CASES: usize = 10;

fn read(text: &str) -> Result<f32, String> {
    let data = format!("{{\"value\": {text}}}");
    PayloadFields::decode(&data)
        .map_err(|e| e.to_string())?
        .float32("value")
        .map_err(|e| e.to_string())
}

#[test]
fn a_number_lands_as_the_binary32_nearest_it() {
    assert_eq!(read("0.1"), Ok(0.1_f32));
    assert_eq!(f64::from(read("0.1").unwrap()), 0.100_000_001_490_116_12);
}

#[test]
fn a_whole_number_is_read_as_the_real_it_is() {
    assert_eq!(read("3"), Ok(3.0_f32));
}

#[test]
fn the_largest_single_fits() {
    // The double the shortest spelling of the largest single reads as.
    assert_eq!(read("3.4028234663852886e38"), Ok(f32::MAX));
}

#[test]
fn a_number_past_the_largest_single_does_not_fit_the_field() {
    for text in ["1e39", "-1e39", "3.5e38"] {
        let refusal = read(text).expect_err("past the range of a single");
        assert!(
            refusal.contains("does not fit the width its schema declares"),
            "{text}: {refusal}"
        );
    }
}

#[test]
fn every_reading_case_of_the_shared_table_is_read_as_it_says() {
    let table = parse(TABLE).expect("the shared table is JSON");
    let Some(Value::Array(cases)) = table.member("reading") else {
        panic!("the shared table has its reading cases");
    };
    let text_of = |case: &Value, key: &str| match case.member(key) {
        Some(Value::Text(text)) => Some(text.clone()),
        _ => None,
    };
    for case in cases {
        let name = text_of(case, "name").expect("each case is named");
        let text = text_of(case, "text").expect("each case has its text");
        let read = PayloadFields::decode(&format!("{{\"value\": {text}}}"))
            .expect("one JSON object")
            .float32("value");
        match (text_of(case, "bits"), text_of(case, "refused")) {
            (Some(bits), None) => {
                let bits = u32::from_str_radix(&bits, 16).expect("eight hex digits");
                let value = read.unwrap_or_else(|refusal| panic!("{name}: refused: {refusal}"));
                assert_eq!(value.to_bits(), bits, "{name}: {text}");
            }
            (None, Some(code)) => {
                let refusal = read.expect_err(&name);
                assert_eq!(
                    Some(refusal.code()),
                    RefusalCode::from_name(&code),
                    "{name}"
                );
            }
            _ => panic!("{name}: a case gives the bits it reads to or the code it is refused by"),
        }
    }
    assert!(
        cases.len() >= MIN_READING_CASES,
        "the table produced only {} reading case(s)",
        cases.len()
    );
}

#[test]
fn a_decimal_near_a_midpoint_is_rounded_once() {
    // Through a binary64 the text is the midpoint of 1 and the binary32 after
    // it, which rounds to the even one, 1.
    assert_eq!(
        read("1.000000059604644775390625000001").map(f32::to_bits),
        Ok(0x3F80_0001)
    );
}

#[test]
fn the_shortest_spelling_of_the_largest_single_is_read_as_it() {
    assert_eq!(read("3.4028235e38"), Ok(f32::MAX));
    assert_eq!(read("-3.4028235e38"), Ok(-f32::MAX));
}

#[test]
fn a_truth_value_is_not_a_number() {
    let data = r#"{"value": true}"#;
    let refusal = PayloadFields::decode(data)
        .unwrap()
        .float32("value")
        .expect_err("a truth value");
    assert!(refusal.reason().contains("is not a number"), "{refusal}");
}
