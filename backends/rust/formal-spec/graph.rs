// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The meaning of a graph statement over vertex numbers (docs/adr/0165, D2), as
//! Verus reads it, and the laws that say it means what D2 says (C2).
//!
//! This file holds specification functions and lemmas, and nothing that runs.
//! A file proved against it includes it by path under `cfg(verus_only)` as the
//! module `spec`, beside `fixpoint.rs` as the module `fixpoint`, and no crate
//! depends on it. It is changed by a commit of its own that names its reason
//! (docs/adr/0115, D11).
//!
//! The vertices are the numbers `0..n`, numbered in the order of their keys, so
//! the order of two numbers is the order of their keys (D5); an arc is a
//! position of the graph's arrays, with its tail, its head, its weight and the
//! rank of its entry's key among the edges' keys. What D2 says of keys it says
//! here of numbers and ranks.
//!
//! What it says:
//!
//! - An arc is a position whose tail and head are both vertices ([`is_arc`]): a
//!   head or a tail that is no vertex leaves no arc. A walk is a sequence of
//!   arcs, each one's head the next one's tail, from a root ([`walk_to`]); a
//!   root has the empty walk. [`reached`] is having one, and it is the least
//!   fixed point of [`reach_step`] ([`lemma_reach_is_the_least_fixed_point`]).
//! - The label of a walk is the sum of its arcs' weights and the count of its
//!   arcs, compared by the sum and then by the count ([`label`], [`below`]).
//!   Breadth-first search reads every weight as zero ([`cost`],
//!   [`lemma_breadth_first_search_reads_every_weight_as_zero`]). An arc adds at
//!   least `(0, 1)` and never lowers a label, and two labels keep their order
//!   when both are extended by one arc ([`lemma_an_arc_never_lowers_a_label`]),
//!   so a reached vertex has a least label ([`lemma_a_reached_vertex_has_a_least_label`]),
//!   a least walk is a path ([`lemma_a_least_walk_is_a_path`]) and a subpath of
//!   a least walk is least ([`lemma_a_vertex_reached_has_a_tight_arc`]).
//! - The arc a vertex keeps is, among the arcs into it whose tail is reached
//!   and whose tail's label plus its own is the vertex's label ([`tight`]), the
//!   one of the least tail and then the least rank ([`is_parent`]); its tail is
//!   the parent and its rank the via. The parents form a tree whose walks are
//!   least walks ([`lemma_the_parents_are_a_tree_of_least_walks`]), and
//!   [`first`] is the vertex after the root on that walk.
//! - Kahn's order ([`is_kahn_order`]) takes, of the vertices of a scope, always
//!   the least that has no arc from a vertex not yet taken; there is one
//!   ([`lemma_kahn_order_is_one`]), and it is a topological order of what it
//!   takes ([`lemma_kahn_order_is_topological`]). What it leaves ([`left`]) lies
//!   on a cycle or is reached from one ([`lemma_left_lies_on_or_after_a_cycle`]),
//!   and the witness cycle ([`witness`]) is a cycle ([`lemma_the_witness_is_a_cycle`]).
//! - A prune keeps the vertices reached and the arcs whose ends are both kept,
//!   and every walk from the roots is a walk of what it keeps
//!   ([`lemma_a_prune_keeps_every_walk_from_the_roots`]).

use super::fixpoint::{
    is_monotone, iterate, least_fixed_point, lemma_iterate_len, lemma_reaches_its_fixed_point,
    nothing, within,
};
use vstd::prelude::*;

