// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The adapter of the graph statements (docs/adr/0165, D5): the two tables a
//! graph is declared over turned into the textbook's graph of vertex numbers,
//! searched by the proved core, and its answers written back by key.
//!
//! - The vertices are numbered `0` to `n - 1` in the ascending order of
//!   their keys by the one comparison (`sce_portable_bytes::compare::keys`,
//!   docs/adr/0151, D2), so a number's order is its key's order; the entries of
//!   `edges` are ranked the same way by their keys.
//! - Each entry whose two ends are vertices is an arc of their numbers, with
//!   its weight and its rank, and two arcs, one each way, on a symmetric graph,
//!   a loop staying one; an entry with an end that is no vertex is no arc (D1).
//!   The arcs are held as rows, the arcs of each tail together (CLRS 22.1).
//! - Each result is written in the order of the numbers, which is the order of
//!   the keys, so no result is sorted after the search (D2, "A result is
//!   written whole").
//! - A table is read in whatever order it walks its entries, the order of the
//!   puts or the order its type names (docs/adr/0207, D1): the ranking sorts
//!   the slots it read by the one comparison, and the keys of a table are
//!   distinct, so neither a number nor an answer depends on that order. A
//!   result whose type names an order takes each entry at its place in that
//!   order as it is put (docs/adr/0207, D4), so its walk is the order its type
//!   names, and one that names none is walked in the order of the numbers.
//!
//! It holds the number of the slot of each key, never a copy of it, and
//! decides nothing: it ranks by the comparison and copies. Nothing is kept
//! between calls: the numbers and the rows are built at each call, in a
//! working storage its caller lends ([`GraphScratch`], D6), from the tables
//! as they are there.
//!
//! A statement is three moves: [`Ranked::new`] ranks the tables and builds the
//! rows; one search runs ([`Ranked::breadth_first`],
//! [`Ranked::shortest_paths`], [`Ranked::topological_order`]); and its
//! results are written whole, each into the variable it names (`write_*`). A
//! prune marks by breadth-first search and then sweeps the tables
//! ([`Ranked::into_marks`], [`sweep`], [`sweep_one_table`]), so the roots
//! are read before either table is written.

use core::cmp::Ordering;

use sce_portable_bytes::compare;
use sce_portable_bytes::{
    BoundedList, BoundedMap, BoundedSet, ListStorage, MapCursor, MapKey, MapOrder, MapStorage,
};

use super::core::{GraphWork, NONE, SETTLED};
use super::{
    breadth_first, shortest_paths, topological_order, witness_cycle, Arcs, Order, Tree, Walk,
};

/// A table a graph is declared over (D1): a map or a set of any order
/// (docs/adr/0207, D1), whose entries are read by the numbers of the slots
/// they are held in. A set's entries carry no row, `()`.
pub trait GraphTable {
    /// The type of the table's keys.
    type Key: MapKey;
    /// The type of an entry's value: a map's value, `()` for a set.
    type Row;
    /// How many entries the table holds.
    fn entries(&self) -> usize;
    /// The number of the slot of the first entry in the table's order, or
    /// `None` for an empty table.
    fn first_slot(&self) -> Option<u32>;
    /// The number of the slot of the entry after the one in `slot`, or
    /// `None` after the last.
    fn slot_after(&self, slot: u32) -> Option<u32>;
    /// The key and the row of the entry held in the slot numbered `slot`.
    ///
    /// # Panics
    ///
    /// When the slot holds no entry: the table was written after the slot was
    /// read, which no statement does between its ranking and its search.
    fn entry_in(&self, slot: u32) -> (&Self::Key, &Self::Row);
}

/// A table a prune removes entries from (D2, "Removal").
pub trait PrunedTable: GraphTable {
    /// Take the entry held in the slot numbered `slot` out of the table, the
    /// others keeping their order and their slots (docs/adr/0108, D2;
    /// docs/adr/0207, D5).
    fn remove_in(&mut self, slot: u32);
}

/// The panic of a slot read that names no entry.
const WRITTEN_DURING_SEARCH: &str =
    "a graph's table was written between its ranking and its search";

impl<K: MapKey, V, const N: usize, S: MapStorage, O> GraphTable for BoundedMap<K, V, N, S, O> {
    type Key = K;
    type Row = V;

    fn entries(&self) -> usize {
        self.len()
    }

    fn first_slot(&self) -> Option<u32> {
        self.first().map(MapCursor::slot_number)
    }

    fn slot_after(&self, slot: u32) -> Option<u32> {
        let at = self.position_of_slot(slot)?;
        self.next_after(at).map(MapCursor::slot_number)
    }

