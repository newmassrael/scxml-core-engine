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
//! never allocates; [`Heap`], grown as the collection fills and never past its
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
//! build. The `alloc` feature only says whether [`Heap`] exists.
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
pub mod map;

/// A decimal of declared precision and scale and its arithmetic
/// (docs/adr/0162, D12): `Decimal32<P, S>`, `Decimal64<P, S>` and
/// `Decimal128<P, S>`, the operations on them, and the exact arithmetic over
/// coefficients they call, proved by Verus. A generated unit names a decimal
/// by this path.
pub use sce_decimal as decimal;

/// A collection's storage on the heap ([`map::Heap`]), beside [`Inline`] in one
/// build.
#[cfg(feature = "alloc")]
pub use map::Heap;
pub use map::{
    BoundedMap, BoundedSet, FieldAtoms, FromSeed, Inline, KeyAtom, LendRefused, Lent, LentCell,
    LentIndexed, LentIndexedSlot, LentSlot, Linear, MapCursor, MapFound, MapKey, MapSeed, MapSeeds,
    MapSlot, MapStorage, PutOutcome, RecordAtoms, RemoveOutcome,
};

use list_storage::{ElementStore, TextStore};

/// Returned by `from_slice` / `push` / `extend_from_slice` when a copy would
/// exceed the bound `N` of its type, on every storage. Downstream runtimes map it
/// into their own error enum (e.g. the codec runtime's
/// `CodecError::TooManyElements`) via a `From` impl, so a generated
/// `try_into_owned` keeps threading one `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityExceeded;

/// Where a list, a byte string and a text keep their elements
/// (docs/adr/0086, section 16.3), a parameter of their type: [`Inline`], the
/// bound reserved in the value, or [`Heap`], grown as the value fills and never
/// past its bound. The markers are the map's ([`MapStorage`]), so one marker names
/// the storage of every collection a machine holds. Sealed: the bound is held
/// by the collections' own constructors, written once over what the two
/// storages give them, and no other storage can break what they rely on.
///
/// A marker is a plain value, `Copy`, `Debug` and compared by equality, so a
/// record or a union generic over its storage derives `Clone`, `Debug` and
/// `PartialEq` for every storage, the bound each derive puts on the parameter
/// being one every storage meets.
pub trait ListStorage:
    list_storage::Sealed + Sized + Copy + core::fmt::Debug + PartialEq + Eq
{
    /// The elements of a list of at most `N` values of `T`.
    #[doc(hidden)]
    type Elements<T, const N: usize>: ElementStore<T> + IntoIterator<Item = T>;
    /// The bytes of a text of at most `N` UTF-8 bytes.
    #[doc(hidden)]
    type Text<const N: usize>: TextStore;

    /// The empty list in this storage, its element and its bound taken from
    /// the place it is written into: what a generated unit that names its
    /// storage by one identifier (a machine's alias, an algorithm's type
    /// parameter) starts a list in, `<SceStorage as ListStorage>::empty_list()`,
    /// where neither the element nor the bound is spelled at the site.
    fn empty_list<T, const N: usize>() -> BoundedList<T, N, Self> {
        BoundedList::new()
    }
}

/// The bound reserved in the value, `heapless`'s inline vector and text: the
/// value never allocates, in every configuration of the crate's features.
impl ListStorage for Inline {
    type Elements<T, const N: usize> = heapless::Vec<T, N>;
    type Text<const N: usize> = heapless::String<N>;
}

/// Grown as the value fills, never past its bound, so a collection of a large
/// bound pays for what it holds: what an application processor's declared
/// large bound costs (docs/adr/0086, section 16.1, item 4).
#[cfg(feature = "alloc")]
impl ListStorage for Heap {
    type Elements<T, const N: usize> = alloc::vec::Vec<T>;
    type Text<const N: usize> = alloc::string::String;
}

/// What [`ListStorage`] is built from, out of reach outside this crate: the
/// operations a list and a text make on their storage once their bound has
/// admitted them.
mod list_storage {
    use super::CapacityExceeded;

