// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Profile-portable owned storage shared by the codec runtime
//! (`sce-forge-runtime`), the statechart-emit runtime (`sce-rust-runtime`)
//! and every generated Rust unit, compiling on both the std/alloc and the
//! heap-free no_std profiles. It holds two families, apart on purpose:
//!
//! * **The language's value types** (docs/adr/0086, section 7.4): a text of at
//!   most `N` UTF-8 bytes, [`SceString`]; a byte string of at most `N` bytes,
//!   [`SceBytes`]; a list of at most `N` values of any type, [`BoundedList`].
//!   Each has one name, and its bound is hard on every profile: every
//!   constructor and every append refuses past `N`, so a value that exists is
//!   one of its type. Where an allocator is available the elements live on the
//!   heap, and inline (`heapless`) where none is; the storage decides where,
//!   never how many. A statechart's variables, records and payloads, a schema
//!   unit's fields and an algorithm's slots hold these. A map of at most `N`
//!   entries by key and a set of at most `N` keys, [`BoundedMap`] and
//!   [`BoundedSet`] (docs/adr/0108), are the [`map`] module's; where a map
//!   keeps its entries is a parameter of its type, [`Inline`], [`Heap`] or
//!   [`Linear`], or a run of memory its host lends, [`Lent`] or
//!   [`LentIndexed`] (docs/adr/0154), not a feature of the build. Every
//!   value of these types is ordered by one total comparison, the [`compare`]
//!   module's (docs/adr/0151, D2).
//! * **A codec's storage profiles** ([`HeapList`] / [`InlineList`],
//!   [`HeapStr`] / [`InlineStr`]): the containers a decoded frame of a protocol
//!   SCE does not own is held in, whose heap form's `N` is advisory, as the
//!   protocol's own bound is (docs/adr/0077, section 7). A codec's growable
//!   profile names `{ usize::MAX }`.
//!
//! The storage is generic over its element: [`HeapList`] / [`InlineList`]
//! hold any `T: Copy`, and the byte types are their `u8` instances. The
//! algorithm kind's `list<T>` buffers (SCE_FORGE.md §4.12) use the same two
//! types, so a byte buffer and a list of `int64` grow, bound and report
//! [`CapacityExceeded`] by one definition.
//!
//! `N` rides on the newtype rather than being erased to a bare `Vec<u8>`
//! alias under `alloc`: a hand-assembled owner (a codec encode-side builder,
//! or a typed-event inject caller) then infers the cap from the destination
//! field's type — `SceBytes::from_slice(&v)?` — instead of hardcoding it at
//! every call site (which would duplicate the `sce:max-size` source of
//! truth into consumer code).
//!
//! # The profile is a type, not a compilation mode
//!
//! [`HeapBytes`] (growable, `N` advisory) and [`InlineBytes`] (fixed `N`,
//! heap-free) are two *types*, both compiled whenever `alloc` is on, rather
//! than one name whose meaning flips with a `cfg`. A single binary therefore
//! holds both storage profiles at once: an application-processor path can
//! keep growable owned values while a real-time path in the same program
//! stores its values inline with a hard capacity. [`SceOwnedList`] names
//! whichever list profile is the *default* for the current build, so the
//! plain spelling stays correct on both tiers, and the no-alloc tier — where
//! `HeapBytes` does not exist at all — cannot accidentally name the growable
//! form.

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

/// A map's storage on the heap ([`map::Heap`]), beside [`Inline`] in one
/// build.
#[cfg(feature = "alloc")]
pub use map::Heap;
pub use map::{
    BoundedMap, BoundedSet, DefaultMapStorage, FieldAtoms, FromSeed, Inline, KeyAtom, LendRefused,
    Lent, LentCell, LentIndexed, LentIndexedSlot, LentSlot, Linear, MapCursor, MapFound, MapKey,
    MapSeed, MapSeeds, MapSlot, MapStorage, PutOutcome, RecordAtoms, RemoveOutcome,
};

/// Returned by `from_slice` / `push` / `extend_from_slice` when a copy would
/// exceed a fixed capacity `N`. The growable profile has no such bound and
/// never returns it. Downstream runtimes map it into their own error enum
/// (e.g. the codec runtime's `CodecError::TooManyElements`) via a `From` impl,
/// so a generated `try_into_owned` keeps threading one `?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapacityExceeded;

/// Growable owned sequence of `T`: wraps `Vec<T>`, so `N` is advisory — the
/// on-wire protocol caps no payload, and the application-processor profile
/// must not either. `N` still rides on the type so a downstream owned-builder
/// infers the cap from the field rather than hardcoding it, and so a value can
/// be transcoded into [`InlineList`] of the matching capacity.
///
/// Bytes are the `T = u8` case ([`HeapBytes`]); the algorithm kind's
/// `list<T>` locals and returns are every other fixed-width scalar. One
/// definition serves both, so the byte buffer and the list cannot drift in
/// how they grow, bound or report overflow.
///
/// No field names `N`: a const parameter needs none, and a marker of `[T; N]`
/// would be an array the compiler has to lay out to write debug info for the
/// type. `sce-forge-runtime`'s growable profile names `{ usize::MAX }`, which
/// no such array fits, so a build at full debug info would refuse it.
#[cfg(feature = "alloc")]
#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeapList<T, const N: usize>(alloc::vec::Vec<T>);

/// Fixed-capacity owned sequence of `T`: wraps `heapless::Vec<T, N>` (the C11
/// `T[N]` analog), so the value never allocates and `N` is a hard bound.
///
/// Compiled on every profile — including alongside [`HeapList`] under `alloc`
/// — so a heap-capable program can still hold values that are guaranteed not
/// to allocate.
#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InlineList<T, const N: usize>(heapless::Vec<T, N>);

