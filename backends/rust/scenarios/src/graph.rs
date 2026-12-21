// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0165, step 6 of its order of work: what a machine that keeps a
//! router's table answers, `router_table` of
//! `sce-build/tests/fixtures/graph_machine/`. `routers` is the set of the
//! routers it knows and `links` the map of the links between them; the graph
//! `net` reads each link as one arc, `mesh` reads it both ways, and `family`
//! reads the map of parent pointers `parents`, one table that is vertices and
//! arcs at once. Beside it, `router_nearest` holds a view over the costs a
//! search of `net` writes (docs/adr/0151, D9).
//!
//! Each machine is a fixture of the Rust lane alone, the lane that lowers a
//! graph: it is generated into the Rust tree by a generation of its own and
//! replayed by no engine-neutral scenario, which every backend would have to
//! replay. So what it is held to is written here, each check a function that
//! panics with what differed, as a replay does: `tests/graph.rs` runs each as
//! a test of its name, and the wasm32 module runs each by its name
//! ([`names`], [`run`]) under the hosts that replay the scenarios
//! (`wasm/run.mjs`, `wasm/page.html`).
//!
//! A result is read from the machine's saved state, where a set is the array
//! of its keys, a map the array of its entries, each `[key, value]`, and a
//! 64-bit integer the text of its digits (docs/SCE_ACCEPTED_SUBSET.md, "A
//! 64-bit integer"). A statement writes each result whole, in the ascending
//! order of its keys (docs/adr/0165, D3), so a result is compared as it is
//! saved; a table the machine puts into is compared by its keys.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, StateRefusal};
use sce_rust_runtime::{Engine, SceClock, StatePolicy};
use serde_json::{json, Value};

use crate::integration::static_datamodel::router_nearest_sm::RouterNearestPolicy as Nearest;
use crate::integration::static_datamodel::router_table_sm::RouterTablePolicy as Policy;

/// The session id each machine is built under: `wasm32-unknown-unknown` has no
/// source of randomness to draw one from, so its host gives it
/// (docs/adr/0045).
const SESSION_ID: &str = "router";

