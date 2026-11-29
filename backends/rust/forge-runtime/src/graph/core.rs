// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The proved core of the graph statements (docs/adr/0165, D5): searches over
//! vertex numbers, proved by Verus against `backends/rust/formal-spec/graph.rs`
//! and `fixpoint.rs`, which this file includes by path under `cfg(verus_only)`
//! (D8: C1 and C8; docs/adr/0115, D13).
//!
//! The core reads only numbers. The vertices are `0..n`, numbered by the
//! adapter in the order of their keys; the arcs are held as rows, the arcs of
//! each tail together (CLRS 22.1): `start[u]..start[u + 1]` are the positions of
//! the arcs of `u`, and at each position `tails`, `heads`, `weights` and
//! `ranks` hold the arc's tail, its head, its weight and the rank of its
//! entry's key among the edges' keys. A head that is no vertex's number leaves
//! no arc (D1). A result is a number per vertex, [`NONE`] where there is none.
//!
//! - Breadth-first search, with a queue of numbers ([`bfs_step`]): the vertices
//!   reached, the count of arcs of a least walk to each, and the canonical
//!   breadth-first tree. It is the search of `<sce:reach>`, `<sce:breadth-first>`
//!   and the mark of `<sce:prune>`.
//! - Dijkstra's algorithm, with a binary heap of numbers keyed by the label and
//!   then the number, whose keys decrease ([`dijkstra_step`]): the least label
//!   of a walk to each vertex reached, and the canonical shortest-path tree.
//! - Kahn's algorithm, with a binary heap of the numbers whose arcs from
//!   vertices not taken are all counted down ([`kahn_step`]): the topological
//!   order that always takes the least free vertex, and what it leaves.
//! - The witness cycle of what it leaves ([`walk_back_step`] and the steps
//!   around it).
//!
//! A tie is broken by the number, and the arc a vertex keeps is the least by
//! its tail and then its rank, compared when the arc is scanned: every tail
//! whose label plus its arc's is a vertex's label is settled before that
//! vertex, since its label is lower, so the arc kept is the least of D2 whatever
//! the order of the arcs.
//!
//! Each search is a loop whose body is one step, `while step(..) {}`; the loops
//! are the drivers of `super` (the module `graph`), and the checked callers at
//! the end of this file run each loop with its invariant, so that the steps, as
//! the loop runs them, are proved to compute the specification (C1). A loop is no
//! function of this file: its invariant is an attribute on an expression, which
//! stable Rust does not take. Each step counts its work in [`GraphWork`], and the
//! checked callers prove its bound (C8): a search scans each arc at most once,
//! and a heap moves an element at most its height for each push, decrease and
//! pop. `docs/formal/proofs.json` declares the proof, what it includes and the
//! changes of this code it must refuse.

#[cfg(verus_only)]
use vstd::prelude::*;

/// The least fixed point the specification states `Reach` by.
#[cfg(verus_only)]
#[path = "../../../formal-spec/fixpoint.rs"]
pub mod fixpoint;

/// The specification each search here is proved to compute.
#[cfg(verus_only)]
#[path = "../../../formal-spec/graph.rs"]
pub mod spec;

/// No vertex: a number that is no vertex's, and a parent, a via, a first or a
/// rank that is not there.
#[cfg_attr(verus_only, verus_verify)]
pub const NONE: u32 = u32::MAX;

/// A vertex a search has not found.
#[cfg_attr(verus_only, verus_verify)]
pub const UNSEEN: u8 = 0;
/// A vertex a search found, whose label may still fall.
#[cfg_attr(verus_only, verus_verify)]
pub const FOUND: u8 = 1;
/// A vertex a search settled: its label is its least, and its arcs are
/// scanned once.
#[cfg_attr(verus_only, verus_verify)]
pub const SETTLED: u8 = 2;

/// The counts of a call's work (docs/adr/0165, D5 and C8).
#[cfg_attr(verus_only, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphWork {
    /// The arcs read, each at most once by a search.
    pub scanned: u64,
    /// The moves of an element in a binary heap.
    pub moves: u64,
}

/// Where a search stands between two of its steps.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Search {
    /// The vertex whose arcs are being scanned, or [`NONE`].
    pub vertex: u32,
    /// The next position of its row.
    pub at: u32,
    /// The end of its row.
    pub end: u32,
    /// How many vertices are settled, or taken.
    pub settled: u32,
    /// How many vertices the frontier's array holds: the end of the queue, or
    /// the length of the heap.
    pub held: u32,
    /// How many vertices were found.
    pub found: u32,
    /// The work so far.
    pub work: GraphWork,
}

/// A search that has not begun.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(made =>
    ensures
        made == begun_spec(),
        made.vertex == NONE,
        made.at == 0,
        made.end == 0,
        made.settled == 0,
        made.held == 0,
        made.found == 0,
        made.work.scanned == 0,
        made.work.moves == 0,
))]
pub const fn begun() -> Search {
    Search {
        vertex: NONE,
        at: 0,
        end: 0,
        settled: 0,
        held: 0,
        found: 0,
        work: GraphWork {
            scanned: 0,
            moves: 0,
        },
    }
}

/// The arc at a position is taken before the one a vertex keeps: of a lower
/// tail, or of the same tail and a lower rank (D2).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(sooner =>
    ensures
        sooner == !spec::not_after((parent as int, through as int), (tail as int, rank as int)),
))]
pub fn earlier(tail: u32, rank: u32, parent: u32, through: u32) -> bool {
    tail < parent || (tail == parent && rank < through)
}

/// Whether the vertex `a` goes before `b` in a heap: by their labels, the sum
/// and then the count, where the heap is `keyed`, and then by their numbers.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(sooner =>
    requires
        keyed ==> (a as int) < dist.len() && (b as int) < dist.len() && (a as int) < hops.len()
            && (b as int) < hops.len(),
    ensures
        sooner == ahead(keyed, dist@, hops@, a as int, b as int),
))]
pub fn before(a: u32, b: u32, keyed: bool, dist: &[u128], hops: &[u32]) -> bool {
    if keyed {
        let (x, y) = (a as usize, b as usize);
        if dist[x] != dist[y] {
            return dist[x] < dist[y];
        }
        if hops[x] != hops[y] {
            return hops[x] < hops[y];
        }
        return b > a;
    }
    a < b
}

/// The element at place `i` of a heap of `held` moved up while it goes
/// before its parent; the count of moves.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(moves =>
    requires
        heap_shaped(old(heap)@, old(pos)@, _held as int, pos_len(old(pos)@)),
        keys_cover(keyed, dist@, hops@, pos_len(old(pos)@)),
        0 <= i < _held,
        ordered_except(old(heap)@, _held as int, keyed, dist@, hops@, i as int),
        below_grandparent(old(heap)@, _held as int, keyed, dist@, hops@, i as int),
    ensures
        heap_shaped(final(heap)@, final(pos)@, _held as int, pos_len(old(pos)@)),
        ordered(final(heap)@, _held as int, keyed, dist@, hops@),
        same_members(old(pos)@, final(pos)@),
        moves <= height(i as int + 1) - 1,
    decreases i,
))]
pub fn sift_up(
    i: usize,
    _held: usize,
    heap: &mut [u32],
    pos: &mut [u32],
    keyed: bool,
    dist: &[u128],
    hops: &[u32],
) -> u64 {
    if i == 0 {
        #[cfg(verus_only)]
        proof! {
            lemma_ordered_except_root(heap@, _held as int, keyed, dist@, hops@);
            lemma_height_at_least_one(1);
        }
        return 0;
    }
    let up = (i - 1) / 2;
    if !before(heap[i], heap[up], keyed, dist, hops) {
        #[cfg(verus_only)]
        proof! {
            lemma_still_is_ordered(heap@, _held as int, keyed, dist@, hops@, i as int);
            lemma_height_at_least_one(i as int + 1);
        }
        return 0;
    }
    let (a, b) = (heap[i], heap[up]);
    #[cfg(verus_only)]
    proof! {
        lemma_swap_up(heap@, pos@, _held as int, keyed, dist@, hops@, i as int);
    }
    heap[i] = b;
    heap[up] = a;
    pos[b as usize] = i as u32;
    pos[a as usize] = up as u32;
    #[cfg(verus_only)]
    proof! {
        lemma_height_of_parent(i as int);
        lemma_height_of_a_heap_of_numbers(i as int + 1);
    }
    1 + sift_up(up, _held, heap, pos, keyed, dist, hops)
}

/// The element at place `i` of a heap of `held` moved down while a child goes
/// before it, the child that goes first; the count of moves.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(moves =>
    requires
        heap_shaped(old(heap)@, old(pos)@, held as int, pos_len(old(pos)@)),
        keys_cover(keyed, dist@, hops@, pos_len(old(pos)@)),
        0 <= i < held,
        ordered_below(old(heap)@, held as int, keyed, dist@, hops@, i as int),
        children_below_parent(old(heap)@, held as int, keyed, dist@, hops@, i as int),
    ensures
        heap_shaped(final(heap)@, final(pos)@, held as int, pos_len(old(pos)@)),
        ordered(final(heap)@, held as int, keyed, dist@, hops@),
        same_members(old(pos)@, final(pos)@),
        moves <= height(held as int) - height(i as int + 1),
    decreases held - i,
))]
pub fn sift_down(
    i: usize,
    held: usize,
    heap: &mut [u32],
    pos: &mut [u32],
    keyed: bool,
    dist: &[u128],
    hops: &[u32],
) -> u64 {
    let left = 2 * (i as u64) + 1;
    if left >= held as u64 {
        #[cfg(verus_only)]
        proof! {
            lemma_leaf_is_ordered(heap@, held as int, keyed, dist@, hops@, i as int);
            lemma_height_grows(i as int + 1, held as int);
        }
        return 0;
    }
    let left = left as usize;
    let right = left + 1;
    let child = if right < held && before(heap[right], heap[left], keyed, dist, hops) {
        right
    } else {
        left
    };
    #[cfg(verus_only)]
    proof! {
        lemma_least_child(heap@, held as int, keyed, dist@, hops@, i as int, child as int);
        lemma_height_of_a_heap_of_numbers(held as int);
    }
    if !before(heap[child], heap[i], keyed, dist, hops) {
        #[cfg(verus_only)]
        proof! {
            lemma_children_after_are_ordered(heap@, held as int, keyed, dist@, hops@, i as int, child as int);
            lemma_height_grows(i as int + 1, held as int);
        }
        return 0;
    }
    let (a, b) = (heap[i], heap[child]);
    #[cfg(verus_only)]
    proof! {
        lemma_swap_down(heap@, pos@, held as int, keyed, dist@, hops@, i as int, child as int);
        lemma_height_of_child(i as int, child as int, held as int);
        lemma_height_at_least_one(child as int + 1);
    }
    heap[i] = b;
    heap[child] = a;
    pos[b as usize] = i as u32;
    pos[a as usize] = child as u32;
    1 + sift_down(child, held, heap, pos, keyed, dist, hops)
}

/// `v`, in no heap, put in a heap of `held`; the count of moves.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(moves =>
    requires
        heap_shaped(old(heap)@, old(pos)@, held as int, pos_len(old(pos)@)),
        keys_cover(keyed, dist@, hops@, pos_len(old(pos)@)),
        ordered(old(heap)@, held as int, keyed, dist@, hops@),
        (v as int) < pos_len(old(pos)@),
        old(pos)@[v as int] == NONE,
        (held as int) < old(heap)@.len(),
    ensures
        heap_shaped(final(heap)@, final(pos)@, held + 1, pos_len(old(pos)@)),
        ordered(final(heap)@, held + 1, keyed, dist@, hops@),
        joined(old(pos)@, final(pos)@, v as int),
        moves <= height(held as int + 1) - 1,
))]
pub fn push(
    v: u32,
    held: u32,
    heap: &mut [u32],
    pos: &mut [u32],
    keyed: bool,
    dist: &[u128],
    hops: &[u32],
) -> u64 {
    let i = held as usize;
    heap[i] = v;
    pos[v as usize] = held;
    #[cfg(verus_only)]
    proof! {
        lemma_pushed_shape(old(heap)@, old(pos)@, heap@, pos@, held as int, keyed, dist@, hops@, v as int);
    }
    sift_up(i, i + 1, heap, pos, keyed, dist, hops)
}

/// The vertex that goes first, taken out of a heap of `held`, with the count
/// of moves.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(taken =>
    requires
        heap_shaped(old(heap)@, old(pos)@, held as int, pos_len(old(pos)@)),
        keys_cover(keyed, dist@, hops@, pos_len(old(pos)@)),
        ordered(old(heap)@, held as int, keyed, dist@, hops@),
        held >= 1,
    ensures
        taken.0 == old(heap)@[0],
        first_of_heap(old(heap)@, held as int, keyed, dist@, hops@),
        heap_shaped(final(heap)@, final(pos)@, held - 1, pos_len(old(pos)@)),
        ordered(final(heap)@, held - 1, keyed, dist@, hops@),
        left_out(old(pos)@, final(pos)@, taken.0 as int),
        taken.1 <= height(held as int) - 1,
))]
pub fn pop(
    held: u32,
    heap: &mut [u32],
    pos: &mut [u32],
    keyed: bool,
    dist: &[u128],
    hops: &[u32],
) -> (u32, u64) {
    #[cfg(verus_only)]
    proof! {
        lemma_the_root_goes_first(heap@, held as int, keyed, dist@, hops@);
    }
    let top = heap[0];
    let last = held as usize - 1;
    if last == 0 {
        pos[top as usize] = NONE;
        #[cfg(verus_only)]
        proof! {
            lemma_popped_alone(old(heap)@, old(pos)@, heap@, pos@, keyed, dist@, hops@);
            lemma_height_at_least_one(1);
        }
        return (top, 0);
    }
    let moved = heap[last];
    heap[0] = moved;
    pos[moved as usize] = 0;
    pos[top as usize] = NONE;
    #[cfg(verus_only)]
    proof! {
        lemma_popped_shape(old(heap)@, old(pos)@, heap@, pos@, held as int, keyed, dist@, hops@);
        lemma_height_grows(1, last as int);
        lemma_height_grows(last as int, held as int);
    }
    (top, sift_down(0, last, heap, pos, keyed, dist, hops))
}

/// The row of the arcs of `u`: its first position and the end of its row.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(bounds =>
    requires
        (u as int) + 1 < start.len(),
    ensures
        bounds == (start@[u as int], start@[u as int + 1]),
))]
pub fn row(start: &[u32], u: u32) -> (u32, u32) {
    (start[u as usize], start[u as usize + 1])
}

/// The first of a vertex as it is settled: none for a root, whose count of
/// arcs is zero; itself where its parent is a root; and its parent's first
/// otherwise.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(found =>
    requires
        (u as int) < hops.len(),
        hops.len() == parent.len(),
        hops.len() == first.len(),
        hops@[u as int] != 0 ==> (parent@[u as int] as int) < hops.len(),
    ensures
        found == first_as_settled(hops@, parent@, first@, u),
))]
pub fn settled_first(u: u32, hops: &[u32], parent: &[u32], first: &[u32]) -> u32 {
    let v = u as usize;
    if hops[v] == 0 {
        return NONE;
    }
    let p = parent[v] as usize;
    if hops[p] == 0 {
        u
    } else {
        first[p]
    }
}

/// One step of readying a search: the vertex `*k` marked unseen. False once
/// every vertex is.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    ensures
        more == (*old(k) < old(mark)@.len()),
        more ==> *final(k) == *old(k) + 1 && final(mark)@ == old(mark)@.update(*old(k) as int, UNSEEN),
        !more ==> *final(k) == *old(k) && final(mark)@ == old(mark)@,
))]
pub fn clear_step(k: &mut usize, mark: &mut [u8]) -> bool {
    if *k < mark.len() {
        mark[*k] = UNSEEN;
        *k += 1;
        true
    } else {
        false
    }
}

/// One root of a breadth-first search: a vertex not yet found is found, with
/// no arc, and queued. False once every root is read.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        old(queue)@.len() == old(mark)@.len(),
        old(mark)@.len() < NONE,
        old(search).found == old(search).held,
        forall|v: int| 0 <= v < old(mark)@.len() && old(mark)@[v] == UNSEEN ==> (old(search).held as int)
            < old(mark)@.len(),
    ensures
        more == (*old(k) < roots.len()),
        more ==> *final(k) == *old(k) + 1,
        !more ==> *final(k) == *old(k),
        ({
            let r = roots@[*old(k) as int] as int;
            if more && r < old(mark)@.len() && old(mark)@[r] == UNSEEN {
                &&& final(mark)@ == old(mark)@.update(r, FOUND)
                &&& final(hops)@ == old(hops)@.update(r, 0u32)
                &&& final(parent)@ == old(parent)@.update(r, NONE)
                &&& final(through)@ == old(through)@.update(r, NONE)
                &&& final(queue)@ == old(queue)@.update(old(search).held as int, r as u32)
                &&& *final(search) == grown(*old(search))
            } else {
                &&& final(mark)@ == old(mark)@
                &&& final(hops)@ == old(hops)@
                &&& final(parent)@ == old(parent)@
                &&& final(through)@ == old(through)@
                &&& final(queue)@ == old(queue)@
                &&& *final(search) == *old(search)
            }
        }),
))]
#[allow(clippy::too_many_arguments)]
pub fn bfs_seed_step(
    k: &mut usize,
    roots: &[u32],
    mark: &mut [u8],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    queue: &mut [u32],
    search: &mut Search,
) -> bool {
    if *k >= roots.len() {
        return false;
    }
    let r = roots[*k];
    *k += 1;
    let v = r as usize;
    if v < mark.len() && mark[v] == UNSEEN {
        mark[v] = FOUND;
        hops[v] = 0;
        parent[v] = NONE;
        through[v] = NONE;
        queue[search.held as usize] = r;
        search.held += 1;
        search.found += 1;
    }
    true
}

/// One step of breadth-first search: an arc of the vertex being scanned, which
/// finds its head or offers it a tie; the end of a row; or the next vertex of
/// the queue settled. False once the queue is spent.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        search_shaped(start@, heads@, ranks@, old(mark)@, *old(search)),
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        old(first)@.len() == old(mark)@.len(),
        old(queue)@.len() == old(mark)@.len(),
        old(search).vertex != NONE ==> (old(hops)@[old(search).vertex as int] as int) < old(mark)@.len(),
        old(search).found == old(search).held,
        old(search).settled <= old(search).held,
        old(search).held as int <= old(mark)@.len(),
        forall|k: int|
            0 <= k < old(search).held ==> ((#[trigger] old(queue)@[k]) as int) < old(mark)@.len()
                && old(mark)@[old(queue)@[k] as int] != UNSEEN,
        forall|v: int|
            0 <= v < old(mark)@.len() && old(mark)@[v] != UNSEEN && old(hops)@[v] != 0 ==> (
            (#[trigger] old(parent)@[v]) as int) < old(mark)@.len(),
        forall|v: int| 0 <= v < old(mark)@.len() && #[trigger] old(mark)@[v] == UNSEEN ==> (old(search).held
            as int) < old(mark)@.len(),
    ensures
        more == !bfs_resting(*old(search)),
        bfs_moved(
            start@,
            heads@,
            ranks@,
            old(mark)@,
            old(hops)@,
            old(parent)@,
            old(through)@,
            old(first)@,
            old(queue)@,
            *old(search),
            final(mark)@,
            final(hops)@,
            final(parent)@,
            final(through)@,
            final(first)@,
            final(queue)@,
            *final(search),
        ),
))]
#[allow(clippy::too_many_arguments)]
pub fn bfs_step(
    start: &[u32],
    heads: &[u32],
    ranks: &[u32],
    mark: &mut [u8],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    first: &mut [u32],
    queue: &mut [u32],
    search: &mut Search,
) -> bool {
    let n = mark.len();
    if search.vertex != NONE {
        if search.at < search.end {
            let at = search.at as usize;
            let u = search.vertex;
            search.at += 1;
            search.work.scanned += 1;
            let h = heads[at];
            let head = h as usize;
            if head < n {
                let count = hops[u as usize] + 1;
                if mark[head] == UNSEEN {
                    mark[head] = FOUND;
                    hops[head] = count;
                    parent[head] = u;
                    through[head] = ranks[at];
                    queue[search.held as usize] = h;
                    search.held += 1;
                    search.found += 1;
                } else if mark[head] == FOUND
                    && hops[head] == count
                    && earlier(u, ranks[at], parent[head], through[head])
                {
                    parent[head] = u;
                    through[head] = ranks[at];
                }
            }
        } else {
            search.vertex = NONE;
        }
        return true;
    }
    if search.settled < search.held {
        let u = queue[search.settled as usize];
        let v = u as usize;
        search.settled += 1;
        mark[v] = SETTLED;
        first[v] = settled_first(u, hops, parent, first);
        search.vertex = u;
        let (at, end) = row(start, u);
        search.at = at;
        search.end = end;
        return true;
    }
    false
}

/// One root of Dijkstra's algorithm: a vertex not yet found is found, with the
/// label zero and no arc, and put in the heap. False once every root is read.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        heap_shaped(old(heap)@, old(pos)@, old(search).held as int, old(mark)@.len() as int),
        ordered(old(heap)@, old(search).held as int, true, old(dist)@, old(hops)@),
        old(dist)@.len() == old(mark)@.len(),
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        forall|v: int| 0 <= v < old(mark)@.len() ==> (#[trigger] old(pos)@[v] != NONE) == (old(mark)@[v] == FOUND),
        old(search).found < NONE,
        old(search).work.moves as int + height(old(mark)@.len() as int) < u64::MAX,
    ensures
        more == (*old(k) < roots.len()),
        more ==> *final(k) == *old(k) + 1,
        !more ==> *final(k) == *old(k),
        heap_shaped(final(heap)@, final(pos)@, final(search).held as int, old(mark)@.len() as int),
        ordered(final(heap)@, final(search).held as int, true, final(dist)@, final(hops)@),
        forall|v: int| 0 <= v < old(mark)@.len() ==> (#[trigger] final(pos)@[v] != NONE) == (final(mark)@[v] == FOUND),
        ({
            let r = roots@[*old(k) as int] as int;
            if more && r < old(mark)@.len() && old(mark)@[r] == UNSEEN {
                &&& final(mark)@ == old(mark)@.update(r, FOUND)
                &&& final(dist)@ == old(dist)@.update(r, 0u128)
                &&& final(hops)@ == old(hops)@.update(r, 0u32)
                &&& final(parent)@ == old(parent)@.update(r, NONE)
                &&& final(through)@ == old(through)@.update(r, NONE)
                &&& final(search).held == old(search).held + 1
                &&& final(search).found == old(search).found + 1
                &&& final(search).settled == old(search).settled
                &&& final(search).vertex == old(search).vertex
                &&& final(search).work.scanned == old(search).work.scanned
                &&& final(search).work.moves <= old(search).work.moves + height(old(mark)@.len() as int)
            } else {
                &&& final(mark)@ == old(mark)@
                &&& final(dist)@ == old(dist)@
                &&& final(hops)@ == old(hops)@
                &&& final(parent)@ == old(parent)@
                &&& final(through)@ == old(through)@
                &&& final(heap)@ == old(heap)@
                &&& final(pos)@ == old(pos)@
                &&& *final(search) == *old(search)
            }
        }),
))]
#[allow(clippy::too_many_arguments)]
pub fn dijkstra_seed_step(
    k: &mut usize,
    roots: &[u32],
    mark: &mut [u8],
    dist: &mut [u128],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    heap: &mut [u32],
    pos: &mut [u32],
    search: &mut Search,
) -> bool {
    if *k >= roots.len() {
        return false;
    }
    let r = roots[*k];
    *k += 1;
    let v = r as usize;
    if v < mark.len() && mark[v] == UNSEEN {
        #[cfg(verus_only)]
        proof! {
            lemma_a_heap_has_room(heap@, pos@, mark@, search.held as int, v as int);
        }
        mark[v] = FOUND;
        dist[v] = 0;
        hops[v] = 0;
        parent[v] = NONE;
        through[v] = NONE;
        #[cfg(verus_only)]
        proof! {
            lemma_an_outsider_keeps_the_order(
                heap@, pos@, search.held as int, old(dist)@, old(hops)@, dist@, hops@, v as int,
            );
            lemma_height_grows(search.held as int + 1, mark@.len() as int);
        }
        let moves = push(r, search.held, heap, pos, true, dist, hops);
        search.held += 1;
        search.found += 1;
        search.work.moves += moves;
        #[cfg(verus_only)]
        proof! {
            lemma_membership_follows(old(pos)@, pos@, old(mark)@, mark@, v as int, FOUND);
        }
    }
    true
}

/// One step of Dijkstra's algorithm: an arc of the vertex being settled, which
/// finds its head, lowers its label or offers it a tie; the end of a row; or
/// the vertex the heap holds first, settled. False once the heap is empty.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        search_shaped(start@, heads@, ranks@, old(mark)@, *old(search)),
        weights@.len() == heads@.len(),
        heap_shaped(old(heap)@, old(pos)@, old(search).held as int, old(mark)@.len() as int),
        ordered(old(heap)@, old(search).held as int, true, old(dist)@, old(hops)@),
        old(dist)@.len() == old(mark)@.len(),
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        old(first)@.len() == old(mark)@.len(),
        forall|v: int|
            0 <= v < old(mark)@.len() ==> (#[trigger] old(pos)@[v] != NONE) == (old(mark)@[v] == FOUND),
        old(search).vertex != NONE ==> (old(hops)@[old(search).vertex as int] as int) < old(mark)@.len()
            && (old(dist)@[old(search).vertex as int] as int) <= (old(mark)@.len() - 1) * u64::MAX,
        old(search).found < NONE,
        old(search).settled < NONE,
        old(search).work.moves as int + height(old(mark)@.len() as int) < u64::MAX,
        forall|v: int|
            0 <= v < old(mark)@.len() && old(mark)@[v] == FOUND && old(hops)@[v] != 0 ==> (
            (#[trigger] old(parent)@[v]) as int) < old(mark)@.len(),
    ensures
        more == !(old(search).vertex == NONE && old(search).held == 0),
        dijkstra_moved(
            start@,
            heads@,
            weights@,
            ranks@,
            old(mark)@,
            old(dist)@,
            old(hops)@,
            old(parent)@,
            old(through)@,
            old(first)@,
            old(heap)@,
            old(pos)@,
            *old(search),
            final(mark)@,
            final(dist)@,
            final(hops)@,
            final(parent)@,
            final(through)@,
            final(first)@,
            final(heap)@,
            final(pos)@,
            *final(search),
        ),
))]
#[allow(clippy::too_many_arguments)]
pub fn dijkstra_step(
    start: &[u32],
    heads: &[u32],
    weights: &[u64],
    ranks: &[u32],
    mark: &mut [u8],
    dist: &mut [u128],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    first: &mut [u32],
    heap: &mut [u32],
    pos: &mut [u32],
    search: &mut Search,
) -> bool {
    #[cfg(verus_only)]
    proof! {
        lemma_height_nonneg(mark@.len() as int);
    }
    let n = mark.len();
    if search.vertex != NONE {
        if search.at < search.end {
            let at = search.at as usize;
            let u = search.vertex;
            let t = u as usize;
            search.at += 1;
            search.work.scanned += 1;
            let h = heads[at];
            let head = h as usize;
            if head < n && mark[head] != SETTLED {
                #[cfg(verus_only)]
                proof! {
                    lemma_a_sum_fits(dist@[t as int] as int, weights@[at as int] as int, n as int);
                }
                let sum = dist[t] + weights[at] as u128;
                let count = hops[t] + 1;
                if mark[head] == UNSEEN {
                    #[cfg(verus_only)]
                    proof! {
                        lemma_a_heap_has_room(heap@, pos@, mark@, search.held as int, head as int);
                    }
                    mark[head] = FOUND;
                    dist[head] = sum;
                    hops[head] = count;
                    parent[head] = u;
                    through[head] = ranks[at];
                    #[cfg(verus_only)]
                    proof! {
                        lemma_an_outsider_keeps_the_order(
                            heap@, pos@, search.held as int, old(dist)@, old(hops)@, dist@, hops@,
                            head as int,
                        );
                        lemma_height_grows(search.held as int + 1, n as int);
                    }
                    let moves = push(h, search.held, heap, pos, true, dist, hops);
                    search.held += 1;
                    search.found += 1;
                    search.work.moves += moves;
                    #[cfg(verus_only)]
                    proof! {
                        lemma_membership_follows(old(pos)@, pos@, old(mark)@, mark@, head as int, FOUND);
                    }
                } else if sum < dist[head] || (sum == dist[head] && count < hops[head]) {
                    dist[head] = sum;
                    hops[head] = count;
                    parent[head] = u;
                    through[head] = ranks[at];
                    #[cfg(verus_only)]
                    proof! {
                        lemma_a_lower_key_rises(
                            heap@, pos@, search.held as int, old(dist)@, old(hops)@, dist@, hops@,
                            head as int,
                        );
                        lemma_height_grows(pos@[head as int] as int + 1, n as int);
                    }
                    let moves = sift_up(
                        pos[head] as usize,
                        search.held as usize,
                        heap,
                        pos,
                        true,
                        dist,
                        hops,
                    );
                    search.work.moves += moves;
                } else if sum == dist[head]
                    && count == hops[head]
                    && earlier(u, ranks[at], parent[head], through[head])
                {
                    parent[head] = u;
                    through[head] = ranks[at];
                }
            }
        } else {
            search.vertex = NONE;
        }
        return true;
    }
    if search.held > 0 {
        #[cfg(verus_only)]
        proof! {
            lemma_height_grows(search.held as int, n as int);
        }
        let (u, moves) = pop(search.held, heap, pos, true, dist, hops);
        search.held -= 1;
        search.settled += 1;
        search.work.moves += moves;
        let v = u as usize;
        #[cfg(verus_only)]
        proof! {
            lemma_membership_follows(old(pos)@, pos@, old(mark)@, old(mark)@.update(v as int, SETTLED), v as int, SETTLED);
        }
        mark[v] = SETTLED;
        first[v] = settled_first(u, hops, parent, first);
        search.vertex = u;
        let (at, end) = row(start, u);
        search.at = at;
        search.end = end;
        return true;
    }
    false
}

/// One step of filling an array: the place `*k` holds `value`. False once
/// every place does.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    ensures
        more == (*old(k) < old(xs)@.len()),
        more ==> *final(k) == *old(k) + 1 && final(xs)@ == old(xs)@.update(*old(k) as int, value),
        !more ==> *final(k) == *old(k) && final(xs)@ == old(xs)@,
))]
pub fn fill_step(k: &mut usize, xs: &mut [u32], value: u32) -> bool {
    if *k < xs.len() {
        xs[*k] = value;
        *k += 1;
        true
    } else {
        false
    }
}

/// One arc counted for Kahn's algorithm: an arc between two vertices of the
/// scope adds one to its head's count of arcs from vertices not taken. False
/// once every arc is read.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        tails@.len() == heads@.len(),
        tails@.len() <= u32::MAX,
        scope@.len() == old(indeg)@.len(),
        forall|j: int| 0 <= j < tails@.len() ==> ((#[trigger] tails@[j]) as int) < old(indeg)@.len(),
        forall|v: int| 0 <= v < old(indeg)@.len() ==> (#[trigger] old(indeg)@[v]) as int <= *old(i) as int,
        (old(work).scanned as int) < u64::MAX - tails@.len(),
    ensures
        more == (*old(i) < tails@.len()),
        more ==> *final(i) == *old(i) + 1 && final(work).scanned == old(work).scanned + 1
            && final(work).moves == old(work).moves,
        more ==> final(indeg)@ == (if counted(tails@, heads@, scope@, *old(i) as int) {
            old(indeg)@.update(
                heads@[*old(i) as int] as int,
                (old(indeg)@[heads@[*old(i) as int] as int] + 1) as u32,
            )
        } else {
            old(indeg)@
        }),
        !more ==> *final(i) == *old(i) && final(indeg)@ == old(indeg)@ && *final(work) == *old(work),
))]
pub fn kahn_count_step(
    i: &mut usize,
    tails: &[u32],
    heads: &[u32],
    scope: &[bool],
    indeg: &mut [u32],
    work: &mut GraphWork,
) -> bool {
    if *i >= heads.len() {
        return false;
    }
    let at = *i;
    *i += 1;
    work.scanned += 1;
    let tail = tails[at] as usize;
    let head = heads[at] as usize;
    if head < indeg.len() && scope[tail] && scope[head] {
        indeg[head] += 1;
    }
    true
}

