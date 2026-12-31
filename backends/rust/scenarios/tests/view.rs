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
//
// `desk` of `sce-build/tests/fixtures/view_machine/held_desk.scxml` is a view with a
// viewer (D8, D9), generated with `max_viewers` 2: its value is one per viewer a host
// holds through `HeldDeskObserve`, and no field of the machine holds it.
//
// - `a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted`: two viewers
//   held, a third is refused with the bound, the two keep their values, a second hold
//   of a viewer kept is taken, and a viewer let go makes room for the third.
//
// `open` and `own` of `sce-build/tests/fixtures/view_machine/held_pages.scxml` are
// views read by pages whose rows a parameter selects (docs/adr/0194, D6), `own` with a
// viewer: no variable holds the value of either, and a host reads a page of one through
// `HeldPagesObserve`.
//
// - `a_host_walks_a_view_by_pages`: a walk reads each task of the project it names
//   once, by the key each page gives for the next, through a change between two reads.
// - `a_page_tells_a_viewer_of_its_own_rows_alone`: two viewers of two projects read and
//   count no task of the other's, with the other's key given as the one to read after.
// - `a_restored_machine_answers_the_page_it_answered`: the circuits are never saved.
//
// The machines whose deployment lists a view `readable:` answer the requests for its
// pages themselves (docs/adr/0194, D7). What each answers is the library's to say
// (`sce_rust_scenarios::pages`), so that the wasm32 module holds it to the same; here
// each check is a test of its name, in the module `by_requests`.

#[macro_use]
mod checks;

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

/// docs/adr/0151, D8 and D9: the machine that holds the view `desk`, which has a viewer.
mod with_a_viewer {
    use std::mem::MaybeUninit;

    use sce_forge_runtime::view_maintenance::ViewersFull;
    use sce_rust_runtime::saved_state::StateRefusal;
    use sce_rust_runtime::Engine;
    use sce_rust_scenarios::integration::static_datamodel_large::held_desk_sm::{
        HeldDeskObserve, HeldDeskPolicy as Policy,
    };

    /// Give `hold` back to `engine`, the machine that gave it.
    macro_rules! release {
        ($engine:expr, $hold:expr) => {
            $engine
                .release_desk($hold)
                .unwrap_or_else(|foreign| panic!("the machine gave the hold: {foreign}"))
        };
    }

    /// What the viewer `hold` holds reads of `desk` now: each task's key with the
    /// title of its project where the viewer may read the project, and the count of
    /// every task.
    macro_rules! value_for {
        ($engine:expr, $hold:expr) => {{
            let value = $engine
                .view_desk($hold)
                .unwrap_or_else(|foreign| panic!("the machine gave the hold read: {foreign}"));
            let rows: Vec<(u8, Option<String>)> = value
                .rows
                .as_slice()
                .iter()
                .map(|row| {
                    (
                        row.task,
                        row.project.as_ref().map(|title| title.as_str().to_string()),
                    )
                })
                .collect();
            (rows, i128::from(value.total))
        }};
    }

