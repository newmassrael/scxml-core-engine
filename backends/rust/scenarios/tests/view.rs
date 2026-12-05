// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0151, D9: a machine that holds a view in a variable. `board` of
// `sce-build/tests/fixtures/view_machine/held_board.scxml` is the value of the view
// `first_due` over the map `tasks`: the three tasks due first, two due at once told
// apart by their keys, and the count of them all, kept by the circuit the view's unit
// prints (D4) as each statement writes the map. A put and a remove give the circuit the
// change of one entry; a clear builds it again from every row; a restore builds it
// again from the tables restored, since the circuit is never saved.
//
// The machine is a fixture of the Rust lane alone, the lane that prints a view's
// circuit: it is generated into the Rust tree by a generation of its own and replayed
// by no engine-neutral scenario, which every backend would have to replay.
//
// - `a_view_read_in_a_macrostep_sees_the_puts_before_it`: each block reads
//   `board.total` after the statement that wrote the map, and reads the map as that
//   statement left it, through puts, a put at a key held, a remove and a clear.
// - `a_restored_view_equals_the_one_before_it_was_saved`: the restored machine saves
//   what was saved, and a change after the restore is a change of the view as it was.
// - `a_tie_on_due_is_broken_by_the_key_as_a_number`: two tasks due at once whose keys
//   cross a digit count, the larger put first, are ordered by the keys' numbers.

use std::mem::MaybeUninit;

use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, StateRefusal};
use sce_rust_runtime::{Engine, SceClock};
use sce_rust_scenarios::integration::static_datamodel::held_board_sm::HeldBoardPolicy as Policy;

/// A row of the view as a saved state holds it: the task's key (a `uint64`, saved as
/// its digits), when it is due and its title.
type Row = (u64, u64, String);

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(Policy::new_in_place(slot))
}