    fn entry_in(&self, slot: u32) -> (&K, &V) {
        let at = self.position_of_slot(slot).expect(WRITTEN_DURING_SEARCH);
        (self.key_at(at), self.value_at(at))
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage, O: MapOrder<K>> PrunedTable
    for BoundedMap<K, V, N, S, O>
{
    fn remove_in(&mut self, slot: u32) {
        if let Some(at) = self.position_of_slot(slot) {
            self.remove_at(at);
        }
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O> GraphTable for BoundedSet<K, N, S, O> {
    type Key = K;
    type Row = ();

    fn entries(&self) -> usize {
        self.len()
    }

    fn first_slot(&self) -> Option<u32> {
        self.first().map(MapCursor::slot_number)
    }

    fn slot_after(&self, slot: u32) -> Option<u32> {
        let at = self.position_of_slot(slot)?;
        self.next_after(at).map(MapCursor::slot_number)
    }

    fn entry_in(&self, slot: u32) -> (&K, &()) {
        let at = self.position_of_slot(slot).expect(WRITTEN_DURING_SEARCH);
        (self.key_at(at), &())
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O: MapOrder<K>> PrunedTable
    for BoundedSet<K, N, S, O>
{
    fn remove_in(&mut self, slot: u32) {
        if let Some(at) = self.position_of_slot(slot) {
            self.remove_at(at);
        }
    }
}

/// The vertices of a graph, numbered in the ascending order of their keys:
/// what the expression of an arc's end names its vertex through. A
/// generated statement's `tail` and `head` are each `|key, row, vertex|
/// vertex.of(<the end>)`.
#[derive(Debug)]
pub struct Numbering<'g, T> {
    table: &'g T,
    sorted: &'g [u32],
}

impl<'g, T: GraphTable> Numbering<'g, T> {
    /// The number of the vertex whose key is `key` (one key under
    /// docs/adr/0108, D1), or [`NONE`] where no vertex has it.
    pub fn of<Q: MapKey + ?Sized>(&self, key: &Q) -> u32 {
        let (mut low, mut high) = (0usize, self.sorted.len());
        while low < high {
            let mid = low + (high - low) / 2;
            match compare::keys(self.key(mid), key) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return mid as u32,
            }
        }
        NONE
    }

    /// The key of the vertex numbered `number`.
    fn key(&self, number: usize) -> &'g T::Key {
        self.table.entry_in(self.sorted[number]).0
    }
}

/// How many runs of one place per vertex a working storage holds: the slots
/// of the vertices, the roots, the offsets of the rows and the six arrays a
/// search works in. The offsets hold one place more, which
/// [`GraphLimits::vertex_words`] adds once.
const VERTEX_ROWS: usize = 9;
/// How many runs of one place per entry of `edges`: the slots of the
/// entries, and the numbers of each entry's tail and head.
const ENTRY_ROWS: usize = 3;
/// How many runs of one place per arc: the tails, the heads and the ranks.
const ARC_ROWS: usize = 3;
/// How many arrays of one place per vertex a search works in.
const PHASE_ROWS: usize = 6;

/// The limits a graph's working storage is made for (D6): the vertices, the
/// entries of `edges`, and the arcs, which are the entries, or twice them on
/// a symmetric graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphLimits {
    /// The most vertices: the bound of `nodes`, or the slots lent it.
    pub vertices: usize,
    /// The most entries of `edges`.
    pub entries: usize,
    /// The most arcs.
    pub arcs: usize,
}

impl GraphLimits {
    /// The limits of a graph of at most `vertices` vertices and `entries`
    /// entries of `edges`, each two arcs where the graph is `symmetric`.
    pub const fn new(vertices: usize, entries: usize, symmetric: bool) -> Self {
        GraphLimits {
            vertices,
            entries,
            arcs: if symmetric { 2 * entries } else { entries },
        }
    }

    /// The limits that hold both `self` and `other`: what the one working
    /// storage of a machine's several graphs is made for (D6).
    pub const fn widest(self, other: GraphLimits) -> Self {
        const fn most(a: usize, b: usize) -> usize {
            if a < b {
                b
            } else {
                a
            }
        }
        GraphLimits {
            vertices: most(self.vertices, other.vertices),
            entries: most(self.entries, other.entries),
            arcs: most(self.arcs, other.arcs),
        }
    }

    /// The words the run of places per vertex holds.
    pub const fn vertex_words(self) -> usize {
        VERTEX_ROWS * self.vertices + 1
    }

    /// The words the run of places per entry holds.
    pub const fn entry_words(self) -> usize {
        ENTRY_ROWS * self.entries
    }

    /// The words the run of places per arc holds.
    pub const fn arc_words(self) -> usize {
        ARC_ROWS * self.arcs
    }
}

/// The runs of memory a graph's working storage is made over
/// ([`GraphScratch::over`]): each at least as long as [`GraphLimits`] says.
#[derive(Debug)]
pub struct GraphRuns<'s> {
    /// [`GraphLimits::vertex_words`] words.
    pub vertex: &'s mut [u32],
    /// [`GraphLimits::entry_words`] words.
    pub entry: &'s mut [u32],
    /// [`GraphLimits::arc_words`] words.
    pub arc: &'s mut [u32],
    /// A weight per arc.
    pub weights: &'s mut [u64],
    /// A label per vertex.
    pub labels: &'s mut [u128],
    /// A mark per vertex.
    pub marks: &'s mut [u8],
    /// A place in a topological order's scope per vertex.
    pub scope: &'s mut [bool],
}

/// A run lent for a graph's working storage that is shorter than the limits
/// it is made for ask (D6): refused where the storage is made, as a run past a
/// map's bound is (docs/adr/0154, D1), so no call is ever short of room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScratchRefused {
    /// Which run is short.
    pub run: &'static str,
    /// How many places it holds.
    pub lent: usize,
    /// How many the limits ask of it.
    pub needed: usize,
}

impl core::fmt::Display for ScratchRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{} places lent for a graph's {} run, where its limits need {}",
            self.lent, self.run, self.needed
        )
    }
}

/// A graph's working storage (D6): the runs one statement ranks, builds its
/// rows and searches in, lent by its caller for the call. A statechart lends
/// its own ([`GraphStore`]); a host lends one made over runs of memory of its
/// own ([`GraphScratch::over`]), for a graph over a table it lends.
#[derive(Debug)]
pub struct GraphScratch<'s> {
    runs: GraphRuns<'s>,
    limits: GraphLimits,
}

impl<'s> GraphScratch<'s> {
    /// The working storage of a graph within `limits`, over `runs`; refused
    /// where a run is shorter than the limits ask.
    pub fn over(runs: GraphRuns<'s>, limits: GraphLimits) -> Result<Self, ScratchRefused> {
        let short = |run: &'static str, lent: usize, needed: usize| {
            (lent < needed).then_some(ScratchRefused { run, lent, needed })
        };
        let refused = short("vertex", runs.vertex.len(), limits.vertex_words())
            .or_else(|| short("entry", runs.entry.len(), limits.entry_words()))
            .or_else(|| short("arc", runs.arc.len(), limits.arc_words()))
            .or_else(|| short("weight", runs.weights.len(), limits.arcs))
            .or_else(|| short("label", runs.labels.len(), limits.vertices))
            .or_else(|| short("mark", runs.marks.len(), limits.vertices))
            .or_else(|| short("scope", runs.scope.len(), limits.vertices));
        match refused {
            Some(refused) => Err(refused),
            None => Ok(GraphScratch { runs, limits }),
        }
    }

    /// The limits it was made for.
    pub fn limits(&self) -> GraphLimits {
        self.limits
    }
}

