// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The machines of datamodel="sce-static" that keep a map or a set, generated for a deployment that
// keeps the tables of a session by their rows (docs/adr/0249, D1 to D5): the scenario of each, which
// tests/static_scenarios.rs replays on the machine kept whole, replayed with a store between every
// two steps. After each step the machine gives what it is to be kept by, its state without the
// tables and what moved in each; the rows of a store are moved so; and before the next step the
// machine is let go and restored from that state and those rows. One scenario is one answer under
// both: how a table is kept is no part of what a program over it means.
//
// The machines are written into OUT_DIR by the crate's build script (build.rs, tree
// `rust-integration`, the module `tables_by_rows`).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use sce_rust_runtime::saved_state::{
    table_of_rows, MovedRoom, PersistentPolicy, SavedRows, SavedState, SavedTable, TablePlaces,
};
use sce_rust_runtime::{json, Engine, SceClock};
use sce_rust_scenarios::{replay_with_hosts, Hosts};
use sce_rust_tests::integration::tables_by_rows as tree;

/// The rows of the tables of one session: of each table, by the bytes of a row's key, its place and
/// its value.
type Tables = BTreeMap<String, BTreeMap<Vec<u8>, (u64, Vec<u8>)>>;

/// `held` after a write of `moved`, as a store keeps it (docs/adr/0249, D3). `restored` says whether
/// the machine was restored from `held`; each table of it that is not one a statement assigns
/// another map (`assigned`) then says what moved, and never the whole of itself.
fn written(held: &Tables, moved: &[SavedTable], restored: bool, assigned: &[&str]) -> Tables {
    let mut tables = held.clone();
    for write in moved {
        let rows = tables.entry(write.table.to_string()).or_default();
        match &write.saved {
            SavedRows::Whole(whole) => {
                assert!(
                    !restored || assigned.contains(&write.table),
                    "`{}` is given whole, and the store holds it",
                    write.table
                );
                *rows = whole
                    .iter()
                    .map(|row| (row.key.clone(), (row.place, row.value.clone())))
                    .collect();
            }
            SavedRows::Moved { removed, put } => {
                assert!(restored, "no store is known to hold `{}`", write.table);
                for key in removed {
                    assert!(
                        rows.remove(key).is_some(),
                        "`{}` takes away a row the store does not hold: {}",
                        write.table,
                        String::from_utf8_lossy(key)
                    );
                }
                for row in put {
                    rows.insert(row.key.clone(), (row.place, row.value.clone()));
                }
            }
        }
        assert_eq!(
            rows.len() as u64,
            write.rows,
            "how many rows `{}` has",
            write.table
        );
    }
    tables
}

/// `state`, a session's state without its tables, with `tables` put together from their rows, and
/// the places those have, as a pool reads a session back (docs/adr/0249, D4).
fn put_together(mut state: SavedState, tables: &Tables) -> (SavedState, TablePlaces) {
    let mut places = TablePlaces::new();
    for (table, rows) in tables {
        let mut rows: Vec<_> = rows.iter().collect();
        rows.sort_by_key(|(_, (place, _))| *place);
        let read = table_of_rows(
            table,
            rows.iter()
                .map(|(key, (_, value))| (key.as_slice(), value.as_slice())),
        )
        .expect("the rows a save gave read back");
        places.set(
            table.clone(),
            rows.iter().map(|(_, (place, _))| *place).collect(),
        );
        state.variables.push((table.clone(), read));
    }
    (state, places)
}

/// Each variable of `state` by its name. The entries of a table of `tables` are in the order of their
/// texts: a map walked by a comparison is written in that order, and its rows by their places, and
/// the order a restored map is walked in is what the scenario's next step holds.
fn variables(state: &SavedState, tables: &Tables) -> BTreeMap<String, serde_json::Value> {
    let read = |value: &json::Value| -> serde_json::Value {
        serde_json::from_str(&json::write(value)).expect("a saved value is JSON")
    };
    state
        .variables
        .iter()
        .map(|(name, value)| {
            let mut value = read(value);
            if tables.contains_key(name) {
                let entries = value.as_array_mut().expect("a table is an array");
                entries.sort_by_key(canonical);
            }
            (name.clone(), value)
        })
        .collect()
}

