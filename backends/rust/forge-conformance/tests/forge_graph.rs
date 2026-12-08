// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The library of the graph statements, called directly (docs/adr/0165, step 4
//! of its order of work, C3, C4 and C8): the adapter's numbering of a graph's
//! tables, the proved core's searches, and the results written back by key,
//! held to the cases an independent model wrote
//! (`tests/forge/conformance/graph_model.py`, `graph_cases.json`).
//!
//! - `every_graph_call_answers_its_case`: every statement's every result over
//!   each case's graph, keys of an integer, a record and a text, with the
//!   answers of the model.
//! - `a_graph_answer_has_the_same_bytes_whatever_order_its_tables_were_put_in`:
//!   the same results, written in the order of their keys, whatever order the
//!   tables were put in, under any seed and in every storage that holds its own
//!   slots (C4); an adapter that numbered the vertices in the order they were
//!   put would answer by their history.
//! - `a_graph_call_does_work_within_its_bound`: the counts of a call's work
//!   are within D5's bound at ten and at twenty thousand vertices and arcs, and
//!   the time grows within the ratio the bound allows (C8).
//! - `a_run_shorter_than_its_limits_is_refused_where_it_is_lent`: a working
//!   storage made over runs too short for its limits is refused where it is
//!   made (D6).
//! - `a_working_storage_is_chosen_by_the_storage_of_the_tables`: the storage a
//!   machine's own storage chooses, written where it lives and lent through
//!   the one spelling a generated statement uses, answers in each (D6).
//! - `a_cycle_is_written_into_a_list_of_another_type_by_its_crossing`: the
//!   witness cycle written into a list of the keys' type and, each key
//!   crossed, into a list of another.
//!
//! Gated on `alloc`: a text key is a `String`, and the graphs of the bound's
//! test keep their tables on the heap.
#![cfg(feature = "alloc")]

use std::fmt::Debug;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use sce_forge_runtime::graph::{
    sweep, sweep_one_table, GraphLimits, GraphRuns, GraphScratch, GraphStore, GraphWork,
    GraphWorking, HeapGraphStore, Ranked, ScratchRefused, WorkingStore,
};
use sce_portable_bytes::{
    BoundedList, BoundedMap, BoundedSet, Heap, Inline, KeyAtom, Linear, MapKey, MapSeed, MapStorage,
};

/// The bounds of the cases' tables, the size bound `graph_cases.json` names,
/// and the arcs of a symmetric graph of them.
const VB: usize = 8;
const EB: usize = 12;
const AB: usize = 2 * EB;

const SEED: MapSeed = MapSeed::from_halves(0x0165_0001, 0x0165_0002);

/// A key of a case: read from, and written as, the JSON the model writes.
trait CaseKey: MapKey + Clone + Debug + PartialEq {
    fn read(value: &Value) -> Self;
    fn write(&self) -> Value;
}

impl CaseKey for u64 {
    fn read(value: &Value) -> Self {
        value.as_u64().expect("an integer key")
    }
    fn write(&self) -> Value {
        json!(*self)
    }
}

