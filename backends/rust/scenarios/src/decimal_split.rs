// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine that hands decimals to its child is held to
//! (docs/adr/0162, D10): `sce-build/tests/fixtures/decimal_machine/decimal_split.scxml`.
//!
//! The child is handed each value in its variable's own type and sends what it
//! computed of them to the machine as an event, whose decimals cross as texts.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::StateRefusal;
use sce_rust_runtime::Engine;
use serde_json::{json, Value};

use crate::checks::{held, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::decimal_split_sm::DecimalSplitPolicy as Policy;

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine that split no bill.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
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

/// A decimal computed by the machine, one that may be absent and a literal each
/// arrive in the child's variable of the name.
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
    ],
);