/// `value` as a text that does not depend on the order of an object's members.
fn canonical(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(members) => {
            let mut members: Vec<String> = members
                .iter()
                .map(|(name, value)| format!("{name:?}:{}", canonical(value)))
                .collect();
            members.sort();
            format!("{{{}}}", members.join(","))
        }
        serde_json::Value::Array(items) => {
            let items: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", items.join(","))
        }
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => value.to_string(),
    }
}

/// Replays `scenario` on the machine `policy` builds, let go after every step and restored before the
/// next from the state it gave without its tables and the rows of a store. `assigned` are the tables
/// a statement of the document assigns another map, which are then written whole.
///
/// Red if a statement moves a row without saying so, which the next step's machine does not hold; if
/// a save leaves out a table or gives one twice; or if a restored table is not one the store is known
/// to hold, which is then written whole at every step.
fn replay_by_rows<P: PersistentPolicy>(policy: fn() -> P, assigned: &[&str], scenario: &str) {
    let mut scenario: serde_json::Value =
        serde_json::from_str(scenario).expect("a scenario is JSON");
    for step in scenario["steps"].as_array_mut().expect("steps") {
        step["restore"] = serde_json::Value::Bool(true);
    }
    // What the store held when the machine was last restored, which what it gives is counted from,
    // and what it holds after its last write.
    let base: RefCell<Tables> = RefCell::default();
    let kept: RefCell<Option<(SavedState, Tables)>> = RefCell::default();
    let restored = Cell::new(false);
    replay_with_hosts(
        Box::new(Engine::new(policy())),
        |engine| {
            let (beside, moved) =
                P::save_rows_at(engine, 0, MovedRoom::ENDLESS).expect("saves by rows");
            let tables = written(&base.borrow(), &moved, restored.get(), assigned);
            let whole = P::save_at(engine, 0).expect("saves whole");
            let (together, _) = put_together(beside.clone(), &tables);
            assert_eq!(
                variables(&together, &tables),
                variables(&whole, &tables),
                "one state, by rows and whole"
            );
            *kept.borrow_mut() = Some((beside, tables));
            whole
        },
        Hosts::none().restorer(|_| {
            let (beside, tables) = kept.borrow_mut().take().expect("a machine that was saved");
            let (state, places) = put_together(beside, &tables);
            let text = state.to_json();
            let state = SavedState::from_json(&text).expect("the state reads back");
            *base.borrow_mut() = tables;
            restored.set(true);
            P::restore_rows_boxed(
                |place| Ok(place.write(policy())),
                &state,
                &places,
                SceClock::default(),
                0,
            )
            .expect("the machine is restored from its rows")
        }),
        &scenario.to_string(),
    );
}

macro_rules! by_rows {
    ($($name:ident: $module:ident::$policy:ident, $assigned:expr => $scenario:literal;)*) => {$(
        #[test]
        fn $name() {
            replay_by_rows(
                tree::$module::$policy::new,
                &$assigned,
                include_str!(concat!(
                    "../../../../sce-build/tests/fixtures/static_datamodel/scenarios/",
                    $scenario
                )),
            );
        }
    )*};
}