/// The incarnation each machine is built under, given with its id for the same
/// reason (docs/adr/0150, D6).
const INCARNATION: sce_rust_runtime::helpers::session_id::Incarnation = [0x3c; 16];

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine that knows no router and no link, its origin the router 1.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// The policy of the machine that holds a view, written into `slot`.
fn built_nearest(slot: &mut MaybeUninit<Nearest>) -> Result<&mut Nearest, StateRefusal> {
    Ok(
        Nearest::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// Hand the machine the event `event` with the data `data`, the empty text
/// for an event that carries none, and run it to quiescence. A name no event
/// of the machine matches fails the check: the engine drops one silently.
fn send<P: StatePolicy>(engine: &mut Engine<P>, event: &str, data: &str) {
    assert!(
        P::resolve_event_by_name(event).is_some(),
        "the machine's events do not match `{event}`"
    );
    engine.raise_external_by_name(event, data);
    crate::settle(engine);
}

/// The router `id` joins.
fn join<P: StatePolicy>(engine: &mut Engine<P>, id: u32) {
    send(engine, "router.joined", &json!({ "id": id }).to_string());
}

/// The link `key` comes up, from the router `a` to the router `b` at `weight`.
fn link_up<P: StatePolicy>(engine: &mut Engine<P>, key: u32, a: u32, b: u32, weight: u32) {
    send(
        engine,
        "link.up",
        &json!({ "key": key, "a": a, "b": b, "weight": weight }).to_string(),
    );
}

/// The link `key` goes down.
fn link_down<P: StatePolicy>(engine: &mut Engine<P>, key: u32) {
    send(engine, "link.down", &json!({ "key": key }).to_string());
}

/// The router `child` takes the router `parent` as its parent.
fn adopt(engine: &mut Engine<Policy>, child: u32, parent: u32) {
    send(
        engine,
        "child.adopted",
        &json!({ "child": child, "parent": parent }).to_string(),
    );
}

/// The event `event`, which carries no data.
fn ask<P: StatePolicy>(engine: &mut Engine<P>, event: &str) {
    send(engine, event, "");
}

/// The machine's whole state, at the wall clock's origin.
fn save<P: PersistentPolicy>(engine: &Engine<P>) -> SavedState {
    P::save_at(engine, 0).unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

/// The machine's variables, each as its saved state writes it.
fn held<P: PersistentPolicy>(engine: &Engine<P>) -> Value {
    let mut saved: Value =
        serde_json::from_str(&save(engine).to_json()).expect("a saved state is JSON");
    saved["variables"].take()
}

/// The keys of the set, or of the entries of the map, `table` is saved as,
/// ascending.
fn keys(table: &Value) -> Vec<u64> {
    let mut keys: Vec<u64> = table
        .as_array()
        .expect("a table is saved as an array")
        .iter()
        .map(|item| match item {
            Value::Array(entry) => &entry[0],
            key => key,
        })
        .map(|key| key.as_u64().expect("a router's key is saved as a number"))
        .collect();
    keys.sort_unstable();
    keys
}

/// The value the map `map` is saved with at `key`.
fn at(map: &Value, key: u64) -> &Value {
    map.as_array()
        .expect("a map is saved as an array")
        .iter()
        .find(|entry| entry[0].as_u64() == Some(key))
        .map(|entry| &entry[1])
        .unwrap_or_else(|| panic!("the map holds no entry at {key}: {map}"))
}

/// The number `value` is saved as.
fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .unwrap_or_else(|| panic!("{value} is saved as a number"))
}

/// The 64-bit integer `value` is saved as the text of the digits of.
fn digits(value: &Value) -> u64 {
    value
        .as_str()
        .and_then(|spelled| spelled.parse().ok())
        .unwrap_or_else(|| panic!("{value} is saved as the text of a 64-bit integer's digits"))
}

/// A view of the costs: its first rows, each a router and its cost, in the
/// view's order, and the count of every row.
type Costs = (Vec<(u64, u64)>, u64);

/// The value the view `nearest` holds in `now`.
fn nearest(now: &Value) -> Costs {
    let rows = now["nearest"]["rows"]
        .as_array()
        .expect("the rows of a view are saved as an array")
        .iter()
        .map(|row| (number(&row["router"]), digits(&row["cost"])))
        .collect();
    (rows, number(&now["nearest"]["total"]))
}

/// The view computed again from the result `cost` as `now` holds it: every
/// entry by its cost and then by its router, the first three of them, and the
/// count of them all.
fn recomputed(now: &Value) -> Costs {
    let mut rows: Vec<(u64, u64)> = now["cost"]
        .as_array()
        .expect("a map is saved as an array")
        .iter()
        .map(|entry| (number(&entry[0]), digits(&entry[1])))
        .collect();
    let total = rows.len() as u64;
    rows.sort_unstable_by_key(|&(router, cost)| (cost, router));
    rows.truncate(3);
    (rows, total)
}

/// What `topology.changed` wrote: each router's cost from the origin, its
/// parent, the first router after the origin on its path, and the link its
/// path enters it by.
fn routes(now: &Value) -> [&Value; 4] {
    [&now["cost"], &now["up"], &now["hop"], &now["through"]]
}

/// A prune keeps the routers its root reaches and the links whose two ends it
/// keeps, counts the routers it removed, and the search after it in its block
/// reads the tables it left.
pub fn a_machine_prunes_what_its_roots_no_longer_reach() {
    let mut engine = started();
    for id in 1..=5 {
        join(&mut engine, id);
    }
    link_up(&mut engine, 10, 1, 2, 1);
    link_up(&mut engine, 11, 2, 3, 1);
    link_up(&mut engine, 12, 4, 5, 1);
    link_up(&mut engine, 13, 3, 4, 2);
    // A link to a router that never joined is an arc of no graph.
    link_up(&mut engine, 14, 2, 9, 1);
    assert_eq!(
        held(&engine)["seen"],
        json!([1, 2, 3, 4, 5]),
        "every router is reached while the link from 3 to 4 is up"
    );

    link_down(&mut engine, 13);
    assert_eq!(
        held(&engine)["seen"],
        json!([1, 2, 3]),
        "the routers past the link that went down are no longer reached"
    );

    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(keys(&now["routers"]), [1, 2, 3], "the routers reached stay");
    assert_eq!(
        keys(&now["links"]),
        [10, 11],
        "a link stays where both its ends do: not the link between two routers \
         removed, and not the link to a router that never joined"
    );
    assert_eq!(now["dropped"], json!(2), "the routers 4 and 5 were removed");
    assert_eq!(
        routes(&now),
        [
            &json!([[1, "0"], [2, "1"], [3, "2"]]),
            &json!([[2, 1], [3, 2]]),
            &json!([[2, 2], [3, 2]]),
            &json!([[2, 10], [3, 11]]),
        ],
        "the search after the prune reads the tables it left"
    );

    ask(&mut engine, "topology.changed");
    let again = held(&engine);
    assert_eq!(again["dropped"], json!(0), "a second prune removes nothing");
    assert_eq!(keys(&again["routers"]), [1, 2, 3]);
    assert_eq!(keys(&again["links"]), [10, 11]);
}

/// A root that is no vertex reaches nothing, so a prune from it removes every
/// router and every link, and each search from it writes an empty result.
pub fn a_prune_from_no_root_empties_both_tables() {
    let mut engine = started();
    join(&mut engine, 2);
    join(&mut engine, 3);
    link_up(&mut engine, 10, 2, 3, 1);
    assert_eq!(
        held(&engine)["seen"],
        json!([]),
        "the origin, the router 1, never joined: nothing is reached from it"
    );

    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(now["routers"], json!([]), "no router is kept");
    assert_eq!(now["links"], json!([]), "no link is kept");
    assert_eq!(now["dropped"], json!(2), "both routers were removed");
    assert_eq!(
        routes(&now),
        [&json!([]), &json!([]), &json!([]), &json!([])],
        "a search from no root writes each result empty"
    );

    // The origin joins: it is a vertex now, and a prune from it keeps it.
    join(&mut engine, 1);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(keys(&now["routers"]), [1]);
    assert_eq!(now["dropped"], json!(0));
    assert_eq!(now["cost"], json!([[1, "0"]]), "a root is at no cost");

    // The origin moves to a router that never joined.
    send(&mut engine, "origin.moved", &json!({ "id": 7 }).to_string());
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(now["routers"], json!([]));
    assert_eq!(now["dropped"], json!(1));
}

/// Where one table is vertices and arcs at once, a prune keeps the entries
/// whose keys its root reaches, each with the row it held, and a root that is
/// no key of the table empties it.
pub fn a_map_of_parents_is_pruned_by_its_keys() {
    let mut engine = started();
    // The router 1 is the root of the family: its parent, 0, is no router of
    // the table, so the entry is a vertex and its arc is none.
    adopt(&mut engine, 1, 0);
    adopt(&mut engine, 2, 1);
    adopt(&mut engine, 3, 2);
    // Two routers apart from the family: the parent of 4 is no key.
    adopt(&mut engine, 4, 9);
    adopt(&mut engine, 5, 4);
    adopt(&mut engine, 6, 2);

    send(
        &mut engine,
        "family.pruned",
        &json!({ "id": 2 }).to_string(),
    );
    let now = held(&engine);
    assert_eq!(
        keys(&now["parents"]),
        [2, 3, 6],
        "the router named and its descendants are kept"
    );
    assert_eq!(
        [
            at(&now["parents"], 2),
            at(&now["parents"], 3),
            at(&now["parents"], 6)
        ],
        [&json!(1), &json!(2), &json!(2)],
        "an entry kept holds the row it held, the parent of 2 among them, \
         whose own entry was removed"
    );
    assert_eq!(
        now["dropped"],
        json!(3),
        "the routers 1, 4 and 5 were removed"
    );

    // The router 1 is no key of the table any more: it reaches nothing.
    send(
        &mut engine,
        "family.pruned",
        &json!({ "id": 1 }).to_string(),
    );
    let now = held(&engine);
    assert_eq!(
        now["parents"],
        json!([]),
        "a root that is no key keeps nothing"
    );
    assert_eq!(now["dropped"], json!(3));
}

/// A symmetric graph reads each link from either end, and a directed graph
/// over the same tables reads it from its tail alone.
pub fn an_undirected_link_is_read_both_ways() {
    let mut engine = started();
    for id in 1..=3 {
        join(&mut engine, id);
    }
    // Each link leads towards the origin, and one is a loop.
    link_up(&mut engine, 10, 2, 1, 5);
    link_up(&mut engine, 11, 3, 2, 1);
    link_up(&mut engine, 12, 3, 3, 1);
    assert_eq!(
        held(&engine)["seen"],
        json!([1]),
        "no link leaves the origin, read one way"
    );

    ask(&mut engine, "mesh.walked");
    let now = held(&engine);
    assert_eq!(
        [&now["hops"], &now["up"], &now["hop"], &now["through"]],
        [
            &json!([[1, 0], [2, 1], [3, 2]]),
            &json!([[2, 1], [3, 2]]),
            &json!([[2, 2], [3, 2]]),
            &json!([[2, 10], [3, 11]]),
        ],
        "read both ways, each link is walked against the way it was put"
    );

    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(
        keys(&now["routers"]),
        [1],
        "the directed graph over the same links keeps the origin alone"
    );
    assert_eq!(now["links"], json!([]));
    assert_eq!(now["dropped"], json!(2));
}

/// Of the paths of the least cost to a router, the one of the fewest links is
/// kept, then the one from the parent of the least key, then the one that
/// enters by the link of the least key, whatever order the links were put in.
pub fn equal_cost_paths_are_chosen_by_the_least_key() {
    let mut engine = started();
    for id in 1..=4 {
        join(&mut engine, id);
    }
    // The link through the router 3 is put before the link through 2.
    link_up(&mut engine, 20, 1, 3, 1);
    link_up(&mut engine, 21, 1, 2, 1);
    link_up(&mut engine, 22, 3, 4, 1);
    link_up(&mut engine, 23, 2, 4, 1);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(now["dropped"], json!(0), "every router is reached");
    assert_eq!(
        routes(&now),
        [
            &json!([[1, "0"], [2, "1"], [3, "1"], [4, "2"]]),
            &json!([[2, 1], [3, 1], [4, 2]]),
            &json!([[2, 2], [3, 3], [4, 2]]),
            &json!([[2, 21], [3, 20], [4, 23]]),
        ],
        "two paths of one cost reach 4, and the one through the parent of the least key is kept"
    );

    // A second link from 2 to 4 at the same weight, of a lesser key, put last.
    link_up(&mut engine, 19, 2, 4, 1);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(
        [&now["up"], &now["through"]],
        [
            &json!([[2, 1], [3, 1], [4, 2]]),
            &json!([[2, 21], [3, 20], [4, 19]]),
        ],
        "two links from one parent at one weight: the link of the least key is kept"
    );

    // A direct link at the cost of the two: the path of fewer links is kept.
    link_up(&mut engine, 25, 1, 4, 2);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(
        routes(&now),
        [
            &json!([[1, "0"], [2, "1"], [3, "1"], [4, "2"]]),
            &json!([[2, 1], [3, 1], [4, 1]]),
            &json!([[2, 2], [3, 3], [4, 4]]),
            &json!([[2, 21], [3, 20], [4, 25]]),
        ],
        "of two paths of one cost, the one of fewer links is kept"
    );
}

/// A statement reads its graph's tables as the statements before it left
/// them: a put before it in its block, and a put of an earlier transition of
/// its macrostep.
pub fn a_graph_statement_reads_the_puts_before_it_in_its_macrostep() {
    let mut engine = started();
    join(&mut engine, 1);
    assert_eq!(
        held(&engine)["seen"],
        json!([1]),
        "the origin is a vertex for the search after the put that made it one, in one block"
    );

    join(&mut engine, 2);
    assert_eq!(held(&engine)["seen"], json!([1]), "no link reaches 2 yet");

    // The put raises an event, and the transition that event takes later in the
    // macrostep searches the graph.
    link_up(&mut engine, 10, 1, 2, 1);
    assert_eq!(
        held(&engine)["seen"],
        json!([1, 2]),
        "the search of a later transition of the macrostep reads the link put before it"
    );

    link_down(&mut engine, 10);
    assert_eq!(
        held(&engine)["seen"],
        json!([1]),
        "and the link taken out before it"
    );
}

/// A tree for each root is one search inside a `<foreach>` over the roots,
/// its result put at the root: each search writes the result whole, so a tree
/// holds nothing of the one before it.
pub fn a_tree_per_root_is_written_in_a_foreach_over_the_roots() {
    let mut engine = started();
    for id in [3, 1, 2, 4] {
        join(&mut engine, id);
    }
    link_up(&mut engine, 10, 1, 2, 4);
    link_up(&mut engine, 11, 2, 3, 1);
    link_up(&mut engine, 12, 3, 1, 2);

    ask(&mut engine, "trees.asked");
    let now = held(&engine);
    assert_eq!(keys(&now["trees"]), [1, 2, 3, 4], "a tree for each router");
    assert_eq!(
        [
            at(&now["trees"], 1),
            at(&now["trees"], 2),
            at(&now["trees"], 3),
            at(&now["trees"], 4),
        ],
        [
            &json!([[1, "0"], [2, "4"], [3, "5"]]),
            &json!([[1, "3"], [2, "0"], [3, "1"]]),
            &json!([[1, "2"], [2, "6"], [3, "0"]]),
            &json!([[4, "0"]]),
        ],
        "each router's costs from itself, and the router no link touches alone in its own"
    );
    let last = now["routers"]
        .as_array()
        .and_then(|routers| routers.last())
        .and_then(Value::as_u64)
        .expect("the routers are saved as an array of their keys");
    assert_eq!(
        &now["cost"],
        at(&now["trees"], last),
        "the result variable holds the tree of the last root the loop walked"
    );
    assert_eq!(
        keys(&now["routers"]),
        [1, 2, 3, 4],
        "the loop wrote no router"
    );

    // The link back to the router 1 goes down: nothing reaches it but itself.
    link_down(&mut engine, 12);
    ask(&mut engine, "trees.asked");
    let now = held(&engine);
    assert_eq!(
        [at(&now["trees"], 1), at(&now["trees"], 3)],
        [&json!([[1, "0"], [2, "4"], [3, "5"]]), &json!([[3, "0"]])],
        "the trees are written again from the links as they are"
    );
}

/// A machine restored from its saved state holds every table and result it
/// saved, and answers every statement after it as the machine that was never
/// saved does: the working storage of its graphs is no part of its state.
pub fn a_restored_machine_answers_as_it_did_before_it_was_saved() {
    let mut engine = started();
    for id in 1..=4 {
        join(&mut engine, id);
    }
    link_up(&mut engine, 20, 1, 3, 1);
    link_up(&mut engine, 21, 1, 2, 1);
    link_up(&mut engine, 22, 3, 4, 1);
    link_up(&mut engine, 23, 2, 4, 1);
    adopt(&mut engine, 1, 0);
    adopt(&mut engine, 2, 1);
    adopt(&mut engine, 3, 1);
    ask(&mut engine, "mesh.walked");
    ask(&mut engine, "order.asked");
    ask(&mut engine, "trees.asked");
    let before = held(&engine);
    assert_eq!(
        [&before["rank"], &before["ring"], &before["order"]],
        [
            &json!([[1, 0], [2, 1], [3, 2], [4, 3]]),
            &json!([]),
            &json!("acyclic"),
        ],
        "the routers are ordered, the least router no link enters first"
    );

    let text = save(&engine).to_json();
    let read = SavedState::from_json(&text)
        .unwrap_or_else(|refusal| panic!("the saved text reads back: {refusal}"));
    assert_eq!(
        <Policy as PersistentPolicy>::judge(&read),
        Ok(()),
        "a state the machine saved is one it restores"
    );
    let mut restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &read, SceClock::default(), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(
        save(&restored).to_json(),
        text,
        "the restored machine holds every table and every result it saved"
    );

    // The same events to both: a link that closes a cycle, then every
    // statement of the machine.
    for machine in [&mut engine, &mut restored] {
        link_up(machine, 26, 4, 1, 3);
        ask(machine, "order.asked");
        ask(machine, "mesh.walked");
        ask(machine, "trees.asked");
        send(machine, "family.pruned", &json!({ "id": 2 }).to_string());
        link_down(machine, 21);
        ask(machine, "topology.changed");
    }
    let after = held(&restored);
    assert_eq!(
        after,
        held(&engine),
        "the restored machine answers as the machine that was never saved"
    );
    assert_eq!(
        [&after["rank"], &after["ring"], &after["order"]],
        [&json!([]), &json!([1, 2, 4]), &json!("cyclic")],
        "the link back to 1 leaves no router a place, and the cycle is written from its least router"
    );
    assert_eq!(keys(&after["parents"]), [2], "the family of 2 is 2 alone");
    assert_eq!(
        routes(&after),
        [
            &json!([[1, "0"], [3, "1"], [4, "2"]]),
            &json!([[3, 1], [4, 3]]),
            &json!([[3, 3], [4, 3]]),
            &json!([[3, 20], [4, 22]]),
        ],
        "the router 2, which no link from the origin reaches any more, was removed"
    );
}

/// A view over a result a statement writes is the view of that result once
/// the statement has written it: the statement gives the view's circuit the
/// change of no entry, so the view is built again from every entry, and the
/// read after the statement in its block reads the view as built.
pub fn a_view_over_a_graph_result_equals_its_recomputation_after_the_statement() {
    let mut engine = Engine::new_boxed_with(built_nearest)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    assert_eq!(
        nearest(&held(&engine)),
        (Vec::new(), 0),
        "a machine whose result starts empty holds a view of no row"
    );

    for id in 1..=5 {
        join(&mut engine, id);
    }
    link_up(&mut engine, 10, 1, 2, 4);
    link_up(&mut engine, 11, 1, 3, 1);
    link_up(&mut engine, 12, 3, 4, 1);
    link_up(&mut engine, 13, 4, 5, 2);
    link_up(&mut engine, 14, 4, 2, 1);
    assert_eq!(
        nearest(&held(&engine)),
        (Vec::new(), 0),
        "a put of a router or of a link writes no table of the view"
    );

    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(
        now["cost"],
        json!([[1, "0"], [2, "3"], [3, "1"], [4, "2"], [5, "4"]]),
        "each router's cost from the origin"
    );
    assert_eq!(
        nearest(&now),
        (vec![(1, 0), (3, 1), (4, 2)], 5),
        "the three routers of the least cost, and the count of every router that has one"
    );
    assert_eq!(nearest(&now), recomputed(&now));
    assert_eq!(
        now["seen"],
        json!(5),
        "the read after the statement in its block reads the view of what it wrote"
    );

    // The only link into the router 4 goes down: the result is written whole
    // again, without the routers past it, and the view loses their rows.
    link_down(&mut engine, 12);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(now["cost"], json!([[1, "0"], [2, "4"], [3, "1"]]));
    assert_eq!(
        nearest(&now),
        (vec![(1, 0), (3, 1), (2, 4)], 3),
        "a router the result no longer holds is a row of the view no longer"
    );
    assert_eq!(nearest(&now), recomputed(&now));
    assert_eq!(now["seen"], json!(3));

    // A link from the origin to the router 4 at the cost of the router 3.
    link_up(&mut engine, 15, 1, 4, 1);
    ask(&mut engine, "topology.changed");
    let now = held(&engine);
    assert_eq!(
        now["cost"],
        json!([[1, "0"], [2, "2"], [3, "1"], [4, "1"], [5, "3"]])
    );
    assert_eq!(
        nearest(&now),
        (vec![(1, 0), (3, 1), (4, 1)], 5),
        "two routers at one cost are told apart by their keys"
    );
    assert_eq!(nearest(&now), recomputed(&now));
    assert_eq!(now["seen"], json!(5));
}

/// The checks, each by its name, in the order docs/adr/0165 lists them.
const CHECKS: &[(&str, fn())] = &[
    (
        "a_machine_prunes_what_its_roots_no_longer_reach",
        a_machine_prunes_what_its_roots_no_longer_reach as fn(),
    ),
    (
        "a_prune_from_no_root_empties_both_tables",
        a_prune_from_no_root_empties_both_tables as fn(),
    ),
    (
        "a_map_of_parents_is_pruned_by_its_keys",
        a_map_of_parents_is_pruned_by_its_keys as fn(),
    ),
    (
        "an_undirected_link_is_read_both_ways",
        an_undirected_link_is_read_both_ways as fn(),
    ),
    (
        "equal_cost_paths_are_chosen_by_the_least_key",
        equal_cost_paths_are_chosen_by_the_least_key as fn(),
    ),
    (
        "a_graph_statement_reads_the_puts_before_it_in_its_macrostep",
        a_graph_statement_reads_the_puts_before_it_in_its_macrostep as fn(),
    ),
    (
        "a_tree_per_root_is_written_in_a_foreach_over_the_roots",
        a_tree_per_root_is_written_in_a_foreach_over_the_roots as fn(),
    ),
    (
        "a_restored_machine_answers_as_it_did_before_it_was_saved",
        a_restored_machine_answers_as_it_did_before_it_was_saved as fn(),
    ),
    (
        "a_view_over_a_graph_result_equals_its_recomputation_after_the_statement",
        a_view_over_a_graph_result_equals_its_recomputation_after_the_statement as fn(),
    ),
];

/// The names of the checks, in the table's order: what a host that runs each
/// in an instance of its own asks for them by.
pub fn names() -> Vec<&'static str> {
    CHECKS.iter().map(|(name, _)| *name).collect()
}

/// Run the check `name`. Panics, with what differed, where the machine does
/// not answer what the check holds it to; and for a name that is no check of
/// this table.
pub fn run(name: &str) {
    let (_, check) = CHECKS
        .iter()
        .find(|(known, _)| *known == name)
        .unwrap_or_else(|| panic!("`{name}` is not a check of the router's table"));
    check();
}