    /// The policy written into `slot`, as a host builds it.
    fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
        Ok(Policy::new_in_place(slot))
    }

    /// Raise `event` with `data`, and run the machine to quiescence.
    fn raise(engine: &mut Engine<Policy>, event: &str, data: &str) {
        engine.raise_external_by_name(event, data);
        engine.step();
    }

    /// A machine built and started, with no table written.
    fn started() -> Box<Engine<Policy>> {
        let mut engine = Engine::new_boxed_with(built)
            .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
        assert!(engine.initialize().is_ok(), "the machine starts");
        engine
    }

    #[test]
    fn a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted() {
        let mut engine = started();
        // Person 1 is held before any table is written: each put after it is a
        // change of the value kept for it.
        let one = engine
            .hold_desk(&1)
            .unwrap_or_else(|full| panic!("the first viewer is held: {full}"));
        assert_eq!(
            value_for!(engine, &one),
            (Vec::new(), 0),
            "empty tables are a value of no row"
        );
        raise(&mut engine, "setup", "");
        raise(&mut engine, "desk.project", r#"{"title":"p1"}"#);
        let two = engine
            .hold_desk(&2)
            .unwrap_or_else(|full| panic!("the second viewer is held: {full}"));
        let granted = (vec![(1, Some("p1".to_string()))], 1);
        let denied = (vec![(1, None)], 1);
        assert_eq!(
            value_for!(engine, &one),
            granted,
            "person 1, a viewer of project 1 by the tuple put, reads its title"
        );
        assert_eq!(
            value_for!(engine, &two),
            denied,
            "person 2 reads the task and not the title of a project it may not read"
        );

        assert_eq!(
            engine.hold_desk(&3).err(),
            Some(ViewersFull { max_viewers: 2 }),
            "a third viewer is refused with the bound"
        );
        assert_eq!(
            value_for!(engine, &one),
            granted,
            "the refusal evicts no viewer kept"
        );
        assert_eq!(value_for!(engine, &two), denied);

        // A second hold of a viewer kept is no new viewer, so the full table takes
        // it, and the viewer is kept while either hold keeps it.
        let again = engine
            .hold_desk(&1)
            .unwrap_or_else(|full| panic!("a viewer kept is held again: {full}"));
        release!(engine, one);
        assert_eq!(
            value_for!(engine, &again),
            granted,
            "a viewer is kept while a hold of it is held"
        );
        release!(engine, again);

        let three = engine
            .hold_desk(&3)
            .unwrap_or_else(|full| panic!("a viewer let go makes room: {full}"));
        assert_eq!(value_for!(engine, &three), denied);
        assert_eq!(value_for!(engine, &two), denied);
        release!(engine, two);
        release!(engine, three);
    }

    #[test]
    fn a_hold_another_machine_gave_is_refused_and_its_own_machine_takes_it() {
        // Two machines of one document, each holding person 1 and given the
        // same writes, so each keeps for it the title it may read.
        let mut one = started();
        let mut other = started();
        let from_one = one
            .hold_desk(&1)
            .unwrap_or_else(|full| panic!("the first machine holds the viewer: {full}"));
        let from_other = other
            .hold_desk(&1)
            .unwrap_or_else(|full| panic!("the second machine holds the viewer: {full}"));
        for engine in [&mut one, &mut other] {
            raise(engine, "setup", "");
            raise(engine, "desk.project", r#"{"title":"p1"}"#);
        }
        let granted = (vec![(1, Some("p1".to_string()))], 1);

        assert!(
            other.view_desk(&from_one).is_err(),
            "a machine reads no value for a hold another machine gave"
        );
        let Err(refused) = other.release_desk(from_one) else {
            panic!("a machine takes no hold another machine gave");
        };
        assert_eq!(
            value_for!(other, &from_other),
            granted,
            "the refusal lets go of no viewer the other machine keeps"
        );

        // The hold refused is handed back whole: its own machine reads it and
        // takes it, and the room the viewer leaves there is taken by two others.
        let from_one = refused.into_hold();
        assert_eq!(value_for!(one, &from_one), granted);
        release!(one, from_one);
        let two = one
            .hold_desk(&2)
            .unwrap_or_else(|full| panic!("a viewer let go makes room: {full}"));
        let three = one
            .hold_desk(&3)
            .unwrap_or_else(|full| panic!("the viewer given back was let go: {full}"));
        release!(one, two);
        release!(one, three);
        release!(other, from_other);
    }
}

/// docs/adr/0194, D6: the machine that holds two views read by pages.
mod by_pages {
    use std::mem::MaybeUninit;

    use sce_rust_runtime::saved_state::{PersistentPolicy, StateRefusal};
    use sce_rust_runtime::{Engine, SceClock};
    use sce_rust_scenarios::integration::static_datamodel_large::held_pages_sm::{
        HeldPagesObserve, HeldPagesPolicy as Policy,
    };
    use sce_rust_scenarios::integration::static_datamodel_large::paged_after::PagedAfterPayload;
    use sce_rust_scenarios::integration::static_datamodel_large::paged_open::PagedOpenParams;
    use sce_rust_scenarios::integration::static_datamodel_large::paged_own::PagedOwnParams;

    /// A page as the test compares it: each task's key, the count of every row and
    /// the seek key of the next page.
    macro_rules! read {
        ($page:expr) => {{
            let page = $page;
            let tasks: Vec<u64> = page.rows.as_slice().iter().map(|row| row.task).collect();
            let next = page.next.as_ref().map(|after| (after.due, after.task));
            (tasks, u64::from(page.total), next)
        }};
    }

    /// The policy written into `slot`, as a host builds it.
    fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
        Ok(Policy::new_in_place(slot))
    }

    /// Raise `event` with `data`, and run the machine to quiescence.
    fn raise(engine: &mut Engine<Policy>, event: &str, data: &str) {
        engine.raise_external_by_name(event, data);
        engine.step();
    }

    /// Put the task `key` of `project`, due at `due`, into the table every reader
    /// reads and into the one each viewer reads its own of, by the event of each.
    fn put(engine: &mut Engine<Policy>, key: u64, project: u8, due: u32) {
        let task = format!(r#"{{"key":{key},"project":{project},"due":{due},"title":"t{key}"}}"#);
        raise(engine, "page.task_put", &task);
        raise(engine, "page.own_put", &task);
    }

    /// A started machine of five tasks of project 1 and two of project 2, person 1 a
    /// viewer of project 1 and person 2 of project 2.
    fn started() -> Box<Engine<Policy>> {
        let mut engine = Engine::new_boxed_with(built)
            .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
        assert!(engine.initialize().is_ok(), "the machine starts");
        for (project, person) in [(1, 1), (2, 2)] {
            raise(
                &mut engine,
                "page.granted",
                &format!(r#"{{"project":{project},"person":{person}}}"#),
            );
        }
        for (key, project, due) in [
            (10, 1, 50),
            (11, 1, 20),
            (12, 1, 40),
            (13, 1, 20),
            (14, 1, 30),
            (20, 2, 25),
            (21, 2, 35),
        ] {
            put(&mut engine, key, project, due);
        }
        engine
    }

    /// The seek key `(due, task)`.
    fn after((due, task): (u32, u64)) -> PagedAfterPayload {
        PagedAfterPayload { due, task }
    }

    #[test]
    fn a_host_walks_a_view_by_pages() {
        let mut engine = started();
        let project = PagedOpenParams { project: 1 };
        assert_eq!(
            read!(engine.view_open(&project, None, 2)),
            (vec![11, 13], 5, Some((20, 13))),
            "the two due first, told apart by their keys, of five"
        );
        assert_eq!(
            read!(engine.view_open(&project, None, 9)).0,
            vec![11, 13],
            "a page holds no more rows than the bound of the view"
        );
        // A task put before the key read after is on no page still to come, and
        // the one taken out is not on one either.
        put(&mut engine, 15, 1, 5);
        raise(&mut engine, "task.removed", r#"{"key":12}"#);
        assert_eq!(
            read!(engine.view_open(&project, Some(&after((20, 13))), 2)),
            (vec![14, 10], 5, None),
            "the walk goes on after the key, whatever came before it"
        );
        assert_eq!(
            read!(engine.view_open(&project, None, 0)),
            (vec![], 5, None),
            "a limit of 0 reads the count alone"
        );
        assert_eq!(
            read!(engine.view_open(&PagedOpenParams { project: 7 }, None, 2)),
            (vec![], 0, None),
            "a project of no task has an empty page"
        );
    }

    #[test]
    fn a_page_tells_a_viewer_of_its_own_rows_alone() {
        let mut engine = started();
        let one = engine
            .hold_own(&1)
            .unwrap_or_else(|full| panic!("person 1 is held: {full}"));
        let two = engine
            .hold_own(&2)
            .unwrap_or_else(|full| panic!("person 2 is held: {full}"));
        macro_rules! own {
            ($hold:expr, $project:expr, $after:expr) => {
                read!(engine
                    .view_own($hold, &PagedOwnParams { project: $project }, $after, 2)
                    .unwrap_or_else(|foreign| panic!("the machine gave the hold: {foreign}")))
            };
        }
        assert_eq!(own!(&one, 1, None), (vec![11, 13], 5, Some((20, 13))));
        assert_eq!(own!(&two, 2, None), (vec![20, 21], 2, None));
        let none = (vec![], 0, None);
        assert_eq!(own!(&one, 2, None), none, "not one row, nor their count");
        assert_eq!(own!(&two, 1, None), none);
        // The key is what a client says: a row of the other project is a place in
        // the order and nothing else.
        let of_the_other = after((25, 20));
        assert_eq!(
            own!(&one, 1, Some(&of_the_other)),
            (vec![14, 12], 5, Some((40, 12)))
        );
        assert_eq!(own!(&one, 2, Some(&of_the_other)), none);

        // A change after the holds reaches the page of whom it is for.
        put(&mut engine, 22, 2, 1);
        assert_eq!(own!(&two, 2, None), (vec![22, 20], 3, Some((25, 20))));
        raise(&mut engine, "page.own_removed", r#"{"key":20}"#);
        assert_eq!(own!(&two, 2, None), (vec![22, 21], 2, None));
        assert_eq!(own!(&one, 1, None).1, 5);

        let other = started();
        assert!(
            other
                .view_own(&one, &PagedOwnParams { project: 1 }, None, 2)
                .is_err(),
            "a machine reads no page for a hold another machine gave"
        );
        for hold in [one, two] {
            engine
                .release_own(hold)
                .unwrap_or_else(|foreign| panic!("the machine gave the hold: {foreign}"));
        }
    }

    #[test]
    fn a_restored_machine_answers_the_page_it_answered() {
        let engine = started();
        let saved = <Policy as PersistentPolicy>::save_at(&engine, 0)
            .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"));
        drop(engine);
        let mut restored =
            <Policy as PersistentPolicy>::restore_boxed(built, &saved, SceClock::Manual(0), 0)
                .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
        let project = PagedOpenParams { project: 2 };
        assert_eq!(
            read!(restored.view_open(&project, None, 2)),
            (vec![20, 21], 2, None)
        );
        let two = restored
            .hold_own(&2)
            .unwrap_or_else(|full| panic!("person 2 is held: {full}"));
        let page = restored
            .view_own(&two, &PagedOwnParams { project: 2 }, None, 2)
            .unwrap_or_else(|foreign| panic!("the machine gave the hold: {foreign}"));
        assert_eq!(read!(page), (vec![20, 21], 2, None));
        restored
            .release_own(two)
            .unwrap_or_else(|foreign| panic!("the machine gave the hold: {foreign}"));
    }
}

/// docs/adr/0194, D7: the machines that answer the requests for the pages of a view.
mod by_requests {
    use sce_rust_scenarios::pages;

    checks! {
        pages::CHECKS;
        a_request_is_answered_with_a_page_and_the_key_the_next_starts_after,
        a_request_that_is_no_value_of_its_schema_is_refused_with_the_place,
        a_read_leaves_the_machine_as_it_was,
        a_statement_reads_a_page_and_the_one_after_it,
        a_statement_reads_the_put_before_it,
        a_text_past_the_parameters_bound_reads_no_page,
        a_page_of_the_notes_with_every_label_is_walked_to_its_end,
        a_note_put_again_is_found_by_the_labels_it_has_now,
        a_statement_reads_a_page_of_the_notes_with_the_labels_it_holds,
        a_request_whose_labels_are_no_value_of_the_parameter_is_refused,
        each_person_walks_the_rows_that_person_may_read,
        nobody_is_answered_as_another,
        a_read_for_a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted,
        a_viewer_held_is_not_saved,
        one_subject_of_two_kinds_is_two_viewers,
        who_is_of_no_kind_of_the_view_is_no_viewer,
    }
}
