// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The proved core of the graph statements (docs/adr/0165, D5), run: the
//! answers the specification of `backends/rust/formal-spec/graph.rs` gives on
//! graphs chosen where a search that broke a rule of D2 would answer otherwise.

use sce_forge_runtime::graph::{
    breadth_first, shortest_paths, topological_order, witness_cycle, Arcs, Order, Tree, Walk, NONE,
    SETTLED,
};

/// The arrays a search writes, one place per vertex.
struct Answer {
    mark: Vec<u8>,
    hops: Vec<u32>,
    parent: Vec<u32>,
    via: Vec<u32>,
    first: Vec<u32>,
    dist: Vec<u128>,
}

impl Answer {
    fn new(n: usize) -> Self {
        Answer {
            mark: vec![0; n],
            hops: vec![0; n],
            parent: vec![0; n],
            via: vec![0; n],
            first: vec![0; n],
            dist: vec![0; n],
        }
    }

    fn tree(&mut self) -> Tree<'_> {
        Tree {
            mark: &mut self.mark,
            hops: &mut self.hops,
            parent: &mut self.parent,
            via: &mut self.via,
            first: &mut self.first,
        }
    }
}

fn breadth_first_of(arcs: &Arcs<'_>, n: usize, roots: &[u32]) -> Answer {
    let mut answer = Answer::new(n);
    let mut queue = vec![0u32; n];
    let work = breadth_first(arcs, roots, answer.tree(), &mut queue);
    assert!(work.scanned as usize <= arcs.heads.len());
    answer
}

fn shortest_paths_of(arcs: &Arcs<'_>, n: usize, roots: &[u32]) -> Answer {
    let mut answer = Answer::new(n);
    let mut dist = vec![0u128; n];
    let mut heap = vec![0u32; n];
    let mut pos = vec![0u32; n];
    let work = shortest_paths(arcs, roots, answer.tree(), &mut dist, &mut heap, &mut pos);
    assert!(work.scanned as usize <= arcs.heads.len());
    answer.dist = dist;
    answer
}

/// Follows the parents from `v` to a root, at most `n` times: the root, or
/// None where the walk of parents never reaches one.
fn root_of(answer: &Answer, v: usize) -> Option<usize> {
    let mut at = v;
    for _ in 0..=answer.mark.len() {
        if answer.parent[at] == NONE {
            return Some(at);
        }
        at = answer.parent[at] as usize;
    }
    None
}

/// Root 2; `2 -> 0`, `0 -> 1` and `1 -> 0`, every weight zero. Counted by
/// sums alone, every label would be zero, `1 -> 0` would tie with `2 -> 0` and
/// win by its lower tail, and 0 and 1 would be each other's parents. The count
/// of arcs in a label makes `1 -> 0` no tight arc, so the parents are a tree.
#[test]
fn a_cycle_of_weight_zero_still_gives_a_tree() {
    let arcs = Arcs {
        start: &[0, 1, 2, 3],
        tails: &[0, 1, 2],
        heads: &[1, 0, 0],
        weights: &[0, 0, 0],
        ranks: &[0, 1, 2],
    };
    for answer in [
        shortest_paths_of(&arcs, 3, &[2]),
        breadth_first_of(&arcs, 3, &[2]),
    ] {
        assert_eq!(answer.mark, vec![SETTLED; 3]);
        assert_eq!(answer.hops, vec![1, 2, 0]);
        assert_eq!(answer.parent, vec![2, 0, NONE]);
        assert_eq!(answer.via, vec![2, 0, NONE]);
        assert_eq!(answer.first, vec![0, 0, NONE]);
        for v in 0..3 {
            assert_eq!(root_of(&answer, v), Some(2), "vertex {v}");
        }
    }
    let answer = shortest_paths_of(&arcs, 3, &[2]);
    assert_eq!(answer.dist, vec![0, 0, 0]);
}

