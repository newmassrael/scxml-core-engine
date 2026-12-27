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
//!
//! It is proved by Verus (docs/adr/0194, D9: T2; docs/adr/0115, D13): each
//! operation gives the sequence its contract says, keeps the balance and the
//! counts of every node, and a sound tree is no deeper than the bound above
//! (`lemma_depth_is_bounded`). `docs/formal/proofs.json` declares the proof and
//! the changes of this code it must refuse.

#[cfg(verus_only)]
extern crate alloc;
#[cfg(verus_only)]
use vstd::prelude::*;

use alloc::boxed::Box;
use alloc::vec::Vec;

/// A subtree, or none.
type Link<T> = Option<Box<Node<T>>>;

/// One item, the items before it in `left` and those after it in `right`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(not(verus_only), derive(Debug, Clone))]
struct Node<T> {
    left: Link<T>,
    item: T,
    right: Link<T>,
    /// The count of the items of this subtree, this node's among them.
    held: usize,
}

/// Items in an order their holder gives them, each found by its place.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(not(verus_only), derive(Debug, Clone))]
pub struct Ranked<T> {
    root: Link<T>,
}

#[cfg(not(verus_only))]
impl<T> Default for Ranked<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(verus_only, verus_verify)]
impl<T> Ranked<T> {
    /// No item.
    #[cfg_attr(verus_only, verus_spec(made =>
        ensures
            made.sound(),
            made.items() == Seq::<T>::empty(),
    ))]
    pub const fn new() -> Self {
        Self { root: None }
    }

    /// The count of the items.
    #[cfg_attr(verus_only, verus_spec(held =>
        requires
            self.sound(),
        ensures
            held == self.items().len(),
    ))]
    pub fn len(&self) -> usize {
        count(&self.root)
    }

    /// Whether there is no item.
    #[cfg_attr(verus_only, verus_spec(empty =>
        requires
            self.sound(),
        ensures
            empty == (self.items().len() == 0),
    ))]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The place of the first item `goes_before` does not hold of, by one
    /// descent, of items it holds of a first run of and of no other: the count
    /// of that run.
    #[cfg_attr(verus_only, verus_spec(point =>
        requires
            self.sound(),
            asks_of_each(goes_before, self.items()),
        ensures
            parts_at(goes_before, self.items(), point as int),
    ))]
    pub fn partition_point<F: Fn(&T) -> bool>(&self, goes_before: F) -> usize {
        count_before(&self.root, &goes_before)
    }

    /// The item at `place`.
    #[cfg_attr(verus_only, verus_spec(found =>
        requires
            self.sound(),
        ensures
            place < self.items().len() ==> found == Some(&self.items()[place as int]),
            place >= self.items().len() ==> found is None,
    ))]
    pub fn get(&self, place: usize) -> Option<&T> {
        item_at(&self.root, place)
    }

    /// The items from the place `from` up to `to`, in their order, at the cost
    /// of them and of two descents.
    #[cfg_attr(verus_only, verus_spec(read =>
        requires
            self.sound(),
        ensures
            from < to ==> read@.len() == up_to(to, self.items().len()) - up_to(from, self.items().len()),
            from >= to ==> read@.len() == 0,
            forall|i: int| 0 <= i < read@.len() ==> *#[trigger] read@[i] == self.items()[from + i],
    ))]
    pub fn run(&self, from: usize, to: usize) -> Vec<&T> {
        let mut items = Vec::new();
        if from < to {
            push_run(&self.root, from, to, &mut items);
        }
        items
    }

    /// `item` put at `place`, each item from there on one place later; at the
    /// end for a place past it.
    #[cfg_attr(verus_only, verus_spec(_done =>
        requires
            old(self).sound(),
            old(self).items().len() < usize::MAX,
        ensures
            final(self).sound(),
            final(self).items() == old(self).items().insert(
                up_to(place, old(self).items().len()),
                item,
            ),
    ))]
    pub fn put(&mut self, place: usize, item: T) {
        self.root = Some(put_at(self.root.take(), place, item));
    }

    /// The item at `place` taken out, each item after it one place earlier;
    /// `None` for a place past the end.
    #[cfg_attr(verus_only, verus_spec(taken =>
        requires
            old(self).sound(),
        ensures
            final(self).sound(),
            place < old(self).items().len() ==> {
                &&& taken == Some(old(self).items()[place as int])
                &&& final(self).items() == old(self).items().remove(place as int)
            },
            place >= old(self).items().len() ==> {
                &&& taken is None
                &&& final(self).items() == old(self).items()
            },
    ))]
    pub fn take(&mut self, place: usize) -> Option<T> {
        let (root, taken) = take_at(self.root.take(), place);
        self.root = root;
        taken
    }

    /// `item` in the place of the one that stands at `place`, which is given
    /// back; `None`, and no change, for a place past the end.
    #[cfg_attr(verus_only, verus_spec(replaced =>
        requires
            old(self).sound(),
        ensures
            final(self).sound(),
            place < old(self).items().len() ==> {
                &&& replaced == Some(old(self).items()[place as int])
                &&& final(self).items() == old(self).items().update(place as int, item)
            },
            place >= old(self).items().len() ==> {
                &&& replaced is None
                &&& final(self).items() == old(self).items()
            },
    ))]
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(held =>
    requires
        sound(*link),
    ensures
        held == items_of(*link).len(),
))]
fn count<T>(link: &Link<T>) -> usize {
    match link {
        None => 0,
        Some(node) => node.held,
    }
}