verus! {

/// A graph of vertex numbers `0..n` and arcs at the positions of its arrays.
pub ghost struct Graph {
    pub n: nat,
    pub tail: Seq<int>,
    pub head: Seq<int>,
    pub weight: Seq<int>,
    pub rank: Seq<int>,
}

/// Every array holds one entry per position, and weights and ranks are never
/// negative.
pub open spec fn well_formed(g: Graph) -> bool {
    &&& g.tail.len() == g.head.len()
    &&& g.weight.len() == g.head.len()
    &&& g.rank.len() == g.head.len()
    &&& forall|i: int| 0 <= i < g.head.len() ==> #[trigger] g.weight[i] >= 0
    &&& forall|i: int| 0 <= i < g.head.len() ==> #[trigger] g.rank[i] >= 0
}

pub open spec fn is_vertex(g: Graph, v: int) -> bool {
    0 <= v < g.n
}

/// A position whose two ends are vertices: an entry with an end that is no
/// vertex is no arc (the subgraph induced on the vertices, D1).
pub open spec fn is_arc(g: Graph, i: int) -> bool {
    &&& 0 <= i < g.head.len()
    &&& is_vertex(g, g.tail[i])
    &&& is_vertex(g, g.head[i])
}

/// A root that is a vertex: a root that is no vertex is no root (D2).
pub open spec fn is_root(g: Graph, roots: Seq<int>, v: int) -> bool {
    is_vertex(g, v) && roots.contains(v)
}

/// What one arc adds to the sum of a label: its weight, or nothing where every
/// weight is read as zero.
pub open spec fn cost(g: Graph, weighted: bool, i: int) -> int {
    if weighted {
        g.weight[i]
    } else {
        0
    }
}

/// What one arc adds to a label: its cost, and one arc.
pub open spec fn step(g: Graph, weighted: bool, i: int) -> (int, int) {
    (cost(g, weighted, i), 1)
}

pub open spec fn add(a: (int, int), b: (int, int)) -> (int, int) {
    (a.0 + b.0, a.1 + b.1)
}

/// The label of a walk: the sum of its arcs' costs and the count of its arcs.
pub open spec fn label(g: Graph, weighted: bool, p: Seq<int>) -> (int, int)
    decreases p.len(),
{
    if p.len() == 0 {
        (0, 0)
    } else {
        add(label(g, weighted, p.drop_last()), step(g, weighted, p.last()))
    }
}

/// A label extended by one arc.
pub open spec fn extend(l: (int, int), g: Graph, weighted: bool, i: int) -> (int, int) {
    add(l, step(g, weighted, i))
}

/// One label below another: by the sum, and then by the count.
pub open spec fn below(a: (int, int), b: (int, int)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// The arc at `k - 1` ends where the arc at `k` starts.
pub open spec fn link(g: Graph, p: Seq<int>, k: int) -> bool {
    g.head[p[k - 1]] == g.tail[p[k]]
}

/// A sequence of arcs, each one's head the next one's tail.
pub open spec fn is_walk(g: Graph, p: Seq<int>) -> bool {
    &&& forall|k: int| 0 <= k < p.len() ==> is_arc(g, #[trigger] p[k])
    &&& forall|k: int| 0 < k < p.len() ==> #[trigger] link(g, p, k)
}

/// A walk from a root to `v`; a root has the empty walk.
pub open spec fn walk_to(g: Graph, roots: Seq<int>, p: Seq<int>, v: int) -> bool {
    &&& is_walk(g, p)
    &&& is_vertex(g, v)
    &&& if p.len() == 0 {
        is_root(g, roots, v)
    } else {
        is_root(g, roots, g.tail[p[0]]) && g.head[p.last()] == v
    }
}

/// `v` has a walk from the roots: it is in `Reach(G, R)`.
pub open spec fn reached(g: Graph, roots: Seq<int>, v: int) -> bool {
    exists|p: Seq<int>| #[trigger] walk_to(g, roots, p, v)
}

/// `l` is the least label of a walk to `v`.
pub open spec fn is_least(g: Graph, roots: Seq<int>, weighted: bool, v: int, l: (int, int)) -> bool {
    &&& exists|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == l
    &&& forall|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) ==> !below(label(g, weighted, p), l)
}

/// The label of a vertex reached: the least label of a walk to it.
pub open spec fn label_of(g: Graph, roots: Seq<int>, weighted: bool, v: int) -> (int, int) {
    choose|l: (int, int)| #[trigger] is_least(g, roots, weighted, v, l)
}

/// An arc into `v` whose tail is reached and whose tail's label plus its own is
/// the label of `v`.
pub open spec fn tight(g: Graph, roots: Seq<int>, weighted: bool, i: int, v: int) -> bool {
    &&& is_arc(g, i)
    &&& g.head[i] == v
    &&& reached(g, roots, g.tail[i])
    &&& extend(label_of(g, roots, weighted, g.tail[i]), g, weighted, i) == label_of(
        g,
        roots,
        weighted,
        v,
    )
}

/// A tail and a rank no later than another: by the tail, and then by the rank.
pub open spec fn not_after(a: (int, int), b: (int, int)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 <= b.1)
}

/// `u` is the parent of `v` and `r` its via: the tail and the rank of the tight
/// arc into `v` of the least tail, and among the arcs of that tail the least
/// rank.
pub open spec fn is_parent(g: Graph, roots: Seq<int>, weighted: bool, v: int, u: int, r: int) -> bool {
    &&& exists|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u && g.rank[i] == r
    &&& forall|i: int| #[trigger]
        tight(g, roots, weighted, i, v) ==> not_after((u, r), (g.tail[i], g.rank[i]))
}

/// `u` is the parent of `v`, by some via.
pub open spec fn has_parent(g: Graph, roots: Seq<int>, weighted: bool, v: int, u: int) -> bool {
    exists|r: int| #[trigger] is_parent(g, roots, weighted, v, u, r)
}

/// The parent of a vertex reached that is no root.
pub open spec fn parent_of(g: Graph, roots: Seq<int>, weighted: bool, v: int) -> int {
    choose|u: int| #[trigger] has_parent(g, roots, weighted, v, u)
}

/// The walk of parents from `v`, followed at most `k` times, to the vertex after
/// a root: `v` itself where its parent is a root.
pub open spec fn first_within(g: Graph, roots: Seq<int>, weighted: bool, v: int, k: nat) -> int
    decreases k,
{
    if k == 0 {
        -1
    } else {
        let u = parent_of(g, roots, weighted, v);
        if is_root(g, roots, u) {
            v
        } else {
            first_within(g, roots, weighted, u, (k - 1) as nat)
        }
    }
}

/// The vertex after the root on the walk of parents from the root to `v`; `-1`,
/// none, for a root.
pub open spec fn first(g: Graph, roots: Seq<int>, weighted: bool, v: int) -> int {
    if is_root(g, roots, v) {
        -1
    } else {
        first_within(g, roots, weighted, v, label_of(g, roots, weighted, v).1 as nat)
    }
}

/// An arc into `v` whose tail `x` holds.
pub open spec fn feeds(g: Graph, x: Seq<bool>, i: int, v: int) -> bool {
    is_arc(g, i) && g.head[i] == v && x[g.tail[i]]
}

/// The operator whose least fixed point is `Reach`: the roots, and the head of
/// every arc whose tail the subset holds.
pub open spec fn reach_step(g: Graph, roots: Seq<int>) -> spec_fn(Seq<bool>) -> Seq<bool> {
    |x: Seq<bool>|
        Seq::new(g.n, |v: int| is_root(g, roots, v) || exists|i: int| #[trigger] feeds(g, x, i, v))
}

/// `Reach(G, R)` as the least fixed point of [`reach_step`] (D10).
pub open spec fn reach(g: Graph, roots: Seq<int>) -> Seq<bool> {
    least_fixed_point(reach_step(g, roots), g.n)
}

/// The graph with every weight zero.
pub open spec fn zeroed(g: Graph) -> Graph {
    Graph { n: g.n, tail: g.tail, head: g.head, weight: Seq::new(g.head.len(), |i: int| 0), rank: g.rank }
}

/// The positions of a sequence of arcs are positions of the graph.
pub open spec fn in_range(g: Graph, p: Seq<int>) -> bool {
    forall|k: int| 0 <= k < p.len() ==> 0 <= #[trigger] p[k] < g.head.len()
}

/// The vertices a nonempty walk visits: its first tail, then each head.
pub open spec fn visits(g: Graph, p: Seq<int>) -> Seq<int> {
    Seq::new(
        (p.len() + 1) as nat,
        |k: int|
            if k == 0 {
                g.tail[p[0]]
            } else {
                g.head[p[k - 1]]
            },
    )
}

/// An arc between two vertices of a scope (`scope[v]` holds of each vertex in
/// it): all of them, or those reached from the roots.
pub open spec fn inside(g: Graph, scope: Seq<bool>, i: int) -> bool {
    is_arc(g, i) && scope[g.tail[i]] && scope[g.head[i]]
}

/// `v` may be taken after `taken`: a vertex of the scope not taken, with no
/// arc from a vertex of the scope not yet taken.
pub open spec fn free(g: Graph, scope: Seq<bool>, taken: Seq<int>, v: int) -> bool {
    &&& is_vertex(g, v)
    &&& scope[v]
    &&& !taken.contains(v)
    &&& forall|i: int| #[trigger] inside(g, scope, i) && g.head[i] == v ==> taken.contains(g.tail[i])
}

/// `s` is the order Kahn's algorithm takes the vertices of a scope in when it
/// always takes the least vertex that is free, until none is.
pub open spec fn is_kahn_order(g: Graph, scope: Seq<bool>, s: Seq<int>) -> bool {
    &&& forall|k: int| 0 <= k < s.len() ==> #[trigger] free(g, scope, s.take(k), s[k])
    &&& forall|k: int, u: int|
        #![trigger free(g, scope, s.take(k), u)]
        0 <= k < s.len() && u < s[k] ==> !free(g, scope, s.take(k), u)
    &&& forall|v: int| #![trigger free(g, scope, s, v)] !free(g, scope, s, v)
}

/// A vertex of the scope that Kahn's order `s` never takes.
pub open spec fn left(g: Graph, scope: Seq<bool>, s: Seq<int>, v: int) -> bool {
    is_vertex(g, v) && scope[v] && !s.contains(v)
}

/// An arc of the scope into `v` from a vertex left.
pub open spec fn feeds_left(g: Graph, scope: Seq<bool>, s: Seq<int>, i: int, v: int) -> bool {
    inside(g, scope, i) && g.head[i] == v && left(g, scope, s, g.tail[i])
}

/// `u` is the least of the predecessors of `v` among the vertices left.
pub open spec fn is_least_predecessor(g: Graph, scope: Seq<bool>, s: Seq<int>, v: int, u: int) -> bool {
    &&& exists|i: int| #[trigger] feeds_left(g, scope, s, i, v) && g.tail[i] == u
    &&& forall|i: int| #[trigger] feeds_left(g, scope, s, i, v) ==> u <= g.tail[i]
}

/// The least predecessor among the vertices left of a vertex left.
pub open spec fn predecessor(g: Graph, scope: Seq<bool>, s: Seq<int>, v: int) -> int {
    choose|u: int| #[trigger] is_least_predecessor(g, scope, s, v, u)
}

/// The vertex `k` steps from `x`, each step to the least predecessor left.
pub open spec fn back(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int, k: nat) -> int
    decreases k,
{
    if k == 0 {
        x
    } else {
        predecessor(g, scope, s, back(g, scope, s, x, (k - 1) as nat))
    }
}

/// The walk back from `x` meets at step `j` a vertex it met before.
pub open spec fn repeats_at(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int, j: nat) -> bool {
    exists|i: nat| i < j && #[trigger] back(g, scope, s, x, i) == back(g, scope, s, x, j)
}

/// The first step of the walk back from `x` that repeats a vertex.
pub open spec fn first_repeat(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int) -> nat {
    choose|j: nat|
        #![trigger repeats_at(g, scope, s, x, j)]
        repeats_at(g, scope, s, x, j) && forall|k: nat|
            #![trigger repeats_at(g, scope, s, x, k)]
            k < j ==> !repeats_at(g, scope, s, x, k)
}

/// The step the first repeated vertex was met at before.
pub open spec fn repeated(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int) -> nat {
    choose|i: nat|
        #![trigger back(g, scope, s, x, i)]
        i < first_repeat(g, scope, s, x) && back(g, scope, s, x, i) == back(
            g,
            scope,
            s,
            x,
            first_repeat(g, scope, s, x),
        )
}

/// The first repeated stretch of the walk back from `x`, written in the
/// direction of its arcs: from the step before the repeat back to the step
/// first met.
pub open spec fn stretch(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int) -> Seq<int> {
    let i = repeated(g, scope, s, x);
    let j = first_repeat(g, scope, s, x);
    Seq::new((j - i) as nat, |k: int| back(g, scope, s, x, (j - 1 - k) as nat))
}

/// The least vertex left.
pub open spec fn least_left(g: Graph, scope: Seq<bool>, s: Seq<int>) -> int {
    choose|x: int|
        #![trigger left(g, scope, s, x)]
        left(g, scope, s, x) && forall|y: int| #[trigger] left(g, scope, s, y) ==> x <= y
}

/// `t` is a place of the least of a sequence's elements.
pub open spec fn is_least_place(c: Seq<int>, t: int) -> bool {
    0 <= t < c.len() && forall|k: int| 0 <= k < c.len() ==> c[t] <= #[trigger] c[k]
}

/// The place of the least of a sequence's elements.
pub open spec fn least_place(c: Seq<int>) -> int {
    choose|t: int| #[trigger] is_least_place(c, t)
}

/// The place `k` after `t` around a cycle of `length`.
pub open spec fn around(t: int, k: int, length: int) -> int {
    if t + k < length {
        t + k
    } else {
        t + k - length
    }
}

/// The place after `k` around a cycle of `length`.
pub open spec fn next(k: int, length: int) -> int {
    if k + 1 < length {
        k + 1
    } else {
        0
    }
}

/// The witness cycle of what Kahn's order leaves: the first repeated stretch
/// of the walk back from the least vertex left, written from its least vertex
/// in the direction of its arcs.
pub open spec fn witness(g: Graph, scope: Seq<bool>, s: Seq<int>) -> Seq<int> {
    let c = stretch(g, scope, s, least_left(g, scope, s));
    let t = least_place(c);
    Seq::new(c.len(), |k: int| c[around(t, k, c.len() as int)])
}

/// An arc of the scope from `u` to `v`.
pub open spec fn arc_between(g: Graph, scope: Seq<bool>, u: int, v: int) -> bool {
    exists|i: int| #[trigger] inside(g, scope, i) && g.tail[i] == u && g.head[i] == v
}

/// `c` is a cycle of vertices left: distinct, each with an arc to the next and
/// the last to the first.
pub open spec fn is_cycle(g: Graph, scope: Seq<bool>, s: Seq<int>, c: Seq<int>) -> bool {
    &&& c.len() >= 1
    &&& forall|k: int| 0 <= k < c.len() ==> left(g, scope, s, #[trigger] c[k])
    &&& forall|k: int, l: int| #![trigger c[k], c[l]] 0 <= k < l < c.len() ==> c[k] != c[l]
    &&& forall|k: int|
        0 <= k < c.len() ==> #[trigger] arc_between(g, scope, c[k], c[next(k, c.len() as int)])
}

/// `q` is a walk of vertices from `u` to `v`, each with an arc to the next.
pub open spec fn leads(g: Graph, scope: Seq<bool>, q: Seq<int>, u: int, v: int) -> bool {
    &&& q.len() >= 1
    &&& q[0] == u
    &&& q.last() == v
    &&& forall|k: int| 0 <= k < q.len() - 1 ==> #[trigger] arc_between(g, scope, q[k], q[k + 1])
}

/// `v` lies on the cycle `c` or is reached from it.
pub open spec fn on_or_after(g: Graph, scope: Seq<bool>, s: Seq<int>, c: Seq<int>, v: int) -> bool {
    &&& is_cycle(g, scope, s, c)
    &&& exists|a: int, q: Seq<int>| 0 <= a < c.len() && #[trigger] leads(g, scope, q, c[a], v)
}

/// The least number at or below `k` that `holds` is true of, where it is true
/// only of numbers that are not negative: every set of naturals that holds one
/// holds a least.
pub proof fn lemma_least_number(holds: spec_fn(int) -> bool, k: int) -> (m: int)
    requires
        holds(k),
        forall|j: int| #[trigger] holds(j) ==> j >= 0,
    ensures
        holds(m),
        0 <= m <= k,
        forall|j: int| #![trigger holds(j)] j < m ==> !holds(j),
    decreases k,
{
    if exists|j: int| j < k && #[trigger] holds(j) {
        let j = choose|j: int| j < k && #[trigger] holds(j);
        lemma_least_number(holds, j)
    } else {
        k
    }
}

/// A sequence of distinct numbers below `n` holds at most `n` of them.
pub proof fn lemma_distinct_within(s: Seq<int>, n: nat)
    requires
        forall|k: int| #![trigger s[k]] 0 <= k < s.len() ==> 0 <= s[k] && s[k] < n,
        forall|k: int, l: int| #![trigger s[k], s[l]] 0 <= k < l < s.len() ==> s[k] != s[l],
    ensures
        s.len() <= n,
    decreases n,
{
    if n == 0 {
        if s.len() > 0 {
            assert(s[0] < n);
        }
    } else {
        let top = n - 1;
        if exists|k: int| 0 <= k < s.len() && #[trigger] s[k] == top {
            let at = choose|k: int| 0 <= k < s.len() && #[trigger] s[k] == top;
            let t = Seq::new((s.len() - 1) as nat, |m: int| if m < at { s[m] } else { s[m + 1] });
            assert forall|m: int| 0 <= m < t.len() implies 0 <= #[trigger] t[m] < top by {
                if m < at {
                    assert(s[m] != s[at]);
                } else {
                    assert(s[at] != s[m + 1]);
                }
            }
            assert forall|m: int, o: int| #![trigger t[m], t[o]] 0 <= m < o < t.len() implies t[m]
                != t[o] by {
                let x = if m < at { m } else { m + 1 };
                let y = if o < at { o } else { o + 1 };
                assert(t[m] == s[x]);
                assert(t[o] == s[y]);
                assert(x < y);
            }
            lemma_distinct_within(t, top as nat);
        } else {
            assert forall|k: int| 0 <= k < s.len() implies 0 <= #[trigger] s[k] < top by {
                assert(s[k] != top);
            }
            lemma_distinct_within(s, top as nat);
        }
    }
}

