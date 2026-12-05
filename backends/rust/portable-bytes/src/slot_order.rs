// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The order a table walks its filled slots in, kept as an intrusive doubly
//! linked list over the slot numbers (docs/adr/0154, item 7 of its amendment on
//! acceptance): each slot holds the number of the slot just before it and of
//! the one just after it, and the list holds its first slot (its head) and its
//! last (its tail). Emptying a slot unlinks it wherever it is, in O(1).
//!
//! A table orders its slots one of two ways, both kept here. In the order its
//! entries were inserted in, a filled slot is linked at the tail in O(1), so the
//! head is the oldest entry, the one a table that evicts its oldest entry
//! evicts. In the ascending order of a key, a filled slot is linked after the
//! last slot whose key is not above its own, found by a search back from the
//! tail ([`SlotOrder::insert_ordered`]): O(n) in the slots linked, which a
//! bounded table's capacity bounds, and O(1) for keys inserted in ascending
//! order; equal keys stay in the order they were inserted in, so the order is
//! total and stable.
//!
//! No count or time stamp orders the slots, so nothing here can wrap: the
//! order is the links themselves. A slot that is not linked has [`SlotOrder::NONE`]
//! for both its links, the number no slot has, as a table whose slot numbers are
//! below `u32::MAX` (the one generational index's rule, [`crate::SlotIndex`])
//! never names. A retired slot is never filled again, so it is never linked.

/// The order of the filled slots of a table of `N` slots: the slots that hold
/// an entry, each linked to its neighbours by number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotOrder<const N: usize> {
    /// For each slot, the slot just before it, or [`Self::NONE`].
    prev: [u32; N],
    /// For each slot, the slot just after it, or [`Self::NONE`].
    next: [u32; N],
    /// The first slot, or [`Self::NONE`] when no slot is linked.
    head: u32,
    /// The last slot, or [`Self::NONE`] when no slot is linked.
    tail: u32,
}

impl<const N: usize> Default for SlotOrder<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> SlotOrder<N> {
    /// The link that names no slot: past every slot number of a table whose
    /// numbers are below `u32::MAX`.
    pub const NONE: u32 = u32::MAX;

    /// The order of a table none of whose slots is filled.
    pub const fn new() -> Self {
        assert!(
            N < u32::MAX as usize,
            "a slot's number is a u32 below the number of SlotOrder::NONE"
        );
        Self {
            prev: [Self::NONE; N],
            next: [Self::NONE; N],
            head: Self::NONE,
            tail: Self::NONE,
        }
    }

    /// The slot a link names, or `None` for [`Self::NONE`].
    fn slot_of(link: u32) -> Option<usize> {
        if link == Self::NONE {
            None
        } else {
            Some(link as usize)
        }
    }

    /// The first linked slot, or `None` when no slot is linked: in the order
    /// of insertion the oldest, the one a table that evicts its oldest entry
    /// evicts.
    pub fn first(&self) -> Option<usize> {
        Self::slot_of(self.head)
    }

    /// The last linked slot, or `None` when no slot is linked.
    pub fn last(&self) -> Option<usize> {
        Self::slot_of(self.tail)
    }

    /// The slot just after the linked `slot`, or `None` when `slot` is the
    /// last: the step of a walk of the table.
    pub fn after(&self, slot: usize) -> Option<usize> {
        Self::slot_of(self.next[slot])
    }

    /// The slot just before the linked `slot`, or `None` when `slot` is the
    /// first.
    pub fn before(&self, slot: usize) -> Option<usize> {
        Self::slot_of(self.prev[slot])
    }

    /// Whether `slot` is linked: it holds an entry of the table.
    pub fn is_linked(&self, slot: usize) -> bool {
        self.prev[slot] != Self::NONE || self.head == slot as u32
    }

    /// Link `slot`, which the table has just filled and which is not linked,
    /// just after the linked slot `after`, or first when `after` is `None`.
    pub fn link_after(&mut self, slot: usize, after: Option<usize>) {
        debug_assert!(!self.is_linked(slot), "a slot is linked once");
        let link = slot as u32;
        let next = match after {
            Some(before) => {
                debug_assert!(
                    self.is_linked(before),
                    "a slot is linked after a linked one"
                );
                core::mem::replace(&mut self.next[before], link)
            }
            None => core::mem::replace(&mut self.head, link),
        };
        self.prev[slot] = after.map_or(Self::NONE, |before| before as u32);
        self.next[slot] = next;
        match Self::slot_of(next) {
            Some(following) => self.prev[following] = link,
            None => self.tail = link,
        }
    }

    /// Link `slot`, which the table has just filled and which is not linked,
    /// as the last: the order of insertion.
    pub fn push_last(&mut self, slot: usize) {
        self.link_after(slot, self.last());
    }