impl CaseKey for String {
    fn read(value: &Value) -> Self {
        value.as_str().expect("a text key").to_string()
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

/// A record key of two fields, compared by its fields in order.
#[derive(Clone, Debug, PartialEq)]
struct Site {
    region: u32,
    id: u32,
}

impl MapKey for Site {
    const ATOMS: usize = 2;
    fn atom(&self, at: usize) -> KeyAtom<'_> {
        KeyAtom::Integer(i128::from(if at == 0 { self.region } else { self.id }))
    }
}

impl CaseKey for Site {
    fn read(value: &Value) -> Self {
        let fields = value.as_array().expect("a record key");
        let field = |at: usize| fields[at].as_u64().expect("a field") as u32;
        Site {
            region: field(0),
            id: field(1),
        }
    }
    fn write(&self) -> Value {
        json!([self.region, self.id])
    }
}

/// An entry of `edges` of two tables: its ends and its weight.
#[derive(Clone, Debug)]
struct Link<K> {
    a: K,
    b: K,
    weight: u64,
}

/// An entry of one table that is both: the head of its arc and its weight.
#[derive(Clone, Debug)]
struct Up<K> {
    to: K,
    weight: u64,
}

/// A case read whole.
struct Case<K> {
    note: String,
    symmetric: bool,
    one_table: bool,
    nodes: Vec<K>,
    /// Each entry: its key as JSON (an integer, or a vertex's key where one
    /// table is both), its tail, its head and its weight.
    edges: Vec<(Value, K, K, u64)>,
    roots: Vec<K>,
    answers: Value,
}

impl<K: CaseKey> Case<K> {
    fn read(case: &Value) -> Self {
        let edges = case["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .map(|e| {
                (
                    e["key"].clone(),
                    K::read(&e["tail"]),
                    K::read(&e["head"]),
                    e["weight"].as_u64().expect("a weight"),
                )
            })
            .collect();
        let keys = |name: &str| -> Vec<K> {
            case[name]
                .as_array()
                .expect("keys")
                .iter()
                .map(K::read)
                .collect()
        };
        Case {
            note: format!("{} {} seed {}", case["keys"], case["shape"], case["seed"]),
            symmetric: case["symmetric"].as_bool().expect("symmetric"),
            one_table: case["one_table"].as_bool().expect("one_table"),
            nodes: keys("nodes"),
            edges,
            roots: keys("roots"),
            answers: case["answers"].clone(),
        }
    }
}

/// The vertices of a case over two tables: each key, and the place it was
/// put at.
type Nodes<K, S> = BoundedMap<K, u32, VB, S>;
/// The links of a case over two tables, keyed by integers.
type Links<K, S> = BoundedMap<u64, Link<K>, EB, S>;
/// The one table of a case whose vertices are its arcs too.
type Ups<K, S> = BoundedMap<K, Up<K>, VB, S>;

/// A graph over two tables, `nodes` a map of each vertex to the place it
/// was put at, `edges` a map of links keyed by integers.
struct TwoTables<K, S: MapStorage> {
    nodes: Nodes<K, S>,
    edges: Links<K, S>,
    symmetric: bool,
}

impl<K: CaseKey, S: MapStorage> TwoTables<K, S> {
    fn ranked<'g, 's>(
        &'g self,
        scratch: GraphScratch<'s>,
    ) -> Ranked<'g, 's, Nodes<K, S>, Links<K, S>> {
        Ranked::new(
            &self.nodes,
            &self.edges,
            |_, row, vertex| vertex.of(&row.a),
            |_, row, vertex| vertex.of(&row.b),
            |_, row| row.weight,
            self.symmetric,
            scratch,
        )
    }

    /// The prune of the tables from `roots`: what each keeps, in its order,
    /// and how many vertices it removed.
    fn prune(&mut self, roots: &[K], store: &mut GraphStore<VB, EB, AB>) -> Value {
        let marked = {
            let mut ranked = self.ranked(store.scratch());
            ranked.breadth_first(roots.iter());
            ranked.into_marks()
        };
        let removed = sweep(&mut self.nodes, &mut self.edges, marked);
        json!({
            "nodes": self.nodes.iter().map(|(k, _)| k.write()).collect::<Vec<_>>(),
            "edges": self.edges.iter().map(|(k, _)| k.write()).collect::<Vec<_>>(),
            "removed": removed,
        })
    }
}

/// A graph over one table that is its vertices and its arcs, `key ->
/// row.to`, as a map of parent pointers is.
struct OneTable<K, S: MapStorage> {
    table: Ups<K, S>,
}

impl<K: CaseKey, S: MapStorage> OneTable<K, S> {
    fn ranked<'g, 's>(&'g self, scratch: GraphScratch<'s>) -> Ranked<'g, 's, Ups<K, S>, Ups<K, S>> {
        Ranked::new(
            &self.table,
            &self.table,
            |key, _, vertex| vertex.of(key),
            |_, row, vertex| vertex.of(&row.to),
            |_, row| row.weight,
            false,
            scratch,
        )
    }