/// Growable owned byte storage — [`HeapList`] of `u8`.
#[cfg(feature = "alloc")]
pub type HeapBytes<const N: usize> = HeapList<u8, N>;

/// Fixed-capacity owned byte storage — [`InlineList`] of `u8`.
pub type InlineBytes<const N: usize> = InlineList<u8, N>;

/// The list storage profile this build treats as the default, as
/// [`SceBytes`] is for bytes.
///
/// ⚠ Named `SceOwnedList`, not `SceList`: `sce-forge-runtime` re-exports this
/// crate's types and already defines a `SceList` TRAIT (its codec list
/// containers), so the shorter name would collide there.
#[cfg(feature = "alloc")]
pub type SceOwnedList<T, const N: usize> = HeapList<T, N>;
/// no-alloc build: the default list profile is the fixed-capacity form.
#[cfg(not(feature = "alloc"))]
pub type SceOwnedList<T, const N: usize> = InlineList<T, N>;

#[cfg(feature = "alloc")]
impl<T: Clone, const N: usize> HeapList<T, N> {
    /// Copy a borrowed `&[T]` view into the owned form. The heap copy is
    /// unbounded (`N` advisory), but the return stays a `Result` so a
    /// generated `try_into_owned` threads one `?` on every profile and the
    /// two profiles keep one call shape.
    pub fn from_slice(s: &[T]) -> Result<Self, CapacityExceeded> {
        Ok(Self(s.to_vec()))
    }

    /// Borrow the owned elements back as a slice — the projection an owned
    /// value's `as_borrowed` re-uses.
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }

    /// An empty buffer that grows on demand. Used by the algorithm kind's
    /// `<sce:var type="bytes" capacity="N">` and `type="list<T>"` locals to
    /// seed a buffer that `push` / `extend_from_slice` then fill.
    pub fn new() -> Self {
        Self(alloc::vec::Vec::new())
    }

    /// An empty buffer with room for `n` elements, at most `N`: [`Self::new`]
    /// followed by [`Self::reserve`].
    pub fn with_capacity(n: usize) -> Self {
        let mut list = Self::new();
        list.reserve(n);
        list
    }

    /// Make room for `additional` more elements in one allocation, never more
    /// than `N` minus what the buffer holds, so a reservation past the bound
    /// is cut to it. Exact, as `Vec::reserve_exact` is: what to call once with
    /// the longest output, which is what a generated algorithm does with its
    /// destination's bound before it writes (docs/adr/0082).
    pub fn reserve(&mut self, additional: usize) {
        let room = N.saturating_sub(self.0.len());
        self.0.reserve_exact(additional.min(room));
    }

    /// Empty the buffer and keep what it allocated. An algorithm that returns a
    /// list or bytes writes into a destination its caller holds
    /// (docs/adr/0082), empties it, and reserves its bound in it
    /// ([`Self::reserve`]): the first call allocates the bound once, and a
    /// caller that hands the same destination to every later call allocates no
    /// more.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Append one element. The heap form grows, so this never reports
    /// overflow; the `Result` matches [`InlineList::push`] so a generated
    /// buffer-building algorithm threads one `?` per append rather than
    /// branching on the allocator.
    pub fn push(&mut self, v: T) -> Result<(), CapacityExceeded> {
        self.0.push(v);
        Ok(())
    }

    /// Append a borrowed slice. Same contract as [`HeapList::push`].
    pub fn extend_from_slice(&mut self, s: &[T]) -> Result<(), CapacityExceeded> {
        self.0.extend_from_slice(s);
        Ok(())
    }
}

impl<T: Clone, const N: usize> InlineList<T, N> {
    /// Copy a borrowed `&[T]` view into the fixed-capacity form, raising
    /// [`CapacityExceeded`] past `N`.
    pub fn from_slice(s: &[T]) -> Result<Self, CapacityExceeded> {
        heapless::Vec::from_slice(s)
            .map(Self)
            .map_err(|_| CapacityExceeded)
    }

    /// Borrow the owned elements back as a slice — the projection an owned
    /// value's `as_borrowed` re-uses.
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }

    /// An empty buffer holding the fixed capacity `N` inline.
    pub fn new() -> Self {
        Self(heapless::Vec::new())
    }

    /// An empty buffer, the same as [`Self::new`]: the `N` elements are inline
    /// already. The heap form's call shape, so one generated call serves both.
    pub fn with_capacity(n: usize) -> Self {
        let _ = n;
        Self::new()
    }

    /// Nothing to do: the room for `N` elements is inline from the start. The
    /// heap form's call shape (`HeapList::reserve` under `alloc`), so a
    /// generated algorithm reserves its destination's bound on every profile.
    pub fn reserve(&mut self, additional: usize) {
        let _ = additional;
    }

    /// Empty the buffer. An algorithm that returns a list or bytes writes into a
    /// destination its caller holds (docs/adr/0082), and starts by emptying it:
    /// the `N` elements live where the caller put them, never in the
    /// algorithm's frame or in its return.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Append one element, raising [`CapacityExceeded`] once the fixed `N` is
    /// full — never silent truncation, never a panic.
    pub fn push(&mut self, v: T) -> Result<(), CapacityExceeded> {
        self.0.push(v).map_err(|_| CapacityExceeded)
    }

    /// Append a borrowed slice. Either the whole slice is appended or none is
    /// — the bound is checked before copying.
    pub fn extend_from_slice(&mut self, s: &[T]) -> Result<(), CapacityExceeded> {
        self.0.extend_from_slice(s).map_err(|_| CapacityExceeded)
    }
}

