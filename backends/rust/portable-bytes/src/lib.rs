// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bounded collections of the language, shared by the codec runtime
//! (`sce-forge-runtime`), the statechart-emit runtime (`sce-rust-runtime`)
//! and every generated Rust unit, compiling on both the std/alloc and the
//! heap-free no_std profiles (docs/adr/0086, sections 7.4 and 16.3):
//!
//! * a text of at most `N` UTF-8 bytes, [`SceString`];
//! * a byte string of at most `N` bytes, [`SceBytes`];
//! * a list of at most `N` values of any type, [`BoundedList`];
//! * a map of at most `N` entries by key and a set of at most `N` keys,
//!   [`BoundedMap`] and [`BoundedSet`] (docs/adr/0108), the [`map`] module's.
//!
//! Every value of these types, in every storage, is ordered by one total
//! comparison, the [`compare`] module's (docs/adr/0151, D2).
//!
//! Each has one name, and its bound is hard on every storage: every
//! constructor and every append refuses past `N`, so a value that exists is
//! one of its type.
//!
//! # The storage is a parameter of the type, chosen by the deployment
//!
//! Where a collection keeps its elements is the last parameter of its type, and
//! no type has a default: [`Inline`], the bound reserved in the value, which
//! never allocates; `Heap`, grown as the collection fills and never past its
//! bound, where an allocator is available. A map and a set take, beside these,
//! [`Linear`] and a run of memory its host lends, [`Lent`] or [`LentIndexed`]
//! (docs/adr/0154). One family of markers serves every collection, so the
//! storage of a machine is one marker, which its generator names from the
//! machine's deployment (`Inline` for a machine of `platform.class: mcu` and
//! for one generated with no deployment, `Heap` for one of `ap`).
//!
//! The storage is a type and not a feature of the build: Cargo turns a feature
//! on for every crate of a build once one crate asks for it, so a storage the
//! crate's `alloc` feature chose would move every collection of a build onto
//! the heap as soon as one crate had an allocator. As a type, a machine of fixed
//! memory keeps its collections inline beside a machine that grows them, in one
//! build. The `alloc` feature only says whether `Heap` exists.
//!
//! A storage decides where the elements live and never how many there may be:
//! every operation answers alike on every storage, two values of one type are
//! equal when their elements are whatever their storages, and a value converts
//! to the same bound in another storage with no check (`From`), since both hold at
//! most `N`.
//!
//! `N` rides on the type, so a hand-assembled owner (a codec's encode-side
//! builder, or a typed-event inject caller) infers the bound from the
//! destination field's type, `SceBytes::from_slice(&v)?`, instead of writing it
//! at every call site.

#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod compare;
// IEEE 754-2019 totalOrder of floating numbers, and their one NaN
// (docs/adr/0151, D2).
pub mod float;
// The exact sum of floating numbers, rounded once (docs/adr/0151, D1): what a
// view's floating `sum` is, in its reference evaluator and in its runtime. Its
// accumulator grows with the range of its terms, so it is the heap's.
#[cfg(feature = "alloc")]
pub mod exact_sum;
// The order a table walks its filled slots in, the order of insertion or the
// ascending order of a key, as an intrusive doubly linked list over the slot
// numbers: the order a bounded collection walks and, under oldest-wins, evicts
// by (docs/adr/0154, item 7 of its amendment).
pub mod map;
pub mod slot_order;
// The count of the steps a map's operations take, in a build that measures
// them (feature `count-steps`, docs/adr/0169, R4).
pub mod steps;
// A run its host lends cut into stripes of one length, and a map whose values
// lie in one (docs/adr/0206, D4).
pub mod stripes;
// The one generational index of SCE: the name a slot of a map a host lends,
// of a buffer pool, of a link table or of a door's table crosses an interface
// by (docs/adr/0154, D2, and docs/adr/0111, D4, as amended 2026-12-05).
pub mod slot_index;
// A frame held in the slot of a pool that lends it: the hold of a lent slot as
// a value, and a byte string and a text of the frame that each hold the slot
// they lie in (docs/adr/0111, D4, as amended 2026-12-09).
pub mod frame;
// The stated layouts of the storages of a list, a byte string and a text, and
// the operations that write them, generic over nothing but the element's
// layout (docs/adr/0180, D2).
pub mod raw;

/// A decimal of declared precision and scale and its arithmetic
/// (docs/adr/0162, D12): `Decimal32<P, S>`, `Decimal64<P, S>` and
/// `Decimal128<P, S>`, the operations on them, and the exact arithmetic over
/// coefficients they call, proved by Verus. A generated unit names a decimal
/// by this path.
pub use sce_decimal as decimal;

pub use frame::{FrameBytes, FrameHold, FramePool, FrameText};
pub use map::{
    BoundedMap, BoundedSet, FieldAtoms, FromSeed, Inline, KeyAtom, LendRefused, Lent, LentCell,
    LentIndexed, LentIndexedSlot, LentSlot, Linear, MapCursor, MapFound, MapKey, MapOrder, MapSeed,
    MapSeeds, MapSlot, MapStorage, PutOrder, PutOutcome, RecordAtoms, RemoveOutcome, SearchedByKey,
    Sorted, SortedBase,
};
/// A collection's storage on the heap ([`map::Heap`]), beside [`Inline`] in one
/// build; and the storage of a table a store keeps by its rows ([`map::Rows`]).
#[cfg(feature = "alloc")]
pub use map::{Heap, Row, Rows, RowsRefused};
pub use slot_index::SlotIndex;
pub use slot_order::SlotOrder;
pub use stripes::{StripedIter, StripedMap, Stripes, StripesRefused};

pub use list_storage::Drain;
use list_storage::ElementStore;

/// Returned by `from_slice` / `push` / `extend_from_slice` when a copy would
/// exceed the bound `N` of its type, on every storage. Downstream runtimes map it
/// into their own error enum (e.g. the codec runtime's
/// `CodecError::TooManyElements`) via a `From` impl, so a generated
/// `try_into_owned` keeps threading one `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityExceeded;

/// Where a list, a byte string and a text keep their elements
/// (docs/adr/0086, section 16.3), a parameter of their type: [`Inline`], the
/// bound reserved in the value, or `Heap`, grown as the value fills and never
/// past its bound. The markers are the map's ([`MapStorage`]), so one marker names
/// the storage of every collection a machine holds. Sealed: the bound is held
/// by the collections' own constructors, written once over what the two
/// storages give them, and no other storage can break what they rely on.
///
/// Each storage states its layout (docs/adr/0180, D2), the [`raw`] module's,
/// so a reader that knows a list's element only by its `Layout` writes the
/// list through that module's functions, which keep the list's invariants as
/// the typed list does.
///
/// A marker is a plain value, `Copy`, `Debug` and compared by equality, so a
/// record or a union generic over its storage derives `Clone`, `Debug` and
/// `PartialEq` for every storage, the bound each derive puts on the parameter
/// being one every storage meets.
pub trait ListStorage:
    list_storage::Sealed + Sized + Copy + core::fmt::Debug + PartialEq + Eq
{
    /// The elements of a list of at most `N` values of `T`, and of a byte
    /// string (`T` a byte) and the bytes of a text.
    #[doc(hidden)]
    type Elements<T, const N: usize>: ElementStore<T> + IntoIterator<Item = T>;

    /// The empty list in this storage, its element and its bound taken from
    /// the place it is written into: what a generated unit that names its
    /// storage by one identifier (a machine's alias, an algorithm's type
    /// parameter) starts a list in, `<SceStorage as ListStorage>::empty_list()`,
    /// where neither the element nor the bound is spelled at the site.
    fn empty_list<T, const N: usize>() -> BoundedList<T, N, Self> {
        BoundedList::new()
    }

    /// The empty text in this storage, its bound taken from the place it is
    /// written into, as [`Self::empty_list`] starts a list: what a generated
    /// unit hands an algorithm that writes the text it returns into a
    /// destination its caller holds (docs/adr/0184, D1),
    /// `<SceStorage as ListStorage>::empty_text()`.
    fn empty_text<const N: usize>() -> SceString<N, Self> {
        SceString::new()
    }
}

/// The bound reserved in the value: the count and `N` slots, `#[repr(C)]`
/// ([`raw::inline_layout`]). The value never allocates, in every configuration
/// of the crate's features.
impl ListStorage for Inline {
    type Elements<T, const N: usize> = list_storage::InlineElements<T, N>;
}

/// Grown as the value fills, never past its bound, so a collection of a large
/// bound pays for what it holds: what an application processor's declared
/// large bound costs (docs/adr/0086, section 16.1, item 4). The pointer, the
/// count and the count of slots, `#[repr(C)]` ([`raw::HEAP_LAYOUT`]).
#[cfg(feature = "alloc")]
impl ListStorage for Heap {
    type Elements<T, const N: usize> = list_storage::HeapElements<T>;
}

/// What [`ListStorage`] is built from, out of reach outside this crate: the
/// two storages, in the layouts the [`raw`] module states, and the operations
/// a list makes on its storage once its bound has admitted them. Each storage
/// writes one element through the [`raw`] module's functions, the ones a
/// reader that knows the element only by its layout writes through; a run of
/// elements copied from a slice is written into the slots the layout states,
/// and counted as the count word the layout states.
mod list_storage {
    use core::alloc::Layout;
    use core::marker::PhantomData;
    #[cfg(feature = "alloc")]
    use core::mem::ManuallyDrop;
    use core::mem::MaybeUninit;
    use core::ptr::NonNull;

    use super::{raw, CapacityExceeded};

    /// Implemented by [`super::Inline`] and, with an allocator, `Heap` alone.
    pub trait Sealed {}

    impl Sealed for super::Inline {}
    #[cfg(feature = "alloc")]
    impl Sealed for super::Heap {}