/// The arcs of a walk are positions of the graph.
pub proof fn lemma_walk_in_range(g: Graph, roots: Seq<int>, p: Seq<int>, v: int)
    requires
        walk_to(g, roots, p, v),
    ensures
        in_range(g, p),
{
    assert forall|k: int| 0 <= k < p.len() implies 0 <= #[trigger] p[k] < g.head.len() by {
        assert(is_arc(g, p[k]));
    }
}

/// A label is extended by the arc pushed on its walk.
pub proof fn lemma_label_push(g: Graph, weighted: bool, p: Seq<int>, i: int)
    ensures
        label(g, weighted, p.push(i)) == extend(label(g, weighted, p), g, weighted, i),
{
    assert(p.push(i).drop_last() =~= p);
    assert(p.push(i).last() == i);
}

/// The label of a walk counts its arcs, and its sum is never negative.
pub proof fn lemma_label_counts(g: Graph, weighted: bool, p: Seq<int>)
    requires
        well_formed(g),
        in_range(g, p),
    ensures
        label(g, weighted, p).1 == p.len(),
        label(g, weighted, p).0 >= 0,
    decreases p.len(),
{
    if p.len() > 0 {
        let q = p.drop_last();
        assert forall|k: int| 0 <= k < q.len() implies 0 <= #[trigger] q[k] < g.head.len() by {
            assert(q[k] == p[k]);
        }
        lemma_label_counts(g, weighted, q);
        assert(0 <= p[p.len() - 1] < g.head.len());
        assert(g.weight[p.last()] >= 0);
    }
}

/// The sum of a walk's label is at most its count of arcs times the largest
/// weight.
pub proof fn lemma_label_bounds(g: Graph, weighted: bool, p: Seq<int>, most: int)
    requires
        well_formed(g),
        in_range(g, p),
        most >= 0,
        forall|i: int| 0 <= i < g.head.len() ==> #[trigger] g.weight[i] <= most,
    ensures
        label(g, weighted, p).0 <= p.len() * most,
    decreases p.len(),
{
    if p.len() > 0 {
        let q = p.drop_last();
        assert forall|k: int| 0 <= k < q.len() implies 0 <= #[trigger] q[k] < g.head.len() by {
            assert(q[k] == p[k]);
        }
        lemma_label_bounds(g, weighted, q, most);
        assert(0 <= p[p.len() - 1] < g.head.len());
        assert(g.weight[p.last()] <= most);
        assert(cost(g, weighted, p.last()) <= most);
        assert(q.len() * most + most == p.len() * most) by (nonlinear_arith)
            requires
                q.len() + 1 == p.len(),
        ;
    }
}

/// The label of two walks one after the other is the sum of their labels.
pub proof fn lemma_label_join(g: Graph, weighted: bool, p: Seq<int>, q: Seq<int>)
    ensures
        label(g, weighted, p + q) == add(label(g, weighted, p), label(g, weighted, q)),
    decreases q.len(),
{
    if q.len() == 0 {
        assert(p + q =~= p);
    } else {
        let r = q.drop_last();
        lemma_label_join(g, weighted, p, r);
        assert((p + q).drop_last() =~= p + r);
        assert((p + q).last() == q.last());
    }
}

/// Breadth-first search is the search whose weights are zero: a walk's label
/// read with every weight as zero is its label in the graph whose weights are
/// zero (C2).
pub proof fn lemma_breadth_first_search_reads_every_weight_as_zero(g: Graph, p: Seq<int>)
    requires
        in_range(g, p),
    ensures
        label(g, false, p) == label(zeroed(g), true, p),
    decreases p.len(),
{
    if p.len() > 0 {
        let q = p.drop_last();
        assert forall|k: int| 0 <= k < q.len() implies 0 <= #[trigger] q[k] < g.head.len() by {
            assert(q[k] == p[k]);
        }
        lemma_breadth_first_search_reads_every_weight_as_zero(g, q);
        assert(0 <= p[p.len() - 1] < g.head.len());
        assert(zeroed(g).weight[p.last()] == 0);
    }
}

/// An arc adds at least `(0, 1)` to a label, so it never lowers one, and two
/// labels keep their order when both are extended by one arc (isotonicity,
/// Knuth 1977; Sobrinho 2002): a subpath of a least walk is least (C2).
pub proof fn lemma_an_arc_never_lowers_a_label(
    g: Graph,
    weighted: bool,
    a: (int, int),
    b: (int, int),
    i: int,
)
    requires
        well_formed(g),
        0 <= i < g.head.len(),
    ensures
        below(a, extend(a, g, weighted, i)),
        below(a, b) ==> below(extend(a, g, weighted, i), extend(b, g, weighted, i)),
        !below(b, a) ==> !below(extend(b, g, weighted, i), extend(a, g, weighted, i)),
{
    assert(g.weight[i] >= 0);
}