    fn prune(&mut self, roots: &[K], store: &mut GraphStore<VB, EB, AB>) -> Value {
        let marked = {
            let mut ranked = self.ranked(store.scratch());
            ranked.breadth_first(roots.iter());
            ranked.into_marks()
        };
        let removed = sweep_one_table(&mut self.table, marked);
        let kept: Vec<Value> = self.table.iter().map(|(k, _)| k.write()).collect();
        json!({ "nodes": kept.clone(), "edges": kept, "removed": removed })
    }
}

/// Every statement's every result over `$tables` from `$roots`, in the
/// form the model writes them: the searches first, each over a ranking of its
/// own, and the prune last, since it writes the tables.
macro_rules! answers {
    ($tables:expr, $roots:expr) => {{
        let tables = &mut $tables;
        let roots: &[_] = $roots;
        let mut store = GraphStore::<VB, EB, AB>::new();
        let mut out = serde_json::Map::new();
        {
            let mut reached = BoundedSet::<_, VB, Inline>::with_seed(SEED);
            let mut ranked = tables.ranked(store.scratch());
            ranked.breadth_first(roots.iter());
            ranked.write_reached(&mut reached);
            out.insert(
                "reach".into(),
                Value::Array(reached.iter().map(CaseKey::write).collect()),
            );
        }
        for weighted in [false, true] {
            let mut label = BoundedMap::<_, u64, VB, Inline>::with_seed(SEED);
            let mut hops = BoundedMap::<_, u32, VB, Inline>::with_seed(SEED);
            let mut parent = BoundedMap::<_, _, VB, Inline>::with_seed(SEED);
            let mut first = BoundedMap::<_, _, VB, Inline>::with_seed(SEED);
            let mut via = BoundedMap::<_, _, VB, Inline>::with_seed(SEED);
            let mut ranked = tables.ranked(store.scratch());
            if weighted {
                ranked.shortest_paths(roots.iter());
                ranked.write_distance(&mut label);
            } else {
                ranked.breadth_first(roots.iter());
                ranked.write_hops(&mut hops);
            }
            ranked.write_parent(&mut parent);
            ranked.write_first(&mut first);
            ranked.write_via(&mut via);
            let pairs = |name: &str, entries: Vec<Value>| (name.to_string(), Value::Array(entries));
            let tree: serde_json::Map<String, Value> = [
                if weighted {
                    pairs(
                        "distance",
                        label.iter().map(|(k, d)| json!([k.write(), d])).collect(),
                    )
                } else {
                    pairs(
                        "hops",
                        hops.iter().map(|(k, h)| json!([k.write(), h])).collect(),
                    )
                },
                pairs(
                    "parent",
                    parent.iter().map(|(k, p)| json!([k.write(), p.write()])).collect(),
                ),
                pairs(
                    "first",
                    first.iter().map(|(k, f)| json!([k.write(), f.write()])).collect(),
                ),
                pairs(
                    "via",
                    via.iter().map(|(k, e)| json!([k.write(), e.write()])).collect(),
                ),
            ]
            .into_iter()
            .collect();
            let name = if weighted { "shortest_paths" } else { "breadth_first" };
            out.insert(name.into(), Value::Object(tree));
        }
        for scoped in [false, true] {
            let mut rank = BoundedMap::<_, u32, VB, Inline>::with_seed(SEED);
            let mut cycle = BoundedList::<_, VB, Inline>::new();
            let mut ranked = tables.ranked(store.scratch());
            if scoped {
                ranked.topological_order_from(roots.iter());
            } else {
                ranked.topological_order();
            }
            ranked.write_rank(&mut rank);
            ranked.write_cycle(&mut cycle);
            let name = if scoped {
                "topological_order_from"
            } else {
                "topological_order"
            };
            out.insert(
                name.into(),
                json!({
                    "rank": rank.iter().map(|(k, r)| json!([k.write(), r])).collect::<Vec<_>>(),
                    "cycle": cycle.as_slice().iter().map(CaseKey::write).collect::<Vec<_>>(),
                    "acyclic": ranked.acyclic(),
                }),
            );
        }
        out.insert("prune".into(), tables.prune(roots, &mut store));
        Value::Object(out)
    }};
}