/// Byte-view parity surface, written once for both profiles so the growable
/// and fixed forms cannot drift apart in how they are read or compared.
///
/// `Deref<Target = [u8]>` gives `len()` / iteration / slicing; the `PartialEq`
/// arms let a consumer (or a generated round-trip sidecar) write
/// `assert_eq!(owned.payload, b"...")` and `owned.payload == &slice` without
/// an explicit `.as_slice()`. Only the reference forms are implemented —
/// those are what the sidecar (`b"..."` is `&[u8; M]`) and the owned
/// round-trip tests (`&[u8]`) actually consume.
macro_rules! byte_view_parity {
    ($storage:ident) => {
        impl<T, const N: usize> core::ops::Deref for $storage<T, N> {
            type Target = [T];
            fn deref(&self) -> &[T] {
                self.0.as_slice()
            }
        }

        // The storage's own slice view, as `Deref` reads it: the inherent
        // `as_slice` of a heap or inline list asks `T: Clone`, which equality
        // does not, so naming it here would resolve to another method.
        impl<T: PartialEq, const N: usize> PartialEq<&[T]> for $storage<T, N> {
            fn eq(&self, other: &&[T]) -> bool {
                self.0.as_slice() == *other
            }
        }

        impl<T: PartialEq, const N: usize, const M: usize> PartialEq<&[T; M]> for $storage<T, N> {
            fn eq(&self, other: &&[T; M]) -> bool {
                self.0.as_slice() == other.as_slice()
            }
        }
    };
}

#[cfg(feature = "alloc")]
byte_view_parity!(HeapList);
byte_view_parity!(InlineList);

// ── text containers ──────────────────────────────────────────────

/// Growable owned text storage of a codec's heap profile: wraps `String`, so
/// `N` is advisory, as a foreign protocol's own bound is. `N` still rides on
/// the type so a hand-assembled owned value infers the cap from the field it
/// is being placed in, and so the value can be transcoded into [`InlineStr`]
/// of the matching capacity. No field names `N`, for the reason [`HeapList`]
/// gives. A value of the language's `string[N]` is a [`SceString`] instead,
/// whose bound is hard.
#[cfg(feature = "alloc")]
#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeapStr<const N: usize>(alloc::string::String);

/// Fixed-capacity owned text storage: wraps `heapless::String<N>`, so the
/// value never allocates and `N` is a hard bound. Compiled on every profile,
/// including alongside [`HeapStr`].
#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InlineStr<const N: usize>(heapless::String<N>);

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

#[cfg(feature = "alloc")]
impl<const N: usize> HeapStr<N> {
    /// Copy a borrowed `&str` into owned storage. The heap copy is unbounded
    /// (`N` advisory); the `Result` matches [`InlineStr::from_text`] so one
    /// call shape serves both profiles.
    pub fn from_text(s: &str) -> Result<Self, CapacityExceeded> {
        Ok(Self(alloc::string::String::from(s)))
    }

    /// Borrow the owned text back as `&str`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Append `s`. The heap text grows (`N` advisory); the `Result` matches
    /// [`InlineStr::try_push_str`] so one call shape serves both profiles.
    pub fn try_push_str(&mut self, s: &str) -> Result<(), CapacityExceeded> {
        self.0.push_str(s);
        Ok(())
    }
}

impl<const N: usize> InlineStr<N> {
    /// Copy a borrowed `&str` into fixed-capacity storage, raising
    /// [`CapacityExceeded`] past `N` bytes.
    pub fn from_text(s: &str) -> Result<Self, CapacityExceeded> {
        heapless::String::try_from(s)
            .map(Self)
            .map_err(|_| CapacityExceeded)
    }

    /// Borrow the owned text back as `&str`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Append `s`, raising [`CapacityExceeded`] where the text would pass `N`
    /// bytes; the text is then as it was. What a reader that builds a text as
    /// it unescapes it writes through.
    pub fn try_push_str(&mut self, s: &str) -> Result<(), CapacityExceeded> {
        self.0.push_str(s).map_err(|_| CapacityExceeded)
    }
}

/// Text-view parity surface, written once for both profiles so the growable
/// and fixed forms cannot drift apart in how they are read or compared.
///
/// `Deref<Target = str>` gives the whole `&str` surface; the `PartialEq<&str>`
/// arm lets a consumer write `assert_eq!(owned.locator, "abc")` without an
/// explicit `.as_str()`. Only the `&str` form is implemented — string literals
/// are `&str`, and the unsized right-hand side has no consumer.
macro_rules! str_view_parity {
    ($storage:ident) => {
        impl<const N: usize> core::ops::Deref for $storage<N> {
            type Target = str;
            fn deref(&self) -> &str {
                self.0.as_str()
            }
        }

        impl<const N: usize> PartialEq<&str> for $storage<N> {
            fn eq(&self, other: &&str) -> bool {
                self.as_str() == *other
            }
        }

        /// The text itself, so a text is formatted (and concatenated by
        /// `format!`) as the `&str` it holds.
        impl<const N: usize> core::fmt::Display for $storage<N> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

#[cfg(feature = "alloc")]
str_view_parity!(HeapStr);
str_view_parity!(InlineStr);

// ── bounded values: the bound is part of the type on every profile ──────────

/// Where a [`BoundedList`] keeps its elements: a `Vec<T>` where an allocator is
/// available, and `heapless::Vec<T, N>`, `N` inline, where none is. The bound
/// is held by the list's constructors on both, so the storage only decides
/// where the elements live, never how many there may be.
#[cfg(feature = "alloc")]
type BoundedListStorage<T, const N: usize> = alloc::vec::Vec<T>;
#[cfg(not(feature = "alloc"))]
type BoundedListStorage<T, const N: usize> = heapless::Vec<T, N>;

/// A list of at most `N` elements of any `T`, `N` a hard bound on every profile
/// (docs/adr/0086, sections 5.4 and 7.4): the value of a `list<T>[N]` that a
/// host builds and hands to a typed send, and the place a Rust machine holds a
/// list in, a variable, a record's field and a payload's alike.
///
/// [`SceOwnedList`]'s `N` is advisory under `alloc`. Every constructor and every
/// append of this type refuses more than `N` elements instead, so a value that
/// exists is one of its type, and a copy into a place of a larger bound is a
/// conversion that cannot fail ([`Self::widened`]). A nested type is the
/// composition, `BoundedList<BoundedList<SceString<8>, 4>, 3>`, each level
/// holding its own bound.
#[repr(transparent)]
#[derive(Clone)]
pub struct BoundedList<T, const N: usize>(BoundedListStorage<T, N>);

/// Formatted as the elements are, `[1, 2]`: a machine logs a list as it logs
/// any value, and the bound is the type's, not the value's.
impl<T: core::fmt::Debug, const N: usize> core::fmt::Debug for BoundedList<T, N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.0.as_slice(), f)
    }
}