/// An arc pushed on a walk to its tail makes a walk to its head.
pub proof fn lemma_walk_push(g: Graph, roots: Seq<int>, p: Seq<int>, i: int)
    requires
        is_arc(g, i),
        walk_to(g, roots, p, g.tail[i]),
    ensures
        walk_to(g, roots, p.push(i), g.head[i]),
{
    let q = p.push(i);
    assert forall|k: int| 0 <= k < q.len() implies is_arc(g, #[trigger] q[k]) by {
        if k < p.len() {
            assert(q[k] == p[k]);
        } else {
            assert(q[k] == i);
        }
    }
    assert forall|k: int| 0 < k < q.len() implies #[trigger] link(g, q, k) by {
        if k < p.len() {
            assert(q[k] == p[k]);
            assert(q[k - 1] == p[k - 1]);
            assert(link(g, p, k));
        } else {
            assert(q[k] == i);
            assert(q[k - 1] == p.last());
        }
    }
    if p.len() > 0 {
        assert(q[0] == p[0]);
    } else {
        assert(q[0] == i);
    }
    assert(q.last() == i);
}

/// A walk less its last arc is a walk to that arc's tail.
pub proof fn lemma_walk_prefix(g: Graph, roots: Seq<int>, p: Seq<int>, v: int)
    requires
        walk_to(g, roots, p, v),
        p.len() > 0,
    ensures
        walk_to(g, roots, p.drop_last(), g.tail[p.last()]),
        is_arc(g, p.last()),
        g.head[p.last()] == v,
        p.drop_last().push(p.last()) == p,
{
    let q = p.drop_last();
    let last = p.len() - 1;
    assert(p.last() == p[last]);
    assert(is_arc(g, p[last]));
    assert forall|k: int| 0 <= k < q.len() implies is_arc(g, #[trigger] q[k]) by {
        assert(q[k] == p[k]);
    }
    assert forall|k: int| 0 < k < q.len() implies #[trigger] link(g, q, k) by {
        assert(q[k] == p[k]);
        assert(q[k - 1] == p[k - 1]);
        assert(link(g, p, k));
    }
    if q.len() > 0 {
        assert(q[0] == p[0]);
        assert(q.last() == p[last - 1]);
        assert(link(g, p, last));
    } else {
        assert(p[0] == p[last]);
    }
    assert(q.push(p.last()) =~= p);
}

/// Two least labels of one vertex are one label.
pub proof fn lemma_least_is_one(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
    a: (int, int),
    b: (int, int),
)
    requires
        is_least(g, roots, weighted, v, a),
        is_least(g, roots, weighted, v, b),
    ensures
        a == b,
{
    let pa = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == a;
    let pb = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == b;
    assert(!below(label(g, weighted, pa), b));
    assert(!below(label(g, weighted, pb), a));
}

/// A vertex reached has a least label, and that label is `label_of` (D2: every
/// set of labels has a least one).
pub proof fn lemma_a_reached_vertex_has_a_least_label(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
)
    requires
        well_formed(g),
        reached(g, roots, v),
    ensures
        is_least(g, roots, weighted, v, label_of(g, roots, weighted, v)),
        label_of(g, roots, weighted, v).0 >= 0,
        label_of(g, roots, weighted, v).1 >= 0,
{
    let p0 = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v);
    lemma_walk_in_range(g, roots, p0, v);
    lemma_label_counts(g, weighted, p0);
    let sums = |s: int|
        exists|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p).0 == s;
    assert forall|s: int| #[trigger] sums(s) implies s >= 0 by {
        let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p).0 == s;
        lemma_walk_in_range(g, roots, p, v);
        lemma_label_counts(g, weighted, p);
    }
    assert(sums(label(g, weighted, p0).0));
    let s = lemma_least_number(sums, label(g, weighted, p0).0);
    let counts = |c: int|
        exists|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == (s, c);
    let p1 = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p).0 == s;
    lemma_walk_in_range(g, roots, p1, v);
    lemma_label_counts(g, weighted, p1);
    assert(label(g, weighted, p1) == (s, label(g, weighted, p1).1));
    assert(counts(label(g, weighted, p1).1));
    assert forall|c: int| #[trigger] counts(c) implies c >= 0 by {
        let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == (s, c);
        lemma_walk_in_range(g, roots, p, v);
        lemma_label_counts(g, weighted, p);
    }
    let c = lemma_least_number(counts, label(g, weighted, p1).1);
    let l = (s, c);
    assert forall|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) implies !below(
        label(g, weighted, p),
        l,
    ) by {
        assert(sums(label(g, weighted, p).0));
        if label(g, weighted, p).0 == s {
            assert(label(g, weighted, p) == (s, label(g, weighted, p).1));
            assert(counts(label(g, weighted, p).1));
        }
    }
    assert(is_least(g, roots, weighted, v, l));
    lemma_least_is_one(g, roots, weighted, v, label_of(g, roots, weighted, v), l);
}

/// A vertex has a least label exactly when it is reached: `Reach` is the
/// domain of the labels (C2).
pub proof fn lemma_reach_is_the_domain_of_the_labels(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
)
    requires
        well_formed(g),
    ensures
        reached(g, roots, v) <==> exists|l: (int, int)| #[trigger] is_least(g, roots, weighted, v, l),
{
    if reached(g, roots, v) {
        lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, v);
    }
    if exists|l: (int, int)| #[trigger] is_least(g, roots, weighted, v, l) {
        let l = choose|l: (int, int)| #[trigger] is_least(g, roots, weighted, v, l);
        let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == l;
        assert(walk_to(g, roots, p, v));
    }
}

/// A root is reached, with the label zero.
pub proof fn lemma_a_root_has_label_zero(g: Graph, roots: Seq<int>, weighted: bool, v: int)
    requires
        well_formed(g),
        is_root(g, roots, v),
    ensures
        reached(g, roots, v),
        label_of(g, roots, weighted, v) == (0int, 0int),
{
    let e = Seq::<int>::empty();
    assert(walk_to(g, roots, e, v));
    assert(label(g, weighted, e) == (0int, 0int));
    assert forall|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) implies !below(
        label(g, weighted, p),
        (0int, 0int),
    ) by {
        lemma_walk_in_range(g, roots, p, v);
        lemma_label_counts(g, weighted, p);
    }
    assert(is_least(g, roots, weighted, v, (0int, 0int)));
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, v);
    lemma_least_is_one(g, roots, weighted, v, label_of(g, roots, weighted, v), (0int, 0int));
}

/// A vertex reached that is no root has a label of one arc or more.
pub proof fn lemma_no_root_has_label_zero(g: Graph, roots: Seq<int>, weighted: bool, v: int)
    requires
        well_formed(g),
        reached(g, roots, v),
        !is_root(g, roots, v),
    ensures
        label_of(g, roots, weighted, v).1 >= 1,
{
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, v);
    let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p)
        == label_of(g, roots, weighted, v);
    lemma_walk_in_range(g, roots, p, v);
    lemma_label_counts(g, weighted, p);
}

/// A vertex reached that is no root has a tight arc: the last arc of a least
/// walk to it, whose rest is a least walk to its tail (C2).
pub proof fn lemma_a_vertex_reached_has_a_tight_arc(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
) -> (i: int)
    requires
        well_formed(g),
        reached(g, roots, v),
        !is_root(g, roots, v),
    ensures
        tight(g, roots, weighted, i, v),
{
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, v);
    let l = label_of(g, roots, weighted, v);
    let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == l;
    assert(p.len() > 0);
    lemma_walk_prefix(g, roots, p, v);
    let q = p.drop_last();
    let i = p.last();
    let u = g.tail[i];
    assert(walk_to(g, roots, q, u));
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, u);
    let lu = label_of(g, roots, weighted, u);
    let pu = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, u) && label(g, weighted, p) == lu;
    lemma_walk_push(g, roots, pu, i);
    lemma_label_push(g, weighted, pu, i);
    lemma_label_push(g, weighted, q, i);
    assert(q.push(i) == p);
    assert(!below(label(g, weighted, q), lu));
    assert(walk_to(g, roots, pu.push(i), v));
    assert(!below(label(g, weighted, pu.push(i)), l));
    lemma_an_arc_never_lowers_a_label(g, weighted, lu, label(g, weighted, q), i);
    i
}