/// The tables of `case` put in the order `nodes` and `edges` give the
/// positions of its entries, under `seed`, in storage `S`, and every
/// statement's answers over them.
fn answer<K: CaseKey, S: MapStorage>(
    case: &Case<K>,
    nodes: &[usize],
    edges: &[usize],
    seed: MapSeed,
) -> Value {
    if case.one_table {
        let mut tables = OneTable::<K, S> {
            table: BoundedMap::with_seed(seed),
        };
        for &at in nodes {
            let (_, tail, head, weight) = &case.edges[at];
            tables.table.put(
                tail.clone(),
                Up {
                    to: head.clone(),
                    weight: *weight,
                },
            );
        }
        answers!(tables, &case.roots)
    } else {
        let mut tables = TwoTables::<K, S> {
            nodes: BoundedMap::with_seed(seed),
            edges: BoundedMap::with_seed(seed),
            symmetric: case.symmetric,
        };
        for &at in nodes {
            tables.nodes.put(case.nodes[at].clone(), at as u32);
        }
        for &at in edges {
            let (key, tail, head, weight) = &case.edges[at];
            tables.edges.put(
                key.as_u64().expect("an integer entry key"),
                Link {
                    a: tail.clone(),
                    b: head.clone(),
                    weight: *weight,
                },
            );
        }
        answers!(tables, &case.roots)
    }
}

/// The cases `graph_model.py` wrote.
fn cases() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/forge/conformance/graph_cases.json");
    let text = std::fs::read_to_string(&path).expect("graph_cases.json");
    let file: Value = serde_json::from_str(&text).expect("graph_cases.json is JSON");
    assert_eq!(file["bound"], json!({ "vertices": VB, "entries": EB }));
    file["cases"].as_array().expect("cases").clone()
}

/// Each case with the order its tables are put in, as the model put them: in
/// one table that is both, the entries, else the vertices and the links.
fn put_order<K>(case: &Case<K>) -> (Vec<usize>, Vec<usize>) {
    let nodes = if case.one_table {
        (0..case.edges.len()).collect()
    } else {
        (0..case.nodes.len()).collect()
    };
    (nodes, (0..case.edges.len()).collect())
}

fn every_case(mut check: impl FnMut(&Value)) {
    for case in cases() {
        check(&case);
    }
}

#[test]
fn every_graph_call_answers_its_case() {
    fn holds<K: CaseKey>(raw: &Value) {
        let case = Case::<K>::read(raw);
        let (nodes, edges) = put_order(&case);
        let got = answer::<K, Inline>(&case, &nodes, &edges, SEED);
        assert_eq!(got, case.answers, "{}", case.note);
    }
    let mut count = 0;
    every_case(|raw| {
        count += 1;
        match raw["keys"].as_str().expect("keys") {
            "integer" => holds::<u64>(raw),
            "record" => holds::<Site>(raw),
            "text" => holds::<String>(raw),
            other => panic!("a case of keys {other}"),
        }
    });
    assert!(count >= 50, "{count} cases");
}

/// A deterministic shuffle: xorshift64, Fisher and Yates.
fn shuffled(n: usize, state: &mut u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        order.swap(i, (*state % (i as u64 + 1)) as usize);
    }
    order
}

/// The prune's tables keep the order their entries were put in, which is the
/// tables' history and no result of a statement: they are compared as the
/// sets of what they keep.
fn without_put_order(mut answers: Value) -> Value {
    for list in ["nodes", "edges"] {
        if let Some(Value::Array(kept)) = answers["prune"].get_mut(list) {
            kept.sort_by_key(|key| key.to_string());
        }
    }
    answers
}