/// A graph's working storage held in place, the limits of its type reserved
/// (D6): what a machine whose tables hold their slots in place keeps for its
/// graphs, sized for the largest of them, `V` vertices, `E` entries of
/// `edges` and `A` arcs. `V` is at least one.
#[derive(Debug, Clone)]
pub struct GraphStore<const V: usize, const E: usize, const A: usize> {
    vertex: [[u32; V]; VERTEX_ROWS + 1],
    entry: [[u32; E]; ENTRY_ROWS],
    arc: [[u32; A]; ARC_ROWS],
    weights: [u64; A],
    labels: [u128; V],
    marks: [u8; V],
    scope: [bool; V],
}

impl<const V: usize, const E: usize, const A: usize> GraphStore<V, E, A> {
    /// The storage, every place zero.
    pub const fn new() -> Self {
        GraphStore {
            vertex: [[0; V]; VERTEX_ROWS + 1],
            entry: [[0; E]; ENTRY_ROWS],
            arc: [[0; A]; ARC_ROWS],
            weights: [0; A],
            labels: [0; V],
            marks: [0; V],
            scope: [false; V],
        }
    }

    /// The storage lent for one call.
    ///
    /// # Panics
    ///
    /// When `V` is zero, which no graph's type gives it.
    pub fn scratch(&mut self) -> GraphScratch<'_> {
        let limits = GraphLimits {
            vertices: V,
            entries: E,
            arcs: A,
        };
        GraphScratch::over(
            GraphRuns {
                vertex: self.vertex.as_flattened_mut(),
                entry: self.entry.as_flattened_mut(),
                arc: self.arc.as_flattened_mut(),
                weights: &mut self.weights,
                labels: &mut self.labels,
                marks: &mut self.marks,
                scope: &mut self.scope,
            },
            limits,
        )
        .expect("a graph store holds one more row of vertices than its runs ask")
    }
}

impl<const V: usize, const E: usize, const A: usize> Default for GraphStore<V, E, A> {
    fn default() -> Self {
        Self::new()
    }
}

/// A graph's working storage on the heap (D6), grown at each call up to what
/// the tables then hold: what a machine whose tables keep their slots on the
/// heap keeps for its graphs.
#[cfg(feature = "alloc")]
#[derive(Debug, Clone, Default)]
pub struct HeapGraphStore {
    vertex: alloc::vec::Vec<u32>,
    entry: alloc::vec::Vec<u32>,
    arc: alloc::vec::Vec<u32>,
    weights: alloc::vec::Vec<u64>,
    labels: alloc::vec::Vec<u128>,
    marks: alloc::vec::Vec<u8>,
    scope: alloc::vec::Vec<bool>,
}

#[cfg(feature = "alloc")]
impl HeapGraphStore {
    /// The storage, holding nothing.
    pub const fn new() -> Self {
        HeapGraphStore {
            vertex: alloc::vec::Vec::new(),
            entry: alloc::vec::Vec::new(),
            arc: alloc::vec::Vec::new(),
            weights: alloc::vec::Vec::new(),
            labels: alloc::vec::Vec::new(),
            marks: alloc::vec::Vec::new(),
            scope: alloc::vec::Vec::new(),
        }
    }

    /// The storage lent for one call over `nodes` and `edges`, grown to
    /// what they hold.
    pub fn scratch<N: GraphTable, E: GraphTable>(
        &mut self,
        nodes: &N,
        edges: &E,
        symmetric: bool,
    ) -> GraphScratch<'_> {
        let limits = GraphLimits::new(nodes.entries(), edges.entries(), symmetric);
        fn grown<T: Copy>(run: &mut alloc::vec::Vec<T>, len: usize, zero: T) -> &mut [T] {
            if run.len() < len {
                run.resize(len, zero);
            }
            run
        }
        GraphScratch::over(
            GraphRuns {
                vertex: grown(&mut self.vertex, limits.vertex_words(), 0),
                entry: grown(&mut self.entry, limits.entry_words(), 0),
                arc: grown(&mut self.arc, limits.arc_words(), 0),
                weights: grown(&mut self.weights, limits.arcs, 0),
                labels: grown(&mut self.labels, limits.vertices, 0),
                marks: grown(&mut self.marks, limits.vertices, 0),
                scope: grown(&mut self.scope, limits.vertices, false),
            },
            limits,
        )
        .expect("every run is grown to its limits")
    }
}

/// A graph's working storage as a generated machine keeps it (D6): made where
/// the machine is built, and lent to each statement over the two tables the
/// statement reads. One spelling for the storage held in place and the one on
/// the heap, so a machine's statements read the same whichever it keeps.
pub trait WorkingStore: Sized {
    /// The storage, holding nothing.
    fn new() -> Self;

    /// [`Self::new`] written at `dst` through its own address, so no value of
    /// the storage is held anywhere else, in a debug build as in an optimized
    /// one: what a machine writes its working storage with where the machine
    /// lives (docs/adr/0175, D2). A storage held in place is as large as the
    /// limits of its type, and one built by value and moved is a copy of them
    /// on the stack.
    ///
    /// # Safety
    ///
    /// `dst` is valid for writes of the storage and aligned for it, the
    /// address of a place being built taken with [`core::ptr::addr_of_mut!`];
    /// what it held is overwritten without being dropped.
    unsafe fn write_new(dst: *mut Self);

    /// The storage lent for one statement over `nodes` and `edges`.
    fn lend<N: GraphTable, T: GraphTable>(
        &mut self,
        nodes: &N,
        edges: &T,
        symmetric: bool,
    ) -> GraphScratch<'_>;
}

impl<const V: usize, const E: usize, const A: usize> WorkingStore for GraphStore<V, E, A> {
    fn new() -> Self {
        GraphStore::<V, E, A>::new()
    }

    unsafe fn write_new(dst: *mut Self) {
        // SAFETY: the caller's contract. Every place of the storage is an
        // integer or a `bool`, and all zero bytes are the value [`Self::new`]
        // holds in each: zero, and `false`.
        unsafe { dst.write_bytes(0, 1) }
    }

    fn lend<N: GraphTable, T: GraphTable>(
        &mut self,
        _nodes: &N,
        _edges: &T,
        _symmetric: bool,
    ) -> GraphScratch<'_> {
        self.scratch()
    }
}

#[cfg(feature = "alloc")]
impl WorkingStore for HeapGraphStore {
    fn new() -> Self {
        HeapGraphStore::new()
    }