    /// Implemented by [`super::Inline`] and [`super::Heap`] alone.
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
        /// The elements, in order.
        fn held(&self) -> &[T];
        /// Append `value`, refused where the storage holds no more.
        fn push_within(&mut self, value: T) -> Result<(), CapacityExceeded>;
        /// Hold no element, the storage kept.
        fn clear_all(&mut self);
        /// Room for `additional` more elements, never past `bound`, exactly.
        fn reserve_within(&mut self, additional: usize, bound: usize);
        /// Room for `additional` more elements before an append the bound has
        /// admitted, grown to twice the room held where that is more, never
        /// past `bound`.
        fn grow_for(&mut self, additional: usize, bound: usize);
        /// A copy of each element, in a storage of its own.
        fn duplicate(&self) -> Self
        where
            T: Clone;
    }

    impl<T, const N: usize> ElementStore<T> for heapless::Vec<T, N> {
        fn empty() -> Self {
            heapless::Vec::new()
        }
        fn held(&self) -> &[T] {
            self.as_slice()
        }
        fn push_within(&mut self, value: T) -> Result<(), CapacityExceeded> {
            self.push(value).map_err(|_| CapacityExceeded)
        }
        fn clear_all(&mut self) {
            self.clear();
        }
        // The `N` elements are inline from the start.
        fn reserve_within(&mut self, _additional: usize, _bound: usize) {}
        fn grow_for(&mut self, _additional: usize, _bound: usize) {}
        fn duplicate(&self) -> Self
        where
            T: Clone,
        {
            self.clone()
        }
    }

    #[cfg(feature = "alloc")]
    impl<T> ElementStore<T> for alloc::vec::Vec<T> {
        fn empty() -> Self {
            alloc::vec::Vec::new()
        }
        fn held(&self) -> &[T] {
            self.as_slice()
        }
        fn push_within(&mut self, value: T) -> Result<(), CapacityExceeded> {
            self.push(value);
            Ok(())
        }
        fn clear_all(&mut self) {
            self.clear();
        }
        fn reserve_within(&mut self, additional: usize, bound: usize) {
            let room = bound.saturating_sub(self.len());
            self.reserve_exact(additional.min(room));
        }
        fn grow_for(&mut self, additional: usize, bound: usize) {
            let needed = self.len().saturating_add(additional).min(bound);
            let held = self.capacity();
            if needed > held {
                let target = held.saturating_mul(2).clamp(needed, bound);
                self.reserve_exact(target - self.len());
            }
        }
        fn duplicate(&self) -> Self
        where
            T: Clone,
        {
            self.clone()
        }
    }

    /// The bytes of a text. Every append is one the text's bound has already
    /// admitted.
    pub trait TextStore: Sized + Clone {
        /// The empty text.
        fn empty() -> Self;
        /// The text.
        fn held(&self) -> &str;
        /// Append `text`, refused where the storage holds no more.
        fn push_within(&mut self, text: &str) -> Result<(), CapacityExceeded>;
    }

    impl<const N: usize> TextStore for heapless::String<N> {
        fn empty() -> Self {
            heapless::String::new()
        }
        fn held(&self) -> &str {
            self.as_str()
        }
        fn push_within(&mut self, text: &str) -> Result<(), CapacityExceeded> {
            self.push_str(text).map_err(|_| CapacityExceeded)
        }
    }

    #[cfg(feature = "alloc")]
    impl TextStore for alloc::string::String {
        fn empty() -> Self {
            alloc::string::String::new()
        }
        fn held(&self) -> &str {
            self.as_str()
        }
        fn push_within(&mut self, text: &str) -> Result<(), CapacityExceeded> {
            self.push_str(text);
            Ok(())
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

    /// The empty list.
    pub fn new() -> Self {
        Self(<S::Elements<T, N> as ElementStore<T>>::empty())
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
        self.0.push_within(value)
    }

    /// The elements, in order.
    pub fn as_slice(&self) -> &[T] {
        self.0.held()
    }

    /// Empty the list, the storage kept: what a statechart's `<sce:clear>` does
    /// to a list variable, which then takes up to `N` elements again, and what
    /// an algorithm does first to the destination its caller lends it
    /// (docs/adr/0082).
    pub fn clear(&mut self) {
        self.0.clear_all();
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
    /// Both hold at most `N`, so nothing is refused.
    pub fn map_each<U, R: ListStorage>(self, mut f: impl FnMut(T) -> U) -> BoundedList<U, N, R> {
        let mut list = BoundedList::<U, N, R>::with_capacity(self.as_slice().len());
        for item in self {
            // At most `N` elements, so no element is refused.
            if list.push(f(item)).is_err() {
                break;
            }
        }
        list
    }

    /// The same elements, at the same bound, in the storage `R` (docs/adr/0086,
    /// section 16.3, item 3): both hold at most `N`, so the conversion cannot
    /// fail. `From` between [`Inline`] and [`Heap`] is this.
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
        Self::try_from_iter(items.iter().cloned())
    }

    /// The elements of the array `items`, whose length `L` is part of its type
    /// and is judged against `N` at build time ([`Fits`]): a list of `L > N`
    /// does not compile, and one that fits is built whole, with no `Result`.
    /// What [`sce_bytes!`] builds a byte-string literal with.
    pub fn proven<const L: usize>(items: &[T; L]) -> Self {
        let () = Fits::<L, N>::OK;
        let mut list = Self::with_capacity(L);
        for item in items {
            // `L <= N` elements, so no push is refused.
            if list.push(item.clone()).is_err() {
                break;
            }
        }
        list
    }

    /// Append `items`, refused whole where the list would pass `N`: either every
    /// element is appended or none is. What an algorithm that writes a byte
    /// string into its caller's destination appends through (docs/adr/0082).
    /// Room for the whole slice is made before the first element is copied,
    /// so the append grows the list once rather than once per doubling.
    pub fn extend_from_slice(&mut self, items: &[T]) -> Result<(), CapacityExceeded> {
        if self.as_slice().len() + items.len() > N {
            return Err(CapacityExceeded);
        }
        self.0.grow_for(items.len(), N);
        for item in items {
            self.push(item.clone())?;
        }
        Ok(())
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
        Self::widened_map(from, T::clone)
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
        Ok(Self(items))
    }

    /// The elements, as a `Vec`, without copying them.
    pub fn into_vec(self) -> alloc::vec::Vec<T> {
        self.0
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
#[repr(transparent)]
pub struct SceString<const N: usize, S: ListStorage>(S::Text<N>);

impl<const N: usize, S: ListStorage> Clone for SceString<N, S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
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
        Self(<S::Text<N> as TextStore>::empty())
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
        if self.as_str().len() + text.len() > N {
            return Err(CapacityExceeded);
        }
        self.0.push_within(text)
    }

    /// Borrow the text.
    pub fn as_str(&self) -> &str {
        self.0.held()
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
    /// cannot fail. `From` between [`Inline`] and [`Heap`] is this.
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

/// The panic of [`SceString::within`], out of line and cold, so that each store
/// inlines a test and a call that takes no argument.
#[cold]
#[inline(never)]
fn bound_proven_at_build_was_not() -> ! {
    panic!("a text SCE proved within its place's bound at build time was not (docs/adr/0133)")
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