/// Whether a subtree of `a` items is no lighter than a third of its sibling of
/// `b`: `3 * (a + 1) >= b + 1`, written so that no count overflows.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(enough =>
    ensures
        enough == (3 * (a + 1) >= b + 1),
))]
const fn heavy_enough(a: usize, b: usize) -> bool {
    a >= b / 3
}

/// Whether a heavy subtree is lifted by one rotation: its inner subtree, of
/// `inner` items, weighs under twice its outer one, `inner + 1 < 2 * (outer +
/// 1)`, written so that no count overflows. Two rotations lift it otherwise.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(once =>
    ensures
        once == (inner + 1 < 2 * (outer + 1)),
))]
const fn lifted_once(inner: usize, outer: usize) -> bool {
    inner - inner / 2 <= outer
}

/// `node` with its count, its two subtrees being as they are.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    requires
        sound(node.left),
        sound(node.right),
        balanced(items_of(node.left).len() as int, items_of(node.right).len() as int),
        around(node).len() <= usize::MAX,
    ensures
        sound(Some(whole)),
        items_of(Some(whole)) == around(node),
))]
fn counted<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    node.held = count(&node.left) + 1 + count(&node.right);
    node
}

/// `node`, one of whose subtrees gained or lost one item, balanced and counted:
/// its items in the order they had.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    requires
        sound(node.left),
        sound(node.right),
        nearly_balanced(items_of(node.left).len() as int, items_of(node.right).len() as int),
        around(node).len() <= usize::MAX,
    ensures
        sound(Some(whole)),
        items_of(Some(whole)) == around(node),
))]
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    requires
        sound(node.left),
        sound(node.right),
        nearly_balanced(items_of(node.left).len() as int, items_of(node.right).len() as int),
        3 * (items_of(node.left).len() + 1) < items_of(node.right).len() + 1,
        around(node).len() <= usize::MAX,
    ensures
        sound(Some(whole)),
        items_of(Some(whole)) == around(node),
))]
fn lift_right<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    let Some(mut up) = node.right.take() else {
        return counted(node);
    };
    if lifted_once(count(&up.left), count(&up.right)) {
        #[cfg(verus_only)]
        proof! {
            lemma_joined_once(
                items_of(node.left), node.item, items_of(up.left), up.item, items_of(up.right),
            );
        }
        node.right = up.left.take();
        up.left = Some(counted(node));
        return counted(up);
    }
    #[cfg(verus_only)]
    proof! {
        lemma_sound_below(up);
    }
    let Some(mut middle) = up.left.take() else {
        node.right = Some(up);
        return counted(node);
    };
    #[cfg(verus_only)]
    proof! {
        lemma_sound_below(middle);
        lemma_lifted_twice(
            items_of(node.left).len() as int, items_of(middle.left).len() as int,
            items_of(middle.right).len() as int, items_of(up.right).len() as int,
        );
        lemma_joined_twice(
            items_of(node.left), node.item, items_of(middle.left), middle.item,
            items_of(middle.right), up.item, items_of(up.right),
        );
    }
    node.right = middle.left.take();
    up.left = middle.right.take();
    middle.left = Some(counted(node));
    middle.right = Some(counted(up));
    counted(middle)
}