/// Put the task `title`, due at `due`, at `key`, and run the machine to quiescence.
fn put(engine: &mut Engine<Policy>, key: u64, due: u32, title: &str) {
    engine.raise_external_by_name(
        "task.put",
        &format!(r#"{{"key":{key},"due":{due},"title":"{title}"}}"#),
    );
    engine.step();
}

/// Take the task at `key` out, and run the machine to quiescence.
fn remove(engine: &mut Engine<Policy>, key: u64) {
    engine.raise_external_by_name("task.removed", &format!(r#"{{"key":{key}}}"#));
    engine.step();
}

/// Empty the map, and run the machine to quiescence.
fn clear(engine: &mut Engine<Policy>) {
    engine.raise_external_by_name("tasks.cleared", "");
    engine.step();
}

/// The machine's whole state, at the wall clock's origin.
fn save(engine: &Engine<Policy>) -> SavedState {
    <Policy as PersistentPolicy>::save_at(engine, 0)
        .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

/// The 64-bit integer `value` is, which a saved state writes as the text of its
/// digits and not as a number (docs/SCE_ACCEPTED_SUBSET.md, "A 64-bit integer"),
/// named `what` where it is not one.
fn digits(value: Option<&Value>, what: &str) -> u64 {
    match value {
        Some(Value::Text(spelled)) => spelled
            .parse()
            .unwrap_or_else(|e| panic!("`{what}` ({spelled}) is a key: {e}")),
        other => panic!("`{what}` is saved as the text of its digits: {other:?}"),
    }
}

/// The number `value` is, named `what` where it is not one.
fn number(value: Option<&Value>, what: &str) -> u64 {
    match value {
        Some(Value::Number(spelled)) => spelled
            .parse()
            .unwrap_or_else(|e| panic!("`{what}` ({spelled}) is a count: {e}")),
        other => panic!("`{what}` is saved as a number: {other:?}"),
    }
}

/// What the last block read of `board.total`, as `saved` holds it.
fn seen(saved: &SavedState) -> u64 {
    number(saved.variable("seen").ok(), "seen")
}

/// The value `board` holds in `saved`: its first rows, in the view's order, and its
/// total.
fn board(saved: &SavedState) -> (Vec<Row>, u64) {
    let value = saved
        .variable("board")
        .unwrap_or_else(|refusal| panic!("`board` is saved: {refusal}"));
    let rows = match value.member("rows") {
        Some(Value::Array(rows)) => rows
            .iter()
            .map(|row| {
                let title = match row.member("title") {
                    Some(Value::Text(title)) => title.clone(),
                    other => panic!("a row's title is saved as a text: {other:?}"),
                };
                (
                    digits(row.member("task"), "board.rows[].task"),
                    number(row.member("due"), "board.rows[].due"),
                    title,
                )
            })
            .collect(),
        other => panic!("`board.rows` is saved as an array: {other:?}"),
    };
    (rows, number(value.member("total"), "board.total"))
}

/// `(key, due, title)` as a row the test compares with.
fn row(key: u64, due: u64, title: &str) -> Row {
    (key, due, title.to_string())
}

/// A started machine whose map holds four tasks, two of them due at once.
fn with_four_tasks() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    put(&mut engine, 7, 30, "seven");
    put(&mut engine, 3, 10, "three");
    put(&mut engine, 9, 20, "nine");
    put(&mut engine, 5, 20, "five");
    engine
}

#[test]
fn a_view_read_in_a_macrostep_sees_the_puts_before_it() {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    assert_eq!(
        board(&save(&engine)),
        (Vec::new(), 0),
        "a machine whose map starts empty holds a view of no row"
    );

    put(&mut engine, 7, 30, "seven");
    assert_eq!(
        seen(&save(&engine)),
        1,
        "the read after the put counts the task it put"
    );

    let mut engine = with_four_tasks();
    let saved = save(&engine);
    assert_eq!(seen(&saved), 4, "each read counts every task put before it");
    assert_eq!(
        board(&saved),
        (
            vec![row(3, 10, "three"), row(5, 20, "five"), row(9, 20, "nine")],
            4
        ),
        "the three due first, the two due at once told apart by their keys"
    );

    put(&mut engine, 3, 40, "three later");
    let saved = save(&engine);
    assert_eq!(seen(&saved), 4, "a put at a key held counts no new task");
    assert_eq!(
        board(&saved).0,
        vec![row(5, 20, "five"), row(9, 20, "nine"), row(7, 30, "seven")],
        "the task put again moves to where it is now due"
    );

    remove(&mut engine, 9);
    let saved = save(&engine);
    assert_eq!(
        seen(&saved),
        3,
        "the read after the remove does not count it"
    );
    assert_eq!(
        board(&saved).0,
        vec![
            row(5, 20, "five"),
            row(7, 30, "seven"),
            row(3, 40, "three later")
        ],
        "the task taken out leaves the view"
    );

    // A clear gives the circuit no change of one entry: the view is built again
    // from the map it left, before the read after it.
    clear(&mut engine);
    let saved = save(&engine);
    assert_eq!(seen(&saved), 0, "the read after the clear counts no task");
    assert_eq!(board(&saved), (Vec::new(), 0), "a cleared map holds no row");

    put(&mut engine, 1, 1, "one");
    let saved = save(&engine);
    assert_eq!(
        seen(&saved),
        1,
        "the view built again counts no task the clear took"
    );
    assert_eq!(board(&saved), (vec![row(1, 1, "one")], 1));
}

#[test]
fn a_tie_on_due_is_broken_by_the_key_as_a_number() {
    // Ten is put before nine, and its digits come first as text: the view orders
    // the two by the key's number (D2), so nine comes first.
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    put(&mut engine, 10, 20, "ten");
    put(&mut engine, 9, 20, "nine");
    assert_eq!(
        board(&save(&engine)),
        (vec![row(9, 20, "nine"), row(10, 20, "ten")], 2),
        "two tasks due at once are ordered by their keys as numbers"
    );
}

#[test]
fn a_restored_view_equals_the_one_before_it_was_saved() {
    let engine = with_four_tasks();
    let text = save(&engine).to_json();
    drop(engine);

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
        "the restored machine holds the view it saved"
    );

    // The circuit is built again from the tables restored, so a change after the
    // restore is a change of the view as it was saved, and not of an empty one.
    put(&mut restored, 1, 5, "one");
    let after = save(&restored);
    assert_eq!(
        seen(&after),
        5,
        "the task put after the restore is the fifth"
    );
    assert_eq!(
        board(&after),
        (
            vec![row(1, 5, "one"), row(3, 10, "three"), row(5, 20, "five")],
            5
        ),
        "the view after the restore holds every task restored"
    );

    remove(&mut restored, 1);
    let after = save(&restored);
    assert_eq!(seen(&after), 4);
    assert_eq!(
        board(&after).0,
        vec![row(3, 10, "three"), row(5, 20, "five"), row(9, 20, "nine")],
        "taking out the task put after the restore leaves the view that was saved"
    );
}
