// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0149, D5 and docs/adr/0188, D1 to D6: a machine normalises the text
// an event hands it to NFC and to NFKC by the pinned Unicode data, and tests
// whether it is in either form and whether it is stabilised. Each normal form
// is written into a place the build proved holds it (the bound of the text
// times the growth of the form), and a third place the build could not prove
// is a checked store that refuses a form past its bound with error.execution.
//
// The machine is `sce-build/tests/fixtures/normal_forms/text_nfkc.scxml`, a
// fixture of the Rust lane alone: every other lane refuses the operations by
// name, so it is generated into the Rust tree by a generation of its own and
// replayed by no engine-neutral scenario. Every text below is written with
// escapes, and each expected form is the one the Unicode Character Database
// gives the code points named.

use sce_rust_runtime::Engine;
use sce_rust_scenarios::integration::static_datamodel::text_nfkc_sm::{
    TextNfkcPersist as _, TextNfkcPolicy,
};
use serde_json::{json, Value};

fn machine() -> Engine<TextNfkcPolicy> {
    let mut engine = Engine::new(TextNfkcPolicy::new());
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// Hand the machine `text`, run it to quiescence, and answer its variables as
/// it saves them.
fn given(engine: &mut Engine<TextNfkcPolicy>, text: &str) -> Value {
    engine.raise_external_by_name("text.given", &json!({ "text": text }).to_string());
    engine.step();
    let saved: Value = serde_json::from_str(&engine.save_at(0).expect("saves").to_json())
        .expect("a saved state is JSON");
    saved["variables"].clone()
}

/// The count `refused` holds, a number or its decimal text.
fn refused(variables: &Value) -> u64 {
    match &variables["refused"] {
        Value::Number(n) => n.as_u64().expect("a count"),
        Value::String(text) => text.parse().expect("a count's text"),
        other => panic!("`refused` is saved as a count: {other}"),
    }
}

/// A compatibility character is kept by NFC and replaced by NFKC: the
/// full-width A is in NFC and not in NFKC, and its NFKC fits the short place.
/// Turns red if `nfkc` normalises by the canonical data alone (`new_nfkc` in
/// backends/rust/regexp/src/normal.rs), or `is_nfkc` tests the canonical form.
#[test]
fn a_compatibility_character_is_kept_by_nfc_and_replaced_by_nfkc() {
    let mut engine = machine();
    let after = given(&mut engine, "\u{FF21}");
    assert_eq!(after["composed"], "\u{FF21}", "{after}");
    assert_eq!(after["compatible"], "A", "{after}");
    assert_eq!(after["short"], "A", "{after}");
    assert_eq!(after["in_nfc"], true, "{after}");
    assert_eq!(after["in_nfkc"], false, "{after}");
    assert_eq!(after["stabilized"], true, "{after}");
    assert_eq!(refused(&after), 0, "{after}");
}

/// A letter and a combining mark after it are composed by both forms, and the
/// decomposed text is in neither. Turns red if `nfc` decomposes
/// (`new_nfc` in backends/rust/regexp/src/normal.rs).
#[test]
fn a_decomposed_letter_is_composed_by_both_forms() {
    let mut engine = machine();
    let after = given(&mut engine, "e\u{301}");
    assert_eq!(after["composed"], "\u{E9}", "{after}");
    assert_eq!(after["compatible"], "\u{E9}", "{after}");
    assert_eq!(after["in_nfc"], false, "{after}");
    assert_eq!(after["in_nfkc"], false, "{after}");
}

/// The character NFKC grows the most at the pinned version, three bytes made
/// thirty-three, twenty-one times over: sixty-three bytes of text whose NFKC,
/// 693 bytes, is held whole in the place of 704 the build proved, while the
/// short place of sixteen refuses it with error.execution and keeps what it
/// held. Turns red if the build bounds an NFKC by less than eleven times its
/// text (`NFKC_GROWTH` in backends/rust/regexp/src/normal.rs, which the write
/// into the proven place stops the program past), or if the store into
/// `short` is made unchecked.
#[test]
fn the_longest_nfkc_is_held_in_its_proven_place_and_refused_by_a_shorter_one() {
    let mut engine = machine();
    let before = given(&mut engine, "\u{FF21}");
    assert_eq!(before["short"], "A", "{before}");
    let text = "\u{FDFA}".repeat(21);
    assert_eq!(text.len(), 63, "the text is within its bound of 64");
    let after = given(&mut engine, &text);
    let compatible = after["compatible"].as_str().expect("the NFKC is a text");
    assert_eq!(compatible.len(), 693, "{after}");
    assert_eq!(compatible.chars().count(), 21 * 18, "{after}");
    assert_eq!(after["composed"], text.as_str(), "NFC keeps the character");
    assert_eq!(
        after["short"], "A",
        "the refused store left its place: {after}"
    );
    assert_eq!(refused(&after), 1, "{after}");
}

/// A code point the pinned data leaves unassigned makes a text unstabilised,
/// and both forms keep it; a noncharacter is assigned to no character either,
/// and is stabilised all the same (docs/adr/0188, D3). Turns red if
/// `is_stabilized` reads the General_Category alone (the noncharacter test in
/// backends/rust/regexp/src/normal.rs), or reads no General_Category.
#[test]
fn an_unassigned_code_point_is_not_stabilized_and_a_noncharacter_is() {
    let mut engine = machine();
    let reserved = given(&mut engine, "a\u{378}");
    assert_eq!(reserved["stabilized"], false, "{reserved}");
    assert_eq!(reserved["composed"], "a\u{378}", "{reserved}");
    assert_eq!(reserved["compatible"], "a\u{378}", "{reserved}");
    let noncharacter = given(&mut engine, "a\u{FDD0}");
    assert_eq!(noncharacter["stabilized"], true, "{noncharacter}");
}