/// One vertex seeded for Kahn's algorithm: a vertex of the scope with no arc
/// counted is free, and goes in the heap. False once every vertex is looked
/// at.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        heap_shaped(old(heap)@, old(pos)@, old(search).held as int, indeg@.len() as int),
        unkeyed(old(heap)@, old(search).held as int),
        scope@.len() == indeg@.len(),
        old(search).held as int <= *old(v) as int,
        forall|w: int| *old(v) as int <= w < indeg@.len() ==> #[trigger] old(pos)@[w] == NONE,
        old(search).work.moves as int + height(indeg@.len() as int) < u64::MAX,
    ensures
        more == (*old(v) < indeg@.len()),
        more ==> *final(v) == *old(v) + 1,
        !more ==> *final(v) == *old(v),
        heap_shaped(final(heap)@, final(pos)@, final(search).held as int, indeg@.len() as int),
        unkeyed(final(heap)@, final(search).held as int),
        final(search).vertex == old(search).vertex,
        final(search).settled == old(search).settled,
        final(search).work.scanned == old(search).work.scanned,
        final(search).work.moves <= old(search).work.moves + height(indeg@.len() as int),
        if more && scope@[*old(v) as int] && indeg@[*old(v) as int] == 0 {
            &&& joined(old(pos)@, final(pos)@, *old(v) as int)
            &&& final(search).held == old(search).held + 1
        } else {
            &&& final(pos)@ == old(pos)@
            &&& final(heap)@ == old(heap)@
            &&& final(search).held == old(search).held
            &&& final(search).work.moves == old(search).work.moves
        },
))]
pub fn kahn_seed_step(
    v: &mut usize,
    scope: &[bool],
    indeg: &[u32],
    heap: &mut [u32],
    pos: &mut [u32],
    search: &mut Search,
) -> bool {
    #[cfg(verus_only)]
    proof! {
        lemma_height_nonneg(indeg@.len() as int);
    }
    if *v >= indeg.len() {
        return false;
    }
    let u = *v;
    *v += 1;
    if scope[u] && indeg[u] == 0 {
        #[cfg(verus_only)]
        proof! {
            lemma_unkeyed_is_any(heap@, search.held as int);
            lemma_height_grows(search.held as int + 1, indeg@.len() as int);
        }
        let moves = push(u as u32, search.held, heap, pos, false, &[], &[]);
        search.held += 1;
        search.work.moves += moves;
        #[cfg(verus_only)]
        proof! {
            lemma_unkeyed_is_any(heap@, search.held as int);
        }
    }
    true
}

/// One step of Kahn's algorithm: an arc of the vertex taken last, which counts
/// down its head and frees it at zero; the end of a row; or the least free
/// vertex taken. False once no vertex is free.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        start@.len() == old(indeg)@.len() + 1,
        forall|u: int| 0 <= u < start@.len() ==> ((#[trigger] start@[u]) as int) <= heads@.len(),
        forall|u: int| 0 <= u < old(indeg)@.len() ==> #[trigger] rises_at(start@, u),
        scope@.len() == old(indeg)@.len(),
        old(order)@.len() == old(indeg)@.len(),
        old(rank)@.len() == old(indeg)@.len(),
        heap_shaped(old(heap)@, old(pos)@, old(search).held as int, old(indeg)@.len() as int),
        unkeyed(old(heap)@, old(search).held as int),
        old(search).vertex != NONE ==> (old(search).vertex as int) < old(indeg)@.len() && old(search).at
            <= old(search).end && (old(search).end as int) <= heads@.len(),
        (old(search).work.scanned as int) < u64::MAX,
        old(search).work.moves as int + height(old(indeg)@.len() as int) < u64::MAX,
        scanning(*old(search)) && head_of(heads@, *old(search)) < old(indeg)@.len()
            && scope@[head_of(heads@, *old(search))] ==> old(indeg)@[head_of(heads@, *old(search))] >= 1
            && (old(indeg)@[head_of(heads@, *old(search))] == 1 ==> old(pos)@[head_of(heads@, *old(search))]
            == NONE),
        old(search).vertex == NONE && old(search).held > 0 ==> (old(search).settled as int) < old(indeg)@.len(),
    ensures
        more == !(old(search).vertex == NONE && old(search).held == 0),
        kahn_moved(
            start@,
            heads@,
            scope@,
            old(indeg)@,
            old(heap)@,
            old(pos)@,
            old(rank)@,
            old(order)@,
            *old(search),
            final(indeg)@,
            final(heap)@,
            final(pos)@,
            final(rank)@,
            final(order)@,
            *final(search),
        ),
))]
#[allow(clippy::too_many_arguments)]
pub fn kahn_step(
    start: &[u32],
    heads: &[u32],
    scope: &[bool],
    indeg: &mut [u32],
    heap: &mut [u32],
    pos: &mut [u32],
    order: &mut [u32],
    rank: &mut [u32],
    search: &mut Search,
) -> bool {
    #[cfg(verus_only)]
    proof! {
        lemma_height_nonneg(indeg@.len() as int);
    }
    let n = indeg.len();
    if search.vertex != NONE {
        if search.at < search.end {
            let at = search.at as usize;
            search.at += 1;
            search.work.scanned += 1;
            let head = heads[at] as usize;
            if head < n && scope[head] {
                indeg[head] -= 1;
                if indeg[head] == 0 {
                    #[cfg(verus_only)]
                    proof! {
                        lemma_unkeyed_is_any(heap@, search.held as int);
                        lemma_a_heap_has_room_for(heap@, pos@, search.held as int, head as int);
                        lemma_height_grows(search.held as int + 1, n as int);
                    }
                    let moves = push(head as u32, search.held, heap, pos, false, &[], &[]);
                    search.held += 1;
                    search.work.moves += moves;
                    #[cfg(verus_only)]
                    proof! {
                        lemma_unkeyed_is_any(heap@, search.held as int);
                    }
                }
            }
        } else {
            search.vertex = NONE;
        }
        return true;
    }
    if search.held > 0 {
        #[cfg(verus_only)]
        proof! {
            lemma_unkeyed_is_any(heap@, search.held as int);
            lemma_height_grows(search.held as int, n as int);
        }
        let (u, moves) = pop(search.held, heap, pos, false, &[], &[]);
        search.held -= 1;
        search.work.moves += moves;
        #[cfg(verus_only)]
        proof! {
            lemma_unkeyed_is_any(heap@, search.held as int);
            lemma_unkeyed_first_is_any(old(heap)@, old(search).held as int);
        }
        order[search.settled as usize] = u;
        rank[u as usize] = search.settled;
        search.settled += 1;
        search.vertex = u;
        let (at, end) = row(start, u);
        search.at = at;
        search.end = end;
        return true;
    }
    false
}

/// One arc read for the least predecessors: an arc of the scope between two
/// vertices Kahn's order left lowers its head's predecessor to its tail. False
/// once every arc is read.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        tails@.len() == heads@.len(),
        scope@.len() == old(pred)@.len(),
        rank@.len() == old(pred)@.len(),
        forall|j: int| 0 <= j < tails@.len() ==> ((#[trigger] tails@[j]) as int) < old(pred)@.len(),
        (old(work).scanned as int) < u64::MAX,
    ensures
        more == (*old(i) < tails@.len()),
        more ==> *final(i) == *old(i) + 1 && final(work).scanned == old(work).scanned + 1
            && final(work).moves == old(work).moves,
        more ==> final(pred)@ == (if lowers(tails@, heads@, scope@, rank@, old(pred)@, *old(i) as int) {
            old(pred)@.update(heads@[*old(i) as int] as int, tails@[*old(i) as int])
        } else {
            old(pred)@
        }),
        !more ==> *final(i) == *old(i) && final(pred)@ == old(pred)@ && *final(work) == *old(work),
))]
pub fn pred_step(
    i: &mut usize,
    tails: &[u32],
    heads: &[u32],
    scope: &[bool],
    rank: &[u32],
    pred: &mut [u32],
    work: &mut GraphWork,
) -> bool {
    if *i >= heads.len() {
        return false;
    }
    let at = *i;
    *i += 1;
    work.scanned += 1;
    let tail = tails[at];
    let head = heads[at] as usize;
    let t = tail as usize;
    if head < pred.len()
        && scope[t]
        && scope[head]
        && rank[t] == NONE
        && rank[head] == NONE
        && tail < pred[head]
    {
        pred[head] = tail;
    }
    true
}

/// One vertex looked at for the least vertex Kahn's order left. False once it
/// is found, or every vertex is looked at.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        scope@.len() == rank@.len(),
    ensures
        more == (*old(v) < rank@.len() && !(scope@[*old(v) as int] && rank@[*old(v) as int] == NONE)),
        more ==> *final(v) == *old(v) + 1,
        !more ==> *final(v) == *old(v),
))]
pub fn least_left_step(v: &mut usize, scope: &[bool], rank: &[u32]) -> bool {
    if *v >= rank.len() || (scope[*v] && rank[*v] == NONE) {
        return false;
    }
    *v += 1;
    true
}

/// One step back from the vertex reached last: it is met, at the next place of
/// the walk, and its predecessor is next. False once the next vertex was met
/// before.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        (*old(x) as int) < pred@.len(),
        pred@.len() < NONE,
        old(seen)@.len() == pred@.len(),
        old(path)@.len() == pred@.len(),
        old(seen)@[*old(x) as int] == NONE ==> (*old(k) as int) < pred@.len(),
    ensures
        more == (old(seen)@[*old(x) as int] == NONE),
        more ==> final(seen)@ == old(seen)@.update(*old(x) as int, *old(k)) && final(path)@
            == old(path)@.update(*old(k) as int, *old(x)) && *final(k) == *old(k) + 1 && *final(x)
            == pred@[*old(x) as int],
        !more ==> final(seen)@ == old(seen)@ && final(path)@ == old(path)@ && *final(k) == *old(k)
            && *final(x) == *old(x),
))]
pub fn walk_back_step(
    x: &mut u32,
    k: &mut u32,
    pred: &[u32],
    seen: &mut [u32],
    path: &mut [u32],
) -> bool {
    let v = *x as usize;
    if seen[v] != NONE {
        return false;
    }
    seen[v] = *k;
    path[*k as usize] = *x;
    *k += 1;
    *x = pred[v];
    true
}

/// One place of the repeated stretch looked at for its least vertex. False
/// once every place is.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        (end as int) <= path@.len(),
        (*old(best) as int) < path@.len(),
    ensures
        more == (*old(j) < end),
        more ==> *final(j) == *old(j) + 1 && *final(best) == (if path@[*old(j) as int] < path@[*old(
            best,
        ) as int] {
            *old(j)
        } else {
            *old(best)
        }),
        !more ==> *final(j) == *old(j) && *final(best) == *old(best),
))]
pub fn least_place_step(j: &mut u32, best: &mut u32, end: u32, path: &[u32]) -> bool {
    if *j >= end {
        return false;
    }
    if path[*j as usize] < path[*best as usize] {
        *best = *j;
    }
    *j += 1;
    true
}

/// One vertex of the witness cycle written: the place `*c` of the cycle,
/// read back along the walk from its least vertex, from the stretch's last
/// place round to its first. False once every vertex is written.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(more =>
    requires
        from <= best,
        (best as int) < from + length,
        (from as int) + (length as int) <= path@.len(),
        (from as int) + (length as int) <= u32::MAX,
        old(cycle)@.len() >= length,
    ensures
        more == (*old(c) < length),
        more ==> *final(c) == *old(c) + 1 && final(cycle)@ == old(cycle)@.update(
            *old(c) as int,
            path@[back_place(from as int, best as int, length as int, *old(c) as int)],
        ),
        !more ==> *final(c) == *old(c) && final(cycle)@ == old(cycle)@,
))]
pub fn write_cycle_step(
    c: &mut u32,
    from: u32,
    best: u32,
    length: u32,
    path: &[u32],
    cycle: &mut [u32],
) -> bool {
    if *c >= length {
        return false;
    }
    let k = *c;
    let place = if k <= best - from {
        best - k
    } else {
        (best as u64 + length as u64 - k as u64) as u32
    };
    cycle[k as usize] = path[place as usize];
    *c += 1;
    true
}

#[cfg(verus_only)]
verus! {

/// Whether the vertex `a` goes before `b` in a heap.
pub open spec fn ahead(keyed: bool, dist: Seq<u128>, hops: Seq<u32>, a: int, b: int) -> bool {
    if keyed {
        dist[a] < dist[b] || (dist[a] == dist[b] && (hops[a] < hops[b] || (hops[a] == hops[b] && a
            < b)))
    } else {
        a < b
    }
}

pub open spec fn pos_len(pos: Seq<u32>) -> int {
    pos.len() as int
}

/// A keyed heap reads a label for every vertex.
pub open spec fn keys_cover(keyed: bool, dist: Seq<u128>, hops: Seq<u32>, n: int) -> bool {
    keyed ==> dist.len() >= n && hops.len() >= n
}

/// The place of a heap's element's parent.
pub open spec fn up_of(k: int) -> int {
    (k - 1) / 2
}

/// A heap of `held` vertices of `0..n` at its first places, `pos` the place of
/// each, or [`NONE`].
pub open spec fn heap_shaped(heap: Seq<u32>, pos: Seq<u32>, held: int, n: int) -> bool {
    &&& n == pos.len()
    &&& n == heap.len()
    &&& n < NONE
    &&& 0 <= held <= n
    &&& forall|k: int|
        0 <= k < held ==> ((#[trigger] heap[k]) as int) < n && pos[heap[k] as int] as int == k
    &&& forall|v: int|
        0 <= v < n && #[trigger] pos[v] != NONE ==> (pos[v] as int) < held && heap[pos[v] as int]
            as int == v
}

/// The element at place `c` does not go before the one at place `p`.
pub open spec fn after_place(
    heap: Seq<u32>,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    c: int,
    p: int,
) -> bool {
    !ahead(keyed, dist, hops, heap[c] as int, heap[p] as int)
}

/// The element at place `k` does not go before its parent.
pub open spec fn in_order(heap: Seq<u32>, keyed: bool, dist: Seq<u128>, hops: Seq<u32>, k: int) -> bool {
    after_place(heap, keyed, dist, hops, k, up_of(k))
}

/// Every element but the one at `skip` is in order with its parent.
pub open spec fn ordered_except(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    skip: int,
) -> bool {
    forall|k: int| 0 < k < held && k != skip ==> #[trigger] in_order(heap, keyed, dist, hops, k)
}

/// Every element is in order with its parent.
pub open spec fn ordered(heap: Seq<u32>, held: int, keyed: bool, dist: Seq<u128>, hops: Seq<u32>) -> bool {
    ordered_except(heap, held, keyed, dist, hops, -1)
}

/// The children of `i` do not go before the parent of `i`.
pub open spec fn below_grandparent(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
) -> bool {
    i > 0 ==> forall|c: int|
        0 < c < held && up_of(c) == i ==> #[trigger] after_place(heap, keyed, dist, hops, c, up_of(i))
}

/// Every element whose parent is not `i` is in order with its parent.
pub open spec fn ordered_below(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
) -> bool {
    forall|k: int| 0 < k < held && up_of(k) != i ==> #[trigger] in_order(heap, keyed, dist, hops, k)
}

/// The children of `i` do not go before the parent of `i`.
pub open spec fn children_below_parent(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
) -> bool {
    below_grandparent(heap, held, keyed, dist, hops, i)
}

/// `child` is a child of `i` that no child of `i` goes before.
pub open spec fn least_child(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
    child: int,
) -> bool {
    &&& child == 2 * i + 1 || child == 2 * i + 2
    &&& child < held
    &&& forall|c: int| 0 < c < held && up_of(c) == i ==> #[trigger] after_place(heap, keyed, dist, hops, c, child)
}

/// Two heaps hold the same vertices.
pub open spec fn same_members(a: Seq<u32>, b: Seq<u32>) -> bool {
    &&& a.len() == b.len()
    &&& forall|v: int|
        #![trigger a[v]]
        #![trigger b[v]]
        0 <= v < a.len() ==> (a[v] == NONE) == (b[v] == NONE)
}

/// `b` holds what `a` holds and `v`.
pub open spec fn joined(a: Seq<u32>, b: Seq<u32>, v: int) -> bool {
    &&& a.len() == b.len()
    &&& forall|x: int|
        #![trigger a[x]]
        #![trigger b[x]]
        0 <= x < a.len() ==> (b[x] == NONE) == (a[x] == NONE && x != v)
}

/// `b` holds what `a` holds but `v`.
pub open spec fn left_out(a: Seq<u32>, b: Seq<u32>, v: int) -> bool {
    &&& a.len() == b.len()
    &&& forall|x: int|
        #![trigger a[x]]
        #![trigger b[x]]
        0 <= x < a.len() ==> (b[x] == NONE) == (a[x] == NONE || x == v)
}

/// No element of the heap goes before its first.
pub open spec fn first_of_heap(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
) -> bool {
    forall|k: int| 0 <= k < held ==> #[trigger] after_place(heap, keyed, dist, hops, k, 0)
}

/// The number of levels of a heap of `k` elements, `floor(log2 k) + 1`, which is
/// `ceil(log2 (k + 1))`.
pub open spec fn height(k: int) -> int
    decreases k,
{
    if k <= 0 {
        0
    } else if k == 1 {
        1
    } else {
        1 + height(k / 2)
    }
}

/// `2^e`.
pub open spec fn two_to(e: nat) -> int
    decreases e,
{
    if e == 0 {
        1
    } else {
        2 * two_to((e - 1) as nat)
    }
}

pub proof fn lemma_height_at_least_one(k: int)
    requires
        k >= 1,
    ensures
        height(k) >= 1,
    decreases k,
{
    if k > 1 {
        lemma_height_at_least_one(k / 2);
    }
}

/// A heap has no fewer than no levels.
pub proof fn lemma_height_nonneg(k: int)
    ensures
        height(k) >= 0,
    decreases k,
{
    if k > 1 {
        lemma_height_nonneg(k / 2);
    }
}

pub proof fn lemma_height_at_most(k: int)
    requires
        k >= 0,
    ensures
        height(k) <= k,
    decreases k,
{
    if k > 1 {
        lemma_height_at_most(k / 2);
    }
}

/// A heap of more elements has at least as many levels.
pub proof fn lemma_height_grows(a: int, b: int)
    requires
        0 <= a <= b,
    ensures
        height(a) <= height(b),
    decreases b,
{
    if a < b && b > 1 {
        if a <= 1 {
            lemma_height_at_least_one(b / 2);
        } else {
            lemma_height_grows(a / 2, b / 2);
        }
    }
}

/// The parent of a place is one level above it.
pub proof fn lemma_height_of_parent(i: int)
    requires
        i >= 1,
    ensures
        height(up_of(i) + 1) == height(i + 1) - 1,
{
    assert(up_of(i) + 1 == (i + 1) / 2);
}

/// A child of a place is one level below it.
pub proof fn lemma_height_of_child(i: int, child: int, held: int)
    requires
        i >= 0,
        child == 2 * i + 1 || child == 2 * i + 2,
    ensures
        height(child + 1) == height(i + 1) + 1,
{
    assert((child + 1) / 2 == i + 1);
}

/// A heap of fewer than `2^e` elements has at most `e` levels.
pub proof fn lemma_height_below_a_power(k: int, e: nat)
    requires
        0 <= k < two_to(e),
    ensures
        height(k) <= e,
    decreases e,
{
    if k > 1 {
        assert(e >= 1);
        assert(two_to(e) == 2 * two_to((e - 1) as nat));
        lemma_height_below_a_power(k / 2, (e - 1) as nat);
    } else if k == 1 {
        if e == 0 {
            assert(two_to(0) == 1);
        }
    }
}

/// `2^32`.
pub proof fn lemma_two_to_32()
    ensures
        two_to(32) == 0x1_0000_0000,
{
    assert(two_to(0) == 1);
    assert(two_to(1) == 2);
    assert(two_to(2) == 4);
    assert(two_to(3) == 8);
    assert(two_to(4) == 16);
    assert(two_to(5) == 32);
    assert(two_to(6) == 64);
    assert(two_to(7) == 128);
    assert(two_to(8) == 256);
    assert(two_to(9) == 512);
    assert(two_to(10) == 1024);
    assert(two_to(11) == 2048);
    assert(two_to(12) == 4096);
    assert(two_to(13) == 8192);
    assert(two_to(14) == 16384);
    assert(two_to(15) == 32768);
    assert(two_to(16) == 65536);
    assert(two_to(17) == 131072);
    assert(two_to(18) == 262144);
    assert(two_to(19) == 524288);
    assert(two_to(20) == 1048576);
    assert(two_to(21) == 2097152);
    assert(two_to(22) == 4194304);
    assert(two_to(23) == 8388608);
    assert(two_to(24) == 16777216);
    assert(two_to(25) == 33554432);
    assert(two_to(26) == 67108864);
    assert(two_to(27) == 134217728);
    assert(two_to(28) == 268435456);
    assert(two_to(29) == 536870912);
    assert(two_to(30) == 1073741824);
    assert(two_to(31) == 2147483648);
    assert(two_to(32) == 4294967296);
}

/// A heap of at most `u32::MAX` elements has at most 32 levels.
pub proof fn lemma_height_of_a_heap_of_numbers(k: int)
    requires
        0 <= k <= u32::MAX,
    ensures
        0 <= height(k) <= 32,
{
    if k >= 1 {
        lemma_height_at_least_one(k);
    }
    lemma_two_to_32();
    lemma_height_below_a_power(k, 32);
}

/// A heap whose root alone may be out of order is ordered: the root has no
/// parent.
pub proof fn lemma_ordered_except_root(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
)
    requires
        ordered_except(heap, held, keyed, dist, hops, 0),
    ensures
        ordered(heap, held, keyed, dist, hops),
{
    assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(
        heap,
        keyed,
        dist,
        hops,
        k,
    ) by {
        assert(k != 0);
    }
}

/// A heap whose one element out of order is in order is ordered.
pub proof fn lemma_still_is_ordered(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
)
    requires
        ordered_except(heap, held, keyed, dist, hops, i),
        in_order(heap, keyed, dist, hops, i),
    ensures
        ordered(heap, held, keyed, dist, hops),
{
    assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(
        heap,
        keyed,
        dist,
        hops,
        k,
    ) by {
        if k != i {
            assert(in_order(heap, keyed, dist, hops, k));
        }
    }
}

/// An element that goes before its parent, swapped with it: the shape holds,
/// and the one place out of order is the parent's.
pub proof fn lemma_swap_up(
    heap: Seq<u32>,
    pos: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        keys_cover(keyed, dist, hops, pos.len() as int),
        0 < i < held,
        ordered_except(heap, held, keyed, dist, hops, i),
        below_grandparent(heap, held, keyed, dist, hops, i),
        ahead(keyed, dist, hops, heap[i] as int, heap[up_of(i)] as int),
    ensures
        ({
            let (a, b, up) = (heap[i], heap[up_of(i)], up_of(i));
            let h = heap.update(i, b).update(up, a);
            let p = pos.update(b as int, i as u32).update(a as int, up as u32);
            &&& heap_shaped(h, p, held, pos.len() as int)
            &&& ordered_except(h, held, keyed, dist, hops, up)
            &&& below_grandparent(h, held, keyed, dist, hops, up)
            &&& same_members(pos, p)
        }),
{
    let (a, b, up) = (heap[i], heap[up_of(i)], up_of(i));
    let h = heap.update(i, b).update(up, a);
    let p = pos.update(b as int, i as u32).update(a as int, up as u32);
    let n = pos.len() as int;
    assert(0 <= up < i);
    assert(a != b) by {
        assert(pos[a as int] as int == i);
        assert(pos[b as int] as int == up);
    }
    assert forall|k: int| 0 <= k < held implies ((#[trigger] h[k]) as int) < n && p[h[k] as int] as int == k by {
        if k != i && k != up {
            assert(h[k] == heap[k]);
            assert(pos[heap[k] as int] as int == k);
            assert(heap[k] != a && heap[k] != b);
        }
    }
    assert forall|v: int| 0 <= v < n && #[trigger] p[v] != NONE implies (p[v] as int) < held && h[p[v] as int]
        as int == v by {
        if v != a as int && v != b as int {
            assert(p[v] == pos[v]);
            assert(heap[pos[v] as int] as int == v);
            assert(pos[v] as int != i && pos[v] as int != up);
        }
    }
    assert(heap_shaped(h, p, held, n));
    assert forall|k: int| 0 < k < held && k != up implies #[trigger] in_order(h, keyed, dist, hops, k) by {
        if k == i {
            assert(h[k] == b && h[up_of(k)] == a);
        } else if up_of(k) == i {
            assert(after_place(heap, keyed, dist, hops, k, up_of(i)));
            assert(h[k] == heap[k]);
        } else if up_of(k) == up {
            assert(in_order(heap, keyed, dist, hops, k));
            assert(h[k] == heap[k]);
        } else {
            assert(in_order(heap, keyed, dist, hops, k));
            assert(h[k] == heap[k]);
            assert(h[up_of(k)] == heap[up_of(k)]);
        }
    }
    if up > 0 {
        assert forall|c: int| 0 < c < held && up_of(c) == up implies #[trigger] after_place(
            h,
            keyed,
            dist,
            hops,
            c,
            up_of(up),
        ) by {
            assert(h[up_of(up)] == heap[up_of(up)]);
            assert(in_order(heap, keyed, dist, hops, up));
            if c != i {
                assert(in_order(heap, keyed, dist, hops, c));
                assert(h[c] == heap[c]);
            }
        }
    }
    assert forall|v: int| 0 <= v < n implies (#[trigger] pos[v] == NONE) == (p[v] == NONE) by {
        if v == a as int {
            assert(pos[v] as int == i);
        } else if v == b as int {
            assert(pos[v] as int == up);
        }
    }
}

/// An element with no child is in order with its children: a heap ordered
/// but below it is ordered.
pub proof fn lemma_leaf_is_ordered(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
)
    requires
        0 <= i,
        2 * i + 1 >= held,
        ordered_below(heap, held, keyed, dist, hops, i),
    ensures
        ordered(heap, held, keyed, dist, hops),
{
    assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(
        heap,
        keyed,
        dist,
        hops,
        k,
    ) by {
        assert(up_of(k) != i);
    }
}

/// The child the heap moves an element to is a child no child goes before.
pub proof fn lemma_least_child(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
    child: int,
)
    requires
        0 <= i,
        (child == 2 * i + 2 && 2 * i + 2 < held && ahead(
            keyed,
            dist,
            hops,
            heap[2 * i + 2] as int,
            heap[2 * i + 1] as int,
        )) || (child == 2 * i + 1 && 2 * i + 1 < held && (2 * i + 2 >= held || !ahead(
            keyed,
            dist,
            hops,
            heap[2 * i + 2] as int,
            heap[2 * i + 1] as int,
        ))),
    ensures
        least_child(heap, held, keyed, dist, hops, i, child),
{
    assert forall|c: int| 0 < c < held && up_of(c) == i implies #[trigger] after_place(
        heap,
        keyed,
        dist,
        hops,
        c,
        child,
    ) by {
        assert(c == 2 * i + 1 || c == 2 * i + 2);
    }
}

/// An element no child goes before is in order with its children.
pub proof fn lemma_children_after_are_ordered(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
    child: int,
)
    requires
        0 <= i,
        least_child(heap, held, keyed, dist, hops, i, child),
        after_place(heap, keyed, dist, hops, child, i),
        ordered_below(heap, held, keyed, dist, hops, i),
    ensures
        ordered(heap, held, keyed, dist, hops),
{
    assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(
        heap,
        keyed,
        dist,
        hops,
        k,
    ) by {
        if up_of(k) == i {
            assert(after_place(heap, keyed, dist, hops, k, child));
        }
    }
}

/// An element a child goes before, swapped with the child no child goes
/// before: the shape holds, and the one place that may be out of order with
/// its children is the child's.
pub proof fn lemma_swap_down(
    heap: Seq<u32>,
    pos: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    i: int,
    child: int,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        keys_cover(keyed, dist, hops, pos.len() as int),
        0 <= i < held,
        least_child(heap, held, keyed, dist, hops, i, child),
        ahead(keyed, dist, hops, heap[child] as int, heap[i] as int),
        ordered_below(heap, held, keyed, dist, hops, i),
        children_below_parent(heap, held, keyed, dist, hops, i),
    ensures
        ({
            let (a, b) = (heap[i], heap[child]);
            let h = heap.update(i, b).update(child, a);
            let p = pos.update(b as int, i as u32).update(a as int, child as u32);
            &&& heap_shaped(h, p, held, pos.len() as int)
            &&& ordered_below(h, held, keyed, dist, hops, child)
            &&& children_below_parent(h, held, keyed, dist, hops, child)
            &&& same_members(pos, p)
        }),
{
    let (a, b) = (heap[i], heap[child]);
    let h = heap.update(i, b).update(child, a);
    let p = pos.update(b as int, i as u32).update(a as int, child as u32);
    let n = pos.len() as int;
    assert(up_of(child) == i);
    assert(a != b) by {
        assert(pos[a as int] as int == i);
        assert(pos[b as int] as int == child);
    }
    assert forall|k: int| 0 <= k < held implies ((#[trigger] h[k]) as int) < n && p[h[k] as int] as int == k by {
        if k != i && k != child {
            assert(h[k] == heap[k]);
            assert(pos[heap[k] as int] as int == k);
            assert(heap[k] != a && heap[k] != b);
        }
    }
    assert forall|v: int| 0 <= v < n && #[trigger] p[v] != NONE implies (p[v] as int) < held && h[p[v] as int]
        as int == v by {
        if v != a as int && v != b as int {
            assert(p[v] == pos[v]);
            assert(heap[pos[v] as int] as int == v);
            assert(pos[v] as int != i && pos[v] as int != child);
        }
    }
    assert(heap_shaped(h, p, held, n));
    assert forall|k: int| 0 < k < held && up_of(k) != child implies #[trigger] in_order(
        h,
        keyed,
        dist,
        hops,
        k,
    ) by {
        if k == child {
            assert(h[k] == a && h[i] == b);
        } else if up_of(k) == i {
            assert(after_place(heap, keyed, dist, hops, k, child));
            assert(h[k] == heap[k]);
        } else if k == i {
            assert(after_place(heap, keyed, dist, hops, child, up_of(i)));
            assert(h[up_of(i)] == heap[up_of(i)]);
        } else {
            assert(in_order(heap, keyed, dist, hops, k));
            assert(h[k] == heap[k]);
            assert(up_of(k) != i);
            assert(h[up_of(k)] == heap[up_of(k)]);
        }
    }
    assert forall|c: int| 0 < c < held && up_of(c) == child implies #[trigger] after_place(
        h,
        keyed,
        dist,
        hops,
        c,
        up_of(child),
    ) by {
        assert(in_order(heap, keyed, dist, hops, c));
        assert(h[c] == heap[c]);
    }
    assert forall|v: int| 0 <= v < n implies (#[trigger] pos[v] == NONE) == (p[v] == NONE) by {
        if v == a as int {
            assert(pos[v] as int == i);
        } else if v == b as int {
            assert(pos[v] as int == child);
        }
    }
}

/// A vertex put at the end of a heap: the shape holds, and the one place out
/// of order is its own, which has no child.
pub proof fn lemma_pushed_shape(
    heap: Seq<u32>,
    pos: Seq<u32>,
    h: Seq<u32>,
    p: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    v: int,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        ordered(heap, held, keyed, dist, hops),
        0 <= v < pos.len(),
        pos[v] == NONE,
        held < heap.len(),
        h == heap.update(held, v as u32),
        p == pos.update(v, held as u32),
    ensures
        heap_shaped(h, p, held + 1, pos.len() as int),
        ordered_except(h, held + 1, keyed, dist, hops, held),
        below_grandparent(h, held + 1, keyed, dist, hops, held),
        joined(pos, p, v),
{
    let n = pos.len() as int;
    assert forall|k: int| 0 <= k < held + 1 implies ((#[trigger] h[k]) as int) < n && p[h[k] as int] as int
        == k by {
        if k < held {
            assert(h[k] == heap[k]);
            assert(pos[heap[k] as int] as int == k);
        }
    }
    assert forall|x: int| 0 <= x < n && #[trigger] p[x] != NONE implies (p[x] as int) < held + 1 && h[p[x]
        as int] as int == x by {
        if x != v {
            assert(p[x] == pos[x]);
            assert(heap[pos[x] as int] as int == x);
        }
    }
    assert forall|k: int| 0 < k < held + 1 && k != held implies #[trigger] in_order(
        h,
        keyed,
        dist,
        hops,
        k,
    ) by {
        assert(in_order(heap, keyed, dist, hops, k));
        assert(h[k] == heap[k]);
        assert(h[up_of(k)] == heap[up_of(k)]);
    }
    if held > 0 {
        assert forall|c: int| 0 < c < held + 1 && up_of(c) == held implies #[trigger] after_place(
            h,
            keyed,
            dist,
            hops,
            c,
            up_of(held),
        ) by {
            assert(false);
        }
    }
}

/// No element of an ordered heap goes before its root.
pub proof fn lemma_the_root_goes_first(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
)
    requires
        ordered(heap, held, keyed, dist, hops),
    ensures
        first_of_heap(heap, held, keyed, dist, hops),
{
    assert forall|k: int| 0 <= k < held implies #[trigger] after_place(heap, keyed, dist, hops, k, 0) by {
        lemma_root_before(heap, held, keyed, dist, hops, k);
    }
}

pub proof fn lemma_root_before(
    heap: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
    k: int,
)
    requires
        ordered(heap, held, keyed, dist, hops),
        0 <= k < held,
    ensures
        after_place(heap, keyed, dist, hops, k, 0),
    decreases k,
{
    if k > 0 {
        assert(in_order(heap, keyed, dist, hops, k));
        lemma_root_before(heap, held, keyed, dist, hops, up_of(k));
    }
}

/// The one vertex of a heap taken out: the heap is empty.
pub proof fn lemma_popped_alone(
    heap: Seq<u32>,
    pos: Seq<u32>,
    h: Seq<u32>,
    p: Seq<u32>,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
)
    requires
        heap_shaped(heap, pos, 1, pos.len() as int),
        h == heap,
        p == pos.update(heap[0] as int, NONE),
    ensures
        heap_shaped(h, p, 0, pos.len() as int),
        ordered(h, 0, keyed, dist, hops),
        left_out(pos, p, heap[0] as int),
{
    assert forall|x: int| 0 <= x < pos.len() && #[trigger] p[x] != NONE implies (p[x] as int) < 0 && h[p[x]
        as int] as int == x by {
        assert(p[x] == pos[x]);
        assert(heap[pos[x] as int] as int == x);
    }
}