/// Two lists are equal when they hold equal elements in one order, whatever
/// their bounds: a machine compares a byte string it holds with one a payload
/// carried, each of its own bound.
impl<T: PartialEq<U>, U, const N: usize, const M: usize> PartialEq<BoundedList<U, M>>
    for BoundedList<T, N>
{
    fn eq(&self, other: &BoundedList<U, M>) -> bool {
        self.0.as_slice() == other.0.as_slice()
    }
}

impl<T: Eq, const N: usize> Eq for BoundedList<T, N> {}

/// A byte string of at most `N` bytes, `N` a hard bound on every profile
/// (docs/adr/0086, section 7.4): the one type of a `bytes[N]`, a [`BoundedList`]
/// of `u8`, so a byte string grows, bounds, widens and reports
/// [`CapacityExceeded`] as every list does. Inline without an allocator, on the
/// heap with one. A codec's frame keeps its own storage profiles
/// ([`HeapBytes`], [`InlineBytes`]).
pub type SceBytes<const N: usize> = BoundedList<u8, N>;

impl<T, const N: usize> BoundedList<T, N> {
    /// The bound the type declares.
    pub const CAPACITY: usize = N;

    /// The empty list.
    pub fn new() -> Self {
        Self(BoundedListStorage::<T, N>::new())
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
    /// destination's bound before it writes (docs/adr/0082). Without an
    /// allocator the `N` elements are inline already, and this does nothing.
    pub fn reserve(&mut self, additional: usize) {
        #[cfg(feature = "alloc")]
        {
            let room = N.saturating_sub(self.0.len());
            self.0.reserve_exact(additional.min(room));
        }
        #[cfg(not(feature = "alloc"))]
        {
            let _ = additional;
        }
    }

    /// Room for `additional` more elements, before an append the bound has
    /// already admitted: grown to twice what the list has room for when that
    /// is more, as a `Vec` grows, so a run of short appends is not one
    /// allocation each, and never past `N`, which no value of the type uses.
    /// Without an allocator the room is inline already.
    fn make_room(&mut self, additional: usize) {
        #[cfg(feature = "alloc")]
        {
            let needed = self.0.len().saturating_add(additional).min(N);
            let held = self.0.capacity();
            if needed > held {
                let target = held.saturating_mul(2).clamp(needed, N);
                self.0.reserve_exact(target - self.0.len());
            }
        }
        #[cfg(not(feature = "alloc"))]
        {
            let _ = additional;
        }
    }

    /// Append one element, refusing it once the list holds `N`; the list is then
    /// as it was.
    pub fn push(&mut self, value: T) -> Result<(), CapacityExceeded> {
        if self.0.len() >= N {
            return Err(CapacityExceeded);
        }
        #[cfg(feature = "alloc")]
        {
            self.0.push(value);
            Ok(())
        }
        #[cfg(not(feature = "alloc"))]
        {
            self.0.push(value).map_err(|_| CapacityExceeded)
        }
    }

    /// The elements, in order.
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }

