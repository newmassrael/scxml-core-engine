// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one generational index of SCE (docs/adr/0154, D2, and docs/adr/0111,
//! D4, both as amended 2026-12-05): the name a slot crosses an interface by,
//! whether the slot is an entry of a map whose host lends its slots, a slot of
//! a buffer pool lent to a link, or an instance of a link table or a door's
//! table. One type and one rule serve them all, so a host that keeps a table of
//! its own beside any of them indexes it the same way and reads a stale name
//! the same way.
//!
//! The rule (the slot-map pattern): each slot keeps a generation, how many
//! times it was freed, and a name is the slot's number and the generation the
//! slot had when the name was taken. A name whose generation is not the slot's
//! names nothing, so a name kept past the free of its slot never reads what
//! took the slot after it. The generation is 64 bits, and a slot whose
//! generation would reach [`SlotIndex::RETIRED`] is retired instead: it is
//! never taken again, and counts as taken toward its table's limit. So no slot
//! is ever named twice by one generation, and "a stale name reads nothing"
//! holds without an exception. At 2^64 frees a slot is out of reach of any
//! device's uptime, as a 32-bit count would not be: one slot freed 10^4 times
//! a second wraps 2^32 in about five days.

/// A slot's name across an interface (a trait object, a C ABI): its number and
/// the generation the slot had when the name was taken.
///
/// Laid out alike on every target, the number at offset 0, four bytes that are
/// always zero at offset 4, and the generation at offset 8, 16 bytes in all:
/// the reserved word places the generation where a `uint64` aligned to 8 bytes
/// sits, whatever the target aligns a `uint64` to, so the C11 runtime's
/// `sce_slot_index_t` (`sce/slot_index.h`) is the same bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlotIndex {
    /// The slot's number, from 0.
    pub slot: u32,
    /// Always zero: built only by [`SlotIndex::new`].
    reserved: u32,
    /// How many times the slot was freed before the name was taken; never
    /// [`SlotIndex::RETIRED`] for a slot that holds what the name names.
    pub generation: u64,
}

impl SlotIndex {
    /// The generation of a retired slot, which no lending and no entry ever
    /// has: a slot freed at the generation before it is retired, never taken
    /// again.
    pub const RETIRED: u64 = u64::MAX;

    /// The name no slot has: past every number a table holds, of the retired
    /// generation, which no slot that holds anything is of.
    pub const NONE: Self = Self::new(u32::MAX, Self::RETIRED);

    /// The name of the slot numbered `slot` at the generation `generation`.
    pub const fn new(slot: u32, generation: u64) -> Self {
        Self {
            slot,
            reserved: 0,
            generation,
        }
    }

    /// The generation a slot of the generation `generation` has once it is
    /// freed: the next one, or [`Self::RETIRED`], which it stays at once it is
    /// there.
    pub const fn next_generation(generation: u64) -> u64 {
        generation.saturating_add(1)
    }

    /// Whether a slot of the generation `generation` is retired: it is never
    /// taken again, and counts as taken toward its table's limit.
    pub const fn is_retired(generation: u64) -> bool {
        generation == Self::RETIRED
    }
}

const _: () = assert!(
    core::mem::size_of::<SlotIndex>() == 16,
    "a slot index is 16 bytes on every target"
);

#[cfg(test)]
mod tests {
    use super::SlotIndex;

    /// The layout every target and the C11 runtime share: the number at 0, the
    /// reserved word at 4 and the generation at 8, 16 bytes, nothing between.
    #[test]
    fn a_slot_index_is_laid_out_alike_on_every_target() {
        let index = SlotIndex::new(7, 9);
        let at = |field: *const u8| field as usize - core::ptr::addr_of!(index) as usize;
        assert_eq!(at(core::ptr::addr_of!(index.slot).cast()), 0);
        assert_eq!(at(core::ptr::addr_of!(index.reserved).cast()), 4);
        assert_eq!(at(core::ptr::addr_of!(index.generation).cast()), 8);
        assert_eq!(core::mem::size_of::<SlotIndex>(), 16);
        assert_eq!(index.reserved, 0);
        assert_eq!((index.slot, index.generation), (7, 9));
    }

    /// A freed slot's generation moves to the next, and the generation before
    /// the retired one moves to it and stays there: no slot is named twice by
    /// one generation.
    #[test]
    fn a_generation_moves_on_and_stops_at_retirement() {
        assert_eq!(SlotIndex::next_generation(0), 1);
        assert!(!SlotIndex::is_retired(0));
        assert!(!SlotIndex::is_retired(SlotIndex::RETIRED - 1));
        assert_eq!(
            SlotIndex::next_generation(SlotIndex::RETIRED - 1),
            SlotIndex::RETIRED
        );
        assert!(SlotIndex::is_retired(SlotIndex::next_generation(
            SlotIndex::RETIRED - 1
        )));
        assert_eq!(
            SlotIndex::next_generation(SlotIndex::RETIRED),
            SlotIndex::RETIRED
        );
        assert!(SlotIndex::is_retired(SlotIndex::NONE.generation));
        assert_eq!(SlotIndex::NONE.slot, u32::MAX);
        assert_ne!(SlotIndex::NONE, SlotIndex::new(u32::MAX, 0));
    }
}
