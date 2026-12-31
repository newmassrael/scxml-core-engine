// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0162, step 4 of its order of work: what a machine that computes
//! with decimals answers, `decimal_till` of
//! `sce-build/tests/fixtures/decimal_machine/`. It is a fixture of the Rust
//! lane alone, the lane that serves a decimal ([`crate::checks`] says how such
//! a machine is held to what it does): `tests/decimal.rs` runs each check as a
//! test of its name, and the wasm32 module runs each by its name.
//!
//! A decimal is read from the machine's saved state, which writes it as its
//! canonical text (docs/adr/0162, D9): every digit its scale names.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, StateRefusal};
use sce_rust_runtime::{Engine, SceClock};
use serde_json::{json, Value};

use crate::checks::{ask, held, save, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::decimal_till_sm::DecimalTillPolicy as Policy;

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started till that has charged nothing.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// `cents` hundredths are charged.
fn charge(engine: &mut Engine<Policy>, cents: u32) {
    let data = json!({ "cents": cents }).to_string();
    send(engine, "charge.asked", &data);
}

/// The amount is split into `parts`.
fn split(engine: &mut Engine<Policy>, parts: u8) {
    let data = json!({ "parts": parts }).to_string();
    send(engine, "split.asked", &data);
}

/// `count` tenths are counted.
fn count(engine: &mut Engine<Policy>, count: usize) {
    for _ in 0..count {
        ask(engine, "tenth.counted");
    }
}

/// The variables `names` of what the machine holds, in their order.
fn of(engine: &Engine<Policy>, names: &[&str]) -> Value {
    let now = held(engine);
    names.iter().map(|name| now[*name].clone()).collect()
}

/// Two and a half percent of 3.00 is 0.075 and of 1.00 is 0.025: each is
/// rounded once, to the even hundredth. A rate rounded first to 0.02 or 0.03
/// would give 0.06 or 0.09 of the one.
pub fn two_and_a_half_percent_of_an_amount_is_rounded_once() {
    let mut engine = started();
    for (cents, amount, fee) in [
        (300, "3.00", "0.08"),
        (100, "1.00", "0.02"),
        (250, "2.50", "0.06"),
        (0, "0.00", "0.00"),
        (999_999_999, "9999999.99", "250000.00"),
    ] {
        charge(&mut engine, cents);
        assert_eq!(of(&engine, &["amount", "fee"]), json!([amount, fee]));
    }
    assert_eq!(held(&engine)["failures"], json!(0));
}

/// 950 tenths are 95.0, and are judged to have reached a target of 95.0. The
/// same tenths counted in a binary real are 94.99999999999888, which has not.
pub fn a_value_on_its_target_is_judged_on_the_target() {
    let mut engine = started();
    count(&mut engine, 949);
    ask(&mut engine, "target.judged");
    assert_eq!(
        of(&engine, &["total", "passed"]),
        json!(["94.9", 0]),
        "a tenth below the target is below it"
    );
    count(&mut engine, 1);
    ask(&mut engine, "target.judged");
    assert_eq!(
        of(&engine, &["total", "passed", "met", "near", "nearMet"]),
        json!(["95.0", 1, true, 94.999_999_999_998_88, false])
    );
}

/// Ten thousand tenths are one thousand, whatever the order they are added in;
/// in a binary real they are 1000.0000000001588.
pub fn ten_thousand_tenths_sum_to_one_thousand() {
    let mut engine = started();
    count(&mut engine, 10_000);
    assert_eq!(
        of(&engine, &["total", "near"]),
        json!(["1000.0", 1_000.000_000_000_158_8])
    );
}

/// An algorithm takes a decimal and one that may be absent, and answers each:
/// two and a half percent on 2.50 is 2.5625, and on a share of 0.62 is 0.6355,
/// each rounded once. An answer past nine digits raises error.execution and is
/// not written.
pub fn an_algorithm_takes_a_decimal_and_answers_one() {
    let mut engine = started();
    charge(&mut engine, 250);
    ask(&mut engine, "due.asked");
    assert_eq!(of(&engine, &["due", "left"]), json!(["2.56", null]));
    split(&mut engine, 4);
    ask(&mut engine, "due.asked");
    assert_eq!(of(&engine, &["due", "left"]), json!(["0.64", "1.88"]));

    let mut engine = started();
    charge(&mut engine, 999_999_999);
    ask(&mut engine, "due.asked");
    assert_eq!(
        of(&engine, &["due", "left", "failures"]),
        json!(["0.00", null, 1])
    );
}

/// A division by zero has no value (docs/adr/0099): it raises error.execution,
/// and the variable it was to be stored in keeps what it held, absent or not.
pub fn a_division_by_zero_raises_error_execution() {
    let mut engine = started();
    charge(&mut engine, 250);
    split(&mut engine, 0);
    assert_eq!(of(&engine, &["share", "failures"]), json!([null, 1]));
    split(&mut engine, 3);
    assert_eq!(of(&engine, &["share", "failures"]), json!(["0.83", 1]));
    split(&mut engine, 0);
    assert_eq!(of(&engine, &["share", "failures"]), json!(["0.83", 2]));
}

/// A value its variable cannot hold is not cut to it: a hundredth past the
/// largest amount raises error.execution, and neither variable of the block
/// it ends is written.
pub fn an_amount_past_its_type_raises_error_execution() {
    let mut engine = started();
    charge(&mut engine, 250);
    charge(&mut engine, 1_000_000_000);
    assert_eq!(
        of(&engine, &["amount", "fee", "failures"]),
        json!(["2.50", "0.06", 1])
    );
}

/// A machine restored from its saved state holds every decimal it saved, and a
/// state that writes one any other way than its canonical text is refused.
pub fn a_restored_machine_holds_every_decimal_it_saved() {
    let mut engine = started();
    charge(&mut engine, 250);
    split(&mut engine, 4);
    count(&mut engine, 3);
    let text = save(&engine).to_json();
    let read = |text: &str| {
        SavedState::from_json(text)
            .unwrap_or_else(|refusal| panic!("the saved text reads back: {refusal}"))
    };
    let mut restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &read(&text), SceClock::default(), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(save(&restored).to_json(), text);
    count(&mut restored, 1);
    assert_eq!(
        of(&restored, &["amount", "share", "total"]),
        json!(["2.50", "0.62", "0.4"])
    );

    for (canonical, other) in [
        ("\"0.62\"", "\"0.620\""),
        ("\"0.62\"", "\".62\""),
        ("\"0.62\"", "0.62"),
        ("\"2.50\"", "\"2.5\""),
        ("\"0.3\"", "\"-0.0\""),
    ] {
        assert!(text.contains(canonical), "{canonical} is saved: {text}");
        assert!(
            <Policy as PersistentPolicy>::judge(&read(&text.replace(canonical, other))).is_err(),
            "a state that writes {canonical} as {other} is taken"
        );
    }
}

/// The checks, each by its name, in the order docs/adr/0162 lists them.
pub const CHECKS: Checks = Checks::new(
    "the till that computes with decimals",
    &[
        (
            "two_and_a_half_percent_of_an_amount_is_rounded_once",
            two_and_a_half_percent_of_an_amount_is_rounded_once as fn(),
        ),
        (
            "a_value_on_its_target_is_judged_on_the_target",
            a_value_on_its_target_is_judged_on_the_target as fn(),
        ),
        (
            "ten_thousand_tenths_sum_to_one_thousand",
            ten_thousand_tenths_sum_to_one_thousand as fn(),
        ),
        (
            "an_algorithm_takes_a_decimal_and_answers_one",
            an_algorithm_takes_a_decimal_and_answers_one as fn(),
        ),
        (
            "a_division_by_zero_raises_error_execution",
            a_division_by_zero_raises_error_execution as fn(),
        ),
        (
            "an_amount_past_its_type_raises_error_execution",
            an_amount_past_its_type_raises_error_execution as fn(),
        ),
        (
            "a_restored_machine_holds_every_decimal_it_saved",
            a_restored_machine_holds_every_decimal_it_saved as fn(),
        ),
    ],
);
