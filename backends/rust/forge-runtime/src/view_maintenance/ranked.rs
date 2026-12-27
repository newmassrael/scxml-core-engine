// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An ordered sequence whose every node keeps the count of its subtree
//! (docs/adr/0194, D5): the order-statistic tree an arrangement stands in.
//!
//! The tree knows places and no keys. An item is put at a place, taken from a
//! place and read by its places; where a key stands is found by one descent
//! ([`Ranked::partition_point`]), which asks of an item only whether it goes
//! before that key. So what is to be proved of it is said of a sequence alone:
//! the items in order, one put in, one taken out, a run of them read.
//!
//! It is balanced by the counts it keeps (Nievergelt and Reingold 1973), with
//! the pair of integers (3, 2) Hirai and Yamamoto prove for putting and for
//! taking alike ("Balancing weight-balanced trees", 2011); the pair of Adams's
//! first report is not one of those they prove. With the weight of a subtree
//! its count and one more, of two siblings neither weighs over three times
//! the other ([`level`]), so a child weighs at most three quarters of its
//! parent, and a tree of `n` items is at most `1 + log(4/3) ((n + 1) / 2)`
//! deep. No recursion here is deeper than the tree: 74 calls for the 2^32 - 1
//! rows the greatest bound of one table admits, each weight a whole number.
//!
//! A node is one allocation, as a map's of the standard library is a node's.
//! An arena would hold the bound of a table that is nearly empty, or move every
//! item it holds in the one change that grows it. A run out of memory ends as
//! it ends for each other state a view keeps; the state is derived, so the
//! next run builds it again (docs/adr/0151, D4).

use alloc::boxed::Box;
use alloc::vec::Vec;

/// A subtree, or none.
type Link<T> = Option<Box<Node<T>>>;

/// One item, the items before it in `left` and those after it in `right`.
#[derive(Debug, Clone)]
struct Node<T> {
    left: Link<T>,
    item: T,
    right: Link<T>,
    /// The count of the items of this subtree, this node's among them.
    held: usize,
}

/// Items in an order their holder gives them, each found by its place.
#[derive(Debug, Clone)]
pub struct Ranked<T> {
    root: Link<T>,
}

impl<T> Default for Ranked<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Ranked<T> {
    /// No item.
    pub const fn new() -> Self {
        Self { root: None }
    }

    /// The count of the items.
    pub fn len(&self) -> usize {
        count(&self.root)
    }

    /// Whether there is no item.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The place of the first item `goes_before` does not hold of, by one
    /// descent, of items it holds of a first run of and of no other: the count
    /// of that run.
    pub fn partition_point<F: Fn(&T) -> bool>(&self, goes_before: F) -> usize {
        count_before(&self.root, &goes_before)
    }

    /// The item at `place`.
    pub fn get(&self, place: usize) -> Option<&T> {
        item_at(&self.root, place)
    }

    /// The items from the place `from` up to `to`, in their order, at the cost
    /// of them and of two descents.
    pub fn run(&self, from: usize, to: usize) -> Vec<&T> {
        let mut items = Vec::new();
        if from < to {
            push_run(&self.root, from, to, &mut items);
        }
        items
    }

    /// `item` put at `place`, each item from there on one place later; at the
    /// end for a place past it.
    pub fn put(&mut self, place: usize, item: T) {
        self.root = Some(put_at(self.root.take(), place, item));
    }

    /// The item at `place` taken out, each item after it one place earlier;
    /// `None` for a place past the end.
    pub fn take(&mut self, place: usize) -> Option<T> {
        let (root, taken) = take_at(self.root.take(), place);
        self.root = root;
        taken
    }

    /// `item` in the place of the one that stands at `place`, which is given
    /// back; `None`, and no change, for a place past the end.
    pub fn replace(&mut self, place: usize, item: T) -> Option<T> {
        let (root, replaced) = replace_at(self.root.take(), place, item);
        self.root = root;
        replaced
    }

