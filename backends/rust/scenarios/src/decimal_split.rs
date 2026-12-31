// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine that hands decimals to its child, one of them from its
//! deployment, is held to (docs/adr/0162, D9 and D10):
//! `sce-build/tests/fixtures/decimal_machine/decimal_split.scxml`.
//!
//! The child is handed each value in its variable's own type and sends what it
//! computed of them to the machine as an event, whose decimals cross as texts.

use std::mem::MaybeUninit;

use sce_rust_runtime::event_payload::PayloadRefusal;
use sce_rust_runtime::Engine;
use serde_json::{json, Value};

use crate::checks::{held, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::decimal_split_sm::{
    DecimalSplitDeployment as Deployment, DecimalSplitPolicy as Policy,
};

/// The deployment whose configuration gives the share `share`.
fn deployment(share: &Value) -> Result<Deployment, PayloadRefusal> {
    Deployment::read(&json!({ "share": share }).to_string())
}

/// A started machine that split no bill, whose share is a quarter.
fn started() -> Box<Engine<Policy>> {
    let quarter = deployment(&json!("0.25")).expect("a configuration of the machine");
    let mut engine = Engine::new_boxed_with(|slot: &mut MaybeUninit<Policy>| {
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION, quarter)
    })
    .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// What the machine holds after the bill `amount` with the tip `tip`.
fn split(engine: &mut Engine<Policy>, amount: &str, tip: Value) -> Value {
    let bill = json!({ "amount": amount, "tip": tip });
    send(engine, "bill.split", &bill.to_string());
    let now = held(engine);
    ["part", "tip", "answered", "errors"]
        .iter()
        .map(|name| now[*name].clone())
        .collect()
}

/// A decimal computed by the machine, one that may be absent and the one its
/// deployment gives each arrive in the child's variable of the name.
pub fn a_child_is_handed_decimals_and_answers_with_them() {
    let mut engine = started();
    assert_eq!(
        split(&mut engine, "2.51", json!("0.75")),
        json!(["1.2550", "0.75", 1, 0])
    );
    assert_eq!(
        split(&mut engine, "-0.01", json!(null)),
        json!(["-0.0050", null, 2, 0])
    );
}

/// A value past the type of the child's variable is left out: the machine is
/// told by error.execution, and the child starts with the value it declares.
pub fn a_decimal_past_the_childs_variable_is_not_handed() {
    let mut engine = started();
    assert_eq!(
        split(&mut engine, "4999999.99", json!(null)),
        json!(["2499999.9950", null, 1, 0])
    );
    assert_eq!(
        split(&mut engine, "5000000.00", json!("1.00")),
        json!(["0.2500", "1.00", 2, 1])
    );
}

/// A configuration spells a decimal as every wire does: a JSON number and any
/// other text is refused, and no machine is built of it.
pub fn a_configuration_that_spells_a_decimal_another_way_is_refused() {
    assert!(deployment(&json!("9.99")).is_ok());
    for share in [
        json!(0.25),
        json!("0.250"),
        json!(".25"),
        json!("10.00"),
        json!(null),
    ] {
        let refusal = deployment(&share).expect_err("no value of decimal(3, 2)");
        assert_eq!(refusal.pointer(), "/share", "{share}: {refusal}");
    }
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the machine that hands decimals to its child",
    &[
        (
            "a_child_is_handed_decimals_and_answers_with_them",
            a_child_is_handed_decimals_and_answers_with_them as fn(),
        ),
        (
            "a_decimal_past_the_childs_variable_is_not_handed",
            a_decimal_past_the_childs_variable_is_not_handed as fn(),
        ),
        (
            "a_configuration_that_spells_a_decimal_another_way_is_refused",
            a_configuration_that_spells_a_decimal_another_way_is_refused as fn(),
        ),
    ],
);
