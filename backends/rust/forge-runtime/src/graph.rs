// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The library of the graph statements (docs/adr/0165, D4 and D5): searches
//! over vertex numbers whose answers are functions of the graph alone.
//!
//! The searches are the loops of the steps of the module `core`, `while step(..) {}`, each
//! the loop the checked caller of `core` runs with its invariant, so that what
//! the loop computes is proved to be the specification of
//! `backends/rust/formal-spec/graph.rs` (C1), within the counts of work it
//! states (C8). Nothing is kept between calls and nothing is allocated: every
//! array a search writes is lent by its caller, one place per vertex, and the
//! results are numbers, [`NONE`] where there is none.
//!
//! The vertices are `0..n`, `n` one fewer than `arcs.start` holds. Each
//! driver asks of its caller what the specification asks of a graph: the rows
//! of [`Arcs`] each hold the arcs of one tail, `start` rising from `0` to the
//! count of arcs, every tail a vertex, and each array lent the length the
//! vertices or the arcs give it. An array of another length is a fault of the
//! caller, found by a bound check, never by a wrong answer.
//!
//! The module `adapter` turns a graph's two tables into those numbers and
//! rows, runs one of these searches in a working storage its caller lends, and
//! writes each result back by key ([`Ranked`], D5 and D6).

pub mod adapter;
pub mod core;

#[cfg(feature = "alloc")]
pub use self::adapter::HeapGraphStore;
pub use self::adapter::{
    sweep, sweep_one_table, Distance, GraphLimits, GraphRuns, GraphScratch, GraphStore, GraphTable,
    GraphWorking, Marked, Numbering, PrunedTable, Ranked, ScratchRefused, WorkingStore,
};
pub use self::core::{GraphWork, FOUND, NONE, SETTLED, UNSEEN};

use self::core::{
    begun, bfs_seed_step, bfs_step, clear_step, dijkstra_seed_step, dijkstra_step, fill_step,
    kahn_count_step, kahn_seed_step, kahn_step, least_left_step, least_place_step, pred_step,
    walk_back_step, write_cycle_step,
};

/// The arcs of a graph as rows: the arcs of `u` are the positions
/// `start[u]..start[u + 1]`, and at each position `tails` holds its tail,
/// `heads` its head (any number at or past the count of vertices leaves no
/// arc), `weights` its weight and `ranks` the rank of its entry's key among
/// the edges' keys. A search that reads no weight reads none of `weights`, and
/// one that keeps no arc reads none of `ranks`.
#[derive(Clone, Copy, Debug)]
pub struct Arcs<'a> {
    pub start: &'a [u32],
    pub tails: &'a [u32],
    pub heads: &'a [u32],
    pub weights: &'a [u64],
    pub ranks: &'a [u32],
}

/// What a search writes of each vertex: `mark`, [`SETTLED`] for a vertex
/// reached and [`UNSEEN`] for one not; and for a vertex reached, `hops`, the
/// count of arcs of its label, `parent` and `via`, the tail and the rank of the
/// arc it keeps, and `first`, the vertex after the root on its walk of
/// parents, each [`NONE`] for a root.
#[derive(Debug)]
pub struct Tree<'a> {
    pub mark: &'a mut [u8],
    pub hops: &'a mut [u32],
    pub parent: &'a mut [u32],
    pub via: &'a mut [u32],
    pub first: &'a mut [u32],
}

/// What Kahn's algorithm writes and works in: `order`, the vertices in the
/// order it takes them, and `rank`, each vertex's place in it, [`NONE`] for a
/// vertex it leaves; `indeg`, `heap` and `pos` are its working storage.
#[derive(Debug)]
pub struct Order<'a> {
    pub indeg: &'a mut [u32],
    pub heap: &'a mut [u32],
    pub pos: &'a mut [u32],
    pub order: &'a mut [u32],
    pub rank: &'a mut [u32],
}

/// The working storage of the witness cycle, one place per vertex each.
#[derive(Debug)]
pub struct Walk<'a> {
    pub pred: &'a mut [u32],
    pub seen: &'a mut [u32],
    pub path: &'a mut [u32],
}

/// Breadth-first search from `roots` (Moore 1959; CLRS 22.2): every weight read
/// as zero, each vertex's label is the count of arcs of a least walk to it.
/// `queue` is its working storage. The search of `<sce:reach>`,
/// `<sce:breadth-first>` and the mark of `<sce:prune>`.
pub fn breadth_first(
    arcs: &Arcs<'_>,
    roots: &[u32],
    tree: Tree<'_>,
    queue: &mut [u32],
) -> GraphWork {
    let Tree {
        mark,
        hops,
        parent,
        via,
        first,
    } = tree;
    let mut k: usize = 0;
    while clear_step(&mut k, mark) {}
    let mut search = begun();
    let mut k: usize = 0;
    while bfs_seed_step(&mut k, roots, mark, hops, parent, via, queue, &mut search) {}
    while bfs_step(
        arcs.start,
        arcs.heads,
        arcs.ranks,
        mark,
        hops,
        parent,
        via,
        first,
        queue,
        &mut search,
    ) {}
    search.work
}