    /// Empty the list. What a statechart's `<sce:clear>` does to a list
    /// variable, which then takes up to `N` elements again.
    pub fn clear(&mut self) {
        self.0.clear();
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
    /// one of `N`: the copy of a list into a place of a larger bound whose
    /// element is copied by a conversion of its own (a text into a larger
    /// bound). The fit is a build error where it does not hold ([`Fits`]), so
    /// nothing is refused.
    pub fn widened_map<U, const M: usize>(
        from: &BoundedList<U, M>,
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
}

impl<T: Clone, const N: usize> BoundedList<T, N> {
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
        if self.0.len() + items.len() > N {
            return Err(CapacityExceeded);
        }
        self.make_room(items.len());
        for item in items {
            self.push(item.clone())?;
        }
        Ok(())
    }

    /// The elements of a list of at most `M` elements, in one of `N`: the copy
    /// a machine makes of a list into a place of a larger bound, which its
    /// build proved the list fits (docs/adr/0086, sections 5.1 and 7.4). The
    /// fit is a build error where it does not hold ([`Fits`]).
    pub fn widened<const M: usize>(from: &BoundedList<T, M>) -> Self {
        Self::widened_map(from, T::clone)
    }
}

/// The elements, taken by value, in order: what a `<foreach>` walks, over a
/// copy of the list, so its body may change the list it walks.
#[cfg(feature = "alloc")]
impl<T, const N: usize> IntoIterator for BoundedList<T, N> {
    type Item = T;
    type IntoIter = <alloc::vec::Vec<T> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// The elements, taken by value, in order, as under `alloc`.
#[cfg(not(feature = "alloc"))]
impl<T, const N: usize> IntoIterator for BoundedList<T, N> {
    type Item = T;
    type IntoIter = <heapless::Vec<T, N> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(feature = "alloc")]
impl<T, const N: usize> BoundedList<T, N> {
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

impl<T, const N: usize> Default for BoundedList<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, T, const N: usize> IntoIterator for &'a BoundedList<T, N> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

byte_view_parity!(BoundedList);

/// Where a [`SceString`] keeps its bytes, as [`BoundedListStorage`] does.
#[cfg(feature = "alloc")]
type SceStringStorage<const N: usize> = alloc::string::String;
#[cfg(not(feature = "alloc"))]
type SceStringStorage<const N: usize> = heapless::String<N>;

/// A text of at most `N` UTF-8 bytes, `N` a hard bound on every profile
/// (docs/adr/0086, sections 5.4 and 7.4): the one type of a `string[N]`, held
/// by a machine's variables, records and payloads, a schema unit's fields, an
/// algorithm's slots and a value a host builds alike. The sibling of
/// [`BoundedList`] for text: every constructor and every append refuses past
/// `N`, so a text that exists is one of its type. A codec's frame keeps its own
/// storage profiles ([`HeapStr`], [`InlineStr`]).
#[repr(transparent)]
#[derive(Clone)]
pub struct SceString<const N: usize>(SceStringStorage<N>);

/// Formatted as the text is, `"abc"`: a machine logs a text as it logs any
/// value.
impl<const N: usize> core::fmt::Debug for SceString<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Two texts are equal when they hold the same bytes, whatever their bounds: a
/// machine compares a text it holds with one a payload carried, or with a
/// literal, each of its own bound.
impl<const N: usize, const M: usize> PartialEq<SceString<M>> for SceString<N> {
    fn eq(&self, other: &SceString<M>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> Eq for SceString<N> {}

impl<const N: usize> PartialEq<str> for SceString<N> {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl<const N: usize> PartialEq<SceString<N>> for str {
    fn eq(&self, other: &SceString<N>) -> bool {
        self == other.as_str()
    }
}

impl<const N: usize> PartialEq<SceString<N>> for &str {
    fn eq(&self, other: &SceString<N>) -> bool {
        *self == other.as_str()
    }
}

/// A text lent where it is held, beside one held: a walk of a map lends its
/// body each text key and value where the map holds it (docs/adr/0108, D6),
/// and the body compares it with a text of its own as it compares two texts.
impl<const N: usize, const M: usize> PartialEq<SceString<M>> for &SceString<N> {
    fn eq(&self, other: &SceString<M>) -> bool {
        self.as_str() == other.as_str()
    }
}

/// ... and a text held beside one lent.
impl<const N: usize, const M: usize> PartialEq<&SceString<M>> for SceString<N> {
    fn eq(&self, other: &&SceString<M>) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
impl<const N: usize> PartialEq<alloc::string::String> for SceString<N> {
    fn eq(&self, other: &alloc::string::String) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
impl<const N: usize> PartialEq<SceString<N>> for alloc::string::String {
    fn eq(&self, other: &SceString<N>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> SceString<N> {
    /// The bound the type declares, in UTF-8 bytes.
    pub const CAPACITY: usize = N;

    /// The empty text.
    pub fn new() -> Self {
        Self(SceStringStorage::<N>::new())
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
        if self.0.len() + text.len() > N {
            return Err(CapacityExceeded);
        }
        #[cfg(feature = "alloc")]
        {
            self.0.push_str(text);
            Ok(())
        }
        #[cfg(not(feature = "alloc"))]
        {
            self.0.push_str(text).map_err(|_| CapacityExceeded)
        }
    }

    /// Borrow the text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The text of a text of at most `M` bytes, in one of `N`. The fit is a
    /// build error where it does not hold ([`Fits`]), so the copy is whole and
    /// never refused.
    pub fn widened<const M: usize>(from: &SceString<M>) -> Self {
        let () = Fits::<M, N>::OK;
        Self::proven_text(from.as_str())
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

/// The panic of [`SceString::within`], out of line and cold, so that each store
/// inlines a test and a call that takes no argument.
#[cold]
#[inline(never)]
fn bound_proven_at_build_was_not() -> ! {
    panic!("a text SCE proved within its place's bound at build time was not (docs/adr/0133)")
}

impl<const N: usize> Default for SceString<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// The UTF-8 bytes of the text: what a test of a text against a regular language reads
/// (docs/adr/0149, D1), as it reads a `&str` or a `String`.
impl<const N: usize> AsRef<[u8]> for SceString<N> {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}

/// A text parsed from its own spelling, refused past `N` bytes as
/// [`SceString::from_text`] refuses it: what a host-run request's text field is
/// read back as, through the one `parse` every field of the request takes.
impl<const N: usize> core::str::FromStr for SceString<N> {
    type Err = CapacityExceeded;

    fn from_str(text: &str) -> Result<Self, CapacityExceeded> {
        Self::from_text(text)
    }
}

str_view_parity!(SceString);

/// A text ([`SceString`]) written as a literal, in a buffer of `$n` bytes. The
/// literal's length against `$n` is judged at build time, so a literal that
/// does not fit is a compile error where it is written and the value needs no
/// `Result`.
#[macro_export]
macro_rules! sce_text {
    ($n:expr, $lit:literal) => {{
        const _: () = $crate::Fits::<{ $lit.len() }, { $n }>::OK;
        $crate::SceString::<{ $n }>::proven::<{ $lit.len() }>($lit)
    }};
}

/// A byte string ([`SceBytes`]) written as a byte-string literal, in a buffer
/// of `$n` bytes: the literal's length is part of its type (`&[u8; L]`) and is
/// judged against `$n` at build time, so a literal that does not fit is a
/// compile error where it is written and the value needs no `Result`.
#[macro_export]
macro_rules! sce_bytes {
    ($n:expr, $lit:literal) => {{
        const _: () = $crate::Fits::<{ $lit.len() }, { $n }>::OK;
        $crate::SceBytes::<{ $n }>::proven($lit)
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_is_empty_then_push_fills() {
        let mut b = SceBytes::<4>::new();
        assert_eq!(b.as_slice(), &[] as &[u8]);
        assert!(b.push(1).is_ok());
        assert!(b.push(2).is_ok());
        assert_eq!(b.as_slice(), &[1u8, 2]);
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn extend_from_slice_appends_in_order() {
        let mut b = SceBytes::<8>::new();
        assert!(b.extend_from_slice(&[1, 2, 3]).is_ok());
        assert!(b.push(4).is_ok());
        assert!(b.extend_from_slice(&[5, 6]).is_ok());
        assert_eq!(b.as_slice(), &[1u8, 2, 3, 4, 5, 6]);
    }

    // The fixed-capacity profile is a hard bound on EVERY build, not only on
    // the heap-free tier: naming `InlineBytes` under `alloc` must still refuse
    // to grow. This is the guarantee a cfg-switched single type cannot give.
    #[test]
    fn inline_profile_is_bounded_even_where_heap_exists() {
        let mut b = InlineBytes::<2>::new();
        assert!(b.push(1).is_ok());
        assert!(b.push(2).is_ok());
        assert_eq!(b.push(3), Err(CapacityExceeded));
        assert_eq!(b.as_slice(), &[1u8, 2]);
    }

    #[test]
    fn inline_extend_past_capacity_is_atomic() {
        let mut b = InlineBytes::<3>::new();
        assert!(b.push(9).is_ok());
        // Three more would exceed N=3 — heapless rejects without partial copy.
        assert_eq!(b.extend_from_slice(&[1, 2, 3]), Err(CapacityExceeded));
        assert_eq!(b.as_slice(), &[9u8]);
    }

    #[test]
    fn inline_from_slice_rejects_past_capacity() {
        assert!(InlineBytes::<3>::from_slice(&[1, 2, 3]).is_ok());
        assert_eq!(
            InlineBytes::<3>::from_slice(&[1, 2, 3, 4]),
            Err(CapacityExceeded)
        );
    }

    // alloc profile: `N` is advisory; the growable form passes it without error.
    #[cfg(feature = "alloc")]
    #[test]
    fn heap_profile_is_unbounded() {
        let mut b = HeapBytes::<2>::new();
        for i in 0..10u8 {
            assert!(b.push(i).is_ok());
        }
        assert_eq!(b.len(), 10);
        assert!(HeapBytes::<2>::from_slice(&[0; 64]).is_ok());
    }

    // A list of a wider element obeys the same bound as bytes: the fixed
    // profile refuses past `N` and keeps what it had, the default profile
    // holds the values in order. Bytes are one instance of this type, so the
    // two cannot come to disagree about overflow.
    #[test]
    fn a_list_of_i64_is_bounded_like_bytes() {
        let mut inline = InlineList::<i64, 2>::new();
        assert!(inline.push(-5).is_ok());
        assert!(inline.push(5_000_000_001).is_ok());
        assert_eq!(inline.push(0), Err(CapacityExceeded));
        assert_eq!(inline.as_slice(), &[-5i64, 5_000_000_001]);

        let mut default = SceOwnedList::<i64, 4>::new();
        assert!(default.extend_from_slice(&[1, -2, 3]).is_ok());
        assert_eq!(default, &[1i64, -2, 3]);
    }

    // The fixed text profile of a codec refuses past its bound on every build
    // and keeps nothing.
    #[test]
    fn inline_text_is_bounded_and_from_text_reports_it() {
        assert_eq!(InlineStr::<3>::from_text("abc").unwrap().as_str(), "abc");
        assert_eq!(InlineStr::<3>::from_text("abcd"), Err(CapacityExceeded));
    }

    // A codec's heap text keeps its protocol's advisory bound, apart from the
    // language's text, whose bound is hard on this profile too.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_codec_heap_text_is_advisory_and_the_language_text_is_not() {
        assert!(HeapStr::<2>::from_text("far past two").is_ok());
        assert_eq!(
            SceString::<2>::from_text("far past two"),
            Err(CapacityExceeded)
        );
        assert_eq!(SceBytes::<2>::from_slice(&[1, 2, 3]), Err(CapacityExceeded));
    }

    // A literal is built whole by the macro of its type, its length judged at
    // build time, a text's in UTF-8 bytes and a byte string's in bytes; one at
    // the bound fits exactly.
    #[test]
    fn a_literal_is_built_whole_at_its_bound() {
        assert_eq!(sce_text!(4, "ab"), "ab");
        assert_eq!(sce_text!(3, "aé"), "aé");
        assert_eq!(sce_bytes!(2, b"ab"), b"ab");
        assert_eq!(sce_bytes!(8, b""), &[] as &[u8]);
    }

    // A text widens into a buffer at least as large, by type; the literal macro
    // judges its own length against the bound before the program runs.
    #[test]
    fn a_text_widens_and_a_literal_is_judged_at_build_time() {
        let small = sce_text!(4, "abcd");
        let wide = SceString::<9>::widened(&small);
        assert_eq!(wide, "abcd");
        assert_eq!(sce_text!(2, "é"), "é");
    }

    // A bounded list refuses past its bound through every constructor, on the
    // profile this test runs under whichever it is: the bound is the type's, not
    // the storage's.
    #[test]
    fn a_bounded_list_refuses_past_its_bound_through_every_constructor() {
        assert_eq!(BoundedList::<u8, 2>::CAPACITY, 2);
        let full = BoundedList::<u8, 2>::from_slice(&[1, 2]).expect("two fit two");
        assert_eq!(full.as_slice(), &[1u8, 2]);
        assert_eq!(
            BoundedList::<u8, 2>::from_slice(&[1, 2, 3]),
            Err(CapacityExceeded)
        );
        assert_eq!(
            BoundedList::<u8, 2>::try_from_iter([1u8, 2, 3]),
            Err(CapacityExceeded)
        );
        let mut grown = BoundedList::<u8, 2>::new();
        assert!(grown.push(7).is_ok());
        assert!(grown.push(8).is_ok());
        assert_eq!(grown.push(9), Err(CapacityExceeded));
        assert_eq!(grown, &[7u8, 8]);
        let mut one = BoundedList::<u8, 1>::default();
        assert!(one.is_empty());
        assert!(one.push(1).is_ok());
        assert_eq!(one.push(2), Err(CapacityExceeded));
    }

    // Under `alloc` a list is taken from a `Vec` without a copy and handed back
    // as one, the bound held on the way in.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_bounded_list_takes_a_vec_within_its_bound_and_gives_it_back() {
        let list =
            BoundedList::<i64, 3>::try_from_vec(alloc::vec![-1, 0, 1]).expect("three fit three");
        assert_eq!(list.into_vec(), alloc::vec![-1i64, 0, 1]);
        assert_eq!(
            BoundedList::<i64, 3>::try_from_vec(alloc::vec![0; 4]),
            Err(CapacityExceeded)
        );
    }

    // A text counts UTF-8 bytes, refuses past its bound whole and keeps what it
    // held when an append would pass it, on whichever profile this runs under.
    #[test]
    fn a_text_refuses_past_its_bound_in_bytes() {
        assert_eq!(SceString::<4>::from_text("abcd").expect("fits"), "abcd");
        assert_eq!(SceString::<4>::from_text("abcde"), Err(CapacityExceeded));
        // `é` is two bytes: three characters, five bytes.
        assert_eq!(SceString::<4>::from_text("aéé"), Err(CapacityExceeded));
        let mut text = SceString::<3>::new();
        assert!(text.try_push_str("ab").is_ok());
        assert_eq!(text.try_push_str("cd"), Err(CapacityExceeded));
        assert_eq!(text.as_str(), "ab");
        assert_eq!(SceString::<3>::CAPACITY, 3);
        assert!(SceString::<1>::default().is_empty());
        // Parsed as it is copied: refused past the bound, whole within it.
        assert_eq!("ab".parse::<SceString<2>>().as_deref(), Ok("ab"));
        assert_eq!("abc".parse::<SceString<2>>(), Err(CapacityExceeded));
    }

    // A nested type is the composition, and each level holds its own bound: an
    // inner list past its bound cannot be built, so an outer list of them holds
    // none.
    #[test]
    fn a_nested_bounded_type_holds_each_bound_at_its_own_level() {
        type Tags = BoundedList<SceString<8>, 4>;
        let tag = SceString::<8>::from_text("eight888").expect("eight bytes fit eight");
        assert_eq!(
            SceString::<8>::from_text("nine99999"),
            Err(CapacityExceeded)
        );
        let tags = Tags::from_slice(&[tag.clone(), tag.clone()]).expect("two fit four");
        assert_eq!(
            Tags::try_from_iter((0..5).map(|_| tag.clone())),
            Err(CapacityExceeded)
        );
        let mut items = BoundedList::<Tags, 3>::new();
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
    // element, on whichever profile this test runs under: the copy a machine
    // makes of a value its build proved to fit.
    #[test]
    fn a_list_widens_into_a_larger_bound_whole_or_element_by_element() {
        let small = BoundedList::<u8, 2>::from_slice(&[1, 2]).expect("two fit two");
        let wide = BoundedList::<u8, 4>::widened(&small);
        assert_eq!(wide, &[1u8, 2]);
        assert_eq!(wide.len(), 2);
        let mut room = wide.clone();
        assert!(room.push(3).is_ok());
        assert!(room.push(4).is_ok());
        assert_eq!(room.push(5), Err(CapacityExceeded));

        let words = BoundedList::<SceString<4>, 2>::try_from_iter([
            SceString::<4>::from_text("ab").expect("fits"),
            SceString::<4>::from_text("abcd").expect("fits"),
        ])
        .expect("two fit two");
        let wider = BoundedList::<SceString<8>, 3>::widened_map(&words, SceString::<8>::widened);
        assert_eq!(wider.len(), 2);
        assert_eq!(wider[0], "ab");
        assert_eq!(wider[1], "abcd");
    }

    // A list is walked by value, in order, and emptied whole; emptied, it takes
    // its bound again.
    #[test]
    fn a_list_is_walked_by_value_and_cleared() {
        let mut list = BoundedList::<i64, 3>::from_slice(&[-1, 0, 1]).expect("three fit three");
        let mut walked = BoundedList::<i64, 3>::new();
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
        let made = SceBytes::<128>::with_capacity(128);
        let mut given = SceBytes::<128>::new();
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

        let mut owned = SceOwnedList::<i64, 64>::new();
        owned.reserve(64);
        let reserved = owned.0.capacity();
        assert!(reserved >= 64);
        for i in 0..64i64 {
            assert!(owned.push(i).is_ok());
        }
        assert_eq!(owned.0.capacity(), reserved);
        let made = HeapBytes::<32>::with_capacity(32);
        assert!(made.0.capacity() >= 32);
    }

    // A reservation is cut to what the bound leaves, on the language's list and
    // on a codec's heap list alike, however much is asked for.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_reservation_never_passes_the_bound() {
        assert!(SceBytes::<16>::with_capacity(1000).0.capacity() <= 16);
        let mut list = SceBytes::<16>::new();
        assert!(list.extend_from_slice(&[1; 10]).is_ok());
        list.reserve(1000);
        assert!(list.0.capacity() >= 16);
        assert!(list.0.capacity() <= 16);
        list.reserve(usize::MAX);
        assert!(list.0.capacity() <= 16);
        assert_eq!(list, &[1u8; 10]);

        assert!(HeapList::<i64, 16>::with_capacity(1000).0.capacity() <= 16);
        let mut owned = HeapList::<i64, 16>::with_capacity(4);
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
        let mut fresh = SceBytes::<128>::new();
        assert!(fresh.extend_from_slice(&[7; 65]).is_ok());
        assert!(fresh.0.capacity() >= 65);
        assert!(fresh.0.capacity() < 128);

        let mut near = SceBytes::<100>::new();
        for i in 0..60u8 {
            assert!(near.push(i).is_ok());
        }
        assert!(near.extend_from_slice(&[0; 30]).is_ok());
        assert!(near.0.capacity() <= 100);
        assert!(near.extend_from_slice(&[0; 10]).is_ok());
        assert_eq!(near.len(), 100);
        assert!(near.0.capacity() <= 100);

        let built = BoundedList::<i64, 64>::from_slice(&[0; 33]).expect("33 fit 64");
        assert!(built.0.capacity() >= 33);
        assert!(built.0.capacity() < 64);
    }

    // The inline profile has its room from the start: a reservation, past the
    // bound or not, leaves the list as it was, and the bound still refuses. The
    // language's list is checked on whichever profile this test runs under.
    #[test]
    fn a_reservation_on_an_inline_list_changes_nothing() {
        let mut inline = InlineList::<u8, 4>::with_capacity(100);
        inline.reserve(100);
        assert!(inline.is_empty());
        assert_eq!(inline.0.capacity(), 4);
        assert!(inline.extend_from_slice(&[1, 2, 3, 4]).is_ok());
        inline.reserve(1);
        assert_eq!(inline.push(5), Err(CapacityExceeded));
        assert_eq!(inline, &[1u8, 2, 3, 4]);

        let mut bounded = BoundedList::<u8, 4>::with_capacity(100);
        bounded.reserve(usize::MAX);
        assert!(bounded.is_empty());
        assert!(bounded.extend_from_slice(&[1, 2, 3, 4]).is_ok());
        bounded.reserve(usize::MAX);
        assert_eq!(bounded.push(5), Err(CapacityExceeded));
        assert_eq!(bounded, &[1u8, 2, 3, 4]);

        let mut default = SceOwnedList::<i64, 2>::with_capacity(2);
        default.reserve(2);
        assert!(default.extend_from_slice(&[-1, 1]).is_ok());
        assert_eq!(default, &[-1i64, 1]);
    }

    // A byte string widens into a larger bound by type, and an append past its
    // bound is refused whole.
    #[test]
    fn a_byte_string_widens_and_refuses_an_append_past_its_bound_whole() {
        let small = SceBytes::<2>::from_slice(&[0, 255]).expect("two fit two");
        let mut wide = SceBytes::<4>::widened(&small);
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
        let short = SceString::<4>::from_text("ab").expect("fits");
        let long = SceString::<8>::from_text("ab").expect("fits");
        assert!(short == long);
        assert!("ab" == short);
        assert!(short == *"ab");
        assert!(short != SceString::<8>::from_text("abc").expect("fits"));
        let small = SceBytes::<2>::from_slice(&[1, 2]).expect("fits");
        let wide = SceBytes::<4>::from_slice(&[1, 2]).expect("fits");
        assert!(small == wide);
        assert!(sce_bytes!(4, b"\x01\x02") == small);
        use core::fmt::Write;
        let mut out = heapless::String::<32>::new();
        assert!(write!(out, "{short:?} {small:?}").is_ok());
        assert_eq!(out.as_str(), "\"ab\" [1, 2]");
    }

    // A list of values that are not `Copy` compares with a slice and an array
    // of them, as a list of numbers does.
    #[test]
    fn a_list_of_texts_compares_with_a_slice() {
        let tag = SceString::<4>::from_text("ab").expect("fits");
        let list = BoundedList::<SceString<4>, 2>::from_slice(core::slice::from_ref(&tag))
            .expect("one fits two");
        assert_eq!(list, core::slice::from_ref(&tag));
        assert!(list == &[tag][..]);
    }

    // A text is formatted as the text it holds, on every text type.
    #[test]
    fn a_text_is_formatted_as_what_it_holds() {
        use core::fmt::Write;
        let mut out = heapless::String::<16>::new();
        let text = SceString::<4>::from_text("ab").expect("fits");
        let inline = InlineStr::<4>::from_text("cd").expect("fits");
        let accented = SceString::<4>::from_text("é").expect("fits");
        assert!(write!(out, "{text}{inline}{accented}").is_ok());
        assert_eq!(out.as_str(), "abcdé");
    }

    // docs/adr/0133: a text the build proved within its place's bound is stored
    // whole with no `Result`, as the checked constructor stores one that fits.
    #[test]
    fn a_text_proven_to_fit_is_stored_whole() {
        let proven = SceString::<8>::within::<4>("abcd");
        assert_eq!(proven, SceString::<8>::from_text("abcd").expect("fits"));
        assert_eq!(SceString::<4>::within::<0>("").as_str(), "");
    }

    // ... and a text that breaks the proof stops the program, never cut to fit.
    #[test]
    #[should_panic(expected = "proved within its place's bound")]
    fn a_text_that_breaks_its_proof_stops_the_program() {
        let _ = SceString::<2>::within::<2>("abc");
    }

    // Both profiles coexist in one binary and carry the same bytes — the
    // property that makes a per-use-site storage choice possible at all.
    #[cfg(feature = "alloc")]
    #[test]
    fn both_profiles_coexist_over_the_same_payload() {
        let payload: &[u8] = b"same wire bytes";
        let heap = HeapBytes::<32>::from_slice(payload).unwrap();
        let inline = InlineBytes::<32>::from_slice(payload).unwrap();
        assert_eq!(heap.as_slice(), inline.as_slice());
        assert_eq!(heap, payload);
        assert_eq!(inline, payload);
    }
}
