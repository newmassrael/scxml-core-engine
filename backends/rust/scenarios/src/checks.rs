// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine of the Rust lane alone is held to. No engine-neutral scenario
//! replays one, which every backend would have to replay, so what it answers is
//! written in this crate, each check a function that panics with what differed,
//! as a replay does. A table names them ([`Checks`]): a test target runs each as
//! a test of its name (`tests/checks/mod.rs`), and the wasm32 module runs
//! each by its name under the hosts that replay the scenarios (`wasm/run.mjs`,
//! `wasm/page.html`), in an instance of its own.

use sce_rust_runtime::helpers::session_id::Incarnation;
use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState};
use sce_rust_runtime::{Engine, StatePolicy};
use serde_json::Value;

use crate::{
    blob, collation, decimal, decimal_order, decimal_quote, decimal_split, graph, message_text,
    pages,
};

/// The session id a machine is built under: `wasm32-unknown-unknown` has no
/// source of randomness to draw one from, so its host gives it
/// (docs/adr/0045).
pub(crate) const SESSION_ID: &str = "checked";

/// The incarnation a machine is built under, given with its id for the same
/// reason (docs/adr/0150, D6).
pub(crate) const INCARNATION: Incarnation = [0x3c; 16];

/// The checks of the machines of one kind, each by its name.
pub struct Checks {
    of: &'static str,
    each: &'static [(&'static str, fn())],
}

/// Every table of this crate, in the order a host runs them.
const TABLES: [Checks; 9] = [
    graph::CHECKS,
    pages::CHECKS,
    decimal::CHECKS,
    decimal_order::CHECKS,
    decimal_quote::CHECKS,
    decimal_split::CHECKS,
    blob::CHECKS,
    message_text::CHECKS,
    collation::CHECKS,
];

impl Checks {
    /// The checks `each` of what `of` names, in the table's order.
    pub(crate) const fn new(of: &'static str, each: &'static [(&'static str, fn())]) -> Self {
        Self { of, each }
    }

    /// The names of the checks, in the table's order.
    pub fn names(&self) -> Vec<&'static str> {
        self.each.iter().map(|(name, _)| *name).collect()
    }

    /// Run the check `name`. Panics, with what differed, where the machine does
    /// not answer what the check holds it to; and for a name that is no check of
    /// this table, which a host would otherwise pass unrun.
    pub fn run(&self, name: &str) {
        let check = self
            .check(name)
            .unwrap_or_else(|| panic!("`{name}` is not a check of {}", self.of));
        check();
    }

    fn check(&self, name: &str) -> Option<fn()> {
        self.each
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, check)| *check)
    }
}

/// The names of the checks of every table: what a host that runs each in an
/// instance of its own asks for them by.
pub fn names() -> Vec<&'static str> {
    TABLES.iter().flat_map(Checks::names).collect()
}

/// Run the check `name` of the table that holds it. Panics as [`Checks::run`]
/// does, and for a name no table holds.
pub fn run(name: &str) {
    let check = TABLES
        .iter()
        .find_map(|table| table.check(name))
        .unwrap_or_else(|| panic!("`{name}` is not a check of any table"));
    check();
}

/// Hand the machine the event `event` with the data `data`, the empty text
/// for an event that carries none, and run it to quiescence. A name no event
/// of the machine matches fails the check: the engine drops one silently.
pub(crate) fn send<P: StatePolicy>(engine: &mut Engine<P>, event: &str, data: &str) {
    assert!(
        P::resolve_event_by_name(event).is_some(),
        "the machine's events do not match `{event}`"
    );
    engine.raise_external_by_name(event, data);
    crate::settle(engine);
}

/// The event `event`, which carries no data.
pub(crate) fn ask<P: StatePolicy>(engine: &mut Engine<P>, event: &str) {
    send(engine, event, "");
}

/// The machine's whole state, at the wall clock's origin.
pub(crate) fn save<P: PersistentPolicy>(engine: &Engine<P>) -> SavedState {
    P::save_at(engine, 0).unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

/// The machine's variables, each as its saved state writes it.
pub(crate) fn held<P: PersistentPolicy>(engine: &Engine<P>) -> Value {
    let mut saved: Value =
        serde_json::from_str(&save(engine).to_json()).expect("a saved state is JSON");
    saved["variables"].take()
}