/// A tight arc comes from a vertex whose label is below its head's by the arc.
pub proof fn lemma_a_tight_arc_comes_from_below(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    i: int,
    v: int,
)
    requires
        well_formed(g),
        tight(g, roots, weighted, i, v),
    ensures
        reached(g, roots, v),
        label_of(g, roots, weighted, g.tail[i]).1 + 1 == label_of(g, roots, weighted, v).1,
        label_of(g, roots, weighted, g.tail[i]).0 + cost(g, weighted, i) == label_of(
            g,
            roots,
            weighted,
            v,
        ).0,
        below(label_of(g, roots, weighted, g.tail[i]), label_of(g, roots, weighted, v)),
{
    let u = g.tail[i];
    let pu = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, u);
    lemma_walk_push(g, roots, pu, i);
    assert(walk_to(g, roots, pu.push(i), v));
    assert(g.weight[i] >= 0);
}

/// A vertex reached that is no root has a parent and a via: of its tight arcs,
/// the one of the least tail, and among that tail's the least rank.
pub proof fn lemma_a_vertex_reached_has_a_parent(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
) -> (parent: (int, int))
    requires
        well_formed(g),
        reached(g, roots, v),
        !is_root(g, roots, v),
    ensures
        is_parent(g, roots, weighted, v, parent.0, parent.1),
{
    let i0 = lemma_a_vertex_reached_has_a_tight_arc(g, roots, weighted, v);
    let tails = |t: int| exists|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == t;
    assert forall|t: int| #[trigger] tails(t) implies t >= 0 by {
        let i = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == t;
        assert(is_arc(g, i));
    }
    assert(tails(g.tail[i0]));
    let u = lemma_least_number(tails, g.tail[i0]);
    let i1 = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u;
    let ranks = |r: int|
        exists|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u && g.rank[i] == r;
    assert forall|r: int| #[trigger] ranks(r) implies r >= 0 by {
        let i = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u && g.rank[i]
            == r;
        assert(is_arc(g, i));
        assert(g.rank[i] >= 0);
    }
    assert(is_arc(g, i1));
    assert(ranks(g.rank[i1]));
    let r = lemma_least_number(ranks, g.rank[i1]);
    assert forall|i: int| #[trigger] tight(g, roots, weighted, i, v) implies not_after(
        (u, r),
        (g.tail[i], g.rank[i]),
    ) by {
        assert(tails(g.tail[i]));
        if g.tail[i] == u {
            assert(ranks(g.rank[i]));
        }
    }
    (u, r)
}

/// A vertex has one parent and one via.
pub proof fn lemma_the_parent_is_one(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
    u1: int,
    r1: int,
    u2: int,
    r2: int,
)
    requires
        is_parent(g, roots, weighted, v, u1, r1),
        is_parent(g, roots, weighted, v, u2, r2),
    ensures
        u1 == u2,
        r1 == r2,
{
    let i1 = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u1 && g.rank[i] == r1;
    let i2 = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u2 && g.rank[i] == r2;
    assert(not_after((u1, r1), (g.tail[i2], g.rank[i2])));
    assert(not_after((u2, r2), (g.tail[i1], g.rank[i1])));
}

/// `parent_of` is the parent of a vertex reached that is no root.
pub proof fn lemma_parent_of(g: Graph, roots: Seq<int>, weighted: bool, v: int)
    requires
        well_formed(g),
        reached(g, roots, v),
        !is_root(g, roots, v),
    ensures
        exists|r: int| #[trigger] is_parent(g, roots, weighted, v, parent_of(g, roots, weighted, v), r),
{
    let found = lemma_a_vertex_reached_has_a_parent(g, roots, weighted, v);
    assert(is_parent(g, roots, weighted, v, found.0, found.1));
    assert(has_parent(g, roots, weighted, v, found.0));
    assert(has_parent(g, roots, weighted, v, parent_of(g, roots, weighted, v)));
}

/// The parents form a tree whose walks are least walks: every vertex reached
/// has a least walk from a root each of whose arcs is the arc its head keeps,
/// so the walk of parents from it ends at a root (C2; CLRS Corollary 24.7).
pub proof fn lemma_the_parents_are_a_tree_of_least_walks(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    v: int,
    k: nat,
)
    requires
        well_formed(g),
        reached(g, roots, v),
        k == label_of(g, roots, weighted, v).1,
    ensures
        exists|p: Seq<int>|
            #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == label_of(g, roots, weighted, v)
                && forall|t: int|
                0 <= t < p.len() ==> is_parent(
                    g,
                    roots,
                    weighted,
                    g.head[#[trigger] p[t]],
                    g.tail[p[t]],
                    g.rank[p[t]],
                ),
    decreases k,
{
    if is_root(g, roots, v) {
        lemma_a_root_has_label_zero(g, roots, weighted, v);
        let e = Seq::<int>::empty();
        assert(walk_to(g, roots, e, v));
        assert(label(g, weighted, e) == label_of(g, roots, weighted, v));
    } else {
        let parent = lemma_a_vertex_reached_has_a_parent(g, roots, weighted, v);
        let u = parent.0;
        let r = parent.1;
        let i = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u && g.rank[i] == r;
        lemma_a_tight_arc_comes_from_below(g, roots, weighted, i, v);
        lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, u);
        lemma_the_parents_are_a_tree_of_least_walks(g, roots, weighted, u, (k - 1) as nat);
        let pu = choose|p: Seq<int>|
            #[trigger] walk_to(g, roots, p, u) && label(g, weighted, p) == label_of(g, roots, weighted, u)
                && forall|t: int|
                0 <= t < p.len() ==> is_parent(
                    g,
                    roots,
                    weighted,
                    g.head[#[trigger] p[t]],
                    g.tail[p[t]],
                    g.rank[p[t]],
                );
        lemma_walk_push(g, roots, pu, i);
        lemma_label_push(g, weighted, pu, i);
        let p = pu.push(i);
        assert forall|t: int| 0 <= t < p.len() implies is_parent(
            g,
            roots,
            weighted,
            g.head[#[trigger] p[t]],
            g.tail[p[t]],
            g.rank[p[t]],
        ) by {
            if t < pu.len() {
                assert(p[t] == pu[t]);
            } else {
                assert(p[t] == i);
            }
        }
        assert(walk_to(g, roots, p, v));
    }
}

/// The vertex after the root on the walk of parents: a vertex's own where its
/// parent is a root, and its parent's otherwise.
pub proof fn lemma_first_unfolds(g: Graph, roots: Seq<int>, weighted: bool, v: int)
    requires
        well_formed(g),
        reached(g, roots, v),
        !is_root(g, roots, v),
    ensures
        reached(g, roots, parent_of(g, roots, weighted, v)),
        first(g, roots, weighted, v) == (if is_root(g, roots, parent_of(g, roots, weighted, v)) {
            v
        } else {
            first(g, roots, weighted, parent_of(g, roots, weighted, v))
        }),
{
    lemma_parent_of(g, roots, weighted, v);
    let u = parent_of(g, roots, weighted, v);
    let r = choose|r: int| #[trigger] is_parent(g, roots, weighted, v, u, r);
    let i = choose|i: int| #[trigger] tight(g, roots, weighted, i, v) && g.tail[i] == u && g.rank[i] == r;
    lemma_a_tight_arc_comes_from_below(g, roots, weighted, i, v);
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, u);
    let k = label_of(g, roots, weighted, v).1;
    assert(k >= 1);
    assert(first(g, roots, weighted, v) == first_within(g, roots, weighted, v, k as nat));
    assert(first_within(g, roots, weighted, v, k as nat) == (if is_root(g, roots, u) {
        v
    } else {
        first_within(g, roots, weighted, u, (k - 1) as nat)
    }));
    assert(label_of(g, roots, weighted, u).1 as nat == (k - 1) as nat);
}

/// A least walk visits no vertex twice: a walk that does is cut at the repeat
/// into one of a lower label (C2).
pub proof fn lemma_a_cut_walk_is_lower(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    p: Seq<int>,
    v: int,
    a: int,
    b: int,
) -> (c: Seq<int>)
    requires
        well_formed(g),
        walk_to(g, roots, p, v),
        p.len() > 0,
        0 <= a < b <= p.len(),
        visits(g, p)[a] == visits(g, p)[b],
    ensures
        walk_to(g, roots, c, v),
        below(label(g, weighted, c), label(g, weighted, p)),
{
    let vs = visits(g, p);
    let front = p.take(a);
    let middle = p.subrange(a, b);
    let rear = p.skip(b);
    let c = front + rear;
    lemma_walk_in_range(g, roots, p, v);
    assert(p =~= (front + middle) + rear);
    lemma_label_join(g, weighted, front + middle, rear);
    lemma_label_join(g, weighted, front, middle);
    lemma_label_join(g, weighted, front, rear);
    assert forall|k: int| 0 <= k < middle.len() implies 0 <= #[trigger] middle[k] < g.head.len() by {
        assert(middle[k] == p[a + k]);
    }
    lemma_label_counts(g, weighted, middle);
    assert forall|k: int| 0 <= k < c.len() implies is_arc(g, #[trigger] c[k]) by {
        if k < a {
            assert(c[k] == p[k]);
        } else {
            assert(c[k] == p[b + k - a]);
        }
    }
    assert forall|k: int| 0 < k < c.len() implies #[trigger] link(g, c, k) by {
        if k < a {
            assert(c[k] == p[k]);
            assert(c[k - 1] == p[k - 1]);
            assert(link(g, p, k));
        } else if k == a {
            assert(c[k - 1] == p[a - 1]);
            assert(c[k] == p[b]);
            assert(vs[a] == g.head[p[a - 1]]);
            assert(vs[b] == g.head[p[b - 1]]);
            assert(link(g, p, b));
        } else {
            assert(c[k] == p[b + k - a]);
            assert(c[k - 1] == p[b + k - a - 1]);
            assert(link(g, p, b + k - a));
        }
    }
    assert(vs[0] == g.tail[p[0]]);
    assert(vs[b] == g.head[p[b - 1]]);
    assert(is_walk(g, c));
    if c.len() == 0 {
        assert(p.last() == p[b - 1]);
        assert(walk_to(g, roots, c, v));
    } else if a > 0 && b < p.len() {
        assert(c[0] == p[0]);
        assert(c.last() == p[p.len() - 1]);
        assert(walk_to(g, roots, c, v));
    } else if a > 0 {
        assert(c[0] == p[0]);
        assert(c.last() == p[a - 1]);
        assert(vs[a] == g.head[p[a - 1]]);
        assert(p.last() == p[b - 1]);
        assert(walk_to(g, roots, c, v));
    } else {
        assert(c[0] == p[b]);
        assert(link(g, p, b));
        assert(c.last() == p[p.len() - 1]);
        assert(walk_to(g, roots, c, v));
    }
    c
}