    /// Link `slot`, which the table has just filled and which is not linked,
    /// just after the last linked slot that `stays_before` holds goes before it,
    /// searching back from the last, or first when it holds that of none.
    ///
    /// A table ordered by a key asks whether a slot's key is not above the key
    /// of `slot`: the slot is then linked after every slot of a lower or equal
    /// key and before every slot of a higher one, so the walk is in ascending
    /// order of the key and an entry of a key already held comes after the
    /// entries of that key inserted before it. O(n) in the slots linked, and
    /// O(1) when keys come in ascending order.
    pub fn insert_ordered(&mut self, slot: usize, mut stays_before: impl FnMut(usize) -> bool) {
        let mut after = self.last();
        while let Some(candidate) = after {
            if stays_before(candidate) {
                break;
            }
            after = self.before(candidate);
        }
        self.link_after(slot, after);
    }

    /// Unlink `slot`, which the table has just emptied and which is linked,
    /// wherever it is in the order; its neighbours become each other's.
    pub fn unlink(&mut self, slot: usize) {
        debug_assert!(self.is_linked(slot), "only a linked slot is unlinked");
        let (prev, next) = (self.prev[slot], self.next[slot]);
        match Self::slot_of(prev) {
            Some(before) => self.next[before] = next,
            None => self.head = next,
        }
        match Self::slot_of(next) {
            Some(after) => self.prev[after] = prev,
            None => self.tail = prev,
        }
        self.prev[slot] = Self::NONE;
        self.next[slot] = Self::NONE;
    }

    /// The linked slots, first to last.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        core::iter::successors(self.first(), move |&slot| self.after(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::SlotOrder;

    /// Slots pushed last come back in the order they were linked, whatever
    /// their numbers.
    #[test]
    fn slots_come_back_in_the_order_they_were_filled() {
        let mut order = SlotOrder::<4>::new();
        assert_eq!((order.first(), order.last()), (None, None));
        for slot in [2, 0, 3, 1] {
            order.push_last(slot);
        }
        assert!(order.iter().eq([2, 0, 3, 1]));
        assert_eq!((order.first(), order.last()), (Some(2), Some(1)));
        assert_eq!(
            (order.after(2), order.after(3), order.after(1)),
            (Some(0), Some(1), None)
        );
        assert_eq!((order.before(0), order.before(2)), (Some(2), None));
        assert!((0..4).all(|slot| order.is_linked(slot)));
    }

    /// Unlinking a slot in the middle, at the head and at the tail joins its
    /// neighbours, and the head is then the oldest slot still linked.
    #[test]
    fn an_unlinked_slot_leaves_its_neighbours_joined() {
        let mut order = SlotOrder::<4>::new();
        for slot in 0..4 {
            order.push_last(slot);
        }
        order.unlink(1);
        assert!(order.iter().eq([0, 2, 3]));
        assert!(!order.is_linked(1));
        order.unlink(0);
        assert!(order.iter().eq([2, 3]));
        assert_eq!(order.first(), Some(2));
        order.unlink(3);
        assert!(order.iter().eq([2]));
        assert_eq!((order.first(), order.last()), (Some(2), Some(2)));
        order.unlink(2);
        assert_eq!((order.first(), order.last()), (None, None));
        assert_eq!(order.iter().next(), None);
    }

    /// A slot emptied and filled again is the last, not where it was: the
    /// order is the order of filling, not of slot numbers.
    #[test]
    fn a_slot_filled_again_is_the_last() {
        let mut order = SlotOrder::<3>::new();
        for slot in 0..3 {
            order.push_last(slot);
        }
        order.unlink(0);
        order.push_last(0);
        assert!(order.iter().eq([1, 2, 0]));
        assert_eq!(order.first(), Some(1));
        assert_eq!(order, {
            let mut again = SlotOrder::<3>::new();
            for slot in [1, 2, 0] {
                again.push_last(slot);
            }
            again
        });
    }

    /// Slots inserted by a key walk in ascending order of it, and a slot of a
    /// key already held comes after the slots of that key linked before it.
    #[test]
    fn slots_inserted_by_a_key_walk_in_its_order_and_ties_in_insertion_order() {
        let keys = [3, 1, 2, 1, 3, 0];
        let mut order = SlotOrder::<6>::new();
        for (slot, key) in keys.iter().enumerate() {
            order.insert_ordered(slot, |other| keys[other] <= *key);
        }
        assert!(order.iter().eq([5, 1, 3, 2, 0, 4]));
        assert_eq!((order.first(), order.last()), (Some(5), Some(4)));
        assert_eq!((order.before(1), order.after(4)), (Some(5), None));
        order.unlink(3);
        order.insert_ordered(3, |other| keys[other] <= 1);
        assert!(
            order.iter().eq([5, 1, 3, 2, 0, 4]),
            "a slot taken again joins its key's entries last"
        );
        order.unlink(5);
        order.insert_ordered(5, |other| keys[other] <= 4);
        assert!(order.iter().eq([1, 3, 2, 0, 4, 5]));
    }
}
