// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine whose host answers with decimals is held to
//! (docs/adr/0162, D9): `sce-build/tests/fixtures/decimal_machine/decimal_quote.scxml`.
//!
//! The host completes the invocation through the generated interface, so its
//! record holds each decimal in the machine's own type for it; the engine
//! delivers the record as JSON, which the strict reader of a payload reads.

use std::mem::MaybeUninit;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::saved_state::StateRefusal;
use sce_rust_runtime::Engine;
use serde_json::{json, Value};

use crate::checks::{ask, held, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::decimal_quote_sm::{
    DecimalQuoteHostInvokers, DecimalQuotePolicy as Policy, DecimalQuoteQuoteResult as Answer,
    DecimalQuoteXSceHostInvoker,
};

/// The invocation's type, as the machine was generated for.
const DECLARED_TYPE: &str = "x-sce-host";

/// A host whose answer comes later: it keeps the token of each start.
struct Desk(Arc<Mutex<Vec<u64>>>);

impl DecimalQuoteXSceHostInvoker for Desk {
    fn start_quote(&mut self, token: u64) -> Option<Answer> {
        self.0.lock().expect("the starts").push(token);
        None
    }

    fn cancel_quote(&mut self, _token: u64) {}
}

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine and the tokens its host is handed.
fn started() -> (Box<Engine<Policy>>, Arc<Mutex<Vec<u64>>>) {
    let starts: Arc<Mutex<Vec<u64>>> = Arc::default();
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    engine.register_invoker_of_x_sce_host(Desk(Arc::clone(&starts)));
    assert!(engine.initialize().is_ok(), "the machine starts");
    (engine, starts)
}

/// The token of the start the machine makes when it is asked.
fn asked(engine: &mut Engine<Policy>, starts: &Mutex<Vec<u64>>) -> u64 {
    ask(engine, "quote.asked");
    starts
        .lock()
        .expect("the starts")
        .pop()
        .expect("the host is asked")
}

/// What the machine holds of the answers it was given.
fn kept(engine: &Engine<Policy>) -> Value {
    let now = held(engine);
    ["amount", "off", "total", "answered", "errors"]
        .iter()
        .map(|name| now[*name].clone())
        .collect()
}

/// The host hands decimals in, present and absent, and the machine computes
/// with them.
pub fn a_host_completes_an_invocation_with_decimals() {
    let (mut engine, starts) = started();
    let token = asked(&mut engine, &starts);
    let answer = Answer {
        amount: "2.50".parse().expect("a decimal(9, 2)"),
        off: Some("0.025".parse().expect("a decimal(5, 3)")),
        count: 3,
    };
    assert_eq!(
        serde_json::from_str::<Value>(&answer.wire()).expect("the record is JSON"),
        json!({ "amount": "2.50", "off": "0.025", "count": 3 })
    );
    assert!(engine.complete_invoke_quote(token, answer));
    crate::settle(&mut engine);
    assert_eq!(kept(&engine), json!(["2.50", "0.025", "7.475", 1, 0]));

    let token = asked(&mut engine, &starts);
    let answer = Answer {
        amount: "0.10".parse().expect("a decimal(9, 2)"),
        off: None,
        count: 1,
    };
    assert!(engine.complete_invoke_quote(token, answer));
    crate::settle(&mut engine);
    assert_eq!(kept(&engine), json!(["0.10", null, "0.100", 2, 0]));
}

/// A host that writes the completion's JSON itself is held to the canonical
/// text: any other spelling, and a JSON number, is refused whole.
pub fn a_completion_that_spells_a_decimal_another_way_is_refused_whole() {
    let (mut engine, starts) = started();
    let refused = [
        json!({ "amount": 2.5, "off": null, "count": 1 }),
        json!({ "amount": "2.5", "off": null, "count": 1 }),
        json!({ "amount": "2.50", "off": "0.25", "count": 1 }),
        json!({ "amount": "10000000.00", "off": null, "count": 1 }),
        json!({ "amount": "2.50", "count": 1 }),
    ];
    for (at, answer) in refused.iter().enumerate() {
        let token = asked(&mut engine, &starts);
        assert!(
            engine.complete_host_invoke(DECLARED_TYPE, "quote", token, &answer.to_string()),
            "the invocation is running"
        );
        crate::settle(&mut engine);
        assert_eq!(
            kept(&engine),
            json!(["0.00", null, "0.000", 0, at + 1]),
            "{answer}"
        );
    }
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the machine whose host answers with decimals",
    &[
        (
            "a_host_completes_an_invocation_with_decimals",
            a_host_completes_an_invocation_with_decimals as fn(),
        ),
        (
            "a_completion_that_spells_a_decimal_another_way_is_refused_whole",
            a_completion_that_spells_a_decimal_another_way_is_refused_whole as fn(),
        ),
    ],
);