    /// The nodes of the longest path of the tree.
    #[cfg(test)]
    pub(crate) fn depth(&self) -> usize {
        fn below<T>(link: &Link<T>) -> usize {
            link.as_ref().map_or(0, |node| {
                1 + core::cmp::max(below(&node.left), below(&node.right))
            })
        }
        below(&self.root)
    }
}

/// The count `link` keeps.
fn count<T>(link: &Link<T>) -> usize {
    match link {
        None => 0,
        Some(node) => node.held,
    }
}

/// Whether a subtree of `a` items is no lighter than a third of its sibling of
/// `b`: `3 * (a + 1) >= b + 1`, written so that no count overflows.
const fn heavy_enough(a: usize, b: usize) -> bool {
    a >= b / 3
}

/// Whether a heavy subtree is lifted by one rotation: its inner subtree, of
/// `inner` items, weighs under twice its outer one, `inner + 1 < 2 * (outer +
/// 1)`, written so that no count overflows. Two rotations lift it otherwise.
const fn lifted_once(inner: usize, outer: usize) -> bool {
    inner - inner / 2 <= outer
}

/// `node` with its count, its two subtrees being as they are.
fn counted<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    node.held = count(&node.left) + 1 + count(&node.right);
    node
}

/// `node`, one of whose subtrees gained or lost one item, balanced and counted:
/// its items in the order they had.
fn level<T>(node: Box<Node<T>>) -> Box<Node<T>> {
    let (left, right) = (count(&node.left), count(&node.right));
    if !heavy_enough(left, right) {
        lift_right(node)
    } else if !heavy_enough(right, left) {
        lift_left(node)
    } else {
        counted(node)
    }
}

/// `node`, whose right subtree is too heavy, with that subtree's root over it,
/// or the root of that subtree's left one.
fn lift_right<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    let Some(mut up) = node.right.take() else {
        return counted(node);
    };
    if lifted_once(count(&up.left), count(&up.right)) {
        node.right = up.left.take();
        up.left = Some(counted(node));
        return counted(up);
    }
    let Some(mut middle) = up.left.take() else {
        node.right = Some(up);
        return counted(node);
    };
    node.right = middle.left.take();
    up.left = middle.right.take();
    middle.left = Some(counted(node));
    middle.right = Some(counted(up));
    counted(middle)
}

/// [`lift_right`] for a left subtree that is too heavy.
fn lift_left<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    let Some(mut up) = node.left.take() else {
        return counted(node);
    };
    if lifted_once(count(&up.right), count(&up.left)) {
        node.left = up.right.take();
        up.right = Some(counted(node));
        return counted(up);
    }
    let Some(mut middle) = up.right.take() else {
        node.left = Some(up);
        return counted(node);
    };
    node.left = middle.right.take();
    up.right = middle.left.take();
    middle.right = Some(counted(node));
    middle.left = Some(counted(up));
    counted(middle)
}

/// How many items `goes_before` holds of, of items it holds of a first run of.
fn count_before<T, F: Fn(&T) -> bool>(link: &Link<T>, goes_before: &F) -> usize {
    match link {
        None => 0,
        Some(node) => {
            if goes_before(&node.item) {
                count(&node.left) + 1 + count_before(&node.right, goes_before)
            } else {
                count_before(&node.left, goes_before)
            }
        }
    }
}

/// The item at `place` of `link`.
fn item_at<T>(link: &Link<T>, place: usize) -> Option<&T> {
    match link {
        None => None,
        Some(node) => {
            let before = count(&node.left);
            if place < before {
                item_at(&node.left, place)
            } else if place == before {
                Some(&node.item)
            } else {
                item_at(&node.right, place - before - 1)
            }
        }
    }
}

/// The items of `link` from `from` up to `to` after those of `items`. A subtree
/// is entered only where one of them stands in it, so beside the nodes of the
/// items read only those of the two paths to the ends of the run are read.
fn push_run<'t, T>(link: &'t Link<T>, from: usize, to: usize, items: &mut Vec<&'t T>) {
    match link {
        None => {}
        Some(node) => {
            let before = count(&node.left);
            if from < before {
                push_run(&node.left, from, to, items);
            }
            if from <= before && before < to {
                items.push(&node.item);
            }
            if before < to && to - before > 1 {
                let first = if from > before { from - before - 1 } else { 0 };
                push_run(&node.right, first, to - before - 1, items);
            }
        }
    }
}