#[test]
fn a_graph_answer_has_the_same_bytes_whatever_order_its_tables_were_put_in() {
    fn same<K: CaseKey>(raw: &Value) {
        let case = Case::<K>::read(raw);
        let (nodes, edges) = put_order(&case);
        let first = without_put_order(answer::<K, Inline>(&case, &nodes, &edges, SEED));
        let mut state = 0x0165_5EED_u64 ^ raw["seed"].as_u64().expect("a seed");
        for round in 0..6u64 {
            let nodes = shuffled(nodes.len(), &mut state);
            let edges = shuffled(edges.len(), &mut state);
            let seed = MapSeed::from_halves(state, round);
            for (storage, got) in [
                ("inline", answer::<K, Inline>(&case, &nodes, &edges, seed)),
                ("linear", answer::<K, Linear>(&case, &nodes, &edges, seed)),
                ("heap", answer::<K, Heap>(&case, &nodes, &edges, seed)),
            ] {
                assert_eq!(
                    without_put_order(got),
                    first,
                    "{}: put in the order {nodes:?} and {edges:?}, {storage}",
                    case.note
                );
            }
        }
    }
    every_case(|raw| match raw["keys"].as_str().expect("keys") {
        "integer" => same::<u64>(raw),
        "record" => same::<Site>(raw),
        "text" => same::<String>(raw),
        other => panic!("a case of keys {other}"),
    });
}

/// The most levels an element of a binary heap of `n` moves through:
/// `floor(log2 n) + 1`, which is `ceil(log2 (n + 1))` (D5 as decided while
/// building step 3, item 7).
fn height(n: u64) -> u64 {
    u64::from(u64::BITS - n.leading_zeros())
}

/// A graph of `n` vertices and `n` links drawn from `state`, on the heap,
/// each link of a weight below a thousand.
struct Large {
    nodes: BoundedMap<u64, u32, 20_000, Heap>,
    edges: BoundedMap<u64, Link<u64>, 20_000, Heap>,
}

fn large(n: usize, state: &mut u64) -> Large {
    let mut graph = Large {
        nodes: BoundedMap::with_seed(SEED),
        edges: BoundedMap::with_seed(SEED),
    };
    let mut draw = |below: u64| {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state % below
    };
    for v in 0..n as u64 {
        graph.nodes.put(v * 7919 % 1_000_003, v as u32);
    }
    for e in 0..n as u64 {
        let (a, b) = (draw(n as u64), draw(n as u64));
        graph.edges.put(
            e,
            Link {
                a: a * 7919 % 1_000_003,
                b: b * 7919 % 1_000_003,
                weight: draw(1000),
            },
        );
    }
    graph
}

/// Dijkstra's algorithm and Kahn's over `graph` from its least vertex: the
/// counts of each search's work, and the time of the fastest of five calls of
/// the first, its ranking with it.
fn measured(graph: &Large) -> (GraphWork, GraphWork, Duration) {
    let mut store = HeapGraphStore::new();
    let root = [0u64];
    let mut best = Duration::MAX;
    let mut dijkstra = None;
    for _ in 0..5 {
        let mut distance = BoundedMap::<u64, u64, 20_000, Heap>::with_seed(SEED);
        let began = Instant::now();
        let mut ranked = Ranked::new(
            &graph.nodes,
            &graph.edges,
            |_, row, vertex| vertex.of(&row.a),
            |_, row, vertex| vertex.of(&row.b),
            |_, row| row.weight,
            false,
            store.scratch(&graph.nodes, &graph.edges, false),
        );
        ranked.shortest_paths(root.iter());
        ranked.write_distance(&mut distance);
        best = best.min(began.elapsed());
        dijkstra = Some(ranked.work());
    }
    let mut ranked = Ranked::new(
        &graph.nodes,
        &graph.edges,
        |_, row, vertex| vertex.of(&row.a),
        |_, row, vertex| vertex.of(&row.b),
        |_, row| row.weight,
        false,
        store.scratch(&graph.nodes, &graph.edges, false),
    );
    ranked.topological_order();
    (dijkstra.expect("five calls"), ranked.work(), best)
}

