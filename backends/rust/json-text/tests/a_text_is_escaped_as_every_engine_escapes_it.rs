// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A string is written into JSON text in one form on every engine (ARCHITECTURE.md, "JSON
//! Text"), and the Rust crates write it through this crate alone (docs/adr/0163, D13). The cases
//! are tests/json_text/string_escape.json, every engine's table, written here into a buffer this
//! frame lends, with no heap.

use sce_json_text::{write_escaped, write_quoted, Full, Measure, SliceSink};

const TABLE: &str = include_str!("../../../../tests/json_text/string_escape.json");

/// Room for the longest case of the table written whole, each byte escaped at most six times
/// over, and its quotes.
const ROOM: usize = 1024;

#[test]
fn every_case_of_the_shared_table_is_written_as_it_says() {
    let table: serde_json::Value = serde_json::from_str(TABLE).expect("the shared table is JSON");
    let cases = table["cases"].as_array().expect("the table has cases");
    // A floor, not an equality: a case added must not have to touch it, and a table that
    // stopped being read must not pass.
    assert!(cases.len() >= 8, "the table lost cases: {}", cases.len());
    for case in cases {
        let field = |key: &str| {
            case[key]
                .as_str()
                .unwrap_or_else(|| panic!("a case's {key} is a string: {case}"))
        };
        let (name, text, escaped) = (field("name"), field("text"), field("escaped"));

        let mut room = [0u8; ROOM];
        let mut body = SliceSink::new(&mut room);
        write_escaped(&mut body, text).expect("the room holds the case");
        assert_eq!(body.written(), escaped.as_bytes(), "{name}");

        let quoted = format!("\"{escaped}\"");
        let mut room = [0u8; ROOM];
        let mut whole = SliceSink::new(&mut room);
        write_quoted(&mut whole, text).expect("the room holds the case");
        assert_eq!(whole.written(), quoted.as_bytes(), "{name}: quoted");

        let mut measure = Measure::new();
        write_quoted(&mut measure, text).unwrap_or_else(|never| match never {});
        assert_eq!(measure.len(), quoted.len(), "{name}: measured");
    }
}

/// A text is measured exactly before it is written: a buffer of the measured length holds it,
/// and one byte less refuses the piece that does not fit, keeping only the pieces it took.
#[test]
fn a_buffer_of_the_measured_length_holds_the_text_and_one_byte_less_refuses_it() {
    let text = "k=\"v\"\n\u{1}";
    let written = br#""k=\"v\"\n\u0001""#;
    let mut measure = Measure::new();
    write_quoted(&mut measure, text).unwrap_or_else(|never| match never {});
    assert_eq!(measure.len(), written.len());

    let mut exact = vec![0u8; measure.len()];
    let mut sink = SliceSink::new(&mut exact);
    write_quoted(&mut sink, text).expect("the measured length holds the text");
    assert_eq!(sink.written(), &written[..]);

    let mut short = vec![0u8; measure.len() - 1];
    let mut sink = SliceSink::new(&mut short);
    assert_eq!(write_quoted(&mut sink, text), Err(Full));
    // The closing quotation mark is the piece that did not fit; every piece before it was taken.
    assert_eq!(sink.written(), &written[..written.len() - 1]);
}

/// An empty text is written as nothing, and quoted as two quotation marks.
#[test]
fn an_empty_text_is_two_quotation_marks() {
    let mut measure = Measure::new();
    write_escaped(&mut measure, "").unwrap_or_else(|never| match never {});
    assert!(measure.is_empty());
    let mut room = [0u8; 2];
    let mut sink = SliceSink::new(&mut room);
    write_quoted(&mut sink, "").expect("two bytes hold two quotation marks");
    assert_eq!(sink.written(), b"\"\"");
}