/// Dijkstra's algorithm from `roots` (Dijkstra 1959; CLRS 24.3): each vertex's
/// label is the least sum of the weights of a walk to it and then the least
/// count of arcs, `dist` and `tree.hops`. `heap` and `pos` are its working
/// storage.
pub fn shortest_paths(
    arcs: &Arcs<'_>,
    roots: &[u32],
    tree: Tree<'_>,
    dist: &mut [u128],
    heap: &mut [u32],
    pos: &mut [u32],
) -> GraphWork {
    let Tree {
        mark,
        hops,
        parent,
        via,
        first,
    } = tree;
    let mut k: usize = 0;
    while clear_step(&mut k, mark) {}
    let mut k: usize = 0;
    while fill_step(&mut k, pos, NONE) {}
    let mut search = begun();
    let mut k: usize = 0;
    while dijkstra_seed_step(
        &mut k,
        roots,
        mark,
        dist,
        hops,
        parent,
        via,
        heap,
        pos,
        &mut search,
    ) {}
    while dijkstra_step(
        arcs.start,
        arcs.heads,
        arcs.weights,
        arcs.ranks,
        mark,
        dist,
        hops,
        parent,
        via,
        first,
        heap,
        pos,
        &mut search,
    ) {}
    search.work
}

/// Kahn's algorithm over the vertices `scope` holds (Kahn 1962; CLRS Exercise
/// 22.4-5), always taking the least vertex with no arc from a vertex of the
/// scope not yet taken: how many it takes, and the work.
pub fn topological_order(arcs: &Arcs<'_>, scope: &[bool], order: Order<'_>) -> (u32, GraphWork) {
    let Order {
        indeg,
        heap,
        pos,
        order,
        rank,
    } = order;
    let mut k: usize = 0;
    while fill_step(&mut k, indeg, 0) {}
    let mut k: usize = 0;
    while fill_step(&mut k, pos, NONE) {}
    let mut k: usize = 0;
    while fill_step(&mut k, rank, NONE) {}
    let mut search = begun();
    let mut i: usize = 0;
    while kahn_count_step(
        &mut i,
        arcs.tails,
        arcs.heads,
        scope,
        indeg,
        &mut search.work,
    ) {}
    let mut v: usize = 0;
    while kahn_seed_step(&mut v, scope, indeg, heap, pos, &mut search) {}
    while kahn_step(
        arcs.start,
        arcs.heads,
        scope,
        indeg,
        heap,
        pos,
        order,
        rank,
        &mut search,
    ) {}
    (search.settled, search.work)
}

/// The witness cycle of what Kahn's algorithm left (D2): from the least vertex
/// left, step each time to its least predecessor left, take the first repeated
/// stretch of that walk, and write it from its least vertex in the direction of
/// its arcs. `order`, `taken` and `rank` are what [`topological_order`]
/// wrote. The count of vertices written to `cycle`, none where no vertex is
/// left, and the work.
pub fn witness_cycle(
    arcs: &Arcs<'_>,
    scope: &[bool],
    rank: &[u32],
    walk: Walk<'_>,
    cycle: &mut [u32],
) -> (u32, GraphWork) {
    let Walk { pred, seen, path } = walk;
    let mut k: usize = 0;
    while fill_step(&mut k, pred, NONE) {}
    let mut k: usize = 0;
    while fill_step(&mut k, seen, NONE) {}
    let mut work = GraphWork {
        scanned: 0,
        moves: 0,
    };
    let mut i: usize = 0;
    while pred_step(&mut i, arcs.tails, arcs.heads, scope, rank, pred, &mut work) {}
    let mut v: usize = 0;
    while least_left_step(&mut v, scope, rank) {}
    if v == scope.len() {
        return (0, work);
    }
    let mut x: u32 = v as u32;
    let mut k: u32 = 0;
    while walk_back_step(&mut x, &mut k, pred, seen, path) {}
    let from = seen[x as usize];
    let mut j: u32 = from;
    let mut best: u32 = from;
    while least_place_step(&mut j, &mut best, k, path) {}
    let length = k - from;
    let mut c: u32 = 0;
    while write_cycle_step(&mut c, from, best, length, path, cycle) {}
    (length, work)
}