    /// The elements of a list, in order. Every operation is one the list's
    /// bound has already admitted; a storage that holds the bound itself
    /// refuses past it as well.
    pub trait ElementStore<T>: Sized {
        /// No element.
        fn empty() -> Self;
        /// Write the storage that holds no element at `dst`, whatever was
        /// there, through its own address, so no value of it is held anywhere
        /// else, in a debug build as in an optimized one: what a list is
        /// written empty with where it lives (docs/adr/0175, D2).
        ///
        /// # Safety
        ///
        /// `dst` is valid for writes of the storage and aligned for it, and
        /// holds nothing that needs a drop.
        unsafe fn write_empty(dst: *mut Self);
        /// The elements, in order.
        fn held(&self) -> &[T];
        /// The elements, in order, each to change in place.
        fn held_mut(&mut self) -> &mut [T];
        /// How many elements the storage has slots for, held or not.
        fn room(&self) -> usize;
        /// Append `value`, refused where the storage holds no more, or where it
        /// holds `bound`.
        fn push_within(&mut self, value: T, bound: usize) -> Result<(), CapacityExceeded>;
        /// Hold the first `len` elements and drop the rest, each once, the
        /// storage kept; nothing where it holds no more than `len`.
        fn truncate_to(&mut self, len: usize);
        /// Hold no element, the storage kept.
        fn clear_all(&mut self) {
            self.truncate_to(0);
        }
        /// Take out the element at `at`, each element after it moved down one
        /// slot; `None`, the storage as it was, where `at` is not below the
        /// count.
        fn remove_at(&mut self, at: usize) -> Option<T>;
        /// Count no element from here on and lend the ones the storage held,
        /// in order: each stays in its slot, which the storage counts no more,
        /// until whoever holds the slice reads it out or drops it. One it does
        /// neither with is leaked, never dropped twice, and an append after
        /// writes over its slot. What a drain and a walk by value start with.
        fn uncount_all(&mut self) -> &mut [T];
        /// The elements taken out, in order, through a borrow of the storage,
        /// which counts none of them from the start ([`Drain`]).
        fn drain(&mut self) -> Drain<'_, T> {
            Drain::over(self.uncount_all())
        }
        /// Room for `additional` more elements, never past `bound`, exactly.
        fn reserve_within(&mut self, additional: usize, bound: usize);
        /// Room for `additional` more elements before an append the bound has
        /// admitted, grown to twice the room held where that is more, never
        /// past `bound`.
        fn grow_for(&mut self, additional: usize, bound: usize);
        /// Append a clone of each of `items`, which the caller has judged to
        /// fit `bound`, growing the storage for them first: every element or
        /// none where the slots cannot be had. An element that owns nothing is
        /// cloned in one pass with the count written once, so a run of bytes is
        /// one copy of memory, however long it is.
        fn append_cloned(&mut self, items: &[T], bound: usize) -> Result<(), CapacityExceeded>
        where
            T: Clone;
        /// A copy of each element, in a storage of its own.
        fn duplicate(&self) -> Self
        where
            T: Clone;
    }

    /// Clone each of `items` into the slot of `spare` at its place, the two of
    /// one length, and count them in `len`.
    ///
    /// An element with no drop is counted once, after the last is written: a
    /// clone that unwound would leave written slots uncounted, and an
    /// uncounted element that owns nothing is not lost. One with a drop is
    /// counted as it is written, so a clone that unwinds leaves each element
    /// already cloned owned by the storage and dropped once. The loop of an
    /// element with no drop holds no write but the element's, so a run of
    /// `Copy` elements is copied as one block of memory.
    fn clone_into_spare<T: Clone>(spare: &mut [MaybeUninit<T>], items: &[T], len: &mut usize) {
        if core::mem::needs_drop::<T>() {
            for (slot, item) in spare.iter_mut().zip(items) {
                slot.write(item.clone());
                *len += 1;
            }
        } else {
            for (slot, item) in spare.iter_mut().zip(items) {
                slot.write(item.clone());
            }
            *len += spare.len();
        }
    }

    /// The storage of [`super::Inline`]: the count of elements held, then `N`
    /// slots, the first `len` of them initialised.
    #[repr(C)]
    pub struct InlineElements<T, const N: usize> {
        len: usize,
        slots: MaybeUninit<[T; N]>,
    }

    impl<T, const N: usize> InlineElements<T, N> {
        /// The layout of an element.
        const ELEMENT: Layout = Layout::new::<T>();

        /// The storage is the layout [`raw::inline_layout`] states: named where a
        /// storage is made, so a type that broke it would not compile.
        const STATED: () = match raw::inline_layout(Self::ELEMENT, N) {
            Some(layout) => assert!(
                layout.size() == core::mem::size_of::<Self>()
                    && layout.align() == core::mem::align_of::<Self>(),
                "an inline storage is laid out as raw::inline_layout states"
            ),
            None => panic!("an inline storage is no larger than a type can be"),
        };

        /// The storage as the [`raw`] functions address it.
        fn place(&mut self) -> NonNull<u8> {
            NonNull::from(self).cast()
        }

        /// No element, as a constant: the slots a map of inline storage starts
        /// with where it is built in a constant expression
        /// (`crate::map::BoundedMap::with_seed`).
        pub const VACANT: Self = {
            let () = Self::STATED;
            Self {
                len: 0,
                slots: MaybeUninit::uninit(),
            }
        };

        /// How many elements the storage has room for.
        #[cfg(test)]
        pub fn capacity(&self) -> usize {
            N
        }
    }

    impl<T, const N: usize> ElementStore<T> for InlineElements<T, N> {
        fn room(&self) -> usize {
            N
        }

        fn empty() -> Self {
            let () = Self::STATED;
            Self {
                len: 0,
                slots: MaybeUninit::uninit(),
            }
        }

        /// The count written 0 through the storage's own address, the `N`
        /// slots left as they are: no slot is read before it is counted.
        unsafe fn write_empty(dst: *mut Self) {
            let () = Self::STATED;
            // SAFETY: the caller's contract: `dst` addresses an inline storage,
            // writable, aligned to a `usize` as the storage is
            // ([`raw::inline_layout`]), not null, and holding nothing that
            // needs a drop.
            unsafe { raw::inline_init(NonNull::new_unchecked(dst.cast::<u8>())) }
        }

        fn held(&self) -> &[T] {
            // SAFETY: the first `len` slots are initialised, and `len <= N`.
            unsafe { core::slice::from_raw_parts(self.slots.as_ptr().cast::<T>(), self.len) }
        }

        fn held_mut(&mut self) -> &mut [T] {
            // SAFETY: the first `len` slots are initialised, and `len <= N`;
            // the slice borrows the storage uniquely, and its length is the
            // count, which it cannot change.
            unsafe {
                core::slice::from_raw_parts_mut(self.slots.as_mut_ptr().cast::<T>(), self.len)
            }
        }

        fn push_within(&mut self, value: T, _bound: usize) -> Result<(), CapacityExceeded> {
            let list = self.place();
            // SAFETY: `list` is this storage, of `N` slots of `T`; the value is
            // written into the slot past the elements before it is counted.
            unsafe {
                match raw::inline_spare(list, Self::ELEMENT, N) {
                    Some(slot) => {
                        slot.cast::<T>().as_ptr().write(value);
                        raw::inline_commit(list);
                        Ok(())
                    }
                    None => Err(CapacityExceeded),
                }
            }
        }

        fn truncate_to(&mut self, len: usize) {
            let held = self.len;
            if len >= held {
                return;
            }
            self.len = len;
            // SAFETY: the slots from `len` to `held` were initialised and are
            // counted no more, so each is dropped once.
            unsafe {
                core::ptr::drop_in_place(core::ptr::slice_from_raw_parts_mut(
                    self.slots.as_mut_ptr().cast::<T>().add(len),
                    held - len,
                ));
            }
        }

        fn remove_at(&mut self, at: usize) -> Option<T> {
            let len = self.len;
            if at >= len {
                return None;
            }
            // SAFETY: `at` is below the count, so its slot holds an element,
            // read out once; the `len - at - 1` elements after it move down one
            // slot, inside the `len` held; the count drops by one before the
            // element is handed back, so the slot left at the end is counted
            // no more and no element is held twice.
            unsafe {
                let slot = self.slots.as_mut_ptr().cast::<T>().add(at);
                let taken = slot.read();
                core::ptr::copy(slot.add(1), slot, len - at - 1);
                self.len = len - 1;
                Some(taken)
            }
        }

        fn uncount_all(&mut self) -> &mut [T] {
            let held = core::mem::replace(&mut self.len, 0);
            // SAFETY: the first `held` slots are initialised, and `held <= N`;
            // the slice borrows the storage uniquely, so no slot is written
            // while it lives.
            unsafe { core::slice::from_raw_parts_mut(self.slots.as_mut_ptr().cast::<T>(), held) }
        }

        // The `N` slots are in the value from the start.
        fn reserve_within(&mut self, _additional: usize, _bound: usize) {}
        fn grow_for(&mut self, _additional: usize, _bound: usize) {}

        fn append_cloned(&mut self, items: &[T], _bound: usize) -> Result<(), CapacityExceeded>
        where
            T: Clone,
        {
            let len = self.len;
            if items.len() > N - len {
                return Err(CapacityExceeded);
            }
            // SAFETY: the `items.len()` slots from `len` are within the `N` of
            // the storage and hold no element; the slice borrows them alone, so
            // the count, which lies outside them, is still written beside it.
            let spare = unsafe {
                core::slice::from_raw_parts_mut(
                    self.slots.as_mut_ptr().cast::<MaybeUninit<T>>().add(len),
                    items.len(),
                )
            };
            clone_into_spare(spare, items, &mut self.len);
            Ok(())
        }

        fn duplicate(&self) -> Self
        where
            T: Clone,
        {
            let mut copy = Self::empty();
            // At most `N` elements, so the append is not refused.
            let _ = copy.append_cloned(self.held(), N);
            copy
        }
    }

    impl<T, const N: usize> Drop for InlineElements<T, N> {
        fn drop(&mut self) {
            self.clear_all();
        }
    }

    /// Which elements of a run of slots are still to be taken out: the slots
    /// from `next` up to `end`, the ones before and after them taken. The
    /// storage of the run counts none of them from the start, so it drops none;
    /// an element taken out is its taker's, and the ones left are dropped here,
    /// each once ([`Self::drop_rest`]). The one body every list's drain and an
    /// inline list's walk by value move their elements by.
    ///
    /// It holds positions and not the run's address, which its holder hands it
    /// at each step: a walk by value carries its slots with it, and a pointer
    /// into them would point at where the walk stood before a move. Each access
    /// adds a position to that address; none is an index of a slice, so a step
    /// and the drop hold no bounds check, and the count of what is left is a
    /// subtraction that cannot fail ([`Self::left`]), so no build of them holds
    /// a panic.
    struct Untaken {
        /// The first element not taken.
        next: usize,
        /// One past the last element not taken.
        end: usize,
    }

    impl Untaken {
        /// The first `len` slots, none of them taken.
        fn first(len: usize) -> Self {
            Self { next: 0, end: len }
        }

        /// How many elements are not taken. `next` never passes `end`: each
        /// step moves one of them only where `next` is below `end`. So this
        /// is `end - next`, written as a subtraction that cannot overflow,
        /// since the compiler does not see that across calls and a build that
        /// checks overflow would hold a panic here otherwise.
        fn left(&self) -> usize {
            self.end.saturating_sub(self.next)
        }

        /// The first element not taken, moved out of its slot.
        ///
        /// # Safety
        ///
        /// `slots` addresses the run, whose slots from `next` to `end` hold
        /// the elements not taken.
        unsafe fn take_first<T>(&mut self, slots: *mut T) -> Option<T> {
            if self.next >= self.end {
                return None;
            }
            let at = self.next;
            self.next += 1;
            // SAFETY: the slot is below `end` and was not taken before; it is
            // counted taken, so it is not read again.
            Some(unsafe { slots.add(at).read() })
        }

        /// The last element not taken, moved out of its slot.
        ///
        /// # Safety
        ///
        /// As [`Self::take_first`].
        unsafe fn take_last<T>(&mut self, slots: *mut T) -> Option<T> {
            if self.next >= self.end {
                return None;
            }
            self.end -= 1;
            // SAFETY: the slot is at or past `next` and was not taken before;
            // it is counted taken, so it is not read again.
            Some(unsafe { slots.add(self.end).read() })
        }

        /// Drop each element not taken, once; none is left after.
        ///
        /// # Safety
        ///
        /// As [`Self::take_first`].
        unsafe fn drop_rest<T>(&mut self, slots: *mut T) {
            let (from, left) = (self.next, self.left());
            self.next = self.end;
            // SAFETY: the `left` slots from `from` hold the elements not
            // taken, each dropped here once; they are counted taken before the
            // drop, so a drop that unwinds leaves none of them to drop again.
            unsafe {
                core::ptr::drop_in_place(core::ptr::slice_from_raw_parts_mut(
                    slots.add(from),
                    left,
                ));
            }
        }
    }

    /// The elements of a list taken out in order through a borrow of it, as
    /// `Vec::drain(..)` takes them ([`super::BoundedList::drain`]): the list
    /// counts none of them from the moment the drain is made, and keeps its
    /// storage.
    ///
    /// The list is walked where it stands, so nothing of it is moved but one
    /// element at a time, where a walk by value of a list held in the value
    /// carries the whole of its slots. Because the list counts none of its
    /// elements while the drain lives, a drain leaked (`core::mem::forget`)
    /// leaves the list empty and the elements it did not hand out leaked, never
    /// dropped twice; a drain dropped before its end drops each of them once.
    pub struct Drain<'a, T> {
        /// The first slot of the run the list held.
        slots: NonNull<T>,
        untaken: Untaken,
        /// The list, borrowed uniquely for as long as the drain lives.
        lent: PhantomData<&'a mut [T]>,
    }

    // SAFETY: the drain holds the elements it has not handed out and a unique
    // borrow of their slots, as a `&mut [T]` does.
    unsafe impl<T: Send> Send for Drain<'_, T> {}
    // SAFETY: a shared drain lends nothing of its elements.
    unsafe impl<T: Sync> Sync for Drain<'_, T> {}

    impl<'a, T> Drain<'a, T> {
        /// The elements of `held`, which their storage counts no more
        /// ([`ElementStore::uncount_all`]).
        fn over(held: &'a mut [T]) -> Self {
            let len = held.len();
            Self {
                slots: NonNull::from(held).cast::<T>(),
                untaken: Untaken::first(len),
                lent: PhantomData,
            }
        }
    }

    impl<T> Iterator for Drain<'_, T> {
        type Item = T;

        fn next(&mut self) -> Option<T> {
            // SAFETY: `slots` addresses the run the list held, borrowed for as
            // long as the drain lives, whose slots from `next` to `end` hold
            // the elements not taken.
            unsafe { self.untaken.take_first(self.slots.as_ptr()) }
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            let left = self.untaken.left();
            (left, Some(left))
        }
    }

    impl<T> DoubleEndedIterator for Drain<'_, T> {
        fn next_back(&mut self) -> Option<T> {
            // SAFETY: as `next`'s.
            unsafe { self.untaken.take_last(self.slots.as_ptr()) }
        }
    }

    impl<T> ExactSizeIterator for Drain<'_, T> {}

    impl<T> core::iter::FusedIterator for Drain<'_, T> {}

    impl<T> Drop for Drain<'_, T> {
        fn drop(&mut self) {
            // SAFETY: as `next`'s.
            unsafe { self.untaken.drop_rest(self.slots.as_ptr()) }
        }
    }

    /// The elements of an inline storage, taken by value, in order: the
    /// storage, moved in once and counting none of its elements from then on,
    /// and the positions of the ones not taken, which a drain takes its
    /// elements by too (`Untaken`).
    pub struct InlineIntoIter<T, const N: usize> {
        /// The slots. Their count is 0, so they drop nothing themselves.
        held: InlineElements<T, N>,
        untaken: Untaken,
    }

    impl<T, const N: usize> InlineIntoIter<T, N> {
        /// The first slot, where the walk stands now.
        fn slots(&mut self) -> *mut T {
            self.held.slots.as_mut_ptr().cast::<T>()
        }
    }

    impl<T, const N: usize> IntoIterator for InlineElements<T, N> {
        type Item = T;
        type IntoIter = InlineIntoIter<T, N>;

        /// The storage moves into the walk once, its elements counted no more
        /// as a drain starts, so no copy of its slots is made beside it.
        fn into_iter(mut self) -> Self::IntoIter {
            let len = self.uncount_all().len();
            InlineIntoIter {
                held: self,
                untaken: Untaken::first(len),
            }
        }
    }

    impl<T, const N: usize> Iterator for InlineIntoIter<T, N> {
        type Item = T;

        fn next(&mut self) -> Option<T> {
            let slots = self.slots();
            // SAFETY: `slots` addresses the storage the walk holds, whose slots
            // from `next` to `end` hold the elements not taken.
            unsafe { self.untaken.take_first(slots) }
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            let left = self.untaken.left();
            (left, Some(left))
        }
    }

    impl<T, const N: usize> DoubleEndedIterator for InlineIntoIter<T, N> {
        fn next_back(&mut self) -> Option<T> {
            let slots = self.slots();
            // SAFETY: as `next`'s.
            unsafe { self.untaken.take_last(slots) }
        }
    }

    impl<T, const N: usize> ExactSizeIterator for InlineIntoIter<T, N> {}

    impl<T, const N: usize> Drop for InlineIntoIter<T, N> {
        fn drop(&mut self) {
            let slots = self.slots();
            // SAFETY: as `next`'s.
            unsafe { self.untaken.drop_rest(slots) }
        }
    }

    /// The storage of [`super::Heap`]: the pointer to the slots, the count of
    /// elements held and the count of slots, the allocation a `Vec` of the
    /// same elements would hold.
    #[cfg(feature = "alloc")]
    #[repr(C)]
    pub struct HeapElements<T> {
        ptr: NonNull<T>,
        len: usize,
        cap: usize,
        owns: PhantomData<T>,
    }

    // SAFETY: the storage owns its elements, as a `Vec` does.
    #[cfg(feature = "alloc")]
    unsafe impl<T: Send> Send for HeapElements<T> {}
    // SAFETY: a shared storage lends its elements shared, as a `Vec` does.
    #[cfg(feature = "alloc")]
    unsafe impl<T: Sync> Sync for HeapElements<T> {}

    #[cfg(feature = "alloc")]
    impl<T> HeapElements<T> {
        /// The layout of an element.
        const ELEMENT: Layout = Layout::new::<T>();

        /// The storage is the layout [`raw::HEAP_LAYOUT`] states.
        const STATED: () = assert!(
            raw::HEAP_LAYOUT.size() == core::mem::size_of::<Self>()
                && raw::HEAP_LAYOUT.align() == core::mem::align_of::<Self>(),
            "a heap storage is laid out as raw::HEAP_LAYOUT states"
        );

        /// The storage as the [`raw`] functions address it.
        fn place(&mut self) -> NonNull<u8> {
            NonNull::from(self).cast()
        }

        /// How many slots the storage has allocated.
        #[cfg(test)]
        pub fn capacity(&self) -> usize {
            self.cap
        }

        /// The elements of `items`, its allocation taken as it is.
        pub fn from_vec(items: alloc::vec::Vec<T>) -> Self {
            let () = Self::STATED;
            let mut items = ManuallyDrop::new(items);
            Self {
                // SAFETY: a `Vec`'s pointer is never null.
                ptr: unsafe { NonNull::new_unchecked(items.as_mut_ptr()) },
                len: items.len(),
                cap: items.capacity(),
                owns: PhantomData,
            }
        }

        /// The elements, as a `Vec` that takes the allocation as it is.
        pub fn into_vec(self) -> alloc::vec::Vec<T> {
            let held = ManuallyDrop::new(self);
            // SAFETY: the allocation is the global allocator's, of `cap` slots
            // of `T` at its alignment, the first `len` initialised: what a
            // `Vec` of these parts holds. The storage is not dropped.
            unsafe { alloc::vec::Vec::from_raw_parts(held.ptr.as_ptr(), held.len, held.cap) }
        }
    }

    #[cfg(feature = "alloc")]
    impl<T> ElementStore<T> for HeapElements<T> {
        fn room(&self) -> usize {
            self.cap
        }

        fn empty() -> Self {
            let () = Self::STATED;
            Self {
                ptr: NonNull::dangling(),
                len: 0,
                cap: if core::mem::size_of::<T>() == 0 {
                    usize::MAX
                } else {
                    0
                },
                owns: PhantomData,
            }
        }

        /// The three words written through the storage's own address, as
        /// [`Self::empty`] holds them: no element and no allocation.
        unsafe fn write_empty(dst: *mut Self) {
            let () = Self::STATED;
            // SAFETY: the caller's contract: `dst` addresses a heap storage,
            // writable, aligned to a `usize` as the storage is
            // ([`raw::HEAP_LAYOUT`]), not null, and holding nothing that needs
            // a drop or a release.
            unsafe { raw::heap_init(NonNull::new_unchecked(dst.cast::<u8>()), Self::ELEMENT) }
        }

        fn held(&self) -> &[T] {
            // SAFETY: the first `len` slots are initialised; with none, the
            // pointer is dangling and aligned, which an empty slice takes.
            unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
        }

        fn held_mut(&mut self) -> &mut [T] {
            // SAFETY: as `held`'s; the slice borrows the storage uniquely, and
            // its length is the count, which it cannot change.
            unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
        }

        fn push_within(&mut self, value: T, bound: usize) -> Result<(), CapacityExceeded> {
            let list = self.place();
            // SAFETY: `list` is this storage, of elements of `T`; the value is
            // written into the slot past the elements before it is counted.
            unsafe {
                match raw::heap_spare(list, Self::ELEMENT, bound) {
                    Some(slot) => {
                        slot.cast::<T>().as_ptr().write(value);
                        raw::heap_commit(list);
                        Ok(())
                    }
                    None => Err(CapacityExceeded),
                }
            }
        }

        fn truncate_to(&mut self, len: usize) {
            let held = self.len;
            if len >= held {
                return;
            }
            self.len = len;
            // SAFETY: the slots from `len` to `held` were initialised and are
            // counted no more, so each is dropped once.
            unsafe {
                core::ptr::drop_in_place(core::ptr::slice_from_raw_parts_mut(
                    self.ptr.as_ptr().add(len),
                    held - len,
                ));
            }
        }

        fn remove_at(&mut self, at: usize) -> Option<T> {
            let len = self.len;
            if at >= len {
                return None;
            }
            // SAFETY: as the inline storage's: `at` is below the count, the
            // element there is read out once, the ones after it move down one
            // slot inside the allocation, and the count drops by one before
            // the element is handed back.
            unsafe {
                let slot = self.ptr.as_ptr().add(at);
                let taken = slot.read();
                core::ptr::copy(slot.add(1), slot, len - at - 1);
                self.len = len - 1;
                Some(taken)
            }
        }

        fn uncount_all(&mut self) -> &mut [T] {
            let held = core::mem::replace(&mut self.len, 0);
            // SAFETY: as `held_mut`'s, over the `held` elements the storage
            // counted; the slice borrows the storage uniquely, so no slot is
            // written while it lives.
            unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), held) }
        }

        fn reserve_within(&mut self, additional: usize, bound: usize) {
            let list = self.place();
            // A reservation past what an allocation can be reserves nothing; the
            // append after it is refused.
            // SAFETY: `list` is this storage, of elements of `T`.
            let _ = unsafe { raw::heap_reserve(list, Self::ELEMENT, additional, bound) };
        }

        fn grow_for(&mut self, additional: usize, bound: usize) {
            let list = self.place();
            // As a reservation: the append after a refused growth is refused.
            // SAFETY: `list` is this storage, of elements of `T`.
            let _ = unsafe { raw::heap_grow(list, Self::ELEMENT, additional, bound) };
        }

        fn append_cloned(&mut self, items: &[T], bound: usize) -> Result<(), CapacityExceeded>
        where
            T: Clone,
        {
            self.grow_for(items.len(), bound);
            // A growth refused, or cut at the bound, leaves too few slots.
            if items.len() > self.cap - self.len {
                return Err(CapacityExceeded);
            }
            // SAFETY: the `items.len()` slots from `len` are within the `cap`
            // slots the allocation has and hold no element; the slice borrows
            // them alone, so the count, which lies outside the allocation, is
            // still written beside it. With no element of a size the pointer is
            // dangling and aligned, which a slice of them takes.
            let spare = unsafe {
                core::slice::from_raw_parts_mut(
                    self.ptr.as_ptr().add(self.len).cast::<MaybeUninit<T>>(),
                    items.len(),
                )
            };
            clone_into_spare(spare, items, &mut self.len);
            Ok(())
        }

        /// The allocation a `Vec` of the same elements makes, exactly their
        /// count: a run of `Copy` elements is copied as one block of memory by
        /// the standard library, and an allocator that fails is
        /// `handle_alloc_error`, as a growth of this storage is.
        fn duplicate(&self) -> Self
        where
            T: Clone,
        {
            Self::from_vec(self.held().to_vec())
        }
    }

    #[cfg(feature = "alloc")]
    impl<T> Drop for HeapElements<T> {
        fn drop(&mut self) {
            self.clear_all();
            let list = self.place();
            // SAFETY: `list` is this storage, whose elements were dropped above.
            unsafe { raw::heap_release(list, Self::ELEMENT) };
        }
    }

    /// The standard library's walk of a `Vec` by value: a range of pointers
    /// into the allocation, which does not move with the iterator, and whose
    /// drop drops what is left with no index.
    #[cfg(feature = "alloc")]
    impl<T> IntoIterator for HeapElements<T> {
        type Item = T;
        type IntoIter = alloc::vec::IntoIter<T>;

        fn into_iter(self) -> Self::IntoIter {
            self.into_vec().into_iter()
        }
    }
}