    unsafe fn write_new(dst: *mut Self) {
        // SAFETY: the caller's contract.
        unsafe { dst.write(HeapGraphStore::new()) }
    }

    fn lend<N: GraphTable, T: GraphTable>(
        &mut self,
        nodes: &N,
        edges: &T,
        symmetric: bool,
    ) -> GraphScratch<'_> {
        self.scratch(nodes, edges, symmetric)
    }
}

/// The working storage a machine keeps for its graphs, chosen by the storage
/// its tables are held in (D6): `Self` is that storage, the one type a
/// generated machine names its collections' storage by. Tables held in place
/// keep the limits of the largest graph reserved in the machine
/// ([`GraphStore`]); tables on the heap keep a storage that grows to what
/// they hold (`HeapGraphStore`, under the feature `alloc`).
pub trait GraphWorking {
    /// The working storage of graphs of at most `V` vertices, `E` entries of
    /// `edges` and `A` arcs.
    type Store<const V: usize, const E: usize, const A: usize>: WorkingStore;
}

impl GraphWorking for sce_portable_bytes::Inline {
    type Store<const V: usize, const E: usize, const A: usize> = GraphStore<V, E, A>;
}

impl GraphWorking for sce_portable_bytes::Linear {
    type Store<const V: usize, const E: usize, const A: usize> = GraphStore<V, E, A>;
}

#[cfg(feature = "alloc")]
impl GraphWorking for sce_portable_bytes::Heap {
    type Store<const V: usize, const E: usize, const A: usize> = HeapGraphStore;
}

/// The value type of a `distance` result (D6): a label's sum, which the
/// build proves fits it.
pub trait Distance: Copy {
    /// The sum of a least label.
    fn of_sum(sum: u128) -> Self;
}

impl Distance for u64 {
    fn of_sum(sum: u128) -> Self {
        sum as u64
    }
}

impl Distance for u128 {
    fn of_sum(sum: u128) -> Self {
        sum
    }
}

/// Which search a [`Ranked`] graph has run, and what it found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Searched {
    /// None yet.
    Nothing,
    /// Breadth-first search, or Dijkstra's algorithm where `weighted`.
    Tree { weighted: bool },
    /// Kahn's algorithm: how many vertices it took of how many its scope
    /// held, and the length of the witness cycle.
    Order { taken: u32, scope: u32, cycle: u32 },
}

/// The arrays of one call, each cut to the vertices, entries and arcs it has.
struct Parts<'p> {
    vslot: &'p mut [u32],
    roots: &'p mut [u32],
    start: &'p mut [u32],
    phase: [&'p mut [u32]; PHASE_ROWS],
    eslot: &'p mut [u32],
    tails_of: &'p mut [u32],
    heads_of: &'p mut [u32],
    tails: &'p mut [u32],
    heads: &'p mut [u32],
    ranks: &'p mut [u32],
    weights: &'p mut [u64],
    labels: &'p mut [u128],
    marks: &'p mut [u8],
    scope: &'p mut [bool],
}

/// The runs cut into the arrays of a graph of `n` vertices, `m` entries and
/// `a` arcs, each array as long as what it holds.
fn parts<'p>(runs: &'p mut GraphRuns<'_>, n: usize, m: usize, a: usize) -> Parts<'p> {
    let (vslot, rest) = runs.vertex.split_at_mut(n);
    let (roots, rest) = rest.split_at_mut(n);
    let (start, rest) = rest.split_at_mut(n + 1);
    let (p0, rest) = rest.split_at_mut(n);
    let (p1, rest) = rest.split_at_mut(n);
    let (p2, rest) = rest.split_at_mut(n);
    let (p3, rest) = rest.split_at_mut(n);
    let (p4, rest) = rest.split_at_mut(n);
    let (p5, _) = rest.split_at_mut(n);
    let (eslot, rest) = runs.entry.split_at_mut(m);
    let (tails_of, rest) = rest.split_at_mut(m);
    let (heads_of, _) = rest.split_at_mut(m);
    let (tails, rest) = runs.arc.split_at_mut(a);
    let (heads, rest) = rest.split_at_mut(a);
    let (ranks, _) = rest.split_at_mut(a);
    Parts {
        vslot,
        roots,
        start,
        phase: [p0, p1, p2, p3, p4, p5],
        eslot,
        tails_of,
        heads_of,
        tails,
        heads,
        ranks,
        weights: &mut runs.weights[..a],
        labels: &mut runs.labels[..n],
        marks: &mut runs.marks[..n],
        scope: &mut runs.scope[..n],
    }
}

/// The slots of `table`'s entries, in its order, written into `slots`.
fn read_slots<T: GraphTable>(table: &T, slots: &mut [u32]) {
    let mut at = table.first_slot();
    let mut k = 0;
    while let Some(slot) = at {
        slots[k] = slot;
        k += 1;
        at = table.slot_after(slot);
    }
}

/// `slots` sorted by the ascending order of the keys of `table` they hold
/// (D5), by heapsort (Williams 1964; CLRS 6.4): in place, with no allocation,
/// in `O(n log n)` comparisons. The keys of a table are distinct, so the
/// order is strict and the result does not depend on the order `slots` came
/// in.
fn sort_by_keys<T: GraphTable>(table: &T, slots: &mut [u32]) {
    let after = |a: u32, b: u32| {
        compare::keys(table.entry_in(a).0, table.entry_in(b).0) == Ordering::Greater
    };
    let n = slots.len();
    let mut root = n / 2;
    while root > 0 {
        root -= 1;
        sift_down(slots, root, n, &after);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        slots.swap(0, end);
        sift_down(slots, 0, end, &after);
    }
}

/// The element at `root` of the max-heap `slots[..end]` moved down while a
/// child comes after it.
fn sift_down(slots: &mut [u32], mut root: usize, end: usize, after: &impl Fn(u32, u32) -> bool) {
    while root < end / 2 {
        let mut child = 2 * root + 1;
        if child + 1 < end && after(slots[child + 1], slots[child]) {
            child += 1;
        }
        if !after(slots[child], slots[root]) {
            return;
        }
        slots.swap(root, child);
        root = child;
    }
}