/// `link` with `item` at `place`.
fn put_at<T>(link: Link<T>, place: usize, item: T) -> Box<Node<T>> {
    let Some(mut node) = link else {
        return Box::new(Node {
            left: None,
            item,
            right: None,
            held: 1,
        });
    };
    let before = count(&node.left);
    if place <= before {
        let left = node.left.take();
        node.left = Some(put_at(left, place, item));
    } else {
        let right = node.right.take();
        node.right = Some(put_at(right, place - before - 1, item));
    }
    level(node)
}

/// `link` without the item at `place`, and that item. An item with a subtree on
/// each side leaves its node to its neighbour of the heavier of them, which
/// loses one item and so stays balanced with the lighter.
fn take_at<T>(link: Link<T>, place: usize) -> (Link<T>, Option<T>) {
    let Some(mut node) = link else {
        return (None, None);
    };
    let before = count(&node.left);
    if place < before {
        let (left, taken) = take_at(node.left.take(), place);
        node.left = left;
        return (Some(level(node)), taken);
    }
    if place > before {
        let (right, taken) = take_at(node.right.take(), place - before - 1);
        node.right = right;
        return (Some(level(node)), taken);
    }
    let after = count(&node.right);
    if before == 0 {
        let node = *node;
        return (node.right, Some(node.item));
    }
    if after == 0 {
        let node = *node;
        return (node.left, Some(node.item));
    }
    let next = if after > before {
        let (right, next) = take_at(node.right.take(), 0);
        node.right = right;
        next
    } else {
        let (left, next) = take_at(node.left.take(), before - 1);
        node.left = left;
        next
    };
    match next {
        Some(next) => {
            let mut other = next;
            core::mem::swap(&mut node.item, &mut other);
            (Some(level(node)), Some(other))
        }
        // No subtree of a count above 0 gives none.
        None => (Some(level(node)), None),
    }
}

/// `link` with `item` in the place of the one at `place`, and that one.
fn replace_at<T>(link: Link<T>, place: usize, item: T) -> (Link<T>, Option<T>) {
    let Some(mut node) = link else {
        return (None, None);
    };
    let before = count(&node.left);
    if place < before {
        let (left, replaced) = replace_at(node.left.take(), place, item);
        node.left = left;
        return (Some(node), replaced);
    }
    if place > before {
        let (right, replaced) = replace_at(node.right.take(), place - before - 1, item);
        node.right = right;
        return (Some(node), replaced);
    }
    let mut other = item;
    core::mem::swap(&mut node.item, &mut other);
    (Some(node), Some(other))
}

#[cfg(test)]
mod tests {
    use super::{count, heavy_enough, Link, Ranked};
    use alloc::vec::Vec;

    /// The counts and the balance of every node of `link`, and its count.
    fn sound<T>(link: &Link<T>) -> usize {
        let Some(node) = link else { return 0 };
        let (left, right) = (sound(&node.left), sound(&node.right));
        assert_eq!(node.held, left + 1 + right, "a node's count");
        assert_eq!(count(link), node.held);
        assert!(
            heavy_enough(left, right) && heavy_enough(right, left),
            "siblings of {left} and {right} items"
        );
        node.held
    }

    /// The depth a tree of `held` items is never past: a child weighs at most
    /// three quarters of its parent, so the least weight of a tree one deeper
    /// is four thirds of it, rounded up.
    fn deepest(held: u64) -> usize {
        let (mut depth, mut least) = (0, 1u64);
        loop {
            let next = if depth == 0 {
                2
            } else {
                (4 * least).div_ceil(3)
            };
            if next > held + 1 {
                return depth;
            }
            least = next;
            depth += 1;
        }
    }

    /// The next number of a recorded sequence (xorshift, Marsaglia 2003).
    fn next(state: &mut u64) -> usize {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        (*state >> 33) as usize
    }

