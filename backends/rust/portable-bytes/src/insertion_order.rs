// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The order in which a table's slots were filled, oldest first, kept as an
//! intrusive doubly linked list over the slot numbers (docs/adr/0154, item 7
//! of its amendment on acceptance): each slot holds the number of the slot
//! filled just before it and of the one filled just after it, and the list
//! holds the oldest (its head) and the newest (its tail). Filling a slot links
//! it at the tail, and emptying one unlinks it wherever it is, both in O(1),
//! so a table that evicts its oldest entry evicts the head.
//!
//! No count or time stamp orders the slots, so nothing here can wrap: the
//! order is the links themselves. A slot that is not linked has [`InsertionOrder::NONE`]
//! for both its links, the number no slot has, as a table whose slot numbers are
//! below `u32::MAX` (the one generational index's rule, [`crate::SlotIndex`])
//! never names. A retired slot is never filled again, so it is never linked.

/// The order in which the slots of a table of `N` slots were filled, oldest
/// first: the slots that hold an entry, each linked to its neighbours by
/// number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertionOrder<const N: usize> {
    /// For each slot, the slot filled just before it, or [`Self::NONE`].
    prev: [u32; N],
    /// For each slot, the slot filled just after it, or [`Self::NONE`].
    next: [u32; N],
    /// The oldest slot, or [`Self::NONE`] when no slot is linked.
    head: u32,
    /// The newest slot, or [`Self::NONE`] when no slot is linked.
    tail: u32,
}

impl<const N: usize> Default for InsertionOrder<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> InsertionOrder<N> {
    /// The link that names no slot: past every slot number of a table whose
    /// numbers are below `u32::MAX`.
    pub const NONE: u32 = u32::MAX;

    /// The order of a table none of whose slots is filled.
    pub const fn new() -> Self {
        assert!(
            N < u32::MAX as usize,
            "a slot's number is a u32 below the number of InsertionOrder::NONE"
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

    /// The oldest linked slot, the one a table that evicts its oldest entry
    /// evicts, or `None` when no slot is linked.
    pub fn oldest(&self) -> Option<usize> {
        Self::slot_of(self.head)
    }

    /// The newest linked slot, or `None` when no slot is linked.
    pub fn newest(&self) -> Option<usize> {
        Self::slot_of(self.tail)
    }

    /// The slot filled just after the linked `slot`, or `None` when `slot`
    /// is the newest: the step of a walk of the table, oldest first.
    pub fn after(&self, slot: usize) -> Option<usize> {
        Self::slot_of(self.next[slot])
    }

    /// Whether `slot` is linked: it holds an entry of the table.
    pub fn is_linked(&self, slot: usize) -> bool {
        self.prev[slot] != Self::NONE || self.head == slot as u32
    }

    /// Link `slot`, which the table has just filled and which is not linked,
    /// as the newest.
    pub fn push_newest(&mut self, slot: usize) {
        debug_assert!(!self.is_linked(slot), "a slot is linked once");
        let link = slot as u32;
        self.prev[slot] = self.tail;
        self.next[slot] = Self::NONE;
        match Self::slot_of(self.tail) {
            Some(tail) => self.next[tail] = link,
            None => self.head = link,
        }
        self.tail = link;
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

    /// The linked slots, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        core::iter::successors(self.oldest(), move |&slot| self.after(slot))
    }
}

#[cfg(test)]
mod tests {
    use super::InsertionOrder;

    /// Slots come back in the order they were linked, whatever their numbers.
    #[test]
    fn slots_come_back_in_the_order_they_were_filled() {
        let mut order = InsertionOrder::<4>::new();
        assert_eq!((order.oldest(), order.newest()), (None, None));
        for slot in [2, 0, 3, 1] {
            order.push_newest(slot);
        }
        assert!(order.iter().eq([2, 0, 3, 1]));
        assert_eq!((order.oldest(), order.newest()), (Some(2), Some(1)));
        assert_eq!(
            (order.after(2), order.after(3), order.after(1)),
            (Some(0), Some(1), None)
        );
        assert!((0..4).all(|slot| order.is_linked(slot)));
    }

    /// Unlinking a slot in the middle, at the head and at the tail joins its
    /// neighbours, and the head is then the oldest slot still linked.
    #[test]
    fn an_unlinked_slot_leaves_its_neighbours_joined() {
        let mut order = InsertionOrder::<4>::new();
        for slot in 0..4 {
            order.push_newest(slot);
        }
        order.unlink(1);
        assert!(order.iter().eq([0, 2, 3]));
        assert!(!order.is_linked(1));
        order.unlink(0);
        assert!(order.iter().eq([2, 3]));
        assert_eq!(order.oldest(), Some(2));
        order.unlink(3);
        assert!(order.iter().eq([2]));
        assert_eq!((order.oldest(), order.newest()), (Some(2), Some(2)));
        order.unlink(2);
        assert_eq!((order.oldest(), order.newest()), (None, None));
        assert_eq!(order.iter().next(), None);
    }

    /// A slot emptied and filled again is the newest, not where it was: the
    /// order is the order of filling, not of slot numbers.
    #[test]
    fn a_slot_filled_again_is_the_newest() {
        let mut order = InsertionOrder::<3>::new();
        for slot in 0..3 {
            order.push_newest(slot);
        }
        order.unlink(0);
        order.push_newest(0);
        assert!(order.iter().eq([1, 2, 0]));
        assert_eq!(order.oldest(), Some(1));
        assert_eq!(order, {
            let mut again = InsertionOrder::<3>::new();
            for slot in [1, 2, 0] {
                again.push_newest(slot);
            }
            again
        });
    }
}