/// The compile-time judgement that a value of at most `FROM` (bytes of a text
/// or a byte string, elements of a list) fits a place of `TO`: naming
/// `Fits::<FROM, TO>::OK` makes a copy that could overflow a build error where
/// it is written, which is what lets [`SceString::widened`],
/// [`BoundedList::widened`], [`sce_text!`] and [`sce_bytes!`] be total
/// functions. A generated machine copies a value into a place of a larger bound
/// only through one of them, so a copy its build did not prove to fit does not
/// compile (docs/adr/0086, section 7.4). Nothing is ever cut to fit.
#[doc(hidden)]
pub struct Fits<const FROM: usize, const TO: usize>;

impl<const FROM: usize, const TO: usize> Fits<FROM, TO> {
    #[doc(hidden)]
    pub const OK: () = assert!(
        FROM <= TO,
        "a value is copied into a place whose bound is smaller than the one it was held in"
    );
}

// ── lists and byte strings ──────────────────────────────────────────────────

/// A list of at most `N` elements of any `T`, kept in the storage `S`, `N` a
/// hard bound on every storage (docs/adr/0086, sections 5.4, 7.4 and 16.3): the
/// value of a `list<T>[N]` that a host builds and hands to a typed send, the
/// place a Rust machine holds a list in, a variable, a record's field and a
/// payload's alike, and an algorithm's list local, return and destination.
///
/// Every constructor and every append refuses more than `N` elements, so a value
/// that exists is one of its type, and a copy into a place of a larger bound is
/// a conversion that cannot fail ([`Self::widened`]), whatever the storages of
/// the two. A nested type is the composition,
/// `BoundedList<BoundedList<SceString<8, S>, 4, S>, 3, S>`, each level holding
/// its own bound.
#[repr(transparent)]
pub struct BoundedList<T, const N: usize, S: ListStorage>(S::Elements<T, N>);

/// A byte string of at most `N` bytes, kept in the storage `S`, `N` a hard bound
/// on every storage (docs/adr/0086, section 7.4): the one type of a
/// `bytes[N]`, a [`BoundedList`] of `u8`, so a byte string grows, bounds, widens
/// and reports [`CapacityExceeded`] as every list does.
pub type SceBytes<const N: usize, S> = BoundedList<u8, N, S>;

impl<T: Clone, const N: usize, S: ListStorage> Clone for BoundedList<T, N, S> {
    fn clone(&self) -> Self {
        Self(self.0.duplicate())
    }

    /// The elements of `source` written into this list where it stands
    /// (docs/adr/0175, D2): each element the two lists both hold is copied into
    /// the one it replaces by the element's own `clone_from`, the elements past
    /// `source`'s count are dropped and the rest appended. The storage is kept,
    /// and no frame holds a copy of the list or of more than one element: what a
    /// machine writes a list, a text or a record that holds one with when it
    /// takes a whole value from a place of the same type.
    fn clone_from(&mut self, source: &Self) {
        let items = source.as_slice();
        self.0.truncate_to(items.len());
        let kept = self.as_slice().len();
        // Each element both hold by its own `clone_from`, and a run of `Copy`
        // ones as one block of memory.
        self.as_mut_slice().clone_from_slice(&items[..kept]);
        // `source` holds at most `N` elements, so the append is not refused.
        let _ = self.0.append_cloned(&items[kept..], N);
    }
}

/// Formatted as the elements are, `[1, 2]`: a machine logs a list as it logs
/// any value, and the bound and the storage are the type's, not the value's.
impl<T: core::fmt::Debug, const N: usize, S: ListStorage> core::fmt::Debug
    for BoundedList<T, N, S>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_slice(), f)
    }
}

/// Two lists are equal when they hold equal elements in one order, whatever
/// their bounds and their storages: a machine compares a byte string it holds
/// with one a payload carried, each of its own bound, and a value is the value
/// it is on every storage.
impl<T: PartialEq<U>, U, const N: usize, const M: usize, S: ListStorage, R: ListStorage>
    PartialEq<BoundedList<U, M, R>> for BoundedList<T, N, S>
{
    fn eq(&self, other: &BoundedList<U, M, R>) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq, const N: usize, S: ListStorage> Eq for BoundedList<T, N, S> {}

impl<T, const N: usize, S: ListStorage> BoundedList<T, N, S> {
    /// The bound the type declares.
    pub const CAPACITY: usize = N;

    /// How many elements the list holds before its storage grows, never more
    /// than `N`: `N` in [`Inline`] storage, whose slots are in the value, and
    /// the slots allocated so far in `Heap` storage.
    pub fn capacity(&self) -> usize {
        self.0.room().min(N)
    }

    /// The empty list.
    pub fn new() -> Self {
        Self(<S::Elements<T, N> as ElementStore<T>>::empty())
    }

    /// The empty list, [`Self::new`], written at `dst` through its own
    /// address, so no value of the list is held anywhere else, in a debug build
    /// as in an optimized one: what a machine writes a list variable and a
    /// record's list field with where the machine lives (docs/adr/0175, D2). In
    /// [`Inline`] storage the list holds its bound in itself, and a list built
    /// by value and moved is a copy of that bound on the stack.
    ///
    /// # Safety
    ///
    /// `dst` is valid for writes of the list and aligned for it, the address
    /// of a place being built taken with [`core::ptr::addr_of_mut!`]; what it
    /// held is overwritten without being dropped.
    pub unsafe fn write_empty(dst: *mut Self) {
        // SAFETY: the caller's contract; the list is `#[repr(transparent)]`
        // over its storage, whose address is its own.
        unsafe {
            <S::Elements<T, N> as ElementStore<T>>::write_empty(core::ptr::addr_of_mut!((*dst).0));
        }
    }

    /// The empty list, with room for `n` elements, at most `N`: [`Self::new`]
    /// followed by [`Self::reserve`].
    pub fn with_capacity(n: usize) -> Self {
        let mut list = Self::new();
        list.reserve(n);
        list
    }

    /// Make room for `additional` more elements in one allocation, never more
    /// than `N` minus what the list holds, so a reservation past the bound is
    /// cut to it. Exact, as `Vec::reserve_exact` is: what to call once with the
    /// longest output, which is what a generated algorithm does with its
    /// destination's bound before it writes (docs/adr/0082). In [`Inline`]
    /// storage the `N` elements are in the value already, and this does
    /// nothing.
    pub fn reserve(&mut self, additional: usize) {
        self.0.reserve_within(additional, N);
    }

    /// Append one element, refusing it once the list holds `N`; the list is then
    /// as it was.
    pub fn push(&mut self, value: T) -> Result<(), CapacityExceeded> {
        if self.as_slice().len() >= N {
            return Err(CapacityExceeded);
        }
        self.0.push_within(value, N)
    }

    /// The elements, in order.
    pub fn as_slice(&self) -> &[T] {
        self.0.held()
    }

    /// The elements, in order, each to change in place: the count is the
    /// list's, so no element is added or taken through it.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self.0.held_mut()
    }

    /// Take out the element at `index`, each element after it moved down one
    /// place; `None`, the list as it was, where it holds no element there.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        self.0.remove_at(index)
    }

    /// Take every element out, in order, through a borrow of the list, which
    /// counts none of them from the start of the walk and keeps its storage,
    /// as `Vec::drain(..)` does ([`Drain`]). The list is walked where it
    /// stands, so nothing of it is moved but one element at a time: what a list
    /// is moved into another storage or another list with, where a walk by
    /// value of a list in [`Inline`] storage carries the whole of its bound.
    /// The drain dropped before its end drops each element it did not hand
    /// out, once; leaked, it leaves the list empty and those elements leaked.
    pub fn drain(&mut self) -> Drain<'_, T> {
        self.0.drain()
    }

    /// Whether the list holds `N` elements, so an append is refused.
    pub fn is_full(&self) -> bool {
        self.as_slice().len() >= N
    }

    /// Empty the list, the storage kept: what a statechart's `<sce:clear>` does
    /// to a list variable, which then takes up to `N` elements again, and what
    /// an algorithm does first to the destination its caller lends it
    /// (docs/adr/0082).
    pub fn clear(&mut self) {
        self.0.clear_all();
    }

    /// Make the list hold `items` and nothing else, each moved in and none
    /// cloned, refused whole past `N`, the list then as it was: what a machine
    /// writes a list it owns, an adapter's answer, into its variable with, where
    /// [`Self::assign_from_slice`] would clone each element again. The storage
    /// is kept.
    pub fn assign_moved<I>(&mut self, items: I) -> Result<(), CapacityExceeded>
    where
        I: IntoIterator<Item = T>,
        I::IntoIter: ExactSizeIterator,
    {
        let items = items.into_iter();
        if items.len() > N {
            return Err(CapacityExceeded);
        }
        self.clear();
        self.reserve(items.len());
        for item in items {
            self.push(item)?;
        }
        Ok(())
    }

    /// The list of the elements `items` yields, in order, refused whole when it
    /// yields more than `N`: the elements past the bound are never taken.
    /// Room is made at once for as many as `items` says it yields at least.
    pub fn try_from_iter(items: impl IntoIterator<Item = T>) -> Result<Self, CapacityExceeded> {
        let items = items.into_iter();
        let mut list = Self::with_capacity(items.size_hint().0);
        for item in items {
            list.push(item)?;
        }
        Ok(list)
    }

    /// The list of `f` of each element of a list of at most `M` elements, in
    /// one of `N`, whatever the storage of either: the copy of a list into a
    /// place of a larger bound whose element is copied by a conversion of its
    /// own (a text into a larger bound). The fit is a build error where it
    /// does not hold ([`Fits`]), so nothing is refused.
    pub fn widened_map<U, const M: usize, R: ListStorage>(
        from: &BoundedList<U, M, R>,
        mut f: impl FnMut(&U) -> T,
    ) -> Self {
        let () = Fits::<M, N>::OK;
        let mut list = Self::with_capacity(from.len());
        for item in from {
            // At most `M <= N` elements, so no element is refused.
            if list.push(f(item)).is_err() {
                break;
            }
        }
        list
    }

    /// The list of `f` of each element, taken by value, at the same bound, in
    /// the storage `R`: what a record that holds a list of records is
    /// converted to another storage by (docs/adr/0086, section 16.3, item 3).
    /// Both hold at most `N`, so nothing is refused. The elements are taken out
    /// of the list where it stands ([`Self::drain`]), so the list is not moved
    /// again past the call.
    pub fn map_each<U, R: ListStorage>(
        mut self,
        mut f: impl FnMut(T) -> U,
    ) -> BoundedList<U, N, R> {
        let mut list = BoundedList::<U, N, R>::with_capacity(self.as_slice().len());
        for item in self.drain() {
            // At most `N` elements, so no element is refused.
            if list.push(f(item)).is_err() {
                break;
            }
        }
        list
    }

    /// The same elements, at the same bound, in the storage `R` (docs/adr/0086,
    /// section 16.3, item 3): both hold at most `N`, so the conversion cannot
    /// fail. `From` between [`Inline`] and `Heap` is this.
    pub fn into_storage<R: ListStorage>(self) -> BoundedList<T, N, R> {
        self.map_each(core::convert::identity)
    }
}

impl<T: Clone, const N: usize, S: ListStorage> BoundedList<T, N, S> {
    /// Copy `items` into a list, refused whole past `N`.
    pub fn from_slice(items: &[T]) -> Result<Self, CapacityExceeded> {
        if items.len() > N {
            return Err(CapacityExceeded);
        }
        let mut list = Self::new();
        list.0.append_cloned(items, N)?;
        Ok(list)
    }

    /// The elements of the array `items`, whose length `L` is part of its type
    /// and is judged against `N` at build time ([`Fits`]): a list of `L > N`
    /// does not compile, and one that fits is built whole, with no `Result`.
    /// What [`sce_bytes!`] builds a byte-string literal with.
    pub fn proven<const L: usize>(items: &[T; L]) -> Self {
        let () = Fits::<L, N>::OK;
        let mut list = Self::new();
        // `L <= N` elements, so the append is not refused.
        let _ = list.0.append_cloned(items, N);
        list
    }

    /// The elements of `items`, whose length the build proved is at most `L`
    /// (docs/adr/0133), `L` judged against `N` when this is compiled
    /// ([`Fits`]): what a machine passes where it hands a byte string it proved
    /// fits to a place of a larger bound, a seam's parameter among them, with no
    /// `Result`. Elements past `N` break the proof the build made, and stop the
    /// program rather than be cut, as [`SceString::within`] does.
    pub fn within<const L: usize>(items: &[T]) -> Self {
        let () = Fits::<L, N>::OK;
        match Self::from_slice(items) {
            Ok(list) => list,
            Err(CapacityExceeded) => bound_proven_at_build_was_not(),
        }
    }

    /// Append `items`, refused whole where the list would pass `N`: either every
    /// element is appended or none is. What an algorithm that writes a byte
    /// string into its caller's destination appends through (docs/adr/0082).
    /// Room for the whole slice is made before the first element is copied,
    /// so the append grows the list once rather than once per doubling, and
    /// the bytes of a byte string or a text are one copy of memory.
    pub fn extend_from_slice(&mut self, items: &[T]) -> Result<(), CapacityExceeded> {
        if self.as_slice().len() + items.len() > N {
            return Err(CapacityExceeded);
        }
        self.0.append_cloned(items, N)
    }

    /// Make the list hold the elements of `items` and nothing else, refused
    /// whole past `N`, the list then as it was. The elements are copied one at
    /// a time into the list where it stands: what a machine writes a list an
    /// algorithm gave back into its variable with (docs/adr/0175), where
    /// [`Self::from_slice`] and an assignment would hold the whole list, at
    /// its bound, in the frame of the statement that writes it.
    pub fn assign_from_slice(&mut self, items: &[T]) -> Result<(), CapacityExceeded> {
        if items.len() > N {
            return Err(CapacityExceeded);
        }
        self.clear();
        self.extend_from_slice(items)
    }

    /// The elements of a list of at most `M` elements, in one of `N`, whatever
    /// the storage of either: the copy a machine makes of a list into a place
    /// of a larger bound, which its build proved the list fits (docs/adr/0086,
    /// sections 5.1, 7.4 and 16.3). The fit is a build error where it does not
    /// hold ([`Fits`]).
    pub fn widened<const M: usize, R: ListStorage>(from: &BoundedList<T, M, R>) -> Self {
        let () = Fits::<M, N>::OK;
        let mut list = Self::new();
        // At most `M <= N` elements, so the append is not refused.
        let _ = list.0.append_cloned(from.as_slice(), N);
        list
    }
}

/// The elements, taken by value, in order: what a `<foreach>` walks, over a
/// copy of the list, so its body may change the list it walks.
impl<T, const N: usize, S: ListStorage> IntoIterator for BoundedList<T, N, S> {
    type Item = T;
    type IntoIter = <S::Elements<T, N> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(feature = "alloc")]
impl<T, const N: usize> BoundedList<T, N, Heap> {
    /// Take `items` as the list, refused whole past `N` and without copying them.
    pub fn try_from_vec(items: alloc::vec::Vec<T>) -> Result<Self, CapacityExceeded> {
        if items.len() > N {
            return Err(CapacityExceeded);
        }
        Ok(Self(list_storage::HeapElements::from_vec(items)))
    }

    /// The elements, as a `Vec`, without copying them.
    pub fn into_vec(self) -> alloc::vec::Vec<T> {
        self.0.into_vec()
    }
}

/// A list held in the value, kept on the heap at the same bound.
#[cfg(feature = "alloc")]
impl<T, const N: usize> From<BoundedList<T, N, Inline>> for BoundedList<T, N, Heap> {
    fn from(list: BoundedList<T, N, Inline>) -> Self {
        list.into_storage()
    }
}

/// A list kept on the heap, held in the value at the same bound.
#[cfg(feature = "alloc")]
impl<T, const N: usize> From<BoundedList<T, N, Heap>> for BoundedList<T, N, Inline> {
    fn from(list: BoundedList<T, N, Heap>) -> Self {
        list.into_storage()
    }
}

impl<T, const N: usize, S: ListStorage> Default for BoundedList<T, N, S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, T, const N: usize, S: ListStorage> IntoIterator for &'a BoundedList<T, N, S> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

/// `Deref<Target = [T]>` gives `len()`, iteration and slicing; the `PartialEq`
/// arms let a consumer write `assert_eq!(owned.payload, b"...")` and
/// `owned.payload == &slice` without an explicit `.as_slice()`.
impl<T, const N: usize, S: ListStorage> core::ops::Deref for BoundedList<T, N, S> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: PartialEq, const N: usize, S: ListStorage> PartialEq<&[T]> for BoundedList<T, N, S> {
    fn eq(&self, other: &&[T]) -> bool {
        self.as_slice() == *other
    }
}

impl<T: PartialEq, const N: usize, const M: usize, S: ListStorage> PartialEq<&[T; M]>
    for BoundedList<T, N, S>
{
    fn eq(&self, other: &&[T; M]) -> bool {
        self.as_slice() == other.as_slice()
    }
}

