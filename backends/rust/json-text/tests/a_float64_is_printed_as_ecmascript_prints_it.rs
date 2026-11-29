// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A finite binary64 is written into JSON text as ECMAScript's Number::toString writes it on
//! every engine (ARCHITECTURE.md, "JSON Number Text"), and the Rust crates write it through this
//! crate alone (docs/adr/0163, D13). The cases are tests/json_text/real_text.json, every
//! engine's table, written here into a buffer this frame lends, with no heap.

use sce_json_text::{write_f64, Measure, SliceSink};

const TABLE: &str = include_str!("../../../../tests/json_text/real_text.json");

/// `value` as the crate writes it, into a buffer of this frame.
fn written(value: f64) -> String {
    let mut room = [0u8; 64];
    let mut sink = SliceSink::new(&mut room);
    write_f64(&mut sink, value).expect("64 bytes hold every binary64's text");
    let text = String::from_utf8(sink.written().to_vec()).expect("a number's text is UTF-8");
    let mut measure = Measure::new();
    write_f64(&mut measure, value).unwrap_or_else(|never| match never {});
    assert_eq!(measure.len(), text.len(), "{text}: measured");
    text
}

#[test]
fn every_case_of_the_shared_table_is_written_as_it_says() {
    let table: serde_json::Value = serde_json::from_str(TABLE).expect("the shared table is JSON");
    let cases = table["cases"].as_array().expect("the table has cases");
    // A floor, not an equality: a case added must not have to touch it, and a table that
    // stopped being read must not pass.
    assert!(cases.len() >= 40, "the table lost cases: {}", cases.len());
    for case in cases {
        let field = |key: &str| {
            case[key]
                .as_str()
                .unwrap_or_else(|| panic!("a case's {key} is a string: {case}"))
        };
        let (name, bits, text) = (field("name"), field("bits"), field("text"));
        // The bits are the value: no parser of a number stands between the table and the writer.
        let value = f64::from_bits(u64::from_str_radix(bits, 16).expect("sixteen hex digits"));
        assert_eq!(written(value), text, "{name}");
    }
}

/// A value that is not finite is spelled as `String(x)` spells it; a JSON writer tests for one
/// before it calls the writer.
#[test]
fn a_value_that_is_not_finite_is_spelled_as_ecmascript_spells_it() {
    assert_eq!(written(f64::NAN), "NaN");
    assert_eq!(written(f64::INFINITY), "Infinity");
    assert_eq!(written(f64::NEG_INFINITY), "-Infinity");
}