/// A least walk visits each vertex once.
pub proof fn lemma_a_least_walk_visits_no_vertex_twice(
    g: Graph,
    roots: Seq<int>,
    weighted: bool,
    p: Seq<int>,
    v: int,
)
    requires
        well_formed(g),
        walk_to(g, roots, p, v),
        p.len() > 0,
        is_least(g, roots, weighted, v, label(g, weighted, p)),
    ensures
        forall|a: int, b: int|
            #![trigger visits(g, p)[a], visits(g, p)[b]]
            0 <= a < b < visits(g, p).len() ==> visits(g, p)[a] != visits(g, p)[b],
{
    let vs = visits(g, p);
    assert forall|a: int, b: int| #![trigger vs[a], vs[b]] 0 <= a < b < vs.len() implies vs[a]
        != vs[b] by {
        if vs[a] == vs[b] {
            let c = lemma_a_cut_walk_is_lower(g, roots, weighted, p, v, a, b);
            assert(!below(label(g, weighted, c), label(g, weighted, p)));
        }
    }
}

/// A least walk is a path, so a vertex's label counts fewer arcs than there
/// are vertices (D2: "a least walk visits no vertex twice and is a path").
pub proof fn lemma_a_least_walk_is_a_path(g: Graph, roots: Seq<int>, weighted: bool, v: int)
    requires
        well_formed(g),
        reached(g, roots, v),
    ensures
        label_of(g, roots, weighted, v).1 < g.n,
        exists|p: Seq<int>|
            #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == label_of(g, roots, weighted, v)
                && p.len() < g.n,
{
    lemma_a_reached_vertex_has_a_least_label(g, roots, weighted, v);
    let l = label_of(g, roots, weighted, v);
    let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v) && label(g, weighted, p) == l;
    lemma_walk_in_range(g, roots, p, v);
    lemma_label_counts(g, weighted, p);
    if p.len() > 0 {
        lemma_a_least_walk_visits_no_vertex_twice(g, roots, weighted, p, v);
        let vs = visits(g, p);
        assert forall|k: int| 0 <= k < vs.len() implies 0 <= #[trigger] vs[k] < g.n by {
            if k == 0 {
                assert(is_arc(g, p[0]));
            } else {
                assert(is_arc(g, p[k - 1]));
            }
        }
        lemma_distinct_within(vs, g.n);
    }
}

/// [`reach_step`] is monotone on the subsets of the vertices.
pub proof fn lemma_reach_step_is_monotone(g: Graph, roots: Seq<int>)
    ensures
        is_monotone(reach_step(g, roots), g.n),
{
    let f = reach_step(g, roots);
    assert forall|x: Seq<bool>| x.len() == g.n implies (#[trigger] f(x)).len() == g.n by {}
    assert forall|x: Seq<bool>, y: Seq<bool>| x.len() == g.n && #[trigger] within(x, y) implies within(
        f(x),
        f(y),
    ) by {
        assert forall|v: int| 0 <= v < f(x).len() && #[trigger] f(x)[v] implies f(y)[v] by {
            if !is_root(g, roots, v) {
                let i = choose|i: int| #[trigger] feeds(g, x, i, v);
                assert(x[g.tail[i]]);
                assert(feeds(g, y, i, v));
            }
        }
    }
}

/// A subset that [`reach_step`] does not enlarge holds every vertex a walk from
/// the roots ends at.
pub proof fn lemma_walks_end_in_every_closed_set(
    g: Graph,
    roots: Seq<int>,
    x: Seq<bool>,
    p: Seq<int>,
    v: int,
)
    requires
        x.len() == g.n,
        within(reach_step(g, roots)(x), x),
        walk_to(g, roots, p, v),
    ensures
        x[v],
    decreases p.len(),
{
    let f = reach_step(g, roots);
    if p.len() == 0 {
        assert(f(x)[v]);
    } else {
        lemma_walk_prefix(g, roots, p, v);
        let i = p.last();
        lemma_walks_end_in_every_closed_set(g, roots, x, p.drop_last(), g.tail[i]);
        assert(feeds(g, x, i, v));
        assert(f(x)[v]);
    }
}

/// Every vertex a step of the iteration holds is reached.
pub proof fn lemma_iterates_are_reached(g: Graph, roots: Seq<int>, k: nat, v: int)
    requires
        0 <= v < g.n,
        iterate(reach_step(g, roots), g.n, k)[v],
    ensures
        reached(g, roots, v),
    decreases k,
{
    let f = reach_step(g, roots);
    if k == 0 {
        assert(!nothing(g.n)[v]);
    } else {
        let x = iterate(f, g.n, (k - 1) as nat);
        assert(f(x)[v]);
        if is_root(g, roots, v) {
            let e = Seq::<int>::empty();
            assert(walk_to(g, roots, e, v));
        } else {
            let i = choose|i: int| #[trigger] feeds(g, x, i, v);
            lemma_reach_step_is_monotone(g, roots);
            lemma_iterate_len(f, g.n, (k - 1) as nat);
            lemma_iterates_are_reached(g, roots, (k - 1) as nat, g.tail[i]);
            let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, g.tail[i]);
            lemma_walk_push(g, roots, p, i);
            assert(walk_to(g, roots, p.push(i), v));
        }
    }
}

/// `Reach` is the least fixed point of [`reach_step`] (C2; D10): a vertex is
/// reached exactly when the least fixed point holds it.
pub proof fn lemma_reach_is_the_least_fixed_point(g: Graph, roots: Seq<int>)
    ensures
        reach(g, roots).len() == g.n,
        forall|v: int| 0 <= v < g.n ==> #[trigger] reach(g, roots)[v] == reached(g, roots, v),
{
    let f = reach_step(g, roots);
    lemma_reach_step_is_monotone(g, roots);
    lemma_reaches_its_fixed_point(f, g.n);
    let l = least_fixed_point(f, g.n);
    assert(within(f(l), l));
    assert forall|v: int| 0 <= v < g.n implies #[trigger] reach(g, roots)[v] == reached(g, roots, v) by {
        if reached(g, roots, v) {
            let p = choose|p: Seq<int>| #[trigger] walk_to(g, roots, p, v);
            lemma_walks_end_in_every_closed_set(g, roots, l, p, v);
        }
        if l[v] {
            lemma_iterates_are_reached(g, roots, g.n, v);
        }
    }
}