/// [`lift_right`] for a left subtree that is too heavy.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    requires
        sound(node.left),
        sound(node.right),
        nearly_balanced(items_of(node.left).len() as int, items_of(node.right).len() as int),
        3 * (items_of(node.right).len() + 1) < items_of(node.left).len() + 1,
        around(node).len() <= usize::MAX,
    ensures
        sound(Some(whole)),
        items_of(Some(whole)) == around(node),
))]
fn lift_left<T>(mut node: Box<Node<T>>) -> Box<Node<T>> {
    let Some(mut up) = node.left.take() else {
        return counted(node);
    };
    if lifted_once(count(&up.right), count(&up.left)) {
        #[cfg(verus_only)]
        proof! {
            lemma_joined_once(
                items_of(up.left), up.item, items_of(up.right), node.item, items_of(node.right),
            );
        }
        node.left = up.right.take();
        up.right = Some(counted(node));
        return counted(up);
    }
    #[cfg(verus_only)]
    proof! {
        lemma_sound_below(up);
    }
    let Some(mut middle) = up.right.take() else {
        node.left = Some(up);
        return counted(node);
    };
    #[cfg(verus_only)]
    proof! {
        lemma_sound_below(middle);
        lemma_lifted_twice(
            items_of(node.right).len() as int, items_of(middle.right).len() as int,
            items_of(middle.left).len() as int, items_of(up.left).len() as int,
        );
        lemma_joined_twice(
            items_of(up.left), up.item, items_of(middle.left), middle.item,
            items_of(middle.right), node.item, items_of(node.right),
        );
    }
    node.left = middle.right.take();
    up.right = middle.left.take();
    middle.right = Some(counted(node));
    middle.left = Some(counted(up));
    counted(middle)
}

/// How many items `goes_before` holds of, of items it holds of a first run of.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(point =>
    requires
        sound(*link),
        asks_of_each(*goes_before, items_of(*link)),
    ensures
        parts_at(*goes_before, items_of(*link), point as int),
    decreases *link,
))]
fn count_before<T, F: Fn(&T) -> bool>(link: &Link<T>, goes_before: &F) -> usize {
    match link {
        None => 0,
        Some(node) => {
            #[cfg(verus_only)]
            proof! {
                lemma_asked_of_each_part(*goes_before, items_of(node.left), node.item, items_of(node.right));
            }
            if goes_before(&node.item) {
                count(&node.left) + 1 + count_before(&node.right, goes_before)
            } else {
                count_before(&node.left, goes_before)
            }
        }
    }
}