/// The root taken out of a heap of two or more and its last element put in
/// its place: the shape holds, and the one place that may be out of order with
/// its children is the root's.
pub proof fn lemma_popped_shape(
    heap: Seq<u32>,
    pos: Seq<u32>,
    h: Seq<u32>,
    p: Seq<u32>,
    held: int,
    keyed: bool,
    dist: Seq<u128>,
    hops: Seq<u32>,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        ordered(heap, held, keyed, dist, hops),
        held >= 2,
        h == heap.update(0, heap[held - 1]),
        p == pos.update(heap[held - 1] as int, 0u32).update(heap[0] as int, NONE),
    ensures
        heap_shaped(h, p, held - 1, pos.len() as int),
        ordered_below(h, held - 1, keyed, dist, hops, 0),
        children_below_parent(h, held - 1, keyed, dist, hops, 0),
        left_out(pos, p, heap[0] as int),
{
    let n = pos.len() as int;
    let (top, moved) = (heap[0], heap[held - 1]);
    assert(top != moved) by {
        assert(pos[top as int] as int == 0);
        assert(pos[moved as int] as int == held - 1);
    }
    assert forall|k: int| 0 <= k < held - 1 implies ((#[trigger] h[k]) as int) < n && p[h[k] as int] as int
        == k by {
        if k > 0 {
            assert(h[k] == heap[k]);
            assert(pos[heap[k] as int] as int == k);
            assert(heap[k] != top && heap[k] != moved);
        }
    }
    assert forall|x: int| 0 <= x < n && #[trigger] p[x] != NONE implies (p[x] as int) < held - 1 && h[p[x]
        as int] as int == x by {
        if x != moved as int {
            assert(x != top as int);
            assert(p[x] == pos[x]);
            assert(heap[pos[x] as int] as int == x);
            assert(pos[x] as int != 0 && pos[x] as int != held - 1);
        }
    }
    assert forall|k: int| 0 < k < held - 1 && up_of(k) != 0 implies #[trigger] in_order(
        h,
        keyed,
        dist,
        hops,
        k,
    ) by {
        assert(in_order(heap, keyed, dist, hops, k));
        assert(h[k] == heap[k]);
        assert(h[up_of(k)] == heap[up_of(k)]);
    }
    assert forall|x: int| 0 <= x < n implies (#[trigger] p[x] == NONE) == (pos[x] == NONE || x == top as int) by {
        if x == moved as int {
            assert(pos[x] as int == held - 1);
        }
    }
}

/// A vertex in no heap given a new label: the heap stays ordered.
pub proof fn lemma_an_outsider_keeps_the_order(
    heap: Seq<u32>,
    pos: Seq<u32>,
    held: int,
    dist: Seq<u128>,
    hops: Seq<u32>,
    d: Seq<u128>,
    c: Seq<u32>,
    v: int,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        ordered(heap, held, true, dist, hops),
        keys_cover(true, dist, hops, pos.len() as int),
        0 <= v < pos.len(),
        pos[v] == NONE,
        d == dist.update(v, d[v]),
        c == hops.update(v, c[v]),
    ensures
        ordered(heap, held, true, d, c),
{
    assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(heap, true, d, c, k) by {
        assert(in_order(heap, true, dist, hops, k));
        assert(heap[k] as int != v);
        assert(heap[up_of(k)] as int != v);
    }
}

/// A vertex in a heap given a lower label: the one place out of order is its
/// own, with its parent.
pub proof fn lemma_a_lower_key_rises(
    heap: Seq<u32>,
    pos: Seq<u32>,
    held: int,
    dist: Seq<u128>,
    hops: Seq<u32>,
    d: Seq<u128>,
    c: Seq<u32>,
    v: int,
)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        ordered(heap, held, true, dist, hops),
        keys_cover(true, dist, hops, pos.len() as int),
        0 <= v < pos.len(),
        pos[v] != NONE,
        d == dist.update(v, d[v]),
        c == hops.update(v, c[v]),
        d[v] < dist[v] || (d[v] == dist[v] && c[v] < hops[v]),
    ensures
        ordered_except(heap, held, true, d, c, pos[v] as int),
        below_grandparent(heap, held, true, d, c, pos[v] as int),
{
    let at = pos[v] as int;
    assert(heap[at] as int == v);
    assert forall|k: int| 0 < k < held && k != at implies #[trigger] in_order(heap, true, d, c, k) by {
        assert(in_order(heap, true, dist, hops, k));
        assert(heap[k] as int != v) by {
            assert(pos[heap[k] as int] as int == k);
        }
    }
    if at > 0 {
        assert forall|k: int| 0 < k < held && up_of(k) == at implies #[trigger] after_place(
            heap,
            true,
            d,
            c,
            k,
            up_of(at),
        ) by {
            assert(in_order(heap, true, dist, hops, k));
            assert(in_order(heap, true, dist, hops, at));
            assert(heap[k] as int != v) by {
                assert(pos[heap[k] as int] as int == k);
            }
            assert(heap[up_of(at)] as int != v) by {
                assert(pos[heap[up_of(at)] as int] as int == up_of(at));
            }
        }
    }
}

/// The numbers of a sequence of vertex numbers, as the specification reads
/// them.
pub open spec fn numbers(xs: Seq<u32>) -> Seq<int> {
    Seq::new(xs.len(), |k: int| xs[k] as int)
}

/// The weights of the arcs, as the specification reads them.
pub open spec fn widths(ws: Seq<u64>) -> Seq<int> {
    Seq::new(ws.len(), |k: int| ws[k] as int)
}

/// No weight at any arc: breadth-first search reads every weight as zero.
pub open spec fn zeros(m: nat) -> Seq<int> {
    Seq::new(m, |k: int| 0)
}

/// A vertex number, or `-1` for [`NONE`].
pub open spec fn number(x: u32) -> int {
    if x == NONE {
        -1
    } else {
        x as int
    }
}

/// The row of `u` ends where the next begins, or later.
pub open spec fn rises_at(start: Seq<u32>, u: int) -> bool {
    start[u] <= start[u + 1]
}

/// The starts of the rows rise: a row before another starts no later.
pub proof fn lemma_start_rises(start: Seq<u32>, a: int, b: int)
    requires
        0 <= a <= b < start.len(),
        forall|u: int| 0 <= u < start.len() - 1 ==> #[trigger] rises_at(start, u),
    ensures
        start[a] <= start[b],
    decreases b - a,
{
    if a < b {
        assert(rises_at(start, a));
        lemma_start_rises(start, a + 1, b);
    }
}

/// The rows of a graph of `start.len() - 1` vertices: each tail's arcs at the
/// positions `start[u]..start[u + 1]`, every position in its tail's row.
pub open spec fn rows(start: Seq<u32>, tails: Seq<u32>, heads: Seq<u32>) -> bool {
    &&& start.len() >= 1
    &&& start.len() <= u32::MAX
    &&& start[0] == 0
    &&& start[start.len() - 1] as int == tails.len()
    &&& heads.len() == tails.len()
    &&& forall|u: int| 0 <= u < start.len() - 1 ==> #[trigger] rises_at(start, u)
    &&& forall|i: int|
        0 <= i < tails.len() ==> ((#[trigger] tails[i]) as int) < start.len() - 1 && start[tails[i] as int]
            <= i < start[tails[i] as int + 1]
}

/// The graph the rows hold, with the weights and ranks given.
pub open spec fn graph(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<int>,
    ranks: Seq<int>,
) -> spec::Graph {
    spec::Graph {
        n: (start.len() - 1) as nat,
        tail: numbers(tails),
        head: numbers(heads),
        weight: weights,
        rank: ranks,
    }
}

/// The search's fixed shape: its rows, and its cursor within them.
pub open spec fn search_shaped(
    start: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    mark: Seq<u8>,
    s: Search,
) -> bool {
    &&& start.len() == mark.len() + 1
    &&& mark.len() < NONE
    &&& forall|v: int| 0 <= v < mark.len() ==> #[trigger] mark[v] <= SETTLED
    &&& ranks.len() == heads.len()
    &&& forall|u: int| 0 <= u < start.len() ==> ((#[trigger] start[u]) as int) <= heads.len()
    &&& forall|u: int| 0 <= u < mark.len() ==> #[trigger] rises_at(start, u)
    &&& s.vertex != NONE ==> (s.vertex as int) < mark.len() && s.at <= s.end && (s.end as int)
        <= heads.len()
    &&& (s.work.scanned as int) < u64::MAX
}

pub open spec fn scanning(s: Search) -> bool {
    s.vertex != NONE && s.at < s.end
}

pub open spec fn ending(s: Search) -> bool {
    s.vertex != NONE && s.at >= s.end
}

pub open spec fn bfs_resting(s: Search) -> bool {
    s.vertex == NONE && s.settled >= s.held
}

pub open spec fn head_of(heads: Seq<u32>, s: Search) -> int {
    heads[s.at as int] as int
}

/// A search that has not begun, as [`begun`] makes it.
pub open spec fn begun_spec() -> Search {
    Search {
        vertex: NONE,
        at: 0,
        end: 0,
        settled: 0,
        held: 0,
        found: 0,
        work: GraphWork { scanned: 0, moves: 0 },
    }
}

/// The search one arc further along its row.
pub open spec fn stepped(s: Search) -> Search {
    Search {
        vertex: s.vertex,
        at: (s.at + 1) as u32,
        end: s.end,
        settled: s.settled,
        held: s.held,
        found: s.found,
        work: GraphWork { scanned: (s.work.scanned + 1) as u64, moves: s.work.moves },
    }
}

/// The search with one more vertex found and queued.
pub open spec fn grown(s: Search) -> Search {
    Search {
        vertex: s.vertex,
        at: s.at,
        end: s.end,
        settled: s.settled,
        held: (s.held + 1) as u32,
        found: (s.found + 1) as u32,
        work: s.work,
    }
}

/// The search at the end of a row.
pub open spec fn row_closed(s: Search) -> Search {
    Search {
        vertex: NONE,
        at: s.at,
        end: s.end,
        settled: s.settled,
        held: s.held,
        found: s.found,
        work: s.work,
    }
}

/// The search with `u` settled and its row begun.
pub open spec fn opened(s: Search, u: u32, start: Seq<u32>, held: u32) -> Search {
    Search {
        vertex: u,
        at: start[u as int],
        end: start[u as int + 1],
        settled: (s.settled + 1) as u32,
        held,
        found: s.found,
        work: s.work,
    }
}

/// The first of a vertex as it is settled.
pub open spec fn first_as_settled(hops: Seq<u32>, parent: Seq<u32>, first: Seq<u32>, u: u32) -> u32 {
    if hops[u as int] == 0 {
        NONE
    } else if hops[parent[u as int] as int] == 0 {
        u
    } else {
        first[parent[u as int] as int]
    }
}

/// The labels of breadth-first search: no sum, and the count of arcs.
pub open spec fn level(hops: Seq<u32>) -> Seq<(int, int)> {
    Seq::new(hops.len(), |v: int| (0int, hops[v] as int))
}

/// The labels of Dijkstra's algorithm: the sum and the count of arcs.
pub open spec fn labels(dist: Seq<u128>, hops: Seq<u32>) -> Seq<(int, int)> {
    Seq::new(hops.len(), |v: int| (dist[v] as int, hops[v] as int))
}

/// `l` is the label of a walk to `v`.
pub open spec fn witnessed(g: spec::Graph, roots: Seq<int>, w: bool, v: int, l: (int, int)) -> bool {
    exists|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, v) && spec::label(g, w, p) == l
}

/// An arc the search has scanned: of a settled tail, and before the cursor
/// where its tail is the vertex being scanned.
pub open spec fn scanned_arc(g: spec::Graph, mark: Seq<u8>, i: int, cur: int, at: int) -> bool {
    spec::is_arc(g, i) && mark[g.tail[i]] == SETTLED && (g.tail[i] != cur || i < at)
}

/// A scanned arc into `v` whose tail's label plus its own is the label of `v`.
pub open spec fn lab_tight(
    g: spec::Graph,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    i: int,
    v: int,
    cur: int,
    at: int,
) -> bool {
    scanned_arc(g, mark, i, cur, at) && g.head[i] == v && spec::extend(lab[g.tail[i]], g, w, i) == lab[v]
}

/// `v` keeps the least of its scanned tight arcs, by tail and then rank.
pub open spec fn keeps(
    g: spec::Graph,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    v: int,
    cur: int,
    at: int,
) -> bool {
    &&& exists|i: int|
        #[trigger] lab_tight(g, w, mark, lab, i, v, cur, at) && g.tail[i] == parent[v] as int && g.rank[i]
            == through[v] as int
    &&& forall|i: int| #[trigger]
        lab_tight(g, w, mark, lab, i, v, cur, at) ==> spec::not_after(
            (parent[v] as int, through[v] as int),
            (g.tail[i], g.rank[i]),
        )
}

/// The values a label-setting search holds of its vertices: every label found
/// is a walk's; a settled label is the least; the roots are found at zero; a
/// settled vertex holds its parent, via and first; and the vertex whose row is
/// under way is settled.
pub open spec fn search_values(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
) -> bool {
    &&& mark.len() == g.n
    &&& lab.len() == g.n
    &&& parent.len() == g.n
    &&& through.len() == g.n
    &&& first.len() == g.n
    &&& forall|v: int| 0 <= v < g.n ==> #[trigger] mark[v] <= SETTLED
    &&& forall|v: int| 0 <= v < g.n && mark[v] != UNSEEN ==> #[trigger] witnessed(g, roots, w, v, lab[v])
    &&& forall|v: int|
        0 <= v < g.n && mark[v] == SETTLED ==> #[trigger] spec::is_least(g, roots, w, v, lab[v])
    &&& forall|v: int|
        #[trigger] spec::is_root(g, roots, v) ==> mark[v] != UNSEEN && lab[v] == (0int, 0int)
    &&& forall|v: int|
        0 <= v < g.n && mark[v] == SETTLED && !spec::is_root(g, roots, v) ==> #[trigger] spec::is_parent(
            g,
            roots,
            w,
            v,
            parent[v] as int,
            through[v] as int,
        )
    &&& forall|v: int|
        0 <= v < g.n && mark[v] == SETTLED ==> number(first[v]) == #[trigger] spec::first(g, roots, w, v)
    &&& cur == -1 || (0 <= cur < g.n && mark[cur] == SETTLED)
}

/// A scanned arc never offers a lower label than its head holds.
pub open spec fn search_arcs(g: spec::Graph, w: bool, mark: Seq<u8>, lab: Seq<(int, int)>, cur: int, at: int) -> bool {
    forall|i: int| #[trigger]
        scanned_arc(g, mark, i, cur, at) ==> mark[g.head[i]] != UNSEEN && !spec::below(
            spec::extend(lab[g.tail[i]], g, w, i),
            lab[g.head[i]],
        )
}

/// A vertex found that is no root keeps its least scanned tight arc.
pub open spec fn search_kept(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    cur: int,
    at: int,
) -> bool {
    forall|v: int|
        0 <= v < g.n && mark[v] == FOUND && !spec::is_root(g, roots, v) ==> #[trigger] keeps(
            g,
            w,
            mark,
            lab,
            parent,
            through,
            v,
            cur,
            at,
        )
}

/// What a label-setting search keeps true between its steps (Dijkstra 1959;
/// CLRS Theorem 24.6): its values, its scanned arcs and the arcs its vertices
/// keep. Opaque, so that a proof that carries it unfolds it only where it reads
/// it.
#[verifier::opaque]
pub open spec fn searching(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
) -> bool {
    &&& search_values(g, roots, w, mark, lab, parent, through, first, cur)
    &&& search_arcs(g, w, mark, lab, cur, at)
    &&& search_kept(g, roots, w, mark, lab, parent, through, cur, at)
}

/// The rows hold a graph the specification reads whole.
pub proof fn lemma_rows_make_a_graph(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<int>,
    ranks: Seq<int>,
)
    requires
        rows(start, tails, heads),
        weights.len() == tails.len(),
        ranks.len() == tails.len(),
        forall|i: int| 0 <= i < weights.len() ==> #[trigger] weights[i] >= 0,
        forall|i: int| 0 <= i < ranks.len() ==> #[trigger] ranks[i] >= 0,
    ensures
        spec::well_formed(graph(start, tails, heads, weights, ranks)),
{
}

/// A position in the row of `u` is an arc of tail `u`.
pub proof fn lemma_row(start: Seq<u32>, tails: Seq<u32>, heads: Seq<u32>, u: int, i: int)
    requires
        rows(start, tails, heads),
        0 <= u < start.len() - 1,
        start[u] <= i < start[u + 1],
    ensures
        0 <= i < tails.len(),
        tails[i] as int == u,
{
    lemma_start_rises(start, u + 1, start.len() - 1);
    let t = tails[i] as int;
    if t < u {
        lemma_start_rises(start, t + 1, u);
    } else if t > u {
        lemma_start_rises(start, u + 1, t);
    }
}

/// The label of a vertex found counts zero arcs exactly when it is a root.
pub proof fn lemma_a_count_of_zero_is_a_root(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
    v: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, cur, at),
        0 <= v < g.n,
        mark[v] != UNSEEN,
    ensures
        (lab[v].1 == 0) == spec::is_root(g, roots, v),
        lab[v].0 >= 0,
        lab[v].1 >= 0,
{
    reveal(searching);
    assert(witnessed(g, roots, w, v, lab[v]));
    let p = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, v) && spec::label(g, w, p) == lab[v];
    spec::lemma_walk_in_range(g, roots, p, v);
    spec::lemma_label_counts(g, w, p);
}

/// A settled vertex is reached, and its label is `label_of`.
pub proof fn lemma_settled_label(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
    v: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, cur, at),
        0 <= v < g.n,
        mark[v] == SETTLED,
    ensures
        spec::reached(g, roots, v),
        lab[v] == spec::label_of(g, roots, w, v),
        lab[v].1 < g.n,
{
    reveal(searching);
    assert(spec::is_least(g, roots, w, v, lab[v]));
    let p = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, v) && spec::label(g, w, p) == lab[v];
    assert(spec::walk_to(g, roots, p, v));
    spec::lemma_a_reached_vertex_has_a_least_label(g, roots, w, v);
    spec::lemma_least_is_one(g, roots, w, v, lab[v], spec::label_of(g, roots, w, v));
    spec::lemma_a_least_walk_is_a_path(g, roots, w, v);
}

/// Every walk to a vertex not settled has a vertex found and not settled whose
/// label is at most the walk's, once no row is under way: the first vertex of
/// the walk that is not settled (CLRS Theorem 24.6).
pub proof fn lemma_frontier_below(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    p: Seq<int>,
    z: int,
) -> (y: int)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        spec::walk_to(g, roots, p, z),
        mark[z] != SETTLED,
    ensures
        0 <= y < g.n,
        mark[y] == FOUND,
        !spec::below(spec::label(g, w, p), lab[y]),
    decreases p.len(),
{
    reveal(searching);
    if p.len() == 0 {
        assert(spec::is_root(g, roots, z));
        assert(mark[z] <= SETTLED);
        z
    } else {
        spec::lemma_walk_prefix(g, roots, p, z);
        let i = p.last();
        let x = g.tail[i];
        let q = p.drop_last();
        spec::lemma_label_push(g, w, q, i);
        assert(q.push(i) == p);
        spec::lemma_walk_in_range(g, roots, q, x);
        spec::lemma_label_counts(g, w, q);
        spec::lemma_an_arc_never_lowers_a_label(g, w, spec::label(g, w, q), lab[x], i);
        if mark[x] != SETTLED {
            lemma_frontier_below(g, roots, w, mark, lab, parent, through, first, q, x)
        } else {
            assert(scanned_arc(g, mark, i, -1, 0));
            assert(spec::is_least(g, roots, w, x, lab[x]));
            assert(!spec::below(spec::label(g, w, q), lab[x]));
            spec::lemma_an_arc_never_lowers_a_label(g, w, lab[x], spec::label(g, w, q), i);
            assert(mark[z] <= SETTLED);
            z
        }
    }
}

/// The vertex found of least label, once no row is under way, holds its least
/// label (CLRS Theorem 24.6).
pub proof fn lemma_settle_least(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
    ensures
        spec::is_least(g, roots, w, u, lab[u]),
        spec::reached(g, roots, u),
        lab[u] == spec::label_of(g, roots, w, u),
        lab[u].1 < g.n,
{
    reveal(searching);
    assert forall|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, u) implies !spec::below(
        spec::label(g, w, p),
        lab[u],
    ) by {
        let y = lemma_frontier_below(g, roots, w, mark, lab, parent, through, first, p, u);
        assert(mark[y] == FOUND);
    }
    assert(witnessed(g, roots, w, u, lab[u]));
    assert(spec::is_least(g, roots, w, u, lab[u]));
    let pu = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, u) && spec::label(g, w, p) == lab[u];
    assert(spec::walk_to(g, roots, pu, u));
    spec::lemma_a_reached_vertex_has_a_least_label(g, roots, w, u);
    spec::lemma_least_is_one(g, roots, w, u, lab[u], spec::label_of(g, roots, w, u));
    spec::lemma_a_least_walk_is_a_path(g, roots, w, u);
}

/// A vertex whose least label is below the least label found is settled.
pub proof fn lemma_settle_lower(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    x: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        spec::reached(g, roots, x),
        spec::below(spec::label_of(g, roots, w, x), lab[u]),
    ensures
        mark[x] == SETTLED,
{
    if mark[x] != SETTLED {
        spec::lemma_a_reached_vertex_has_a_least_label(g, roots, w, x);
        let p = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, x) && spec::label(g, w, p)
            == spec::label_of(g, roots, w, x);
        let y = lemma_frontier_below(g, roots, w, mark, lab, parent, through, first, p, x);
        assert(!spec::below(lab[y], lab[u]));
    }
}

/// The arc the vertex found of least label keeps is its parent's (CLRS
/// Corollary 24.7): its scanned tight arcs are its tight arcs.
pub proof fn lemma_settle_parent(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        lab[u] == spec::label_of(g, roots, w, u),
        !spec::is_root(g, roots, u),
    ensures
        spec::is_parent(g, roots, w, u, parent[u] as int, through[u] as int),
        0 <= parent[u] < g.n,
        mark[parent[u] as int] == SETTLED,
{
    reveal(searching);
    assert(keeps(g, w, mark, lab, parent, through, u, -1, 0));
    assert forall|i: int| #[trigger] lab_tight(g, w, mark, lab, i, u, -1, 0) implies spec::tight(
        g,
        roots,
        w,
        i,
        u,
    ) by {
        lemma_settled_label(g, roots, w, mark, lab, parent, through, first, -1, 0, g.tail[i]);
    }
    assert forall|i: int| #[trigger] spec::tight(g, roots, w, i, u) implies lab_tight(
        g,
        w,
        mark,
        lab,
        i,
        u,
        -1,
        0,
    ) by {
        let t = g.tail[i];
        spec::lemma_a_tight_arc_comes_from_below(g, roots, w, i, u);
        lemma_settle_lower(g, roots, w, mark, lab, parent, through, first, u, t);
        lemma_settled_label(g, roots, w, mark, lab, parent, through, first, -1, 0, t);
    }
    let i0 = choose|i: int| #[trigger] lab_tight(g, w, mark, lab, i, u, -1, 0) && g.tail[i] == parent[u]
        as int && g.rank[i] == through[u] as int;
    assert(spec::tight(g, roots, w, i0, u));
    assert(scanned_arc(g, mark, i0, -1, 0));
    assert forall|i: int| #[trigger] spec::tight(g, roots, w, i, u) implies spec::not_after(
        (parent[u] as int, through[u] as int),
        (g.tail[i], g.rank[i]),
    ) by {
        assert(lab_tight(g, w, mark, lab, i, u, -1, 0));
    }
    assert(spec::is_parent(g, roots, w, u, parent[u] as int, through[u] as int));
}

/// The vertex found of least label, once no row is under way: its label is
/// its least; the arc it keeps is its parent's (CLRS Theorem 24.6 and
/// Corollary 24.7).
pub proof fn lemma_settle(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
    ensures
        spec::is_least(g, roots, w, u, lab[u]),
        spec::reached(g, roots, u),
        lab[u] == spec::label_of(g, roots, w, u),
        lab[u].1 < g.n,
        !spec::is_root(g, roots, u) ==> spec::is_parent(g, roots, w, u, parent[u] as int, through[u] as int)
            && 0 <= parent[u] < g.n && mark[parent[u] as int] == SETTLED,
{
    lemma_settle_least(g, roots, w, mark, lab, parent, through, first, u);
    if !spec::is_root(g, roots, u) {
        lemma_settle_parent(g, roots, w, mark, lab, parent, through, first, u);
    }
}

/// The first a vertex is given as it is settled is the specification's.
pub proof fn lemma_settled_first(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
)
    requires
        spec::well_formed(g),
        g.n < NONE,
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        hops.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] lab[v].1 == hops[v] as int,
        0 <= u < g.n,
        mark[u] == FOUND,
        spec::reached(g, roots, u),
        !spec::is_root(g, roots, u) ==> spec::is_parent(g, roots, w, u, parent[u] as int, through[u] as int)
            && 0 <= parent[u] < g.n && mark[parent[u] as int] == SETTLED,
    ensures
        number(first_as_settled(hops, parent, first, u as u32)) == spec::first(g, roots, w, u),
{
    reveal(searching);
    lemma_a_count_of_zero_is_a_root(g, roots, w, mark, lab, parent, through, first, -1, 0, u);
    if !spec::is_root(g, roots, u) {
        let p = parent[u] as int;
        lemma_a_count_of_zero_is_a_root(g, roots, w, mark, lab, parent, through, first, -1, 0, p);
        spec::lemma_parent_of(g, roots, w, u);
        let r = choose|r: int| spec::is_parent(g, roots, w, u, spec::parent_of(g, roots, w, u), r);
        spec::lemma_the_parent_is_one(g, roots, w, u, p, through[u] as int, spec::parent_of(g, roots, w, u), r);
        spec::lemma_first_unfolds(g, roots, w, u);
    }
}

/// Settling the vertex found of least label: the values the search holds.
pub proof fn lemma_settled_values(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    at: int,
)
    requires
        spec::well_formed(g),
        g.n < NONE,
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        hops.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] lab[v].1 == hops[v] as int,
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u ==> at <= i,
    ensures
        search_values(g, roots, w, mark.update(u, SETTLED), lab, parent, through, first.update(u, first_as_settled(hops, parent, first, u as u32)), u),
        lab[u].1 < g.n,
        lab[u] == spec::label_of(g, roots, w, u),
{
    lemma_settle(g, roots, w, mark, lab, parent, through, first, u);
    lemma_settled_first(g, roots, w, mark, lab, hops, parent, through, first, u);
    reveal(searching);
    let m = mark.update(u, SETTLED);
    let f = first.update(u, first_as_settled(hops, parent, first, u as u32));
    assert forall|v: int| 0 <= v < g.n && m[v] != UNSEEN implies #[trigger] witnessed(g, roots, w, v, lab[v]) by {
        assert(mark[v] != UNSEEN);
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED implies #[trigger] spec::is_least(g, roots, w, v, lab[v]) by {
        if v != u {
            assert(mark[v] == SETTLED);
        }
    }
    assert forall|v: int| #[trigger] spec::is_root(g, roots, v) implies m[v] != UNSEEN && lab[v] == (0int, 0int) by {
        assert(mark[v] != UNSEEN);
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED && !spec::is_root(g, roots, v) implies #[trigger] spec::is_parent(
        g,
        roots,
        w,
        v,
        parent[v] as int,
        through[v] as int,
    ) by {
        if v != u {
            assert(mark[v] == SETTLED);
        }
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED implies number(f[v]) == #[trigger] spec::first(
        g,
        roots,
        w,
        v,
    ) by {
        if v != u {
            assert(mark[v] == SETTLED);
        }
    }
    assert forall|v: int| 0 <= v < g.n implies #[trigger] m[v] <= SETTLED by {
        assert(mark[v] <= SETTLED);
    }
}

/// Settling the vertex found of least label: the arcs scanned are the arcs
/// scanned before, none of its own.
pub proof fn lemma_settled_arcs(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    at: int,
)
    requires
        spec::well_formed(g),
        g.n < NONE,
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        hops.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] lab[v].1 == hops[v] as int,
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u ==> at <= i,
    ensures
        search_arcs(g, w, mark.update(u, SETTLED), lab, u, at),
{
    reveal(searching);
    let m = mark.update(u, SETTLED);
    assert forall|i: int| #[trigger] scanned_arc(g, m, i, u, at) implies m[g.head[i]] != UNSEEN
        && !spec::below(spec::extend(lab[g.tail[i]], g, w, i), lab[g.head[i]]) by {
        if g.tail[i] == u {
            assert(at <= i);
        }
        assert(scanned_arc(g, mark, i, -1, 0));
        assert(mark[g.head[i]] != UNSEEN);
    }
}

/// Settling the vertex found of least label: every vertex found keeps the arc
/// it kept.
pub proof fn lemma_settled_kept(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    at: int,
)
    requires
        spec::well_formed(g),
        g.n < NONE,
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        hops.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] lab[v].1 == hops[v] as int,
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u ==> at <= i,
    ensures
        search_kept(g, roots, w, mark.update(u, SETTLED), lab, parent, through, u, at),
{
    reveal(searching);
    let m = mark.update(u, SETTLED);
    assert forall|v: int| 0 <= v < g.n && m[v] == FOUND && !spec::is_root(g, roots, v) implies #[trigger] keeps(
        g,
        w,
        m,
        lab,
        parent,
        through,
        v,
        u,
        at,
    ) by {
        assert(mark[v] == FOUND);
        assert(keeps(g, w, mark, lab, parent, through, v, -1, 0));
        let i0 = choose|i: int| #[trigger] lab_tight(g, w, mark, lab, i, v, -1, 0) && g.tail[i] == parent[v]
            as int && g.rank[i] == through[v] as int;
        assert(g.tail[i0] != u);
        assert(lab_tight(g, w, m, lab, i0, v, u, at));
        assert forall|i: int| #[trigger] lab_tight(g, w, m, lab, i, v, u, at) implies spec::not_after(
            (parent[v] as int, through[v] as int),
            (g.tail[i], g.rank[i]),
        ) by {
            if g.tail[i] == u {
                assert(at <= i);
            }
            assert(lab_tight(g, w, mark, lab, i, v, -1, 0));
        }
    }
}

