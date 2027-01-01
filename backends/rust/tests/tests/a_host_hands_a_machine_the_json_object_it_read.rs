// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of no schema crosses between a machine and its host as itself
//! (docs/adr/0163, "Amendment (2026-12-25)", A4 and A6): the host raises the event
//! with the value the one reader of the type made, and the machine reads it as it
//! reads the same value out of an event's text; and what the machine tells of its
//! variables, in a saved state and in a run trace, holds the object and never a
//! string that holds JSON.
//!
//! The machine is `static_json_object`, whose scenario is replayed over text alone
//! (`static_scenarios`).

use std::sync::{Arc, Mutex};

use sce_portable_bytes::Inline;
use sce_rust_runtime::json_object::{self, Refusal};
use sce_rust_runtime::trace_port::{StepKind, TraceStep};
use sce_rust_runtime::Engine;
use sce_rust_scenarios::integration::static_datamodel::static_json_object_sm::{
    StaticJsonObjectInject, StaticJsonObjectItemChangedPayload, StaticJsonObjectPersist,
    StaticJsonObjectPolicy,
};

/// One value in two spellings, the name of a member among what they spell apart, and
/// its canonical text.
const SPELLED: [&str; 2] = [
    r#"{ "\u0078" : 1.0, "at" : [ 1E400, "\u0041" ] }"#,
    r#"{"at":[10e399,"A"],"x":1}"#,
];
const CANONICAL: &str = r#"{"at":[1e+400,"A"],"x":1}"#;

fn machine() -> Engine<StaticJsonObjectPolicy> {
    let mut engine = Engine::new(StaticJsonObjectPolicy::new());
    let Ok(()) = engine.initialize();
    engine
}

/// The host's typed call: `text` read by the reader of the type, in the bounds the
/// event's schema gives, and the event raised with the value.
fn raise(engine: &mut Engine<StaticJsonObjectPolicy>, text: &str) {
    engine.raise_item_changed(StaticJsonObjectItemChangedPayload {
        extra: json_object::read(text).expect("a value within the bounds"),
    });
    engine.step();
}

/// What the machine's saved state says of the variable `id`, as JSON text.
fn saved(engine: &Engine<StaticJsonObjectPolicy>, id: &str) -> String {
    let state = engine
        .save()
        .expect("a machine between two events is saved");
    let (_, value) = state
        .variables
        .iter()
        .find(|(name, _)| name == id)
        .expect("the machine holds the variable");
    sce_rust_runtime::json::write(value)
}

/// Red if a typed call and a delivery of text make two values of one, or if the text
/// the host handed is what the machine holds.
#[test]
fn a_value_the_host_read_is_the_value_a_text_delivers() {
    for [by_call, by_text] in [SPELLED, [SPELLED[1], SPELLED[0]]] {
        let mut engine = machine();
        raise(&mut engine, by_call);
        assert_eq!(saved(&engine, "held"), CANONICAL, "{by_call}");
        assert_eq!(saved(&engine, "x"), r#""1""#, "the member, by its text");
        engine.raise_external_by_name("item.changed", &format!(r#"{{"extra":{by_text}}}"#));
        engine.step();
        assert_eq!(saved(&engine, "same"), "1", "{by_text} is the value held");
        assert_eq!(saved(&engine, "held"), CANONICAL, "{by_text}");
    }
}

/// Red if a host could make a value the type does not hold: its one way to one is the
/// reader, which answers the rule the text breaks.
#[test]
fn a_host_makes_no_value_its_type_does_not_hold() {
    let refused = |text: &str| json_object::read::<256, 4, 8, Inline>(text).err();
    assert_eq!(
        refused(r#"{"a":[[[[1]]]]}"#),
        Some(Refusal::TooDeep { depth: 4 })
    );
    assert_eq!(refused(r#"{"a":1,"a":1}"#), Some(Refusal::NotJson));
    assert_eq!(refused("[1]"), Some(Refusal::WrongKind));
}

/// Red if a trace writes the object as a string or in the spelling it arrived in, or
/// says no data of the event, whose type the document's model holds (docs/adr/0163,
/// amendment of 2026-12-27).
#[test]
fn a_trace_says_the_object_a_variable_holds() {
    let told: Arc<Mutex<Vec<TraceStep>>> = Arc::default();
    let sink = Arc::clone(&told);
    let mut engine = Engine::new(StaticJsonObjectPolicy::new());
    engine.set_trace_port(move |step: &TraceStep| {
        sink.lock()
            .expect("the trace is not poisoned")
            .push(step.clone());
    });
    let Ok(()) = engine.initialize();
    raise(&mut engine, SPELLED[0]);
    let told = told.lock().expect("the trace is not poisoned");
    let taken = told
        .iter()
        .find(|step| step.kind == StepKind::External)
        .expect("the step that took the event");
    assert_eq!(taken.event.as_deref(), Some("item.changed"));
    assert_eq!(
        taken.data,
        Some(format!(r#"{{"extra":{CANONICAL}}}"#)),
        "the data of the event, which the model holds"
    );
    let datamodel = taken.datamodel.as_deref().expect("the variables after it");
    assert!(
        datamodel.starts_with(&format!(r#"{{"held":{CANONICAL},"#)),
        "{datamodel}"
    );
}