/// The item at `place` of `link`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(found =>
    requires
        sound(*link),
    ensures
        place < items_of(*link).len() ==> found == Some(&items_of(*link)[place as int]),
        place >= items_of(*link).len() ==> found is None,
    decreases *link,
))]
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(_done =>
    requires
        sound(*link),
        from < to,
    ensures
        pushed(old(items)@, final(items)@, items_of(*link), from as int, to as int),
    decreases *link,
))]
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    requires
        sound(link),
        items_of(link).len() < usize::MAX,
    ensures
        sound(Some(whole)),
        items_of(Some(whole)) == items_of(link).insert(up_to(place, items_of(link).len()), item),
    decreases link,
))]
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
    #[cfg(verus_only)]
    proof! {
        lemma_put_in_a_part(items_of(node.left), node.item, items_of(node.right), place, item);
    }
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(rest =>
    requires
        sound(link),
    ensures
        sound(rest.0),
        place < items_of(link).len() ==> {
            &&& rest.1 == Some(items_of(link)[place as int])
            &&& items_of(rest.0) == items_of(link).remove(place as int)
        },
        place >= items_of(link).len() ==> {
            &&& rest.1 is None
            &&& items_of(rest.0) == items_of(link)
        },
    decreases link,
))]
fn take_at<T>(link: Link<T>, place: usize) -> (Link<T>, Option<T>) {
    let Some(mut node) = link else {
        return (None, None);
    };
    let before = count(&node.left);
    #[cfg(verus_only)]
    proof! {
        lemma_take_from_a_part(items_of(node.left), node.item, items_of(node.right), place as int);
    }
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
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(rest =>
    requires
        sound(link),
    ensures
        sound(rest.0),
        place < items_of(link).len() ==> {
            &&& rest.1 == Some(items_of(link)[place as int])
            &&& items_of(rest.0) == items_of(link).update(place as int, item)
        },
        place >= items_of(link).len() ==> {
            &&& rest.1 is None
            &&& items_of(rest.0) == items_of(link)
        },
    decreases link,
))]
fn replace_at<T>(link: Link<T>, place: usize, item: T) -> (Link<T>, Option<T>) {
    let Some(mut node) = link else {
        return (None, None);
    };
    let before = count(&node.left);
    #[cfg(verus_only)]
    proof! {
        lemma_replace_in_a_part(items_of(node.left), node.item, items_of(node.right), place as int, item);
    }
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

#[cfg(verus_only)]
verus! {

impl<T> Ranked<T> {
    /// The items, in their order.
    pub closed spec fn items(&self) -> Seq<T> {
        items_of(self.root)
    }

    /// Every node keeps the count of its subtree, and its siblings are balanced.
    pub closed spec fn sound(&self) -> bool {
        sound(self.root)
    }
}

/// The items of a subtree, in their order.
spec fn items_of<T>(link: Link<T>) -> Seq<T>
    decreases link,
{
    match link {
        None => Seq::empty(),
        Some(node) => items_of(node.left) + seq![node.item] + items_of(node.right),
    }
}

/// The items of a node whose count is not yet its own.
spec fn around<T>(node: Box<Node<T>>) -> Seq<T> {
    items_of(node.left) + seq![node.item] + items_of(node.right)
}

/// Neither of two siblings weighs over three times the other, a weight being a
/// count and one more.
pub open spec fn balanced(a: int, b: int) -> bool {
    3 * (a + 1) >= b + 1 && 3 * (b + 1) >= a + 1
}

/// Two siblings balanced before one of them gained or lost one item.
spec fn nearly_balanced(a: int, b: int) -> bool {
    3 * (a + 1) + 3 >= b + 1 && 3 * (b + 1) + 3 >= a + 1
}

/// Every node of a subtree keeps its count and is balanced.
spec fn sound<T>(link: Link<T>) -> bool
    decreases link,
{
    match link {
        None => true,
        Some(node) => {
            &&& sound(node.left)
            &&& sound(node.right)
            &&& balanced(items_of(node.left).len() as int, items_of(node.right).len() as int)
            &&& node.held == items_of(node.left).len() + 1 + items_of(node.right).len()
        },
    }
}

/// `place`, or the end of `held` items for a place past it.
pub open spec fn up_to(place: usize, held: nat) -> int {
    if place <= held { place as int } else { held as int }
}

/// `goes_before` may be asked of each of `items`.
pub open spec fn asks_of_each<T, F: Fn(&T) -> bool>(goes_before: F, items: Seq<T>) -> bool {
    forall|i: int| #![trigger items[i]] 0 <= i < items.len() ==> goes_before.requires((&items[i],))
}

/// `goes_before` answered that the item before `point` goes before, and that the
/// one at `point` does not: of items it holds of a first run of and of no
/// other, `point` is the count of that run.
pub open spec fn parts_at<T, F: Fn(&T) -> bool>(goes_before: F, items: Seq<T>, point: int) -> bool {
    &&& 0 <= point <= items.len()
    &&& point > 0 ==> goes_before.ensures((&items[point - 1],), true)
    &&& point < items.len() ==> goes_before.ensures((&items[point],), false)
}

/// The items of `items` from `from` up to `to` stand after those of `before`.
spec fn pushed<'t, T>(before: Seq<&'t T>, after: Seq<&'t T>, items: Seq<T>, from: int, to: int) -> bool {
    let first = if from <= items.len() { from } else { items.len() as int };
    let last = if to <= items.len() { to } else { items.len() as int };
    &&& after.len() == before.len() + last - first
    &&& forall|i: int| 0 <= i < before.len() ==> #[trigger] after[i] == before[i]
    &&& forall|i: int| before.len() <= i < after.len()
        ==> *#[trigger] after[i] == items[first + i - before.len()]
}

/// What the soundness of a subtree says of its root: that of both its halves,
/// their balance, its count and its items.
proof fn lemma_sound_below<T>(node: Box<Node<T>>)
    requires
        sound(Some(node)),
    ensures
        sound(node.left),
        sound(node.right),
        balanced(items_of(node.left).len() as int, items_of(node.right).len() as int),
        node.held == items_of(Some(node)).len(),
        items_of(Some(node)) == around(node),
{
}

/// Two rotations balance the three nodes they move: `l` the lighter sibling's
/// count, `e` and `f` those of the inner subtree's halves, `e` the one that
/// comes to stand beside `l`, and `o` that of the outer subtree.
proof fn lemma_lifted_twice(l: int, e: int, f: int, o: int)
    requires
        0 <= l,
        0 <= e,
        0 <= f,
        0 <= o,
        nearly_balanced(l, e + 1 + f + 1 + o),
        3 * (l + 1) < e + 1 + f + 1 + o + 1,
        balanced(e + 1 + f, o),
        balanced(e, f),
        e + 1 + f + 1 >= 2 * (o + 1),
    ensures
        balanced(l, e),
        balanced(f, o),
        balanced(l + 1 + e, f + 1 + o),
{
}

/// One rotation keeps the order.
proof fn lemma_joined_once<T>(l: Seq<T>, x: T, inner: Seq<T>, u: T, o: Seq<T>)
    ensures
        l + seq![x] + (inner + seq![u] + o) == (l + seq![x] + inner) + seq![u] + o,
{
    assert(l + seq![x] + (inner + seq![u] + o) =~= (l + seq![x] + inner) + seq![u] + o);
}

/// Two rotations keep the order.
proof fn lemma_joined_twice<T>(l: Seq<T>, x: T, e: Seq<T>, m: T, f: Seq<T>, u: T, o: Seq<T>)
    ensures
        l + seq![x] + ((e + seq![m] + f) + seq![u] + o)
            == (l + seq![x] + e) + seq![m] + (f + seq![u] + o),
        (l + seq![x] + (e + seq![m] + f)) + seq![u] + o
            == (l + seq![x] + e) + seq![m] + (f + seq![u] + o),
{
    assert(l + seq![x] + ((e + seq![m] + f) + seq![u] + o)
        =~= (l + seq![x] + e) + seq![m] + (f + seq![u] + o));
    assert((l + seq![x] + (e + seq![m] + f)) + seq![u] + o
        =~= (l + seq![x] + e) + seq![m] + (f + seq![u] + o));
}

/// What may be asked of every item may be asked of the items on each side of
/// one.
proof fn lemma_asked_of_each_part<T, F: Fn(&T) -> bool>(goes_before: F, l: Seq<T>, x: T, r: Seq<T>)
    requires
        asks_of_each(goes_before, l + seq![x] + r),
    ensures
        asks_of_each(goes_before, l),
        asks_of_each(goes_before, r),
        goes_before.requires((&x,)),
{
    let all = l + seq![x] + r;
    assert(all[l.len() as int] == x);
    assert forall|i: int| #![trigger l[i]] 0 <= i < l.len() implies goes_before.requires((&l[i],)) by {
        assert(all[i] == l[i]);
    }
    assert forall|i: int| #![trigger r[i]] 0 <= i < r.len() implies goes_before.requires((&r[i],)) by {
        assert(all[l.len() + 1 + i] == r[i]);
    }
}