#[test]
fn a_graph_call_does_work_within_its_bound() {
    let mut state = 0x0165_C8C8_u64;
    let mut times = Vec::new();
    for n in [10_000u64, 20_000] {
        let graph = large(n as usize, &mut state);
        let (v, e) = (graph.nodes.len() as u64, graph.edges.len() as u64);
        let (dijkstra, kahn, time) = measured(&graph);
        // Each arc is scanned at most once by a search, and a heap moves an
        // element at most its height for each push, decrease and pop: at most
        // (2V + E) heights for Dijkstra's algorithm (C8).
        assert!(
            dijkstra.scanned <= e,
            "{n}: {} arcs scanned of {e}",
            dijkstra.scanned
        );
        assert!(
            dijkstra.moves <= (2 * v + e) * height(v),
            "{n}: {} moves past (2V + E) heights",
            dijkstra.moves
        );
        // Kahn's algorithm reads each arc twice, to count and to count down,
        // and the witness once more; its heap moves at most 2V heights.
        assert!(
            kahn.scanned <= 3 * e,
            "{n}: {} arcs scanned of {e}",
            kahn.scanned
        );
        assert!(
            kahn.moves <= 2 * v * height(v),
            "{n}: {} moves past 2V heights",
            kahn.moves
        );
        times.push((n as f64, time.as_secs_f64()));
    }
    // The bound is (V + E) log V, with the ranking (V + E) log (V + E), which
    // grows 2.15 times from ten to twenty thousand. The time is held to one and
    // a half times that, 3.2, so a search whose time grows as V E, four times,
    // is caught, and the noise of one machine is not.
    let bound = |n: f64| 2.0 * n * n.log2();
    let allowed = 1.5 * bound(times[1].0) / bound(times[0].0);
    let ratio = times[1].1 / times[0].1.max(1e-9);
    assert!(
        ratio <= allowed,
        "the time grew {ratio:.2} times for twice the graph, past {allowed:.2}"
    );
}

#[test]
fn a_run_shorter_than_its_limits_is_refused_where_it_is_lent() {
    let limits = GraphLimits::new(4, 3, true);
    assert_eq!(limits.arcs, 6);
    assert_eq!(limits.vertex_words(), 8 * 4 + 1);
    let (mut vertex, mut entry, mut arc) = (
        vec![0u32; limits.vertex_words()],
        vec![0u32; limits.entry_words()],
        vec![0u32; limits.arc_words()],
    );
    let (mut weights, mut labels, mut marks, mut scope) =
        (vec![0u64; 6], vec![0u128; 4], vec![0u8; 4], vec![false; 4]);
    let made = GraphScratch::over(
        GraphRuns {
            vertex: &mut vertex,
            entry: &mut entry,
            arc: &mut arc,
            weights: &mut weights,
            labels: &mut labels,
            marks: &mut marks,
            scope: &mut scope,
        },
        limits,
    )
    .expect("runs as long as the limits ask");
    assert_eq!(made.limits(), limits);

    let mut short = vec![0u32; limits.arc_words() - 1];
    let refused = GraphScratch::over(
        GraphRuns {
            vertex: &mut vertex,
            entry: &mut entry,
            arc: &mut short,
            weights: &mut weights,
            labels: &mut labels,
            marks: &mut marks,
            scope: &mut scope,
        },
        limits,
    )
    .expect_err("an arc run one short");
    assert_eq!(
        refused,
        ScratchRefused {
            run: "arc",
            lent: 17,
            needed: 18
        }
    );
    // The widest limits of two graphs hold each of them.
    let other = GraphLimits::new(9, 2, false);
    assert_eq!(
        limits.widest(other),
        GraphLimits {
            vertices: 9,
            entries: 3,
            arcs: 6
        }
    );
}