/// A graph's tables ranked and its arcs built as rows (D5), in a working
/// storage lent for the call: what one statement searches and writes its
/// results from.
#[derive(Debug)]
pub struct Ranked<'g, 's, N, E> {
    nodes: &'g N,
    edges: &'g E,
    runs: GraphRuns<'s>,
    n: usize,
    m: usize,
    a: usize,
    searched: Searched,
    work: GraphWork,
}

impl<'g, 's, N: GraphTable, E: GraphTable> Ranked<'g, 's, N, E> {
    /// The graph of `nodes` and `edges` (D1): the vertices numbered and the
    /// entries ranked by their keys, and an arc of each entry whose `tail`
    /// and `head` are vertices, of the weight `weight` gives it, both ways
    /// where `symmetric`. `tail` and `head` name a vertex by
    /// [`Numbering::of`] the key their expression computes. `nodes` and
    /// `edges` may be one table.
    ///
    /// # Panics
    ///
    /// When the tables hold more than `scratch` was made for, which the build
    /// and the host that made it rule out (D6).
    pub fn new<T, H, W>(
        nodes: &'g N,
        edges: &'g E,
        tail: T,
        head: H,
        weight: W,
        symmetric: bool,
        scratch: GraphScratch<'s>,
    ) -> Self
    where
        T: Fn(&E::Key, &E::Row, &Numbering<'_, N>) -> u32,
        H: Fn(&E::Key, &E::Row, &Numbering<'_, N>) -> u32,
        W: Fn(&E::Key, &E::Row) -> u64,
    {
        let GraphScratch { mut runs, limits } = scratch;
        let (n, m) = (nodes.entries(), edges.entries());
        let most = if symmetric { 2 * m } else { m };
        assert!(
            n <= limits.vertices && m <= limits.entries && most <= limits.arcs,
            "a graph's working storage was made for fewer vertices or entries than its tables hold"
        );
        // The vertices and the entries ranked, each entry's ends numbered, and
        // the arcs of each tail counted into the offset after it.
        let arcs = {
            let p = parts(&mut runs, n, m, 0);
            read_slots(nodes, p.vslot);
            sort_by_keys(nodes, p.vslot);
            read_slots(edges, p.eslot);
            sort_by_keys(edges, p.eslot);
            let vertex = Numbering {
                table: nodes,
                sorted: p.vslot,
            };
            p.start.fill(0);
            let mut arcs = 0usize;
            for ((slot, tail_of), head_of) in p
                .eslot
                .iter()
                .zip(p.tails_of.iter_mut())
                .zip(p.heads_of.iter_mut())
            {
                let (key, row) = edges.entry_in(*slot);
                let (t, h) = (tail(key, row, &vertex), head(key, row, &vertex));
                *tail_of = t;
                *head_of = h;
                if t == NONE || h == NONE {
                    continue;
                }
                p.start[t as usize + 1] += 1;
                arcs += 1;
                if symmetric && t != h {
                    p.start[h as usize + 1] += 1;
                    arcs += 1;
                }
            }
            arcs
        };
        // The arcs placed in their rows (CLRS 22.1), each row in the order of
        // its entries' ranks.
        {
            let p = parts(&mut runs, n, m, arcs);
            // The counts summed: each offset the start of its row.
            let mut total = 0;
            for offset in p.start.iter_mut() {
                total += *offset;
                *offset = total;
            }
            let mut place = |from: u32, to: u32, w: u64, r: usize| {
                let at = p.start[from as usize] as usize;
                p.start[from as usize] += 1;
                p.tails[at] = from;
                p.heads[at] = to;
                p.weights[at] = w;
                p.ranks[at] = r as u32;
            };
            for (r, ((slot, t), h)) in p
                .eslot
                .iter()
                .zip(p.tails_of.iter())
                .zip(p.heads_of.iter())
                .enumerate()
            {
                let (t, h) = (*t, *h);
                if t == NONE || h == NONE {
                    continue;
                }
                let (key, row) = edges.entry_in(*slot);
                let w = weight(key, row);
                place(t, h, w, r);
                if symmetric && t != h {
                    place(h, t, w, r);
                }
            }
            // Each offset now holds the end of its row, the start of the next:
            // moved one place on, they are the starts again.
            p.start.copy_within(0..n, 1);
            p.start[0] = 0;
        }
        Ranked {
            nodes,
            edges,
            runs,
            n,
            m,
            a: arcs,
            searched: Searched::Nothing,
            work: GraphWork {
                scanned: 0,
                moves: 0,
            },
        }
    }

    /// The roots' numbers written into `roots`, a root that is no vertex left
    /// out (D2): how many there are. A root set holds each key once, so at most
    /// `n` of them are vertices.
    fn number_roots<'r, Q, I>(&self, roots: I, sorted: &[u32], out: &mut [u32]) -> usize
    where
        Q: MapKey + ?Sized + 'r,
        I: IntoIterator<Item = &'r Q>,
    {
        let vertex = Numbering {
            table: self.nodes,
            sorted,
        };
        let mut k = 0;
        for root in roots {
            let number = vertex.of(root);
            if number != NONE && k < out.len() {
                out[k] = number;
                k += 1;
            }
        }
        k
    }

    /// Breadth-first search from `roots` (D3: `<sce:reach>`,
    /// `<sce:breadth-first>` and the mark of `<sce:prune>`).
    pub fn breadth_first<'r, Q, I>(&mut self, roots: I) -> &mut Self
    where
        Q: MapKey + ?Sized + 'r,
        I: IntoIterator<Item = &'r Q>,
    {
        self.tree(roots, false);
        self
    }

    /// Dijkstra's algorithm from `roots` (D3: `<sce:shortest-paths>`).
    pub fn shortest_paths<'r, Q, I>(&mut self, roots: I) -> &mut Self
    where
        Q: MapKey + ?Sized + 'r,
        I: IntoIterator<Item = &'r Q>,
    {
        self.tree(roots, true);
        self
    }

    fn tree<'r, Q, I>(&mut self, roots: I, weighted: bool)
    where
        Q: MapKey + ?Sized + 'r,
        I: IntoIterator<Item = &'r Q>,
    {
        let (n, m, a) = (self.n, self.m, self.a);
        let mut runs = core::mem::replace(&mut self.runs, empty_runs());
        {
            let p = parts(&mut runs, n, m, a);
            let count = self.number_roots(roots, p.vslot, p.roots);
            let arcs = Arcs {
                start: p.start,
                tails: p.tails,
                heads: p.heads,
                weights: p.weights,
                ranks: p.ranks,
            };
            let [hops, parent, via, first, queue, pos] = p.phase;
            let tree = Tree {
                mark: p.marks,
                hops,
                parent,
                via,
                first,
            };
            let work = if weighted {
                shortest_paths(&arcs, &p.roots[..count], tree, p.labels, queue, pos)
            } else {
                breadth_first(&arcs, &p.roots[..count], tree, queue)
            };
            self.add_work(work);
        }
        self.runs = runs;
        self.searched = Searched::Tree { weighted };
    }

    /// Kahn's algorithm over every vertex, and the witness cycle of what it
    /// leaves (D3: `<sce:topological-order>` with no roots).
    pub fn topological_order(&mut self) -> &mut Self {
        self.order_of(false);
        self
    }

    /// Kahn's algorithm over the vertices `roots` reach, and the witness
    /// cycle of what it leaves (D3: `<sce:topological-order>` with roots).
    pub fn topological_order_from<'r, Q, I>(&mut self, roots: I) -> &mut Self
    where
        Q: MapKey + ?Sized + 'r,
        I: IntoIterator<Item = &'r Q>,
    {
        self.tree(roots, false);
        self.order_of(true);
        self
    }

    /// Kahn's algorithm over every vertex, or over those the last search
    /// marked where `scoped`.
    fn order_of(&mut self, scoped: bool) {
        let (n, m, a) = (self.n, self.m, self.a);
        let mut runs = core::mem::replace(&mut self.runs, empty_runs());
        let searched = {
            let p = parts(&mut runs, n, m, a);
            let mut held = 0u32;
            for (inside, mark) in p.scope.iter_mut().zip(p.marks.iter()) {
                *inside = !scoped || *mark == SETTLED;
                held += u32::from(*inside);
            }
            let arcs = Arcs {
                start: p.start,
                tails: p.tails,
                heads: p.heads,
                weights: p.weights,
                ranks: p.ranks,
            };
            let [indeg, heap, pos, order, rank, cycle] = p.phase;
            let (taken, work) = topological_order(
                &arcs,
                p.scope,
                Order {
                    indeg: &mut *indeg,
                    heap: &mut *heap,
                    pos: &mut *pos,
                    order,
                    rank: &mut *rank,
                },
            );
            self.add_work(work);
            let mut length = 0;
            if taken < held {
                // The working arrays of Kahn's algorithm are spent, and the
                // witness's are made of them; the ranks are read.
                let (written, work) = witness_cycle(
                    &arcs,
                    p.scope,
                    rank,
                    Walk {
                        pred: indeg,
                        seen: heap,
                        path: pos,
                    },
                    cycle,
                );
                self.add_work(work);
                length = written;
            }
            Searched::Order {
                taken,
                scope: held,
                cycle: length,
            }
        };
        self.runs = runs;
        self.searched = searched;
    }

    fn add_work(&mut self, work: GraphWork) {
        self.work.scanned += work.scanned;
        self.work.moves += work.moves;
    }

    /// The work of the searches run so far (C8).
    pub fn work(&self) -> GraphWork {
        self.work
    }

    /// The key of the vertex numbered `v`.
    fn vertex_key(&self, v: usize) -> &'g N::Key {
        let nodes: &'g N = self.nodes;
        nodes.entry_in(self.runs.vertex[v]).0
    }

    /// The key of the entry of `edges` ranked `r`.
    fn entry_key(&self, r: usize) -> &'g E::Key {
        let edges: &'g E = self.edges;
        edges.entry_in(self.runs.entry[r]).0
    }