// ── texts ───────────────────────────────────────────────────────────────────

/// A text of at most `N` UTF-8 bytes, kept in the storage `S`, `N` a hard bound
/// on every storage (docs/adr/0086, sections 5.4, 7.4 and 16.3): the one type
/// of a `string[N]`, held by a machine's variables, records and payloads, a
/// schema unit's fields, an algorithm's slots, a codec's owned fields and a
/// value a host builds alike. The sibling of [`BoundedList`] for text: every
/// constructor and every append refuses past `N`, so a text that exists is one
/// of its type.
///
/// It is the byte string of its UTF-8 bytes, `#[repr(transparent)]`, so its
/// layout is that byte string's (docs/adr/0180, D2), and every append is of a
/// whole text, so the bytes it holds are UTF-8.
#[repr(transparent)]
pub struct SceString<const N: usize, S: ListStorage>(SceBytes<N, S>);

impl<const N: usize, S: ListStorage> Clone for SceString<N, S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }

    /// The bytes of `source` written into this text where it stands, its
    /// storage kept (as `BoundedList`'s `clone_from` writes a list): the text then holds
    /// `source`'s bytes whole, which are UTF-8.
    fn clone_from(&mut self, source: &Self) {
        self.0.clone_from(&source.0);
    }
}

/// Formatted as the text is, `"abc"`: a machine logs a text as it logs any
/// value.
impl<const N: usize, S: ListStorage> core::fmt::Debug for SceString<N, S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Two texts are equal when they hold the same bytes, whatever their bounds
/// and their storages: a machine compares a text it holds with one a payload
/// carried, or with a literal, each of its own bound.
impl<const N: usize, const M: usize, S: ListStorage, R: ListStorage> PartialEq<SceString<M, R>>
    for SceString<N, S>
{
    fn eq(&self, other: &SceString<M, R>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize, S: ListStorage> Eq for SceString<N, S> {}

impl<const N: usize, S: ListStorage> PartialEq<str> for SceString<N, S> {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl<const N: usize, S: ListStorage> PartialEq<SceString<N, S>> for str {
    fn eq(&self, other: &SceString<N, S>) -> bool {
        self == other.as_str()
    }
}

impl<const N: usize, S: ListStorage> PartialEq<SceString<N, S>> for &str {
    fn eq(&self, other: &SceString<N, S>) -> bool {
        *self == other.as_str()
    }
}

/// A text lent where it is held, beside one held: a walk of a map lends its
/// body each text key and value where the map holds it (docs/adr/0108, D6),
/// and the body compares it with a text of its own as it compares two texts.
impl<const N: usize, const M: usize, S: ListStorage, R: ListStorage> PartialEq<SceString<M, R>>
    for &SceString<N, S>
{
    fn eq(&self, other: &SceString<M, R>) -> bool {
        self.as_str() == other.as_str()
    }
}

/// ... and a text held beside one lent.
impl<const N: usize, const M: usize, S: ListStorage, R: ListStorage> PartialEq<&SceString<M, R>>
    for SceString<N, S>
{
    fn eq(&self, other: &&SceString<M, R>) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
impl<const N: usize, S: ListStorage> PartialEq<alloc::string::String> for SceString<N, S> {
    fn eq(&self, other: &alloc::string::String) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
impl<const N: usize, S: ListStorage> PartialEq<SceString<N, S>> for alloc::string::String {
    fn eq(&self, other: &SceString<N, S>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize, S: ListStorage> SceString<N, S> {
    /// The bound the type declares, in UTF-8 bytes.
    pub const CAPACITY: usize = N;

    /// The empty text.
    pub fn new() -> Self {
        Self(SceBytes::new())
    }

    /// Copy `text`, refused when it is more than `N` bytes; nothing is cut.
    pub fn from_text(text: &str) -> Result<Self, CapacityExceeded> {
        if text.len() > N {
            return Err(CapacityExceeded);
        }
        let mut held = Self::new();
        held.try_push_str(text)?;
        Ok(held)
    }

    /// Append `text`, refused where the whole would pass `N` bytes; the text is
    /// then as it was.
    pub fn try_push_str(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.extend_from_slice(text.as_bytes())
    }

    /// Append the UTF-8 encoding of `c`, one to four bytes, refused where the
    /// whole would pass `N` bytes; the text is then as it was. What an
    /// algorithm's append of a code point to a text buffer writes
    /// (docs/adr/0184, D3).
    pub fn try_push_char(&mut self, c: char) -> Result<(), CapacityExceeded> {
        self.try_push_str(c.encode_utf8(&mut [0u8; 4]))
    }

    /// Replace the text with `text`, refused when it is more than `N` bytes;
    /// the text is then as it was. What an algorithm that returns a text
    /// writes into the destination its caller holds (docs/adr/0184, D1).
    pub fn assign_str(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.assign_from_slice(text.as_bytes())
    }

    /// Empty the text, keeping the storage it holds.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Borrow the text.
    pub fn as_str(&self) -> &str {
        // SAFETY: every append is of a whole `&str`, so the bytes held are UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.0.as_slice()) }
    }

    /// The text of a text of at most `M` bytes, in one of `N`, whatever the
    /// storage of either. The fit is a build error where it does not hold
    /// ([`Fits`]), so the copy is whole and never refused.
    pub fn widened<const M: usize, R: ListStorage>(from: &SceString<M, R>) -> Self {
        let () = Fits::<M, N>::OK;
        Self::proven_text(from.as_str())
    }

    /// The same text, at the same bound, in the storage `R` (docs/adr/0086,
    /// section 16.3, item 3): both hold at most `N` bytes, so the conversion
    /// cannot fail. `From` between [`Inline`] and `Heap` is this.
    pub fn into_storage<R: ListStorage>(self) -> SceString<N, R> {
        SceString::widened(&self)
    }

    /// The text of an expression whose length the build proved is at most `L`
    /// bytes (docs/adr/0133), `L` judged against `N` when this is compiled
    /// ([`Fits`]): what a machine writes where it stores a text it proved fits
    /// its place, with no `Result` and so no failure to receive. A text past
    /// `N` breaks the proof the build made, and stops the program rather than
    /// be cut or dropped, as a broken proof does in every runtime that prints
    /// one.
    pub fn within<const L: usize>(text: &str) -> Self {
        let () = Fits::<L, N>::OK;
        let mut held = Self::new();
        match held.try_push_str(text) {
            Ok(()) => held,
            Err(CapacityExceeded) => bound_proven_at_build_was_not(),
        }
    }

    /// Replace the text with `text`, which the build proved is at most `L`
    /// bytes, `L` no more than `N`: the store [`within`](Self::within) makes
    /// of a new text, made where the text stands, so no text of the bound is
    /// built beside it and moved in (docs/adr/0175, amendment of 2026-12-09).
    /// What a machine writes a proven text into its variable with. A text past
    /// `N` breaks the proof and stops the program, as `within` does: the text
    /// is never cut.
    pub fn assign_within<const L: usize>(&mut self, text: &str) {
        let () = Fits::<L, N>::OK;
        if self.assign_str(text).is_err() {
            bound_proven_at_build_was_not()
        }
    }

    /// The text `write` writes of `text` into an empty text, under a bound of `N`
    /// bytes the build proved the writing keeps to (docs/adr/0188, D4): what a
    /// machine stores where it writes a normal form of a text, `write` the
    /// normaliser, into a place whose bound is the text's times the form's
    /// growth. A write past `N` breaks that proof and stops the program, as
    /// [`within`](Self::within) does: the text is never cut.
    pub fn written(text: &str, write: impl FnOnce(&str, &mut Self) -> core::fmt::Result) -> Self {
        let mut held = Self::new();
        match write(text, &mut held) {
            Ok(()) => held,
            Err(core::fmt::Error) => bound_proven_at_build_was_not(),
        }
    }

    /// The text of the literal `text`, whose length `L` [`sce_text!`] reads at
    /// build time and judges against `N` ([`Fits`]): a literal past the bound
    /// does not compile. The one way a literal is built with no `Result`; the
    /// macro is its caller, which hands it `text` and `L = text.len()`.
    #[doc(hidden)]
    pub fn proven<const L: usize>(text: &str) -> Self {
        let () = Fits::<L, N>::OK;
        Self::proven_text(text)
    }

    /// `text`, whose length a caller proved at build time is at most `N`
    /// bytes, so the append is never refused.
    fn proven_text(text: &str) -> Self {
        let mut held = Self::new();
        match held.try_push_str(text) {
            Ok(()) | Err(CapacityExceeded) => held,
        }
    }
}

/// A text held in the value, kept on the heap at the same bound.
#[cfg(feature = "alloc")]
impl<const N: usize> From<SceString<N, Inline>> for SceString<N, Heap> {
    fn from(text: SceString<N, Inline>) -> Self {
        text.into_storage()
    }
}

/// A text kept on the heap, held in the value at the same bound.
#[cfg(feature = "alloc")]
impl<const N: usize> From<SceString<N, Heap>> for SceString<N, Inline> {
    fn from(text: SceString<N, Heap>) -> Self {
        text.into_storage()
    }
}

/// The panic of [`SceString::within`] and [`BoundedList::within`], out of line
/// and cold, so that each store inlines a test and a call that takes no
/// argument.
#[cold]
#[inline(never)]
fn bound_proven_at_build_was_not() -> ! {
    panic!("a value SCE proved within its place's bound at build time was not (docs/adr/0133)")
}

impl<const N: usize, S: ListStorage> Default for SceString<N, S> {
    fn default() -> Self {
        Self::new()
    }
}

/// The UTF-8 bytes of the text: what a test of a text against a regular language reads
/// (docs/adr/0149, D1), as it reads a `&str` or a `String`.
impl<const N: usize, S: ListStorage> AsRef<[u8]> for SceString<N, S> {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}

/// A text parsed from its own spelling, refused past `N` bytes as
/// [`SceString::from_text`] refuses it: what a host-run request's text field is
/// read back as, through the one `parse` every field of the request takes.
impl<const N: usize, S: ListStorage> core::str::FromStr for SceString<N, S> {
    type Err = CapacityExceeded;

    fn from_str(text: &str) -> Result<Self, CapacityExceeded> {
        Self::from_text(text)
    }
}

/// `Deref<Target = str>` gives the whole `&str` surface; the `PartialEq<&str>`
/// arm lets a consumer write `assert_eq!(owned.locator, "abc")` without an
/// explicit `.as_str()`.
impl<const N: usize, S: ListStorage> core::ops::Deref for SceString<N, S> {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize, S: ListStorage> PartialEq<&str> for SceString<N, S> {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

/// The text itself, so a text is formatted (and concatenated by `format!`) as
/// the `&str` it holds.
impl<const N: usize, S: ListStorage> core::fmt::Display for SceString<N, S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A text is a sink of text: each write appends, and one that would pass `N`
/// bytes is refused whole with `core::fmt::Error`, the text then as it was before
/// it. What a writer of a normal form writes into (docs/adr/0188, D4).
impl<const N: usize, S: ListStorage> core::fmt::Write for SceString<N, S> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        self.try_push_str(text)
            .map_err(|CapacityExceeded| core::fmt::Error)
    }
}

/// A text ([`SceString`]) written as a literal, in a buffer of `$n` bytes kept in
/// the storage `$storage`. The literal's length against `$n` is judged at build
/// time, so a literal that does not fit is a compile error where it is written
/// and the value needs no `Result`.
#[macro_export]
macro_rules! sce_text {
    ($n:expr, $storage:ty, $lit:literal) => {{
        const _: () = $crate::Fits::<{ $lit.len() }, { $n }>::OK;
        $crate::SceString::<{ $n }, $storage>::proven::<{ $lit.len() }>($lit)
    }};
}

/// A byte string ([`SceBytes`]) written as a byte-string literal, in a buffer
/// of `$n` bytes kept in the storage `$storage`: the literal's length is part of
/// its type (`&[u8; L]`) and is judged against `$n` at build time, so a literal
/// that does not fit is a compile error where it is written and the value needs
/// no `Result`.
#[macro_export]
macro_rules! sce_bytes {
    ($n:expr, $storage:ty, $lit:literal) => {{
        const _: () = $crate::Fits::<{ $lit.len() }, { $n }>::OK;
        $crate::SceBytes::<{ $n }, $storage>::proven($lit)
    }};
}

// ── destinations ────────────────────────────────────────────────────────────

/// The part of a list one value is written into (docs/adr/0210, D8): the
/// elements of a [`BoundedList`] from a base on, up to a limit that is never
/// past the list's bound. An algorithm that returns a byte string builds it
/// here, so the value is written once, where its caller keeps it, and no
/// frame holds a copy of it at its bound.
///
/// [`BoundedList::destination`] is the whole list, as it stands: what the
/// list held is the value until the writer empties it ([`Self::clear`]).
/// [`BoundedList::tail`] is the room past what the list holds, cut to the
/// bound of the value written there, so what the list held stays and the
/// value follows it; a destination hands on the room it has left the same way
/// ([`Self::tail`]).
///
/// It appends, empties and reads as the list does, of the value alone: an
/// append past the limit is refused whole with [`CapacityExceeded`], whether
/// the limit is the value's bound or the list's, and the elements before the
/// base are never read, written or dropped through it. It holds the list by a
/// unique borrow, in every storage, and allocates only where the list itself
/// would.
pub struct Destination<'a, T, const N: usize, S: ListStorage> {
    /// The list the value is written into.
    list: &'a mut BoundedList<T, N, S>,
    /// How many elements of the list come before the value; at most what the
    /// list holds.
    base: usize,
    /// How many elements the list holds at most once the value is written; at
    /// least `base` and at most `N`.
    limit: usize,
}

impl<T, const N: usize, S: ListStorage> BoundedList<T, N, S> {
    /// The whole list as the destination of one value (docs/adr/0210, D8):
    /// what a function that takes its caller's list hands the one that writes
    /// the value. Nothing is emptied here; the writer empties the list where
    /// it starts the value.
    pub fn destination(&mut self) -> Destination<'_, T, N, S> {
        Destination {
            list: self,
            base: 0,
            limit: N,
        }
    }

    /// The room past what the list holds as the destination of one value of
    /// at most `bound` elements (docs/adr/0210, D8): what an append of a value
    /// another function builds hands that function. The value may take no
    /// more than `bound` and no more than the list has left.
    pub fn tail(&mut self, bound: usize) -> Destination<'_, T, N, S> {
        let base = self.as_slice().len();
        let limit = base.saturating_add(bound).min(N);
        Destination {
            list: self,
            base,
            limit,
        }
    }
}

impl<const N: usize, S: ListStorage> BoundedList<u8, N, S> {
    /// [`Self::tail`] for a text whose UTF-8 bytes are appended to this byte
    /// string (docs/adr/0187, D1): the room a function that builds a text of
    /// at most `bound` bytes writes it into.
    pub fn text_tail(&mut self, bound: usize) -> TextDestination<'_, N, S> {
        TextDestination(self.tail(bound))
    }
}

impl<T, const N: usize, S: ListStorage> Destination<'_, T, N, S> {
    /// How many elements the value may hold: its bound, or what the list had
    /// left where that is less.
    pub fn capacity(&self) -> usize {
        self.limit.saturating_sub(self.base)
    }

    /// Whether the value holds as many elements as it may, so an append is
    /// refused.
    pub fn is_full(&self) -> bool {
        self.list.as_slice().len() >= self.limit
    }

    /// The elements of the value, in order.
    pub fn as_slice(&self) -> &[T] {
        self.list.as_slice().get(self.base..).unwrap_or(&[])
    }

    /// Empty the value: the elements written through this destination are
    /// dropped, the ones the list held before it are kept, and the storage is
    /// kept. What an algorithm does where it declares the buffer it builds.
    pub fn clear(&mut self) {
        self.list.0.truncate_to(self.base);
    }

    /// Make room for `additional` more elements in one allocation, never past
    /// the limit; nothing in [`Inline`] storage, as [`BoundedList::reserve`].
    pub fn reserve(&mut self, additional: usize) {
        self.list.0.reserve_within(additional, self.limit);
    }

    /// Append one element, refused once the value holds as many as it may;
    /// the value is then as it was.
    pub fn push(&mut self, value: T) -> Result<(), CapacityExceeded> {
        if self.is_full() {
            return Err(CapacityExceeded);
        }
        self.list.0.push_within(value, self.limit)
    }

    /// The room this destination has left as the destination of one value of
    /// at most `bound` elements, as [`BoundedList::tail`] hands the room of a
    /// list: what the value holds stays, and the new value follows it.
    pub fn tail(&mut self, bound: usize) -> Destination<'_, T, N, S> {
        let base = self.list.as_slice().len();
        let limit = base.saturating_add(bound).min(self.limit);
        Destination {
            list: &mut *self.list,
            base,
            limit,
        }
    }
}

impl<T: Clone, const N: usize, S: ListStorage> Destination<'_, T, N, S> {
    /// Append `items`, refused whole where the value would pass what it may
    /// hold: either every element is appended or none is.
    pub fn extend_from_slice(&mut self, items: &[T]) -> Result<(), CapacityExceeded> {
        let fits = self
            .list
            .as_slice()
            .len()
            .checked_add(items.len())
            .is_some_and(|total| total <= self.limit);
        if !fits {
            return Err(CapacityExceeded);
        }
        self.list.0.append_cloned(items, self.limit)
    }

    /// Make the value hold the elements of `items` and nothing else, refused
    /// whole past what it may hold, the value then as it was.
    pub fn assign_from_slice(&mut self, items: &[T]) -> Result<(), CapacityExceeded> {
        if items.len() > self.capacity() {
            return Err(CapacityExceeded);
        }
        self.clear();
        self.extend_from_slice(items)
    }
}