/// An item put among the items on one side of another is put among them all.
proof fn lemma_put_in_a_part<T>(l: Seq<T>, x: T, r: Seq<T>, place: usize, item: T)
    ensures
        place <= l.len() ==> l.insert(place as int, item) + seq![x] + r
            == (l + seq![x] + r).insert(place as int, item),
        place > l.len() ==> l + seq![x] + r.insert(up_to((place - l.len() - 1) as usize, r.len()), item)
            == (l + seq![x] + r).insert(up_to(place, (l + seq![x] + r).len()), item),
{
    let all = l + seq![x] + r;
    if place <= l.len() {
        assert(l.insert(place as int, item) + seq![x] + r =~= all.insert(place as int, item));
    } else {
        let within = up_to((place - l.len() - 1) as usize, r.len());
        assert(up_to(place, all.len()) == l.len() + 1 + within);
        assert(l + seq![x] + r.insert(within, item) =~= all.insert(up_to(place, all.len()), item));
    }
}

/// An item taken from the items on one side of another is taken from them all,
/// and the item between two sides, taken, may be replaced by its neighbour of
/// either.
proof fn lemma_take_from_a_part<T>(l: Seq<T>, x: T, r: Seq<T>, place: int)
    requires
        0 <= place,
    ensures
        ({
            let all = l + seq![x] + r;
            let after = place - l.len() - 1;
            &&& place < l.len() ==> all[place] == l[place] && l.remove(place) + seq![x] + r == all.remove(place)
            &&& l.len() < place < all.len() ==> all[place] == r[after]
                && l + seq![x] + r.remove(after) == all.remove(place)
            &&& all[l.len() as int] == x
            &&& l.len() == 0 ==> r == all.remove(0)
            &&& r.len() == 0 ==> l == all.remove(l.len() as int)
            &&& r.len() > 0 ==> l + seq![r[0]] + r.remove(0) == all.remove(l.len() as int)
            &&& l.len() > 0 ==> l.remove(l.len() - 1) + seq![l[l.len() - 1]] + r
                == all.remove(l.len() as int)
        }),
{
    let all = l + seq![x] + r;
    let after = place - l.len() - 1;
    if place < l.len() {
        assert(l.remove(place) + seq![x] + r =~= all.remove(place));
    }
    if l.len() < place < all.len() {
        assert(l + seq![x] + r.remove(after) =~= all.remove(place));
    }
    if l.len() == 0 {
        assert(r =~= all.remove(0));
    }
    if r.len() == 0 {
        assert(l =~= all.remove(l.len() as int));
    }
    if r.len() > 0 {
        assert(l + seq![r[0]] + r.remove(0) =~= all.remove(l.len() as int));
    }
    if l.len() > 0 {
        assert(l.remove(l.len() - 1) + seq![l[l.len() - 1]] + r =~= all.remove(l.len() as int));
    }
}

