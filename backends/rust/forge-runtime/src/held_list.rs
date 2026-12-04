// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The lists a storage profile holds a codec's list in, as the codec runtime
//! writes and projects them: the language's `BoundedList` in either storage
//! (docs/adr/0180, D2), whose push and removal are one body each over the
//! list's stated layout (`sce_portable_bytes::raw`), and whose drain reads
//! each slot by its position past the slots' address and indexes no slice.
//!
//! No other list is one: a list whose drain indexes its slots, as
//! `heapless::Vec`'s drop does, would put a bounds check, and the panic it
//! calls, in every owned projection of a codec, whose
//! [`crate::storage::try_project_list`] drops the drain of a source with
//! entries left where an entry's projection fails.
//!
//! The tests below are run under Miri by `scripts/gates/forge-rust.sh`, which
//! sees an entry dropped twice, read misaligned or read without the
//! provenance of what it borrows, where a count of drops does not.

use core::cell::Cell;
use core::sync::atomic::{AtomicUsize, Ordering};
use core::{mem, ptr};

use crate::bounded::{try_collect_bounded, Bounded};
use crate::codec::{push_keeping, CodecError, EntryKinds, NoKinds};
use crate::storage::{try_project_list, BoundedList, SceList};

/// A list of at most `N` entries held in the value, the inline profile's.
type List<T, const N: usize> = BoundedList<T, N, sce_portable_bytes::Inline>;

/// An entry that counts its drops in a cell the test owns, and says its place
/// and its kind.
struct Counted<'d> {
    id: u8,
    kind: u8,
    drops: &'d Cell<usize>,
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

fn counted(id: u8, kind: u8, drops: &Cell<usize>) -> Counted<'_> {
    Counted { id, kind, drops }
}

/// The places of the entries a list holds, in order.
fn ids<const N: usize>(list: &List<Counted<'_>, N>) -> List<u8, N> {
    let mut out = List::new();
    for entry in list.iter() {
        assert!(out.push(entry.id).is_ok(), "as many places as entries");
    }
    out
}

/// The kinds the gates on a list of `Counted` ask for: `KINDS` of them, an
/// entry being of the one its `kind` says.
struct ByKind<const KINDS: usize>;

impl<'d, const KINDS: usize> EntryKinds<Counted<'d>> for ByKind<KINDS> {
    const COUNT: usize = KINDS;

    fn is(entry: &Counted<'d>, kind: usize) -> bool {
        usize::from(entry.kind) == kind
    }
}

#[test]
fn an_entry_is_held_in_the_slot_at_the_length_until_the_list_is_full() {
    let mut list: List<u32, 3> = List::new();
    for value in [10, 20, 30] {
        assert_eq!(SceList::try_push(&mut list, value), Ok(()));
    }
    assert!(SceList::is_full(&list));
    assert_eq!(
        SceList::try_push(&mut list, 40),
        Err(CodecError::CapacityExceeded)
    );
    assert_eq!(SceList::as_slice(&list), &[10, 20, 30]);
}

#[test]
fn an_entry_refused_is_dropped_once_and_one_held_with_its_list() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 2> = List::new();
    assert_eq!(SceList::try_push(&mut list, counted(0, 0, &drops)), Ok(()));
    assert_eq!(SceList::try_push(&mut list, counted(1, 0, &drops)), Ok(()));
    assert_eq!(drops.get(), 0, "a held entry is not dropped by its push");
    assert_eq!(
        SceList::try_push(&mut list, counted(2, 0, &drops)),
        Err(CodecError::CapacityExceeded)
    );
    assert_eq!(drops.get(), 1, "the refused entry is dropped, once");
    assert_eq!(ids(&list), &[0u8, 1]);
    drop(list);
    assert_eq!(drops.get(), 3, "the list drops what it holds, once each");
}