impl<const N: usize, S: ListStorage> Destination<'_, u8, N, S> {
    /// [`Self::tail`] for a text whose UTF-8 bytes follow the bytes of this
    /// value, as [`BoundedList::text_tail`] hands the room of a byte string.
    pub fn text_tail(&mut self, bound: usize) -> TextDestination<'_, N, S> {
        TextDestination(self.tail(bound))
    }
}

/// The elements of the value: what `len`, an index and a walk read.
impl<T, const N: usize, S: ListStorage> core::ops::Deref for Destination<'_, T, N, S> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

/// Formatted as the elements of the value are.
impl<T: core::fmt::Debug, const N: usize, S: ListStorage> core::fmt::Debug
    for Destination<'_, T, N, S>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_slice(), f)
    }
}

/// The part of a text, or of a byte string, one text is written into
/// (docs/adr/0210, D8): a [`Destination`] of bytes that takes whole texts
/// alone, so the bytes of the value are UTF-8. An algorithm that returns a
/// text writes it here.
///
/// [`SceString::destination`] is the whole text as it stands,
/// [`SceString::tail`] the room past what a text holds, and
/// [`BoundedList::text_tail`] the room past what a byte string holds, where
/// the text's UTF-8 bytes follow bytes of any kind (docs/adr/0187, D1).
pub struct TextDestination<'a, const N: usize, S: ListStorage>(Destination<'a, u8, N, S>);

impl<const N: usize, S: ListStorage> SceString<N, S> {
    /// The whole text as the destination of one text (docs/adr/0210, D8), as
    /// [`BoundedList::destination`] is a list's: nothing is emptied here.
    pub fn destination(&mut self) -> TextDestination<'_, N, S> {
        TextDestination(self.0.destination())
    }

    /// The room past what the text holds as the destination of one text of at
    /// most `bound` bytes, as [`BoundedList::tail`] is a list's.
    pub fn tail(&mut self, bound: usize) -> TextDestination<'_, N, S> {
        TextDestination(self.0.tail(bound))
    }
}

impl<const N: usize, S: ListStorage> TextDestination<'_, N, S> {
    /// How many bytes the text may hold: its bound, or what its place had
    /// left where that is less.
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }

    /// Empty the text, the bytes its place held before it kept.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Append `text`, refused where the whole would pass what the text may
    /// hold; the text is then as it was.
    pub fn try_push_str(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.extend_from_slice(text.as_bytes())
    }

    /// Append the UTF-8 encoding of `c`, one to four bytes, refused where the
    /// whole would pass what the text may hold; the text is then as it was.
    pub fn try_push_char(&mut self, c: char) -> Result<(), CapacityExceeded> {
        self.try_push_str(c.encode_utf8(&mut [0u8; 4]))
    }

    /// Replace the text with `text`, refused when it is more than the text
    /// may hold; the text is then as it was.
    pub fn assign_str(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.assign_from_slice(text.as_bytes())
    }

    /// Borrow the text.
    pub fn as_str(&self) -> &str {
        // SAFETY: the bytes of the value are those of a text as it stood
        // (`SceString::destination`), or none (a tail starts empty), and every
        // append through this destination is of a whole `&str`, so they are
        // UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.0.as_slice()) }
    }

    /// The room this destination has left as the destination of one text of
    /// at most `bound` bytes, as [`Destination::tail`].
    pub fn tail(&mut self, bound: usize) -> TextDestination<'_, N, S> {
        TextDestination(self.0.tail(bound))
    }
}

/// The text of the value: what `len` reads.
impl<const N: usize, S: ListStorage> core::ops::Deref for TextDestination<'_, N, S> {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

