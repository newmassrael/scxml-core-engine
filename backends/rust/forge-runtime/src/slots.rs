// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The slots a generated bounded collection keeps its entries in: `N` of
//! them, each an entry or none, on the heap where this crate is built with its
//! `alloc` feature and in the value where it is not (docs/adr/0053, amendment
//! of 2026-12-07).
//!
//! The choice is this crate's, read where this crate is built, and not a
//! feature of the crate that includes the generated collection. Cargo turns
//! `alloc` on for this crate once any crate of a build asks for it, so a build
//! holds one answer, and the generated code names no feature. A collection
//! reads and writes its slots by their index through the slice they deref to;
//! their count never changes.

use core::ops::{Deref, DerefMut};

/// `N` slots of `T`, each `Some(entry)` or `None`.
pub struct Slots<T, const N: usize> {
    #[cfg(feature = "alloc")]
    slots: alloc::vec::Vec<Option<T>>,
    #[cfg(not(feature = "alloc"))]
    slots: heapless::Vec<Option<T>, N>,
}

impl<T, const N: usize> Slots<T, N> {
    /// `N` slots, each empty. With `alloc` the one allocation holds all of
    /// them.
    #[cfg(feature = "alloc")]
    pub fn new() -> Self {
        let mut slots = alloc::vec::Vec::with_capacity(N);
        slots.resize_with(N, || None);
        Self { slots }
    }

    /// `N` slots, each empty, held in the value.
    #[cfg(not(feature = "alloc"))]
    pub fn new() -> Self {
        let mut slots = heapless::Vec::new();
        for _ in 0..N {
            // A vector of capacity `N` takes each of the `N` pushes.
            let _ = slots.push(None);
        }
        Self { slots }
    }
}

impl<T, const N: usize> Default for Slots<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Deref for Slots<T, N> {
    type Target = [Option<T>];

    fn deref(&self) -> &[Option<T>] {
        &self.slots
    }
}

impl<T, const N: usize> DerefMut for Slots<T, N> {
    fn deref_mut(&mut self) -> &mut [Option<T>] {
        &mut self.slots
    }
}

#[cfg(test)]
mod tests {
    use super::Slots;

    /// A collection's slots are `N`, each empty when made, and one written by
    /// its index reads back what was written, leaving the others empty.
    #[test]
    fn the_slots_are_n_each_empty_and_written_by_index() {
        let mut slots: Slots<u32, 4> = Slots::new();
        assert_eq!(slots.len(), 4);
        assert!(slots.iter().all(Option::is_none));
        slots[2] = Some(7);
        assert_eq!(slots[2], Some(7));
        assert_eq!(slots.iter().flatten().count(), 1);
        slots[2] = None;
        assert!(slots.iter().all(Option::is_none));
    }

    /// A collection of no slots has none.
    #[test]
    fn a_collection_of_no_slots_has_none() {
        let slots: Slots<u8, 0> = Slots::default();
        assert!(slots.is_empty());
    }
}