    /// The array of the phase row `row` of the search, cut to the vertices.
    fn phase(&self, row: usize) -> &[u32] {
        let at = 3 * self.n + 1 + row * self.n;
        &self.runs.vertex[at..at + self.n]
    }

    fn marks(&self) -> &[u8] {
        &self.runs.marks[..self.n]
    }

    /// Whether the search was a tree's: a result of a tree read after another
    /// search is a fault of the lowering.
    fn tree_searched(&self) {
        assert!(
            matches!(self.searched, Searched::Tree { .. }),
            "a graph's tree is read after a search that made none"
        );
    }

    /// The vertices reached, written whole into `out` (`reached`).
    pub fn write_reached<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedSet<N::Key, R, S, O>,
    ) where
        N::Key: Clone,
    {
        self.tree_searched();
        out.clear();
        for (v, mark) in self.marks().iter().enumerate() {
            if *mark == SETTLED {
                out.put(self.vertex_key(v).clone());
            }
        }
    }

    /// A map from each vertex reached to `value` of it, written whole into
    /// `out`, each put in the order of the keys and placed where the order
    /// of `out` places it; a vertex `value` answers `None` for is left out.
    fn write_by_vertex<V, const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, V, R, S, O>,
        value: impl Fn(usize) -> Option<V>,
    ) where
        N::Key: Clone,
    {
        out.clear();
        for (v, mark) in self.marks().iter().enumerate() {
            if *mark == SETTLED {
                if let Some(value) = value(v) {
                    out.put(self.vertex_key(v).clone(), value);
                }
            }
        }
    }

    /// The count of arcs of a least walk to each vertex reached (`hops`).
    pub fn write_hops<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, u32, R, S, O>,
    ) where
        N::Key: Clone,
    {
        self.tree_searched();
        let hops = self.phase(0);
        self.write_by_vertex(out, |v| Some(hops[v]));
    }

    /// The least sum of the weights of a walk to each vertex reached
    /// (`distance`).
    pub fn write_distance<D: Distance, const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, D, R, S, O>,
    ) where
        N::Key: Clone,
    {
        assert!(
            matches!(self.searched, Searched::Tree { weighted: true }),
            "a graph's distances are read after a search that summed no weight"
        );
        let labels = &self.runs.labels[..self.n];
        self.write_by_vertex(out, |v| Some(D::of_sum(labels[v])));
    }

    /// The parent of each vertex reached that is no root (`parent`).
    pub fn write_parent<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, N::Key, R, S, O>,
    ) where
        N::Key: Clone,
    {
        self.tree_searched();
        let parent = self.phase(1);
        self.write_by_vertex(out, |v| {
            (parent[v] != NONE).then(|| self.vertex_key(parent[v] as usize).clone())
        });
    }

    /// The key of the entry whose arc each vertex reached that is no root keeps
    /// (`via`).
    pub fn write_via<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, E::Key, R, S, O>,
    ) where
        N::Key: Clone,
        E::Key: Clone,
    {
        self.tree_searched();
        let via = self.phase(2);
        self.write_by_vertex(out, |v| {
            (via[v] != NONE).then(|| self.entry_key(via[v] as usize).clone())
        });
    }

    /// The vertex after the root on the walk of parents to each vertex reached
    /// that is no root (`first`).
    pub fn write_first<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, N::Key, R, S, O>,
    ) where
        N::Key: Clone,
    {
        self.tree_searched();
        let first = self.phase(3);
        self.write_by_vertex(out, |v| {
            (first[v] != NONE).then(|| self.vertex_key(first[v] as usize).clone())
        });
    }

    /// The order's counts: how many vertices it took and how many its scope
    /// held, and the length of the witness cycle.
    fn order(&self) -> (u32, u32, u32) {
        match self.searched {
            Searched::Order {
                taken,
                scope,
                cycle,
            } => (taken, scope, cycle),
            Searched::Nothing | Searched::Tree { .. } => {
                panic!("a graph's order is read after a search that made none")
            }
        }
    }

    /// Each vertex taken and its place in the order (`rank`).
    pub fn write_rank<const R: usize, S: MapStorage, O: MapOrder<N::Key>>(
        &self,
        out: &mut BoundedMap<N::Key, u32, R, S, O>,
    ) where
        N::Key: Clone,
    {
        self.order();
        let rank = self.phase(4);
        out.clear();
        for (v, place) in rank.iter().enumerate() {
            if *place != NONE {
                out.put(self.vertex_key(v).clone(), *place);
            }
        }
    }

    /// The witness cycle, empty where the order took every vertex of its
    /// scope (`cycle`).
    pub fn write_cycle<const R: usize, S: ListStorage>(&self, out: &mut BoundedList<N::Key, R, S>)
    where
        N::Key: Clone,
    {
        self.write_cycle_by(out, |key| key.clone());
    }

    /// [`Self::write_cycle`] into a list of another type than the keys', each
    /// key crossed by `element`: what a machine writes a cycle with whose list
    /// holds a record or a value of an enum in its own type while its map holds
    /// the key in the type the key's unit declares (docs/adr/0108, D6 item 4).
    pub fn write_cycle_by<T, const R: usize, S: ListStorage>(
        &self,
        out: &mut BoundedList<T, R, S>,
        element: impl Fn(&N::Key) -> T,
    ) {
        let (_, _, length) = self.order();
        let cycle = self.phase(5);
        out.clear();
        for v in &cycle[..length as usize] {
            // A cycle holds at most `n` vertices, and the build proves the
            // list's bound at least the vertices' (D6).
            let _ = out.push(element(self.vertex_key(*v as usize)));
        }
    }

    /// Whether the order took every vertex of its scope (`outcome`:
    /// `acyclic`, and `cyclic` otherwise).
    pub fn acyclic(&self) -> bool {
        let (taken, scope, _) = self.order();
        taken == scope
    }

    /// The marks of a breadth-first search, for a prune to sweep the tables
    /// by once this graph's borrows of them end.
    pub fn into_marks(self) -> Marked<'s> {
        self.tree_searched();
        Marked {
            runs: self.runs,
            n: self.n,
            m: self.m,
        }
    }
}