/// Formatted as the text is.
impl<const N: usize, S: ListStorage> core::fmt::Debug for TextDestination<'_, N, S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/adr/0210, D8: the tail of a list takes a value after what the list
    /// holds, in each storage, of no more than the value's bound and no more
    /// than the list has left; an append past either is refused whole, and what
    /// the list held is never touched.
    #[test]
    fn a_tail_takes_a_value_after_what_the_list_holds_up_to_the_smaller_bound() {
        fn tailed<S: ListStorage>() {
            let mut list = BoundedList::<u8, 8, S>::from_slice(&[1, 2, 3]).expect("three of eight");
            {
                // The value's bound, 2, is less than the room, 5.
                let mut value = list.tail(2);
                assert_eq!(value.capacity(), 2);
                assert!(value.is_empty());
                assert_eq!(value.push(4), Ok(()));
                assert_eq!(value.extend_from_slice(&[5, 6]), Err(CapacityExceeded));
                assert_eq!(value.as_slice(), &[4]);
                assert_eq!(value.push(5), Ok(()));
                assert!(value.is_full());
                assert_eq!(value.push(6), Err(CapacityExceeded));
                assert_eq!(value.len(), 2);
                assert_eq!(value[1], 5);
            }
            assert_eq!(list.as_slice(), &[1, 2, 3, 4, 5]);
            {
                // The room, 3, is less than the value's bound, 9.
                let mut value = list.tail(9);
                assert_eq!(value.capacity(), 3);
                value.reserve(9);
                assert_eq!(
                    value.extend_from_slice(&[6, 7, 8, 9]),
                    Err(CapacityExceeded)
                );
                assert_eq!(value.extend_from_slice(&[6, 7, 8]), Ok(()));
                assert_eq!(value.push(9), Err(CapacityExceeded));
            }
            assert_eq!(list.as_slice(), &[1, 2, 3, 4, 5, 6, 7, 8]);
            assert_eq!(list.tail(usize::MAX).capacity(), 0);
        }
        tailed::<Inline>();
        #[cfg(feature = "alloc")]
        tailed::<Heap>();
    }

    /// docs/adr/0210, D8: a destination emptied holds none of its own value
    /// and all of what the list held before it; the whole list as a
    /// destination is emptied to nothing, and is the list as it stood until
    /// then.
    #[test]
    fn a_destination_is_emptied_to_its_base() {
        fn emptied<S: ListStorage>() {
            let mut list = BoundedList::<u8, 6, S>::from_slice(&[1, 2]).expect("two of six");
            {
                let mut value = list.tail(4);
                assert_eq!(value.extend_from_slice(&[3, 4]), Ok(()));
                value.clear();
                assert!(value.is_empty());
                assert_eq!(value.assign_from_slice(&[7, 8, 9]), Ok(()));
                assert_eq!(
                    value.assign_from_slice(&[1, 2, 3, 4, 5]),
                    Err(CapacityExceeded)
                );
                assert_eq!(value.as_slice(), &[7, 8, 9]);
            }
            assert_eq!(list.as_slice(), &[1, 2, 7, 8, 9]);
            {
                let mut whole = list.destination();
                assert_eq!(whole.as_slice(), &[1, 2, 7, 8, 9]);
                assert_eq!(whole.capacity(), 6);
                whole.clear();
                assert_eq!(whole.push(5), Ok(()));
            }
            assert_eq!(list.as_slice(), &[5]);
        }
        emptied::<Inline>();
        #[cfg(feature = "alloc")]
        emptied::<Heap>();
    }

    /// docs/adr/0210, D8: a destination hands on the room it has left, cut to
    /// its own limit, so a value built inside a value never passes the bound of
    /// either.
    #[test]
    fn a_destination_hands_on_the_room_it_has_left() {
        fn nested<S: ListStorage>() {
            let mut list = BoundedList::<u8, 16, S>::from_slice(&[9]).expect("one of sixteen");
            {
                let mut outer = list.tail(4);
                assert_eq!(outer.push(1), Ok(()));
                {
                    let mut inner = outer.tail(8);
                    assert_eq!(inner.capacity(), 3);
                    assert_eq!(inner.extend_from_slice(&[2, 3]), Ok(()));
                    inner.clear();
                    assert_eq!(inner.extend_from_slice(&[4, 5, 6]), Ok(()));
                    assert_eq!(inner.push(7), Err(CapacityExceeded));
                    assert_eq!(inner.as_slice(), &[4, 5, 6]);
                }
                assert_eq!(outer.as_slice(), &[1, 4, 5, 6]);
            }
            assert_eq!(list.as_slice(), &[9, 1, 4, 5, 6]);
        }
        nested::<Inline>();
        #[cfg(feature = "alloc")]
        nested::<Heap>();
    }

    /// docs/adr/0210, D8: an element a destination drops is dropped once, and
    /// the elements before its base are not dropped through it.
    #[test]
    fn a_destination_drops_only_the_elements_of_its_own_value() {
        use core::cell::Cell;

        struct Counted<'c>(&'c Cell<usize>);

        impl Drop for Counted<'_> {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }

        fn dropped<S: ListStorage>() {
            let drops = Cell::new(0);
            let mut list = BoundedList::<Counted<'_>, 4, S>::new();
            assert!(list.push(Counted(&drops)).is_ok());
            {
                let mut value = list.tail(3);
                assert!(value.push(Counted(&drops)).is_ok());
                assert!(value.push(Counted(&drops)).is_ok());
                value.clear();
                assert_eq!(drops.get(), 2);
                assert!(value.push(Counted(&drops)).is_ok());
            }
            assert_eq!(list.as_slice().len(), 2);
            assert_eq!(drops.get(), 2);
            drop(list);
            assert_eq!(drops.get(), 4);
        }
        dropped::<Inline>();
        #[cfg(feature = "alloc")]
        dropped::<Heap>();
    }

    /// docs/adr/0210, D8: a text is written into the room a text or a byte
    /// string has left, whole or not at all, and replaces a whole text only
    /// where it fits, the text then as it was.
    #[test]
    fn a_text_is_written_into_the_room_a_text_or_a_byte_string_has_left() {
        fn written<S: ListStorage>() {
            let mut text = SceString::<8, S>::from_text("ab").expect("two of eight");
            {
                let mut value = text.tail(4);
                assert_eq!(value.capacity(), 4);
                assert_eq!(value.try_push_str("cd"), Ok(()));
                assert_eq!(value.try_push_char('\u{e9}'), Ok(()));
                assert_eq!(value.try_push_char('f'), Err(CapacityExceeded));
                assert_eq!(value.as_str(), "cd\u{e9}");
                assert_eq!(value.len(), 4);
                assert_eq!(value.assign_str("xy"), Ok(()));
                assert_eq!(value.assign_str("vwxyz"), Err(CapacityExceeded));
                assert_eq!(value.as_str(), "xy");
            }
            assert_eq!(text.as_str(), "abxy");
            {
                let mut whole = text.destination();
                assert_eq!(whole.as_str(), "abxy");
                assert_eq!(whole.assign_str("123456789"), Err(CapacityExceeded));
                assert_eq!(whole.as_str(), "abxy");
                assert_eq!(whole.assign_str("12345678"), Ok(()));
                whole.clear();
                assert_eq!(whole.try_push_str("z"), Ok(()));
                assert_eq!(whole.tail(2).try_push_str("yx"), Ok(()));
            }
            assert_eq!(text.as_str(), "zyx");

            let mut bytes = BoundedList::<u8, 6, S>::from_slice(&[0xFF, 0x00]).expect("two of six");
            {
                let mut value = bytes.text_tail(8);
                assert_eq!(value.capacity(), 4);
                assert_eq!(value.try_push_str("hi"), Ok(()));
                assert_eq!(value.as_str(), "hi");
            }
            {
                let mut rest = bytes.tail(2);
                assert_eq!(rest.push(1), Ok(()));
                assert_eq!(rest.text_tail(4).try_push_str("ab"), Err(CapacityExceeded));
                assert_eq!(rest.text_tail(4).try_push_str("a"), Ok(()));
            }
            assert_eq!(bytes.as_slice(), &[0xFF, 0x00, b'h', b'i', 1, b'a']);
        }
        written::<Inline>();
        #[cfg(feature = "alloc")]
        written::<Heap>();
    }

    // An element taken out of a list leaves the ones after it in order, in each
    // storage, and an element owned by the list is handed out once: the list
    // no longer counts it.
    #[test]
    fn an_element_is_taken_out_and_the_rest_close_the_gap_in_each_storage() {
        fn taken<S: ListStorage>() {
            let mut list = BoundedList::<u16, 4, S>::from_slice(&[1, 2, 3]).expect("three of four");
            assert!(!list.is_full());
            assert_eq!(list.remove(1), Some(2));
            assert_eq!(list.as_slice(), &[1, 3]);
            assert_eq!(list.remove(2), None);
            assert_eq!(list.as_slice(), &[1, 3]);
            if let Some(last) = list.as_mut_slice().last_mut() {
                *last = 9;
            }
            assert_eq!(list.as_slice(), &[1, 9]);
            assert_eq!(list.push(4), Ok(()));
            assert_eq!(list.push(5), Ok(()));
            assert!(list.is_full());
            assert_eq!(list.remove(0), Some(1));
            assert_eq!(list.as_slice(), &[9, 4, 5]);
        }
        taken::<Inline>();
        #[cfg(feature = "alloc")]
        taken::<Heap>();
    }

    /// docs/adr/0175, D2: a list written where it lives
    /// (`BoundedList::write_empty`) is the empty list in each storage, whatever
    /// its place held before, and takes elements as one built by value does.
    #[test]
    fn a_list_written_where_it_lives_is_the_empty_list_in_each_storage() {
        fn written<S: ListStorage>() {
            let mut slot = core::mem::MaybeUninit::<BoundedList<u32, 3, S>>::uninit();
            // SAFETY: the slot's own address, valid and aligned for the list,
            // filled with a pattern no empty list holds and then written once.
            let mut list = unsafe {
                core::ptr::write_bytes(slot.as_mut_ptr(), 0xA5, 1);
                BoundedList::write_empty(slot.as_mut_ptr());
                slot.assume_init()
            };
            assert!(list.is_empty());
            assert_eq!(list.push(1), Ok(()));
            assert_eq!(list.push(2), Ok(()));
            assert_eq!(
                list,
                BoundedList::<u32, 3, S>::from_slice(&[1, 2]).expect("two of three")
            );
        }
        written::<Inline>();
        #[cfg(feature = "alloc")]
        written::<Heap>();
    }

    /// docs/adr/0175, D2: a list copied into where it stands (`clone_from`)
    /// holds what its source holds, in each storage, whether it held more
    /// elements, fewer or as many. Each element both hold is copied into the one
    /// it replaces, each source element past the count it held is cloned once,
    /// each element past the source's count is dropped once, the storage is kept
    /// where the source holds no more than the list did, and the source is left
    /// as it was.
    #[test]
    fn a_list_copied_into_where_it_stands_holds_its_source() {
        use core::cell::Cell;

        /// How many times the elements of one list were cloned, copied into
        /// one they replace, and dropped.
        #[derive(Default)]
        struct Counts {
            cloned: Cell<usize>,
            written: Cell<usize>,
            dropped: Cell<usize>,
        }

        /// An element that counts its copies and its drops.
        struct Counted<'c> {
            value: u32,
            counts: &'c Counts,
        }

        impl Clone for Counted<'_> {
            fn clone(&self) -> Self {
                self.counts.cloned.set(self.counts.cloned.get() + 1);
                Self {
                    value: self.value,
                    counts: self.counts,
                }
            }

            fn clone_from(&mut self, source: &Self) {
                self.counts.written.set(self.counts.written.get() + 1);
                self.value = source.value;
            }
        }

        impl Drop for Counted<'_> {
            fn drop(&mut self) {
                self.counts.dropped.set(self.counts.dropped.get() + 1);
            }
        }

        /// A list of `n` elements counted in `counts`, from `first` up.
        fn list_of<S: ListStorage>(
            n: usize,
            first: u32,
            counts: &Counts,
        ) -> BoundedList<Counted<'_>, 4, S> {
            let mut list = BoundedList::new();
            for value in (first..).take(n) {
                assert!(list.push(Counted { value, counts }).is_ok());
            }
            list
        }

        fn copied<S: ListStorage>(held: usize, from: usize) {
            let counts = Counts::default();
            let source_counts = Counts::default();
            let mut list = list_of::<S>(held, 0, &counts);
            let source = list_of::<S>(from, 10, &source_counts);
            let storage = list.as_slice().as_ptr();
            list.clone_from(&source);
            assert!(
                list.iter()
                    .map(|c| c.value)
                    .eq(source.iter().map(|c| c.value)),
                "{held} elements copied into from {from}"
            );
            assert!(source.iter().map(|c| c.value).eq((10..).take(from)));
            assert_eq!(counts.written.get(), held.min(from), "copied into in place");
            assert_eq!(
                source_counts.cloned.get(),
                from.saturating_sub(held),
                "appended"
            );
            assert_eq!(counts.dropped.get(), held.saturating_sub(from), "dropped");
            assert_eq!(
                source_counts.dropped.get(),
                0,
                "the source keeps its elements"
            );
            if from <= held {
                assert_eq!(list.as_slice().as_ptr(), storage, "the storage is kept");
            }
        }

        for (held, from) in [(3, 1), (1, 3), (2, 2), (0, 4), (4, 0)] {
            copied::<Inline>(held, from);
            #[cfg(feature = "alloc")]
            copied::<Heap>(held, from);
        }
    }

    /// A text copied into where it stands (`clone_from`) holds its source's
    /// text whole, a shorter one and a longer one, in each storage.
    #[test]
    fn a_text_copied_into_where_it_stands_holds_its_source() {
        fn copied<S: ListStorage>() {
            let mut text = SceString::<8, S>::from_text("longer").expect("six of eight");
            text.clone_from(&SceString::from_text("ab").expect("two of eight"));
            assert_eq!(text.as_str(), "ab");
            text.clone_from(&SceString::from_text("abcdefgh").expect("eight of eight"));
            assert_eq!(text.as_str(), "abcdefgh");
        }
        copied::<Inline>();
        #[cfg(feature = "alloc")]
        copied::<Heap>();
    }

    /// Every copy of a run of elements, an append of a slice, a list built of
    /// one, a clone and a widening, holds the elements of its source in order,
    /// clones each exactly once, and refuses past the bound with the list as it
    /// was; a byte string of many bytes copies whole.
    #[test]
    fn a_copied_run_holds_its_source_and_clones_each_element_once() {
        use core::cell::Cell;

        struct Counted<'c> {
            value: u32,
            cloned: &'c Cell<usize>,
        }

        impl Clone for Counted<'_> {
            fn clone(&self) -> Self {
                self.cloned.set(self.cloned.get() + 1);
                Self {
                    value: self.value,
                    cloned: self.cloned,
                }
            }
        }

        fn copied<S: ListStorage>() {
            let cloned = Cell::new(0);
            let items = [
                Counted {
                    value: 1,
                    cloned: &cloned,
                },
                Counted {
                    value: 2,
                    cloned: &cloned,
                },
                Counted {
                    value: 3,
                    cloned: &cloned,
                },
            ];
            let values = |list: &[Counted<'_>]| {
                let mut seen = [0; 8];
                for (slot, item) in seen.iter_mut().zip(list) {
                    *slot = item.value;
                }
                (list.len(), seen)
            };
            let built = BoundedList::<_, 8, S>::from_slice(&items).expect("three of eight");
            assert_eq!(cloned.replace(0), 3, "built from a slice");
            let copy = built.clone();
            assert_eq!(cloned.replace(0), 3, "cloned");
            assert_eq!(values(&copy), values(&items));
            let wide = BoundedList::<_, 9, S>::widened(&built);
            assert_eq!(cloned.replace(0), 3, "widened");
            assert_eq!(values(&wide), values(&items));
            let mut appended = BoundedList::<_, 5, S>::new();
            assert_eq!(appended.extend_from_slice(&items), Ok(()));
            assert_eq!(appended.extend_from_slice(&items), Err(CapacityExceeded));
            assert_eq!(cloned.replace(0), 3, "a refused append clones nothing");
            assert_eq!(values(&appended), values(&items));

            let bytes: [u8; 300] = core::array::from_fn(|at| (at % 251) as u8);
            let mut held = SceBytes::<600, S>::from_slice(&bytes).expect("fits");
            assert_eq!(held.extend_from_slice(&bytes), Ok(()));
            assert_eq!(held.extend_from_slice(&[0]), Err(CapacityExceeded));
            let again = held.clone();
            assert_eq!(&again[..300], &bytes[..]);
            assert_eq!(&again[300..], &bytes[..]);
            let empty = SceBytes::<4, S>::new().clone();
            assert!(empty.is_empty());
        }
        copied::<Inline>();
        #[cfg(feature = "alloc")]
        copied::<Heap>();
    }

    /// A list moved into a place holds the elements in order and clones none;
    /// one past the bound is refused with the list as it was.
    #[test]
    fn a_list_moved_in_is_not_cloned() {
        struct Uncloneable(u8);

        fn moved<S: ListStorage>() {
            let mut list = BoundedList::<Uncloneable, 3, S>::new();
            assert!(list.push(Uncloneable(9)).is_ok());
            let taken = [Uncloneable(1), Uncloneable(2)];
            assert_eq!(list.assign_moved(taken), Ok(()));
            assert!(list.iter().map(|item| item.0).eq([1, 2]));
            let past = [1, 2, 3, 4].map(Uncloneable);
            assert_eq!(list.assign_moved(past), Err(CapacityExceeded));
            assert!(list.iter().map(|item| item.0).eq([1, 2]));
        }
        moved::<Inline>();
        #[cfg(feature = "alloc")]
        moved::<Heap>();
    }

    /// A clone that unwinds part way through an append leaves each element
    /// already cloned owned by one list and dropped once.
    #[test]
    fn a_clone_that_unwinds_part_way_drops_each_clone_once() {
        extern crate std;
        use core::cell::Cell;
        use std::panic::{catch_unwind, AssertUnwindSafe};

        struct Third<'c> {
            cloned: &'c Cell<usize>,
            dropped: &'c Cell<usize>,
        }

        impl Clone for Third<'_> {
            fn clone(&self) -> Self {
                let nth = self.cloned.get() + 1;
                assert!(nth < 3, "the third clone unwinds");
                self.cloned.set(nth);
                Self {
                    cloned: self.cloned,
                    dropped: self.dropped,
                }
            }
        }

        impl Drop for Third<'_> {
            fn drop(&mut self) {
                self.dropped.set(self.dropped.get() + 1);
            }
        }

        fn unwound<S: ListStorage>() {
            let (cloned, dropped) = (Cell::new(0), Cell::new(0));
            let item = || Third {
                cloned: &cloned,
                dropped: &dropped,
            };
            let items = [item(), item(), item()];
            let mut list = BoundedList::<_, 4, S>::new();
            let ended = catch_unwind(AssertUnwindSafe(|| list.extend_from_slice(&items)));
            assert!(ended.is_err());
            assert_eq!(list.len(), 2, "the two cloned are held");
            drop(list);
            assert_eq!(dropped.get(), 2);
        }
        unwound::<Inline>();
        #[cfg(feature = "alloc")]
        unwound::<Heap>();
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn an_owned_element_taken_out_is_dropped_once() {
        use alloc::string::String;
        fn owned<S: ListStorage>() {
            let mut list = BoundedList::<String, 3, S>::new();
            for text in ["a", "b", "c"] {
                assert_eq!(list.push(String::from(text)), Ok(()));
            }
            assert_eq!(list.remove(0).as_deref(), Some("a"));
            assert_eq!(list.as_slice(), &[String::from("b"), String::from("c")]);
            assert_eq!(list.remove(1).as_deref(), Some("c"));
            assert_eq!(list.as_slice(), &[String::from("b")]);
        }
        owned::<Inline>();
        owned::<Heap>();
    }

    // A list taken by value, or drained through a borrow, hands out each
    // element once and drops each one it did not hand out once, wherever its
    // walk stops: what a caller that stops at the first error relies on when it
    // drops the walk with elements left (the codec runtime's
    // `try_project_list`, which drains). Run under Miri by the `forge-rust`
    // gate, which sees a slot read twice, read uninitialised, or dropped twice
    // where a count of drops does not.
    mod taken_by_value {
        use super::*;
        use core::cell::Cell;

        /// An element that counts its drops in the cell of its position.
        struct Marked<'d> {
            at: usize,
            drops: &'d [Cell<u8>],
        }

        impl Drop for Marked<'_> {
            fn drop(&mut self) {
                if let Some(cell) = self.drops.get(self.at) {
                    cell.set(cell.get() + 1);
                }
            }
        }

        /// The drops each position counted.
        fn counts<const K: usize>(drops: &[Cell<u8>; K]) -> [u8; K] {
            core::array::from_fn(|at| drops.get(at).map_or(0, Cell::get))
        }

        /// A list of `K` marked elements, in a list of at most `N`.
        fn marked<const K: usize, const N: usize, S: ListStorage>(
            drops: &[Cell<u8>; K],
        ) -> BoundedList<Marked<'_>, N, S> {
            let mut list = BoundedList::new();
            for at in 0..K {
                assert!(
                    list.push(Marked { at, drops }).is_ok(),
                    "the elements fit the list"
                );
            }
            list
        }

        #[test]
        fn a_walk_dropped_part_way_drops_each_element_it_did_not_hand_out_once() {
            fn part_way<S: ListStorage>() {
                let drops: [Cell<u8>; 5] = Default::default();
                let mut walk = marked::<5, 6, S>(&drops).into_iter();
                assert_eq!(walk.next().map(|m| m.at), Some(0));
                assert_eq!(walk.next().map(|m| m.at), Some(1));
                assert_eq!(walk.size_hint(), (3, Some(3)));
                assert_eq!(counts(&drops), [1, 1, 0, 0, 0]);
                drop(walk);
                assert_eq!(counts(&drops), [1; 5]);
            }
            part_way::<Inline>();
            #[cfg(feature = "alloc")]
            part_way::<Heap>();
        }

        #[test]
        fn a_walk_of_a_full_list_dropped_part_way_drops_the_rest_once() {
            fn full<S: ListStorage>() {
                let drops: [Cell<u8>; 3] = Default::default();
                let mut walk = marked::<3, 3, S>(&drops).into_iter();
                assert_eq!(walk.next().map(|m| m.at), Some(0));
                drop(walk);
                assert_eq!(counts(&drops), [1; 3]);
            }
            full::<Inline>();
            #[cfg(feature = "alloc")]
            full::<Heap>();
        }

        #[test]
        fn a_walk_to_its_end_then_dropped_drops_nothing_more() {
            fn to_the_end<S: ListStorage>() {
                let drops: [Cell<u8>; 4] = Default::default();
                let mut walk = marked::<4, 4, S>(&drops).into_iter();
                let mut last = None;
                for (at, element) in walk.by_ref().enumerate() {
                    assert_eq!(element.at, at);
                    last = Some(at);
                }
                assert_eq!(last, Some(3));
                assert!(walk.next().is_none());
                assert_eq!(walk.size_hint(), (0, Some(0)));
                drop(walk);
                assert_eq!(counts(&drops), [1; 4]);
            }
            to_the_end::<Inline>();
            #[cfg(feature = "alloc")]
            to_the_end::<Heap>();
        }

        #[test]
        fn a_walk_of_an_empty_list_dropped_drops_nothing() {
            fn empty<S: ListStorage>() {
                let drops: [Cell<u8>; 0] = [];
                let mut walk = marked::<0, 2, S>(&drops).into_iter();
                assert_eq!(walk.size_hint(), (0, Some(0)));
                assert!(walk.next().is_none());
                drop(walk);
            }
            empty::<Inline>();
            #[cfg(feature = "alloc")]
            empty::<Heap>();
        }

        // The inline walk from both ends: the ends meet, and what lies between
        // them when the walk is dropped is dropped once.
        #[test]
        fn an_inline_walk_from_both_ends_drops_what_lies_between_them_once() {
            let drops: [Cell<u8>; 5] = Default::default();
            let mut walk = marked::<5, 5, Inline>(&drops).into_iter();
            assert_eq!(walk.next_back().map(|m| m.at), Some(4));
            assert_eq!(walk.next().map(|m| m.at), Some(0));
            assert_eq!(walk.next_back().map(|m| m.at), Some(3));
            assert_eq!(walk.len(), 2);
            assert_eq!(counts(&drops), [1, 0, 0, 1, 1]);
            drop(walk);
            assert_eq!(counts(&drops), [1; 5]);

            let drops: [Cell<u8>; 2] = Default::default();
            let mut walk = marked::<2, 3, Inline>(&drops).into_iter();
            assert_eq!(walk.next_back().map(|m| m.at), Some(1));
            assert_eq!(walk.next_back().map(|m| m.at), Some(0));
            assert!(walk.next().is_none());
            assert!(walk.next_back().is_none());
            assert_eq!(walk.len(), 0);
            drop(walk);
            assert_eq!(counts(&drops), [1; 2]);
        }

        // A drain run to its end hands out each element once, in order, and
        // leaves the list empty with its storage kept, taking elements again.
        #[test]
        fn a_drain_to_its_end_hands_out_each_element_once_and_leaves_the_list_empty() {
            fn to_the_end<S: ListStorage>() {
                let drops: [Cell<u8>; 4] = Default::default();
                let mut list = marked::<4, 5, S>(&drops);
                let room = list.capacity();
                let mut drain = list.drain();
                assert_eq!(drain.size_hint(), (4, Some(4)));
                let mut handed = 0;
                for (at, element) in drain.by_ref().enumerate() {
                    assert_eq!(element.at, at);
                    assert_eq!(
                        drops.get(at).map(Cell::get),
                        Some(0),
                        "an element handed out is its taker's to drop"
                    );
                    handed += 1;
                }
                assert_eq!(handed, 4);
                assert!(drain.next().is_none());
                assert!(drain.next_back().is_none());
                drop(drain);
                assert_eq!(counts(&drops), [1; 4]);
                assert!(list.is_empty());
                assert_eq!(list.capacity(), room, "the storage is kept");
                assert!(list
                    .push(Marked {
                        at: 0,
                        drops: &drops
                    })
                    .is_ok());
                drop(list);
                assert_eq!(counts(&drops), [2, 1, 1, 1]);
            }
            to_the_end::<Inline>();
            #[cfg(feature = "alloc")]
            to_the_end::<Heap>();
        }

        // A drain stopped part way, from either end, drops each element it
        // did not hand out once, and the list holds none of them after.
        #[test]
        fn a_drain_dropped_part_way_drops_each_element_it_did_not_hand_out_once() {
            fn part_way<S: ListStorage>() {
                let drops: [Cell<u8>; 5] = Default::default();
                let mut list = marked::<5, 6, S>(&drops);
                let mut drain = list.drain();
                assert_eq!(drain.next().map(|m| m.at), Some(0));
                assert_eq!(drain.next_back().map(|m| m.at), Some(4));
                assert_eq!(drain.len(), 3);
                assert_eq!(counts(&drops), [1, 0, 0, 0, 1]);
                drop(drain);
                assert_eq!(counts(&drops), [1; 5]);
                assert!(list.is_empty(), "the list holds none of them");
                drop(list);
                assert_eq!(counts(&drops), [1; 5]);
            }
            part_way::<Inline>();
            #[cfg(feature = "alloc")]
            part_way::<Heap>();
        }

        // The list counts none of its elements from the moment a drain is
        // made, so a drain leaked leaves the list empty, and the elements it
        // did not hand out are leaked and never dropped, by the list or again.
        #[test]
        fn a_drain_leaked_leaves_the_list_empty_and_drops_nothing_twice() {
            fn leaked<S: ListStorage>() {
                let drops: [Cell<u8>; 3] = Default::default();
                let mut list = marked::<3, 3, S>(&drops);
                let mut drain = list.drain();
                assert_eq!(drain.next().map(|m| m.at), Some(0));
                core::mem::forget(drain);
                assert!(list.is_empty());
                drop(list);
                assert_eq!(counts(&drops), [1, 0, 0]);
            }
            leaked::<Inline>();
            #[cfg(feature = "alloc")]
            leaked::<Heap>();
        }

        // A list moved into another storage is drained, not walked by value:
        // each element is handed over once and none is dropped on the way.
        #[test]
        fn a_list_moved_into_another_storage_hands_over_each_element_once() {
            fn moved<S: ListStorage, R: ListStorage>() {
                let drops: [Cell<u8>; 3] = Default::default();
                let held: BoundedList<Marked<'_>, 4, R> = marked::<3, 4, S>(&drops).into_storage();
                assert!(held.iter().map(|m| m.at).eq(0..3));
                assert_eq!(counts(&drops), [0; 3]);
                drop(held);
                assert_eq!(counts(&drops), [1; 3]);
            }
            moved::<Inline, Inline>();
            #[cfg(feature = "alloc")]
            {
                moved::<Inline, Heap>();
                moved::<Heap, Inline>();
            }
        }

        // An element of no size is counted as any other, and its slots are
        // addresses that never move.
        #[test]
        fn an_inline_walk_of_elements_of_no_size_counts_them() {
            let units =
                BoundedList::<(), 3, Inline>::from_slice(&[(), (), ()]).expect("three of three");
            let mut walk = units.into_iter();
            assert_eq!(walk.next(), Some(()));
            assert_eq!(walk.len(), 2);
            assert_eq!(walk.next_back(), Some(()));
            assert_eq!(walk.count(), 1);

            let mut units =
                BoundedList::<(), 3, Inline>::from_slice(&[(), ()]).expect("two of three");
            let mut drain = units.drain();
            assert_eq!(drain.next_back(), Some(()));
            assert_eq!(drain.len(), 1);
            assert_eq!(drain.count(), 1);
            assert!(units.is_empty());
        }
    }

    #[test]
    fn new_is_empty_then_push_fills() {
        let mut b = SceBytes::<4, Inline>::new();
        assert_eq!(b.as_slice(), &[] as &[u8]);
        assert!(b.push(1).is_ok());
        assert!(b.push(2).is_ok());
        assert_eq!(b.as_slice(), &[1u8, 2]);
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn extend_from_slice_appends_in_order() {
        let mut b = SceBytes::<8, Inline>::new();
        assert!(b.extend_from_slice(&[1, 2, 3]).is_ok());
        assert!(b.push(4).is_ok());
        assert!(b.extend_from_slice(&[5, 6]).is_ok());
        assert_eq!(b.as_slice(), &[1u8, 2, 3, 4, 5, 6]);
    }

    // The inline storage is a hard bound in every build, the one with an
    // allocator included: naming `Inline` there still refuses to grow, which a
    // storage the build's features chose could not promise.
    #[test]
    fn inline_storage_is_bounded_even_where_heap_exists() {
        let mut b = SceBytes::<2, Inline>::new();
        assert!(b.push(1).is_ok());
        assert!(b.push(2).is_ok());
        assert_eq!(b.push(3), Err(CapacityExceeded));
        assert_eq!(b.as_slice(), &[1u8, 2]);
    }

    #[test]
    fn inline_extend_past_capacity_is_atomic() {
        let mut b = SceBytes::<3, Inline>::new();
        assert!(b.push(9).is_ok());
        assert_eq!(b.extend_from_slice(&[1, 2, 3]), Err(CapacityExceeded));
        assert_eq!(b.as_slice(), &[9u8]);
    }

    #[test]
    fn assign_from_slice_replaces_the_elements_or_refuses_whole() {
        let mut b = SceBytes::<3, Inline>::new();
        assert!(b.extend_from_slice(&[7, 8]).is_ok());
        assert_eq!(b.assign_from_slice(&[1, 2, 3, 4]), Err(CapacityExceeded));
        assert_eq!(
            b.as_slice(),
            &[7u8, 8],
            "a refusal leaves the list as it was"
        );
        assert!(b.assign_from_slice(&[1, 2, 3]).is_ok());
        assert_eq!(b.as_slice(), &[1u8, 2, 3]);
        assert!(b.assign_from_slice(&[]).is_ok());
        assert_eq!(b.as_slice(), &[] as &[u8]);
    }

    #[test]
    fn inline_from_slice_rejects_past_capacity() {
        assert!(SceBytes::<3, Inline>::from_slice(&[1, 2, 3]).is_ok());
        assert_eq!(
            SceBytes::<3, Inline>::from_slice(&[1, 2, 3, 4]),
            Err(CapacityExceeded)
        );
    }

    // A list of a wider element obeys the same bound as bytes: it refuses past
    // `N` and keeps what it had. Bytes are one instance of this type, so the two
    // cannot come to disagree about overflow.
    #[test]
    fn a_list_of_i64_is_bounded_like_bytes() {
        let mut inline = BoundedList::<i64, 2, Inline>::new();
        assert!(inline.push(-5).is_ok());
        assert!(inline.push(5_000_000_001).is_ok());
        assert_eq!(inline.push(0), Err(CapacityExceeded));
        assert_eq!(inline.as_slice(), &[-5i64, 5_000_000_001]);
    }

    // A list started by its storage's own empty value takes its element and its
    // bound from the place it is written into, and holds that bound.
    #[test]
    fn a_storage_starts_an_empty_list_of_the_place_it_is_written_into() {
        let mut list: BoundedList<u16, 2, Inline> = <Inline as ListStorage>::empty_list();
        assert!(list.is_empty());
        assert!(list.push(1).is_ok());
        assert!(list.push(2).is_ok());
        assert_eq!(list.push(3), Err(CapacityExceeded));
    }

    // A text is replaced whole or refused whole, the text then as it was, as a
    // destination an algorithm writes the text it returns into is
    // (docs/adr/0184, D1); a storage starts the empty text of the place it is
    // written into, and a text cleared is empty.
    #[test]
    fn a_text_is_replaced_whole_or_refused_whole() {
        let mut text: SceString<4, Inline> = <Inline as ListStorage>::empty_text();
        assert_eq!(text, "");
        assert!(text.assign_str("abcd").is_ok());
        assert_eq!(text, "abcd");
        assert_eq!(text.assign_str("abcde"), Err(CapacityExceeded));
        assert_eq!(text, "abcd");
        // Two bytes in UTF-8, one character.
        assert!(text.assign_str("\u{e9}").is_ok());
        assert_eq!(text, "\u{e9}");
        text.clear();
        assert_eq!(text, "");
        assert!(text.try_push_str("ab").is_ok());
        assert_eq!(text, "ab");
    }

    // A character is appended as its UTF-8 encoding, whole or not at all: one
    // of two bytes past the bound leaves the text as it was.
    #[test]
    fn a_character_is_appended_whole_or_refused_whole() {
        let mut text: SceString<4, Inline> = <Inline as ListStorage>::empty_text();
        assert!(text.try_push_char('A').is_ok());
        assert!(text.try_push_char('\u{e9}').is_ok());
        assert_eq!(text, "A\u{e9}");
        assert_eq!(text.len(), 3);
        assert_eq!(text.try_push_char('\u{e9}'), Err(CapacityExceeded));
        assert_eq!(text, "A\u{e9}");
        assert!(text.try_push_char('-').is_ok());
        assert_eq!(text, "A\u{e9}-");
    }

    // A literal is built whole by the macro of its type, its length judged at
    // build time, a text's in UTF-8 bytes and a byte string's in bytes; one at
    // the bound fits exactly.
    #[test]
    fn a_literal_is_built_whole_at_its_bound() {
        assert_eq!(sce_text!(4, Inline, "ab"), "ab");
        assert_eq!(sce_text!(3, Inline, "aé"), "aé");
        assert_eq!(sce_bytes!(2, Inline, b"ab"), b"ab");
        assert_eq!(sce_bytes!(8, Inline, b""), &[] as &[u8]);
    }

    // A text widens into a buffer at least as large, by type; the literal macro
    // judges its own length against the bound before the program runs.
    #[test]
    fn a_text_widens_and_a_literal_is_judged_at_build_time() {
        let small = sce_text!(4, Inline, "abcd");
        let wide = SceString::<9, Inline>::widened(&small);
        assert_eq!(wide, "abcd");
        assert_eq!(sce_text!(2, Inline, "é"), "é");
    }

    // A bounded list refuses past its bound through every constructor: the
    // bound is the type's, not the storage's.
    #[test]
    fn a_bounded_list_refuses_past_its_bound_through_every_constructor() {
        assert_eq!(BoundedList::<u8, 2, Inline>::CAPACITY, 2);
        let full = BoundedList::<u8, 2, Inline>::from_slice(&[1, 2]).expect("two fit two");
        assert_eq!(full.as_slice(), &[1u8, 2]);
        assert_eq!(
            BoundedList::<u8, 2, Inline>::from_slice(&[1, 2, 3]),
            Err(CapacityExceeded)
        );
        assert_eq!(
            BoundedList::<u8, 2, Inline>::try_from_iter([1u8, 2, 3]),
            Err(CapacityExceeded)
        );
        let mut grown = BoundedList::<u8, 2, Inline>::new();
        assert!(grown.push(7).is_ok());
        assert!(grown.push(8).is_ok());
        assert_eq!(grown.push(9), Err(CapacityExceeded));
        assert_eq!(grown, &[7u8, 8]);
        let mut one = BoundedList::<u8, 1, Inline>::default();
        assert!(one.is_empty());
        assert!(one.push(1).is_ok());
        assert_eq!(one.push(2), Err(CapacityExceeded));
    }

    // On the heap a list is taken from a `Vec` without a copy and handed back
    // as one, the bound held on the way in.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_bounded_list_takes_a_vec_within_its_bound_and_gives_it_back() {
        let list = BoundedList::<i64, 3, Heap>::try_from_vec(alloc::vec![-1, 0, 1])
            .expect("three fit three");
        assert_eq!(list.into_vec(), alloc::vec![-1i64, 0, 1]);
        assert_eq!(
            BoundedList::<i64, 3, Heap>::try_from_vec(alloc::vec![0; 4]),
            Err(CapacityExceeded)
        );
    }

    // A text counts UTF-8 bytes, refuses past its bound whole and keeps what it
    // held when an append would pass it.
    #[test]
    fn a_text_refuses_past_its_bound_in_bytes() {
        type Text<const N: usize> = SceString<N, Inline>;
        assert_eq!(Text::<4>::from_text("abcd").expect("fits"), "abcd");
        assert_eq!(Text::<4>::from_text("abcde"), Err(CapacityExceeded));
        // `é` is two bytes: three characters, five bytes.
        assert_eq!(Text::<4>::from_text("aéé"), Err(CapacityExceeded));
        let mut text = Text::<3>::new();
        assert!(text.try_push_str("ab").is_ok());
        assert_eq!(text.try_push_str("cd"), Err(CapacityExceeded));
        assert_eq!(text.as_str(), "ab");
        assert_eq!(Text::<3>::CAPACITY, 3);
        assert!(Text::<1>::default().is_empty());
        // Parsed as it is copied: refused past the bound, whole within it.
        assert_eq!("ab".parse::<Text<2>>().as_deref(), Ok("ab"));
        assert_eq!("abc".parse::<Text<2>>(), Err(CapacityExceeded));
    }

    // A nested type is the composition, and each level holds its own bound: an
    // inner list past its bound cannot be built, so an outer list of them holds
    // none.
    #[test]
    fn a_nested_bounded_type_holds_each_bound_at_its_own_level() {
        type Tag = SceString<8, Inline>;
        type Tags = BoundedList<Tag, 4, Inline>;
        let tag = Tag::from_text("eight888").expect("eight bytes fit eight");
        assert_eq!(Tag::from_text("nine99999"), Err(CapacityExceeded));
        let tags = Tags::from_slice(&[tag.clone(), tag.clone()]).expect("two fit four");
        assert_eq!(
            Tags::try_from_iter((0..5).map(|_| tag.clone())),
            Err(CapacityExceeded)
        );
        let mut items = BoundedList::<Tags, 3, Inline>::new();
        for _ in 0..3 {
            assert!(items.push(tags.clone()).is_ok());
        }
        assert_eq!(items.push(tags), Err(CapacityExceeded));
        let mut held = 0;
        for each in &items {
            held += each.len();
        }
        assert_eq!(held, 6);
        assert_eq!(items[2][1], "eight888");
    }

    // A list widens into a list of a larger bound by type, whole or element by
    // element: the copy a machine makes of a value its build proved to fit.
    #[test]
    fn a_list_widens_into_a_larger_bound_whole_or_element_by_element() {
        let small = BoundedList::<u8, 2, Inline>::from_slice(&[1, 2]).expect("two fit two");
        let wide = BoundedList::<u8, 4, Inline>::widened(&small);
        assert_eq!(wide, &[1u8, 2]);
        assert_eq!(wide.len(), 2);
        let mut room = wide.clone();
        assert!(room.push(3).is_ok());
        assert!(room.push(4).is_ok());
        assert_eq!(room.push(5), Err(CapacityExceeded));

        let words = BoundedList::<SceString<4, Inline>, 2, Inline>::try_from_iter([
            SceString::<4, Inline>::from_text("ab").expect("fits"),
            SceString::<4, Inline>::from_text("abcd").expect("fits"),
        ])
        .expect("two fit two");
        let wider = BoundedList::<SceString<8, Inline>, 3, Inline>::widened_map(
            &words,
            SceString::<8, Inline>::widened,
        );
        assert_eq!(wider.len(), 2);
        assert_eq!(wider[0], "ab");
        assert_eq!(wider[1], "abcd");
    }

    // A list is walked by value, in order, and emptied whole; emptied, it takes
    // its bound again.
    #[test]
    fn a_list_is_walked_by_value_and_cleared() {
        let mut list =
            BoundedList::<i64, 3, Inline>::from_slice(&[-1, 0, 1]).expect("three fit three");
        let mut walked = BoundedList::<i64, 3, Inline>::new();
        for each in list.clone() {
            assert!(walked.push(each * 2).is_ok());
        }
        assert_eq!(walked, &[-2i64, 0, 2]);
        let mut walked_at = 0;
        for (position, each) in list.clone().into_iter().enumerate() {
            assert_eq!(each, [-1i64, 0, 1][position]);
            walked_at += 1;
        }
        assert_eq!(walked_at, 3);
        list.clear();
        assert!(list.is_empty());
        for each in [7, 8, 9] {
            assert!(list.push(each).is_ok());
        }
        assert_eq!(list.push(10), Err(CapacityExceeded));
    }

    // A heap list reserved for its bound takes `N` elements without growing
    // again, made with the room or given it after, and keeps it through a
    // clear: what a generated algorithm does with its caller's destination
    // (docs/adr/0082), so a kept destination allocates once.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_list_reserved_for_its_bound_takes_it_without_growing() {
        let made = SceBytes::<128, Heap>::with_capacity(128);
        let mut given = SceBytes::<128, Heap>::new();
        given.reserve(128);
        for mut list in [made, given] {
            let reserved = list.0.capacity();
            assert!(reserved >= 128);
            for i in 0..128u8 {
                assert!(list.push(i).is_ok());
            }
            assert_eq!(list.push(0), Err(CapacityExceeded));
            assert_eq!(list.0.capacity(), reserved);
            list.clear();
            list.reserve(128);
            assert_eq!(list.0.capacity(), reserved);
        }

        let mut owned = BoundedList::<i64, 64, Heap>::new();
        owned.reserve(64);
        let reserved = owned.0.capacity();
        assert!(reserved >= 64);
        for i in 0..64i64 {
            assert!(owned.push(i).is_ok());
        }
        assert_eq!(owned.push(64), Err(CapacityExceeded));
        assert_eq!(owned.0.capacity(), reserved);
    }

    // A reservation is cut to what the bound leaves, however much is asked
    // for.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_reservation_never_passes_the_bound() {
        assert!(SceBytes::<16, Heap>::with_capacity(1000).0.capacity() <= 16);
        let mut list = SceBytes::<16, Heap>::new();
        assert!(list.extend_from_slice(&[1; 10]).is_ok());
        list.reserve(1000);
        assert!(list.0.capacity() >= 16);
        assert!(list.0.capacity() <= 16);
        list.reserve(usize::MAX);
        assert!(list.0.capacity() <= 16);
        assert_eq!(list, &[1u8; 10]);

        assert!(
            BoundedList::<i64, 16, Heap>::with_capacity(1000)
                .0
                .capacity()
                <= 16
        );
        let mut owned = BoundedList::<i64, 16, Heap>::with_capacity(4);
        assert!(owned.extend_from_slice(&[1, 2, 3, 4]).is_ok());
        owned.reserve(usize::MAX);
        assert!(owned.0.capacity() >= 16);
        assert!(owned.0.capacity() <= 16);
        assert_eq!(owned, &[1i64, 2, 3, 4]);
    }

    // An append makes room for the whole slice at once and never past the
    // bound, and a list built from a slice holds room for it alone. Copied
    // element by element, a `Vec` doubles to 128 to take 65 bytes, from 64 to
    // 128 to take 90 in a list of 100, and to 64 to take 33 numbers.
    #[cfg(feature = "alloc")]
    #[test]
    fn an_append_makes_room_for_the_slice_at_once_and_never_past_the_bound() {
        let mut fresh = SceBytes::<128, Heap>::new();
        assert!(fresh.extend_from_slice(&[7; 65]).is_ok());
        assert!(fresh.0.capacity() >= 65);
        assert!(fresh.0.capacity() < 128);

        let mut near = SceBytes::<100, Heap>::new();
        for i in 0..60u8 {
            assert!(near.push(i).is_ok());
        }
        assert!(near.extend_from_slice(&[0; 30]).is_ok());
        assert!(near.0.capacity() <= 100);
        assert!(near.extend_from_slice(&[0; 10]).is_ok());
        assert_eq!(near.len(), 100);
        assert!(near.0.capacity() <= 100);

        let built = BoundedList::<i64, 64, Heap>::from_slice(&[0; 33]).expect("33 fit 64");
        assert!(built.0.capacity() >= 33);
        assert!(built.0.capacity() < 64);
    }

    // The inline storage has its room from the start: a reservation, past the
    // bound or not, leaves the list as it was, and the bound still refuses.
    #[test]
    fn a_reservation_on_an_inline_list_changes_nothing() {
        let mut inline = BoundedList::<u8, 4, Inline>::with_capacity(100);
        inline.reserve(usize::MAX);
        assert!(inline.is_empty());
        assert_eq!(inline.0.capacity(), 4);
        assert!(inline.extend_from_slice(&[1, 2, 3, 4]).is_ok());
        inline.reserve(1);
        assert_eq!(inline.push(5), Err(CapacityExceeded));
        assert_eq!(inline, &[1u8, 2, 3, 4]);
    }

    // A list's capacity is its bound in inline storage, whose slots are in the
    // value, and in heap storage the slots it has allocated, never past the
    // bound: an element of no size has room without end, and the bound cuts it.
    #[test]
    fn a_list_holds_its_capacity_before_its_storage_grows() {
        assert_eq!(BoundedList::<u8, 4, Inline>::new().capacity(), 4);
        #[cfg(feature = "alloc")]
        {
            let mut owned = BoundedList::<i64, 16, Heap>::new();
            assert_eq!(owned.capacity(), 0);
            owned.reserve(4);
            assert_eq!(owned.capacity(), owned.0.capacity());
            assert!((4..=16).contains(&owned.capacity()));
            assert_eq!(BoundedList::<(), 16, Heap>::new().capacity(), 16);
        }
    }

    // A byte string widens into a larger bound by type, and an append past its
    // bound is refused whole.
    #[test]
    fn a_byte_string_widens_and_refuses_an_append_past_its_bound_whole() {
        let small = SceBytes::<2, Inline>::from_slice(&[0, 255]).expect("two fit two");
        let mut wide = SceBytes::<4, Inline>::widened(&small);
        assert_eq!(wide, &[0u8, 255]);
        assert_eq!(wide.extend_from_slice(&[1, 2, 3]), Err(CapacityExceeded));
        assert_eq!(wide, &[0u8, 255]);
        assert!(wide.extend_from_slice(&[1, 2]).is_ok());
        assert_eq!(wide.push(3), Err(CapacityExceeded));
    }

    // A text and a byte string compare with one of another bound and with a
    // plain text in either order, a literal judged at build time is held
    // whole, and each is formatted as its value is, so a machine logs it so.
    #[test]
    fn values_compare_across_bounds_and_format_as_their_contents() {
        let short = SceString::<4, Inline>::from_text("ab").expect("fits");
        let long = SceString::<8, Inline>::from_text("ab").expect("fits");
        assert!(short == long);
        assert!("ab" == short);
        assert!(short == *"ab");
        assert!(short != SceString::<8, Inline>::from_text("abc").expect("fits"));
        let small = SceBytes::<2, Inline>::from_slice(&[1, 2]).expect("fits");
        let wide = SceBytes::<4, Inline>::from_slice(&[1, 2]).expect("fits");
        assert!(small == wide);
        assert!(sce_bytes!(4, Inline, b"\x01\x02") == small);
        use core::fmt::Write;
        let mut out = heapless::String::<32>::new();
        assert!(write!(out, "{short:?} {small:?}").is_ok());
        assert_eq!(out.as_str(), "\"ab\" [1, 2]");
    }

    // A list of values that are not `Copy` compares with a slice and an array
    // of them, as a list of numbers does.
    #[test]
    fn a_list_of_texts_compares_with_a_slice() {
        let tag = SceString::<4, Inline>::from_text("ab").expect("fits");
        let list =
            BoundedList::<SceString<4, Inline>, 2, Inline>::from_slice(core::slice::from_ref(&tag))
                .expect("one fits two");
        assert_eq!(list, core::slice::from_ref(&tag));
        assert!(list == &[tag][..]);
    }

    // A text is formatted as the text it holds.
    #[test]
    fn a_text_is_formatted_as_what_it_holds() {
        use core::fmt::Write;
        let mut out = heapless::String::<16>::new();
        let text = SceString::<4, Inline>::from_text("ab").expect("fits");
        let other = SceString::<4, Inline>::from_text("cd").expect("fits");
        let accented = SceString::<4, Inline>::from_text("é").expect("fits");
        assert!(write!(out, "{text}{other}{accented}").is_ok());
        assert_eq!(out.as_str(), "abcdé");
    }

    // docs/adr/0133: a text the build proved within its place's bound is stored
    // whole with no `Result`, as the checked constructor stores one that fits.
    #[test]
    fn a_text_proven_to_fit_is_stored_whole() {
        let proven = SceString::<8, Inline>::within::<4>("abcd");
        assert_eq!(
            proven,
            SceString::<8, Inline>::from_text("abcd").expect("fits")
        );
        assert_eq!(SceString::<4, Inline>::within::<0>("").as_str(), "");
    }

    // ... and a text that breaks the proof stops the program, never cut to fit.
    #[test]
    #[should_panic(expected = "proved within its place's bound")]
    fn a_text_that_breaks_its_proof_stops_the_program() {
        let _ = SceString::<2, Inline>::within::<2>("abc");
    }

    // docs/adr/0175, amendment of 2026-12-09: a proven text is written where
    // the text stands, replacing what it held, as `within` would build it.
    #[test]
    fn a_text_proven_to_fit_is_written_where_it_stands() {
        let mut held = SceString::<8, Inline>::from_text("abcdefgh").expect("fits");
        held.assign_within::<4>("xyz");
        assert_eq!(held, SceString::<8, Inline>::within::<4>("xyz"));
        held.assign_within::<0>("");
        assert_eq!(held.as_str(), "");
        #[cfg(feature = "alloc")]
        {
            let mut heap = SceString::<8, Heap>::new();
            heap.assign_within::<8>("abcdefgh");
            assert_eq!(heap.as_str(), "abcdefgh");
        }
    }

    // ... and one that breaks the proof stops the program, never cut to fit.
    #[test]
    #[should_panic(expected = "proved within its place's bound")]
    fn a_text_written_past_its_proof_stops_the_program() {
        let mut held = SceString::<2, Inline>::new();
        held.assign_within::<2>("abc");
    }

    // A byte string the build proved within its place's bound is stored whole
    // with no `Result`, as a text is: what a machine passes to a seam's
    // parameter of a larger bound.
    #[test]
    fn a_byte_string_proven_to_fit_is_stored_whole() {
        let proven = SceBytes::<8, Inline>::within::<4>(&[1, 2, 3]);
        assert_eq!(proven.as_slice(), &[1, 2, 3]);
        assert!(SceBytes::<4, Inline>::within::<0>(&[]).is_empty());
    }

    // ... and one that breaks the proof stops the program, never cut to fit.
    #[test]
    #[should_panic(expected = "proved within its place's bound")]
    fn a_byte_string_that_breaks_its_proof_stops_the_program() {
        let _ = SceBytes::<2, Inline>::within::<2>(&[1, 2, 3]);
    }

    // docs/adr/0188, D4: a text is a sink a writer appends to, which refuses a
    // write past its bound whole and keeps what it held.
    #[test]
    fn a_text_takes_writes_up_to_its_bound_and_refuses_one_past_it() {
        use core::fmt::Write;
        let mut text = SceString::<4, Inline>::new();
        assert!(write!(text, "ab").is_ok());
        assert!(text.write_char('\u{e9}').is_ok());
        assert_eq!(text.as_str(), "ab\u{e9}");
        assert!(text.write_str("c").is_err());
        assert_eq!(text.as_str(), "ab\u{e9}");
    }

    // ... and the text a writer writes under a bound the build proved is the
    // whole of what it wrote.
    #[test]
    fn a_text_written_within_its_proven_bound_is_held_whole() {
        use core::fmt::Write;
        let twice = |text: &str, into: &mut SceString<6, Inline>| {
            into.write_str(text)?;
            into.write_str(text)
        };
        assert_eq!(
            SceString::<6, Inline>::written("abc", twice).as_str(),
            "abcabc"
        );
        assert_eq!(
            SceString::<0, Inline>::written("", |_, _| Ok(())).as_str(),
            ""
        );
    }

    // ... and a writer that breaks the proof stops the program, never cut.
    #[test]
    #[should_panic(expected = "proved within its place's bound")]
    fn a_writer_that_breaks_its_proof_stops_the_program() {
        use core::fmt::Write;
        let _ = SceString::<2, Inline>::written("abc", |text, into| into.write_str(text));
    }

    // docs/adr/0086, section 16.3, item 3: every operation answers alike in
    // `Inline` and in `Heap` storage, at the bound and below it, and two values
    // of one type are equal when their elements are, whatever their storages.
    // A storage decides where the elements live and never how many there may
    // be, so one saved state means one thing on every storage (section 16.1,
    // item 3).
    #[cfg(feature = "alloc")]
    #[test]
    fn a_collection_answers_alike_on_every_storage() {
        /// What an append answers, and a list built whole.
        type Appended = Result<(), CapacityExceeded>;
        /// A list of three in the storage `S`, or its refusal.
        type Built<S> = Result<BoundedList<u16, 3, S>, CapacityExceeded>;
        /// A text of four bytes in the storage `S`, or its refusal.
        type Text<S> = Result<SceString<4, S>, CapacityExceeded>;
        /// What each operation of a list answers in one storage.
        type ListAnswers<S> = (
            [Appended; 4],
            Appended,
            Built<S>,
            Built<S>,
            BoundedList<u16, 3, S>,
        );
        /// What each operation of a text answers in one storage.
        type TextAnswers<S> = (Text<S>, Text<S>, Appended, SceString<4, S>);

        fn list_answers<S: ListStorage>() -> ListAnswers<S> {
            let mut list = BoundedList::<u16, 3, S>::new();
            let pushes = [list.push(1), list.push(2), list.push(3), list.push(4)];
            let mut appended = BoundedList::<u16, 3, S>::new();
            let whole = appended
                .extend_from_slice(&[5, 6])
                .and_then(|()| appended.extend_from_slice(&[7, 8]));
            (
                pushes,
                whole,
                BoundedList::from_slice(&[1, 2, 3, 4]),
                BoundedList::try_from_iter([9, 8, 7]),
                appended,
            )
        }
        fn text_answers<S: ListStorage>() -> TextAnswers<S> {
            let mut held = SceString::<4, S>::from_text("ab").expect("two bytes fit four");
            let past = held.try_push_str("cde");
            (
                SceString::from_text("abcd"),
                SceString::from_text("aéé"),
                past,
                held,
            )
        }

        let (inline, heap) = (list_answers::<Inline>(), list_answers::<Heap>());
        assert_eq!(inline.0, heap.0);
        assert_eq!(
            inline.0,
            [Ok(()), Ok(()), Ok(()), Err(CapacityExceeded)],
            "the fourth push into a list of three is refused on every storage"
        );
        assert_eq!(inline.1, heap.1);
        assert_eq!(inline.1, Err(CapacityExceeded));
        assert_eq!(inline.2.as_deref(), heap.2.as_deref());
        assert_eq!(inline.2.as_deref(), Err(&CapacityExceeded));
        assert_eq!(inline.3.as_deref(), heap.3.as_deref());
        assert_eq!(heap.3.as_deref(), Ok(&[9u16, 8, 7][..]));
        assert_eq!(inline.4, heap.4);
        assert_eq!(inline.4, &[5u16, 6]);

        let (inline, heap) = (text_answers::<Inline>(), text_answers::<Heap>());
        assert_eq!(inline.0.as_deref(), heap.0.as_deref());
        assert_eq!(heap.0.as_deref(), Ok("abcd"));
        assert_eq!(inline.1.as_deref(), heap.1.as_deref());
        assert_eq!(inline.1.as_deref(), Err(&CapacityExceeded));
        assert_eq!(inline.2, heap.2);
        assert_eq!(inline.2, Err(CapacityExceeded));
        assert_eq!(inline.3, heap.3);
        assert_eq!(heap.3, "ab");

        // Equal across storages, and unequal where an element differs.
        let held = BoundedList::<u8, 4, Inline>::from_slice(&[1, 2]).expect("fits");
        let grown = BoundedList::<u8, 4, Heap>::from_slice(&[1, 2]).expect("fits");
        assert!(held == grown);
        assert!(grown == held);
        assert!(held != BoundedList::<u8, 4, Heap>::from_slice(&[1, 3]).expect("fits"));
        let held = SceString::<4, Inline>::from_text("ab").expect("fits");
        assert!(held == SceString::<8, Heap>::from_text("ab").expect("fits"));
        assert!(held != SceString::<4, Heap>::from_text("ba").expect("fits"));
        // Widened from one storage into another, as a copy into a larger
        // bound is.
        let wide = SceString::<8, Heap>::widened(&held);
        assert_eq!(wide, "ab");
        let wide = BoundedList::<u8, 8, Inline>::widened(&grown);
        assert_eq!(wide, &[1u8, 2]);
    }

    // docs/adr/0086, section 16.3, item 3: a value converts to the same bound
    // in the other storage with no check, since both hold at most `N`, a full
    // one included, and its elements are converted each where they are
    // collections themselves.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_value_converts_between_storages_at_one_bound() {
        let full = BoundedList::<u32, 3, Inline>::from_slice(&[1, 2, 3]).expect("three fit three");
        let grown: BoundedList<u32, 3, Heap> = full.clone().into();
        assert_eq!(grown, full);
        assert_eq!(grown.len(), 3);
        let back: BoundedList<u32, 3, Inline> = grown.into();
        assert_eq!(back, full);

        let text = SceString::<4, Heap>::from_text("abcd").expect("four bytes fit four");
        let held: SceString<4, Inline> = text.clone().into();
        assert_eq!(held, text);
        let again: SceString<4, Heap> = held.into();
        assert_eq!(again, "abcd");

        let bytes = SceBytes::<2, Inline>::from_slice(&[0, 255]).expect("fits");
        let grown: SceBytes<2, Heap> = bytes.into();
        assert_eq!(grown, &[0u8, 255]);

        // A list of texts: the list and each text it holds, into the other
        // storage at their own bounds.
        let words = BoundedList::<SceString<4, Heap>, 2, Heap>::from_slice(&[
            SceString::from_text("ab").expect("fits"),
            SceString::from_text("cd").expect("fits"),
        ])
        .expect("two fit two");
        let held: BoundedList<SceString<4, Inline>, 2, Inline> = words.clone().map_each(Into::into);
        assert_eq!(held, words);
        assert_eq!(held[1], "cd");
        // Converted, each value still holds its bound.
        let mut held = held;
        assert_eq!(
            held.push(SceString::from_text("ef").expect("fits")),
            Err(CapacityExceeded)
        );
    }

    // docs/adr/0180, D2: each storage is laid out as the raw module states, the
    // count at the start and the first slot where `inline_slots_at` puts it, so
    // a writer that knows an element by its layout alone writes the list the
    // typed one reads.
    #[test]
    fn an_inline_storage_is_laid_out_as_the_raw_module_states() {
        fn first_slot_at<T: Default + Clone, const N: usize>() -> usize {
            let list = BoundedList::<T, N, Inline>::from_slice(&[T::default()]).expect("one fits");
            let base = core::ptr::addr_of!(list) as usize;
            list.as_slice().as_ptr() as usize - base
        }
        assert_eq!(first_slot_at::<u8, 3>(), raw::inline_slots_at(1));
        assert_eq!(
            first_slot_at::<u64, 2>(),
            raw::inline_slots_at(core::mem::align_of::<u64>())
        );
        assert_eq!(
            first_slot_at::<u128, 2>(),
            raw::inline_slots_at(core::mem::align_of::<u128>())
        );
        let words = raw::inline_layout(core::alloc::Layout::new::<u16>(), 5).expect("small");
        assert_eq!(
            words.size(),
            core::mem::size_of::<BoundedList<u16, 5, Inline>>()
        );
        assert_eq!(
            words.align(),
            core::mem::align_of::<BoundedList<u16, 5, Inline>>()
        );
        let text = raw::inline_layout(core::alloc::Layout::new::<u8>(), 7).expect("small");
        assert_eq!(text.size(), core::mem::size_of::<SceString<7, Inline>>());
        assert_eq!(text.align(), core::mem::align_of::<SceString<7, Inline>>());
    }

    // A list written through the raw functions, as a reader that knows its
    // element by its layout writes it, is the list the typed one reads, and the
    // bound the raw functions are handed refuses past it.
    #[test]
    fn a_list_written_through_the_raw_functions_is_the_typed_list() {
        let element = core::alloc::Layout::new::<u32>();
        let mut list = core::mem::MaybeUninit::<BoundedList<u32, 3, Inline>>::uninit();
        let place = core::ptr::NonNull::from(&mut list).cast::<u8>();
        // SAFETY: `place` is the memory of a storage of three slots of `u32`,
        // written empty before anything else.
        let list = unsafe {
            raw::inline_init(place);
            for value in [7u32, 8, 9] {
                let slot = raw::inline_spare(place, element, 3).expect("room for three");
                slot.cast::<u32>().as_ptr().write(value);
                raw::inline_commit(place);
            }
            assert!(raw::inline_spare(place, element, 3).is_none());
            assert_eq!(raw::inline_entry(place, element, 3), None);
            list.assume_init()
        };
        assert_eq!(list, &[7u32, 8, 9]);

        let mut bytes = core::mem::MaybeUninit::<SceBytes<4, Inline>>::uninit();
        let place = core::ptr::NonNull::from(&mut bytes).cast::<u8>();
        // SAFETY: as above, a storage of four bytes.
        let bytes = unsafe {
            raw::inline_init(place);
            assert_eq!(raw::inline_append_bytes(place, &[1, 2, 3], 4), Ok(()));
            assert_eq!(
                raw::inline_append_bytes(place, &[4, 5], 4),
                Err(CapacityExceeded)
            );
            assert_eq!(raw::inline_len(place), 3);
            bytes.assume_init()
        };
        assert_eq!(bytes, &[1u8, 2, 3]);
    }

    // The heap storage written through the raw functions holds what a `Vec`
    // holds: the typed list reads it, grows it, hands it to a `Vec` and takes
    // it back, and its drop releases every element's own allocation.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_heap_list_written_through_the_raw_functions_is_the_typed_list() {
        type Word = SceString<4, Heap>;
        type Words = BoundedList<Word, 3, Heap>;
        let element = core::alloc::Layout::new::<Word>();
        let mut list = core::mem::MaybeUninit::<Words>::uninit();
        let place = core::ptr::NonNull::from(&mut list).cast::<u8>();
        // SAFETY: `place` is the memory of a heap storage of `Word`s, written
        // empty before anything else.
        let list = unsafe {
            raw::heap_init(place, element);
            for word in ["ab", "cd"] {
                let slot = raw::heap_spare(place, element, 3).expect("room for three");
                slot.cast::<Word>()
                    .as_ptr()
                    .write(Word::from_text(word).expect("two bytes fit four"));
                raw::heap_commit(place);
            }
            assert_eq!(raw::heap_len(place), 2);
            list.assume_init()
        };
        assert_eq!(list.len(), 2);
        assert_eq!(list[1], "cd");
        let mut grown = list.clone();
        assert!(grown.push(Word::from_text("ef").expect("fits")).is_ok());
        assert_eq!(
            grown.push(Word::from_text("gh").expect("fits")),
            Err(CapacityExceeded)
        );
        let held = grown.into_vec();
        assert_eq!(held.len(), 3);
        let back = Words::try_from_vec(held).expect("three fit three");
        assert_eq!(back[2], "ef");

        let mut bytes = core::mem::MaybeUninit::<SceBytes<4, Heap>>::uninit();
        let place = core::ptr::NonNull::from(&mut bytes).cast::<u8>();
        // SAFETY: as above, a heap storage of bytes.
        let bytes = unsafe {
            raw::heap_init(place, core::alloc::Layout::new::<u8>());
            assert_eq!(raw::heap_append_bytes(place, &[1, 2], 4), Ok(()));
            assert_eq!(
                raw::heap_append_bytes(place, &[3, 4, 5], 4),
                Err(CapacityExceeded)
            );
            assert!(raw::heap_capacity(place) <= 4);
            bytes.assume_init()
        };
        assert_eq!(bytes, &[1u8, 2]);
    }
}