/// A prune keeps every walk from the roots: each arc of one has both its ends
/// reached, so it is an arc of the subgraph induced on `Reach` (C2).
pub proof fn lemma_a_prune_keeps_every_walk_from_the_roots(
    g: Graph,
    roots: Seq<int>,
    p: Seq<int>,
    v: int,
)
    requires
        walk_to(g, roots, p, v),
    ensures
        forall|k: int|
            0 <= k < p.len() ==> reached(g, roots, g.tail[#[trigger] p[k]]) && reached(
                g,
                roots,
                g.head[p[k]],
            ),
    decreases p.len(),
{
    if p.len() > 0 {
        lemma_walk_prefix(g, roots, p, v);
        let q = p.drop_last();
        lemma_a_prune_keeps_every_walk_from_the_roots(g, roots, q, g.tail[p.last()]);
        assert forall|k: int| 0 <= k < p.len() implies reached(g, roots, g.tail[#[trigger] p[k]])
            && reached(g, roots, g.head[p[k]]) by {
            if k < q.len() {
                assert(q[k] == p[k]);
            } else {
                assert(p[k] == p.last());
                assert(walk_to(g, roots, q, g.tail[p[k]]));
                assert(walk_to(g, roots, p, g.head[p[k]]));
            }
        }
    }
}

/// Kahn's order takes each vertex at most once.
pub proof fn lemma_kahn_order_takes_each_once(g: Graph, scope: Seq<bool>, s: Seq<int>)
    requires
        is_kahn_order(g, scope, s),
    ensures
        forall|a: int, b: int| #![trigger s[a], s[b]] 0 <= a < b < s.len() ==> s[a] != s[b],
{
    assert forall|a: int, b: int| #![trigger s[a], s[b]] 0 <= a < b < s.len() implies s[a]
        != s[b] by {
        assert(free(g, scope, s.take(b), s[b]));
        assert(s.take(b)[a] == s[a]);
    }
}

/// Kahn's order is a topological order of the vertices it takes: an arc of the
/// scope between two of them goes from one taken earlier to one taken later
/// (C2; CLRS Exercise 22.4-5).
pub proof fn lemma_kahn_order_is_topological(
    g: Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    i: int,
    a: int,
    b: int,
)
    requires
        is_kahn_order(g, scope, s),
        inside(g, scope, i),
        0 <= a < s.len(),
        0 <= b < s.len(),
        s[a] == g.tail[i],
        s[b] == g.head[i],
    ensures
        a < b,
{
    lemma_kahn_order_takes_each_once(g, scope, s);
    assert(free(g, scope, s.take(b), s[b]));
    assert(s.take(b).contains(g.tail[i]));
    let j = choose|j: int| 0 <= j < s.take(b).len() && #[trigger] s.take(b)[j] == g.tail[i];
    assert(s.take(b)[j] == s[j]);
    if a < j {
        assert(s[a] != s[j]);
    } else if j < a {
        assert(s[j] != s[a]);
    }
}

/// Two Kahn's orders of one scope agree on every prefix both have.
pub proof fn lemma_kahn_prefixes_agree(g: Graph, scope: Seq<bool>, s1: Seq<int>, s2: Seq<int>, k: int)
    requires
        is_kahn_order(g, scope, s1),
        is_kahn_order(g, scope, s2),
        0 <= k <= s1.len(),
        k <= s2.len(),
    ensures
        s1.take(k) == s2.take(k),
    decreases k,
{
    if k > 0 {
        let j = k - 1;
        lemma_kahn_prefixes_agree(g, scope, s1, s2, j);
        assert(free(g, scope, s1.take(j), s1[j]));
        assert(free(g, scope, s2.take(j), s2[j]));
        if s1[j] < s2[j] {
            assert(!free(g, scope, s2.take(j), s1[j]));
        }
        if s2[j] < s1[j] {
            assert(!free(g, scope, s1.take(j), s2[j]));
        }
        assert(s1.take(k) =~= s1.take(j).push(s1[j]));
        assert(s2.take(k) =~= s2.take(j).push(s2[j]));
    } else {
        assert(s1.take(0) =~= s2.take(0));
    }
}

/// There is one Kahn's order of a scope: it is a function of the graph.
pub proof fn lemma_kahn_order_is_one(g: Graph, scope: Seq<bool>, s1: Seq<int>, s2: Seq<int>)
    requires
        is_kahn_order(g, scope, s1),
        is_kahn_order(g, scope, s2),
    ensures
        s1 == s2,
{
    if s1.len() < s2.len() {
        let k = s1.len() as int;
        lemma_kahn_prefixes_agree(g, scope, s1, s2, k);
        assert(s1.take(k) =~= s1);
        assert(free(g, scope, s2.take(k), s2[k]));
        assert(!free(g, scope, s1, s2[k]));
    } else if s2.len() < s1.len() {
        let k = s2.len() as int;
        lemma_kahn_prefixes_agree(g, scope, s1, s2, k);
        assert(s2.take(k) =~= s2);
        assert(free(g, scope, s1.take(k), s1[k]));
        assert(!free(g, scope, s2, s1[k]));
    } else {
        let k = s1.len() as int;
        lemma_kahn_prefixes_agree(g, scope, s1, s2, k);
        assert(s1.take(k) =~= s1);
        assert(s2.take(k) =~= s2);
    }
}

/// A vertex Kahn's order leaves has a least predecessor among the vertices
/// left, with an arc from it.
pub proof fn lemma_a_vertex_left_has_a_least_predecessor_left(
    g: Graph,
    scope: Seq<bool>,
    s: Seq<int>,
    v: int,
)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, v),
    ensures
        is_least_predecessor(g, scope, s, v, predecessor(g, scope, s, v)),
        left(g, scope, s, predecessor(g, scope, s, v)),
        arc_between(g, scope, predecessor(g, scope, s, v), v),
{
    assert(!free(g, scope, s, v));
    assert(exists|i: int|
        #[trigger] inside(g, scope, i) && g.head[i] == v && !s.contains(g.tail[i]));
    let i0 = choose|i: int| #[trigger] inside(g, scope, i) && g.head[i] == v && !s.contains(g.tail[i]);
    assert(feeds_left(g, scope, s, i0, v));
    let tails = |t: int| exists|i: int| #[trigger] feeds_left(g, scope, s, i, v) && g.tail[i] == t;
    assert forall|t: int| #[trigger] tails(t) implies t >= 0 by {
        let i = choose|i: int| #[trigger] feeds_left(g, scope, s, i, v) && g.tail[i] == t;
        assert(is_arc(g, i));
    }
    assert(tails(g.tail[i0]));
    let u = lemma_least_number(tails, g.tail[i0]);
    assert forall|i: int| #[trigger] feeds_left(g, scope, s, i, v) implies u <= g.tail[i] by {
        assert(tails(g.tail[i]));
    }
    assert(is_least_predecessor(g, scope, s, v, u));
    let p = predecessor(g, scope, s, v);
    assert(is_least_predecessor(g, scope, s, v, p));
    let ip = choose|i: int| #[trigger] feeds_left(g, scope, s, i, v) && g.tail[i] == p;
    assert(inside(g, scope, ip));
}

/// The least vertex left is left, and below every other.
pub proof fn lemma_the_least_vertex_left(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int)
    requires
        left(g, scope, s, x),
    ensures
        left(g, scope, s, least_left(g, scope, s)),
        forall|y: int| #[trigger] left(g, scope, s, y) ==> least_left(g, scope, s) <= y,
{
    let holds = |y: int| left(g, scope, s, y);
    assert forall|y: int| #[trigger] holds(y) implies y >= 0 by {}
    let m = lemma_least_number(holds, x);
    assert forall|y: int| #[trigger] left(g, scope, s, y) implies m <= y by {
        assert(holds(y));
    }
    assert(left(g, scope, s, m));
}

/// Each step of the walk back from a vertex left is a vertex left.
pub proof fn lemma_back_stays_left(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int, k: nat)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, x),
    ensures
        left(g, scope, s, back(g, scope, s, x, k)),
    decreases k,
{
    if k > 0 {
        lemma_back_stays_left(g, scope, s, x, (k - 1) as nat);
        lemma_a_vertex_left_has_a_least_predecessor_left(
            g,
            scope,
            s,
            back(g, scope, s, x, (k - 1) as nat),
        );
    }
}

/// The walk back from a vertex left repeats a vertex within `n` steps, and it
/// meets no vertex twice before its first repeat.
pub proof fn lemma_the_walk_back_repeats(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, x),
    ensures
        1 <= first_repeat(g, scope, s, x) <= g.n,
        repeated(g, scope, s, x) < first_repeat(g, scope, s, x),
        back(g, scope, s, x, repeated(g, scope, s, x)) == back(
            g,
            scope,
            s,
            x,
            first_repeat(g, scope, s, x),
        ),
        forall|a: nat, b: nat|
            #![trigger back(g, scope, s, x, a), back(g, scope, s, x, b)]
            a < b < first_repeat(g, scope, s, x) ==> back(g, scope, s, x, a) != back(g, scope, s, x, b),
{
    let vs = Seq::new((g.n + 1) as nat, |k: int| back(g, scope, s, x, k as nat));
    if forall|a: int, b: int| #![trigger vs[a], vs[b]] 0 <= a < b < vs.len() ==> vs[a] != vs[b] {
        assert forall|k: int| 0 <= k < vs.len() implies 0 <= #[trigger] vs[k] < g.n by {
            lemma_back_stays_left(g, scope, s, x, k as nat);
        }
        lemma_distinct_within(vs, g.n);
        assert(false);
    }
    let (a0, b0) = choose|a: int, b: int| 0 <= a < b < vs.len() && #[trigger] vs[a] == #[trigger] vs[b];
    assert(back(g, scope, s, x, a0 as nat) == back(g, scope, s, x, b0 as nat));
    assert(repeats_at(g, scope, s, x, b0 as nat));
    let holds = |j: int| j >= 0 && repeats_at(g, scope, s, x, j as nat);
    assert forall|j: int| #[trigger] holds(j) implies j >= 0 by {}
    assert(holds(b0));
    let j = lemma_least_number(holds, b0);
    assert forall|k: nat| #![trigger repeats_at(g, scope, s, x, k)] k < j implies !repeats_at(g, scope, s, x, k) by {
        assert(!holds(k as int));
    }
    assert(repeats_at(g, scope, s, x, j as nat));
    let jj = first_repeat(g, scope, s, x);
    assert(repeats_at(g, scope, s, x, jj) && forall|k: nat|
        #![trigger repeats_at(g, scope, s, x, k)]
        k < jj ==> !repeats_at(g, scope, s, x, k));
    if jj < j {
        assert(!repeats_at(g, scope, s, x, jj));
    }
    if (j as nat) < jj {
        assert(!repeats_at(g, scope, s, x, j as nat));
    }
    assert(jj == j);
    if jj == 0 {
        assert(!repeats_at(g, scope, s, x, 0));
    }
    assert forall|a: nat, b: nat| #![trigger back(g, scope, s, x, a), back(g, scope, s, x, b)] a < b
        < jj implies back(g, scope, s, x, a) != back(g, scope, s, x, b) by {
        if back(g, scope, s, x, a) == back(g, scope, s, x, b) {
            assert(repeats_at(g, scope, s, x, b));
        }
    }
}