/// The vertices `1` reaches over `1 -> 2 -> 3` with `4` apart, searched twice
/// in the working storage the storage `W` chooses, written where it lives.
fn reached_in_the_storage_of<W: GraphWorking>() -> Vec<u64> {
    let mut nodes = BoundedSet::<u64, VB, Inline>::with_seed(SEED);
    for key in [4u64, 3, 2, 1] {
        nodes.put(key);
    }
    let mut edges = BoundedMap::<u64, Link<u64>, EB, Inline>::with_seed(SEED);
    edges.put(
        10,
        Link {
            a: 1,
            b: 2,
            weight: 1,
        },
    );
    edges.put(
        11,
        Link {
            a: 2,
            b: 3,
            weight: 1,
        },
    );
    let mut slot = std::mem::MaybeUninit::<W::Store<VB, EB, AB>>::uninit();
    // SAFETY: the slot is valid for writes of the storage and aligned for it,
    // and holds nothing to drop.
    unsafe { <W::Store<VB, EB, AB> as WorkingStore>::write_new(slot.as_mut_ptr()) };
    // SAFETY: the storage was written a line above.
    let mut store = unsafe { slot.assume_init() };
    let mut reached = BoundedSet::<u64, VB, Inline>::with_seed(SEED);
    for _ in 0..2 {
        let mut ranked = Ranked::new(
            &nodes,
            &edges,
            |_, row, vertex| vertex.of(&row.a),
            |_, row, vertex| vertex.of(&row.b),
            |_, row| row.weight,
            false,
            store.lend(&nodes, &edges, false),
        );
        ranked.breadth_first([1u64].iter());
        ranked.write_reached(&mut reached);
    }
    reached.iter().copied().collect()
}

#[test]
fn a_working_storage_is_chosen_by_the_storage_of_the_tables() {
    assert_eq!(reached_in_the_storage_of::<Inline>(), [1, 2, 3]);
    assert_eq!(reached_in_the_storage_of::<Linear>(), [1, 2, 3]);
    assert_eq!(reached_in_the_storage_of::<Heap>(), [1, 2, 3]);
    // The storage built by value is the one written in place.
    let mut built = <<Inline as GraphWorking>::Store<VB, EB, AB> as WorkingStore>::new();
    assert_eq!(
        built.scratch().limits(),
        GraphLimits {
            vertices: VB,
            entries: EB,
            arcs: AB
        }
    );
}

#[test]
fn a_cycle_is_written_into_a_list_of_another_type_by_its_crossing() {
    // 1 -> 2 -> 1, and 3 after 2.
    let mut nodes = BoundedSet::<u64, VB, Inline>::with_seed(SEED);
    for key in [3u64, 2, 1] {
        nodes.put(key);
    }
    let mut edges = BoundedMap::<u64, Link<u64>, EB, Inline>::with_seed(SEED);
    for (key, a, b) in [(10u64, 1u64, 2u64), (11, 2, 1), (12, 2, 3)] {
        edges.put(key, Link { a, b, weight: 1 });
    }
    let mut store = GraphStore::<VB, EB, AB>::new();
    let mut ranked = Ranked::new(
        &nodes,
        &edges,
        |_, row, vertex| vertex.of(&row.a),
        |_, row, vertex| vertex.of(&row.b),
        |_, row| row.weight,
        false,
        store.scratch(),
    );
    ranked.topological_order();
    assert!(!ranked.acyclic());
    let mut keys = BoundedList::<u64, VB, Inline>::new();
    ranked.write_cycle(&mut keys);
    assert_eq!(keys.as_slice(), [1, 2]);
    let mut crossed = BoundedList::<String, VB, Inline>::new();
    ranked.write_cycle_by(&mut crossed, |key| format!("v{key}"));
    assert_eq!(crossed.as_slice(), ["v1".to_string(), "v2".to_string()]);
}