/// A run of no place, which a [`Ranked`] graph holds while it lends its own
/// runs to a search.
fn empty_runs<'s>() -> GraphRuns<'s> {
    GraphRuns {
        vertex: &mut [],
        entry: &mut [],
        arc: &mut [],
        weights: &mut [],
        labels: &mut [],
        marks: &mut [],
        scope: &mut [],
    }
}

/// What a prune's breadth-first search marked, which [`sweep`] removes the
/// rest of the tables by.
#[derive(Debug)]
pub struct Marked<'s> {
    runs: GraphRuns<'s>,
    n: usize,
    m: usize,
}

impl Marked<'_> {
    fn reached(&self, v: u32) -> bool {
        v != NONE && self.runs.marks[v as usize] == SETTLED
    }
}

/// The removal of D2 from the graph's two tables: the vertices not reached
/// leave `nodes`, and the entries whose tail and head do not both remain
/// leave `edges`, the rest keeping their order, of the puts or of the
/// comparison their type names (docs/adr/0108, D2; docs/adr/0207, D5). How
/// many vertices it removed.
pub fn sweep<N: PrunedTable, E: PrunedTable>(
    nodes: &mut N,
    edges: &mut E,
    marked: Marked<'_>,
) -> u32 {
    let removed = sweep_vertices(nodes, &marked);
    let m = marked.m;
    let (slots, rest) = marked.runs.entry.split_at(m);
    let (tails, rest) = rest.split_at(m);
    for ((slot, tail), head) in slots.iter().zip(tails).zip(&rest[..m]) {
        if !(marked.reached(*tail) && marked.reached(*head)) {
            edges.remove_in(*slot);
        }
    }
    removed
}

/// The removal of D2 from a graph whose `nodes` and `edges` are one table:
/// an entry is kept exactly when its key is reached. How many it removed.
pub fn sweep_one_table<T: PrunedTable>(table: &mut T, marked: Marked<'_>) -> u32 {
    sweep_vertices(table, &marked)
}