/// Settling the vertex found of least label, once no row is under way, keeps
/// the search, its row begun with none of its arcs scanned.
pub proof fn lemma_settled_state(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    at: int,
)
    requires
        spec::well_formed(g),
        g.n < NONE,
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        hops.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] lab[v].1 == hops[v] as int,
        0 <= u < g.n,
        mark[u] == FOUND,
        forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND ==> !spec::below(lab[v], lab[u]),
        forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u ==> at <= i,
    ensures
        searching(g, roots, w, mark.update(u, SETTLED), lab, parent, through, first.update(u, first_as_settled(hops, parent, first, u as u32)), u, at),
        lab[u].1 < g.n,
        lab[u] == spec::label_of(g, roots, w, u),
{
    lemma_settled_values(g, roots, w, mark, lab, hops, parent, through, first, u, at);
    lemma_settled_arcs(g, roots, w, mark, lab, hops, parent, through, first, u, at);
    lemma_settled_kept(g, roots, w, mark, lab, hops, parent, through, first, u, at);
    reveal(searching);
}

/// The end of a row: every arc of the vertex scanned is scanned, so the search
/// stands as it does with no row under way.
pub proof fn lemma_row_ends(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    at: int,
)
    requires
        searching(g, roots, w, mark, lab, parent, through, first, u, at),
        forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u ==> i < at,
    ensures
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
{
    reveal(searching);
    assert forall|i: int| scanned_arc(g, mark, i, -1, 0) == scanned_arc(g, mark, i, u, at) by {
        if spec::is_arc(g, i) && g.tail[i] == u {
            assert(i < at);
        }
    }
    assert forall|v: int, i: int| lab_tight(g, w, mark, lab, i, v, -1, 0) == lab_tight(g, w, mark, lab, i, v, u, at) by {
        assert(scanned_arc(g, mark, i, -1, 0) == scanned_arc(g, mark, i, u, at));
    }
    assert forall|i: int| #[trigger] scanned_arc(g, mark, i, -1, 0) implies mark[g.head[i]] != UNSEEN
        && !spec::below(spec::extend(lab[g.tail[i]], g, w, i), lab[g.head[i]]) by {
        assert(scanned_arc(g, mark, i, u, at));
    }
    assert forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND && !spec::is_root(g, roots, v) implies keeps(
        g,
        w,
        mark,
        lab,
        parent,
        through,
        v,
        -1,
        0,
    ) by {
        assert(keeps(g, w, mark, lab, parent, through, v, u, at));
        let i0 = choose|i: int| #[trigger] lab_tight(g, w, mark, lab, i, v, u, at) && g.tail[i] == parent[v]
            as int && g.rank[i] == through[v] as int;
        assert(lab_tight(g, w, mark, lab, i0, v, -1, 0));
        assert forall|i: int| #[trigger] lab_tight(g, w, mark, lab, i, v, -1, 0) implies spec::not_after(
            (parent[v] as int, through[v] as int),
            (g.tail[i], g.rank[i]),
        ) by {
            assert(lab_tight(g, w, mark, lab, i, v, u, at));
        }
    }
}

/// An arc scanned that changes no label and no parent: its head is no vertex,
/// is settled, or holds a label no higher, with a tie it does not win.
pub proof fn lemma_scan_keeps(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        0 <= i < g.head.len(),
        g.tail[i] == u,
        spec::is_arc(g, i) ==> mark[g.head[i]] != UNSEEN && !spec::below(spec::extend(lab[u], g, w, i), lab[g.head[i]]),
        spec::is_arc(g, i) && mark[g.head[i]] == FOUND && spec::extend(lab[u], g, w, i) == lab[g.head[i]]
            ==> spec::not_after((parent[g.head[i]] as int, through[g.head[i]] as int), (u, g.rank[i])),
    ensures
        searching(g, roots, w, mark, lab, parent, through, first, u, i + 1),
{
    reveal(searching);
    assert forall|j: int| #[trigger] scanned_arc(g, mark, j, u, i + 1) implies mark[g.head[j]] != UNSEEN
        && !spec::below(spec::extend(lab[g.tail[j]], g, w, j), lab[g.head[j]]) by {
        if j != i {
            assert(scanned_arc(g, mark, j, u, i));
        }
    }
    assert forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) == FOUND && !spec::is_root(g, roots, v) implies keeps(
        g,
        w,
        mark,
        lab,
        parent,
        through,
        v,
        u,
        i + 1,
    ) by {
        assert(keeps(g, w, mark, lab, parent, through, v, u, i));
        let i0 = choose|j: int| #[trigger] lab_tight(g, w, mark, lab, j, v, u, i) && g.tail[j] == parent[v]
            as int && g.rank[j] == through[v] as int;
        assert(lab_tight(g, w, mark, lab, i0, v, u, i + 1));
        assert forall|j: int| #[trigger] lab_tight(g, w, mark, lab, j, v, u, i + 1) implies spec::not_after(
            (parent[v] as int, through[v] as int),
            (g.tail[j], g.rank[j]),
        ) by {
            if j != i {
                assert(lab_tight(g, w, mark, lab, j, v, u, i));
            }
        }
    }
}

/// An arc scanned whose head was not found: the values the search holds.
pub proof fn lemma_scan_finds_values(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == UNSEEN,
        0 <= g.rank[i] <= u32::MAX,
    ensures
        search_values(g, roots, w, mark.update(g.head[i], FOUND), lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), first, u),
{
    reveal(searching);
    let h = g.head[i];
    let m = mark.update(h, FOUND);
    let l = lab.update(h, spec::extend(lab[u], g, w, i));
    let p = parent.update(h, u as u32);
    let v2 = through.update(h, g.rank[i] as u32);
    assert(h != u);
    assert(witnessed(g, roots, w, u, lab[u]));
    let pu = choose|q: Seq<int>| #[trigger] spec::walk_to(g, roots, q, u) && spec::label(g, w, q) == lab[u];
    spec::lemma_walk_push(g, roots, pu, i);
    spec::lemma_label_push(g, w, pu, i);
    assert(spec::walk_to(g, roots, pu.push(i), h));
    assert forall|v: int| 0 <= v < g.n && m[v] != UNSEEN implies #[trigger] witnessed(g, roots, w, v, l[v]) by {
        if v != h {
            assert(mark[v] != UNSEEN);
            assert(witnessed(g, roots, w, v, lab[v]));
        }
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED implies #[trigger] spec::is_least(g, roots, w, v, l[v]) by {
        assert(mark[v] == SETTLED);
        assert(spec::is_least(g, roots, w, v, lab[v]));
    }
    assert forall|v: int| #[trigger] spec::is_root(g, roots, v) implies m[v] != UNSEEN && l[v] == (0int, 0int) by {
        assert(mark[v] != UNSEEN);
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED && !spec::is_root(g, roots, v) implies #[trigger] spec::is_parent(
        g,
        roots,
        w,
        v,
        p[v] as int,
        v2[v] as int,
    ) by {
        assert(mark[v] == SETTLED);
        assert(spec::is_parent(g, roots, w, v, parent[v] as int, through[v] as int));
    }
    assert forall|v: int| 0 <= v < g.n && m[v] == SETTLED implies number(first[v]) == #[trigger] spec::first(
        g,
        roots,
        w,
        v,
    ) by {
        assert(mark[v] == SETTLED);
    }
    assert forall|v: int| 0 <= v < g.n implies #[trigger] m[v] <= SETTLED by {
        assert(mark[v] <= SETTLED);
    }
}

/// An arc scanned whose head was not found: the arcs scanned, the new one
/// among them.
pub proof fn lemma_scan_finds_arcs(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == UNSEEN,
        0 <= g.rank[i] <= u32::MAX,
    ensures
        search_arcs(g, w, mark.update(g.head[i], FOUND), lab.update(g.head[i], spec::extend(lab[u], g, w, i)), u, i + 1),
{
    reveal(searching);
    let h = g.head[i];
    let m = mark.update(h, FOUND);
    let l = lab.update(h, spec::extend(lab[u], g, w, i));
    assert(h != u);
    assert(mark[u] == SETTLED);
    assert forall|j: int| #[trigger] scanned_arc(g, m, j, u, i + 1) implies m[g.head[j]] != UNSEEN
        && !spec::below(spec::extend(l[g.tail[j]], g, w, j), l[g.head[j]]) by {
        if j != i {
            assert(scanned_arc(g, mark, j, u, i));
            assert(mark[g.head[j]] != UNSEEN);
            assert(g.head[j] != h);
            assert(g.tail[j] != h);
        }
    }
}

/// An arc scanned whose head was not found: the arc is the one the head
/// keeps, and every other vertex keeps its own.
pub proof fn lemma_scan_finds_kept(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == UNSEEN,
        0 <= g.rank[i] <= u32::MAX,
    ensures
        search_kept(g, roots, w, mark.update(g.head[i], FOUND), lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), u, i + 1),
{
    reveal(searching);
    let h = g.head[i];
    let m = mark.update(h, FOUND);
    let l = lab.update(h, spec::extend(lab[u], g, w, i));
    let p = parent.update(h, u as u32);
    let v2 = through.update(h, g.rank[i] as u32);
    assert(h != u);
    assert(mark[u] == SETTLED);
    assert forall|v: int| 0 <= v < g.n && m[v] == FOUND && !spec::is_root(g, roots, v) implies #[trigger] keeps(
        g,
        w,
        m,
        l,
        p,
        v2,
        v,
        u,
        i + 1,
    ) by {
        if v == h {
            assert(lab_tight(g, w, m, l, i, h, u, i + 1));
            assert forall|j: int| #[trigger] lab_tight(g, w, m, l, j, h, u, i + 1) implies spec::not_after(
                (p[h] as int, v2[h] as int),
                (g.tail[j], g.rank[j]),
            ) by {
                if j != i {
                    assert(scanned_arc(g, mark, j, u, i));
                    assert(mark[g.head[j]] != UNSEEN);
                }
            }
        } else {
            assert(mark[v] == FOUND);
            assert(keeps(g, w, mark, lab, parent, through, v, u, i));
            let i0 = choose|j: int| #[trigger] lab_tight(g, w, mark, lab, j, v, u, i) && g.tail[j]
                == parent[v] as int && g.rank[j] == through[v] as int;
            assert(g.tail[i0] != h);
            assert(lab_tight(g, w, m, l, i0, v, u, i + 1));
            assert forall|j: int| #[trigger] lab_tight(g, w, m, l, j, v, u, i + 1) implies spec::not_after(
                (p[v] as int, v2[v] as int),
                (g.tail[j], g.rank[j]),
            ) by {
                assert(j != i);
                assert(scanned_arc(g, mark, j, u, i));
                assert(g.tail[j] != h);
                assert(lab_tight(g, w, mark, lab, j, v, u, i));
            }
        }
    }
}

/// An arc scanned whose head was not found: the head is found, its label the
/// tail's plus the arc's, and the arc is the one it keeps.
pub proof fn lemma_scan_finds(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == UNSEEN,
        0 <= g.rank[i] <= u32::MAX,
    ensures
        searching(g, roots, w, mark.update(g.head[i], FOUND), lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), first, u, i + 1),
{
    reveal(searching);
    lemma_scan_finds_values(g, roots, w, mark, lab, parent, through, first, u, i);
    lemma_scan_finds_arcs(g, roots, w, mark, lab, parent, through, first, u, i);
    lemma_scan_finds_kept(g, roots, w, mark, lab, parent, through, first, u, i);
}

/// An arc scanned that lowers its head's label or gives it a tie it wins:
/// the values the search holds.
pub proof fn lemma_scan_lowers_values(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == FOUND,
        0 <= g.rank[i] <= u32::MAX,
        spec::below(spec::extend(lab[u], g, w, i), lab[g.head[i]]) || (spec::extend(lab[u], g, w, i)
            == lab[g.head[i]] && !spec::not_after(
            (parent[g.head[i]] as int, through[g.head[i]] as int),
            (u, g.rank[i]),
        )),
    ensures
        search_values(g, roots, w, mark, lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), first, u),
{
    reveal(searching);
    let h = g.head[i];
    let l = lab.update(h, spec::extend(lab[u], g, w, i));
    let p = parent.update(h, u as u32);
    let v2 = through.update(h, g.rank[i] as u32);
    assert(h != u);
    assert(witnessed(g, roots, w, u, lab[u]));
    let pu = choose|q: Seq<int>| #[trigger] spec::walk_to(g, roots, q, u) && spec::label(g, w, q) == lab[u];
    spec::lemma_walk_push(g, roots, pu, i);
    spec::lemma_label_push(g, w, pu, i);
    assert(spec::walk_to(g, roots, pu.push(i), h));
    assert forall|v: int| 0 <= v < g.n && mark[v] != UNSEEN implies #[trigger] witnessed(g, roots, w, v, l[v]) by {
        if v != h {
            assert(witnessed(g, roots, w, v, lab[v]));
        }
    }
    assert forall|v: int| 0 <= v < g.n && mark[v] == SETTLED implies #[trigger] spec::is_least(g, roots, w, v, l[v]) by {
        assert(v != h);
        assert(spec::is_least(g, roots, w, v, lab[v]));
    }
    spec::lemma_an_arc_never_lowers_a_label(g, w, lab[u], lab[u], i);
    assert forall|v: int| #[trigger] spec::is_root(g, roots, v) implies mark[v] != UNSEEN && l[v] == (0int, 0int) by {
        if v == h {
            lemma_a_count_of_zero_is_a_root(g, roots, w, mark, lab, parent, through, first, u, i, u);
            assert(lab[h] == (0int, 0int));
        }
    }
    assert forall|v: int| 0 <= v < g.n && mark[v] == SETTLED && !spec::is_root(g, roots, v) implies #[trigger] spec::is_parent(
        g,
        roots,
        w,
        v,
        p[v] as int,
        v2[v] as int,
    ) by {
        assert(v != h);
        assert(spec::is_parent(g, roots, w, v, parent[v] as int, through[v] as int));
    }
}

/// An arc scanned that lowers its head's label or gives it a tie it wins:
/// the arcs scanned, the new one among them.
pub proof fn lemma_scan_lowers_arcs(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == FOUND,
        0 <= g.rank[i] <= u32::MAX,
        spec::below(spec::extend(lab[u], g, w, i), lab[g.head[i]]) || (spec::extend(lab[u], g, w, i)
            == lab[g.head[i]] && !spec::not_after(
            (parent[g.head[i]] as int, through[g.head[i]] as int),
            (u, g.rank[i]),
        )),
    ensures
        search_arcs(g, w, mark, lab.update(g.head[i], spec::extend(lab[u], g, w, i)), u, i + 1),
{
    reveal(searching);
    let h = g.head[i];
    let l = lab.update(h, spec::extend(lab[u], g, w, i));
    assert(h != u);
    assert(mark[u] == SETTLED);
    assert forall|j: int| #[trigger] scanned_arc(g, mark, j, u, i + 1) implies mark[g.head[j]] != UNSEEN
        && !spec::below(spec::extend(l[g.tail[j]], g, w, j), l[g.head[j]]) by {
        assert(g.tail[j] != h);
        if j != i {
            assert(scanned_arc(g, mark, j, u, i));
        }
    }
}

/// An arc scanned that lowers its head's label or gives it a tie it wins:
/// the head keeps the arc, and every other vertex keeps its own.
pub proof fn lemma_scan_lowers_kept(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == FOUND,
        0 <= g.rank[i] <= u32::MAX,
        spec::below(spec::extend(lab[u], g, w, i), lab[g.head[i]]) || (spec::extend(lab[u], g, w, i)
            == lab[g.head[i]] && !spec::not_after(
            (parent[g.head[i]] as int, through[g.head[i]] as int),
            (u, g.rank[i]),
        )),
    ensures
        search_kept(g, roots, w, mark, lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), u, i + 1),
{
    reveal(searching);
    let h = g.head[i];
    let c = spec::extend(lab[u], g, w, i);
    let l = lab.update(h, c);
    let p = parent.update(h, u as u32);
    let v2 = through.update(h, g.rank[i] as u32);
    let lowers = spec::below(c, lab[h]);
    assert(h != u);
    assert(mark[u] == SETTLED);
    assert forall|v: int| 0 <= v < g.n && mark[v] == FOUND && !spec::is_root(g, roots, v) implies #[trigger] keeps(
        g,
        w,
        mark,
        l,
        p,
        v2,
        v,
        u,
        i + 1,
    ) by {
        if v == h {
            assert(lab_tight(g, w, mark, l, i, h, u, i + 1));
            if !lowers {
                assert(keeps(g, w, mark, lab, parent, through, h, u, i));
            }
            assert forall|j: int| #[trigger] lab_tight(g, w, mark, l, j, h, u, i + 1) implies spec::not_after(
                (p[h] as int, v2[h] as int),
                (g.tail[j], g.rank[j]),
            ) by {
                if j != i {
                    assert(scanned_arc(g, mark, j, u, i));
                    assert(g.tail[j] != h);
                    if !lowers {
                        assert(lab_tight(g, w, mark, lab, j, h, u, i));
                    }
                }
            }
        } else {
            assert(keeps(g, w, mark, lab, parent, through, v, u, i));
            let i0 = choose|j: int| #[trigger] lab_tight(g, w, mark, lab, j, v, u, i) && g.tail[j]
                == parent[v] as int && g.rank[j] == through[v] as int;
            assert(g.tail[i0] != h);
            assert(lab_tight(g, w, mark, l, i0, v, u, i + 1));
            assert forall|j: int| #[trigger] lab_tight(g, w, mark, l, j, v, u, i + 1) implies spec::not_after(
                (p[v] as int, v2[v] as int),
                (g.tail[j], g.rank[j]),
            ) by {
                assert(j != i);
                assert(scanned_arc(g, mark, j, u, i));
                assert(g.tail[j] != h);
                assert(lab_tight(g, w, mark, lab, j, v, u, i));
            }
        }
    }
}

/// An arc scanned that lowers its head's label, or gives it a tie it wins: the
/// head takes the arc's label and keeps the arc.
pub proof fn lemma_scan_lowers_or_wins(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    u: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, u, i),
        0 <= u < g.n,
        g.n <= u32::MAX,
        g.tail[i] == u,
        spec::is_arc(g, i),
        mark[g.head[i]] == FOUND,
        0 <= g.rank[i] <= u32::MAX,
        spec::below(spec::extend(lab[u], g, w, i), lab[g.head[i]]) || (spec::extend(lab[u], g, w, i)
            == lab[g.head[i]] && !spec::not_after(
            (parent[g.head[i]] as int, through[g.head[i]] as int),
            (u, g.rank[i]),
        )),
    ensures
        searching(g, roots, w, mark, lab.update(g.head[i], spec::extend(lab[u], g, w, i)), parent.update(g.head[i], u as u32), through.update(g.head[i], g.rank[i] as u32), first, u, i + 1),
{
    reveal(searching);
    lemma_scan_lowers_values(g, roots, w, mark, lab, parent, through, first, u, i);
    lemma_scan_lowers_arcs(g, roots, w, mark, lab, parent, through, first, u, i);
    lemma_scan_lowers_kept(g, roots, w, mark, lab, parent, through, first, u, i);
}

/// The values of a search a step's precondition reads: its marks are marks,
/// and the vertex whose row is under way is a settled vertex.
pub proof fn lemma_marks_are_valid(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
)
    requires
        searching(g, roots, w, mark, lab, parent, through, first, cur, at),
    ensures
        mark.len() == g.n,
        lab.len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] mark[v] <= SETTLED,
        cur == -1 || (0 <= cur < g.n && mark[cur] == SETTLED),
{
    reveal(searching);
}

/// A vertex found that is no root has a parent that is a vertex.
pub proof fn lemma_parent_is_a_vertex(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
    v: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, cur, at),
        0 <= v < g.n,
        mark[v] != UNSEEN,
        lab[v].1 != 0,
    ensures
        0 <= parent[v] < g.n,
{
    reveal(searching);
    lemma_a_count_of_zero_is_a_root(g, roots, w, mark, lab, parent, through, first, cur, at, v);
    if mark[v] == FOUND {
        assert(keeps(g, w, mark, lab, parent, through, v, cur, at));
        let i = choose|i: int| #[trigger] lab_tight(g, w, mark, lab, i, v, cur, at) && g.tail[i]
            == parent[v] as int && g.rank[i] == through[v] as int;
        assert(spec::is_arc(g, i));
    } else {
        assert(spec::is_parent(g, roots, w, v, parent[v] as int, through[v] as int));
        let i = choose|i: int| #[trigger] spec::tight(g, roots, w, i, v) && g.tail[i] == parent[v] as int
            && g.rank[i] == through[v] as int;
        assert(spec::is_arc(g, i));
    }
}

/// An arc from a vertex found never offers a settled head a lower label: the
/// head's label is its least.
pub proof fn lemma_a_settled_head_takes_no_lower(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    cur: int,
    at: int,
    i: int,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, cur, at),
        spec::is_arc(g, i),
        mark[g.tail[i]] != UNSEEN,
        mark[g.head[i]] == SETTLED,
    ensures
        !spec::below(spec::extend(lab[g.tail[i]], g, w, i), lab[g.head[i]]),
{
    reveal(searching);
    let (u, h) = (g.tail[i], g.head[i]);
    assert(witnessed(g, roots, w, u, lab[u]));
    assert(spec::is_least(g, roots, w, h, lab[h]));
    let pu = choose|q: Seq<int>| #[trigger] spec::walk_to(g, roots, q, u) && spec::label(g, w, q) == lab[u];
    spec::lemma_walk_push(g, roots, pu, i);
    spec::lemma_label_push(g, w, pu, i);
    assert(spec::walk_to(g, roots, pu.push(i), h));
}

/// Every root read: the search stands with every root found at zero and
/// nothing settled.
pub proof fn lemma_search_begins(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
)
    requires
        mark.len() == g.n,
        lab.len() == g.n,
        parent.len() == g.n,
        through.len() == g.n,
        first.len() == g.n,
        forall|v: int|
            0 <= v < g.n ==> (#[trigger] mark[v] == UNSEEN || (mark[v] == FOUND && spec::is_root(g, roots, v)
                && lab[v] == (0int, 0int))),
        forall|v: int| #[trigger] spec::is_root(g, roots, v) ==> mark[v] != UNSEEN,
    ensures
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
{
    reveal(searching);
    assert forall|v: int| 0 <= v < g.n && (#[trigger] mark[v]) != UNSEEN implies witnessed(g, roots, w, v, lab[v]) by {
        let e = Seq::<int>::empty();
        assert(spec::walk_to(g, roots, e, v));
        assert(spec::label(g, w, e) == (0int, 0int));
    }
    assert forall|v: int| #[trigger] spec::is_root(g, roots, v) implies mark[v] != UNSEEN && lab[v] == (
    0int, 0int) by {
        assert(0 <= v < g.n);
        assert(mark[v] == UNSEEN || (mark[v] == FOUND && lab[v] == (0int, 0int)));
    }
    assert forall|i: int| #[trigger] scanned_arc(g, mark, i, -1, 0) implies mark[g.head[i]] != UNSEEN
        && !spec::below(spec::extend(lab[g.tail[i]], g, w, i), lab[g.head[i]]) by {
        assert(mark[g.tail[i]] == UNSEEN || mark[g.tail[i]] == FOUND);
    }
    assert forall|v: int| 0 <= v < g.n implies (#[trigger] mark[v]) <= SETTLED by {}
}

/// The search over: no vertex found and not settled, and no row under way. A
/// vertex is settled exactly when it is reached.
pub proof fn lemma_search_ends(
    g: spec::Graph,
    roots: Seq<int>,
    w: bool,
    mark: Seq<u8>,
    lab: Seq<(int, int)>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
)
    requires
        spec::well_formed(g),
        searching(g, roots, w, mark, lab, parent, through, first, -1, 0),
        forall|v: int| 0 <= v < g.n ==> #[trigger] mark[v] != FOUND,
    ensures
        forall|v: int| 0 <= v < g.n ==> (#[trigger] mark[v] == SETTLED) == spec::reached(g, roots, v),
        forall|v: int|
            0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> lab[v] == spec::label_of(g, roots, w, v),
        forall|v: int|
            0 <= v < g.n && #[trigger] mark[v] == SETTLED && !spec::is_root(g, roots, v) ==> spec::is_parent(
                g,
                roots,
                w,
                v,
                parent[v] as int,
                through[v] as int,
            ),
        forall|v: int|
            0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> number(first[v]) == spec::first(g, roots, w, v),
{
    reveal(searching);
    assert forall|v: int| 0 <= v < g.n && #[trigger] mark[v] == SETTLED && !spec::is_root(g, roots, v)
        implies spec::is_parent(g, roots, w, v, parent[v] as int, through[v] as int) by {}
    assert forall|v: int| 0 <= v < g.n && #[trigger] mark[v] == SETTLED implies number(first[v]) == spec::first(
        g,
        roots,
        w,
        v,
    ) by {}
    assert forall|v: int| 0 <= v < g.n implies (#[trigger] mark[v] == SETTLED) == spec::reached(g, roots, v) by {
        if mark[v] == SETTLED {
            lemma_settled_label(g, roots, w, mark, lab, parent, through, first, -1, 0, v);
        }
        if spec::reached(g, roots, v) && mark[v] != SETTLED {
            let p = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, v);
            let y = lemma_frontier_below(g, roots, w, mark, lab, parent, through, first, p, v);
            assert(mark[y] != FOUND);
        }
    }
    assert forall|v: int| 0 <= v < g.n && #[trigger] mark[v] == SETTLED implies lab[v] == spec::label_of(
        g,
        roots,
        w,
        v,
    ) by {
        lemma_settled_label(g, roots, w, mark, lab, parent, through, first, -1, 0, v);
    }
}

/// How many vertices of `0..k` hold the mark `x`.
pub open spec fn tally(mark: Seq<u8>, k: int, x: u8) -> int
    decreases k,
{
    if k <= 0 {
        0
    } else {
        tally(mark, k - 1, x) + if mark[k - 1] == x {
            1int
        } else {
            0int
        }
    }
}

pub proof fn lemma_tally_bounds(mark: Seq<u8>, k: int, x: u8)
    requires
        k >= 0,
    ensures
        0 <= tally(mark, k, x) <= k,
    decreases k,
{
    if k > 0 {
        lemma_tally_bounds(mark, k - 1, x);
    }
}

/// A mark changed at one vertex moves each count by that vertex alone.
pub proof fn lemma_tally_update(mark: Seq<u8>, k: int, x: u8, v: int, y: u8)
    requires
        0 <= v < k <= mark.len(),
    ensures
        tally(mark.update(v, y), k, x) == tally(mark, k, x) - (if mark[v] == x {
            1int
        } else {
            0int
        }) + (if y == x {
            1int
        } else {
            0int
        }),
    decreases k,
{
    if k - 1 > v {
        lemma_tally_update(mark, k - 1, x, v, y);
    } else {
        lemma_tally_same(mark, mark.update(v, y), k - 1, x);
    }
}

/// Two marks that agree below `k` count alike there.
pub proof fn lemma_tally_same(a: Seq<u8>, b: Seq<u8>, k: int, x: u8)
    requires
        k <= a.len(),
        k <= b.len(),
        forall|v: int| 0 <= v < k ==> #[trigger] a[v] == b[v],
    ensures
        tally(a, k, x) == tally(b, k, x),
    decreases k,
{
    if k > 0 {
        lemma_tally_same(a, b, k - 1, x);
    }
}

/// Every vertex of `0..k` marked `x`: the count is `k`.
pub proof fn lemma_tally_all(mark: Seq<u8>, k: int, x: u8)
    requires
        0 <= k <= mark.len(),
        forall|v: int| 0 <= v < k ==> #[trigger] mark[v] == x,
    ensures
        tally(mark, k, x) == k,
    decreases k,
{
    if k > 0 {
        lemma_tally_all(mark, k - 1, x);
    }
}

/// A vertex marked `x` makes the count at least one.
pub proof fn lemma_tally_holds(mark: Seq<u8>, k: int, x: u8, v: int)
    requires
        0 <= v < k <= mark.len(),
        mark[v] == x,
    ensures
        tally(mark, k, x) >= 1,
{
    let other: u8 = if x == 0 {
        1
    } else {
        0
    };
    lemma_tally_update(mark, k, x, v, other);
    lemma_tally_bounds(mark.update(v, other), k, x);
}

/// The arcs of the vertices of `0..k` not settled: the arcs no search has yet
/// to reach the row of.
pub open spec fn unscanned(start: Seq<u32>, mark: Seq<u8>, k: int) -> int
    decreases k,
{
    if k <= 0 {
        0
    } else {
        unscanned(start, mark, k - 1) + if mark[k - 1] != SETTLED {
            start[k] - start[k - 1]
        } else {
            0int
        }
    }
}

/// With no vertex settled, the rows of `0..k` hold `start[k]` arcs.
pub proof fn lemma_unscanned_all(start: Seq<u32>, mark: Seq<u8>, k: int)
    requires
        0 <= k < start.len(),
        k <= mark.len(),
        start[0] == 0,
        forall|v: int| 0 <= v < k ==> #[trigger] mark[v] != SETTLED,
    ensures
        unscanned(start, mark, k) == start[k],
    decreases k,
{
    if k > 0 {
        lemma_unscanned_all(start, mark, k - 1);
    }
}

/// The rows of the vertices not settled hold no fewer than no arcs.
pub proof fn lemma_unscanned_bounds(start: Seq<u32>, mark: Seq<u8>, k: int)
    requires
        0 <= k < start.len(),
        forall|u: int| 0 <= u < k ==> #[trigger] rises_at(start, u),
    ensures
        unscanned(start, mark, k) >= 0,
    decreases k,
{
    if k > 0 {
        assert(rises_at(start, k - 1));
        lemma_unscanned_bounds(start, mark, k - 1);
    }
}

/// A mark changed at one vertex, settling it or not: the rows not settled
/// lose its row exactly when it is newly settled.
pub proof fn lemma_unscanned_update(start: Seq<u32>, mark: Seq<u8>, k: int, v: int, y: u8)
    requires
        0 <= v < k,
        k < start.len(),
        k <= mark.len(),
    ensures
        unscanned(start, mark.update(v, y), k) == unscanned(start, mark, k) - (if mark[v] != SETTLED {
            start[v + 1] - start[v]
        } else {
            0int
        }) + (if y != SETTLED {
            start[v + 1] - start[v]
        } else {
            0int
        }),
    decreases k,
{
    if k - 1 > v {
        lemma_unscanned_update(start, mark, k - 1, v, y);
    } else {
        lemma_unscanned_same(start, mark, mark.update(v, y), k - 1);
    }
}

pub proof fn lemma_unscanned_same(start: Seq<u32>, a: Seq<u8>, b: Seq<u8>, k: int)
    requires
        k <= a.len(),
        k <= b.len(),
        forall|v: int| 0 <= v < k ==> #[trigger] a[v] == b[v],
    ensures
        unscanned(start, a, k) == unscanned(start, b, k),
    decreases k,
{
    if k > 0 {
        lemma_unscanned_same(start, a, b, k - 1);
    }
}

/// What one step of breadth-first search does.
pub open spec fn bfs_moved(
    start: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    m0: Seq<u8>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
) -> bool {
    if scanning(s0) {
        let h = head_of(heads, s0);
        let (u, r) = (s0.vertex, ranks[s0.at as int]);
        let count = (h0[u as int] + 1) as u32;
        if h < m0.len() && m0[h] == UNSEEN {
            &&& m1 == m0.update(h, FOUND)
            &&& h1 == h0.update(h, count)
            &&& p1 == p0.update(h, u)
            &&& v1 == v0.update(h, r)
            &&& q1 == q0.update(s0.held as int, h as u32)
            &&& f1 == f0
            &&& s1 == grown(stepped(s0))
        } else if h < m0.len() && m0[h] == FOUND && h0[h] == count && !spec::not_after(
            (p0[h] as int, v0[h] as int),
            (u as int, r as int),
        ) {
            &&& m1 == m0
            &&& h1 == h0
            &&& p1 == p0.update(h, u)
            &&& v1 == v0.update(h, r)
            &&& q1 == q0
            &&& f1 == f0
            &&& s1 == stepped(s0)
        } else {
            &&& m1 == m0
            &&& h1 == h0
            &&& p1 == p0
            &&& v1 == v0
            &&& q1 == q0
            &&& f1 == f0
            &&& s1 == stepped(s0)
        }
    } else if ending(s0) {
        &&& m1 == m0
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& q1 == q0
        &&& f1 == f0
        &&& s1 == row_closed(s0)
    } else if s0.settled < s0.held {
        let u = q0[s0.settled as int];
        &&& m1 == m0.update(u as int, SETTLED)
        &&& f1 == f0.update(u as int, first_as_settled(h0, p0, f0, u))
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& q1 == q0
        &&& s1 == opened(s0, u, start, s0.held)
    } else {
        &&& m1 == m0
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& q1 == q0
        &&& f1 == f0
        &&& s1 == s0
    }
}