#[test]
fn an_entry_removed_is_dropped_once_and_the_rest_close_the_gap() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 4> = List::new();
    for id in 0..4 {
        assert_eq!(SceList::try_push(&mut list, counted(id, 0, &drops)), Ok(()));
    }
    SceList::remove_at(&mut list, 1);
    assert_eq!(drops.get(), 1);
    assert_eq!(ids(&list), &[0u8, 2, 3]);
    // The last entry: nothing after it moves.
    SceList::remove_at(&mut list, 2);
    assert_eq!(drops.get(), 2);
    assert_eq!(ids(&list), &[0u8, 2]);
    // The first: every entry after it moves.
    SceList::remove_at(&mut list, 0);
    assert_eq!(drops.get(), 3);
    assert_eq!(ids(&list), &[2u8]);
    // A slot a removal freed holds the next push.
    assert_eq!(SceList::try_push(&mut list, counted(9, 0, &drops)), Ok(()));
    assert_eq!(ids(&list), &[2u8, 9]);
    drop(list);
    assert_eq!(drops.get(), 5, "every entry is dropped once");
}

/// A removal past the end moves nothing and drops nothing: the list is as it
/// was, and the runtime keeps no panic path for it.
#[test]
fn a_removal_past_the_end_removes_nothing() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 4> = List::new();
    assert_eq!(SceList::try_push(&mut list, counted(0, 0, &drops)), Ok(()));
    SceList::remove_at(&mut list, 1);
    SceList::remove_at(&mut list, usize::MAX);
    assert_eq!(ids(&list), &[0u8]);
    assert_eq!(drops.get(), 0);
    drop(list);
    assert_eq!(drops.get(), 1);
}

#[test]
fn a_full_list_with_no_kind_asked_holds_what_it_holds_and_reads_on() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 2> = List::new();
    let mut full = false;
    for id in 0..3 {
        push_keeping::<_, NoKinds>(&mut list, counted(id, 0, &drops), &mut full);
    }
    assert!(full, "the entry past the capacity is noted");
    assert_eq!(ids(&list), &[0u8, 1]);
    assert_eq!(
        drops.get(),
        1,
        "the entry past the capacity is dropped, once"
    );
    drop(list);
    assert_eq!(drops.get(), 3);
}

#[test]
fn an_entry_of_a_new_kind_past_the_capacity_takes_the_place_of_a_spare_one() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 2> = List::new();
    let mut full = false;
    push_keeping::<_, ByKind<2>>(&mut list, counted(0, 0, &drops), &mut full);
    push_keeping::<_, ByKind<2>>(&mut list, counted(1, 0, &drops), &mut full);
    assert!(!full);
    // Of a kind the list holds none of: it takes the place of the last entry
    // whose kind another entry also holds, which is dropped once.
    push_keeping::<_, ByKind<2>>(&mut list, counted(2, 1, &drops), &mut full);
    assert!(full);
    assert_eq!(ids(&list), &[0u8, 2]);
    assert_eq!(drops.get(), 1, "the entry given up is dropped, once");
    // Of a kind the list holds: it is read and not held.
    push_keeping::<_, ByKind<2>>(&mut list, counted(3, 0, &drops), &mut full);
    assert_eq!(ids(&list), &[0u8, 2]);
    assert_eq!(drops.get(), 2, "the entry not held is dropped, once");
    drop(list);
    assert_eq!(drops.get(), 4);
}

#[test]
fn a_full_list_whose_every_entry_is_the_one_of_its_kind_keeps_them_all() {
    let drops = Cell::new(0);
    let mut list: List<Counted<'_>, 2> = List::new();
    let mut full = false;
    push_keeping::<_, ByKind<3>>(&mut list, counted(0, 0, &drops), &mut full);
    push_keeping::<_, ByKind<3>>(&mut list, counted(1, 1, &drops), &mut full);
    // A new kind, and no entry another one stands in for: none is given up.
    push_keeping::<_, ByKind<3>>(&mut list, counted(2, 2, &drops), &mut full);
    assert!(full);
    assert_eq!(ids(&list), &[0u8, 1]);
    assert_eq!(
        drops.get(),
        1,
        "only the entry past the capacity is dropped"
    );
    drop(list);
    assert_eq!(drops.get(), 3);
}

/// A zero-sized entry with drop glue, counted in a static only
/// `zero_sized_entries_are_counted_pushed_removed_and_dropped` touches.
struct Mark;