/// Root 0; `0 -> 2` and `0 -> 1`, then `1 -> 3` twice, of ranks 7 and 4, and
/// `2 -> 3`, every weight one. 3 has three tight arcs of one label. Breadth-
/// first search settles 2 before 1, since 0's row finds 2 first, and meets
/// `2 -> 3` first; Dijkstra's algorithm settles 1 first, by its number, and
/// meets the arc of rank 7 first. Both keep the arc of the least tail, 1, and
/// of its arcs the least rank, 4.
#[test]
fn equal_labels_are_broken_by_the_least_number() {
    let arcs = Arcs {
        start: &[0, 2, 4, 5, 5],
        tails: &[0, 0, 1, 1, 2],
        heads: &[2, 1, 3, 3, 3],
        weights: &[1, 1, 1, 1, 1],
        ranks: &[0, 1, 7, 4, 2],
    };
    let wide = breadth_first_of(&arcs, 4, &[0]);
    let least = shortest_paths_of(&arcs, 4, &[0]);
    for answer in [&wide, &least] {
        assert_eq!(answer.mark, vec![SETTLED; 4]);
        assert_eq!(answer.hops, vec![0, 1, 1, 2]);
        assert_eq!(answer.parent, vec![NONE, 0, 0, 1]);
        assert_eq!(answer.via, vec![NONE, 1, 0, 4]);
        assert_eq!(answer.first, vec![NONE, 1, 2, 1]);
    }
    assert_eq!(least.dist, vec![0, 1, 1, 2]);
}

/// `0 -> 1`, `1 -> 2`, `2 -> 1`, `2 -> 3` and `5 -> 0`, 4 alone. Kahn's
/// algorithm takes 4 and 5, both free, the lesser first, then 0, which 5
/// frees; 1, 2 and 3 are never free. The witness walks back from 1, the least
/// vertex left, to its least predecessor left, 2, and back to 1: the cycle
/// `1 -> 2 -> 1`. Every vertex left is on it or reached from it.
#[test]
fn the_vertices_a_topological_order_leaves_lie_on_or_after_a_cycle() {
    let arcs = Arcs {
        start: &[0, 1, 2, 4, 4, 4, 5],
        tails: &[0, 1, 2, 2, 5],
        heads: &[1, 2, 1, 3, 0],
        weights: &[0, 0, 0, 0, 0],
        ranks: &[0, 1, 2, 3, 4],
    };
    let n = 6;
    let scope = vec![true; n];
    let (mut indeg, mut heap, mut pos, mut order, mut rank) = (
        vec![0u32; n],
        vec![0u32; n],
        vec![0u32; n],
        vec![0u32; n],
        vec![0u32; n],
    );
    let (taken, work) = topological_order(
        &arcs,
        &scope,
        Order {
            indeg: &mut indeg,
            heap: &mut heap,
            pos: &mut pos,
            order: &mut order,
            rank: &mut rank,
        },
    );
    assert!(work.scanned as usize <= 2 * arcs.heads.len());
    assert_eq!(taken, 3);
    assert_eq!(&order[..3], &[4, 5, 0]);
    assert_eq!(rank, vec![2, NONE, NONE, NONE, 0, 1]);

    let (mut pred, mut seen, mut path, mut cycle) =
        (vec![0u32; n], vec![0u32; n], vec![0u32; n], vec![0u32; n]);
    let (length, work) = witness_cycle(
        &arcs,
        &scope,
        &rank,
        Walk {
            pred: &mut pred,
            seen: &mut seen,
            path: &mut path,
        },
        &mut cycle,
    );
    assert!(work.scanned as usize <= arcs.heads.len());
    assert_eq!(&cycle[..length as usize], &[1, 2]);

    let has_arc =
        |u: u32, v: u32| (0..arcs.heads.len()).any(|i| arcs.tails[i] == u && arcs.heads[i] == v);
    let witness = &cycle[..length as usize];
    for (k, &u) in witness.iter().enumerate() {
        let next = witness[(k + 1) % witness.len()];
        assert!(has_arc(u, next), "{u} -> {next}");
        assert_eq!(rank[u as usize], NONE);
    }
    let reached = breadth_first_of(&arcs, n, witness);
    for (v, &place) in rank.iter().enumerate() {
        if place == NONE {
            assert_eq!(
                reached.mark[v], SETTLED,
                "vertex {v} lies on or after the cycle"
            );
        }
    }
}