/// An item put in the place of one on a side of another is put in its place
/// among them all.
proof fn lemma_replace_in_a_part<T>(l: Seq<T>, x: T, r: Seq<T>, place: int, item: T)
    requires
        0 <= place,
    ensures
        ({
            let all = l + seq![x] + r;
            let after = place - l.len() - 1;
            &&& place < l.len() ==> all[place] == l[place]
                && l.update(place, item) + seq![x] + r == all.update(place, item)
            &&& place == l.len() ==> all[place] == x && l + seq![item] + r == all.update(place, item)
            &&& l.len() < place < all.len() ==> all[place] == r[after]
                && l + seq![x] + r.update(after, item) == all.update(place, item)
        }),
{
    let all = l + seq![x] + r;
    let after = place - l.len() - 1;
    if place < l.len() {
        assert(l.update(place, item) + seq![x] + r =~= all.update(place, item));
    }
    if place == l.len() {
        assert(l + seq![item] + r =~= all.update(place, item));
    }
    if l.len() < place < all.len() {
        assert(l + seq![x] + r.update(after, item) =~= all.update(place, item));
    }
}

/// The nodes of the longest path of a subtree.
spec fn depth_of<T>(link: Link<T>) -> nat
    decreases link,
{
    match link {
        None => 0,
        Some(node) => {
            let (left, right) = (depth_of(node.left), depth_of(node.right));
            1 + if left >= right { left } else { right }
        },
    }
}

/// The least weight of a tree `depth` deep: a child weighs at most three
/// quarters of its parent, so each step down is four thirds, rounded up.
pub open spec fn least_weight(depth: nat) -> nat
    decreases depth,
{
    if depth == 0 {
        1
    } else if depth == 1 {
        2
    } else {
        (4 * least_weight((depth - 1) as nat) + 2) / 3
    }
}

/// A sound tree weighs no less than the least of its depth, so its depth is
/// bounded by the logarithm of its count to the base four thirds, and so is
/// every recursion of this file.
proof fn lemma_depth_is_bounded<T>(link: Link<T>)
    requires
        sound(link),
    ensures
        least_weight(depth_of(link)) <= items_of(link).len() + 1,
    decreases link,
{
    if let Some(node) = link {
        lemma_depth_is_bounded(node.left);
        lemma_depth_is_bounded(node.right);
        assert(items_of(link).len() == items_of(node.left).len() + 1 + items_of(node.right).len());
    }
}

/// A key put where the keys before it end keeps keys in their order, so what
/// `partition_point` promises is what an ordered index asks of it.
fn a_key_put_where_it_stands_keeps_the_order(keys: &mut Ranked<u64>, key: u64)
    requires
        old(keys).sound(),
        old(keys).items().len() < usize::MAX,
        forall|i: int, j: int| 0 <= i < j < old(keys).items().len()
            ==> old(keys).items()[i] <= old(keys).items()[j],
    ensures
        final(keys).sound(),
        final(keys).items().len() == old(keys).items().len() + 1,
        forall|i: int, j: int| 0 <= i < j < final(keys).items().len()
            ==> final(keys).items()[i] <= final(keys).items()[j],
{
    let place = keys.partition_point(|held: &u64| -> (before: bool)
        ensures before == (*held < key)
    { *held < key });
    keys.put(place, key);
}

} // verus!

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