by_rows! {
    linkstate_interest_means_the_same_by_its_rows: linkstate_interest_sm::LinkstateInterestPolicy, ["peers"] => "linkstate_interest.json";
    static_code_bits_means_the_same_by_its_rows: static_code_bits_sm::StaticCodeBitsPolicy, [] => "static_code_bits.json";
    static_map_means_the_same_by_its_rows: static_map_sm::StaticMapPolicy, [] => "static_map.json";
    static_map_composite_key_means_the_same_by_its_rows: static_map_composite_key_sm::StaticMapCompositeKeyPolicy, [] => "static_map_composite_key.json";
    static_map_full_means_the_same_by_its_rows: static_map_full_sm::StaticMapFullPolicy, [] => "static_map_full.json";
    static_map_key_order_means_the_same_by_its_rows: static_map_key_order_sm::StaticMapKeyOrderPolicy, [] => "static_map_key_order.json";
    static_map_key_order_lent_means_the_same_by_its_rows: static_map_key_order_lent_sm::StaticMapKeyOrderLentPolicy, ["kept"] => "static_map_key_order_lent.json";
    static_map_list_means_the_same_by_its_rows: static_map_list_sm::StaticMapListPolicy, [] => "static_map_list.json";
    static_map_nested_means_the_same_by_its_rows: static_map_nested_sm::StaticMapNestedPolicy, ["region"] => "static_map_nested.json";
    static_map_order_means_the_same_by_its_rows: static_map_order_sm::StaticMapOrderPolicy, [] => "static_map_order.json";
    static_map_record_means_the_same_by_its_rows: static_map_record_sm::StaticMapRecordPolicy, [] => "static_map_record.json";
    static_map_record_list_means_the_same_by_its_rows: static_map_record_list_sm::StaticMapRecordListPolicy, [] => "static_map_record_list.json";
    static_map_record_map_means_the_same_by_its_rows: static_map_record_map_sm::StaticMapRecordMapPolicy, [] => "static_map_record_map.json";
    static_map_returned_means_the_same_by_its_rows: static_map_returned_sm::StaticMapReturnedPolicy, ["kept"] => "static_map_returned.json";
    static_map_take_means_the_same_by_its_rows: static_map_take_sm::StaticMapTakePolicy, [] => "static_map_take.json";
    static_set_means_the_same_by_its_rows: static_set_sm::StaticSetPolicy, [] => "static_set.json";
}

/// docs/adr/0151, D9: a view over a map kept by its rows is the value of the map as each statement
/// leaves it, and as a restore from its rows puts it together. The machine is the Rust lane's alone,
/// so its scenario stands here and not with those every backend replays. Red if a put on such a map
/// reaches its rows and not the view's circuit, or a restore builds the circuit before the map.
#[test]
fn a_view_follows_a_map_kept_by_its_rows() {
    replay_by_rows(
        tree::held_board_sm::HeldBoardPolicy::new,
        &[],
        r#"{
  "machine": "held_board",
  "steps": [
    { "expect": { "state": "open", "variables": { "seen": 0, "board": { "rows": [], "total": 0 } } } },
    { "event": "task.put", "data": { "key": 7, "due": 30, "title": "seven" },
      "expect": { "variables": { "seen": 1 } } },
    { "event": "task.put", "data": { "key": 3, "due": 10, "title": "three" },
      "expect": { "variables": { "seen": 2, "board": { "total": 2, "rows": [
        { "task": "3", "title": "three", "due": 10 }, { "task": "7", "title": "seven", "due": 30 } ] } } } },
    { "event": "task.put", "data": { "key": 3, "due": 40, "title": "later" },
      "expect": { "variables": { "seen": 2, "board": { "total": 2, "rows": [
        { "task": "7", "title": "seven", "due": 30 }, { "task": "3", "title": "later", "due": 40 } ] } } } },
    { "event": "task.removed", "data": { "key": 7 },
      "expect": { "variables": { "seen": 1, "board": { "total": 1, "rows": [
        { "task": "3", "title": "later", "due": 40 } ] } } } },
    { "event": "tasks.cleared",
      "expect": { "variables": { "seen": 0, "board": { "rows": [], "total": 0 } } } },
    { "event": "task.put", "data": { "key": 1, "due": 1, "title": "one" },
      "expect": { "variables": { "seen": 1 } } }
  ]
}"#,
    );
}