static MARK_DROPS: AtomicUsize = AtomicUsize::new(0);

impl Drop for Mark {
    fn drop(&mut self) {
        MARK_DROPS.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn zero_sized_entries_are_counted_pushed_removed_and_dropped() {
    assert_eq!(mem::size_of::<Mark>(), 0);
    let mut list: List<Mark, 3> = List::new();
    for _ in 0..3 {
        assert_eq!(SceList::try_push(&mut list, Mark), Ok(()));
    }
    assert_eq!(
        SceList::try_push(&mut list, Mark),
        Err(CodecError::CapacityExceeded)
    );
    assert_eq!(MARK_DROPS.load(Ordering::Relaxed), 1);
    SceList::remove_at(&mut list, 1);
    assert_eq!(MARK_DROPS.load(Ordering::Relaxed), 2);
    assert_eq!(SceList::as_slice(&list).len(), 2);
    drop(list);
    assert_eq!(MARK_DROPS.load(Ordering::Relaxed), 4);

    // And with no drop glue at all.
    let mut units: List<(), 2> = List::new();
    assert_eq!(SceList::try_push(&mut units, ()), Ok(()));
    assert_eq!(SceList::try_push(&mut units, ()), Ok(()));
    assert_eq!(
        SceList::try_push(&mut units, ()),
        Err(CodecError::CapacityExceeded)
    );
    SceList::remove_at(&mut units, 0);
    assert_eq!(SceList::as_slice(&units).len(), 1);
}

/// An entry aligned past its size's own need.
#[derive(Debug, PartialEq)]
#[repr(align(64))]
struct Wide(u8);

#[test]
fn an_over_aligned_entry_is_held_aligned_in_every_slot() {
    let mut list: List<Wide, 3> = List::new();
    for value in 1..=3 {
        assert_eq!(SceList::try_push(&mut list, Wide(value)), Ok(()));
    }
    SceList::remove_at(&mut list, 0);
    assert_eq!(SceList::as_slice(&list), &[Wide(2), Wide(3)]);
    for entry in SceList::as_slice(&list) {
        assert!(ptr::from_ref(entry).is_aligned());
    }
}

#[test]
fn an_entry_that_borrows_keeps_its_reference_and_its_padding_moves_with_it() {
    let frame = [1u8, 2, 3, 4, 5, 6];
    // A slice and a short integer: a reference whose provenance the copy keeps,
    // and padding bytes it copies uninitialised.
    let mut list: List<(&[u8], u16), 3> = List::new();
    assert_eq!(SceList::try_push(&mut list, (&frame[..2], 7)), Ok(()));
    assert_eq!(SceList::try_push(&mut list, (&frame[2..4], 8)), Ok(()));
    assert_eq!(SceList::try_push(&mut list, (&frame[4..], 9)), Ok(()));
    SceList::remove_at(&mut list, 0);
    let held = SceList::as_slice(&list);
    assert_eq!(held, &[(&frame[2..4], 8), (&frame[4..], 9)]);
    assert_eq!(
        held[0].0.as_ptr(),
        frame[2..].as_ptr(),
        "the frame's memory, not a copy"
    );
}

/// Four counted entries, in a list of the storage `S`.
fn four<S: sce_portable_bytes::ListStorage>(drops: &Cell<usize>) -> BoundedList<Counted<'_>, 4, S> {
    let mut list = BoundedList::new();
    for id in 0..4 {
        assert!(list.push(counted(id, 0, drops)).is_ok(), "four fit four");
    }
    list
}

// An owned projection stops at the first entry whose projection fails, as a
// collect of `Result`s does: the entries it handed out are the projection's to
// drop, and the ones it did not reach are dropped with the source's walk, each
// once, whatever the storage of the source.
#[test]
fn a_projection_that_fails_part_way_drops_every_entry_once() {
    fn failing<S: sce_portable_bytes::ListStorage>() {
        let drops = Cell::new(0);
        let mut reached = 0;
        let out: Result<List<u8, 4>, _> = try_project_list(four::<S>(&drops), |entry| {
            reached += 1;
            if entry.id == 1 {
                Err(CodecError::InvalidUtf8)
            } else {
                Ok(entry.id)
            }
        });
        assert_eq!(out, Err(CodecError::InvalidUtf8));
        assert_eq!(reached, 2, "the projection stops at the entry that fails");
        assert_eq!(drops.get(), 4, "each entry is dropped once");
    }
    failing::<sce_portable_bytes::Inline>();
    #[cfg(feature = "alloc")]
    failing::<sce_portable_bytes::Heap>();
}

// A decoded list held to its bound is projected as a list is: the entries
// handed out are the projection's to drop, the ones not reached are dropped
// with the drain, each once, and the list is emptied where it stands in the
// argument and dropped with it.
#[test]
fn a_bounded_projection_that_fails_part_way_drops_every_entry_once() {
    fn failing<S: sce_portable_bytes::ListStorage>() {
        let drops = Cell::new(0);
        let decoded: Bounded<_, 4> = Bounded::new(four::<S>(&drops)).expect("four of at most four");
        let mut reached = 0;
        let out: Result<Bounded<List<u8, 4>, 4>, _> = try_collect_bounded(decoded, |entry| {
            reached += 1;
            if entry.id == 2 {
                Err(CodecError::InvalidUtf8)
            } else {
                Ok(entry.id)
            }
        });
        assert!(matches!(out, Err(CodecError::InvalidUtf8)));
        assert_eq!(reached, 3, "the projection stops at the entry that fails");
        assert_eq!(drops.get(), 4, "each entry is dropped once");
    }
    failing::<sce_portable_bytes::Inline>();
    #[cfg(feature = "alloc")]
    failing::<sce_portable_bytes::Heap>();
}

// A decoded list held to its bound, projected to its end, keeps its entries in
// order and drops none of them on the way.
#[test]
fn a_bounded_projection_that_reaches_the_end_holds_every_entry() {
    fn whole<S: sce_portable_bytes::ListStorage>() {
        let drops = Cell::new(0);
        let decoded: Bounded<_, 4> = Bounded::new(four::<S>(&drops)).expect("four of at most four");
        let out: Result<Bounded<List<Counted<'_>, 4>, 4>, _> = try_collect_bounded(decoded, Ok);
        let held = out.expect("four fit four").into_inner();
        assert_eq!(ids(&held), &[0u8, 1, 2, 3]);
        assert_eq!(drops.get(), 0);
        drop(held);
        assert_eq!(drops.get(), 4);
    }
    whole::<sce_portable_bytes::Inline>();
    #[cfg(feature = "alloc")]
    whole::<sce_portable_bytes::Heap>();
}

// The destination refuses an entry past its capacity: the entry projected and
// refused, the ones it held and the ones not reached are each dropped once.
#[test]
fn a_projection_into_a_list_too_short_drops_every_entry_once() {
    fn too_short<S: sce_portable_bytes::ListStorage>() {
        let drops = Cell::new(0);
        let out: Result<List<Counted<'_>, 2>, _> = try_project_list(four::<S>(&drops), Ok);
        assert!(matches!(out, Err(CodecError::CapacityExceeded)));
        assert_eq!(drops.get(), 4, "each entry is dropped once");
    }
    too_short::<sce_portable_bytes::Inline>();
    #[cfg(feature = "alloc")]
    too_short::<sce_portable_bytes::Heap>();
}

// A projection that reaches the end holds every entry, in order, and drops none.
#[test]
fn a_projection_that_reaches_the_end_holds_every_entry() {
    fn whole<S: sce_portable_bytes::ListStorage>() {
        let drops = Cell::new(0);
        let out: Result<List<Counted<'_>, 4>, _> = try_project_list(four::<S>(&drops), Ok);
        let held = out.expect("four fit four");
        assert_eq!(ids(&held), &[0u8, 1, 2, 3]);
        assert_eq!(drops.get(), 0);
        drop(held);
        assert_eq!(drops.get(), 4);
    }
    whole::<sce_portable_bytes::Inline>();
    #[cfg(feature = "alloc")]
    whole::<sce_portable_bytes::Heap>();
}