    fn held(ranked: &Ranked<usize>) -> Vec<usize> {
        ranked.run(0, ranked.len()).into_iter().copied().collect()
    }

    #[test]
    fn puts_takes_and_replacements_are_those_of_a_sequence() {
        let mut state = 0x9e37_79b9_7f4a_7c15;
        let mut ranked = Ranked::new();
        let mut items: Vec<usize> = Vec::new();
        for step in 0..6000 {
            let put = if step < 2500 { 2 } else { 4 };
            match next(&mut state) % put {
                0 if !items.is_empty() => {
                    let place = next(&mut state) % items.len();
                    assert_eq!(ranked.replace(place, step), Some(items[place]));
                    items[place] = step;
                }
                2 | 3 if !items.is_empty() => {
                    let place = next(&mut state) % items.len();
                    assert_eq!(ranked.take(place), Some(items.remove(place)));
                }
                _ => {
                    let place = next(&mut state) % (items.len() + 1);
                    ranked.put(place, step);
                    items.insert(place, step);
                }
            }
            assert_eq!(sound(&ranked.root), items.len());
            assert!(ranked.depth() <= deepest(items.len() as u64));
            if step % 97 == 0 {
                assert_eq!(held(&ranked), items);
            }
        }
        assert_eq!(held(&ranked), items);
        while !items.is_empty() {
            let place = next(&mut state) % items.len();
            assert_eq!(ranked.take(place), Some(items.remove(place)));
            assert_eq!(sound(&ranked.root), items.len());
        }
        assert!(ranked.is_empty());
    }

    #[test]
    fn items_that_come_and_go_at_one_end_leave_no_deep_tree() {
        let count = 5000;
        let mut ascending = Ranked::new();
        let mut descending = Ranked::new();
        for item in 0..count {
            ascending.put(item, item);
            descending.put(0, count - 1 - item);
        }
        for ranked in [&mut ascending, &mut descending] {
            assert_eq!(held(ranked), (0..count).collect::<Vec<_>>());
            assert!(ranked.depth() <= deepest(count as u64));
            for gone in 0..count - 1 {
                assert_eq!(ranked.take(0), Some(gone));
                assert_eq!(sound(&ranked.root), count - 1 - gone);
            }
            assert_eq!(held(ranked), [count - 1]);
        }
    }

    #[test]
    fn the_greatest_table_is_no_deeper_than_the_document_says() {
        assert_eq!(deepest(0), 0);
        assert_eq!(deepest(1), 1);
        assert_eq!(deepest(u64::from(u32::MAX)), 74);
    }

    #[test]
    fn a_run_is_the_items_of_its_places() {
        let mut ranked = Ranked::new();
        for item in 0..60 {
            ranked.put(item, item);
        }
        for from in 0..=61 {
            for to in 0..=61 {
                let run: Vec<usize> = ranked.run(from, to).into_iter().copied().collect();
                assert_eq!(run, (from..to.min(60)).collect::<Vec<_>>(), "{from}..{to}");
            }
        }
        assert_eq!(ranked.get(59), Some(&59));
        assert_eq!(ranked.get(60), None);
    }

    #[test]
    fn a_place_past_the_end_is_the_end_of_a_put_and_no_item() {
        let mut ranked = Ranked::new();
        assert_eq!(ranked.take(0), None);
        ranked.put(9, 1);
        ranked.put(9, 2);
        assert_eq!(held(&ranked), [1, 2]);
        assert_eq!(ranked.take(2), None);
        assert_eq!(ranked.replace(2, 3), None);
        assert_eq!(held(&ranked), [1, 2]);
        assert_eq!(sound(&ranked.root), 2);
    }

    #[test]
    fn a_partition_point_is_the_count_of_the_items_before_it() {
        let mut ranked = Ranked::new();
        for item in 0..40 {
            ranked.put(item, 2 * item);
        }
        for key in 0..=81 {
            assert_eq!(
                ranked.partition_point(|item| *item < key),
                key.div_ceil(2).min(40)
            );
        }
    }
}