/// What one step of Dijkstra's algorithm does.
pub open spec fn dijkstra_moved(
    start: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
) -> bool {
    &&& heap_shaped(e1, o1, s1.held as int, m0.len() as int)
    &&& ordered(e1, s1.held as int, true, d1, h1)
    &&& forall|v: int| 0 <= v < m0.len() ==> (#[trigger] o1[v] != NONE) == (m1[v] == FOUND)
    &&& s1.work.moves <= s0.work.moves + height(m0.len() as int)
    &&& if scanning(s0) {
        let h = head_of(heads, s0);
        let (u, r) = (s0.vertex, ranks[s0.at as int]);
        let sum = d0[u as int] + weights[s0.at as int];
        let count = h0[u as int] + 1;
        let here = h < m0.len() && m0[h] != SETTLED;
        &&& s1.vertex == s0.vertex
        &&& s1.at == s0.at + 1
        &&& s1.end == s0.end
        &&& s1.settled == s0.settled
        &&& s1.work.scanned == s0.work.scanned + 1
        &&& f1 == f0
        &&& if here && m0[h] == UNSEEN {
            &&& m1 == m0.update(h, FOUND)
            &&& d1 == d0.update(h, sum as u128)
            &&& h1 == h0.update(h, count as u32)
            &&& p1 == p0.update(h, u)
            &&& v1 == v0.update(h, r)
            &&& s1.held == s0.held + 1
            &&& s1.found == s0.found + 1
            &&& s1.work.moves <= s0.work.moves + height(m0.len() as int)
        } else if here && (sum < d0[h] || (sum == d0[h] && count < h0[h])) {
            &&& m1 == m0
            &&& d1 == d0.update(h, sum as u128)
            &&& h1 == h0.update(h, count as u32)
            &&& p1 == p0.update(h, u)
            &&& v1 == v0.update(h, r)
            &&& s1.held == s0.held
            &&& s1.found == s0.found
        } else if here && sum == d0[h] && count == h0[h] && !spec::not_after(
            (p0[h] as int, v0[h] as int),
            (u as int, r as int),
        ) {
            &&& m1 == m0
            &&& d1 == d0
            &&& h1 == h0
            &&& p1 == p0.update(h, u)
            &&& v1 == v0.update(h, r)
            &&& s1.held == s0.held
            &&& s1.found == s0.found
            &&& s1.work.moves == s0.work.moves
        } else {
            &&& m1 == m0
            &&& d1 == d0
            &&& h1 == h0
            &&& p1 == p0
            &&& v1 == v0
            &&& s1.held == s0.held
            &&& s1.found == s0.found
            &&& s1.work.moves == s0.work.moves
        }
    } else if ending(s0) {
        &&& m1 == m0
        &&& d1 == d0
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& f1 == f0
        &&& e1 == e0
        &&& o1 == o0
        &&& s1 == row_closed(s0)
    } else if s0.held > 0 {
        let u = e0[0];
        &&& first_of_heap(e0, s0.held as int, true, d0, h0)
        &&& m1 == m0.update(u as int, SETTLED)
        &&& f1 == f0.update(u as int, first_as_settled(h0, p0, f0, u))
        &&& d1 == d0
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& s1.vertex == u
        &&& s1.at == start[u as int]
        &&& s1.end == start[u as int + 1]
        &&& s1.settled == s0.settled + 1
        &&& s1.held == s0.held - 1
        &&& s1.found == s0.found
        &&& s1.work.scanned == s0.work.scanned
    } else {
        &&& m1 == m0
        &&& d1 == d0
        &&& h1 == h0
        &&& p1 == p0
        &&& v1 == v0
        &&& f1 == f0
        &&& e1 == e0
        &&& o1 == o0
        &&& s1 == s0
    }
}

pub open spec fn cursor_of(s: Search) -> int {
    if s.vertex == NONE {
        -1
    } else {
        s.vertex as int
    }
}

pub open spec fn cursor_at(s: Search) -> int {
    if s.vertex == NONE {
        0
    } else {
        s.at as int
    }
}

/// The arcs of the row under way not yet scanned.
pub open spec fn rest_of_row(s: Search) -> int {
    if s.vertex == NONE {
        0
    } else {
        s.end - s.at
    }
}

/// What every step of a search lowers: the arcs it may still scan, twice the
/// vertices it may still settle, and the row under way.
pub open spec fn measure(s: Search, arcs: int, n: int) -> int {
    (arcs - s.work.scanned) + 2 * (n - s.settled) + if s.vertex == NONE {
        0int
    } else {
        1int
    }
}

/// The count of arcs of the vertex settled last, against which the queue's
/// counts are at most one more.
pub open spec fn bfs_base(hops: Seq<u32>, queue: Seq<u32>, s: Search) -> int {
    if s.settled == 0 {
        0
    } else {
        hops[queue[s.settled - 1] as int] as int
    }
}

/// The queue of breadth-first search (Moore 1959; CLRS Lemma 22.3): distinct
/// vertices, settled up to `settled` and found after it, every vertex found in
/// it, their counts of arcs in order and at most one past the last settled.
#[verifier::opaque]
pub open spec fn bfs_queue(mark: Seq<u8>, hops: Seq<u32>, queue: Seq<u32>, s: Search) -> bool {
    let n = mark.len() as int;
    &&& forall|k: int| 0 <= k < s.held ==> ((#[trigger] queue[k]) as int) < n
    &&& forall|a: int, b: int| #![trigger queue[a], queue[b]] 0 <= a < b < s.held ==> queue[a] != queue[b]
    &&& forall|k: int|
        0 <= k < s.held ==> mark[(#[trigger] queue[k]) as int] == (if k < s.settled {
            SETTLED
        } else {
            FOUND
        })
    &&& forall|v: int|
        0 <= v < n && (#[trigger] mark[v]) == FOUND ==> exists|k: int|
            s.settled <= k < s.held && (#[trigger] queue[k]) as int == v
    &&& forall|a: int, b: int|
        #![trigger queue[a], queue[b]]
        0 <= a <= b < s.held ==> hops[queue[a] as int] <= hops[queue[b] as int]
    &&& forall|k: int|
        0 <= k < s.held ==> (hops[(#[trigger] queue[k]) as int] as int) <= bfs_base(hops, queue, s) + 1
}

/// What breadth-first search keeps true between its steps. Opaque, as
/// [`searching`] is.
#[verifier::opaque]
pub open spec fn bfs_inv(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
) -> bool {
    let n = mark.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    &&& rows(start, tails, heads)
    &&& ranks.len() == tails.len()
    &&& start.len() == n + 1
    &&& hops.len() == n
    &&& parent.len() == n
    &&& through.len() == n
    &&& first.len() == n
    &&& queue.len() == n
    &&& searching(g, numbers(roots), false, mark, level(hops), parent, through, first, cursor_of(s), cursor_at(s))
    &&& s.found == s.held
    &&& s.settled <= s.held
    &&& s.held as int == n - tally(mark, n, UNSEEN)
    &&& s.work.moves == 0
    &&& bfs_queue(mark, hops, queue, s)
    &&& s.vertex != NONE ==> s.settled >= 1 && queue[s.settled - 1] == s.vertex && start[s.vertex as int]
        <= s.at <= s.end && s.end == start[s.vertex as int + 1]
    &&& s.work.scanned as int + unscanned(start, mark, n) + rest_of_row(s) == tails.len()
}

/// The arcs of a tail lie in its row.
pub proof fn lemma_arcs_lie_in_their_rows(start: Seq<u32>, tails: Seq<u32>, heads: Seq<u32>, g: spec::Graph)
    requires
        rows(start, tails, heads),
        g.tail == numbers(tails),
        g.head == numbers(heads),
    ensures
        forall|i: int|
            0 <= i < g.head.len() ==> start[#[trigger] g.tail[i]] <= i < start[g.tail[i] + 1],
{
    assert forall|i: int| 0 <= i < g.head.len() implies start[#[trigger] g.tail[i]] <= i < start[g.tail[i]
        + 1] by {
        assert(g.tail[i] == tails[i] as int);
    }
}

/// What breadth-first search's invariant gives the step it takes.
pub proof fn lemma_bfs_ready(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, mark, hops, parent, through, first, queue, s),
    ensures
        search_shaped(start, heads, ranks, mark, s),
        s.vertex != NONE ==> (hops[s.vertex as int] as int) < mark.len(),
        s.found == s.held,
        s.settled <= s.held,
        s.held as int <= mark.len(),
        hops.len() == mark.len(),
        parent.len() == mark.len(),
        through.len() == mark.len(),
        first.len() == mark.len(),
        queue.len() == mark.len(),
        forall|k: int|
            0 <= k < s.held ==> ((#[trigger] queue[k]) as int) < mark.len() && mark[queue[k] as int] != UNSEEN,
        forall|v: int|
            0 <= v < mark.len() && mark[v] != UNSEEN && hops[v] != 0 ==> ((#[trigger] parent[v]) as int)
                < mark.len(),
        forall|v: int| 0 <= v < mark.len() && #[trigger] mark[v] == UNSEEN ==> (s.held as int) < mark.len(),
        s.work.scanned as int <= tails.len(),
{
    reveal(bfs_inv);
    reveal(bfs_queue);
    let n = mark.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let (r, lab) = (numbers(roots), level(hops));
    lemma_rows_make_a_graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    lemma_marks_are_valid(g, r, false, mark, lab, parent, through, first, cursor_of(s), cursor_at(s));
    lemma_tally_bounds(mark, n, UNSEEN);
    assert forall|u: int| 0 <= u < n implies #[trigger] rises_at(start, u) by {}
    lemma_unscanned_bounds(start, mark, n);
    assert forall|u: int| 0 <= u < start.len() implies ((#[trigger] start[u]) as int) <= heads.len() by {
        lemma_start_rises(start, u, start.len() - 1);
    }
    if s.vertex != NONE {
        lemma_settled_label(g, r, false, mark, lab, parent, through, first, cursor_of(s), cursor_at(s), s.vertex as int);
        lemma_start_rises(start, s.vertex as int + 1, start.len() - 1);
    }
    assert forall|v: int| 0 <= v < mark.len() && mark[v] != UNSEEN && hops[v] != 0 implies (
    (#[trigger] parent[v]) as int) < mark.len() by {
        assert(lab[v].1 == hops[v] as int);
        lemma_parent_is_a_vertex(g, r, false, mark, lab, parent, through, first, cursor_of(s), cursor_at(s), v);
    }
    assert forall|v: int| 0 <= v < mark.len() && #[trigger] mark[v] == UNSEEN implies (s.held as int)
        < mark.len() by {
        lemma_tally_holds(mark, n, UNSEEN, v);
    }
    assert forall|k: int| 0 <= k < s.held implies ((#[trigger] queue[k]) as int) < mark.len()
        && mark[queue[k] as int] != UNSEEN by {}
}

/// An arc scanned by breadth-first search keeps its invariant and lowers its
/// measure.
pub proof fn lemma_bfs_scans(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0),
        bfs_moved(start, heads, ranks, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1),
        scanning(s0),
    ensures
        bfs_inv(start, tails, heads, ranks, roots, m1, h1, p1, v1, f1, q1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(bfs_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    let l0 = level(h0);
    lemma_rows_make_a_graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_marks_are_valid(g, r, false, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    let u = s0.vertex as int;
    let at = s0.at as int;
    lemma_start_rises(start, u + 1, start.len() - 1);
    assert forall|w: int| 0 <= w < n implies #[trigger] rises_at(start, w) by {}
    lemma_unscanned_bounds(start, m0, n);
    assert(rest_of_row(s0) >= 1);
    assert(s0.work.scanned as int + 1 <= tails.len());
    assert(tails.len() <= u32::MAX);
    lemma_row(start, tails, heads, u, at);
    assert(g.tail[at] == u);
    let h = head_of(heads, s0);
    assert(g.head[at] == h);
    assert(g.rank[at] == ranks[at] as int);
    lemma_settled_label(g, r, false, m0, l0, p0, v0, f0, u, at, u);
    assert((h0[u] as int) < n);
    let count = (h0[u] + 1) as u32;
    assert(count as int == h0[u] + 1);
    assert(spec::extend(l0[u], g, false, at) == (0int, count as int));
    if h < n && m0[h] == UNSEEN {
        lemma_tally_holds(m0, n, UNSEEN, h);
        lemma_scan_finds(g, r, false, m0, l0, p0, v0, f0, u, at);
        assert(level(h1) =~= l0.update(h, (0int, count as int)));
        lemma_tally_update(m0, n, UNSEEN, h, FOUND);
        lemma_unscanned_update(start, m0, n, h, FOUND);
        lemma_bfs_queue_grows(m0, h0, q0, s0, m1, h1, q1, s1, h);
    } else if h < n && m0[h] == FOUND && h0[h] == count && !spec::not_after(
        (p0[h] as int, v0[h] as int),
        (u, ranks[at] as int),
    ) {
        lemma_scan_lowers_or_wins(g, r, false, m0, l0, p0, v0, f0, u, at);
        assert(l0.update(h, (0int, count as int)) =~= l0);
        assert(level(h1) =~= l0);
        lemma_bfs_queue_same(m0, h0, q0, s0, s1);
    } else {
        if h < n && m0[h] == SETTLED {
            lemma_a_settled_head_takes_no_lower(g, r, false, m0, l0, p0, v0, f0, u, at, at);
        }
        if h < n && m0[h] == FOUND {
            reveal(bfs_queue);
            let k = choose|k: int| s0.settled <= k < s0.held && (#[trigger] q0[k]) as int == h;
            assert((h0[q0[k] as int] as int) <= bfs_base(h0, q0, s0) + 1);
        }
        lemma_scan_keeps(g, r, false, m0, l0, p0, v0, f0, u, at);
        lemma_bfs_queue_same(m0, h0, q0, s0, s1);
    }
}

/// A queue that grows by a vertex newly found, one arc past the last settled.
pub proof fn lemma_bfs_queue_grows(
    m0: Seq<u8>,
    h0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
    h: int,
)
    requires
        bfs_queue(m0, h0, q0, s0),
        0 <= h < m0.len(),
        m0.len() <= u32::MAX,
        h0.len() == m0.len(),
        m0[h] == UNSEEN,
        s0.settled >= 1,
        s0.settled <= s0.held,
        (s0.held as int) < q0.len(),
        q0[s0.settled - 1] as int != h,
        m1 == m0.update(h, FOUND),
        h1 == h0.update(h, (h0[q0[s0.settled - 1] as int] + 1) as u32),
        (h0[q0[s0.settled - 1] as int] as int) < u32::MAX,
        q1 == q0.update(s0.held as int, h as u32),
        s1.held == s0.held + 1,
        s1.settled == s0.settled,
    ensures
        bfs_queue(m1, h1, q1, s1),
{
    reveal(bfs_queue);
    let n = m0.len() as int;
    assert forall|k: int| 0 <= k < s0.held implies (#[trigger] q0[k]) as int != h by {}
    assert(bfs_base(h1, q1, s1) == bfs_base(h0, q0, s0));
    assert(q1[s0.held as int] as int == h);
    assert(h1[h] as int == bfs_base(h0, q0, s0) + 1);
    assert forall|k: int| 0 <= k < s1.held implies (h1[(#[trigger] q1[k]) as int] as int) <= bfs_base(h1, q1, s1) + 1 by {
        if k < s0.held {
            assert(q1[k] == q0[k]);
            assert(q0[k] as int != h);
            assert(h1[q0[k] as int] == h0[q0[k] as int]);
            assert((h0[q0[k] as int] as int) <= bfs_base(h0, q0, s0) + 1);
        }
    }
    assert forall|v: int| 0 <= v < n && (#[trigger] m1[v]) == FOUND implies exists|k: int|
        s1.settled <= k < s1.held && (#[trigger] q1[k]) as int == v by {
        if v == h {
            assert(q1[s0.held as int] as int == h);
        } else {
            let k = choose|k: int| s0.settled <= k < s0.held && (#[trigger] q0[k]) as int == v;
            assert(q1[k] == q0[k]);
        }
    }
    assert forall|a: int, b: int| #![trigger q1[a], q1[b]] 0 <= a <= b < s1.held implies h1[q1[a]
        as int] <= h1[q1[b] as int] by {
        if b == s0.held && a < b {
            assert(q1[a] == q0[a]);
            assert(q0[a] as int != h);
            assert(h1[q0[a] as int] == h0[q0[a] as int]);
            assert((h0[q0[a] as int] as int) <= bfs_base(h0, q0, s0) + 1);
        } else if b < s0.held {
            assert(q1[a] == q0[a] && q1[b] == q0[b]);
            assert(q0[a] as int != h && q0[b] as int != h);
            assert(h0[q0[a] as int] <= h0[q0[b] as int]);
        }
    }
    assert forall|a: int, b: int| #![trigger q1[a], q1[b]] 0 <= a < b < s1.held implies q1[a]
        != q1[b] by {
        if b == s0.held {
            assert(q1[a] == q0[a]);
        } else {
            assert(q1[a] == q0[a] && q1[b] == q0[b]);
        }
    }
    assert forall|k: int| 0 <= k < s1.held implies ((#[trigger] q1[k]) as int) < n by {}
    assert forall|k: int| 0 <= k < s1.held implies m1[(#[trigger] q1[k]) as int] == (if k < s1.settled {
        SETTLED
    } else {
        FOUND
    }) by {
        if k < s0.held {
            assert(q1[k] == q0[k]);
        }
    }
}

/// A queue whose marks, counts and bounds a step leaves as they are.
pub proof fn lemma_bfs_queue_same(m0: Seq<u8>, h0: Seq<u32>, q0: Seq<u32>, s0: Search, s1: Search)
    requires
        bfs_queue(m0, h0, q0, s0),
        s1.held == s0.held,
        s1.settled == s0.settled,
    ensures
        bfs_queue(m0, h0, q0, s1),
{
    reveal(bfs_queue);
    assert(bfs_base(h0, q0, s1) == bfs_base(h0, q0, s0));
}

/// The end of a row of breadth-first search keeps its invariant and lowers its
/// measure.
pub proof fn lemma_bfs_row_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0),
        bfs_moved(start, heads, ranks, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1),
        ending(s0),
    ensures
        bfs_inv(start, tails, heads, ranks, roots, m1, h1, p1, v1, f1, q1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(bfs_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    let l0 = level(h0);
    lemma_rows_make_a_graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_marks_are_valid(g, r, false, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    let u = s0.vertex as int;
    assert forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u implies i < s0.at by {
        assert(g.tail[i] == tails[i] as int);
        assert(start[tails[i] as int] <= i < start[tails[i] as int + 1]);
    }
    lemma_row_ends(g, r, false, m0, l0, p0, v0, f0, u, s0.at as int);
    lemma_bfs_queue_same(m0, h0, q0, s0, s1);
}

/// The next vertex of the queue settled keeps breadth-first search's invariant
/// and lowers its measure.
pub proof fn lemma_bfs_settles(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0),
        bfs_moved(start, heads, ranks, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1),
        s0.vertex == NONE,
        s0.settled < s0.held,
    ensures
        bfs_inv(start, tails, heads, ranks, roots, m1, h1, p1, v1, f1, q1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(bfs_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    let l0 = level(h0);
    lemma_rows_make_a_graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_marks_are_valid(g, r, false, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    reveal(bfs_queue);
    let u = q0[s0.settled as int] as int;
    assert(rises_at(start, u));
    assert forall|v: int| 0 <= v < n && (#[trigger] m0[v]) == FOUND implies !spec::below(l0[v], l0[u]) by {
        let k = choose|k: int| s0.settled <= k < s0.held && (#[trigger] q0[k]) as int == v;
        assert(h0[q0[s0.settled as int] as int] <= h0[q0[k] as int]);
    }
    assert forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u implies start[u] <= i by {
        assert(g.tail[i] == tails[i] as int);
        assert(start[tails[i] as int] <= i);
    }
    lemma_settled_state(g, r, false, m0, l0, h0, p0, v0, f0, u, start[u] as int);
    lemma_unscanned_update(start, m0, n, u, SETTLED);
    lemma_tally_update(m0, n, UNSEEN, u, SETTLED);
    assert forall|k: int| 0 <= k < s1.held implies m1[(#[trigger] q1[k]) as int] == (if k < s1.settled {
        SETTLED
    } else {
        FOUND
    }) by {
        if k != s0.settled as int {
            assert(q0[k] != q0[s0.settled as int]);
        }
    }
    assert forall|v: int| 0 <= v < n && (#[trigger] m1[v]) == FOUND implies exists|k: int|
        s1.settled <= k < s1.held && (#[trigger] q1[k]) as int == v by {
        let k = choose|k: int| s0.settled <= k < s0.held && (#[trigger] q0[k]) as int == v;
        assert(k != s0.settled as int);
    }
    assert forall|k: int| 0 <= k < s1.held implies (h1[(#[trigger] q1[k]) as int] as int) <= bfs_base(
        h1,
        q1,
        s1,
    ) + 1 by {
        assert((h0[q0[k] as int] as int) <= bfs_base(h0, q0, s0) + 1);
        if s0.settled > 0 {
            assert(h0[q0[s0.settled - 1] as int] <= h0[q0[s0.settled as int] as int]);
        }
    }
    assert(bfs_queue(m1, h1, q1, s1));
}

/// One step of breadth-first search keeps its invariant and lowers its
/// measure.
pub proof fn lemma_bfs_moves(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0),
        bfs_moved(start, heads, ranks, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1),
        !bfs_resting(s0),
    ensures
        bfs_inv(start, tails, heads, ranks, roots, m1, h1, p1, v1, f1, q1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    if scanning(s0) {
        lemma_bfs_scans(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1);
    } else if ending(s0) {
        lemma_bfs_row_ends(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1);
    } else {
        lemma_bfs_settles(start, tails, heads, ranks, roots, m0, h0, p0, v0, f0, q0, s0, m1, h1, p1, v1, f1, q1, s1);
    }
}

/// What breadth-first search's seeding keeps true between its steps: `k` roots
/// read, each a vertex found with no arc, queued, and nothing else found.
#[verifier::opaque]
pub open spec fn bfs_seeding(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k: int,
    mark: Seq<u8>,
    hops: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
) -> bool {
    let n = mark.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    &&& 0 <= k <= roots.len()
    &&& n == start.len() - 1
    &&& n < NONE
    &&& hops.len() == n
    &&& queue.len() == n
    &&& s.vertex == NONE
    &&& s.settled == 0
    &&& s.found == s.held
    &&& s.work.scanned == 0
    &&& s.work.moves == 0
    &&& s.held as int == n - tally(mark, n, UNSEEN)
    &&& forall|v: int|
        0 <= v < n ==> (#[trigger] mark[v] == UNSEEN || (mark[v] == FOUND && spec::is_root(g, r, v) && hops[v]
            == 0))
    &&& forall|j: int| 0 <= j < k && (roots[j] as int) < n ==> mark[(#[trigger] roots[j]) as int] != UNSEEN
    &&& bfs_queue(mark, hops, queue, s)
}

/// Breadth-first search's seeding begins with every vertex unseen.
pub proof fn lemma_bfs_seeding_begins(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    hops: Seq<u32>,
    queue: Seq<u32>,
)
    requires
        rows(start, tails, heads),
        mark.len() == start.len() - 1,
        hops.len() == mark.len(),
        queue.len() == mark.len(),
        forall|v: int| 0 <= v < mark.len() ==> #[trigger] mark[v] == UNSEEN,
    ensures
        bfs_seeding(start, tails, heads, ranks, roots, 0, mark, hops, queue, begun_spec()),
{
    reveal(bfs_seeding);
    reveal(bfs_queue);
    lemma_tally_all(mark, mark.len() as int, UNSEEN);
}

/// What breadth-first search's seeding gives the step it takes.
pub proof fn lemma_bfs_seeding_ready(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k: int,
    mark: Seq<u8>,
    hops: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
)
    requires
        bfs_seeding(start, tails, heads, ranks, roots, k, mark, hops, queue, s),
    ensures
        0 <= k <= roots.len(),
        mark.len() < NONE,
        hops.len() == mark.len(),
        queue.len() == mark.len(),
        s.found == s.held,
        forall|v: int| 0 <= v < mark.len() && mark[v] == UNSEEN ==> (s.held as int) < mark.len(),
{
    reveal(bfs_seeding);
    let n = mark.len() as int;
    lemma_tally_bounds(mark, n, UNSEEN);
    assert forall|v: int| 0 <= v < mark.len() && mark[v] == UNSEEN implies (s.held as int) < mark.len() by {
        lemma_tally_holds(mark, n, UNSEEN, v);
    }
}

/// One root read keeps breadth-first search's seeding.
pub proof fn lemma_bfs_seeding_moves(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k0: int,
    m0: Seq<u8>,
    h0: Seq<u32>,
    q0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    h1: Seq<u32>,
    q1: Seq<u32>,
    s1: Search,
)
    requires
        bfs_seeding(start, tails, heads, ranks, roots, k0, m0, h0, q0, s0),
        k0 < roots.len(),
        ({
            let x = roots[k0] as int;
            if x < m0.len() && m0[x] == UNSEEN {
                &&& m1 == m0.update(x, FOUND)
                &&& h1 == h0.update(x, 0u32)
                &&& q1 == q0.update(s0.held as int, x as u32)
                &&& s1 == grown(s0)
            } else {
                &&& m1 == m0
                &&& h1 == h0
                &&& q1 == q0
                &&& s1 == s0
            }
        }),
    ensures
        bfs_seeding(start, tails, heads, ranks, roots, k0 + 1, m1, h1, q1, s1),
{
    reveal(bfs_seeding);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    let x = roots[k0] as int;
    if x < n && m0[x] == UNSEEN {
        reveal(bfs_queue);
        lemma_tally_update(m0, n, UNSEEN, x, FOUND);
        lemma_tally_bounds(m0, n, UNSEEN);
        lemma_tally_holds(m0, n, UNSEEN, x);
        assert(spec::is_root(g, r, x)) by {
            assert(r[k0] == x);
        }
        assert forall|kk: int| 0 <= kk < s0.held implies (#[trigger] q0[kk]) as int != x by {}
        assert forall|v: int| 0 <= v < n && (#[trigger] m1[v]) == FOUND implies exists|kk: int|
            s1.settled <= kk < s1.held && (#[trigger] q1[kk]) as int == v by {
            if v == x {
                assert(q1[s0.held as int] as int == x);
            } else {
                let kk = choose|kk: int| s0.settled <= kk < s0.held && (#[trigger] q0[kk]) as int == v;
                assert(q1[kk] == q0[kk]);
            }
        }
        assert forall|a: int, b: int| #![trigger q1[a], q1[b]] 0 <= a < b < s1.held implies q1[a] != q1[b] by {
            if b == s0.held {
                assert(q1[a] == q0[a]);
            } else {
                assert(q1[a] == q0[a] && q1[b] == q0[b]);
            }
        }
        assert forall|a: int, b: int| #![trigger q1[a], q1[b]] 0 <= a <= b < s1.held implies h1[q1[a] as int]
            <= h1[q1[b] as int] by {
            if a < s0.held {
                assert(q1[a] == q0[a]);
            }
            if b < s0.held {
                assert(q1[b] == q0[b]);
            }
        }
        assert forall|kk: int| 0 <= kk < s1.held implies (h1[(#[trigger] q1[kk]) as int] as int) <= bfs_base(
            h1,
            q1,
            s1,
        ) + 1 by {
            if kk < s0.held {
                assert(q1[kk] == q0[kk]);
            }
        }
        assert forall|kk: int| 0 <= kk < s1.held implies ((#[trigger] q1[kk]) as int) < n by {
            if kk < s0.held {
                assert(q1[kk] == q0[kk]);
            }
        }
        assert forall|kk: int| 0 <= kk < s1.held implies m1[(#[trigger] q1[kk]) as int] == (if kk < s1.settled {
            SETTLED
        } else {
            FOUND
        }) by {
            if kk < s0.held {
                assert(q1[kk] == q0[kk]);
            }
        }
        assert(bfs_queue(m1, h1, q1, s1));
    }
}

/// Every root read: breadth-first search stands with every root found at zero,
/// nothing settled and every arc to scan.
pub proof fn lemma_bfs_begins(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
)
    requires
        rows(start, tails, heads),
        ranks.len() == tails.len(),
        parent.len() == mark.len(),
        through.len() == mark.len(),
        first.len() == mark.len(),
        bfs_seeding(start, tails, heads, ranks, roots, roots.len() as int, mark, hops, queue, s),
    ensures
        bfs_inv(start, tails, heads, ranks, roots, mark, hops, parent, through, first, queue, s),
{
    reveal(bfs_seeding);
    reveal(bfs_inv);
    let n = mark.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    assert forall|v: int| #[trigger] spec::is_root(g, r, v) implies mark[v] != UNSEEN by {
        let j = choose|j: int| 0 <= j < r.len() && r[j] == v;
        assert(roots[j] as int == v);
    }
    assert forall|v: int| 0 <= v < g.n implies (#[trigger] mark[v] == UNSEEN || (mark[v] == FOUND
        && spec::is_root(g, r, v) && level(hops)[v] == (0int, 0int))) by {}
    lemma_search_begins(g, r, false, mark, level(hops), parent, through, first);
    assert forall|v: int| 0 <= v < n implies #[trigger] mark[v] != SETTLED by {}
    lemma_unscanned_all(start, mark, n);
}

/// Breadth-first search over: what its checked caller ensures.
pub proof fn lemma_bfs_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    queue: Seq<u32>,
    s: Search,
)
    requires
        bfs_inv(start, tails, heads, ranks, roots, mark, hops, parent, through, first, queue, s),
        bfs_resting(s),
    ensures
        ({
            let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
            let r = numbers(roots);
            &&& forall|v: int| 0 <= v < g.n ==> (#[trigger] mark[v] == SETTLED) == spec::reached(g, r, v)
            &&& forall|v: int| 0 <= v < g.n ==> #[trigger] spec::reach(g, r)[v] == spec::reached(g, r, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> (0int, hops[v] as int) == spec::label_of(
                    g,
                    r,
                    false,
                    v,
                )
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED && !spec::is_root(g, r, v) ==> spec::is_parent(
                    g,
                    r,
                    false,
                    v,
                    parent[v] as int,
                    through[v] as int,
                )
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> number(first[v]) == spec::first(g, r, false, v)
        }),
        s.work.scanned as int <= tails.len(),
        s.work.moves == 0,
{
    reveal(bfs_inv);
    reveal(bfs_queue);
    let n = mark.len() as int;
    let g = graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    let r = numbers(roots);
    let lab = level(hops);
    lemma_rows_make_a_graph(start, tails, heads, zeros(tails.len()), numbers(ranks));
    assert forall|v: int| 0 <= v < g.n implies #[trigger] mark[v] != FOUND by {}
    lemma_search_ends(g, r, false, mark, lab, parent, through, first);
    spec::lemma_reach_is_the_least_fixed_point(g, r);
    assert forall|u: int| 0 <= u < n implies #[trigger] rises_at(start, u) by {}
    lemma_unscanned_bounds(start, mark, n);
}

/// Breadth-first search from `roots`, as the driver `super::breadth_first`
/// runs it: the vertices it settles are those reached, the least fixed point
/// of `reach_step`; each one's count of arcs is its least, and its parent, via
/// and first are the specification's (C1); and it scans each arc at most once
/// (C8).
#[verifier::loop_isolation(false)]
#[allow(clippy::too_many_arguments)]
fn breadth_first_is_the_specification(
    start: &[u32],
    tails: Ghost<Seq<u32>>,
    heads: &[u32],
    ranks: &[u32],
    roots: &[u32],
    mark: &mut [u8],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    first: &mut [u32],
    queue: &mut [u32],
) -> (work: GraphWork)
    requires
        rows(start@, tails@, heads@),
        ranks@.len() == tails@.len(),
        old(mark)@.len() == start@.len() - 1,
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        old(first)@.len() == old(mark)@.len(),
        old(queue)@.len() == old(mark)@.len(),
    ensures
        ({
            let g = graph(start@, tails@, heads@, zeros(tails@.len()), numbers(ranks@));
            let r = numbers(roots@);
            &&& forall|v: int|
                0 <= v < g.n ==> (#[trigger] final(mark)@[v] == SETTLED) == spec::reached(g, r, v)
            &&& forall|v: int| 0 <= v < g.n ==> #[trigger] spec::reach(g, r)[v] == spec::reached(g, r, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED ==> (0int, final(hops)@[v] as int)
                    == spec::label_of(g, r, false, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED && !spec::is_root(g, r, v)
                    ==> spec::is_parent(g, r, false, v, final(parent)@[v] as int, final(through)@[v] as int)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED ==> number(final(first)@[v])
                    == spec::first(g, r, false, v)
        }),
        work.scanned as int <= tails@.len(),
        work.moves == 0,
{
    let ghost n = mark@.len() as int;
    let mut k: usize = 0;
    loop
        invariant
            k <= mark@.len(),
            mark@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] mark@[v] == UNSEEN,
        decreases mark@.len() - k,
    {
        if !clear_step(&mut k, &mut *mark) {
            break;
        }
    }
    let mut search = begun();
    let mut k: usize = 0;
    proof {
        lemma_bfs_seeding_begins(start@, tails@, heads@, ranks@, roots@, mark@, hops@, queue@);
    }
    loop
        invariant
            mark@.len() == n,
            parent@.len() == n,
            through@.len() == n,
            first@.len() == n,
            bfs_seeding(start@, tails@, heads@, ranks@, roots@, k as int, mark@, hops@, queue@, search),
        decreases roots@.len() - k,
    {
        let ghost (m0, h0, q0, s0, k0) = (mark@, hops@, queue@, search, k as int);
        proof {
            lemma_bfs_seeding_ready(start@, tails@, heads@, ranks@, roots@, k as int, mark@, hops@, queue@, search);
        }
        if !bfs_seed_step(&mut k, roots, &mut *mark, &mut *hops, &mut *parent, &mut *through, &mut *queue, &mut search) {
            break;
        }
        proof {
            lemma_bfs_seeding_moves(
                start@, tails@, heads@, ranks@, roots@, k0, m0, h0, q0, s0, mark@, hops@, queue@, search,
            );
        }
    }
    proof {
        lemma_bfs_begins(start@, tails@, heads@, ranks@, roots@, mark@, hops@, parent@, through@, first@, queue@, search);
    }
    loop
        invariant
            bfs_inv(start@, tails@, heads@, ranks@, roots@, mark@, hops@, parent@, through@, first@, queue@, search),
            mark@.len() == n,
        decreases measure(search, tails@.len() as int, n),
    {
        let ghost (m0, h0, p0, v0, f0, q0, s0) = (mark@, hops@, parent@, through@, first@, queue@, search);
        proof {
            lemma_bfs_ready(start@, tails@, heads@, ranks@, roots@, mark@, hops@, parent@, through@, first@, queue@, search);
        }
        if !bfs_step(start, heads, ranks, &mut *mark, &mut *hops, &mut *parent, &mut *through, &mut *first, &mut *queue, &mut search) {
            break;
        }
        proof {
            lemma_bfs_moves(
                start@, tails@, heads@, ranks@, roots@, m0, h0, p0, v0, f0, q0, s0, mark@, hops@, parent@,
                through@, first@, queue@, search,
            );
        }
    }
    proof {
        lemma_bfs_ends(start@, tails@, heads@, ranks@, roots@, mark@, hops@, parent@, through@, first@, queue@, search);
    }
    search.work
}

/// A sum of a settled label and one arc's weight fits 128 bits.
pub proof fn lemma_a_sum_fits(d: int, w: int, n: int)
    requires
        0 <= d <= (n - 1) * u64::MAX,
        0 <= w <= u64::MAX,
        1 <= n <= u32::MAX,
    ensures
        d + w <= n * u64::MAX,
        d + w <= u128::MAX,
{
    assert(d + w <= n * u64::MAX) by (nonlinear_arith)
        requires
            d <= (n - 1) * u64::MAX,
            w <= u64::MAX,
    ;
    assert(n * u64::MAX <= u32::MAX * u64::MAX) by (nonlinear_arith)
        requires
            n <= u32::MAX,
    ;
}

/// A budget that grows by a count grows by that count of heights.
pub proof fn lemma_budget(a: int, b: int, h: int)
    requires
        a <= b,
        h >= 0,
    ensures
        a * h <= b * h,
        (a + 1) * h == a * h + h,
        (a + 2) * h == a * h + h + h,
{
    assert(a * h <= b * h) by (nonlinear_arith)
        requires
            a <= b,
            h >= 0,
    ;
    assert((a + 1) * h == a * h + h) by (nonlinear_arith);
    assert((a + 2) * h == a * h + h + h) by (nonlinear_arith);
}

/// A vertex in no heap leaves the heap room for it.
pub proof fn lemma_a_heap_has_room_for(heap: Seq<u32>, pos: Seq<u32>, held: int, v: int)
    requires
        heap_shaped(heap, pos, held, pos.len() as int),
        0 <= v < pos.len(),
        pos[v] == NONE,
    ensures
        held < pos.len(),
{
    let s = Seq::new((held + 1) as nat, |k: int| if k < held { heap[k] as int } else { v });
    assert forall|k: int| 0 <= k < s.len() implies 0 <= #[trigger] s[k] < pos.len() by {}
    assert forall|a: int, b: int| #![trigger s[a], s[b]] 0 <= a < b < s.len() implies s[a] != s[b] by {
        assert(pos[heap[a] as int] as int == a);
        if b < held {
            assert(pos[heap[b] as int] as int == b);
        }
    }
    spec::lemma_distinct_within(s, pos.len() as nat);
}

/// A vertex not found is in no heap, and the heap has room for it.
pub proof fn lemma_a_heap_has_room(heap: Seq<u32>, pos: Seq<u32>, mark: Seq<u8>, held: int, v: int)
    requires
        heap_shaped(heap, pos, held, mark.len() as int),
        forall|w: int| 0 <= w < mark.len() ==> (#[trigger] pos[w] != NONE) == (mark[w] == FOUND),
        0 <= v < mark.len(),
        mark[v] == UNSEEN,
    ensures
        pos[v] == NONE,
        held < mark.len(),
{
    lemma_a_heap_has_room_for(heap, pos, held, v);
}

/// The heap holds the vertices found, after a vertex is found and put in it,
/// or settled and taken out.
pub proof fn lemma_membership_follows(p0: Seq<u32>, p1: Seq<u32>, m0: Seq<u8>, m1: Seq<u8>, v: int, x: u8)
    requires
        p0.len() == m0.len(),
        0 <= v < m0.len(),
        forall|w: int| 0 <= w < m0.len() ==> (#[trigger] p0[w] != NONE) == (m0[w] == FOUND),
        m1 == m0.update(v, x),
        (x == FOUND && joined(p0, p1, v)) || (x == SETTLED && left_out(p0, p1, v)),
    ensures
        forall|w: int| 0 <= w < m1.len() ==> (#[trigger] p1[w] != NONE) == (m1[w] == FOUND),
{
    assert forall|w: int| 0 <= w < m1.len() implies (#[trigger] p1[w] != NONE) == (m1[w] == FOUND) by {
        assert(p0[w] != NONE <==> m0[w] == FOUND);
    }
}

/// A heap of vertex numbers alone, by their numbers.
pub open spec fn unkeyed(heap: Seq<u32>, held: int) -> bool {
    ordered(heap, held, false, Seq::<u128>::empty(), Seq::<u32>::empty())
}

/// No vertex of a heap of numbers has a lower number than its first.
pub open spec fn unkeyed_first(heap: Seq<u32>, held: int) -> bool {
    first_of_heap(heap, held, false, Seq::<u128>::empty(), Seq::<u32>::empty())
}

/// A heap of numbers reads no label, whatever labels it is given.
pub proof fn lemma_unkeyed_is_any(heap: Seq<u32>, held: int)
    ensures
        forall|d: Seq<u128>, h: Seq<u32>| #[trigger] ordered(heap, held, false, d, h) == unkeyed(heap, held),
{
    assert forall|d: Seq<u128>, h: Seq<u32>| #[trigger] ordered(heap, held, false, d, h) == unkeyed(heap, held) by {
        assert forall|k: int| in_order(heap, false, d, h, k) == in_order(
            heap,
            false,
            Seq::<u128>::empty(),
            Seq::<u32>::empty(),
            k,
        ) by {}
        if ordered(heap, held, false, d, h) {
            assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(
                heap,
                false,
                Seq::<u128>::empty(),
                Seq::<u32>::empty(),
                k,
            ) by {
                assert(in_order(heap, false, d, h, k));
            }
        }
        if unkeyed(heap, held) {
            assert forall|k: int| 0 < k < held && k != -1 implies #[trigger] in_order(heap, false, d, h, k) by {
                assert(in_order(heap, false, Seq::<u128>::empty(), Seq::<u32>::empty(), k));
            }
        }
    }
}

/// The first of a heap of numbers reads no label either.
pub proof fn lemma_unkeyed_first_is_any(heap: Seq<u32>, held: int)
    ensures
        forall|d: Seq<u128>, h: Seq<u32>| #[trigger] first_of_heap(heap, held, false, d, h) == unkeyed_first(
            heap,
            held,
        ),
{
    assert forall|d: Seq<u128>, h: Seq<u32>| #[trigger] first_of_heap(heap, held, false, d, h)
        == unkeyed_first(heap, held) by {
        if first_of_heap(heap, held, false, d, h) {
            assert forall|k: int| 0 <= k < held implies #[trigger] after_place(
                heap,
                false,
                Seq::<u128>::empty(),
                Seq::<u32>::empty(),
                k,
                0,
            ) by {
                assert(after_place(heap, false, d, h, k, 0));
            }
        }
        if unkeyed_first(heap, held) {
            assert forall|k: int| 0 <= k < held implies #[trigger] after_place(heap, false, d, h, k, 0) by {
                assert(after_place(heap, false, Seq::<u128>::empty(), Seq::<u32>::empty(), k, 0));
            }
        }
    }
}

/// What Dijkstra's algorithm keeps true between its steps. Opaque, as
/// [`searching`] is.
#[verifier::opaque]
pub open spec fn dijkstra_inv(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
) -> bool {
    let n = mark.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    &&& rows(start, tails, heads)
    &&& ranks.len() == tails.len()
    &&& weights.len() == tails.len()
    &&& start.len() == n + 1
    &&& dist.len() == n
    &&& hops.len() == n
    &&& parent.len() == n
    &&& through.len() == n
    &&& first.len() == n
    &&& searching(
        g,
        numbers(roots),
        true,
        mark,
        labels(dist, hops),
        parent,
        through,
        first,
        cursor_of(s),
        cursor_at(s),
    )
    &&& heap_shaped(heap, pos, s.held as int, n)
    &&& ordered(heap, s.held as int, true, dist, hops)
    &&& forall|v: int| 0 <= v < n ==> (#[trigger] pos[v] != NONE) == (mark[v] == FOUND)
    &&& s.found as int == n - tally(mark, n, UNSEEN)
    &&& s.settled as int == tally(mark, n, SETTLED)
    &&& s.held + s.settled == s.found
    &&& s.vertex != NONE ==> start[s.vertex as int] <= s.at <= s.end && s.end == start[s.vertex as int + 1]
    &&& s.work.scanned as int + unscanned(start, mark, n) + rest_of_row(s) == tails.len()
    &&& (s.work.moves as int) <= (s.found as int + s.work.scanned as int + s.settled as int) * height(n)
}

/// A settled label's sum is at most the largest weight for each arc of a path.
pub proof fn lemma_settled_sum(g: spec::Graph, roots: Seq<int>, v: int)
    requires
        spec::well_formed(g),
        spec::reached(g, roots, v),
        forall|i: int| 0 <= i < g.head.len() ==> #[trigger] g.weight[i] <= u64::MAX,
    ensures
        spec::label_of(g, roots, true, v).0 <= (g.n - 1) * u64::MAX,
{
    spec::lemma_a_least_walk_is_a_path(g, roots, true, v);
    let p = choose|p: Seq<int>| #[trigger] spec::walk_to(g, roots, p, v) && spec::label(g, true, p)
        == spec::label_of(g, roots, true, v) && p.len() < g.n;
    spec::lemma_walk_in_range(g, roots, p, v);
    spec::lemma_label_bounds(g, true, p, u64::MAX as int);
    assert(p.len() * u64::MAX <= (g.n - 1) * u64::MAX) by (nonlinear_arith)
        requires
            p.len() <= g.n - 1,
    ;
}

/// What Dijkstra's invariant gives the step it takes.
pub proof fn lemma_dijkstra_ready(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, mark, dist, hops, parent, through, first, heap, pos, s),
    ensures
        search_shaped(start, heads, ranks, mark, s),
        weights.len() == heads.len(),
        heap_shaped(heap, pos, s.held as int, mark.len() as int),
        ordered(heap, s.held as int, true, dist, hops),
        dist.len() == mark.len(),
        hops.len() == mark.len(),
        parent.len() == mark.len(),
        through.len() == mark.len(),
        first.len() == mark.len(),
        forall|v: int| 0 <= v < mark.len() ==> (#[trigger] pos[v] != NONE) == (mark[v] == FOUND),
        s.vertex != NONE ==> (hops[s.vertex as int] as int) < mark.len() && (dist[s.vertex as int] as int)
            <= (mark.len() - 1) * u64::MAX,
        s.found < NONE,
        s.settled < NONE,
        s.work.moves as int + height(mark.len() as int) < u64::MAX,
        forall|v: int|
            0 <= v < mark.len() && mark[v] == FOUND && hops[v] != 0 ==> ((#[trigger] parent[v]) as int)
                < mark.len(),
        s.work.scanned as int <= tails.len(),
        s.settled as int <= mark.len(),
        mark.len() == start.len() - 1,
        (s.work.moves as int) <= (2 * mark.len() + tails.len()) * height(mark.len() as int),
{
    reveal(dijkstra_inv);
    let n = mark.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let (r, lab) = (numbers(roots), labels(dist, hops));
    lemma_rows_make_a_graph(start, tails, heads, widths(weights), numbers(ranks));
    lemma_marks_are_valid(g, r, true, mark, lab, parent, through, first, cursor_of(s), cursor_at(s));
    lemma_tally_bounds(mark, n, UNSEEN);
    lemma_tally_bounds(mark, n, SETTLED);
    assert forall|u: int| 0 <= u < n implies #[trigger] rises_at(start, u) by {}
    lemma_unscanned_bounds(start, mark, n);
    assert forall|u: int| 0 <= u < start.len() implies ((#[trigger] start[u]) as int) <= heads.len() by {
        lemma_start_rises(start, u, start.len() - 1);
    }
    if s.vertex != NONE {
        let v = s.vertex as int;
        lemma_settled_label(g, r, true, mark, lab, parent, through, first, cursor_of(s), cursor_at(s), v);
        lemma_settled_sum(g, r, v);
        lemma_start_rises(start, v + 1, start.len() - 1);
    }
    assert forall|v: int| 0 <= v < mark.len() && mark[v] == FOUND && hops[v] != 0 implies (
    (#[trigger] parent[v]) as int) < mark.len() by {
        assert(lab[v].1 == hops[v] as int);
        lemma_parent_is_a_vertex(g, r, true, mark, lab, parent, through, first, cursor_of(s), cursor_at(s), v);
    }
    lemma_height_of_a_heap_of_numbers(n);
    let h = height(n);
    lemma_budget(s.found as int + s.work.scanned as int + s.settled as int, 2 * n + tails.len(), h);
    assert((2 * n + tails.len()) * h + h < u64::MAX) by (nonlinear_arith)
        requires
            0 <= n <= u32::MAX,
            0 <= tails.len() <= u32::MAX,
            0 <= h <= 32,
    ;
}

/// An arc scanned by Dijkstra's algorithm keeps its invariant and lowers its
/// measure.
pub proof fn lemma_dijkstra_scans(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0),
        dijkstra_moved(
            start, heads, weights, ranks, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1,
            s1,
        ),
        scanning(s0),
    ensures
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m1, d1, h1, p1, v1, f1, e1, o1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(dijkstra_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let l0 = labels(d0, h0);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, widths(weights), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_tally_bounds(m0, n, SETTLED);
    lemma_marks_are_valid(g, r, true, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = s0.found as int + s0.work.scanned as int + s0.settled as int;
    lemma_budget(budget, budget + 2, hh);
    let u = s0.vertex as int;
    let at = s0.at as int;
    lemma_start_rises(start, u + 1, start.len() - 1);
    lemma_row(start, tails, heads, u, at);
    assert(g.tail[at] == u);
    let h = head_of(heads, s0);
    assert(g.head[at] == h);
    assert(g.rank[at] == ranks[at] as int);
    assert(g.weight[at] == weights[at] as int);
    lemma_settled_label(g, r, true, m0, l0, p0, v0, f0, u, at, u);
    lemma_settled_sum(g, r, u);
    let sum = d0[u] + weights[at];
    let count = h0[u] + 1;
    lemma_a_sum_fits(d0[u] as int, weights[at] as int, n);
    assert(spec::extend(l0[u], g, true, at) == (sum as int, count as int));
    let here = h < n && m0[h] != SETTLED;
    if here && m0[h] == UNSEEN {
        lemma_scan_finds(g, r, true, m0, l0, p0, v0, f0, u, at);
        assert(labels(d1, h1) =~= l0.update(h, (sum as int, count as int)));
        lemma_tally_update(m0, n, UNSEEN, h, FOUND);
        lemma_tally_update(m0, n, SETTLED, h, FOUND);
        lemma_unscanned_update(start, m0, n, h, FOUND);
    } else if here && (sum < d0[h] || (sum == d0[h] && count < h0[h])) {
        lemma_scan_lowers_or_wins(g, r, true, m0, l0, p0, v0, f0, u, at);
        assert(labels(d1, h1) =~= l0.update(h, (sum as int, count as int)));
    } else if here && sum == d0[h] && count == h0[h] && !spec::not_after(
        (p0[h] as int, v0[h] as int),
        (u, ranks[at] as int),
    ) {
        lemma_scan_lowers_or_wins(g, r, true, m0, l0, p0, v0, f0, u, at);
        assert(l0.update(h, (sum as int, count as int)) =~= l0);
    } else {
        if h < n && m0[h] == SETTLED {
            lemma_a_settled_head_takes_no_lower(g, r, true, m0, l0, p0, v0, f0, u, at, at);
        }
        lemma_scan_keeps(g, r, true, m0, l0, p0, v0, f0, u, at);
    }
}

/// The end of a row of Dijkstra's algorithm keeps its invariant and lowers
/// its measure.
pub proof fn lemma_dijkstra_row_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0),
        dijkstra_moved(
            start, heads, weights, ranks, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1,
            s1,
        ),
        ending(s0),
    ensures
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m1, d1, h1, p1, v1, f1, e1, o1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(dijkstra_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let l0 = labels(d0, h0);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, widths(weights), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_tally_bounds(m0, n, SETTLED);
    lemma_marks_are_valid(g, r, true, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = s0.found as int + s0.work.scanned as int + s0.settled as int;
    lemma_budget(budget, budget + 2, hh);
    let u = s0.vertex as int;
    assert forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u implies i < s0.at by {
        assert(g.tail[i] == tails[i] as int);
        assert(start[tails[i] as int] <= i < start[tails[i] as int + 1]);
    }
    lemma_row_ends(g, r, true, m0, l0, p0, v0, f0, u, s0.at as int);
}

/// The vertex the heap holds first, settled, keeps Dijkstra's invariant and
/// lowers its measure.
pub proof fn lemma_dijkstra_settles(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0),
        dijkstra_moved(
            start, heads, weights, ranks, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1,
            s1,
        ),
        s0.vertex == NONE,
        s0.held > 0,
    ensures
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m1, d1, h1, p1, v1, f1, e1, o1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    reveal(dijkstra_inv);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let l0 = labels(d0, h0);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, widths(weights), numbers(ranks));
    lemma_tally_bounds(m0, n, UNSEEN);
    lemma_tally_bounds(m0, n, SETTLED);
    lemma_marks_are_valid(g, r, true, m0, l0, p0, v0, f0, cursor_of(s0), cursor_at(s0));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = s0.found as int + s0.work.scanned as int + s0.settled as int;
    lemma_budget(budget, budget + 2, hh);
    let u = e0[0] as int;
    assert(o0[u] as int == 0);
    assert(m0[u] == FOUND);
    assert(rises_at(start, u));
    assert forall|v: int| 0 <= v < n && (#[trigger] m0[v]) == FOUND implies !spec::below(l0[v], l0[u]) by {
        assert(o0[v] != NONE);
        assert(after_place(e0, true, d0, h0, o0[v] as int, 0));
        assert(e0[o0[v] as int] as int == v);
    }
    assert forall|i: int| spec::is_arc(g, i) && #[trigger] g.tail[i] == u implies start[u] <= i by {
        assert(g.tail[i] == tails[i] as int);
        assert(start[tails[i] as int] <= i);
    }
    lemma_settled_state(g, r, true, m0, l0, h0, p0, v0, f0, u, start[u] as int);
    lemma_unscanned_update(start, m0, n, u, SETTLED);
    lemma_tally_update(m0, n, UNSEEN, u, SETTLED);
    lemma_tally_update(m0, n, SETTLED, u, SETTLED);
}

/// One step of Dijkstra's algorithm keeps its invariant and lowers its
/// measure.
pub proof fn lemma_dijkstra_moves(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    p0: Seq<u32>,
    v0: Seq<u32>,
    f0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    p1: Seq<u32>,
    v1: Seq<u32>,
    f1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0),
        dijkstra_moved(
            start, heads, weights, ranks, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1,
            s1,
        ),
        !(s0.vertex == NONE && s0.held == 0),
    ensures
        dijkstra_inv(start, tails, heads, weights, ranks, roots, m1, d1, h1, p1, v1, f1, e1, o1, s1),
        measure(s1, tails.len() as int, m0.len() as int) < measure(s0, tails.len() as int, m0.len() as int),
{
    if scanning(s0) {
        lemma_dijkstra_scans(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1, s1);
    } else if ending(s0) {
        lemma_dijkstra_row_ends(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1, s1);
    } else {
        lemma_dijkstra_settles(start, tails, heads, weights, ranks, roots, m0, d0, h0, p0, v0, f0, e0, o0, s0, m1, d1, h1, p1, v1, f1, e1, o1, s1);
    }
}

/// What Dijkstra's seeding keeps true between its steps: `k` roots read, each a
/// vertex found at zero with no arc and put in the heap, and nothing else
/// found.
#[verifier::opaque]
pub open spec fn dijkstra_seeding(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k: int,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
) -> bool {
    let n = mark.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    &&& 0 <= k <= roots.len()
    &&& n == start.len() - 1
    &&& n < NONE
    &&& dist.len() == n
    &&& hops.len() == n
    &&& s.vertex == NONE
    &&& s.settled == 0
    &&& s.found == s.held
    &&& s.work.scanned == 0
    &&& (s.work.moves as int) <= (s.found as int) * height(n)
    &&& s.found as int == n - tally(mark, n, UNSEEN)
    &&& tally(mark, n, SETTLED) == 0
    &&& heap_shaped(heap, pos, s.held as int, n)
    &&& ordered(heap, s.held as int, true, dist, hops)
    &&& forall|v: int| 0 <= v < n ==> (#[trigger] pos[v] != NONE) == (mark[v] == FOUND)
    &&& forall|v: int|
        0 <= v < n ==> (#[trigger] mark[v] == UNSEEN || (mark[v] == FOUND && spec::is_root(g, r, v) && dist[v]
            == 0 && hops[v] == 0))
    &&& forall|j: int| 0 <= j < k && (roots[j] as int) < n ==> mark[(#[trigger] roots[j]) as int] != UNSEEN
}

/// Dijkstra's seeding begins with every vertex unseen and the heap empty.
pub proof fn lemma_dijkstra_seeding_begins(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
)
    requires
        rows(start, tails, heads),
        mark.len() == start.len() - 1,
        dist.len() == mark.len(),
        hops.len() == mark.len(),
        heap.len() == mark.len(),
        pos.len() == mark.len(),
        forall|v: int| 0 <= v < mark.len() ==> #[trigger] mark[v] == UNSEEN,
        forall|v: int| 0 <= v < mark.len() ==> #[trigger] pos[v] == NONE,
    ensures
        dijkstra_seeding(start, tails, heads, weights, ranks, roots, 0, mark, dist, hops, heap, pos, begun_spec()),
{
    reveal(dijkstra_seeding);
    let n = mark.len() as int;
    lemma_tally_all(mark, n, UNSEEN);
    lemma_tally_none(mark, n, SETTLED);
    assert(heap_shaped(heap, pos, 0, n));
}

/// What Dijkstra's seeding gives the step it takes.
pub proof fn lemma_dijkstra_seeding_ready(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k: int,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
)
    requires
        dijkstra_seeding(start, tails, heads, weights, ranks, roots, k, mark, dist, hops, heap, pos, s),
    ensures
        0 <= k <= roots.len(),
        heap_shaped(heap, pos, s.held as int, mark.len() as int),
        ordered(heap, s.held as int, true, dist, hops),
        dist.len() == mark.len(),
        hops.len() == mark.len(),
        forall|v: int| 0 <= v < mark.len() ==> (#[trigger] pos[v] != NONE) == (mark[v] == FOUND),
        s.found < NONE,
        s.work.moves as int + height(mark.len() as int) < u64::MAX,
{
    reveal(dijkstra_seeding);
    let n = mark.len() as int;
    lemma_tally_bounds(mark, n, UNSEEN);
    lemma_height_of_a_heap_of_numbers(n);
    lemma_budget(s.found as int, n, height(n));
    assert(n * height(n) + height(n) < u64::MAX) by (nonlinear_arith)
        requires
            0 <= n <= u32::MAX,
            0 <= height(n) <= 32,
    ;
}

/// One root read keeps Dijkstra's seeding.
pub proof fn lemma_dijkstra_seeding_moves(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    k0: int,
    m0: Seq<u8>,
    d0: Seq<u128>,
    h0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    s0: Search,
    m1: Seq<u8>,
    d1: Seq<u128>,
    h1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    s1: Search,
)
    requires
        dijkstra_seeding(start, tails, heads, weights, ranks, roots, k0, m0, d0, h0, e0, o0, s0),
        k0 < roots.len(),
        heap_shaped(e1, o1, s1.held as int, m0.len() as int),
        ordered(e1, s1.held as int, true, d1, h1),
        forall|v: int| 0 <= v < m0.len() ==> (#[trigger] o1[v] != NONE) == (m1[v] == FOUND),
        ({
            let x = roots[k0] as int;
            if x < m0.len() && m0[x] == UNSEEN {
                &&& m1 == m0.update(x, FOUND)
                &&& d1 == d0.update(x, 0u128)
                &&& h1 == h0.update(x, 0u32)
                &&& s1.held == s0.held + 1
                &&& s1.found == s0.found + 1
                &&& s1.settled == s0.settled
                &&& s1.vertex == s0.vertex
                &&& s1.work.scanned == s0.work.scanned
                &&& s1.work.moves <= s0.work.moves + height(m0.len() as int)
            } else {
                &&& m1 == m0
                &&& d1 == d0
                &&& h1 == h0
                &&& s1 == s0
            }
        }),
    ensures
        dijkstra_seeding(start, tails, heads, weights, ranks, roots, k0 + 1, m1, d1, h1, e1, o1, s1),
{
    reveal(dijkstra_seeding);
    let n = m0.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let x = roots[k0] as int;
    lemma_height_of_a_heap_of_numbers(n);
    if x < n && m0[x] == UNSEEN {
        lemma_tally_update(m0, n, UNSEEN, x, FOUND);
        lemma_tally_update(m0, n, SETTLED, x, FOUND);
        assert(spec::is_root(g, r, x)) by {
            assert(r[k0] == x);
        }
        lemma_budget(s0.found as int, s0.found as int + 1, height(n));
    }
}

/// Every root read: Dijkstra's algorithm stands with every root found at
/// zero, nothing settled and every arc to scan.
pub proof fn lemma_dijkstra_begins(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
)
    requires
        rows(start, tails, heads),
        ranks.len() == tails.len(),
        weights.len() == tails.len(),
        parent.len() == mark.len(),
        through.len() == mark.len(),
        first.len() == mark.len(),
        dijkstra_seeding(start, tails, heads, weights, ranks, roots, roots.len() as int, mark, dist, hops, heap, pos, s),
    ensures
        dijkstra_inv(start, tails, heads, weights, ranks, roots, mark, dist, hops, parent, through, first, heap, pos, s),
{
    reveal(dijkstra_seeding);
    reveal(dijkstra_inv);
    let n = mark.len() as int;
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let lab = labels(dist, hops);
    assert forall|v: int| #[trigger] spec::is_root(g, r, v) implies mark[v] != UNSEEN by {
        let j = choose|j: int| 0 <= j < r.len() && r[j] == v;
        assert(roots[j] as int == v);
    }
    assert forall|v: int| 0 <= v < g.n implies (#[trigger] mark[v] == UNSEEN || (mark[v] == FOUND
        && spec::is_root(g, r, v) && lab[v] == (0int, 0int))) by {}
    lemma_search_begins(g, r, true, mark, lab, parent, through, first);
    assert forall|v: int| 0 <= v < n implies #[trigger] mark[v] != SETTLED by {}
    lemma_unscanned_all(start, mark, n);
}

/// Dijkstra's algorithm over: what its checked caller ensures.
pub proof fn lemma_dijkstra_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    weights: Seq<u64>,
    ranks: Seq<u32>,
    roots: Seq<u32>,
    mark: Seq<u8>,
    dist: Seq<u128>,
    hops: Seq<u32>,
    parent: Seq<u32>,
    through: Seq<u32>,
    first: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    s: Search,
)
    requires
        dijkstra_inv(start, tails, heads, weights, ranks, roots, mark, dist, hops, parent, through, first, heap, pos, s),
        s.vertex == NONE,
        s.held == 0,
    ensures
        ({
            let g = graph(start, tails, heads, widths(weights), numbers(ranks));
            let r = numbers(roots);
            &&& forall|v: int| 0 <= v < g.n ==> (#[trigger] mark[v] == SETTLED) == spec::reached(g, r, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> (dist[v] as int, hops[v] as int)
                    == spec::label_of(g, r, true, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED && !spec::is_root(g, r, v) ==> spec::is_parent(
                    g,
                    r,
                    true,
                    v,
                    parent[v] as int,
                    through[v] as int,
                )
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] mark[v] == SETTLED ==> number(first[v]) == spec::first(g, r, true, v)
        }),
        s.work.scanned as int <= tails.len(),
        (s.work.moves as int) <= (2 * (start.len() - 1) + tails.len()) * height(start.len() - 1),
{
    lemma_dijkstra_ready(start, tails, heads, weights, ranks, roots, mark, dist, hops, parent, through, first, heap, pos, s);
    reveal(dijkstra_inv);
    let g = graph(start, tails, heads, widths(weights), numbers(ranks));
    let r = numbers(roots);
    let lab = labels(dist, hops);
    lemma_rows_make_a_graph(start, tails, heads, widths(weights), numbers(ranks));
    assert forall|v: int| 0 <= v < g.n implies #[trigger] mark[v] != FOUND by {
        if mark[v] == FOUND {
            assert(pos[v] != NONE);
        }
    }
    lemma_search_ends(g, r, true, mark, lab, parent, through, first);
}

/// Dijkstra's algorithm from `roots`, as the driver `super::shortest_paths`
/// runs it: the vertices it settles are those reached; each one's sum and
/// count are its least label, and its parent, via and first are the
/// specification's (C1); it scans each arc at most once, and its heap moves
/// an element at most its height for each push, decrease and pop (C8).
#[verifier::loop_isolation(false)]
#[allow(clippy::too_many_arguments)]
fn shortest_paths_are_the_specification(
    start: &[u32],
    tails: Ghost<Seq<u32>>,
    heads: &[u32],
    weights: &[u64],
    ranks: &[u32],
    roots: &[u32],
    mark: &mut [u8],
    dist: &mut [u128],
    hops: &mut [u32],
    parent: &mut [u32],
    through: &mut [u32],
    first: &mut [u32],
    heap: &mut [u32],
    pos: &mut [u32],
) -> (work: GraphWork)
    requires
        rows(start@, tails@, heads@),
        ranks@.len() == tails@.len(),
        weights@.len() == tails@.len(),
        old(mark)@.len() == start@.len() - 1,
        old(dist)@.len() == old(mark)@.len(),
        old(hops)@.len() == old(mark)@.len(),
        old(parent)@.len() == old(mark)@.len(),
        old(through)@.len() == old(mark)@.len(),
        old(first)@.len() == old(mark)@.len(),
        old(heap)@.len() == old(mark)@.len(),
        old(pos)@.len() == old(mark)@.len(),
    ensures
        ({
            let g = graph(start@, tails@, heads@, widths(weights@), numbers(ranks@));
            let r = numbers(roots@);
            &&& forall|v: int|
                0 <= v < g.n ==> (#[trigger] final(mark)@[v] == SETTLED) == spec::reached(g, r, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED ==> (
                final(dist)@[v] as int,
                final(hops)@[v] as int,
            ) == spec::label_of(g, r, true, v)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED && !spec::is_root(g, r, v)
                    ==> spec::is_parent(g, r, true, v, final(parent)@[v] as int, final(through)@[v] as int)
            &&& forall|v: int|
                0 <= v < g.n && #[trigger] final(mark)@[v] == SETTLED ==> number(final(first)@[v])
                    == spec::first(g, r, true, v)
        }),
        work.scanned as int <= tails@.len(),
        (work.moves as int) <= (2 * (start@.len() - 1) + tails@.len()) * height(start@.len() - 1),
{
    let ghost n = mark@.len() as int;
    let mut k: usize = 0;
    loop
        invariant
            k <= mark@.len(),
            mark@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] mark@[v] == UNSEEN,
        decreases mark@.len() - k,
    {
        if !clear_step(&mut k, &mut *mark) {
            break;
        }
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= pos@.len(),
            pos@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] pos@[v] == NONE,
        decreases pos@.len() - k,
    {
        if !fill_step(&mut k, &mut *pos, NONE) {
            break;
        }
    }
    let mut search = begun();
    let mut k: usize = 0;
    proof {
        lemma_dijkstra_seeding_begins(
            start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, heap@, pos@,
        );
    }
    loop
        invariant
            mark@.len() == n,
            parent@.len() == n,
            through@.len() == n,
            first@.len() == n,
            dijkstra_seeding(
                start@, tails@, heads@, weights@, ranks@, roots@, k as int, mark@, dist@, hops@, heap@, pos@,
                search,
            ),
        decreases roots@.len() - k,
    {
        let ghost (m0, d0, h0, e0, o0, s0, k0) = (mark@, dist@, hops@, heap@, pos@, search, k as int);
        proof {
            lemma_dijkstra_seeding_ready(
                start@, tails@, heads@, weights@, ranks@, roots@, k as int, mark@, dist@, hops@, heap@, pos@,
                search,
            );
        }
        if !dijkstra_seed_step(&mut k, roots, &mut *mark, &mut *dist, &mut *hops, &mut *parent, &mut *through, &mut *heap, &mut *pos, &mut search) {
            break;
        }
        proof {
            lemma_dijkstra_seeding_moves(
                start@, tails@, heads@, weights@, ranks@, roots@, k0, m0, d0, h0, e0, o0, s0, mark@, dist@,
                hops@, heap@, pos@, search,
            );
        }
    }
    proof {
        lemma_dijkstra_begins(
            start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, parent@, through@, first@,
            heap@, pos@, search,
        );
    }
    loop
        invariant
            dijkstra_inv(
                start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, parent@, through@, first@,
                heap@, pos@, search,
            ),
            mark@.len() == n,
        decreases measure(search, tails@.len() as int, n),
    {
        let ghost (m0, d0, h0, p0, v0, f0, e0, o0, s0) = (
            mark@, dist@, hops@, parent@, through@, first@, heap@, pos@, search,
        );
        proof {
            lemma_dijkstra_ready(
                start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, parent@, through@,
                first@, heap@, pos@, search,
            );
            assert(0 <= measure(s0, tails@.len() as int, n));
        }
        if !dijkstra_step(start, heads, weights, ranks, &mut *mark, &mut *dist, &mut *hops, &mut *parent, &mut *through, &mut *first, &mut *heap, &mut *pos, &mut search) {
            break;
        }
        proof {
            lemma_dijkstra_moves(
                start@, tails@, heads@, weights@, ranks@, roots@, m0, d0, h0, p0, v0, f0, e0, o0, s0, mark@,
                dist@, hops@, parent@, through@, first@, heap@, pos@, search,
            );
            lemma_dijkstra_ready(
                start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, parent@, through@,
                first@, heap@, pos@, search,
            );
            assert(0 <= measure(search, tails@.len() as int, n) < measure(s0, tails@.len() as int, n));
        }
    }
    proof {
        lemma_dijkstra_ends(
            start@, tails@, heads@, weights@, ranks@, roots@, mark@, dist@, hops@, parent@, through@, first@,
            heap@, pos@, search,
        );
    }
    search.work
}

/// The arc at `i` counts toward its head's count of arcs from vertices not
/// taken: it is an arc of the scope.
pub open spec fn counted(tails: Seq<u32>, heads: Seq<u32>, scope: Seq<bool>, i: int) -> bool {
    (heads[i] as int) < scope.len() && scope[tails[i] as int] && scope[heads[i] as int]
}

/// The arc at `i` lowers its head's least predecessor: an arc of the scope
/// between two vertices not taken, whose tail is below the predecessor held.
pub open spec fn lowers(
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    rank: Seq<u32>,
    pred: Seq<u32>,
    i: int,
) -> bool {
    &&& (heads[i] as int) < pred.len()
    &&& scope[tails[i] as int]
    &&& scope[heads[i] as int]
    &&& rank[tails[i] as int] == NONE
    &&& rank[heads[i] as int] == NONE
    &&& tails[i] < pred[heads[i] as int]
}

/// The place of the walk the witness reads at its place `c`: back from the
/// least vertex, round from the stretch's first place to its last.
pub open spec fn back_place(from: int, best: int, length: int, c: int) -> int {
    if c <= best - from {
        best - c
    } else {
        best + length - c
    }
}

/// How many positions below `k` the predicate holds of.
pub open spec fn count(p: spec_fn(int) -> bool, k: int) -> int
    decreases k,
{
    if k <= 0 {
        0
    } else {
        count(p, k - 1) + if p(k - 1) {
            1int
        } else {
            0int
        }
    }
}

pub proof fn lemma_count_bounds(p: spec_fn(int) -> bool, k: int)
    requires
        k >= 0,
    ensures
        0 <= count(p, k) <= k,
    decreases k,
{
    if k > 0 {
        lemma_count_bounds(p, k - 1);
    }
}

/// Two predicates that agree below `k` count alike there.
pub proof fn lemma_count_same(p: spec_fn(int) -> bool, q: spec_fn(int) -> bool, k: int)
    requires
        forall|i: int| 0 <= i < k ==> #[trigger] p(i) == q(i),
    ensures
        count(p, k) == count(q, k),
    decreases k,
{
    if k > 0 {
        lemma_count_same(p, q, k - 1);
    }
}

/// A predicate that loses one position below `k` counts one fewer.
pub proof fn lemma_count_drops(p: spec_fn(int) -> bool, q: spec_fn(int) -> bool, k: int, j: int)
    requires
        0 <= j < k,
        p(j),
        !q(j),
        forall|i: int| 0 <= i < k && i != j ==> #[trigger] p(i) == q(i),
    ensures
        count(q, k) == count(p, k) - 1,
    decreases k,
{
    if k - 1 > j {
        lemma_count_drops(p, q, k - 1, j);
    } else {
        lemma_count_same(p, q, k - 1);
    }
}

/// A predicate that holds of a position below `k` counts at least one.
pub proof fn lemma_count_holds(p: spec_fn(int) -> bool, k: int, j: int)
    requires
        0 <= j < k,
        p(j),
    ensures
        count(p, k) >= 1,
    decreases k,
{
    if k - 1 > j {
        lemma_count_holds(p, k - 1, j);
    } else {
        lemma_count_bounds(p, k - 1);
    }
}

/// A predicate that holds of no position below `k` counts none.
pub proof fn lemma_count_none(p: spec_fn(int) -> bool, k: int)
    requires
        forall|i: int| #![trigger p(i)] 0 <= i < k ==> !p(i),
    ensures
        count(p, k) == 0,
    decreases k,
{
    if k > 0 {
        lemma_count_none(p, k - 1);
    }
}

/// Every vertex below `k` not marked `x`: the count is zero.
pub proof fn lemma_tally_none(mark: Seq<u8>, k: int, x: u8)
    requires
        k <= mark.len(),
        forall|v: int| 0 <= v < k ==> #[trigger] mark[v] != x,
    ensures
        tally(mark, k, x) == 0,
    decreases k,
{
    if k > 0 {
        lemma_tally_none(mark, k - 1, x);
    }
}

/// The arcs into `v` Kahn's algorithm has yet to count down: of the scope,
/// from a vertex not taken, or from the vertex whose row is under way at or
/// after its cursor.
pub open spec fn pending(
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    rank: Seq<u32>,
    cur: int,
    at: int,
    v: int,
) -> spec_fn(int) -> bool {
    |i: int|
        counted(tails, heads, scope, i) && heads[i] as int == v && (rank[tails[i] as int] == NONE || (
        tails[i] as int == cur && i >= at))
}

/// The arcs of the scope into `v`.
pub open spec fn into(tails: Seq<u32>, heads: Seq<u32>, scope: Seq<bool>, v: int) -> spec_fn(int) -> bool {
    |i: int| counted(tails, heads, scope, i) && heads[i] as int == v
}

/// The vertices taken, marked settled, for the count of rows not scanned.
pub open spec fn taken_marks(rank: Seq<u32>) -> Seq<u8> {
    Seq::new(rank.len(), |v: int| if rank[v] != NONE { SETTLED } else { UNSEEN })
}

/// A prefix of Kahn's order: each vertex taken was the least free one.
#[verifier::opaque]
pub open spec fn kahn_prefix(g: spec::Graph, scope: Seq<bool>, s: Seq<int>) -> bool {
    &&& forall|k: int| 0 <= k < s.len() ==> #[trigger] spec::free(g, scope, s.take(k), s[k])
    &&& forall|k: int, u: int|
        #![trigger spec::free(g, scope, s.take(k), u)]
        0 <= k < s.len() && u < s[k] ==> !spec::free(g, scope, s.take(k), u)
}

/// What Kahn's algorithm keeps true between its steps. Opaque, as
/// [`searching`] is.
#[verifier::opaque]
pub open spec fn kahn_inv(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
) -> bool {
    let n = indeg.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let taken = numbers(order).take(s.settled as int);
    &&& rows(start, tails, heads)
    &&& start.len() == n + 1
    &&& scope.len() == n
    &&& heap.len() == n
    &&& order.len() == n
    &&& rank.len() == n
    &&& heap_shaped(heap, pos, s.held as int, n)
    &&& unkeyed(heap, s.held as int)
    &&& s.settled as int <= n
    &&& kahn_prefix(g, scope, taken)
    &&& forall|k: int| 0 <= k < s.settled ==> ((#[trigger] order[k]) as int) < n && rank[order[k] as int] as int == k
    &&& forall|v: int|
        0 <= v < n && (#[trigger] rank[v]) != NONE ==> (rank[v] as int) < s.settled && order[rank[v] as int]
            as int == v
    &&& forall|v: int|
        0 <= v < n && #[trigger] scope[v] && rank[v] == NONE ==> indeg[v] as int == count(
            pending(tails, heads, scope, rank, cursor_of(s), cursor_at(s), v),
            m,
        )
    &&& forall|v: int| 0 <= v < n ==> (#[trigger] pos[v] != NONE) == (scope[v] && rank[v] == NONE && indeg[v] == 0)
    &&& forall|i: int|
        0 <= i < m && counted(tails, heads, scope, i) && #[trigger] rank[heads[i] as int] != NONE
            ==> rank[tails[i] as int] != NONE && rank[tails[i] as int] < rank[heads[i] as int]
    &&& s.vertex != NONE ==> (s.vertex as int) < n && s.settled >= 1 && rank[s.vertex as int] as int
        == s.settled - 1 && scope[s.vertex as int] && start[s.vertex as int] <= s.at <= s.end && s.end
        == start[s.vertex as int + 1]
    &&& s.work.scanned as int + unscanned(start, taken_marks(rank), n) + rest_of_row(s) == 2 * m
    &&& (s.work.moves as int) <= (2 * s.settled as int + s.held as int) * height(n)
}

/// A vertex is among those taken exactly when it has a rank.
pub proof fn lemma_taken_has_a_rank(order: Seq<u32>, rank: Seq<u32>, settled: int, n: int, v: int)
    requires
        0 <= settled <= order.len(),
        settled < NONE,
        rank.len() == n,
        forall|k: int| 0 <= k < settled ==> ((#[trigger] order[k]) as int) < n && rank[order[k] as int] as int == k,
        forall|w: int|
            0 <= w < n && (#[trigger] rank[w]) != NONE ==> (rank[w] as int) < settled && order[rank[w] as int]
                as int == w,
        0 <= v < n,
    ensures
        numbers(order).take(settled).contains(v) == (rank[v] != NONE),
{
    let t = numbers(order).take(settled);
    if rank[v] != NONE {
        let r = rank[v] as int;
        assert(t[r] == numbers(order)[r]);
        assert(t[r] == v);
        assert(t.contains(v));
    }
    if t.contains(v) {
        let k = choose|k: int| 0 <= k < t.len() && t[k] == v;
        assert(t[k] == numbers(order)[k]);
        assert(order[k] as int == v);
        assert(rank[order[k] as int] as int == k);
    }
}

/// What Kahn's invariant gives the step it takes.
pub proof fn lemma_kahn_ready(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, indeg, heap, pos, order, rank, s),
    ensures
        start.len() == indeg.len() + 1,
        scope.len() == indeg.len(),
        order.len() == indeg.len(),
        rank.len() == indeg.len(),
        heap_shaped(heap, pos, s.held as int, indeg.len() as int),
        unkeyed(heap, s.held as int),
        forall|u: int| 0 <= u < start.len() ==> ((#[trigger] start[u]) as int) <= heads.len(),
        forall|u: int| 0 <= u < indeg.len() ==> #[trigger] rises_at(start, u),
        s.vertex != NONE ==> (s.vertex as int) < indeg.len() && s.at <= s.end && (s.end as int) <= heads.len(),
        (s.work.scanned as int) < u64::MAX,
        s.work.scanned as int <= 2 * tails.len(),
        s.work.moves as int + height(indeg.len() as int) < u64::MAX,
        (s.work.moves as int) <= 2 * indeg.len() * height(indeg.len() as int),
        scanning(s) && head_of(heads, s) < indeg.len() && scope[head_of(heads, s)] ==> indeg[head_of(heads, s)]
            >= 1 && (indeg[head_of(heads, s)] == 1 ==> pos[head_of(heads, s)] == NONE),
        s.vertex == NONE && s.held > 0 ==> (s.settled as int) < indeg.len(),
        s.settled as int + s.held as int <= indeg.len(),
{
    reveal(kahn_inv);
    let n = indeg.len() as int;
    assert forall|u: int| 0 <= u < start.len() implies ((#[trigger] start[u]) as int) <= heads.len() by {
        lemma_start_rises(start, u, start.len() - 1);
    }
    assert forall|u: int| 0 <= u < n implies #[trigger] rises_at(start, u) by {}
    lemma_unscanned_bounds(start, taken_marks(rank), n);
    if s.vertex != NONE {
        lemma_start_rises(start, s.vertex as int + 1, start.len() - 1);
    }
    let h = height(n);
    lemma_height_of_a_heap_of_numbers(n);
    lemma_taken_and_held_fit(order, rank, heap, pos, scope, indeg, s.settled as int, s.held as int);
    lemma_budget(2 * s.settled as int + s.held as int, 2 * n, h);
    assert(2 * n * h + h < u64::MAX) by (nonlinear_arith)
        requires
            0 <= n <= u32::MAX,
            0 <= h <= 32,
    ;
    if scanning(s) {
        lemma_kahn_head_waits(start, tails, heads, scope, indeg, heap, pos, order, rank, s);
    }
}

/// The vertices taken and the vertices the heap holds are distinct vertices,
/// so there are at most as many as there are vertices.
pub proof fn lemma_taken_and_held_fit(
    order: Seq<u32>,
    rank: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    settled: int,
    held: int,
)
    requires
        0 <= settled <= indeg.len(),
        indeg.len() < NONE,
        rank.len() == indeg.len(),
        heap_shaped(heap, pos, held, indeg.len() as int),
        forall|k: int| 0 <= k < settled ==> ((#[trigger] order[k]) as int) < indeg.len() && rank[order[k] as int] as int == k,
        forall|v: int|
            0 <= v < indeg.len() ==> (#[trigger] pos[v] != NONE) == (scope[v] && rank[v] == NONE && indeg[v] == 0),
    ensures
        settled + held <= indeg.len(),
{
    let n = indeg.len() as int;
    let both = Seq::new((settled + held) as nat, |k: int| if k < settled { order[k] as int } else { heap[k - settled] as int });
    assert forall|k: int| 0 <= k < both.len() implies 0 <= #[trigger] both[k] < n by {}
    assert forall|a: int, b: int| #![trigger both[a], both[b]] 0 <= a < b < both.len() implies both[a] != both[b] by {
        if b < settled {
            assert(rank[order[a] as int] as int == a);
            assert(rank[order[b] as int] as int == b);
        } else if a < settled {
            assert(rank[order[a] as int] as int == a);
            assert(pos[heap[b - settled] as int] != NONE);
        } else {
            assert(pos[heap[a - settled] as int] as int == a - settled);
            assert(pos[heap[b - settled] as int] as int == b - settled);
        }
    }
    spec::lemma_distinct_within(both, n as nat);
}

/// The head of the arc being scanned, of the scope, is not taken and has the
/// arc waiting among its counted arcs.
pub proof fn lemma_kahn_head_waits(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, indeg, heap, pos, order, rank, s),
        scanning(s),
    ensures
        head_of(heads, s) < indeg.len() && scope[head_of(heads, s)] ==> rank[head_of(heads, s)] == NONE
            && indeg[head_of(heads, s)] >= 1 && (indeg[head_of(heads, s)] == 1 ==> pos[head_of(heads, s)]
            == NONE),
{
    reveal(kahn_inv);
    let n = indeg.len() as int;
    let m = tails.len() as int;
    let u = s.vertex as int;
    let at = s.at as int;
    lemma_start_rises(start, u + 1, start.len() - 1);
    lemma_row(start, tails, heads, u, at);
    let hd = head_of(heads, s);
    if hd < n && scope[hd] {
        assert(counted(tails, heads, scope, at));
        if rank[hd] != NONE {
            assert(rank[tails[at] as int] < rank[hd]);
            assert(order[rank[hd] as int] as int == hd);
        }
        lemma_count_holds(pending(tails, heads, scope, rank, cursor_of(s), cursor_at(s), hd), m, at);
    }
}

/// With no row under way, a vertex of the scope not taken is free exactly
/// when none of its counted arcs waits.
pub proof fn lemma_free_when_none_waits(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
    x: int,
)
    requires
        kahn_inv(start, tails, heads, scope, indeg, heap, pos, order, rank, s),
        s.vertex == NONE,
        0 <= x < indeg.len(),
        scope[x],
        rank[x] == NONE,
    ensures
        spec::free(
            graph(start, tails, heads, zeros(tails.len()), zeros(tails.len())),
            scope,
            numbers(order).take(s.settled as int),
            x,
        ) == (indeg[x] == 0),
{
    reveal(kahn_inv);
    let n = indeg.len() as int;
    let m = tails.len() as int;
    let k = s.settled as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let t0 = numbers(order).take(k);
    let p = pending(tails, heads, scope, rank, -1, 0, x);
    lemma_taken_has_a_rank(order, rank, k, n, x);
    if indeg[x] == 0 {
        assert forall|i: int| #[trigger] spec::inside(g, scope, i) && g.head[i] == x implies t0.contains(
            g.tail[i],
        ) by {
            assert(counted(tails, heads, scope, i));
            if rank[tails[i] as int] == NONE {
                lemma_count_holds(p, m, i);
            }
            lemma_taken_has_a_rank(order, rank, k, n, tails[i] as int);
        }
    } else {
        if spec::free(g, scope, t0, x) {
            assert forall|i: int| #![trigger p(i)] 0 <= i < m implies !p(i) by {
                if p(i) {
                    assert(spec::inside(g, scope, i));
                    lemma_taken_has_a_rank(order, rank, k, n, tails[i] as int);
                }
            }
            lemma_count_none(p, m);
        }
    }
}

/// A prefix of Kahn's order grows by the least free vertex.
pub proof fn lemma_kahn_prefix_grows(g: spec::Graph, scope: Seq<bool>, t0: Seq<int>, u: int)
    requires
        kahn_prefix(g, scope, t0),
        spec::free(g, scope, t0, u),
        forall|w: int| #![trigger spec::free(g, scope, t0, w)] w < u ==> !spec::free(g, scope, t0, w),
    ensures
        kahn_prefix(g, scope, t0.push(u)),
{
    reveal(kahn_prefix);
    let t1 = t0.push(u);
    let k = t0.len() as int;
    assert forall|j: int| 0 <= j < t1.len() implies #[trigger] spec::free(g, scope, t1.take(j), t1[j]) by {
        if j < k {
            assert(t1.take(j) =~= t0.take(j));
            assert(t1[j] == t0[j]);
        } else {
            assert(t1.take(j) =~= t0);
        }
    }
    assert forall|j: int, w: int| #![trigger spec::free(g, scope, t1.take(j), w)] 0 <= j < t1.len() && w < t1[j]
        implies !spec::free(g, scope, t1.take(j), w) by {
        if j < k {
            assert(t1.take(j) =~= t0.take(j));
            assert(t1[j] == t0[j]);
        } else {
            assert(t1.take(j) =~= t0);
        }
    }
}

/// An arc scanned by Kahn's algorithm keeps its invariant and lowers its
/// measure.
pub proof fn lemma_kahn_scans(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    d0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    k0: Seq<u32>,
    r0: Seq<u32>,
    s0: Search,
    d1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    k1: Seq<u32>,
    r1: Seq<u32>,
    s1: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, d0, e0, o0, k0, r0, s0),
        kahn_moved(start, heads, scope, d0, e0, o0, r0, k0, s0, d1, e1, o1, r1, k1, s1),
        scanning(s0),
    ensures
        kahn_inv(start, tails, heads, scope, d1, e1, o1, k1, r1, s1),
        measure(s1, 2 * tails.len() as int, d0.len() as int) < measure(s0, 2 * tails.len() as int, d0.len() as int),
{
    reveal(kahn_inv);
    let n = d0.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let t0 = numbers(k0).take(s0.settled as int);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = 2 * s0.settled as int + s0.held as int;
    lemma_budget(budget, budget + 1, hh);
    let u = s0.vertex as int;
    let at = s0.at as int;
    lemma_start_rises(start, u + 1, start.len() - 1);
    lemma_row(start, tails, heads, u, at);
    lemma_kahn_head_waits(start, tails, heads, scope, d0, e0, o0, k0, r0, s0);
    let h = head_of(heads, s0);
    let counts = h < n && scope[h];
    assert forall|v: int| 0 <= v < n && #[trigger] scope[v] && r1[v] == NONE implies d1[v] as int == count(
        pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v),
        m,
    ) by {
        let p = pending(tails, heads, scope, r0, cursor_of(s0), cursor_at(s0), v);
        let q = pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v);
        if counts && v == h {
            assert(p(at) && !q(at));
            assert forall|i: int| 0 <= i < m && i != at implies #[trigger] p(i) == q(i) by {}
            lemma_count_drops(p, q, m, at);
        } else {
            assert forall|i: int| 0 <= i < m implies #[trigger] p(i) == q(i) by {
                if i == at {
                    assert(tails[at] as int == u);
                }
            }
            lemma_count_same(p, q, m);
        }
    }
}

/// The end of a row of Kahn's algorithm keeps its invariant and lowers its
/// measure.
pub proof fn lemma_kahn_row_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    d0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    k0: Seq<u32>,
    r0: Seq<u32>,
    s0: Search,
    d1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    k1: Seq<u32>,
    r1: Seq<u32>,
    s1: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, d0, e0, o0, k0, r0, s0),
        kahn_moved(start, heads, scope, d0, e0, o0, r0, k0, s0, d1, e1, o1, r1, k1, s1),
        ending(s0),
    ensures
        kahn_inv(start, tails, heads, scope, d1, e1, o1, k1, r1, s1),
        measure(s1, 2 * tails.len() as int, d0.len() as int) < measure(s0, 2 * tails.len() as int, d0.len() as int),
{
    reveal(kahn_inv);
    let n = d0.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let t0 = numbers(k0).take(s0.settled as int);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = 2 * s0.settled as int + s0.held as int;
    lemma_budget(budget, budget + 1, hh);
    let u = s0.vertex as int;
    assert forall|v: int| 0 <= v < n && #[trigger] scope[v] && r1[v] == NONE implies d1[v] as int == count(
        pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v),
        m,
    ) by {
        let p = pending(tails, heads, scope, r0, cursor_of(s0), cursor_at(s0), v);
        let q = pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v);
        assert forall|i: int| 0 <= i < m implies #[trigger] p(i) == q(i) by {
            if tails[i] as int == u {
                assert(start[u] <= i < start[u + 1]);
            }
        }
        lemma_count_same(p, q, m);
    }
}

/// The least free vertex taken keeps Kahn's invariant and lowers its measure.
pub proof fn lemma_kahn_takes(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    d0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    k0: Seq<u32>,
    r0: Seq<u32>,
    s0: Search,
    d1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    k1: Seq<u32>,
    r1: Seq<u32>,
    s1: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, d0, e0, o0, k0, r0, s0),
        kahn_moved(start, heads, scope, d0, e0, o0, r0, k0, s0, d1, e1, o1, r1, k1, s1),
        s0.vertex == NONE,
        s0.held > 0,
    ensures
        kahn_inv(start, tails, heads, scope, d1, e1, o1, k1, r1, s1),
        measure(s1, 2 * tails.len() as int, d0.len() as int) < measure(s0, 2 * tails.len() as int, d0.len() as int),
{
    reveal(kahn_inv);
    let n = d0.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let t0 = numbers(k0).take(s0.settled as int);
    let hh = height(n);
    lemma_rows_make_a_graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    lemma_height_of_a_heap_of_numbers(n);
    let budget = 2 * s0.settled as int + s0.held as int;
    lemma_budget(budget, budget + 1, hh);
    let u = e0[0] as int;
    let k = s0.settled as int;
    assert(rises_at(start, u));
    lemma_taken_and_held_fit(k0, r0, e0, o0, scope, d0, k, s0.held as int);
    assert(o0[u] as int == 0);
    assert(scope[u] && r0[u] == NONE && d0[u] == 0);
    let t1 = numbers(k1).take(s1.settled as int);
    assert(t1 =~= t0.push(u));
    lemma_free_when_none_waits(start, tails, heads, scope, d0, e0, o0, k0, r0, s0, u);
    assert forall|w: int| #![trigger spec::free(g, scope, t0, w)] w < u implies !spec::free(g, scope, t0, w) by {
        if spec::free(g, scope, t0, w) {
            lemma_taken_has_a_rank(k0, r0, k, n, w);
            lemma_free_when_none_waits(start, tails, heads, scope, d0, e0, o0, k0, r0, s0, w);
            assert(o0[w] != NONE);
            assert(after_place(e0, false, Seq::<u128>::empty(), Seq::<u32>::empty(), o0[w] as int, 0));
            assert(e0[o0[w] as int] as int == w);
        }
    }
    lemma_kahn_prefix_grows(g, scope, t0, u);
    assert forall|v: int| 0 <= v < n && #[trigger] scope[v] && r1[v] == NONE implies d1[v] as int == count(
        pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v),
        m,
    ) by {
        let p = pending(tails, heads, scope, r0, cursor_of(s0), cursor_at(s0), v);
        let q = pending(tails, heads, scope, r1, cursor_of(s1), cursor_at(s1), v);
        assert forall|i: int| 0 <= i < m implies #[trigger] p(i) == q(i) by {
            if tails[i] as int == u {
                assert(start[u] <= i);
            }
        }
        lemma_count_same(p, q, m);
    }
    assert forall|i: int| 0 <= i < m && counted(tails, heads, scope, i) && #[trigger] r1[heads[i] as int]
        != NONE implies r1[tails[i] as int] != NONE && r1[tails[i] as int] < r1[heads[i] as int] by {
        if heads[i] as int == u {
            assert(spec::inside(g, scope, i));
            assert(t0.contains(tails[i] as int));
            lemma_taken_has_a_rank(k0, r0, k, n, tails[i] as int);
        } else if r0[heads[i] as int] != NONE && tails[i] as int == u {
            assert(r0[tails[i] as int] != NONE);
        }
    }
    lemma_unscanned_update(start, taken_marks(r0), n, u, SETTLED);
    assert(taken_marks(r1) =~= taken_marks(r0).update(u, SETTLED));
}

/// One step of Kahn's algorithm keeps its invariant and lowers its measure.
pub proof fn lemma_kahn_moves(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    d0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    k0: Seq<u32>,
    r0: Seq<u32>,
    s0: Search,
    d1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    k1: Seq<u32>,
    r1: Seq<u32>,
    s1: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, d0, e0, o0, k0, r0, s0),
        kahn_moved(start, heads, scope, d0, e0, o0, r0, k0, s0, d1, e1, o1, r1, k1, s1),
        !(s0.vertex == NONE && s0.held == 0),
    ensures
        kahn_inv(start, tails, heads, scope, d1, e1, o1, k1, r1, s1),
        measure(s1, 2 * tails.len() as int, d0.len() as int) < measure(s0, 2 * tails.len() as int, d0.len() as int),
{
    if scanning(s0) {
        lemma_kahn_scans(start, tails, heads, scope, d0, e0, o0, k0, r0, s0, d1, e1, o1, k1, r1, s1);
    } else if ending(s0) {
        lemma_kahn_row_ends(start, tails, heads, scope, d0, e0, o0, k0, r0, s0, d1, e1, o1, k1, r1, s1);
    } else {
        lemma_kahn_takes(start, tails, heads, scope, d0, e0, o0, k0, r0, s0, d1, e1, o1, k1, r1, s1);
    }
}

/// What one step of Kahn's algorithm does.
pub open spec fn kahn_moved(
    start: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    d0: Seq<u32>,
    e0: Seq<u32>,
    o0: Seq<u32>,
    r0: Seq<u32>,
    k0: Seq<u32>,
    s0: Search,
    d1: Seq<u32>,
    e1: Seq<u32>,
    o1: Seq<u32>,
    r1: Seq<u32>,
    k1: Seq<u32>,
    s1: Search,
) -> bool {
    &&& heap_shaped(e1, o1, s1.held as int, d0.len() as int)
    &&& unkeyed(e1, s1.held as int)
    &&& s1.work.moves <= s0.work.moves + height(d0.len() as int)
    &&& if scanning(s0) {
        let h = head_of(heads, s0);
        let counts = h < d0.len() && scope[h];
        &&& s1.vertex == s0.vertex
        &&& s1.at == s0.at + 1
        &&& s1.end == s0.end
        &&& s1.settled == s0.settled
        &&& s1.work.scanned == s0.work.scanned + 1
        &&& r1 == r0
        &&& k1 == k0
        &&& d1 == (if counts {
            d0.update(h, (d0[h] - 1) as u32)
        } else {
            d0
        })
        &&& if counts && d0[h] == 1 {
            &&& joined(o0, o1, h)
            &&& s1.held == s0.held + 1
        } else {
            &&& o1 == o0
            &&& e1 == e0
            &&& s1.held == s0.held
            &&& s1.work.moves == s0.work.moves
        }
    } else if ending(s0) {
        &&& d1 == d0
        &&& k1 == k0
        &&& r1 == r0
        &&& e1 == e0
        &&& o1 == o0
        &&& s1 == row_closed(s0)
    } else if s0.held > 0 {
        let u = e0[0];
        let k = s0.settled;
        &&& unkeyed_first(e0, s0.held as int)
        &&& left_out(o0, o1, u as int)
        &&& d1 == d0
        &&& k1 == k0.update(k as int, u)
        &&& r1 == r0.update(u as int, k)
        &&& s1.vertex == u
        &&& s1.at == start[u as int]
        &&& s1.end == start[u as int + 1]
        &&& s1.settled == k + 1
        &&& s1.held == s0.held - 1
        &&& s1.work.scanned == s0.work.scanned
    } else {
        &&& d1 == d0
        &&& k1 == k0
        &&& r1 == r0
        &&& e1 == e0
        &&& o1 == o0
        &&& s1 == s0
    }
}


/// Every vertex seeded: Kahn's algorithm stands with nothing taken, each
/// vertex's arcs counted and the free vertices in the heap.
pub proof fn lemma_kahn_begins(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
)
    requires
        rows(start, tails, heads),
        indeg.len() == start.len() - 1,
        scope.len() == indeg.len(),
        heap.len() == indeg.len(),
        order.len() == indeg.len(),
        rank.len() == indeg.len(),
        heap_shaped(heap, pos, s.held as int, indeg.len() as int),
        unkeyed(heap, s.held as int),
        s.vertex == NONE,
        s.settled == 0,
        s.work.scanned as int == tails.len(),
        (s.work.moves as int) <= (s.held as int) * height(indeg.len() as int),
        forall|w: int|
            0 <= w < indeg.len() ==> (#[trigger] pos[w] != NONE) == (scope[w] && indeg[w] == 0),
        forall|w: int|
            0 <= w < indeg.len() ==> (#[trigger] indeg[w]) as int == count(into(tails, heads, scope, w), tails.len() as int),
        forall|w: int| 0 <= w < indeg.len() ==> #[trigger] rank[w] == NONE,
    ensures
        kahn_inv(start, tails, heads, scope, indeg, heap, pos, order, rank, s),
{
    reveal(kahn_prefix);
    reveal(kahn_inv);
    let n = indeg.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let t0 = numbers(order).take(0);
    assert(t0 =~= Seq::<int>::empty());
    assert(kahn_prefix(g, scope, numbers(order).take(s.settled as int)));
    assert forall|w: int| 0 <= w < n && #[trigger] scope[w] && rank[w] == NONE implies indeg[w] as int == count(
        pending(tails, heads, scope, rank, cursor_of(s), cursor_at(s), w),
        m,
    ) by {
        let p = into(tails, heads, scope, w);
        let q = pending(tails, heads, scope, rank, -1, 0, w);
        assert forall|i: int| 0 <= i < m implies #[trigger] p(i) == q(i) by {
            assert((tails[i] as int) < n);
        }
        lemma_count_same(p, q, m);
    }
    assert forall|v: int| 0 <= v < n implies (#[trigger] pos[v] != NONE) == (scope[v] && rank[v] == NONE && indeg[v]
        == 0) by {}
    assert forall|i: int| 0 <= i < m && counted(tails, heads, scope, i) && #[trigger] rank[heads[i] as int]
        != NONE implies rank[tails[i] as int] != NONE && rank[tails[i] as int] < rank[heads[i] as int] by {}
    assert forall|v: int| 0 <= v < n implies #[trigger] taken_marks(rank)[v] != SETTLED by {}
    lemma_unscanned_all(start, taken_marks(rank), n);
    assert(unscanned(start, taken_marks(rank), n) == m);
}

/// Kahn's algorithm over: what its checked caller ensures.
pub proof fn lemma_kahn_ends(
    start: Seq<u32>,
    tails: Seq<u32>,
    heads: Seq<u32>,
    scope: Seq<bool>,
    indeg: Seq<u32>,
    heap: Seq<u32>,
    pos: Seq<u32>,
    order: Seq<u32>,
    rank: Seq<u32>,
    s: Search,
)
    requires
        kahn_inv(start, tails, heads, scope, indeg, heap, pos, order, rank, s),
        s.vertex == NONE,
        s.held == 0,
    ensures
        ({
            let g = graph(start, tails, heads, zeros(tails.len()), zeros(tails.len()));
            let taken = numbers(order).take(s.settled as int);
            &&& (s.settled as int) <= scope.len()
            &&& spec::is_kahn_order(g, scope, taken)
            &&& forall|k: int| 0 <= k < s.settled ==> rank[(#[trigger] order[k]) as int] as int == k
            &&& forall|v: int| 0 <= v < scope.len() ==> (#[trigger] rank[v] != NONE) == taken.contains(v)
        }),
        s.work.scanned as int <= 2 * tails.len(),
        (s.work.moves as int) <= 2 * scope.len() * height(scope.len() as int),
{
    reveal(kahn_prefix);
    lemma_kahn_ready(start, tails, heads, scope, indeg, heap, pos, order, rank, s);
    reveal(kahn_inv);
    let n = indeg.len() as int;
    let m = tails.len() as int;
    let g = graph(start, tails, heads, zeros(m as nat), zeros(m as nat));
    let taken = numbers(order).take(s.settled as int);
    assert forall|x: int| 0 <= x < n implies #[trigger] taken.contains(x) == (rank[x] != NONE) by {
        lemma_taken_has_a_rank(order, rank, s.settled as int, n, x);
    }
    assert forall|x: int| #![trigger spec::free(g, scope, taken, x)] !spec::free(g, scope, taken, x) by {
        if spec::free(g, scope, taken, x) {
            lemma_taken_has_a_rank(order, rank, s.settled as int, n, x);
            lemma_free_when_none_waits(start, tails, heads, scope, indeg, heap, pos, order, rank, s, x);
            assert(pos[x] != NONE);
        }
    }
}

/// Kahn's algorithm over the vertices of `scope`, as the driver
/// `super::topological_order` runs it: the order it takes the vertices in is
/// Kahn's order of D2, each vertex's rank its place in it (C1); and it reads
/// each arc at most twice, once to count and once to count down (C8).
#[verifier::loop_isolation(false)]
#[allow(clippy::too_many_arguments)]
fn topological_order_is_the_specification(
    start: &[u32],
    tails: &[u32],
    heads: &[u32],
    scope: &[bool],
    indeg: &mut [u32],
    heap: &mut [u32],
    pos: &mut [u32],
    order: &mut [u32],
    rank: &mut [u32],
) -> (taken: (u32, GraphWork))
    requires
        rows(start@, tails@, heads@),
        scope@.len() == start@.len() - 1,
        old(indeg)@.len() == scope@.len(),
        old(heap)@.len() == scope@.len(),
        old(pos)@.len() == scope@.len(),
        old(order)@.len() == scope@.len(),
        old(rank)@.len() == scope@.len(),
    ensures
        ({
            let g = graph(start@, tails@, heads@, zeros(tails@.len()), zeros(tails@.len()));
            let s = numbers(final(order)@).take(taken.0 as int);
            &&& (taken.0 as int) <= scope@.len()
            &&& spec::is_kahn_order(g, scope@, s)
            &&& forall|k: int| 0 <= k < taken.0 ==> final(rank)@[(#[trigger] final(order)@[k]) as int] as int == k
            &&& forall|v: int|
                0 <= v < scope@.len() ==> (#[trigger] final(rank)@[v] != NONE) == s.contains(v)
        }),
        taken.1.scanned as int <= 2 * tails@.len(),
        (taken.1.moves as int) <= 2 * scope@.len() * height(scope@.len() as int),
{
    let ghost n = scope@.len() as int;
    let ghost m = tails@.len() as int;
    let ghost g = graph(start@, tails@, heads@, zeros(m as nat), zeros(m as nat));
    proof {
        lemma_rows_make_a_graph(start@, tails@, heads@, zeros(m as nat), zeros(m as nat));
        assert(n < NONE);
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= indeg@.len(),
            indeg@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] indeg@[v] == 0,
        decreases indeg@.len() - k,
    {
        if !fill_step(&mut k, &mut *indeg, 0) {
            break;
        }
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= pos@.len(),
            pos@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] pos@[v] == NONE,
        decreases pos@.len() - k,
    {
        if !fill_step(&mut k, &mut *pos, NONE) {
            break;
        }
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= rank@.len(),
            rank@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] rank@[v] == NONE,
        decreases rank@.len() - k,
    {
        if !fill_step(&mut k, &mut *rank, NONE) {
            break;
        }
    }
    let mut search = begun();
    let mut i: usize = 0;
    loop
        invariant
            i <= m,
            indeg@.len() == n,
            search.work.scanned as int == i,
            search.work.moves == 0,
            forall|v: int| 0 <= v < n ==> (#[trigger] indeg@[v]) as int == count(into(tails@, heads@, scope@, v), i as int),
            forall|j: int| 0 <= j < m ==> ((#[trigger] tails@[j]) as int) < n,
        decreases m - i,
    {
        let ghost (d0, i0) = (indeg@, i);
        proof {
            assert forall|v: int| 0 <= v < n implies (#[trigger] indeg@[v]) as int <= i as int by {
                lemma_count_bounds(into(tails@, heads@, scope@, v), i as int);
            }
        }
        if !kahn_count_step(&mut i, tails, heads, scope, &mut *indeg, &mut search.work) {
            break;
        }
        proof {
            assert forall|v: int| 0 <= v < n implies (#[trigger] indeg@[v]) as int == count(
                into(tails@, heads@, scope@, v),
                i as int,
            ) by {
                let p = into(tails@, heads@, scope@, v);
                assert(count(p, i as int) == count(p, i0 as int) + if p(i0 as int) {
                    1int
                } else {
                    0int
                });
            }
        }
    }
    let mut v: usize = 0;
    proof {
        assert(heap_shaped(heap@, pos@, 0, n));
        assert(unkeyed(heap@, 0));
    }
    loop
        invariant
            v <= n,
            indeg@.len() == n,
            heap_shaped(heap@, pos@, search.held as int, n),
            unkeyed(heap@, search.held as int),
            search.held as int <= v,
            search.vertex == NONE,
            search.settled == 0,
            search.work.scanned as int == m,
            (search.work.moves as int) <= (search.held as int) * height(n),
            forall|w: int| 0 <= w < n ==> (#[trigger] pos@[w] != NONE) == (w < v && scope@[w] && indeg@[w] == 0),
            forall|w: int| 0 <= w < n ==> (#[trigger] indeg@[w]) as int == count(into(tails@, heads@, scope@, w), m),
            forall|w: int| 0 <= w < n ==> #[trigger] rank@[w] == NONE,
        decreases n - v,
    {
        let ghost (o0, v0, s0) = (pos@, v, search);
        proof {
            lemma_height_of_a_heap_of_numbers(n);
            lemma_budget(search.held as int, n, height(n));
            assert(n * height(n) + height(n) < u64::MAX) by (nonlinear_arith)
                requires
                    0 <= n <= u32::MAX,
                    height(n) <= 32,
            ;
        }
        if !kahn_seed_step(&mut v, scope, &*indeg, &mut *heap, &mut *pos, &mut search) {
            break;
        }
        proof {
            lemma_budget(s0.held as int, s0.held as int + 1, height(n));
        }
    }
    proof {
        lemma_kahn_begins(start@, tails@, heads@, scope@, indeg@, heap@, pos@, order@, rank@, search);
    }
    loop
        invariant
            kahn_inv(start@, tails@, heads@, scope@, indeg@, heap@, pos@, order@, rank@, search),
            indeg@.len() == n,
        decreases measure(search, 2 * m, n),
    {
        let ghost (d0, e0, o0, k0, r0, s0) = (indeg@, heap@, pos@, order@, rank@, search);
        proof {
            lemma_kahn_ready(start@, tails@, heads@, scope@, indeg@, heap@, pos@, order@, rank@, search);
        }
        if !kahn_step(start, heads, scope, &mut *indeg, &mut *heap, &mut *pos, &mut *order, &mut *rank, &mut search) {
            break;
        }
        proof {
            lemma_kahn_moves(
                start@, tails@, heads@, scope@, d0, e0, o0, k0, r0, s0, indeg@, heap@, pos@, order@, rank@,
                search,
            );
        }
    }
    proof {
        lemma_kahn_ends(start@, tails@, heads@, scope@, indeg@, heap@, pos@, order@, rank@, search);
    }
    (search.settled, search.work)
}

/// The least of the predecessors among the vertices left that the arcs below
/// `i` offer `v`, or [`NONE`] where none does.
pub open spec fn least_offered(
    g: spec::Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    pred: Seq<u32>,
    i: int,
    v: int,
) -> bool {
    ||| (pred[v] == NONE && forall|j: int|
        #![trigger spec::feeds_left(g, scope, s, j, v)]
        0 <= j < i ==> !spec::feeds_left(g, scope, s, j, v))
    ||| ((exists|j: int| 0 <= j < i && #[trigger] spec::feeds_left(g, scope, s, j, v) && g.tail[j] == pred[v] as int)
        && forall|j: int| 0 <= j < i && #[trigger] spec::feeds_left(g, scope, s, j, v) ==> pred[v] as int <= g.tail[j])
}

/// The first repeated stretch of the walk back from the least vertex left is
/// the walk's places from `k - 1` back to `i`, a cycle of vertices left.
pub proof fn lemma_the_stretch_reads_the_walk(
    g: spec::Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    path: Seq<u32>,
    i: int,
    k: int,
)
    requires
        spec::is_kahn_order(g, scope, s),
        spec::left(g, scope, s, spec::least_left(g, scope, s)),
        spec::first_repeat(g, scope, s, spec::least_left(g, scope, s)) == k,
        spec::repeated(g, scope, s, spec::least_left(g, scope, s)) == i,
        0 <= i < k <= path.len(),
        forall|j: int| 0 <= j < k ==> (#[trigger] path[j]) as int == spec::back(
            g,
            scope,
            s,
            spec::least_left(g, scope, s),
            j as nat,
        ),
    ensures
        ({
            let st = spec::stretch(g, scope, s, spec::least_left(g, scope, s));
            &&& st.len() == k - i
            &&& spec::is_cycle(g, scope, s, st)
            &&& forall|q: int| 0 <= q < k - i ==> #[trigger] st[q] == path[k - 1 - q] as int
        }),
{
    let x = spec::least_left(g, scope, s);
    lemma_the_stretch_is_the_walk(g, scope, s, path, i, k);
    spec::lemma_the_stretch_is_a_cycle(g, scope, s, x);
}

/// The first repeated stretch of the walk back from the least vertex left, as
/// the walk's places from `k - 1` back to `i`.
pub proof fn lemma_the_stretch_is_the_walk(
    g: spec::Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    path: Seq<u32>,
    i: int,
    k: int,
)
    requires
        spec::first_repeat(g, scope, s, spec::least_left(g, scope, s)) == k,
        spec::repeated(g, scope, s, spec::least_left(g, scope, s)) == i,
        0 <= i < k <= path.len(),
        forall|j: int| 0 <= j < k ==> (#[trigger] path[j]) as int == spec::back(
            g,
            scope,
            s,
            spec::least_left(g, scope, s),
            j as nat,
        ),
    ensures
        ({
            let st = spec::stretch(g, scope, s, spec::least_left(g, scope, s));
            &&& st.len() == k - i
            &&& forall|q: int| 0 <= q < k - i ==> #[trigger] st[q] == path[k - 1 - q] as int
        }),
{
    let x = spec::least_left(g, scope, s);
    let st = spec::stretch(g, scope, s, x);
    assert forall|q: int| 0 <= q < k - i implies #[trigger] st[q] == path[k - 1 - q] as int by {
        assert(st[q] == spec::back(g, scope, s, x, (k - 1 - q) as nat));
        assert(path[k - 1 - q] as int == spec::back(g, scope, s, x, (k - 1 - q) as nat));
    }
}

/// The least vertex of a cycle read off the walk is at the place of the walk's
/// least between `i` and `k`.
pub proof fn lemma_the_least_place_of_the_stretch(
    g: spec::Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    st: Seq<int>,
    path: Seq<u32>,
    i: int,
    k: int,
    best: int,
)
    requires
        spec::is_cycle(g, scope, s, st),
        st.len() == k - i,
        0 <= i <= best < k <= path.len(),
        forall|q: int| 0 <= q < k - i ==> #[trigger] st[q] == path[k - 1 - q] as int,
        forall|j: int| i <= j < k ==> path[best] <= #[trigger] path[j],
    ensures
        spec::least_place(st) == k - 1 - best,
{
    assert forall|q: int| 0 <= q < st.len() implies #[trigger] st[q] >= 0 by {
        assert(spec::left(g, scope, s, st[q]));
    }
    spec::lemma_the_least_place(st);
    let t = spec::least_place(st);
    let tb = k - 1 - best;
    assert(st[tb] == path[best] as int);
    assert(st[t] <= st[tb]);
    assert(st[t] == path[k - 1 - t] as int);
    assert(path[best] <= path[k - 1 - t]);
    if t < tb {
        assert(st[t] != st[tb]);
    } else if tb < t {
        assert(st[tb] != st[t]);
    }
}

/// The place `c` around a cycle from `t = k - 1 - best`, read back on the
/// walk, is the place `back_place` names.
pub proof fn lemma_around_is_back_place(i: int, k: int, best: int, c: int)
    requires
        0 <= i <= best < k,
        0 <= c < k - i,
    ensures
        k - 1 - spec::around(k - 1 - best, c, k - i) == back_place(i, best, k - i, c),
        0 <= spec::around(k - 1 - best, c, k - i) < k - i,
{
}

/// The witness cycle read off the walk back from the least vertex left, as the
/// last loop writes it: the place `c` of the witness is the place
/// `back_place` of the walk.
pub proof fn lemma_the_witness_reads_the_walk(
    g: spec::Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    path: Seq<u32>,
    i: int,
    k: int,
    best: int,
)
    requires
        spec::is_kahn_order(g, scope, s),
        spec::left(g, scope, s, spec::least_left(g, scope, s)),
        spec::first_repeat(g, scope, s, spec::least_left(g, scope, s)) == k,
        spec::repeated(g, scope, s, spec::least_left(g, scope, s)) == i,
        0 <= i <= best < k <= path.len(),
        forall|j: int| 0 <= j < k ==> (#[trigger] path[j]) as int == spec::back(
            g,
            scope,
            s,
            spec::least_left(g, scope, s),
            j as nat,
        ),
        forall|j: int| i <= j < k ==> path[best] <= #[trigger] path[j],
    ensures
        spec::witness(g, scope, s).len() == k - i,
        forall|c: int|
            0 <= c < k - i ==> #[trigger] spec::witness(g, scope, s)[c] == path[back_place(i, best, k - i, c)]
                as int,
{
    let x = spec::least_left(g, scope, s);
    let st = spec::stretch(g, scope, s, x);
    lemma_the_stretch_reads_the_walk(g, scope, s, path, i, k);
    lemma_the_least_place_of_the_stretch(g, scope, s, st, path, i, k, best);
    let w = spec::witness(g, scope, s);
    assert forall|c: int| 0 <= c < k - i implies #[trigger] w[c] == path[back_place(i, best, k - i, c)] as int by {
        lemma_around_is_back_place(i, k, best, c);
        let a = spec::around(k - 1 - best, c, k - i);
        assert(w[c] == st[a]);
    }
}

/// The witness cycle of what Kahn's order `s` leaves, as the driver
/// `super::witness_cycle` writes it: where a vertex is left, the first repeated
/// stretch of the walk back from the least vertex left, from its least vertex
/// in the direction of its arcs, which is a cycle (C1); and it reads each arc
/// once (C8). Where none is left, nothing.
#[verifier::loop_isolation(false)]
#[allow(clippy::too_many_arguments)]
fn witness_is_the_specification(
    start: Ghost<Seq<u32>>,
    tails: &[u32],
    heads: &[u32],
    scope: &[bool],
    order: Ghost<Seq<u32>>,
    taken: Ghost<int>,
    rank: &[u32],
    pred: &mut [u32],
    seen: &mut [u32],
    path: &mut [u32],
    cycle: &mut [u32],
) -> (out: (u32, GraphWork))
    requires
        rows(start@, tails@, heads@),
        scope@.len() == start@.len() - 1,
        order@.len() == scope@.len(),
        rank@.len() == scope@.len(),
        old(pred)@.len() == scope@.len(),
        old(seen)@.len() == scope@.len(),
        old(path)@.len() == scope@.len(),
        old(cycle)@.len() == scope@.len(),
        taken@ <= scope@.len(),
        spec::is_kahn_order(
            graph(start@, tails@, heads@, zeros(tails@.len()), zeros(tails@.len())),
            scope@,
            numbers(order@).take(taken@),
        ),
        forall|v: int|
            0 <= v < scope@.len() ==> (#[trigger] rank@[v] != NONE) == numbers(order@).take(taken@).contains(v),
    ensures
        ({
            let g = graph(start@, tails@, heads@, zeros(tails@.len()), zeros(tails@.len()));
            let s = numbers(order@).take(taken@);
            if exists|v: int| spec::left(g, scope@, s, v) {
                &&& out.0 as int == spec::witness(g, scope@, s).len()
                &&& forall|c: int|
                    0 <= c < out.0 ==> (#[trigger] final(cycle)@[c]) as int == spec::witness(g, scope@, s)[c]
                &&& spec::is_cycle(g, scope@, s, spec::witness(g, scope@, s))
            } else {
                out.0 == 0
            }
        }),
        out.1.scanned as int <= tails@.len(),
        out.1.moves == 0,
{
    let ghost n = scope@.len() as int;
    let ghost m = tails@.len() as int;
    let ghost g = graph(start@, tails@, heads@, zeros(m as nat), zeros(m as nat));
    let ghost s = numbers(order@).take(taken@);
    proof {
        lemma_rows_make_a_graph(start@, tails@, heads@, zeros(m as nat), zeros(m as nat));
        assert(n < NONE);
        assert forall|v: int| 0 <= v < n implies #[trigger] spec::left(g, scope@, s, v) == (scope@[v] && rank@[v]
            == NONE) by {}
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= pred@.len(),
            pred@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] pred@[v] == NONE,
        decreases pred@.len() - k,
    {
        if !fill_step(&mut k, &mut *pred, NONE) {
            break;
        }
    }
    let mut k: usize = 0;
    loop
        invariant
            k <= seen@.len(),
            seen@.len() == n,
            forall|v: int| 0 <= v < k ==> #[trigger] seen@[v] == NONE,
        decreases seen@.len() - k,
    {
        if !fill_step(&mut k, &mut *seen, NONE) {
            break;
        }
    }
    let mut work = GraphWork { scanned: 0, moves: 0 };
    let mut i: usize = 0;
    loop
        invariant
            i <= m,
            pred@.len() == n,
            work.scanned as int == i,
            work.moves == 0,
            forall|j: int| 0 <= j < m ==> ((#[trigger] tails@[j]) as int) < n,
            forall|v: int| 0 <= v < n && !(scope@[v] && rank@[v] == NONE) ==> #[trigger] pred@[v] == NONE,
            forall|v: int| 0 <= v < n && scope@[v] && rank@[v] == NONE ==> #[trigger] least_offered(g, scope@, s, pred@, i as int, v),
        decreases m - i,
    {
        let ghost (p0, i0) = (pred@, i as int);
        if !pred_step(&mut i, tails, heads, scope, rank, &mut *pred, &mut work) {
            break;
        }
        proof {
            assert forall|v: int| 0 <= v < n && scope@[v] && rank@[v] == NONE implies #[trigger] least_offered(
                g,
                scope@,
                s,
                pred@,
                i as int,
                v,
            ) by {
                assert(least_offered(g, scope@, s, p0, i0, v));
                if heads@[i0] as int == v {
                    assert(spec::feeds_left(g, scope@, s, i0, v) == (scope@[tails@[i0] as int] && rank@[tails@[i0]
                        as int] == NONE));
                }
            }
        }
    }
    let mut v: usize = 0;
    loop
        invariant
            v <= n,
            forall|w: int| #![trigger spec::left(g, scope@, s, w)] 0 <= w < v ==> !spec::left(g, scope@, s, w),
        decreases n - v,
    {
        if !least_left_step(&mut v, scope, rank) {
            break;
        }
    }
    if v == scope.len() {
        proof {
            assert(!exists|x: int| spec::left(g, scope@, s, x)) by {
                if exists|x: int| spec::left(g, scope@, s, x) {
                    let x = choose|x: int| spec::left(g, scope@, s, x);
                    assert(!spec::left(g, scope@, s, x));
                }
            }
        }
        return (0, work);
    }
    let ghost x0 = v as int;
    proof {
        assert(scope@[x0] && rank@[x0] == NONE);
        assert(spec::left(g, scope@, s, x0));
        spec::lemma_the_least_vertex_left(g, scope@, s, x0);
        let y = spec::least_left(g, scope@, s);
        assert(spec::left(g, scope@, s, y));
        assert(y <= x0);
        if y < x0 {
            assert(!spec::left(g, scope@, s, y));
        }
        assert(y == x0);
        assert forall|y: int| #[trigger] spec::left(g, scope@, s, y) implies pred@[y] as int == spec::predecessor(
            g,
            scope@,
            s,
            y,
        ) by {
            spec::lemma_a_vertex_left_has_a_least_predecessor_left(g, scope@, s, y);
            let p = spec::predecessor(g, scope@, s, y);
            let j = choose|j: int| #[trigger] spec::feeds_left(g, scope@, s, j, y) && g.tail[j] == p;
            assert(least_offered(g, scope@, s, pred@, m, y));
            let jj = choose|jj: int| 0 <= jj < m && #[trigger] spec::feeds_left(g, scope@, s, jj, y)
                && g.tail[jj] == pred@[y] as int;
            assert(pred@[y] as int <= p);
            assert(p <= pred@[y] as int);
        }
    }
    let mut x: u32 = v as u32;
    let mut k: u32 = 0;
    loop
        invariant
            seen@.len() == n,
            path@.len() == n,
            pred@.len() == n,
            k as int <= n,
            spec::left(g, scope@, s, x0),
            x as int == spec::back(g, scope@, s, x0, k as nat),
            forall|j: int| 0 <= j < k ==> (#[trigger] path@[j]) as int == spec::back(g, scope@, s, x0, j as nat),
            forall|j: int| 0 <= j < k ==> seen@[(#[trigger] path@[j]) as int] as int == j,
            forall|y: int| 0 <= y < n && #[trigger] seen@[y] != NONE ==> (seen@[y] as int) < k && path@[seen@[y]
                as int] as int == y,
            forall|a: nat, b: nat| #![trigger spec::back(g, scope@, s, x0, a), spec::back(g, scope@, s, x0, b)] a
                < b < k ==> spec::back(g, scope@, s, x0, a) != spec::back(g, scope@, s, x0, b),
            forall|y: int| #[trigger] spec::left(g, scope@, s, y) ==> pred@[y] as int == spec::predecessor(g, scope@, s, y),
        decreases n - k,
    {
        proof {
            spec::lemma_back_stays_left(g, scope@, s, x0, k as nat);
            if seen@[x as int] == NONE {
                let walk = Seq::new((k + 1) as nat, |j: int| spec::back(g, scope@, s, x0, j as nat));
                assert forall|j: int| 0 <= j < walk.len() implies 0 <= #[trigger] walk[j] < n by {
                    spec::lemma_back_stays_left(g, scope@, s, x0, j as nat);
                }
                assert forall|a: int, b: int| #![trigger walk[a], walk[b]] 0 <= a < b < walk.len() implies walk[a]
                    != walk[b] by {
                    if b == k {
                        assert(path@[a] as int == walk[a]);
                    } else {
                        assert(spec::back(g, scope@, s, x0, a as nat) != spec::back(g, scope@, s, x0, b as nat));
                    }
                }
                spec::lemma_distinct_within(walk, n as nat);
            }
        }
        let ghost (k0, x1, seen0, path0) = (k as int, x as int, seen@, path@);
        if !walk_back_step(&mut x, &mut k, &*pred, &mut *seen, &mut *path) {
            break;
        }
        proof {
            spec::lemma_back_stays_left(g, scope@, s, x0, k0 as nat);
            assert(spec::back(g, scope@, s, x0, k as nat) == spec::predecessor(g, scope@, s, spec::back(
                g,
                scope@,
                s,
                x0,
                k0 as nat,
            )));
            assert forall|a: int| 0 <= a < k0 implies (#[trigger] path0[a]) as int != x1 by {
                assert(seen0[path0[a] as int] as int == a);
            }
            assert forall|j: int| 0 <= j < k implies seen@[(#[trigger] path@[j]) as int] as int == j by {
                if j < k0 {
                    assert(path@[j] == path0[j]);
                    assert(path0[j] as int != x1);
                }
            }
            assert forall|y: int| 0 <= y < n && #[trigger] seen@[y] != NONE implies (seen@[y] as int) < k
                && path@[seen@[y] as int] as int == y by {
                if y != x1 {
                    assert(seen@[y] == seen0[y]);
                    assert((seen0[y] as int) < k0);
                    assert(path@[seen0[y] as int] == path0[seen0[y] as int]);
                }
            }
            assert forall|a: nat, b: nat| #![trigger spec::back(g, scope@, s, x0, a), spec::back(g, scope@, s, x0, b)]
                a < b < k implies spec::back(g, scope@, s, x0, a) != spec::back(g, scope@, s, x0, b) by {
                if b == k0 {
                    assert(path0[a as int] as int == spec::back(g, scope@, s, x0, a));
                    assert(path0[a as int] as int != x1);
                }
            }
        }
    }
    let ghost kk = k as int;
    proof {
        spec::lemma_back_stays_left(g, scope@, s, x0, k as nat);
    }
    let from = seen[x as usize];
    proof {
        spec::lemma_the_walk_back_repeats(g, scope@, s, x0);
        let j = spec::first_repeat(g, scope@, s, x0);
        assert(spec::back(g, scope@, s, x0, from as nat) == spec::back(g, scope@, s, x0, kk as nat));
        assert(spec::repeats_at(g, scope@, s, x0, kk as nat));
        if j < kk {
            let a = choose|a: nat| a < j && #[trigger] spec::back(g, scope@, s, x0, a) == spec::back(
                g,
                scope@,
                s,
                x0,
                j,
            );
            assert(spec::back(g, scope@, s, x0, a) != spec::back(g, scope@, s, x0, j));
        }
        if kk < j {
            assert(spec::back(g, scope@, s, x0, from as nat) != spec::back(g, scope@, s, x0, kk as nat));
        }
        assert(j == kk);
        let r = spec::repeated(g, scope@, s, x0);
        if r != from as int {
            if r < from as int {
                assert(spec::back(g, scope@, s, x0, r) != spec::back(g, scope@, s, x0, from as nat));
            } else {
                assert(spec::back(g, scope@, s, x0, from as nat) != spec::back(g, scope@, s, x0, r));
            }
        }
    }
    let mut j: u32 = from;
    let mut best: u32 = from;
    loop
        invariant
            from <= best,
            from <= j <= k,
            best < k,
            (k as int) <= path@.len(),
            forall|y: int| from <= y < j ==> path@[best as int] <= #[trigger] path@[y],
        decreases k - j,
    {
        if !least_place_step(&mut j, &mut best, k, &*path) {
            break;
        }
    }
    let length = k - from;
    let mut c: u32 = 0;
    proof {
        lemma_the_witness_reads_the_walk(g, scope@, s, path@, from as int, k as int, best as int);
    }
    loop
        invariant
            c <= length,
            cycle@.len() == n,
            length as int == k - from,
            from <= best,
            best < k,
            (k as int) <= path@.len(),
            path@.len() == n,
            forall|d: int| 0 <= d < c ==> (#[trigger] cycle@[d]) as int == spec::witness(g, scope@, s)[d],
            forall|d: int| 0 <= d < length ==> #[trigger] spec::witness(g, scope@, s)[d] == path@[back_place(
                from as int,
                best as int,
                length as int,
                d,
            )] as int,
        decreases length - c,
    {
        if !write_cycle_step(&mut c, from, best, length, &*path, &mut *cycle) {
            break;
        }
    }
    proof {
        spec::lemma_the_witness_is_a_cycle(g, scope@, s, x0);
    }
    (length, work)
}

} // verus!
