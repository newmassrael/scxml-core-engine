// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0175, D1 to D4: a machine whose map, list, set and record that holds a list
// are each larger than the stack of the thread it runs on, built in a box, given its
// parameters again, run, saved, judged and restored into a box. Each collection is
// written empty where it lives, emptied where it stands, judged into storage on the
// heap and read into where it stands, so no frame holds one; a step that held one by
// value, in the frame that builds, resets, judges or restores it, would overflow the
// stack. An overflow aborts the process it happens in, not the thread, which is why
// this is a test binary of its own.
//
// The machine is compiled at the level a wasm32 module is (Cargo.toml, the test
// profile of this package), where a debug build gives every temporary a slot of its
// own; `the_machines_replayed_here_are_compiled_unoptimised` in
// a_machine_is_replayed_on_a_stack_smaller_than_itself.rs holds that level.
//
// The machine is `sce-build/tests/fixtures/in_place/built_where_it_lives.scxml`, a
// fixture of the Rust lane alone: only the Rust machine is built where it lives, so it
// is generated into the Rust tree by a generation of its own and replayed by no
// engine-neutral scenario, which every backend would have to replay.

use std::mem::MaybeUninit;

use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, SavedValue, StateRefusal};
use sce_rust_runtime::{Engine, SceClock};
use sce_rust_scenarios::integration::static_datamodel::built_where_it_lives_sm::BuiltWhereItLivesPolicy as Policy;

/// The stack of the thread the machine runs on: one MiB, smaller than each
/// collection the machine holds (about two MiB each).
const STACK: usize = 1 << 20;

/// The policy written into `slot` and given its parameters again, as a parent
/// gives them before the machine starts: each collection emptied where it stands.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    let policy = Policy::new_in_place(slot);
    policy.accept_params(Default::default());
    Ok(policy)
}

/// The machine's whole state, at the wall clock's origin.
fn save(engine: &Engine<Policy>) -> SavedState {
    <Policy as PersistentPolicy>::save_at(engine, 0)
        .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

/// Give the machine a seat of `id` and run it to quiescence.
fn take_seat(engine: &mut Engine<Policy>, id: u32) {
    engine.raise_external_by_name("seat.taken", &format!(r#"{{"id":{id},"blob":"ab"}}"#));
    engine.step();
}

/// How many entries the saved collection `id` holds.
fn entries(saved: &SavedState, id: &str) -> usize {
    match saved.variable(id) {
        Ok(Value::Array(items)) => items.len(),
        other => panic!("`{id}` is saved as an array: {other:?}"),
    }
}

fn run() {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    take_seat(&mut engine, 7);
    take_seat(&mut engine, 9);

    let saved = save(&engine);
    let taken = saved.variable("taken").expect("`taken` is saved");
    assert_eq!(u32::from_saved(taken, "taken"), Ok(2));
    for (collection, held) in [("seats", 2), ("waiting", 2), ("ids", 2)] {
        assert_eq!(
            entries(&saved, collection),
            held,
            "`{collection}` holds each seat taken"
        );
    }
    drop(engine);

    let text = saved.to_json();
    let read = SavedState::from_json(&text)
        .unwrap_or_else(|refusal| panic!("the saved text reads back: {refusal}"));
    assert_eq!(
        <Policy as PersistentPolicy>::judge(&read),
        Ok(()),
        "a state the machine saved is one it restores"
    );
    let mut restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &read, SceClock::Manual(0), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(
        save(&restored).to_json(),
        text,
        "the restored machine holds what was saved"
    );
    take_seat(&mut restored, 11);
    let after = save(&restored);
    for collection in ["seats", "waiting", "ids"] {
        assert_eq!(
            entries(&after, collection),
            3,
            "`{collection}` takes a seat after the restore"
        );
    }
}

/// The machine is larger than four of the stacks it runs on, and each collection it
/// holds larger than one, so no copy of the machine or of a collection fits the stack.
#[test]
fn a_machine_larger_than_its_stack_is_built_saved_judged_and_restored_where_it_lives() {
    let machine = std::mem::size_of::<Engine<Policy>>();
    assert!(
        machine > 4 * STACK,
        "the machine is {machine} bytes, not more than four stacks of {STACK}: a copy of a \
         collection could fit the stack this test runs it on"
    );
    let ran = std::thread::Builder::new()
        .name("built_where_it_lives".to_string())
        .stack_size(STACK)
        .spawn(run)
        .expect("the machine's thread starts")
        .join();
    assert!(
        ran.is_ok(),
        "the machine of {machine} bytes did not run on a stack of {STACK} bytes"
    );
}