/// The first repeated stretch of the walk back from a vertex left is a cycle,
/// and it holds the vertex the walk first met twice.
pub proof fn lemma_the_stretch_is_a_cycle(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, x),
    ensures
        is_cycle(g, scope, s, stretch(g, scope, s, x)),
        stretch(g, scope, s, x).len() == first_repeat(g, scope, s, x) - repeated(g, scope, s, x),
        stretch(g, scope, s, x)[first_repeat(g, scope, s, x) - 1 - repeated(g, scope, s, x)] == back(
            g,
            scope,
            s,
            x,
            repeated(g, scope, s, x),
        ),
{
    lemma_the_walk_back_repeats(g, scope, s, x);
    let i = repeated(g, scope, s, x);
    let j = first_repeat(g, scope, s, x);
    let c = stretch(g, scope, s, x);
    let length = j - i;
    assert(c.len() == length);
    assert forall|k: int| 0 <= k < c.len() implies left(g, scope, s, #[trigger] c[k]) by {
        lemma_back_stays_left(g, scope, s, x, (j - 1 - k) as nat);
    }
    assert forall|k: int, l: int| #![trigger c[k], c[l]] 0 <= k < l < c.len() implies c[k]
        != c[l] by {
        let (a, b) = ((j - 1 - l) as nat, (j - 1 - k) as nat);
        assert(c[k] == back(g, scope, s, x, b));
        assert(c[l] == back(g, scope, s, x, a));
        assert(a < b < j);
    }
    assert forall|k: int| 0 <= k < c.len() implies #[trigger] arc_between(
        g,
        scope,
        c[k],
        c[next(k, c.len() as int)],
    ) by {
        if k + 1 < length {
            let m = (j - 1 - k) as nat;
            let y = back(g, scope, s, x, (m - 1) as nat);
            assert(c[k] == back(g, scope, s, x, m));
            assert(c[k + 1] == back(g, scope, s, x, (j - 2 - k) as nat));
            assert((m - 1) as nat == (j - 2 - k) as nat);
            assert(back(g, scope, s, x, m) == predecessor(g, scope, s, y));
            lemma_back_stays_left(g, scope, s, x, (m - 1) as nat);
            lemma_a_vertex_left_has_a_least_predecessor_left(g, scope, s, y);
        } else {
            let y = back(g, scope, s, x, (j - 1) as nat);
            assert(c[k] == back(g, scope, s, x, i));
            assert(c[0] == y);
            assert(back(g, scope, s, x, j) == predecessor(g, scope, s, y));
            lemma_back_stays_left(g, scope, s, x, (j - 1) as nat);
            lemma_a_vertex_left_has_a_least_predecessor_left(g, scope, s, y);
        }
    }
    assert(c[j - 1 - i] == back(g, scope, s, x, i));
}

/// What Kahn's order leaves lies on a cycle or is reached from one (C2; Kahn
/// 1962): the walk back from it repeats, and the vertex it first met twice
/// leads back to it.
pub proof fn lemma_left_lies_on_or_after_a_cycle(g: Graph, scope: Seq<bool>, s: Seq<int>, v: int)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, v),
    ensures
        exists|c: Seq<int>| #[trigger] on_or_after(g, scope, s, c, v),
{
    lemma_the_stretch_is_a_cycle(g, scope, s, v);
    let c = stretch(g, scope, s, v);
    let i = repeated(g, scope, s, v);
    let j = first_repeat(g, scope, s, v);
    let q = Seq::new((i + 1) as nat, |k: int| back(g, scope, s, v, (i - k) as nat));
    assert forall|k: int| 0 <= k < q.len() - 1 implies #[trigger] arc_between(
        g,
        scope,
        q[k],
        q[k + 1],
    ) by {
        let m = (i - k) as nat;
        let y = back(g, scope, s, v, (m - 1) as nat);
        assert(q[k] == back(g, scope, s, v, m));
        assert(q[k + 1] == back(g, scope, s, v, (i - k - 1) as nat));
        assert((m - 1) as nat == (i - k - 1) as nat);
        assert(back(g, scope, s, v, m) == predecessor(g, scope, s, y));
        lemma_back_stays_left(g, scope, s, v, (m - 1) as nat);
        lemma_a_vertex_left_has_a_least_predecessor_left(g, scope, s, y);
    }
    assert(q[0] == back(g, scope, s, v, i));
    assert(q.last() == back(g, scope, s, v, 0));
    let a = j - 1 - i;
    assert(c[a] == back(g, scope, s, v, i));
    assert(leads(g, scope, q, c[a], v));
    assert(on_or_after(g, scope, s, c, v));
}

/// The place of the least element of a sequence of numbers.
pub proof fn lemma_the_least_place(c: Seq<int>)
    requires
        c.len() >= 1,
        forall|k: int| 0 <= k < c.len() ==> #[trigger] c[k] >= 0,
    ensures
        0 <= least_place(c) < c.len(),
        forall|k: int| 0 <= k < c.len() ==> c[least_place(c)] <= #[trigger] c[k],
{
    let holds = |x: int| exists|k: int| 0 <= k < c.len() && #[trigger] c[k] == x;
    assert forall|x: int| #[trigger] holds(x) implies x >= 0 by {}
    assert(holds(c[0]));
    let m = lemma_least_number(holds, c[0]);
    let t = choose|k: int| 0 <= k < c.len() && #[trigger] c[k] == m;
    assert forall|k: int| 0 <= k < c.len() implies c[t] <= #[trigger] c[k] by {
        assert(holds(c[k]));
    }
    assert(is_least_place(c, t));
}

/// The witness cycle is a cycle of vertices left, whatever vertex is left
/// (C2).
pub proof fn lemma_the_witness_is_a_cycle(g: Graph, scope: Seq<bool>, s: Seq<int>, x: int)
    requires
        is_kahn_order(g, scope, s),
        left(g, scope, s, x),
    ensures
        is_cycle(g, scope, s, witness(g, scope, s)),
{
    lemma_the_least_vertex_left(g, scope, s, x);
    let y = least_left(g, scope, s);
    lemma_the_stretch_is_a_cycle(g, scope, s, y);
    let c = stretch(g, scope, s, y);
    let length = c.len() as int;
    assert forall|k: int| 0 <= k < c.len() implies #[trigger] c[k] >= 0 by {
        assert(left(g, scope, s, c[k]));
    }
    lemma_the_least_place(c);
    let t = least_place(c);
    let w = witness(g, scope, s);
    assert(w.len() == c.len());
    assert forall|k: int| 0 <= k < w.len() implies left(g, scope, s, #[trigger] w[k]) by {
        assert(w[k] == c[around(t, k, length)]);
    }
    assert forall|k: int, l: int| #![trigger w[k], w[l]] 0 <= k < l < w.len() implies w[k]
        != w[l] by {
        let (a, b) = (around(t, k, length), around(t, l, length));
        assert(w[k] == c[a]);
        assert(w[l] == c[b]);
        if a < b {
            assert(c[a] != c[b]);
        } else {
            assert(c[b] != c[a]);
        }
    }
    assert forall|k: int| 0 <= k < w.len() implies #[trigger] arc_between(
        g,
        scope,
        w[k],
        w[next(k, w.len() as int)],
    ) by {
        let a = around(t, k, length);
        assert(w[k] == c[a]);
        assert(around(t, next(k, length), length) == next(a, length));
        assert(w[next(k, length)] == c[next(a, length)]);
        assert(arc_between(g, scope, c[a], c[next(a, length)]));
    }
}

} // verus!
