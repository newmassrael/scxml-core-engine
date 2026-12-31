// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0162, step 5 of its order of work: how a machine's decimals cross
//! as texts, `decimal_order` of `sce-build/tests/fixtures/decimal_machine/`. It
//! is a fixture of the Rust lane alone, the lane that serves a decimal
//! ([`crate::checks`] says how such a machine is held to what it does):
//! `tests/decimal_order.rs` runs each check as a test of its name, and the
//! wasm32 module runs each by its name.
//!
//! What the machine sends arrives as an event of its own, so what the writer
//! wrote is what the strict reader took: `said`, `saidOff` and `rate` hold it.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, StateRefusal};
use sce_rust_runtime::{Engine, SceClock};
use serde_json::{json, Value};

use crate::checks::{ask, held, save, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::decimal_order_sm::DecimalOrderPolicy as Policy;

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine that was asked no price.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// Three of 2.50, 0.25 taken off, with two extras.
fn an_order() -> Value {
    json!({ "unit": "2.50", "quantity": 3, "off": "0.25", "extras": ["1.00", "0.05"] })
}

fn place(engine: &mut Engine<Policy>, order: &Value) {
    send(engine, "order.placed", &order.to_string());
}

/// The variables `names` of what the machine holds, in their order.
fn of(engine: &Engine<Policy>, names: &[&str]) -> Value {
    let now = held(engine);
    names.iter().map(|name| now[*name].clone()).collect()
}

/// A decimal, one that may be absent and a list of them are read from a
/// payload, and what is computed of them is sent and read again: the total in a
/// field of one more digit, and a literal in a field that holds it.
pub fn a_decimal_is_read_and_sent_as_its_canonical_text() {
    let mut engine = started();
    place(&mut engine, &an_order());
    assert_eq!(
        of(&engine, &["unit", "off", "extras", "total"]),
        json!(["2.50", "0.25", 2, "7.25"])
    );
    assert_eq!(
        of(&engine, &["said", "saidOff", "rate", "errors"]),
        json!(["7.25", "0.25", "0.025", 0])
    );

    // An amount below zero, and a field that is absent.
    let order = json!({ "unit": "0.01", "quantity": 0, "off": "3.00", "extras": [] });
    place(&mut engine, &order);
    assert_eq!(
        of(&engine, &["total", "said", "extras"]),
        json!(["-3.00", "-3.00", 0])
    );
    let order = json!({ "unit": "99999.99", "quantity": 1, "off": null, "extras": [] });
    place(&mut engine, &order);
    assert_eq!(
        of(&engine, &["off", "said", "saidOff", "errors"]),
        json!([null, "99999.99", null, 0])
    );
}

/// A delivery that spells a decimal any other way than its canonical text, or
/// as a JSON number, is refused whole: no variable is written, the present
/// field, the one that may be absent and an element of the list alike.
pub fn a_delivery_that_spells_a_decimal_another_way_is_refused_whole() {
    let mut engine = started();
    let refused = [
        ("unit", json!(2.5)),
        ("unit", json!(2)),
        ("unit", json!("2.5")),
        ("unit", json!("2.500")),
        ("unit", json!("+2.50")),
        ("unit", json!("02.50")),
        ("unit", json!("-0.00")),
        ("unit", json!(".50")),
        ("unit", json!("2.50 ")),
        ("unit", json!("100000.00")),
        ("unit", json!(null)),
        ("off", json!("0.2")),
        ("off", json!(0.25)),
        ("extras", json!(["1.00", "0.5"])),
        ("extras", json!(["1000.00"])),
    ];
    for (at, (field, spelled)) in refused.iter().enumerate() {
        let mut order = an_order();
        order[*field] = spelled.clone();
        place(&mut engine, &order);
        assert_eq!(
            of(&engine, &["unit", "total", "said", "errors"]),
            json!(["0.00", "0.00", null, at + 1]),
            "`{field}` is {spelled}"
        );
    }
}

/// A delivery that lacks a field a later revision of its schema added reads the
/// field's default, a decimal's canonical text, and an optional decimal that
/// declares none reads absent; a field the delivery carries is read as it came.
pub fn a_decimal_a_later_revision_added_is_read_at_its_default() {
    let mut engine = started();
    assert_eq!(
        of(&engine, &["fee", "tip", "refund"]),
        json!(["0.00", null, "1.00"])
    );
    place(&mut engine, &an_order());
    assert_eq!(
        of(&engine, &["fee", "tip", "refund", "errors"]),
        json!(["1.50", "-0.25", null, 0])
    );

    let mut priced = json!({
        "total": "1.00", "off": null, "rate": "0.000",
        "fee": "2.00", "tip": null, "refund": "0.10"
    });
    send(&mut engine, "order.priced", &priced.to_string());
    assert_eq!(
        of(&engine, &["fee", "tip", "refund", "errors"]),
        json!(["2.00", null, "0.10", 0])
    );
    // What it carries is held to its type, whatever its default.
    priced["fee"] = json!("1.5");
    send(&mut engine, "order.priced", &priced.to_string());
    assert_eq!(of(&engine, &["fee", "errors"]), json!(["2.00", 1]));
}

/// A total past the digits of its variable ends its block, so nothing is sent.
pub fn a_total_past_its_type_is_not_sent() {
    let mut engine = started();
    let order = json!({ "unit": "99999.99", "quantity": 101, "off": null, "extras": [] });
    place(&mut engine, &order);
    assert_eq!(
        of(&engine, &["unit", "total", "said", "errors"]),
        json!(["99999.99", "0.00", null, 1])
    );
}

/// A record lifted from a text holds its decimals, those its text lacks at their
/// defaults, and is saved and restored with them; a text that spells one another
/// way is told where.
pub fn a_lifted_record_holds_its_decimals() {
    let mut engine = started();
    let read = |engine: &mut Engine<Policy>, priced: Value| {
        let data = json!({ "text": priced.to_string() }).to_string();
        send(engine, "order.read", &data);
    };
    let priced = json!({ "total": "12345678.90", "off": null, "rate": "-0.100" });
    read(&mut engine, priced.clone());
    let mut grown = priced.clone();
    grown["fee"] = json!("1.50");
    grown["tip"] = json!("-0.25");
    grown["refund"] = json!(null);
    assert_eq!(of(&engine, &["last", "why"]), json!([grown, null]));

    let text = save(&engine).to_json();
    let saved = SavedState::from_json(&text)
        .unwrap_or_else(|refusal| panic!("the saved text reads back: {refusal}"));
    let restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &saved, SceClock::default(), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(save(&restored).to_json(), text);

    // A state of the first revision holds none of the fields the second added,
    // and is read with their defaults.
    let mut first: Value = serde_json::from_str(&text).expect("a saved state is JSON");
    first["shape"] = json!(<Policy as PersistentPolicy>::SHAPE.format2_first);
    first
        .as_object_mut()
        .expect("a saved state is an object")
        .remove("revisions")
        .expect("it names the revision it holds");
    first["variables"]["last"] = priced.clone();
    let saved = SavedState::from_json(&first.to_string())
        .unwrap_or_else(|refusal| panic!("a state of the first revision reads: {refusal}"));
    let restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &saved, SceClock::default(), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(of(&restored, &["last"]), json!([grown]));

    for (field, spelled, code) in [
        ("total", json!("12345678.9"), "badNumber"),
        ("total", json!("123456789.00"), "outOfRange"),
        ("rate", json!(0.1), "wrongKind"),
    ] {
        let mut other = priced.clone();
        other[field] = spelled;
        read(&mut engine, other);
        let why = held(&engine)["why"].take();
        assert_eq!(
            json!([why["code"], why["path"]]),
            json!([code, format!("/{field}")]),
            "{why}"
        );
    }
}

/// A machine that ends hands its decimals out as canonical texts.
pub fn the_data_a_machine_ends_with_holds_canonical_texts() {
    let mut engine = started();
    place(&mut engine, &an_order());
    ask(&mut engine, "order.closed");
    let done: Value =
        serde_json::from_str(engine.donedata_at_final()).expect("the data of the end is JSON");
    assert_eq!(
        done,
        json!({ "total": "7.25", "off": "0.25", "rate": "0.025" })
    );
}

/// What the machine publishes is told in the form of its saved state, a
/// canonical text and `null` where a value is absent: what a page reads
/// (docs/adr/0117, D11), and its host reads each in its own type.
pub fn a_published_decimal_is_told_as_its_canonical_text() {
    use crate::integration::static_datamodel::decimal_order_sm::DecimalOrderObserve;
    use sce_rust_runtime::json::Value as Told;
    let mut engine = started();
    let told = |engine: &Engine<Policy>| <Policy as PersistentPolicy>::published(engine);
    let text = |text: &str| Told::Text(text.to_string());
    assert_eq!(
        told(&engine),
        [
            ("off".to_string(), Told::Null),
            ("total".to_string(), text("0.00")),
            ("rate".to_string(), text("0.000")),
        ]
    );
    place(&mut engine, &an_order());
    assert_eq!(
        told(&engine),
        [
            ("off".to_string(), text("0.25")),
            ("total".to_string(), text("7.25")),
            ("rate".to_string(), text("0.025")),
        ]
    );
    let data = engine.snapshot().data;
    assert_eq!(data.total.to_string(), "7.25");
    assert_eq!(data.off.map(|off| off.to_string()).as_deref(), Some("0.25"));
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the machine whose events carry decimals",
    &[
        (
            "a_decimal_is_read_and_sent_as_its_canonical_text",
            a_decimal_is_read_and_sent_as_its_canonical_text as fn(),
        ),
        (
            "a_delivery_that_spells_a_decimal_another_way_is_refused_whole",
            a_delivery_that_spells_a_decimal_another_way_is_refused_whole as fn(),
        ),
        (
            "a_decimal_a_later_revision_added_is_read_at_its_default",
            a_decimal_a_later_revision_added_is_read_at_its_default as fn(),
        ),
        (
            "a_total_past_its_type_is_not_sent",
            a_total_past_its_type_is_not_sent as fn(),
        ),
        (
            "a_lifted_record_holds_its_decimals",
            a_lifted_record_holds_its_decimals as fn(),
        ),
        (
            "the_data_a_machine_ends_with_holds_canonical_texts",
            the_data_a_machine_ends_with_holds_canonical_texts as fn(),
        ),
        (
            "a_published_decimal_is_told_as_its_canonical_text",
            a_published_decimal_is_told_as_its_canonical_text as fn(),
        ),
    ],
);