fn sweep_vertices<N: PrunedTable>(nodes: &mut N, marked: &Marked<'_>) -> u32 {
    let n = marked.n;
    let mut removed = 0u32;
    for (mark, slot) in marked.runs.marks[..n].iter().zip(&marked.runs.vertex[..n]) {
        if *mark != SETTLED {
            nodes.remove_in(*slot);
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use sce_portable_bytes::{
        BoundedMap, BoundedSet, Inline, MapOrder, MapSeed, PutOrder, PutOutcome,
    };

    use super::{sweep, GraphScratch, GraphStore, Ranked};

    /// The higher number first (docs/adr/0207, D2): the reverse of the one
    /// comparison the adapter ranks by, so a table of this order is walked
    /// neither as the numbers ascend nor as the keys were put.
    struct HigherFirst;

    impl MapOrder<u32> for HigherFirst {
        fn before(a: &u32, b: &u32) -> bool {
            a > b
        }
    }

    const SEED: MapSeed = MapSeed::from_halves(0x0165, 0x0207);

    /// The routers of a net, a set of the order `O`.
    type Routers<O> = BoundedSet<u32, 8, Inline, O>;
    /// Its links, each from the first router of its row to the second, a map
    /// of the order `O`.
    type Links<O> = BoundedMap<u32, (u32, u32), 8, Inline, O>;
    /// A result keyed by a router, a map of the order `O`.
    type ByRouter<O> = BoundedMap<u32, u32, 8, Inline, O>;
    type Keys = heapless::Vec<u32, 8>;
    type Pairs = heapless::Vec<(u32, u32), 8>;

    /// Six routers and eight links in tables of the order `O`, put in an order
    /// that neither ascends nor descends: two links from 1 to 3 (12 and 15),
    /// a link from 2 and one from 3 to 6 (16 and 17), a link between 4 and 5,
    /// which no walk from 1 reaches, and a link to 9, which is no router.
    fn net<O: MapOrder<u32>>() -> (Routers<O>, Links<O>) {
        let mut routers = Routers::<O>::with_seed(SEED);
        for router in [3, 1, 6, 4, 2, 5] {
            assert_eq!(routers.put(router), PutOutcome::Inserted);
        }
        let mut links = Links::<O>::with_seed(SEED);
        for (key, ends) in [
            (15, (1, 3)),
            (12, (1, 3)),
            (10, (1, 2)),
            (17, (3, 6)),
            (14, (3, 9)),
            (11, (2, 3)),
            (16, (2, 6)),
            (13, (4, 5)),
        ] {
            assert_eq!(links.put(key, ends), PutOutcome::Inserted);
        }
        (routers, links)
    }

    fn ranked<'g, 's, O>(
        routers: &'g Routers<O>,
        links: &'g Links<O>,
        scratch: GraphScratch<'s>,
    ) -> Ranked<'g, 's, Routers<O>, Links<O>> {
        Ranked::new(
            routers,
            links,
            |_, row, vertex| vertex.of(&row.0),
            |_, row, vertex| vertex.of(&row.1),
            |_, _| 0,
            false,
            scratch,
        )
    }

    fn pairs<O>(map: &ByRouter<O>) -> Pairs {
        map.iter().map(|(key, value)| (*key, *value)).collect()
    }

    /// What the statements over [`net`] write from router 1, the tables and
    /// every result of the order `O`: the walk of each result of a
    /// breadth-first search, then the count a prune removed and the walk of
    /// each table after it.
    struct Written {
        reached: Keys,
        hops: Pairs,
        parent: Pairs,
        via: Pairs,
        removed: u32,
        routers: Keys,
        links: Keys,
    }

    fn written<O: MapOrder<u32>>() -> Written {
        let (mut routers, mut links) = net::<O>();
        let mut store = GraphStore::<8, 8, 8>::new();
        let root = [1u32];
        let mut reached = Routers::<O>::with_seed(SEED);
        let mut hops = ByRouter::<O>::with_seed(SEED);
        let mut parent = ByRouter::<O>::with_seed(SEED);
        let mut via = ByRouter::<O>::with_seed(SEED);
        {
            let mut graph = ranked(&routers, &links, store.scratch());
            graph.breadth_first(root.iter());
            graph.write_reached(&mut reached);
            graph.write_hops(&mut hops);
            graph.write_parent(&mut parent);
            graph.write_via(&mut via);
        }
        let marked = {
            let mut graph = ranked(&routers, &links, store.scratch());
            graph.breadth_first(root.iter());
            graph.into_marks()
        };
        let removed = sweep(&mut routers, &mut links, marked);
        Written {
            reached: reached.iter().copied().collect(),
            hops: pairs(&hops),
            parent: pairs(&parent),
            via: pairs(&via),
            removed,
            routers: routers.iter().copied().collect(),
            links: links.iter().map(|(key, _)| *key).collect(),
        }
    }

    /// docs/adr/0165, "A table or a result whose type names its order": a
    /// graph over tables whose type names an order (docs/adr/0207) is ranked,
    /// searched and pruned as one over tables of the put order. The answer is
    /// the same entries, each tie broken by the least key whatever order the
    /// tables walk their entries in: the parent of 6 is 2 and its arc 16,
    /// though a table that walks the higher key first meets 17, from 3,
    /// before it, and the arc of 3 is 12, not 15. A result is walked in the
    /// order its own type names, the order of the keys where it names none,
    /// and a prune leaves each table in its order. Red if the adapter reads a
    /// table or writes a result of the put order alone, where it does not
    /// compile, or if a number followed the order its table is walked in.
    #[test]
    fn a_graph_over_tables_that_name_an_order_answers_as_over_tables_of_the_put_order() {
        let put = written::<PutOrder>();
        assert_eq!(&put.reached[..], &[1u32, 2, 3, 6]);
        assert_eq!(&put.hops[..], &[(1u32, 0u32), (2, 1), (3, 1), (6, 2)]);
        assert_eq!(&put.parent[..], &[(2u32, 1u32), (3, 1), (6, 2)]);
        assert_eq!(&put.via[..], &[(2u32, 10u32), (3, 12), (6, 16)]);
        assert_eq!(put.removed, 2);
        assert_eq!(&put.routers[..], &[3u32, 1, 6, 2]);
        assert_eq!(&put.links[..], &[15u32, 12, 10, 17, 11, 16]);

        let ordered = written::<HigherFirst>();
        assert_eq!(&ordered.reached[..], &[6u32, 3, 2, 1]);
        assert_eq!(&ordered.hops[..], &[(6u32, 2u32), (3, 1), (2, 1), (1, 0)]);
        assert_eq!(&ordered.parent[..], &[(6u32, 2u32), (3, 1), (2, 1)]);
        assert_eq!(&ordered.via[..], &[(6u32, 16u32), (3, 12), (2, 10)]);
        assert_eq!(ordered.removed, 2);
        assert_eq!(&ordered.routers[..], &[6u32, 3, 2, 1]);
        assert_eq!(&ordered.links[..], &[17u32, 16, 15, 12, 11, 10]);
    }
}
