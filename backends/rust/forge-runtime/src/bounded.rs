// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Lists of at most a bound (docs/adr/0065 §6 R2).
//!
//! A codec's list holds at most its `sce:max-count`, a chain at most its
//! `max-depth`: the count field or the chain's continuation bit cannot say more,
//! and the decoder refuses more. A list with more entries has no frame. These
//! types hold a list together with the fact that it has no more entries than its
//! bound, so a source made of them cannot present a list the encode would have to
//! refuse.
//!
//! [`Bounded`] holds a list in memory (a slice, a profile's owned list, a
//! view's list over bytes) and is checked once, by [`Bounded::new`].
//! [`BoundedIter`] is what a codec's source interface returns: the entries in
//! order with their count, which the codec writes as the count field or reads
//! for each entry's continuation bit, and does not count again.
//!
//! The bound is a property of the wire, not of where the entries are kept, so it
//! is a type of its own and the storage profiles stay what they are: a heap
//! profile's list grows past its declared capacity, and the bound that keeps it
//! encodable is this type around it.
//!
//! A codec's `bytes` and `string` fields are bounded the same way, counted in
//! bytes (docs/adr/0077 §3): [`Bytes`] and [`Text`] are names for a [`Bounded`]
//! slice or `str`, and an owned buffer is held through [`Bounded::from_buf`] or
//! [`Bounded::from_str_buf`]. A source presents a `bytes` field as a [`ByteRun`],
//! its bytes as a run of slices, bounded by the bytes they hold together
//! (docs/adr/0171, decision 7): one slice, or several held as a
//! [`FrameRun`](crate::table::FrameRun), laid out or walked (docs/adr/0204).
//! It presents a `string` field as a [`TextRun`], the same run whose bytes are
//! UTF-8: one text, or the pieces a sender gathers it from held as a
//! [`FrameTextRun`](crate::table::FrameTextRun), bounded by their sum
//! (docs/adr/0180, amendment of 2026-12-17).

use core::ops::Deref;

use crate::array_sink::ArraySink;
use crate::storage::{HeldList, SceList};
use crate::table::{OnBytes, RunForm, RunWalk};
use crate::view::{ListIter, ListView, ListWalk};

/// A list a [`Bounded`] can hold: its entries in order, and how many there are.
pub trait Entries {
    /// The entries in order, as many as [`Self::entry_count`] says, which the
    /// walk reports as its own length: a codec writes the count it reads from
    /// the walk it then writes. Walking a clone of it gives the same entries
    /// again. A list whose walk does not count its entries by construction walks
    /// them through [`CountedEntries`].
    type Iter<'s>: ExactSizeIterator + Clone
    where
        Self: 's;

    /// How many entries the list holds.
    fn entry_count(&self) -> usize;

    /// The entries, from the first.
    fn entries(&self) -> Self::Iter<'_>;
}

impl<'a, T> Entries for &'a [T] {
    type Iter<'s>
        = core::slice::Iter<'a, T>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.iter()
    }
}

#[cfg(feature = "alloc")]
impl<T> Entries for alloc::vec::Vec<T> {
    type Iter<'s>
        = core::slice::Iter<'s, T>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.iter()
    }
}

impl<T, const N: usize, S: sce_portable_bytes::ListStorage> Entries
    for sce_portable_bytes::BoundedList<T, N, S>
{
    type Iter<'s>
        = core::slice::Iter<'s, T>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.as_slice().len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.as_slice().iter()
    }
}

/// A run a frame or a sender lends counts its entries: a byte string of a
/// frame its bytes (docs/adr/0180, D2).
impl<'a, T> Entries for crate::table::FrameSlice<'a, T> {
    type Iter<'s>
        = core::slice::Iter<'a, T>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.as_slice().iter()
    }
}

/// A text of a frame counts the UTF-8 bytes the wire carries, as `&str` does.
impl<'a> Entries for crate::table::FrameText<'a> {
    type Iter<'s>
        = core::str::Bytes<'a>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.as_str().len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.as_str().bytes()
    }
}

/// A view's walk reads each entry again from the frame's bytes and ends where a
/// read is refused, so it is held to the count the view's scan found.
impl<'a, W: ListWalk<K>, const K: usize> Entries for ListView<'a, W, K> {
    type Iter<'s>
        = CountedEntries<ListIter<'a, W, K>>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        CountedEntries::of(self.iter(), self.len())
    }
}

/// A list `L` of at most `MAX` entries and at least `MIN`.
///
/// The only ways to hold one are [`Self::new`], which counts the entries, and the
/// conversions whose source cannot hold more than `MAX` nor fewer than `MIN`,
/// which the build checks. It reads as the list it holds ([`Deref`]); it has no
/// mutable access, so its entries cannot leave the bounds once it is made.
///
/// `MIN` is none for every list but a chain closed by an entry flag, which is one
/// entry or more (docs/adr/0065 §6 R7), so a list type that does not name it
/// reads as before.
///
/// It is `#[repr(transparent)]` over its list, so a table states it as the
/// list it holds (docs/adr/0180, D2).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Bounded<L, const MAX: usize, const MIN: usize = 0>(L);

impl<L: core::fmt::Debug, const MAX: usize, const MIN: usize> core::fmt::Debug
    for Bounded<L, MAX, MIN>
{
    /// The list as it prints: the bound is a fact about it, not more of it, so a
    /// value holding a `Bounded` prints as one holding the list does.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl<L: Entries, const MAX: usize, const MIN: usize> Bounded<L, MAX, MIN> {
    /// `list` as a list of at most `MAX` entries and at least `MIN`, or `None`
    /// when it holds more or fewer.
    pub fn new(list: L) -> Option<Self> {
        if (MIN..=MAX).contains(&list.entry_count()) {
            Some(Self(list))
        } else {
            None
        }
    }

    /// The entries in order, with their count: the length of their own walk.
    pub fn iter(&self) -> BoundedIter<L::Iter<'_>, MAX, MIN> {
        BoundedIter {
            iter: self.0.entries(),
        }
    }

    /// How many entries the list holds, at most `MAX` and at least `MIN`.
    pub fn len(&self) -> usize {
        self.0.entry_count()
    }

    /// Whether the list holds no entry.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<L: Entries, const MAX: usize, const MIN: usize> Bounded<L, MAX, MIN> {
    /// The entries of a storage profile's owned list, with their count.
    ///
    /// [`Self::iter`] over a profile's list `S::List<T, N>` names its entries as
    /// the profile's iterator yields them, which a generic owned form cannot read
    /// as `&T`; this reads them through [`crate::storage::SceList::as_slice`]. The
    /// count is the slice's own length, so the count and the entries a codec
    /// writes are one slice's; a profile's slice is the list [`Self::new`]
    /// counted, so the count is the one it held to the bounds.
    pub fn list_iter<T>(&self) -> BoundedIter<core::slice::Iter<'_, T>, MAX, MIN>
    where
        L: crate::storage::SceList<T>,
    {
        BoundedIter {
            iter: self.0.as_slice().iter(),
        }
    }
}

impl<L: EmptyRun, const MAX: usize> Bounded<L, MAX> {
    /// The run of nothing, inside every bound whose fewest is none: what the
    /// parts of a chain placed by identity forward where they forward nothing
    /// (docs/adr/0199, D7), and what the least value of a codec's parts holds
    /// where a list, a byte string or a text may be empty (`{Codec}Parts::VACANT`,
    /// docs/adr/0180, D5). A constant, so a value made of it is one.
    pub const fn empty() -> Self {
        Self(L::EMPTY)
    }
}

/// A run of entries, of bytes or of text a codec's parts lend, made empty in a
/// constant: what [`Bounded::empty`] holds.
pub trait EmptyRun: Sized {
    /// The run of nothing.
    const EMPTY: Self;
}

impl<T> EmptyRun for crate::table::FrameSlice<'_, T> {
    const EMPTY: Self = crate::table::FrameSlice::empty();
}

impl EmptyRun for crate::table::FrameRun<'_> {
    const EMPTY: Self = crate::table::FrameRun::empty();
}

impl EmptyRun for crate::table::FrameText<'_> {
    const EMPTY: Self = crate::table::FrameText::new("");
}

impl EmptyRun for crate::table::FrameTextRun<'_> {
    const EMPTY: Self = crate::table::FrameTextRun::empty();
}

impl<L, const MAX: usize, const MIN: usize> Bounded<L, MAX, MIN> {
    /// The list. Named so that it leaves the list's own `get(index)` reachable
    /// through [`Deref`].
    pub fn inner(&self) -> &L {
        &self.0
    }

    /// The list, without its bound.
    pub fn into_inner(self) -> L {
        self.0
    }
}

impl<L, const MAX: usize, const MIN: usize> Deref for Bounded<L, MAX, MIN> {
    type Target = L;

    fn deref(&self) -> &L {
        &self.0
    }
}

/// A list a bounded value's default is made of: the fewest entries it may
/// hold, each the entry's own default. A list of none is empty, a list of one
/// entry or more holds one (docs/adr/0065 §6 R7), and a byte string of an exact
/// length holds that many zeros (docs/adr/0077 §3), so the default value of a
/// codec that holds any of them is a frame its decode reads back.
pub trait Fewest: Sized {
    /// The list of `MIN` entries. A list that cannot hold `MIN` entries is
    /// refused when the build reaches it.
    fn fewest<const MIN: usize>() -> Self;
}

impl<L: Fewest, const MAX: usize, const MIN: usize> Default for Bounded<L, MAX, MIN> {
    /// The fewest entries the bounds admit ([`Fewest`]).
    fn default() -> Self {
        const { assert!(MIN <= MAX, "the bounds admit no list") };
        Self(L::fewest::<MIN>())
    }
}

/// What a decode installs where a gated list held none, to fill it at once
/// where it lies: an empty list whatever its fewest, of which only the count
/// is written into the place. Every generated install is followed by its fill
/// ([`Bounded::refill`], [`crate::law::Lawful::refill_from`]), which leaves the
/// list inside its bounds whatever it answers, so the value is outside them
/// only between the two calls.
///
/// [`Default`] is the fewest entries, built whole and returned: a list of one
/// entry or more made that way is a whole list in the frame of the read that
/// installs it, which the fill then empties (`scripts/codec_frame_probe.sh`).
#[doc(hidden)]
pub trait Unfilled {
    /// The empty list a fill follows.
    fn unfilled() -> Self;
}

impl<L: crate::storage::HeldList, const MAX: usize, const MIN: usize> Unfilled
    for Bounded<L, MAX, MIN>
{
    #[inline]
    fn unfilled() -> Self {
        Self(<L as crate::storage::SceList<L::Entry>>::empty())
    }
}

#[cfg(feature = "alloc")]
impl<T: Default> Fewest for alloc::vec::Vec<T> {
    fn fewest<const MIN: usize>() -> Self {
        (0..MIN).map(|_| T::default()).collect()
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Fewest for ListView<'a, W, K> {
    /// A view over no bytes, which holds no entry.
    fn fewest<const MIN: usize>() -> Self {
        const { assert!(MIN == 0, "a list view over no bytes holds no entry") };
        ListView::default()
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Fewest for crate::view::NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: Default + Clone,
{
    /// One default entry, as the list's own default holds.
    fn fewest<const MIN: usize>() -> Self {
        const { assert!(MIN == 1, "a list of one entry or more holds one by default") };
        crate::view::NonEmptyListView::default()
    }
}

impl Fewest for &[u8] {
    /// `MIN` zero bytes, borrowed from a constant.
    fn fewest<const MIN: usize>() -> Self {
        &const { [0u8; MIN] }
    }
}

impl Fewest for crate::table::FrameBytes<'_> {
    /// `MIN` zero bytes, lent by a constant, as `&[u8]`'s.
    fn fewest<const MIN: usize>() -> Self {
        crate::table::FrameSlice::new(<&[u8] as Fewest>::fewest::<MIN>())
    }
}

impl Fewest for crate::table::FrameText<'_> {
    /// `MIN` NULs, lent by a constant, as `&str`'s.
    fn fewest<const MIN: usize>() -> Self {
        crate::table::FrameText::new(<&str as Fewest>::fewest::<MIN>())
    }
}

impl<'a, const N: usize> From<Bytes<'a, N, N>> for &'a [u8; N] {
    /// Bytes of an exact length as the array they are: the type holds the
    /// length, so the conversion checks nothing.
    fn from(bytes: Bytes<'a, N, N>) -> Self {
        match bytes.0.as_slice().try_into() {
            Ok(array) => array,
            Err(_) => unreachable!("bytes of an exact length are that long"),
        }
    }
}

impl<'a, const N: usize> From<Bytes<'a, N, N>> for [u8; N] {
    /// A copy of bytes of an exact length, the array the reference conversion
    /// lends.
    fn from(bytes: Bytes<'a, N, N>) -> Self {
        *<&[u8; N]>::from(bytes)
    }
}

impl Fewest for &str {
    /// `MIN` NULs, the text of `MIN` zero bytes.
    fn fewest<const MIN: usize>() -> Self {
        match core::str::from_utf8(&const { [0u8; MIN] }) {
            Ok(text) => text,
            Err(_) => unreachable!("zero bytes are UTF-8"),
        }
    }
}

/// A list a profile owns holds `MIN` default entries by default, in either
/// storage: a byte buffer `MIN` zeros, as [`Bytes`] does.
impl<T: Default, const N: usize, S: sce_portable_bytes::ListStorage> Fewest
    for sce_portable_bytes::BoundedList<T, N, S>
{
    fn fewest<const MIN: usize>() -> Self {
        const { assert!(MIN <= N, "the list cannot hold its fewest entries") };
        let mut list = Self::with_capacity(MIN);
        for _ in 0..MIN {
            if list.push(T::default()).is_err() {
                unreachable!("a list whose capacity is its fewest holds them");
            }
        }
        list
    }
}

/// A text buffer a profile owns holds `MIN` NULs by default, as [`Text`] does,
/// in either storage.
impl<const N: usize, S: sce_portable_bytes::ListStorage> Fewest
    for crate::storage::SceString<N, S>
{
    fn fewest<const MIN: usize>() -> Self {
        match Self::from_text(<&str as Fewest>::fewest::<MIN>()) {
            Ok(text) => text,
            Err(_) => unreachable!("a field's capacity holds its fewest bytes"),
        }
    }
}

impl<const CAP: usize> Fewest for crate::storage::ArrayBytes<CAP> {
    /// `MIN` zeros, which the build admits only where `MIN` is at most `CAP`.
    fn fewest<const MIN: usize>() -> Self {
        Self::from_array([0u8; MIN])
    }
}

/// A list that can be made of the entries of an array: what [`Bounded::proven`]
/// and [`Bounded::one`] build a list of a known count in, so that the count is
/// judged when the build reaches the call and nothing is checked at run time.
///
/// An implementation holds every entry it is handed, in order, and no other: the
/// bounds [`Bounded::proven`] judges are the array's length, so a list that held
/// fewer would be a `Bounded` outside them. A list that cannot hold `N` entries
/// is refused when the build reaches it, as [`Fewest`] refuses its fewest.
pub trait FromEntries<T>: Sized {
    /// The list of `entries`, in order.
    fn from_entries<const N: usize>(entries: [T; N]) -> Self;
}

impl<T, const CAP: usize, S: sce_portable_bytes::ListStorage> FromEntries<T>
    for sce_portable_bytes::BoundedList<T, CAP, S>
{
    fn from_entries<const N: usize>(entries: [T; N]) -> Self {
        const { assert!(N <= CAP, "the list cannot hold the array's entries") };
        let mut list = Self::with_capacity(N);
        for entry in entries {
            // At most `CAP` entries, which the build checked, so no push is refused.
            if list.push(entry).is_err() {
                break;
            }
        }
        list
    }
}

impl<const CAP: usize> FromEntries<u8> for crate::storage::ArrayBytes<CAP> {
    fn from_entries<const N: usize>(entries: [u8; N]) -> Self {
        Self::from_array(entries)
    }
}

#[cfg(feature = "alloc")]
impl<T> FromEntries<T> for alloc::vec::Vec<T> {
    fn from_entries<const N: usize>(entries: [T; N]) -> Self {
        alloc::vec::Vec::from(entries)
    }
}

impl<L, const MAX: usize, const MIN: usize> Bounded<L, MAX, MIN> {
    /// Fill the list in place: `fill` is handed it cleared, and the count it
    /// leaves is checked against the bounds, fewer than `MIN` being a frame cut
    /// short. A decode builds a list here rather than in a local it then moves,
    /// since an inline list moves by copying its whole capacity.
    ///
    /// On `Err` the list holds `MIN` default entries, so it is still inside its
    /// bounds, whatever `fill` left; on `CapacityExceeded` it keeps the entries
    /// it held where they are inside them.
    ///
    /// A list past what its profile holds is read whole and not held past that
    /// capacity, and `fill` then answers `CapacityExceeded` (docs/adr/0077 §7).
    /// The count the minimum is judged by is the one held, and it is the count
    /// read wherever that is below the minimum: every profile holds at least
    /// `MIN` entries (the build asserts it of each list's fewest), so a list
    /// keeps fewer than `MIN` only when it read fewer.
    pub fn refill<T: Default>(
        &mut self,
        fill: impl FnOnce(&mut L) -> Result<(), crate::codec::CodecError>,
    ) -> Result<(), crate::codec::CodecError>
    where
        L: crate::storage::SceList<T>,
    {
        self.0.clear();
        let filled = fill(&mut self.0).and_then(|()| match self.0.as_slice().len() {
            n if n < MIN => Err(crate::codec::CodecError::NeedMoreBytes),
            n if n > MAX => Err(crate::codec::CodecError::TooManyElements),
            _ => Ok(()),
        });
        // A list read past its capacity keeps the entries it held, which are
        // inside its bounds, so what holds them can still be judged by them
        // (a list's law, docs/adr/0065 §6 R8). Any other refusal leaves the
        // fewest default entries.
        let kept = match filled {
            Ok(()) => true,
            Err(crate::codec::CodecError::CapacityExceeded) => {
                (MIN..=MAX).contains(&self.0.as_slice().len())
            }
            Err(_) => false,
        };
        if !kept {
            self.hold_fewest::<T>();
        }
        filled
    }

    /// Hold the fewest entries the bounds admit, each the entry's default,
    /// each written into the list where it lies: what a refused fill leaves,
    /// which a list made by [`Default`] and moved in would hold in the frame
    /// that made it.
    pub(crate) fn hold_fewest<T: Default>(&mut self)
    where
        L: crate::storage::SceList<T>,
    {
        self.0.clear();
        for _ in 0..MIN {
            if self.0.try_push(T::default()).is_err() {
                unreachable!("a list's capacity holds its fewest entries");
            }
        }
    }
}

impl<'a, T, const N: usize, const MAX: usize, const MIN: usize> From<&'a [T; N]>
    for Bounded<&'a [T], MAX, MIN>
{
    /// An array of `N` entries, which the build admits only where `N` lies
    /// between `MIN` and `MAX`: a list of fixed length costs no check.
    fn from(entries: &'a [T; N]) -> Self {
        const {
            assert!(
                N <= MAX,
                "the array holds more entries than the list's bound"
            )
        };
        const {
            assert!(
                N >= MIN,
                "the array holds fewer entries than the list's bound"
            )
        };
        Self(entries)
    }
}

impl<'a, T, const N: usize, const MAX: usize, const MIN: usize> From<&'a [T; N]>
    for Bounded<crate::table::FrameSlice<'a, T>, MAX, MIN>
{
    /// An array of `N` entries lent as a run (docs/adr/0180, D2), admitted as
    /// a slice of it is: a byte string of a fixed length at the lent profile
    /// costs no check.
    fn from(entries: &'a [T; N]) -> Self {
        let Bounded(entries) = Bounded::<&'a [T], MAX, MIN>::from(entries);
        Self(crate::table::FrameSlice::new(entries))
    }
}

impl<T, const N: usize, S: sce_portable_bytes::ListStorage, const MAX: usize>
    From<sce_portable_bytes::BoundedList<T, N, S>>
    for Bounded<sce_portable_bytes::BoundedList<T, N, S>, MAX>
{
    /// A list that cannot hold more than `MAX`, which the build checks from its
    /// bound.
    fn from(list: sce_portable_bytes::BoundedList<T, N, S>) -> Self {
        const { assert!(N <= MAX, "the list's capacity is past the list's bound") };
        Self(list)
    }
}

impl<L, const MAX: usize, const MIN: usize> Bounded<L, MAX, MIN> {
    /// The list of the entries of an array of `N`, which the build admits only
    /// where `N` lies between `MIN` and `MAX` and the list can hold `N`
    /// entries ([`FromEntries`]): an owned list of a known count, made with no
    /// check and no `Option`. A borrowed array converts the same way through
    /// `From<&[T; N]>`.
    ///
    /// ```
    /// use sce_forge_runtime::codec::{Bounded, BoundedList};
    /// use sce_forge_runtime::portable::Inline;
    /// let chain = Bounded::<BoundedList<u8, 4, Inline>, 4, 1>::proven([1, 2, 3]);
    /// assert_eq!(chain.as_slice(), &[1, 2, 3][..]);
    /// ```
    ///
    /// An array of fewer entries than the list's fewest does not build:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Bounded, BoundedList};
    /// use sce_forge_runtime::portable::Inline;
    /// let _ = Bounded::<BoundedList<u8, 4, Inline>, 4, 2>::proven([1]);
    /// ```
    ///
    /// nor does one the list's capacity cannot hold, inside the bounds or not:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Bounded, BoundedList};
    /// use sce_forge_runtime::portable::Inline;
    /// let _ = Bounded::<BoundedList<u8, 2, Inline>, 4, 1>::proven([1, 2, 3]);
    /// ```
    pub fn proven<T, const N: usize>(entries: [T; N]) -> Self
    where
        L: FromEntries<T>,
    {
        const {
            assert!(
                N <= MAX,
                "the array holds more entries than the list's bound"
            )
        };
        const {
            assert!(
                N >= MIN,
                "the array holds fewer entries than the list's bound"
            )
        };
        Self(L::from_entries(entries))
    }

    /// The list of the one entry `entry`, which the build admits only where the
    /// bounds hold one entry: a chain closed by an entry flag (`MIN` one) made of
    /// its first entry, with no check ([`Self::proven`]).
    ///
    /// ```
    /// use sce_forge_runtime::codec::{Bounded, BoundedList};
    /// use sce_forge_runtime::portable::Inline;
    /// let chain = Bounded::<BoundedList<u8, 4, Inline>, 4, 1>::one(7);
    /// assert_eq!(chain.as_slice(), &[7][..]);
    /// ```
    ///
    /// A list whose bound holds no entry has no list of one:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Bounded, BoundedList};
    /// use sce_forge_runtime::portable::Inline;
    /// let _ = Bounded::<BoundedList<u8, 4, Inline>, 0>::one(7);
    /// ```
    pub fn one<T>(entry: T) -> Self
    where
        L: FromEntries<T>,
    {
        Self::proven([entry])
    }

    /// A list held within bounds as narrow as these or narrower, held within
    /// these: the build admits it only where `FROM_MAX` is at most `MAX` and
    /// `FROM_MIN` at least `MIN`, so the count already checked is inside them
    /// and nothing is checked again. The list is the same list; only the fact
    /// held with it is weaker.
    ///
    /// ```
    /// use sce_forge_runtime::codec::{Bounded, Bytes};
    /// let id = [1u8, 2, 3, 4];
    /// let held: Bytes<'_, 4, 4> = (&id).into();
    /// let zid: Bytes<'_, 16, 1> = Bounded::widened(held);
    /// assert_eq!(zid, id);
    /// ```
    ///
    /// A list whose bound is past the target's does not build:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Bounded, Bytes};
    /// let id = [1u8; 16];
    /// let held: Bytes<'_, 16, 1> = (&id).into();
    /// let _: Bytes<'_, 8, 1> = Bounded::widened(held);
    /// ```
    ///
    /// nor does one whose fewest is below the target's:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{Bounded, Bytes};
    /// let id = [1u8; 4];
    /// let held: Bytes<'_, 16> = (&id).into();
    /// let _: Bytes<'_, 16, 1> = Bounded::widened(held);
    /// ```
    pub fn widened<const FROM_MAX: usize, const FROM_MIN: usize>(
        from: Bounded<L, FROM_MAX, FROM_MIN>,
    ) -> Self {
        const {
            assert!(
                FROM_MAX <= MAX,
                "the list's bound is past the target's bound"
            )
        };
        const {
            assert!(
                FROM_MIN >= MIN,
                "the list's fewest entries are below the target's"
            )
        };
        Self(from.0)
    }
}

impl<const CAP: usize, const MAX: usize, const MIN: usize>
    Bounded<crate::storage::ArrayBytes<CAP>, MAX, MIN>
{
    /// The bytes of an array of `N`, held within the bounds, as a constant:
    /// [`Self::proven`] for a buffer a `const fn` can build
    /// ([`ArrayBytes`](crate::storage::ArrayBytes)), so a `const` or a
    /// `static` can hold bytes of a bounded field. The build admits it only
    /// where `N` lies between `MIN` and `MAX` and the buffer holds `N`.
    ///
    /// ```
    /// use sce_forge_runtime::codec::{ArrayBytes, Bounded, Bytes};
    /// const ZID: Bounded<ArrayBytes<16>, 16, 1> = Bounded::proven_const([0xA1, 0xB2, 0xC3]);
    /// let zid = ZID;
    /// let read: Bytes<'_, 16, 1> = zid.as_bytes();
    /// assert_eq!(read, [0xA1, 0xB2, 0xC3]);
    /// ```
    ///
    /// Bytes outside the bounds do not build:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{ArrayBytes, Bounded};
    /// const ZID: Bounded<ArrayBytes<16>, 16, 1> = Bounded::proven_const([]);
    /// ```
    pub const fn proven_const<const N: usize>(bytes: [u8; N]) -> Self {
        const {
            assert!(
                N <= MAX,
                "the array holds more bytes than the field's bound"
            )
        };
        const {
            assert!(
                N >= MIN,
                "the array holds fewer bytes than the field's bound"
            )
        };
        Bounded(crate::storage::ArrayBytes::from_array(bytes))
    }

    /// The bytes a bounded write wrote ([`ArraySink`]), held within the bounds:
    /// [`Self::proven`] for a write whose length is known only when it runs.
    /// The sink's array is `N` bytes and its write at least `FEWEST`, so the
    /// build admits it only where `N` is at most `MAX` and the buffer's
    /// capacity, and `FEWEST` at least `MIN`; nothing is checked at run time.
    ///
    /// ```
    /// use sce_forge_runtime::codec::{ArrayBytes, ArraySink, Bounded, Vle};
    /// let sink: ArraySink<9, 1> = ArraySink::written(&Vle(300u64));
    /// let field = Bounded::<ArrayBytes<9>, 16, 1>::from_sink(&sink);
    /// assert_eq!(field.as_bytes(), [0xACu8, 0x02]);
    /// ```
    ///
    /// An array past the field's bound does not build, whatever the write put:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{ArrayBytes, ArraySink, Bounded, Vle};
    /// let sink: ArraySink<9, 1> = ArraySink::written(&Vle(1u64));
    /// let _ = Bounded::<ArrayBytes<16>, 4, 1>::from_sink(&sink);
    /// ```
    ///
    /// nor does a write whose fewest is below the field's:
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{ArrayBytes, ArraySink, Bounded, Vle};
    /// let sink: ArraySink<9> = ArraySink::written(&Vle(1u64));
    /// let _ = Bounded::<ArrayBytes<16>, 16, 1>::from_sink(&sink);
    /// ```
    pub fn from_sink<const N: usize, const FEWEST: usize>(sink: &ArraySink<N, FEWEST>) -> Self {
        const { assert!(N <= CAP, "the sink's array is past the buffer's capacity") };
        const { assert!(N <= MAX, "the sink's array is past the field's bound") };
        const {
            assert!(
                FEWEST >= MIN,
                "the sink's fewest bytes are below the field's"
            )
        };
        Bounded(crate::storage::ArrayBytes::from_fitting(sink.as_slice()))
    }
}

impl<'a, const N: usize, const FEWEST: usize, const MAX: usize, const MIN: usize>
    From<&'a ArraySink<N, FEWEST>> for Bytes<'a, MAX, MIN>
{
    /// The bytes a bounded write wrote, borrowed, which the build admits only
    /// where the sink's array is at most `MAX` and its write at least `MIN`:
    /// they lie in the bounds, so nothing is checked, as an array converts.
    ///
    /// ```compile_fail,E0080
    /// use sce_forge_runtime::codec::{ArraySink, Bytes, Vle};
    /// let sink: ArraySink<9, 1> = ArraySink::written(&Vle(1u64));
    /// let _: Bytes<'_, 8, 1> = (&sink).into();
    /// ```
    fn from(sink: &'a ArraySink<N, FEWEST>) -> Self {
        const { assert!(N <= MAX, "the sink's array is past the field's bound") };
        const {
            assert!(
                FEWEST >= MIN,
                "the sink's fewest bytes are below the field's"
            )
        };
        Bounded(crate::table::FrameSlice::new(sink.as_slice()))
    }
}

impl<'a> Entries for &'a str {
    /// A text counts the UTF-8 bytes the wire carries, not its characters.
    type Iter<'s>
        = core::str::Bytes<'a>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.bytes()
    }
}

/// A byte string of at least `MIN` bytes and at most `MAX` (docs/adr/0077 §3):
/// a codec's `bytes` field, lent by the frame a view reads or by the sender that
/// fills a codec's parts. The bound is the one a list has, counted in bytes, so
/// it is the same type: [`Bounded::new`] checks a run once, a slice is checked
/// by its `TryFrom`, and an array whose length lies in the bounds converts
/// without a check.
///
/// The bytes are held as [`FrameBytes`](crate::table::FrameBytes), a pointer
/// and a length `#[repr(C)]`, since a slice's layout is the compiler's, so a
/// codec's table states the place a view or a lent value holds them in
/// (docs/adr/0180, D2). They read as the slice they borrow.
pub type Bytes<'a, const MAX: usize, const MIN: usize = 0> =
    Bounded<crate::table::FrameBytes<'a>, MAX, MIN>;

/// A text of at least `MIN` and at most `MAX` UTF-8 bytes (docs/adr/0077 §3): a
/// codec's `string` field, lent as [`Bytes`] is and bounded as they are, held
/// as [`FrameText`](crate::table::FrameText). It reads as the `str` it
/// borrows.
pub type Text<'a, const MAX: usize, const MIN: usize = 0> =
    Bounded<crate::table::FrameText<'a>, MAX, MIN>;

impl<'a, const MAX: usize, const MIN: usize> TryFrom<&'a [u8]> for Bytes<'a, MAX, MIN> {
    type Error = crate::codec::CodecError;

    /// The slice `bytes` lent within the bounds: `LengthOutOfRange` outside
    /// them, the error a decode of the bytes gives.
    fn try_from(bytes: &'a [u8]) -> Result<Self, Self::Error> {
        Self::new(crate::table::FrameSlice::new(bytes))
            .ok_or(crate::codec::CodecError::LengthOutOfRange)
    }
}

impl<'a, const MAX: usize, const MIN: usize> TryFrom<&'a str> for Text<'a, MAX, MIN> {
    type Error = crate::codec::CodecError;

    /// The text `text` lent within the bounds, refused as a slice of bytes is.
    fn try_from(text: &'a str) -> Result<Self, Self::Error> {
        Self::new(crate::table::FrameText::new(text))
            .ok_or(crate::codec::CodecError::LengthOutOfRange)
    }
}

// Bytes and text compare with what they hold, as a `Vec` compares with a slice
// and a `String` with a `str`: the bounds are a fact about the value, not more
// of it, so `decoded.payload == b"abc"` reads as it did on a bare slice.
impl<T: PartialEq<U>, U, const MAX: usize, const MIN: usize> PartialEq<[U]>
    for Bounded<&[T], MAX, MIN>
{
    fn eq(&self, other: &[U]) -> bool {
        self.0 == other
    }
}

impl<T: PartialEq<U>, U, const MAX: usize, const MIN: usize> PartialEq<&[U]>
    for Bounded<&[T], MAX, MIN>
{
    fn eq(&self, other: &&[U]) -> bool {
        self.0 == *other
    }
}

impl<T: PartialEq<U>, U, const N: usize, const MAX: usize, const MIN: usize> PartialEq<[U; N]>
    for Bounded<&[T], MAX, MIN>
{
    fn eq(&self, other: &[U; N]) -> bool {
        self.0 == other
    }
}

impl<T: PartialEq<U>, U, const N: usize, const MAX: usize, const MIN: usize> PartialEq<&[U; N]>
    for Bounded<&[T], MAX, MIN>
{
    fn eq(&self, other: &&[U; N]) -> bool {
        self.0 == *other
    }
}

impl<const MAX: usize, const MIN: usize> PartialEq<str> for Bounded<&str, MAX, MIN> {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl<const MAX: usize, const MIN: usize> PartialEq<&str> for Bounded<&str, MAX, MIN> {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

// A run a frame lends compares with what it holds, as a slice does: the lent
// profile's bytes (docs/adr/0180, D2) read as they did when they were a slice.
impl<T: PartialEq<U>, U, const MAX: usize, const MIN: usize> PartialEq<[U]>
    for Bounded<crate::table::FrameSlice<'_, T>, MAX, MIN>
{
    fn eq(&self, other: &[U]) -> bool {
        self.0.as_slice() == other
    }
}

impl<T: PartialEq<U>, U, const MAX: usize, const MIN: usize> PartialEq<&[U]>
    for Bounded<crate::table::FrameSlice<'_, T>, MAX, MIN>
{
    fn eq(&self, other: &&[U]) -> bool {
        self.0.as_slice() == *other
    }
}

impl<T: PartialEq<U>, U, const N: usize, const MAX: usize, const MIN: usize> PartialEq<[U; N]>
    for Bounded<crate::table::FrameSlice<'_, T>, MAX, MIN>
{
    fn eq(&self, other: &[U; N]) -> bool {
        self.0.as_slice() == other
    }
}

impl<T: PartialEq<U>, U, const N: usize, const MAX: usize, const MIN: usize> PartialEq<&[U; N]>
    for Bounded<crate::table::FrameSlice<'_, T>, MAX, MIN>
{
    fn eq(&self, other: &&[U; N]) -> bool {
        self.0.as_slice() == *other
    }
}

impl<const MAX: usize, const MIN: usize> PartialEq<str>
    for Bounded<crate::table::FrameText<'_>, MAX, MIN>
{
    fn eq(&self, other: &str) -> bool {
        self.0.as_str() == other
    }
}

impl<const MAX: usize, const MIN: usize> PartialEq<&str>
    for Bounded<crate::table::FrameText<'_>, MAX, MIN>
{
    fn eq(&self, other: &&str) -> bool {
        self.0.as_str() == *other
    }
}

/// The bytes of one `bytes` field as a run of slices in order (docs/adr/0171,
/// decision 7): what a codec's source presents a byte string as, so a field whose
/// bytes lie in more than one place, a get's parameters and the suffix kept apart
/// from them, is written from where it lies with nothing copied together first.
///
/// Its length is its count of entries ([`Entries::entry_count`]), the bytes of
/// every slice together, so [`Bounded::new`] holds a run to the field's bound in
/// bytes, and [`Bounded::len`] is the number a length field is written as. A run
/// of one slice is `&[u8]` or the [`FrameBytes`](crate::table::FrameBytes)
/// [`Bytes`] holds; a [`FrameRun`](crate::table::FrameRun) holds several, laid
/// out or walked. Its slices are handed in order by [`RunWalk::each`], which
/// every run answers, so a run whose slices its sender walks is written as one
/// laid out is (docs/adr/0204). A run is a borrowed account of bytes held
/// elsewhere, so it is `Copy`, as `&[u8]` is: an encode reads it as often as it
/// reads a slice.
pub trait ByteRun: Entries + RunWalk + Copy {
    /// Write the run into `w`: each slice by one write, in order, so no slice is
    /// copied and no byte is written alone. A run whose walk hands other bytes
    /// than its length stops the program, naming the run (docs/adr/0204,
    /// decision 4), through the runtime's one stop (docs/adr/0219, D2).
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        write_walked_into(w, self, RunWalk::len(self))
    }

    /// Whether `other` holds the same bytes in the same order, however either
    /// is cut into slices and in whichever form either is held.
    fn same_bytes<R: ByteRun>(&self, other: &R) -> bool {
        walks_agree(self, other)
    }
}

/// Whether every byte of `run` is zero, which a run of no byte is too: a byte
/// string the document states holds a byte that is not zero (`sce:nonzero`,
/// docs/adr/0100 §6) is refused where this holds, as
/// [`CodecError::BytesAllZero`](crate::codec::CodecError::BytesAllZero), by
/// the decode of the slice it read and by the encode of the run its source
/// presents, however that run is cut into slices.
pub fn all_zero<R: RunWalk + ?Sized>(run: &R) -> bool {
    let mut zero = true;
    run.each(OnBytes::new(&mut |slice: &[u8]| {
        zero &= slice.iter().all(|&byte| byte == 0);
    }));
    zero
}

/// Write the slices `walk` hands into `w`, held to `len`, the length its run
/// was made with: the write of every run that is not one slice or a run laid
/// out, in place and out of line ([`crate::cold::put_run`]) alike.
///
/// One function out of line for each sink, and no more than the sink's
/// presentation: `w` is taken as a [`crate::codec::ByteSink`]
/// ([`crate::table::ErasedSink`]), whose one slot writes bytes, and the
/// slices are written by [`write_walked`], made once for every sink. What it
/// answers is the error the presentation kept, the first `w` refused with,
/// after which no write reached `w` (docs/adr/0228).
#[inline(never)]
pub(crate) fn write_walked_into<K: crate::codec::SceSink + ?Sized>(
    w: &mut K,
    walk: &dyn RunWalk,
    len: usize,
) -> Result<(), K::Error> {
    let mut erased = crate::table::ErasedSink::new(w);
    // The walk's own answer only ended it: the presentation kept the refusal,
    // which is the answer.
    let _ended = write_walked(walk, len, &mut erased);
    erased.into_result()
}

/// Write the slices `walk` hands into `w`, each by one write, in order, and
/// hold the walk to `len`, the length its run was made with: the length
/// prefix was written from it, so a walk that hands other bytes has written a
/// frame no reader takes. A write refused ends the walk's writes, and the
/// refusal answers before the length is held.
///
/// It is out of line, generic over nothing, one copy for every sink
/// (docs/adr/0228), and the one function in which a write calls through a
/// walker for its slices: a codec's write holds a call where its run is
/// walked and no call through a pointer of its own, so what an encode's stack
/// reaches through a walker is what the call of `each` here reaches, which a
/// stack reading states once (docs/adr/0204, decision 8;
/// `scripts/codec_frame_probe.sh`). Its closure, lent to the walk as an
/// [`OnBytes`], writes each slice through the one slot of `w`'s table, which
/// the reading states as well.
#[inline(never)]
pub(crate) fn write_walked(
    walk: &dyn RunWalk,
    len: usize,
    w: &mut dyn crate::codec::ByteSink,
) -> Result<(), crate::codec::SinkRefused> {
    let mut written: Result<(), crate::codec::SinkRefused> = Ok(());
    let mut handed = 0usize;
    walk.each(OnBytes::new(&mut |slice: &[u8]| {
        if written.is_ok() {
            handed = handed.saturating_add(slice.len());
            written = w.put_bytes(slice);
        }
    }));
    written?;
    if handed != len {
        run_changed();
    }
    Ok(())
}

/// Whether two runs hold the same bytes in order, whatever their forms: each
/// slice of `xs` is compared with the bytes of `ys` at its place, with
/// nothing copied and an empty slice skipped. Neither run need lend an
/// iterator, so a walked run compares as a run laid out does; `ys` is walked
/// once for each slice of `xs`, which a comparison, never an encode, pays.
fn walks_agree(xs: &dyn RunWalk, ys: &dyn RunWalk) -> bool {
    let len = xs.len();
    if len != ys.len() {
        return false;
    }
    let mut agree = true;
    let mut at = 0usize;
    xs.each(OnBytes::new(&mut |slice: &[u8]| {
        if agree && !slice.is_empty() {
            agree = holds_at(ys, at, slice);
            at = at.saturating_add(slice.len());
        }
    }));
    agree && at == len
}

/// Whether the bytes `walk` hands from the offset `at` begin with `want`.
fn holds_at(walk: &dyn RunWalk, at: usize, want: &[u8]) -> bool {
    let mut start = 0usize;
    let mut matched = 0usize;
    let mut agree = true;
    walk.each(OnBytes::new(&mut |slice: &[u8]| {
        let end = start.saturating_add(slice.len());
        let next = at.saturating_add(matched);
        if agree && matched < want.len() && (start..end).contains(&next) {
            let from = next - start;
            let n = (end - next).min(want.len() - matched);
            agree = slice.get(from..from + n) == want.get(matched..matched + n);
            matched += n;
        }
        start = end;
    }));
    agree && matched == want.len()
}

/// The stop of a run's write: the runtime's one stop (docs/adr/0219, D2), a
/// panic only where debug assertions are on, so each instance costs a call of
/// it and no message of its own.
#[inline(always)]
pub(crate) fn run_changed() -> ! {
    crate::stop::broken("a byte run's walk handed other bytes than its length (docs/adr/0204)")
}

impl ByteRun for &[u8] {
    /// The one slice, by one write.
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        w.write_bytes(self)
    }
}

/// The bytes a frame or a sender lends, one slice, as [`Bytes`] holds them.
impl ByteRun for crate::table::FrameBytes<'_> {
    /// The one slice, by one write.
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        w.write_bytes(self.as_slice())
    }
}

/// A byte string a sender lends as several slices: a [`ByteRun`] whose length
/// is the bytes of its slices together (docs/adr/0171, decision 7), laid out or
/// walked (docs/adr/0204).
///
/// A bare `&[&[u8]]` is a list of slices, and a [`Bounded`] of it counts the
/// slices; a `Bounded<FrameRun, MAX, MIN>` counts the bytes, so
/// [`Bounded::new`] refuses a run of more than `MAX` bytes however few slices
/// hold them.
impl<'a> Entries for crate::table::FrameRun<'a> {
    /// A walked run finds each byte by walking the run again, which may hand
    /// other bytes than its length, so the walk is held to that length.
    type Iter<'s>
        = CountedEntries<RunBytes<'a>>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        CountedEntries::of(RunBytes::of(*self), self.len())
    }
}

/// The bytes of a [`FrameRun`](crate::table::FrameRun) in order, each by
/// value. A run laid out lends each slice as it walks; a walked run lends a
/// slice only for the call that hands it, so each byte is found by walking the
/// run again to its slice. No encode reads a run this way: it writes a run by
/// its slices ([`ByteRun::write_to`]).
#[derive(Clone)]
pub struct RunBytes<'a> {
    form: RunBytesForm<'a>,
}

/// Where [`RunBytes`] stands in each form of a run.
#[derive(Clone)]
enum RunBytesForm<'a> {
    /// The slices still to walk and what is left of the slice at hand.
    Laid {
        slices: core::slice::Iter<'a, crate::table::FrameBytes<'a>>,
        rest: &'a [u8],
    },
    /// The walk, the slice it stands in, the offset in that slice and how
    /// many bytes are left of the run's length.
    Walked {
        walk: &'a dyn RunWalk,
        slice: usize,
        at: usize,
        remaining: usize,
    },
}

impl<'a> RunBytes<'a> {
    /// The bytes of `run`, from the first.
    fn of(run: crate::table::FrameRun<'a>) -> Self {
        let form = match run.form() {
            RunForm::Laid(slices) => RunBytesForm::Laid {
                slices: slices.as_slice().iter(),
                rest: &[],
            },
            RunForm::Walked { walk, len } => RunBytesForm::Walked {
                walk,
                slice: 0,
                at: 0,
                remaining: len,
            },
        };
        Self { form }
    }
}

impl Iterator for RunBytes<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        match &mut self.form {
            RunBytesForm::Laid { slices, rest } => loop {
                let current = *rest;
                if let Some((&byte, after)) = current.split_first() {
                    *rest = after;
                    return Some(byte);
                }
                *rest = slices.next()?.as_slice();
            },
            RunBytesForm::Walked {
                walk,
                slice,
                at,
                remaining,
            } => {
                if *remaining == 0 {
                    return None;
                }
                let (from, offset) = (*slice, *at);
                let mut index = 0usize;
                let mut found: Option<(usize, usize, u8)> = None;
                walk.each(OnBytes::new(&mut |bytes: &[u8]| {
                    if found.is_none() && index >= from {
                        let skip = if index == from { offset } else { 0 };
                        if let Some(&byte) = bytes.get(skip) {
                            found = Some((index, skip, byte));
                        }
                    }
                    index += 1;
                }));
                let (index, skip, byte) = found?;
                (*slice, *at, *remaining) = (index, skip + 1, *remaining - 1);
                Some(byte)
            }
        }
    }
}

impl ByteRun for crate::table::FrameRun<'_> {
    /// Each slice by one write, in order: a run laid out writes its slices, a
    /// walked run the slices its walk hands, held to the length the run
    /// keeps, by the one function that calls through a walker
    /// (docs/adr/0204). The one writer of a run, whichever form it is in.
    ///
    /// What is held where it is called is the match on the form, no larger
    /// than a call: each form is written by one function out of line, a run
    /// laid out by `write_laid`, one copy for each sink, and a walked run by
    /// `write_walked_into`, which presents the sink to the one `write_walked`
    /// (docs/adr/0219, D4, amendment of 2026-12-12; docs/adr/0228).
    #[inline]
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        match self.form() {
            RunForm::Laid(slices) => write_laid(slices, w),
            RunForm::Walked { walk, len } => write_walked_into(w, walk, len),
        }
    }
}

/// Write the slices of a run laid out into `w`, each by one write, in order.
///
/// Out of line, one copy for each sink: a loop of writes is several times the
/// size of its call, and the inliner, which judges each call site alone and
/// counts no other copy, held it in every write of a run (docs/adr/0219, D4,
/// amendment of 2026-12-12).
#[inline(never)]
fn write_laid<K: crate::codec::SceSink + ?Sized>(
    slices: crate::table::FrameSlice<'_, crate::table::FrameBytes<'_>>,
    w: &mut K,
) -> Result<(), K::Error> {
    for slice in slices.as_slice() {
        w.write_bytes(slice.as_slice())?;
    }
    Ok(())
}

/// Two runs are equal when they hold the same bytes, however each is cut and
/// in whichever form each is held.
impl PartialEq for crate::table::FrameRun<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.same_bytes(other)
    }
}

impl Eq for crate::table::FrameRun<'_> {}

/// The text a frame or a sender lends, one piece, as [`Text`] holds it: a run
/// of its one slice of UTF-8 bytes.
impl ByteRun for crate::table::FrameText<'_> {
    /// The one slice, by one write.
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        w.write_bytes(self.as_str().as_bytes())
    }
}

/// A text a sender gathers from several pieces (a gathered write): its length
/// is the bytes of its pieces together, so [`Bounded::new`] holds the text to
/// its field's bound once, on that sum, however few bytes each piece holds.
impl<'a> Entries for crate::table::FrameTextRun<'a> {
    /// The bytes of the run the text is laid out as.
    type Iter<'s>
        = CountedEntries<RunBytes<'a>>
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        CountedEntries::of(RunBytes::of(self.as_run()), self.len())
    }
}

impl ByteRun for crate::table::FrameTextRun<'_> {
    /// The run of its pieces' bytes, written by the one writer of a run
    /// ([`crate::table::FrameRun`]'s): its pieces each by one write, in order,
    /// a text of one piece as the run of one slice. No text has a writer of
    /// its own.
    #[inline]
    fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        self.as_run().write_to(w)
    }
}

/// Two text runs are equal when they hold the same text, however each is cut
/// into pieces.
impl PartialEq for crate::table::FrameTextRun<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.same_bytes(other)
    }
}

impl Eq for crate::table::FrameTextRun<'_> {}

// A text run compares with the text it holds, as a `Text` does, however it is
// cut into pieces.
impl<const MAX: usize, const MIN: usize> PartialEq<str>
    for Bounded<crate::table::FrameTextRun<'_>, MAX, MIN>
{
    fn eq(&self, other: &str) -> bool {
        walks_agree(&self.0, &other.as_bytes())
    }
}

impl<const MAX: usize, const MIN: usize> PartialEq<&str>
    for Bounded<crate::table::FrameTextRun<'_>, MAX, MIN>
{
    fn eq(&self, other: &&str) -> bool {
        walks_agree(&self.0, &other.as_bytes())
    }
}

impl<'a, const MAX: usize, const MIN: usize> TryFrom<crate::table::FrameTextRun<'a>>
    for Bounded<crate::table::FrameTextRun<'a>, MAX, MIN>
{
    type Error = crate::codec::CodecError;

    /// The text the pieces of `run` hold together, within the bounds: its
    /// bytes counted once, on their sum, and `LengthOutOfRange` outside the
    /// bounds, the error a decode of the text gives and the one a text of one
    /// piece is refused with ([`Text`]'s `TryFrom<&str>`).
    fn try_from(run: crate::table::FrameTextRun<'a>) -> Result<Self, Self::Error> {
        Self::new(run).ok_or(crate::codec::CodecError::LengthOutOfRange)
    }
}

/// A text a codec's write takes: a run of slices ([`ByteRun`]) whose bytes are
/// UTF-8, which only a text of one piece ([`crate::table::FrameText`]) or of
/// several ([`crate::table::FrameTextRun`]) is, each made of whole `str`s.
/// It is sealed, so no run of other bytes is presented as a text: a printed
/// codec's form presents a `string` field as `Bounded<impl TextRun, MAX, MIN>`
/// and writes it as the run it is.
pub trait TextRun: ByteRun + text_run::Sealed {}

mod text_run {
    /// The seal of [`super::TextRun`]: the runtime's texts alone are one.
    pub trait Sealed {}

    impl Sealed for crate::table::FrameText<'_> {}
    impl Sealed for crate::table::FrameTextRun<'_> {}
}

impl TextRun for crate::table::FrameText<'_> {}
impl TextRun for crate::table::FrameTextRun<'_> {}

/// A run a value's one piece is lent as, where it lies: a byte string's run
/// of its one slice and a text's run of its one text, the case of one piece of
/// the run a sender gathers from many. What [`Bounded::lent`] makes.
pub trait LentRun<'a>: Sized {
    /// What the one piece is held as: [`FrameBytes`](crate::table::FrameBytes)
    /// for a byte string, [`FrameText`](crate::table::FrameText) for a text.
    type Piece: 'a;

    /// The run of `piece` alone, lent where it lies.
    fn lent_one(piece: &'a Self::Piece) -> Self;
}

impl<'a> LentRun<'a> for crate::table::FrameRun<'a> {
    type Piece = crate::table::FrameBytes<'a>;

    fn lent_one(piece: &'a Self::Piece) -> Self {
        crate::table::FrameRun::one(piece)
    }
}

impl<'a> LentRun<'a> for crate::table::FrameTextRun<'a> {
    type Piece = crate::table::FrameText<'a>;

    fn lent_one(piece: &'a Self::Piece) -> Self {
        crate::table::FrameTextRun::one(piece)
    }
}

impl<'a, R: LentRun<'a>, const MAX: usize, const MIN: usize> Bounded<R, MAX, MIN> {
    /// The run of the one piece `piece` holds, within the same bound: a
    /// `Bytes` as a run of its one slice, a `Text` as a text run of its one
    /// text. The bytes are the same, so the bound `piece` was checked
    /// against holds and is not checked again.
    pub fn lent(piece: &'a Bounded<R::Piece, MAX, MIN>) -> Self {
        Self(R::lent_one(&piece.0))
    }
}

impl<R: ByteRun, const MAX: usize, const MIN: usize> Bounded<R, MAX, MIN> {
    /// Write the bytes into `w` slice by slice ([`ByteRun::write_to`]): how a
    /// codec's encode writes a byte string its source presents.
    pub fn write_to<K: crate::codec::SceSink + ?Sized>(&self, w: &mut K) -> Result<(), K::Error> {
        self.0.write_to(w)
    }

    /// Whether `other` holds the same bytes, however either is cut into slices
    /// ([`ByteRun::same_bytes`]): how two sources of one codec are compared.
    pub fn same_bytes<O: ByteRun, const OTHER_MAX: usize, const OTHER_MIN: usize>(
        &self,
        other: &Bounded<O, OTHER_MAX, OTHER_MIN>,
    ) -> bool {
        self.0.same_bytes(&other.0)
    }
}

impl<B: crate::storage::HeldBytes, const MAX: usize, const MIN: usize> Bounded<B, MAX, MIN> {
    /// The bytes, borrowed with their bounds: a value's source read, which
    /// needs no check since what holds them cannot change once it is held.
    pub fn as_bytes(&self) -> Bytes<'_, MAX, MIN> {
        Bounded(crate::table::FrameSlice::new(self.0.held_bytes()))
    }

    /// The buffer a profile built for bytes inside the bounds, held once its
    /// length is checked: the container an [`crate::storage::OriginStorage`]
    /// profile holds the field in builds itself from the origin however it
    /// chooses ([`crate::storage::FromOrigin`]), so its length is the
    /// container's word, not the type's. A buffer of another length is refused as a length out of range.
    pub fn from_built(
        buf: Result<B, crate::codec::CodecError>,
    ) -> Result<Self, crate::codec::CodecError> {
        let buf = buf?;
        if (MIN..=MAX).contains(&buf.held_bytes().len()) {
            Ok(Self(buf))
        } else {
            Err(crate::codec::CodecError::LengthOutOfRange)
        }
    }
}

impl<'f, const MAX: usize, const MIN: usize> Bytes<'f, MAX, MIN> {
    /// These bytes of a frame as the profile `S` holds the field `Tag`: a read
    /// that has held them to their bounds, stored. The bounds carry over.
    pub fn store<S, Tag>(self) -> Result<Bounded<S::Bytes, MAX, MIN>, crate::codec::CodecError>
    where
        S: crate::storage::StoresBytes<'f, Tag>,
    {
        S::store_bytes(self.0.as_slice()).map(Bounded)
    }
}

impl<const MAX: usize, const MIN: usize> Bytes<'static, MAX, MIN> {
    /// These bytes, which the program holds for its whole run, as the profile
    /// `S` holds the field `Tag` (docs/adr/0072, amendment of 2026-12-15).
    /// The bounds carry over.
    pub fn store_static<S, Tag>(
        self,
    ) -> Result<Bounded<S::Bytes, MAX, MIN>, crate::codec::CodecError>
    where
        S: crate::storage::HoldsStaticBytes<Tag>,
    {
        S::store_static(self.0.as_slice()).map(Bounded)
    }
}

impl<'f, const MAX: usize, const MIN: usize> Text<'f, MAX, MIN> {
    /// This text of a frame as the profile `S` holds the field `Tag`, as the
    /// bytes' `store` does.
    pub fn store<S, Tag>(self) -> Result<Bounded<S::Str, MAX, MIN>, crate::codec::CodecError>
    where
        S: crate::storage::StoresStr<'f, Tag>,
    {
        S::store_str(self.0.as_str()).map(Bounded)
    }
}

impl<B: crate::storage::SceByteBuf, const MAX: usize, const MIN: usize> Bounded<B, MAX, MIN> {
    /// An owned byte buffer as bytes of at least `MIN` and at most `MAX`, or
    /// `None` when it holds fewer or more. A storage profile's buffer may grow
    /// past its declared capacity, so its length is checked here, once.
    pub fn from_buf(buf: B) -> Option<Self> {
        if (MIN..=MAX).contains(&buf.as_slice().len()) {
            Some(Self(buf))
        } else {
            None
        }
    }

    /// `bytes` copied into the profile's buffer, for an owned value built by
    /// hand: `LengthOutOfRange` where they lie outside the bounds, which is the
    /// error a decode of them gives, and the buffer's own capacity error on a
    /// profile whose capacity is below them. The buffer is the field's, so
    /// `payload: Bounded::from_slice(data)?` names no profile.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, crate::codec::CodecError> {
        Self::copied(Bytes::<'_, MAX, MIN>::try_from(bytes)?)
    }

    /// Bytes already inside the bounds, copied into the profile's buffer: the
    /// owned projection of a decoded value. The bounds carry over without a
    /// check; the one error is the buffer's own capacity, on a profile whose
    /// capacity is below `MAX` ([`crate::storage::SceByteBuf::from_slice`]).
    pub fn copied(bytes: Bytes<'_, MAX, MIN>) -> Result<Self, crate::codec::CodecError> {
        B::from_slice(bytes.0.as_slice()).map(Self)
    }
}

impl<T: crate::storage::HeldStr, const MAX: usize, const MIN: usize> Bounded<T, MAX, MIN> {
    /// The text, borrowed with its bounds.
    pub fn as_text(&self) -> Text<'_, MAX, MIN> {
        Bounded(crate::table::FrameText::new(self.0.held_str()))
    }

    /// The text buffer a profile built, held once its length is checked, as
    /// [`Bounded::from_built`] holds bytes.
    pub fn from_built_text(
        text: Result<T, crate::codec::CodecError>,
    ) -> Result<Self, crate::codec::CodecError> {
        let text = text?;
        if (MIN..=MAX).contains(&text.held_str().len()) {
            Ok(Self(text))
        } else {
            Err(crate::codec::CodecError::LengthOutOfRange)
        }
    }
}

impl<T: crate::storage::SceStr, const MAX: usize, const MIN: usize> Bounded<T, MAX, MIN> {
    /// An owned text buffer as text of at least `MIN` and at most `MAX` UTF-8
    /// bytes, or `None` when it holds fewer or more.
    pub fn from_str_buf(text: T) -> Option<Self> {
        if (MIN..=MAX).contains(&text.as_str().len()) {
            Some(Self(text))
        } else {
            None
        }
    }

    /// `text` copied into the profile's buffer, for an owned value built by
    /// hand, refused as [`Bounded::from_slice`] refuses bytes.
    pub fn from_text(text: &str) -> Result<Self, crate::codec::CodecError> {
        Self::copied_text(Text::<'_, MAX, MIN>::try_from(text)?)
    }

    /// Text already inside the bounds, copied into the profile's buffer, as
    /// [`Bounded::copied`] copies bytes.
    pub fn copied_text(text: Text<'_, MAX, MIN>) -> Result<Self, crate::codec::CodecError> {
        T::from_view(text.0.as_str()).map(Self)
    }
}

/// The entries of a list of at most `MAX` and at least `MIN`, in order, with how
/// many there are: what a codec's source interface returns for a list
/// (docs/adr/0065 §6 R2, R7).
///
/// A codec reads [`ExactSizeIterator::len`] before the first entry, for the count
/// it writes or the continuation bit of each entry, and then walks the entries
/// once. The walk holds no count of its own: its length is the length the walk
/// of its entries `I` reports, so the count a codec writes and the entries it
/// writes are read from one walk and agree by construction. A slice's walk, the
/// walk of a profile's list read through its slice and every walk mapped from
/// one are such a walk, and a codec that writes one tests no count and holds no
/// stop for it.
///
/// Entries whose own walk does not count them (any iterator [`Self::counting`]
/// takes, a view's walk over bytes) are walked through [`CountedEntries`], which
/// counts them once and stops the program where the walk is then more or fewer
/// than it counted (docs/adr/0061 §3, docs/adr/0204 §4): their source has broken
/// what an accessor is, and a frame whose count disagrees with its entries is
/// never written.
#[derive(Debug, Clone)]
pub struct BoundedIter<I, const MAX: usize, const MIN: usize = 0> {
    iter: I,
}

impl<'s, T, const N: usize, S: sce_portable_bytes::ListStorage, const MAX: usize>
    From<&'s sce_portable_bytes::BoundedList<T, N, S>>
    for BoundedIter<core::slice::Iter<'s, T>, MAX>
{
    /// The entries of a list that cannot hold more than `MAX`, which the build
    /// checks from its bound: a decoded list, whose bound is the codec's.
    fn from(list: &'s sce_portable_bytes::BoundedList<T, N, S>) -> Self {
        const { assert!(N <= MAX, "the list's capacity is past the list's bound") };
        Self {
            iter: list.as_slice().iter(),
        }
    }
}

/// Project each entry of a decoded list into an owned list of the profile `L`,
/// keeping its bound: the projection writes as many entries as it reads, and the
/// decoded list cannot hold more than `MAX` (its capacity `N`, which the build
/// checks).
///
/// The owned list's own capacity may still refuse an entry, on a profile whose
/// capacity is below the decoded list's, which is
/// [`crate::storage::try_project_list`]'s error.
///
/// The decoded list is a `Bounded` of whatever list its profile holds it in, a
/// growable one or an inline one (docs/adr/0077 §7); the projection keeps its
/// count, so the owned list keeps both bounds. Its entries are taken out of it
/// where it stands, in the argument (`crate::storage::try_project_list` says
/// why), so the decoded list is not moved out of its `Bounded` first.
pub fn try_collect_bounded<K, L, T, U, const MAX: usize, const MIN: usize>(
    mut src: Bounded<K, MAX, MIN>,
    f: impl FnMut(T) -> Result<U, crate::codec::CodecError>,
) -> Result<Bounded<L, MAX, MIN>, crate::codec::CodecError>
where
    K: HeldList<Entry = T>,
    L: SceList<U>,
{
    try_collect_taken(&mut src, f)
}

/// [`try_collect_bounded`] over a decoded list where it stands, which it
/// leaves empty: what a projection whose list is held in a value of its own (a
/// lawful list) takes the entries out with. An emptied list may hold fewer than
/// `MIN`, which no `Bounded` may, so only a caller that owns the list and
/// drops it unread after takes this; the function is not public.
pub(crate) fn try_collect_taken<K, L, T, U, const MAX: usize, const MIN: usize>(
    src: &mut Bounded<K, MAX, MIN>,
    f: impl FnMut(T) -> Result<U, crate::codec::CodecError>,
) -> Result<Bounded<L, MAX, MIN>, crate::codec::CodecError>
where
    K: HeldList<Entry = T>,
    L: SceList<U>,
{
    crate::storage::try_project_drained(&mut src.0, f).map(Bounded)
}

/// A list held to its bound projects where it stands ([`crate::project`]).
impl<K: HeldList, const MAX: usize, const MIN: usize> crate::project::HoldsDecoded
    for Bounded<K, MAX, MIN>
{
    type Entry = K::Entry;
}

impl<K: HeldList, L: HeldList, const MAX: usize, const MIN: usize>
    crate::project::ProjectsInPlace<Bounded<L, MAX, MIN>> for Bounded<K, MAX, MIN>
{
    type Owned = L::Entry;

    fn try_project_taken<F>(
        &mut self,
        _: crate::project::sealed::InPlace,
        f: F,
    ) -> Result<Bounded<L, MAX, MIN>, crate::codec::CodecError>
    where
        F: FnMut(Self::Entry) -> Result<Self::Owned, crate::codec::CodecError>,
    {
        try_collect_taken(self, f)
    }
}

impl<I, const MAX: usize, const MIN: usize> BoundedIter<I, MAX, MIN> {
    /// The walk `entries` of a list already inside the bounds, its count the
    /// walk's own: a refined list re-expressed as its walk.
    pub(crate) fn walking(entries: I) -> Self {
        Self { iter: entries }
    }
}

impl<I: ExactSizeIterator + Clone, const MAX: usize, const MIN: usize> Entries
    for BoundedIter<I, MAX, MIN>
{
    type Iter<'s>
        = Self
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.iter.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        self.clone()
    }
}

impl<I: ExactSizeIterator, const MAX: usize, const MIN: usize> BoundedIter<I, MAX, MIN> {
    /// `entries` as the entries of a list of at most `MAX` and at least `MIN`,
    /// counted by their own walk, or `None` when there are more or fewer.
    pub fn new(entries: I) -> Option<Self> {
        let count = entries.len();
        (MIN..=MAX)
            .contains(&count)
            .then_some(Self { iter: entries })
    }
}

impl<I: Iterator + Clone, const MAX: usize, const MIN: usize>
    BoundedIter<CountedEntries<I>, MAX, MIN>
{
    /// `entries` whose own walk does not count them, as the entries of a list
    /// of at most `MAX` and at least `MIN`: counted once from a clone, or
    /// `None` when there are more or fewer. The walk is then held to that count
    /// ([`CountedEntries`]).
    pub fn counting(entries: I) -> Option<Self> {
        let count = entries.clone().count();
        if (MIN..=MAX).contains(&count) {
            Some(Self {
                iter: CountedEntries::of(entries, count),
            })
        } else {
            None
        }
    }
}

impl<I: Iterator, const MAX: usize, const MIN: usize> BoundedIter<I, MAX, MIN> {
    /// Each entry through `f`: as many entries as before, so the same bounds.
    ///
    /// It stands in for [`Iterator::map`], which would drop the bounds, so that a
    /// source keeping its entries in its own type presents them as the codec's
    /// with the call it would write anyway: `self.list.iter().map(Entry)`.
    pub fn map<B, F: FnMut(I::Item) -> B>(
        self,
        f: F,
    ) -> BoundedIter<core::iter::Map<I, F>, MAX, MIN> {
        BoundedIter {
            iter: self.iter.map(f),
        }
    }
}

impl<I, const MAX: usize, const MIN: usize> BoundedIter<I, MAX, MIN> {
    /// The same entries under the bound `TO`, at least `MAX`, which the build
    /// checks: what holds at most `MAX` entries holds at most `TO`. The parts
    /// of a chain that writes the identities it keeps from fields of their own
    /// hold the entries after them within what the chain's bound leaves, and
    /// present them as the chain's walk by this (docs/adr/0180, amendment of
    /// 2026-12-18).
    ///
    /// ```
    /// use sce_forge_runtime::codec::BoundedIter;
    ///
    /// let entries = [1u8, 2];
    /// let walk: BoundedIter<_, 2> = BoundedIter::new(entries.iter()).expect("two entries");
    /// let wide: BoundedIter<_, 4> = walk.widened::<4>();
    /// assert_eq!(wide.len(), 2);
    /// ```
    pub fn widened<const TO: usize>(self) -> BoundedIter<I, TO, MIN> {
        const { assert!(MAX <= TO, "a bound is widened to one no smaller") };
        BoundedIter { iter: self.iter }
    }
}

impl<I: ExactSizeIterator, const MAX: usize, const MIN: usize> BoundedIter<I, MAX, MIN> {
    /// The same entries as a list that is there, of at least `LEAST`: `None`
    /// where there are none, or fewer than `LEAST`. A chain placed by identity
    /// that a gate decides is there where its parts place an entry
    /// (docs/adr/0199, D7), and this is how its parts present it.
    pub fn present<const LEAST: usize>(self) -> Option<BoundedIter<I, MAX, LEAST>> {
        let count = self.iter.len();
        (count != 0 && count >= LEAST).then_some(BoundedIter { iter: self.iter })
    }
}

/// The entries of a chain placed by identity (docs/adr/0199, D7), in the order
/// a codec writes them: the entry of each identity the chain knows that its
/// source places, in the order its document states the identities, then the
/// entries the sender forwards unread. Each entry is an `E`, as the source
/// presents it: a reference to the entry's parts where the parts place it, the
/// consumer's own form where its value presents the chain (docs/adr/0232).
#[derive(Debug, Clone)]
pub struct PlacedWalk<E, F, const K: usize> {
    known: core::array::IntoIter<Option<E>, K>,
    forwarded: F,
}

/// [`PlacedWalk`] of a chain's parts, which place each entry as its parts and
/// hold the forwarded ones in a slice of them.
pub type PlacedEntries<'s, T, const K: usize> = PlacedWalk<&'s T, core::slice::Iter<'s, T>, K>;

impl<E, F: Iterator<Item = E>, const K: usize> Iterator for PlacedWalk<E, F, K> {
    type Item = E;

    fn next(&mut self) -> Option<E> {
        match self.known.by_ref().flatten().next() {
            Some(entry) => Some(entry),
            None => self.forwarded.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let placed = self.placed();
        let (least, most) = self.forwarded.size_hint();
        (
            placed.saturating_add(least),
            most.and_then(|most| most.checked_add(placed)),
        )
    }
}

impl<E, F, const K: usize> PlacedWalk<E, F, K> {
    /// The places still to walk that hold an entry.
    fn placed(&self) -> usize {
        self.known
            .as_slice()
            .iter()
            .filter(|place| place.is_some())
            .count()
    }
}

/// The entries left are the places still to walk that hold one and the
/// forwarded entries still to walk, read from the walk's own state.
impl<E, F: ExactSizeIterator<Item = E>, const K: usize> ExactSizeIterator for PlacedWalk<E, F, K> {
    fn len(&self) -> usize {
        self.placed().saturating_add(self.forwarded.len())
    }
}

/// The entries a chain placed by identity holds (docs/adr/0199, D7): `known`,
/// the place of each identity the chain knows in the order its document states
/// them, then `forwarded`, counted once. A chain's parts hold at most
/// `FORWARDED` forwarded entries, which with a place for each of the `K`
/// identities the build checks is within the chain's bound `MAX`; so the walk
/// is inside its bounds whatever the parts hold, and holds none where they
/// place none.
pub fn placed_entries<'s, T, const K: usize, const FORWARDED: usize, const MAX: usize>(
    known: [Option<&'s T>; K],
    forwarded: &Bounded<crate::table::FrameSlice<'s, T>, FORWARDED>,
) -> BoundedIter<PlacedEntries<'s, T, K>, MAX> {
    placed_walk(
        known,
        BoundedIter::<_, FORWARDED> {
            iter: forwarded.inner().as_slice().iter(),
        },
    )
}

/// The entries of a chain placed by identity as any source presents them
/// (docs/adr/0232): `known`, the entry of each identity the chain knows or
/// none, in the order its document states them, then `forwarded`, a walk of at
/// most `FORWARDED` entries. The build checks that a place for each of the
/// `K` identities and `FORWARDED` more are within the chain's bound `MAX`, so
/// the walk is inside its bounds whatever the source presents. The one walk a
/// chain's parts ([`placed_entries`]) and a consumer's own value write.
pub fn placed_walk<E, F, const K: usize, const FORWARDED: usize, const MAX: usize>(
    known: [Option<E>; K],
    forwarded: BoundedIter<F, FORWARDED>,
) -> BoundedIter<PlacedWalk<E, F, K>, MAX>
where
    F: ExactSizeIterator<Item = E>,
{
    const {
        assert!(
            MAX == usize::MAX || (K <= MAX && FORWARDED <= MAX - K),
            "the places and the forwarded entries hold more than the chain's bound"
        )
    };
    BoundedIter {
        iter: PlacedWalk {
            known: known.into_iter(),
            forwarded: forwarded.iter,
        },
    }
}

impl<I: Iterator, const MAX: usize, const MIN: usize> Iterator for BoundedIter<I, MAX, MIN> {
    type Item = I::Item;

    #[inline]
    fn next(&mut self) -> Option<I::Item> {
        self.iter.next()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

impl<I: ExactSizeIterator, const MAX: usize, const MIN: usize> ExactSizeIterator
    for BoundedIter<I, MAX, MIN>
{
    #[inline]
    fn len(&self) -> usize {
        self.iter.len()
    }
}

/// The walk of entries whose own walk does not count them, held to the count
/// they were found to hold: what [`BoundedIter::counting`] walks, and the walk
/// of a list whose count is read apart from its entries (a view's list over
/// bytes, a run of slices).
///
/// It reports what is left of that count as its length. A source whose entries,
/// walked again, are more or fewer than it counted has broken what an accessor is
/// (a read of a value, docs/adr/0061 §3), and the walk stops the program rather
/// than write a frame whose count disagrees with its entries: no error can be
/// carried where a codec writes it, whose error is its sink's own (docs/adr/0204
/// §4). The stop is the runtime's one (docs/adr/0219, D2): a panic where debug
/// assertions are on, and none in a release build. A walk whose count is its
/// own length never holds this one.
#[derive(Debug, Clone)]
pub struct CountedEntries<I> {
    iter: I,
    remaining: usize,
}

impl<I> CountedEntries<I> {
    /// The walk `entries`, found to hold `count` entries.
    pub(crate) fn of(entries: I, count: usize) -> Self {
        Self {
            iter: entries,
            remaining: count,
        }
    }
}

impl<I: Iterator> Iterator for CountedEntries<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<I::Item> {
        if self.remaining == 0 {
            if self.iter.next().is_some() {
                entries_changed();
            }
            return None;
        }
        self.remaining -= 1;
        match self.iter.next() {
            Some(entry) => Some(entry),
            None => entries_changed(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<I: Iterator> ExactSizeIterator for CountedEntries<I> {
    fn len(&self) -> usize {
        self.remaining
    }
}

/// A list that knows how many entries it holds: what [`Aligned::new`] compares.
pub trait Counted {
    /// How many entries the list holds.
    fn count(&self) -> usize;
}

impl<L: Entries, const MAX: usize, const MIN: usize> Counted for Bounded<L, MAX, MIN> {
    fn count(&self) -> usize {
        self.len()
    }
}

impl<L: Entries> Counted for L {
    fn count(&self) -> usize {
        self.entry_count()
    }
}

/// Two lists of one count (docs/adr/0065 §6 R5): a codec that writes one number
/// for two lists holds both as this, so the number cannot disagree with either.
///
/// The two lists stay what the wire makes them, two runs of entries, so a view
/// holds two spans of bytes and nothing is copied to pair them. The value is made
/// by a constructor that compares them once, as [`Bounded`] is. Its only mutable
/// access is a generated decode's, which fills each list where the value holds
/// it (`refill_first`, `refill_second`, hidden from the documentation) and leaves
/// the two of one count after every call, so it stays what it was checked to be
/// (docs/adr/0065 §6 R5, amendment of 2026-11-05).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aligned<A, B> {
    first: A,
    second: B,
}

impl<A, B> Aligned<A, B> {
    /// `first` and `second` as two lists of one count, or `None` when their
    /// counts differ.
    pub fn new(first: A, second: B) -> Option<Self>
    where
        A: Counted,
        B: Counted,
    {
        (first.count() == second.count()).then_some(Self { first, second })
    }

    /// The first list.
    pub fn first(&self) -> &A {
        &self.first
    }

    /// The second list.
    pub fn second(&self) -> &B {
        &self.second
    }

    /// The two lists, without the fact that they are of one count.
    pub fn into_parts(self) -> (A, B) {
        (self.first, self.second)
    }

    /// How many entries each list holds.
    pub fn len(&self) -> usize
    where
        A: Counted,
    {
        self.first.count()
    }

    /// Whether both lists are empty.
    pub fn is_empty(&self) -> bool
    where
        A: Counted,
    {
        self.len() == 0
    }
}

impl<LA, LB, const MA: usize, const MB: usize> Aligned<Bounded<LA, MA>, Bounded<LB, MB>>
where
    LA: crate::storage::HeldList,
    LB: crate::storage::HeldList,
    LA::Entry: Default,
    LB::Entry: Default,
{
    /// Fill the first list in place, as [`Bounded::refill`] fills a list, where
    /// the value holds it: a decode reads the two lists of one count into the
    /// arm that holds them, since a list moved into an arm copies its whole
    /// capacity (docs/adr/0077 §7).
    ///
    /// The second list then holds as many default entries, so the two are of
    /// one count until [`Self::refill_second`] reads the second. A second list
    /// whose bound is below the first's count is refused as past its bound, and
    /// one whose profile holds fewer entries as past its capacity, which is
    /// what reading it would have answered. On `Err` both lists are empty.
    #[doc(hidden)]
    pub fn refill_first(
        &mut self,
        fill: impl FnOnce(&mut LA) -> Result<(), crate::codec::CodecError>,
    ) -> Result<(), crate::codec::CodecError> {
        let filled = self.first.refill::<LA::Entry>(fill).and_then(|()| {
            let count = SceList::as_slice(&self.first.0).len();
            SceList::clear(&mut self.second.0);
            if count > MB {
                return Err(crate::codec::CodecError::TooManyElements);
            }
            for _ in 0..count {
                SceList::try_push(&mut self.second.0, Default::default())?;
            }
            Ok(())
        });
        if filled.is_err() {
            self.empty_both();
        }
        filled
    }

    /// Fill the second list in place, as [`Self::refill_first`] fills the
    /// first, and hold it to the first's count. The decode reads both by the
    /// one count, each whole, so the two hold different counts only where one
    /// of them was past what its profile holds and kept fewer entries than it
    /// read (docs/adr/0077 §7): a count that differs is `CapacityExceeded`,
    /// said once the second list is read whole. On `Err` both lists are empty.
    #[doc(hidden)]
    pub fn refill_second(
        &mut self,
        fill: impl FnOnce(&mut LB) -> Result<(), crate::codec::CodecError>,
    ) -> Result<(), crate::codec::CodecError> {
        let filled = self.second.refill::<LB::Entry>(fill).and_then(|()| {
            let first = SceList::as_slice(&self.first.0).len();
            if SceList::as_slice(&self.second.0).len() == first {
                Ok(())
            } else {
                Err(crate::codec::CodecError::CapacityExceeded)
            }
        });
        if filled.is_err() {
            self.empty_both();
        }
        filled
    }

    /// Both lists empty, which are of one count: what a refill leaves on `Err`.
    fn empty_both(&mut self) {
        SceList::clear(&mut self.first.0);
        SceList::clear(&mut self.second.0);
    }
}

impl<A: Counted + Default, B: Counted + Default> Default for Aligned<A, B> {
    /// Two default lists. The lists a count is shared by have no fewest entries,
    /// so both start empty.
    fn default() -> Self {
        Self::new(A::default(), B::default()).expect("two lists with no fewest start empty")
    }
}

/// Project the two lists of one count into two owned lists, each where it
/// stands in `src` ([`crate::project`]): what a generated
/// `try_into_owned_in` projects an arm's two lists of one count by, where
/// reading them out first (`into_parts`) would copy both whole. Each
/// projection writes as many entries as its list holds or refuses, so the two
/// owned lists are of the one count `src` was checked to hold; the first
/// refusal ends it, the entries of both lists not reached dropped each once.
pub fn try_collect_aligned<A, B, OA, OB, FA, FB>(
    mut src: Aligned<A, B>,
    fa: FA,
    fb: FB,
) -> Result<Aligned<OA, OB>, crate::codec::CodecError>
where
    A: crate::project::ProjectsInPlace<OA>,
    B: crate::project::ProjectsInPlace<OB>,
    FA: FnMut(A::Entry) -> Result<A::Owned, crate::codec::CodecError>,
    FB: FnMut(B::Entry) -> Result<B::Owned, crate::codec::CodecError>,
{
    use crate::project::sealed::InPlace;
    let first = src.first.try_project_taken(InPlace(()), fa)?;
    let second = src.second.try_project_taken(InPlace(()), fb)?;
    Ok(Aligned { first, second })
}

/// The stop of a counted walk ([`CountedEntries`]): the runtime's one stop
/// (docs/adr/0219, D2), a panic only where debug assertions are on, so each
/// instance costs a call of it and no message of its own.
#[inline(always)]
fn entries_changed() -> ! {
    crate::stop::broken(
        "a list's entries changed between its count and its walk (docs/adr/0061 §3)",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::SceSink;
    use crate::table::{FrameBytes, FrameRun};

    /// A list of at most `N` entries held in the value, the inline profile's.
    type List<T, const N: usize> =
        sce_portable_bytes::BoundedList<T, N, sce_portable_bytes::Inline>;

    #[test]
    fn two_lists_of_one_count_are_held_and_two_of_different_counts_are_not() {
        let three = Bounded::<&[u8], 4>::new(&[1, 2, 3]).expect("within the bound");
        let also_three = Bounded::<&[u16], 8>::new(&[4, 5, 6]).expect("within the bound");
        let two = Bounded::<&[u16], 8>::new(&[4, 5]).expect("within the bound");
        assert!(Aligned::new(three, two).is_none());
        let aligned = Aligned::new(three, also_three).expect("one count");
        assert_eq!(aligned.len(), 3);
        // A list and a source's walks are held the same way.
        let walks = Aligned::new(aligned.first().iter(), aligned.second().iter());
        let (first, second) = walks.expect("a walk keeps its list's count").into_parts();
        assert!(first.eq([&1, &2, &3]));
        assert!(second.eq([&4, &5, &6]));
        assert!(Aligned::new(&[1u8][..], List::<u16, 2>::new()).is_none());
        // The default holds two empty lists, whose counts agree.
        let empty = Aligned::<List<u8, 4>, List<u16, 8>>::default();
        assert!(empty.is_empty());
    }

    /// A run of no entry, of no byte and of no text is each a constant
    /// (`Bounded::empty`), which a constant of a codec's parts holds.
    ///
    /// Turns red where an `EmptyRun` of a form holds anything.
    #[test]
    fn an_empty_run_of_each_form_is_a_constant_that_holds_nothing() {
        const ENTRIES: Bounded<crate::table::FrameSlice<'static, u16>, 4> = Bounded::empty();
        const BYTES: Bounded<FrameRun<'static>, 4> = Bounded::empty();
        const TEXT: Bounded<crate::table::FrameText<'static>, 4> = Bounded::empty();
        const TEXT_RUN: Bounded<crate::table::FrameTextRun<'static>, 4> = Bounded::empty();
        assert!(ENTRIES.inner().as_slice().is_empty());
        assert!(BYTES.inner().is_empty());
        assert_eq!(TEXT.inner().as_str(), "");
        assert!(TEXT_RUN.inner().is_empty() && TEXT_RUN.inner().pieces().is_empty());
    }

    type Pair = Aligned<Bounded<List<u8, 4>, 4>, Bounded<List<u16, 4>, 2>>;

    /// A fill that pushes `entries`, as a generated list decode pushes each
    /// entry it reads.
    fn pushing<T: Copy>(
        entries: &[T],
    ) -> impl FnOnce(&mut List<T, 4>) -> Result<(), crate::codec::CodecError> + '_ {
        move |list| {
            for entry in entries {
                crate::storage::SceList::try_push(list, *entry)?;
            }
            Ok(())
        }
    }

    #[test]
    fn two_lists_of_one_count_filled_in_place_stay_of_one_count_at_every_step() {
        use crate::codec::CodecError;
        let mut pair = Pair::default();
        assert_eq!(pair.refill_first(pushing(&[1u8, 2])), Ok(()));
        // The second holds as many default entries until it is read.
        assert_eq!(pair.first().as_slice(), &[1u8, 2][..]);
        assert_eq!(pair.second().as_slice(), &[0u16, 0][..]);
        assert_eq!(pair.refill_second(pushing(&[7u16, 8])), Ok(()));
        assert_eq!(pair.second().as_slice(), &[7u16, 8][..]);
        assert_eq!(pair.len(), 2);

        // A second list of another count is one whose list, or the first's,
        // held fewer entries than it read: past a capacity, and both emptied.
        assert_eq!(
            pair.refill_second(pushing(&[7u16])),
            Err(CodecError::CapacityExceeded)
        );
        assert!(pair.first().is_empty() && pair.second().is_empty());
        assert_eq!(pair.refill_first(pushing(&[1u8])), Ok(()));
        assert_eq!(
            pair.refill_second(pushing(&[7u16, 8])),
            Err(CodecError::CapacityExceeded)
        );
        assert!(pair.first().is_empty() && pair.second().is_empty());
        // A first list past its capacity leaves both empty, and the second,
        // read whole after it, is past a capacity too.
        assert_eq!(
            pair.refill_first(|_| Err(CodecError::CapacityExceeded)),
            Err(CodecError::CapacityExceeded)
        );
        assert!(pair.first().is_empty() && pair.second().is_empty());
        assert_eq!(
            pair.refill_second(pushing(&[7u16])),
            Err(CodecError::CapacityExceeded)
        );
        assert!(pair.first().is_empty() && pair.second().is_empty());

        // A first list past the second's bound is refused before the second
        // is read, and both are emptied.
        assert_eq!(
            pair.refill_first(pushing(&[1u8, 2, 3])),
            Err(CodecError::TooManyElements)
        );
        assert!(pair.first().is_empty() && pair.second().is_empty());
    }

    #[test]
    fn a_list_read_past_its_capacity_keeps_the_entries_it_held() {
        use crate::codec::CodecError;
        let mut list = Bounded::<List<u8, 4>, 4, 1>::default();
        assert_eq!(
            list.refill(|v| {
                crate::storage::SceList::try_push(v, 7u8)?;
                crate::storage::SceList::try_push(v, 8u8)?;
                Err(CodecError::CapacityExceeded)
            }),
            Err(CodecError::CapacityExceeded)
        );
        assert_eq!(list.as_slice(), &[7u8, 8][..]);
        // Held entries outside the bounds are not kept: none, below the fewest.
        assert_eq!(
            list.refill(|_| Err(CodecError::CapacityExceeded)),
            Err(CodecError::CapacityExceeded)
        );
        assert_eq!(list.as_slice(), &[0u8][..]);
    }

    #[test]
    fn a_list_within_its_bound_is_held_and_one_past_it_is_not() {
        let entries = [1u8, 2, 3];
        assert_eq!(
            Bounded::<&[u8], 3>::new(&entries[..]).map(|l| l.len()),
            Some(3)
        );
        assert!(Bounded::<&[u8], 2>::new(&entries[..]).is_none());
        let empty: &[u8] = &[];
        assert!(Bounded::<&[u8], 0>::new(empty).is_some());
    }

    #[test]
    fn an_array_converts_without_a_check_and_reads_as_its_slice() {
        let list: Bounded<&[u8], 4> = (&[7u8, 8]).into();
        assert_eq!(list.len(), 2);
        assert_eq!(*list.inner(), &[7u8, 8][..]);
        assert_eq!(list.get(1), Some(&8));
        assert_eq!(list.first(), Some(&7));
    }

    #[test]
    fn an_owned_array_is_held_whole_where_its_length_lies_in_the_bounds() {
        let three = Bounded::<List<u8, 4>, 4, 1>::proven([1, 2, 3]);
        assert_eq!(three.as_slice(), &[1u8, 2, 3][..]);
        assert_eq!(three.len(), 3);
        // A list whose capacity is exactly the array's holds every entry.
        let full = Bounded::<List<u8, 3>, 3, 3>::proven([4, 5, 6]);
        assert_eq!(full.as_slice(), &[4u8, 5, 6][..]);
        // A list of none, where the bounds admit none.
        let none = Bounded::<List<u8, 2>, 2>::proven([0u8; 0]);
        assert!(none.is_empty());
    }

    #[test]
    fn a_list_of_one_entry_is_made_without_a_check() {
        let chain = Bounded::<List<u16, 4>, 4, 1>::one(7);
        assert_eq!(chain.as_slice(), &[7u16][..]);
        // A capacity and a bound of one hold it too.
        let only = Bounded::<List<u16, 1>, 1, 1>::one(9);
        assert_eq!(only.as_slice(), &[9u16][..]);
        // A walk of it counts the one entry, as a codec writes it.
        assert_eq!(chain.list_iter::<u16>().len(), 1);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn a_growable_list_is_made_of_an_array_and_of_one_entry() {
        let one = Bounded::<alloc::vec::Vec<u8>, { usize::MAX }, 1>::one(5);
        assert_eq!(one.as_slice(), &[5u8][..]);
        let two = Bounded::<alloc::vec::Vec<u8>, 2>::proven([1, 2]);
        assert_eq!(two.as_slice(), &[1u8, 2][..]);
    }

    #[test]
    fn a_list_held_within_narrower_bounds_is_held_within_wider_ones_unchanged() {
        let entries = [1u8, 2, 3];
        let narrow = Bounded::<&[u8], 4, 2>::new(&entries[..]).expect("within the bounds");
        let wide: Bounded<&[u8], 16, 1> = Bounded::widened(narrow);
        assert_eq!(wide.len(), 3);
        assert_eq!(*wide, &entries[..]);
        // The same bounds are a conversion too, which changes nothing.
        let same: Bounded<&[u8], 4, 2> = Bounded::widened(narrow);
        assert_eq!(same, narrow);
        // An owned list keeps its entries where they are.
        let chain = Bounded::<List<u8, 4>, 4, 1>::one(8);
        let wider: Bounded<List<u8, 4>, 8> = Bounded::widened(chain);
        assert_eq!(wider.as_slice(), &[8u8][..]);
    }

    #[test]
    fn a_constant_holds_bytes_within_their_bounds_by_value() {
        use crate::storage::ArrayBytes;
        const ZID: Bounded<ArrayBytes<16>, 16, 1> = Bounded::proven_const([1, 2, 3, 4]);
        let zid = ZID;
        assert_eq!(*zid.as_bytes(), &[1u8, 2, 3, 4][..]);
        // The same bytes read at run time are the same value: the bytes past
        // the length are zeros in both.
        let read = Bounded::<ArrayBytes<16>, 16, 1>::from_slice(&[1, 2, 3, 4]);
        assert_eq!(read, Ok(ZID));
        assert_ne!(
            Bounded::<ArrayBytes<16>, 16, 1>::from_slice(&[1, 2, 3]),
            Ok(ZID)
        );
        // A run-time read outside the bounds is refused, as a decode is.
        assert_eq!(
            Bounded::<ArrayBytes<16>, 16, 1>::from_slice(&[]),
            Err(crate::codec::CodecError::LengthOutOfRange)
        );
        // Past the buffer's own capacity, the buffer refuses.
        assert_eq!(
            ArrayBytes::<2>::from_slice(&[1, 2, 3]),
            Err(crate::codec::CodecError::CapacityExceeded)
        );
        // Its fewest is one zero byte, and a list of one entry is one byte.
        assert_eq!(
            *Bounded::<ArrayBytes<16>, 16, 1>::default().as_bytes(),
            &[0u8][..]
        );
        assert_eq!(
            *Bounded::<ArrayBytes<4>, 4, 1>::one(9).as_bytes(),
            &[9u8][..]
        );
        assert!(ArrayBytes::<8>::EMPTY.as_slice().is_empty());
    }

    #[test]
    fn the_walk_yields_the_entries_with_their_count() {
        let entries = [1u8, 2, 3];
        let list = Bounded::<&[u8], 8>::new(&entries[..]).unwrap();
        let walk = list.iter();
        assert_eq!(walk.len(), 3);
        assert!(walk.clone().copied().eq([1, 2, 3]));
        let counted = BoundedIter::<_, 3>::new(entries.iter()).unwrap();
        assert_eq!(counted.len(), 3);
        assert!(BoundedIter::<_, 2>::new(entries.iter()).is_none());
        let counting = BoundedIter::<_, 3>::counting(entries.iter()).unwrap();
        assert_eq!(counting.len(), 3);
        assert!(counting.copied().eq([1, 2, 3]));
        assert!(BoundedIter::<_, 2>::counting(entries.iter()).is_none());
    }

    #[test]
    fn bytes_are_held_between_their_bounds_and_an_array_inside_them_costs_no_check() {
        let zid = [1u8; 16];
        assert!(Bytes::<16, 1>::try_from(&zid[..]).is_ok());
        assert_eq!(
            Bytes::<15, 1>::try_from(&zid[..]),
            Err(crate::codec::CodecError::LengthOutOfRange)
        );
        assert!(Bytes::<16, 1>::try_from(&[][..]).is_err());
        let fixed: Bytes<'_, 16, 1> = (&zid).into();
        assert_eq!(fixed.len(), 16);
        assert_eq!(fixed.as_slice(), &zid[..]);
        // It compares with what it holds, as a slice or an array.
        assert_eq!(fixed, &zid[..]);
        assert_eq!(fixed, zid);
        assert_eq!(fixed, &zid);
        assert!(Text::<4>::try_from("ab").unwrap() == "ab");
    }

    #[test]
    fn a_text_is_counted_in_the_bytes_the_wire_carries() {
        // Two characters, four UTF-8 bytes.
        assert!(Text::<4>::try_from("\u{e9}\u{e9}").is_ok());
        assert!(Text::<3>::try_from("\u{e9}\u{e9}").is_err());
        assert_eq!(Text::<4>::try_from("ab").map(|t| t.len()), Ok(2));
    }

    #[test]
    fn the_default_of_bytes_is_their_fewest_zero_bytes() {
        assert_eq!(Bytes::<'_, 16, 1>::default().as_slice(), &[0u8][..]);
        assert_eq!(Text::<'_, 8, 1>::default().len(), 1);
        assert!(Bytes::<'_, 16>::default().is_empty());
        // An exact length: that many zeros, and the array it is.
        assert_eq!(Bytes::<'_, 16, 16>::default().as_slice(), &[0u8; 16][..]);
        let id = [7u8; 16];
        let exact: Bytes<'_, 16, 16> = (&id).into();
        assert_eq!(<[u8; 16]>::from(exact), id);
        assert_eq!(<&[u8; 16]>::from(exact), &id);
    }

    #[test]
    fn an_owned_buffer_is_held_once_checked_and_reads_back_without_a_check() {
        use crate::storage::{SceBytes, SceStr, SceString};
        type InlineBytes<const N: usize> = SceBytes<N, sce_portable_bytes::Inline>;
        type InlineStr<const N: usize> = SceString<N, sce_portable_bytes::Inline>;
        let buf = InlineBytes::<8>::from_slice(&[1, 2, 3]).unwrap();
        assert!(Bounded::<_, 2>::from_buf(buf.clone()).is_none());
        let held = Bounded::<_, 3, 1>::from_buf(buf).unwrap();
        assert_eq!(*held.as_bytes(), &[1u8, 2, 3][..]);
        let copied = Bounded::<InlineBytes<3>, 3, 1>::copied(held.as_bytes()).unwrap();
        assert_eq!(*copied.as_bytes(), *held.as_bytes());
        // A profile whose capacity is below the bound refuses for its capacity.
        assert!(Bounded::<InlineBytes<2>, 3, 1>::copied(held.as_bytes()).is_err());
        // Built by hand, the bounds are checked first and refused as a decode
        // of the same bytes would refuse them.
        assert_eq!(
            Bounded::<InlineBytes<8>, 2>::from_slice(&[1, 2, 3]),
            Err(crate::codec::CodecError::LengthOutOfRange)
        );
        assert_eq!(
            Bounded::<InlineBytes<8>, 3>::from_slice(&[1, 2, 3]).map(|b| b.as_bytes() == [1, 2, 3]),
            Ok(true)
        );
        assert!(Bounded::<InlineStr<8>, 3>::from_text("abcd").is_err());
        let text = InlineStr::<8>::from_view("abc").unwrap();
        assert!(Bounded::<_, 2>::from_str_buf(text.clone()).is_none());
        assert_eq!(
            *Bounded::<_, 3>::from_str_buf(text).unwrap().as_text(),
            "abc"
        );
    }

    #[test]
    fn a_bounded_list_converts_where_its_bound_is_inside_the_bound() {
        let mut list = List::<u8, 4>::new();
        list.push(5).unwrap();
        let bounded: Bounded<List<u8, 4>, 4> = list.into();
        assert_eq!(bounded.iter().copied().next(), Some(5));
    }

    /// docs/adr/0199, D7: the places in their order, an empty place skipped,
    /// then the forwarded entries, counted once; a walk of none is no list
    /// that is there, and one of some is one of at least one.
    ///
    /// Turns red where `PlacedEntries::next` reads the forwarded entries
    /// before the places, or `present` answers a walk of none.
    #[test]
    fn a_chain_placed_by_identity_walks_its_places_in_order_then_what_it_forwards() {
        let (one, three) = (1u8, 3u8);
        let forwarded_entries = [7u8, 8];
        let forwarded = Bounded::<crate::table::FrameSlice<'_, u8>, 3>::new(
            crate::table::FrameSlice::new(&forwarded_entries),
        )
        .unwrap();
        let walk = placed_entries::<_, 3, 3, 6>([Some(&three), None, Some(&one)], &forwarded);
        assert_eq!(walk.len(), 4);
        assert!(walk.clone().copied().eq([3, 1, 7, 8]));
        assert_eq!(walk.present::<1>().map(|w| w.len()), Some(4));
        let none = placed_entries::<u8, 2, 3, 6>([None, None], &Bounded::empty());
        assert_eq!(none.len(), 0);
        assert!(none.clone().next().is_none());
        assert!(none.present::<0>().is_none());
    }

    /// docs/adr/0232: a chain placed by identity whose source presents its
    /// entries by value walks as its parts do: the places in their order, an
    /// empty place skipped, then the forwarded entries, counted once.
    ///
    /// Turns red where `PlacedWalk::next` reads the forwarded entries before
    /// the places, or `PlacedWalk::size_hint` counts an empty place.
    #[test]
    fn a_chain_a_source_places_by_value_walks_as_its_parts_do() {
        let forwarded = BoundedIter::<_, 2>::new([7u8, 8].into_iter()).unwrap();
        let walk = placed_walk::<_, _, 3, 2, 5>([Some(3u8), None, Some(1)], forwarded);
        assert_eq!(walk.len(), 4);
        assert_eq!(walk.size_hint(), (4, Some(4)));
        assert!(walk.clone().eq([3, 1, 7, 8]));
        let mut walked = walk;
        assert_eq!(walked.next(), Some(3));
        assert_eq!(walked.len(), 3);
        let none = placed_walk::<u8, _, 2, 2, 4>(
            [None, None],
            BoundedIter::<_, 2>::new([0u8; 0].into_iter()).unwrap(),
        );
        assert_eq!(none.len(), 0);
        assert!(none.present::<1>().is_none());
    }

    #[test]
    fn a_list_of_one_entry_or_more_holds_none_fewer() {
        let empty: &[u8] = &[];
        assert!(Bounded::<&[u8], 3, 1>::new(empty).is_none());
        assert_eq!(
            Bounded::<&[u8], 3, 1>::new(&[9u8][..]).map(|l| l.len()),
            Some(1)
        );
        let array: Bounded<&[u8], 3, 1> = (&[1u8, 2]).into();
        assert_eq!(array.iter().len(), 2);
        assert!(BoundedIter::<_, 3, 1>::new(empty.iter()).is_none());
        assert!(BoundedIter::<_, 3, 1>::new([4u8].iter()).is_some());
    }

    #[test]
    fn the_default_of_a_list_of_one_entry_or_more_is_one_default_entry() {
        let one = Bounded::<List<u8, 4>, 4, 1>::default();
        assert_eq!(one.as_slice(), &[0u8][..]);
    }

    #[test]
    fn a_refill_keeps_the_list_inside_its_bounds() {
        let mut list = Bounded::<List<u8, 4>, 4, 1>::default();
        list.refill(|v| {
            v.push(7)
                .and_then(|()| v.push(8))
                .map_err(|_| unreachable!("a list of four holds two"))
        })
        .expect("two entries lie inside the bounds");
        assert_eq!(list.as_slice(), &[7u8, 8][..]);
        // A fill that leaves none is a frame cut short, and the list holds its
        // fewest default entries again.
        assert_eq!(
            list.refill(|_| Ok(())),
            Err(crate::codec::CodecError::NeedMoreBytes)
        );
        assert_eq!(list.as_slice(), &[0u8][..]);
        // A fill that fails leaves the list inside its bounds too.
        assert_eq!(
            list.refill(|v| {
                v.clear();
                Err(crate::codec::CodecError::InvalidUtf8)
            }),
            Err(crate::codec::CodecError::InvalidUtf8)
        );
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn an_install_holds_no_entry_until_its_fill_and_the_fill_its_bounds() {
        let mut gated: crate::table::Maybe<Bounded<List<u8, 4>, 4, 1>> =
            crate::table::Maybe::none();
        let installed = gated.get_or_insert_with(Unfilled::unfilled);
        assert!(installed.is_empty());
        installed
            .refill(|v| {
                v.push(5)
                    .map_err(|_| unreachable!("a list of four holds one"))
            })
            .expect("one entry lies inside the bounds");
        assert_eq!(gated.as_option().map(|l| l.as_slice()), Some(&[5u8][..]));
        // A fill that leaves none after an install leaves the fewest default
        // entries, as it does after any list.
        let mut cut: crate::table::Maybe<Bounded<List<u8, 4>, 4, 1>> = crate::table::Maybe::none();
        assert_eq!(
            cut.get_or_insert_with(Unfilled::unfilled)
                .refill(|_| Ok(())),
            Err(crate::codec::CodecError::NeedMoreBytes)
        );
        assert_eq!(cut.as_option().map(|l| l.as_slice()), Some(&[0u8][..]));
    }

    /// A source whose entries are not the same on each walk: one entry on the
    /// count, the number of walks so far on the walk.
    #[derive(Clone)]
    struct Growing<'c> {
        walks: &'c core::cell::Cell<usize>,
        left: usize,
        started: bool,
    }

    impl Iterator for Growing<'_> {
        type Item = ();
        fn next(&mut self) -> Option<()> {
            if !self.started {
                self.started = true;
                self.walks.set(self.walks.get() + 1);
                self.left = self.walks.get();
            }
            if self.left == 0 {
                return None;
            }
            self.left -= 1;
            Some(())
        }
    }

    // A counted walk that breaks its count takes the runtime's one stop, which
    // panics where debug assertions are on (docs/adr/0219, D2).
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a list's entries changed between its count and its walk")]
    fn a_counted_walk_longer_than_its_count_panics() {
        let walks = core::cell::Cell::new(0);
        let source = Growing {
            walks: &walks,
            left: 0,
            started: false,
        };
        let entries = BoundedIter::<_, 8>::counting(source).unwrap();
        assert_eq!(entries.len(), 1);
        for _ in entries {}
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a list's entries changed between its count and its walk")]
    fn a_counted_walk_shorter_than_its_count_panics() {
        let entries = CountedEntries::of([1u8].iter(), 2);
        assert_eq!(entries.len(), 2);
        for _ in entries {}
    }

    /// The length of a walk typed as a slice's own walk: a call of it with any
    /// other walk, the counted one among them, does not compile.
    fn slice_walk_len<T, const MAX: usize, const MIN: usize>(
        walk: &BoundedIter<core::slice::Iter<'_, T>, MAX, MIN>,
    ) -> usize {
        walk.len()
    }

    /// Every walk a source makes of entries held in a slice is the slice's own
    /// walk, with no count beside it, so a codec that writes one holds no stop
    /// for a count its entries could disagree with: the types say so here, and
    /// the walk is no larger than the slice's walk.
    #[test]
    fn a_slice_backed_walk_is_the_slices_own_walk_and_holds_no_count() {
        let entries = [1u8, 2, 3];
        let held = Bounded::<&[u8], 8>::new(&entries[..]).unwrap();
        assert_eq!(slice_walk_len(&held.iter()), 3);
        let framed = Bounded::<crate::table::FrameSlice<'_, u8>, 8>::new(
            crate::table::FrameSlice::new(&entries),
        )
        .unwrap();
        assert_eq!(slice_walk_len(&framed.iter()), 3);
        assert_eq!(
            slice_walk_len(&BoundedIter::<_, 8>::new(entries.iter()).unwrap()),
            3
        );
        let mut list = List::<u8, 4>::new();
        list.push(4).expect("the list holds four");
        list.push(5).expect("the list holds four");
        assert_eq!(slice_walk_len(&BoundedIter::<_, 4>::from(&list)), 2);
        let owned = Bounded::<List<u8, 4>, 4>::new(list).unwrap();
        assert_eq!(slice_walk_len(&owned.list_iter::<u8>()), 2);
        assert_eq!(
            core::mem::size_of::<BoundedIter<core::slice::Iter<'static, u8>, 8>>(),
            core::mem::size_of::<core::slice::Iter<'static, u8>>()
        );
    }

    /// A walk's length is what its own walk has left, read again after each
    /// entry: the count a codec reads before the first entry is the number it
    /// then walks.
    #[test]
    fn a_walk_reports_what_it_has_left_to_walk() {
        let entries = [1u8, 2, 3];
        let held = Bounded::<&[u8], 8>::new(&entries[..]).unwrap();
        let mut walk = held.iter().map(|entry| entry + 1);
        assert_eq!(walk.len(), 3);
        assert_eq!(walk.next(), Some(2));
        assert_eq!(walk.len(), 2);
        assert_eq!(walk.by_ref().count(), 2);
        assert_eq!(walk.len(), 0);
        assert_eq!(walk.next(), None);
    }

    /// The walk of a chain placed by identity counts the places still to walk
    /// that hold an entry and the forwarded entries still to walk, so its
    /// length is what it yields at every step.
    #[test]
    fn a_placed_walk_counts_what_it_has_left_to_walk() {
        let (first, second) = (1u8, 2u8);
        let forwarded = [7u8, 8];
        let rest = Bounded::<crate::table::FrameSlice<'_, u8>, 2>::new(
            crate::table::FrameSlice::new(&forwarded),
        )
        .unwrap();
        let mut walk = placed_entries::<u8, 3, 2, 5>([Some(&first), None, Some(&second)], &rest);
        for (left, entry) in [(4, 1u8), (3, 2), (2, 7), (1, 8)] {
            assert_eq!(walk.len(), left);
            assert_eq!(walk.next(), Some(&entry));
        }
        assert_eq!(walk.len(), 0);
        assert_eq!(walk.next(), None);
    }

    /// A sink that keeps what it is handed and how many writes handed it.
    #[derive(Default)]
    struct Recording {
        bytes: heapless::Vec<u8, 32>,
        writes: usize,
    }

    impl SceSink for Recording {
        type Error = core::convert::Infallible;

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
            self.writes += 1;
            self.bytes
                .extend_from_slice(bytes)
                .expect("a test writes at most 32 bytes");
            Ok(())
        }

        fn position(&self) -> usize {
            self.bytes.len()
        }

        fn write_u8(&mut self, b: u8) -> Result<(), Self::Error> {
            self.write_bytes(&[b])
        }
    }

    /// A run is all zero where none of its slices holds a byte that is not
    /// zero, however it is cut, and a run of no byte is all zero.
    ///
    /// Turns red where `all_zero` reads one slice of a run alone, or holds
    /// an empty run to have a byte that is not zero.
    #[test]
    fn a_run_is_all_zero_where_no_slice_holds_another_byte() {
        let zeros = [
            FrameBytes::new(&[0, 0]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[0]),
        ];
        assert!(all_zero(&FrameRun::new(&zeros)));
        let late = [FrameBytes::new(&[0, 0]), FrameBytes::new(&[0, 7])];
        assert!(!all_zero(&FrameRun::new(&late)));
        let early = [FrameBytes::new(&[1]), FrameBytes::new(&[0])];
        assert!(!all_zero(&FrameRun::new(&early)));
        assert!(all_zero(&FrameRun::new(&[])));
        assert!(all_zero(&&[0u8, 0][..]));
        assert!(!all_zero(&&[0u8, 0x80][..]));
        assert!(all_zero(&&[0u8; 0][..]));
        let held = Bounded::<FrameRun<'_>, 4>::new(FrameRun::new(&late)).expect("four bytes");
        assert!(!all_zero(held.inner()));
    }

    #[test]
    fn a_run_is_as_long_as_its_slices_together_and_keeps_their_order() {
        let pieces = [
            FrameBytes::new(&[1, 2]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[3]),
            FrameBytes::new(&[4, 5]),
        ];
        let run = FrameRun::new(&pieces);
        assert_eq!(run.entry_count(), 5);
        assert_eq!(run.len(), 5);
        assert_eq!(run.pieces().map(|pieces| pieces.len()), Some(4));
        let mut lengths = [usize::MAX; 4];
        let mut handed = 0;
        run.each(OnBytes::new(&mut |slice: &[u8]| {
            lengths[handed] = slice.len();
            handed += 1;
        }));
        assert_eq!((lengths, handed), ([2, 0, 1, 2], 4));
        assert!(run.entries().eq([1, 2, 3, 4, 5]));
        let none = [FrameBytes::new(&[]), FrameBytes::new(&[])];
        assert_eq!(FrameRun::new(&none).entry_count(), 0);
        assert!(FrameRun::new(&[]).is_empty());
        assert!(FrameRun::empty().is_empty());
    }

    #[test]
    fn a_run_is_written_one_write_for_each_slice_in_order() {
        let pieces = [
            FrameBytes::new(&[1, 2]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[3]),
            FrameBytes::new(&[4, 5]),
        ];
        let mut gathered = Recording::default();
        let Ok(()) = FrameRun::new(&pieces).write_to(&mut gathered);
        assert_eq!(gathered.bytes.as_slice(), &[1, 2, 3, 4, 5]);
        assert_eq!(gathered.writes, pieces.len());
        // One slice is a run of one: one write of the whole.
        let whole: &[u8] = &[1, 2, 3, 4, 5];
        let mut one = Recording::default();
        let Ok(()) = whole.write_to(&mut one);
        assert_eq!(one.bytes, gathered.bytes);
        assert_eq!(one.writes, 1);
        // A run of one lent slice writes it by one write too.
        let lent = FrameBytes::new(whole);
        let mut of_one = Recording::default();
        let Ok(()) = FrameRun::one(&lent).write_to(&mut of_one);
        assert_eq!(of_one.bytes, gathered.bytes);
        assert_eq!(of_one.writes, 1);
        // A bounded run writes through its run.
        let bounded = Bounded::<FrameRun<'_>, 8>::new(FrameRun::new(&pieces)).expect("five bytes");
        let mut through = Recording::default();
        let Ok(()) = bounded.write_to(&mut through);
        assert_eq!(through.bytes, gathered.bytes);
        assert_eq!(through.writes, pieces.len());
    }

    #[test]
    fn a_run_is_bounded_by_its_bytes_not_by_its_slices() {
        let pieces = [
            FrameBytes::new(&[1, 2, 3]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[4, 5]),
        ];
        // Three slices of five bytes: past a bound of four bytes, which three
        // slices are not.
        assert!(Bounded::<FrameRun<'_>, 4>::new(FrameRun::new(&pieces)).is_none());
        let at_most = Bounded::<FrameRun<'_>, 5>::new(FrameRun::new(&pieces))
            .expect("five bytes lie inside a bound of five");
        assert_eq!(at_most.len(), 5);
        assert!(!at_most.is_empty());
        // The fewest bytes are counted the same way.
        assert!(Bounded::<FrameRun<'_>, 8, 6>::new(FrameRun::new(&pieces)).is_none());
        assert!(Bounded::<FrameRun<'_>, 8, 5>::new(FrameRun::new(&pieces)).is_some());
        let empty = [FrameBytes::new(&[]), FrameBytes::new(&[])];
        assert!(Bounded::<FrameRun<'_>, 8, 1>::new(FrameRun::new(&empty)).is_none());
        // A bare list of slices is a list, counted by the slice.
        assert!(Bounded::<&[FrameBytes<'_>], 4>::new(&pieces[..]).is_some());
    }

    #[test]
    fn a_run_lent_from_bytes_keeps_their_bound_and_their_place() {
        let frame: &[u8] = &[1, 2, 3];
        let bytes = Bytes::<'_, 4, 1>::try_from(frame).expect("three bytes");
        let run = Bounded::<FrameRun<'_>, 4, 1>::lent(&bytes);
        assert_eq!(run.len(), 3);
        let pieces = run.pieces().expect("a run lent from bytes is laid out");
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].as_slice().as_ptr(), frame.as_ptr());
        assert!(run.same_bytes(&bytes));
    }

    #[test]
    fn two_runs_are_the_same_where_their_bytes_are_however_they_are_cut() {
        let cut = [
            FrameBytes::new(&[1]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[2, 3, 4]),
        ];
        let other = [FrameBytes::new(&[1, 2, 3]), FrameBytes::new(&[4])];
        let whole: &[u8] = &[1, 2, 3, 4];
        assert!(FrameRun::new(&cut).same_bytes(&FrameRun::new(&other)));
        assert!(FrameRun::new(&cut).same_bytes(&whole));
        assert!(whole.same_bytes(&FrameRun::new(&other)));
        assert_eq!(FrameRun::new(&cut), FrameRun::new(&other));
        let shorter: &[u8] = &[1, 2, 3];
        let longer: &[u8] = &[1, 2, 3, 4, 5];
        let differs: &[u8] = &[1, 2, 3, 5];
        assert!(!FrameRun::new(&cut).same_bytes(&shorter));
        assert!(!FrameRun::new(&cut).same_bytes(&longer));
        assert!(!FrameRun::new(&cut).same_bytes(&differs));
        assert_ne!(
            FrameRun::new(&cut),
            FrameRun::new(&[FrameBytes::new(differs)])
        );
        let gathered = Bounded::<FrameRun<'_>, 8>::new(FrameRun::new(&cut)).expect("four bytes");
        let bytes = Bytes::<'_, 4>::try_from(whole).expect("four bytes");
        assert!(gathered.same_bytes(&bytes));
        assert!(bytes.same_bytes(&gathered));
    }

    /// A run a test lends by walking `slices`, whose length is `said`: the
    /// bytes of its slices, unless a test makes it say otherwise.
    struct Walk<'s> {
        slices: &'s [&'s [u8]],
        said: usize,
    }

    impl<'s> Walk<'s> {
        /// The walk of `slices`, which says their bytes together.
        fn of(slices: &'s [&'s [u8]]) -> Self {
            Self {
                slices,
                said: slices.iter().map(|s| s.len()).sum(),
            }
        }
    }

    impl RunWalk for Walk<'_> {
        fn len(&self) -> usize {
            self.said
        }

        fn each(&self, mut f: OnBytes<'_>) {
            for slice in self.slices {
                f.call(slice);
            }
        }
    }

    // A run its sender walks writes, one write for each slice, the bytes the
    // run of the same slices laid out writes, and its length, which a length
    // prefix is written from, is the same: the codec holds one writer of a run
    // whichever form a sender lends (docs/adr/0204).
    #[test]
    fn a_walked_run_writes_the_bytes_and_the_length_of_the_run_laid_out() {
        let slices: [&[u8]; 4] = [&[1, 2], &[], &[3], &[4, 5]];
        let pieces = slices.map(FrameBytes::new);
        let walk = Walk::of(&slices);
        let walked = FrameRun::walked(&walk);
        let laid = FrameRun::new(&pieces);
        assert_eq!(walked.len(), 5);
        assert_eq!(walked.entry_count(), laid.entry_count());
        assert!(walked.pieces().is_none());
        assert!(walked.entries().eq(laid.entries()));
        let mut by_walk = Recording::default();
        let Ok(()) = walked.write_to(&mut by_walk);
        let mut by_laid = Recording::default();
        let Ok(()) = laid.write_to(&mut by_laid);
        assert_eq!(by_walk.bytes, by_laid.bytes);
        assert_eq!(by_walk.writes, slices.len());
        // Held to a field's bound by its bytes, as the run laid out is, and
        // counted to the same length.
        let walked = Bounded::<FrameRun<'_>, 8>::new(walked).expect("five bytes");
        let laid = Bounded::<FrameRun<'_>, 8>::new(laid).expect("five bytes");
        assert_eq!(walked.len(), laid.len());
        assert!(Bounded::<FrameRun<'_>, 4>::new(FrameRun::walked(&walk)).is_none());
        let mut through = Recording::default();
        let Ok(()) = walked.write_to(&mut through);
        assert_eq!(through.bytes, by_laid.bytes);
        // And it is the same run.
        assert!(walked.same_bytes(&laid) && laid.same_bytes(&walked));
        assert_eq!(*walked.inner(), *laid.inner());
    }

    #[test]
    fn a_walked_run_is_the_same_as_any_run_of_its_bytes_however_cut() {
        let cut: [&[u8]; 3] = [&[1], &[], &[2, 3, 4]];
        let other: [&[u8]; 2] = [&[1, 2, 3], &[4]];
        let (cut, other) = (Walk::of(&cut), Walk::of(&other));
        let laid = [FrameBytes::new(&[1, 2]), FrameBytes::new(&[3, 4])];
        let whole: &[u8] = &[1, 2, 3, 4];
        assert!(FrameRun::walked(&cut).same_bytes(&FrameRun::walked(&other)));
        assert!(FrameRun::walked(&cut).same_bytes(&whole));
        assert!(whole.same_bytes(&FrameRun::walked(&other)));
        assert_eq!(FrameRun::walked(&cut), FrameRun::new(&laid));
        assert_eq!(FrameRun::new(&laid), FrameRun::walked(&other));
        let differs: [&[u8]; 2] = [&[1, 2], &[3, 5]];
        let shorter: [&[u8]; 1] = [&[1, 2, 3]];
        let longer: [&[u8]; 2] = [&[1, 2, 3, 4], &[5]];
        for unlike in [&differs[..], &shorter[..], &longer[..]] {
            let unlike = Walk::of(unlike);
            assert_ne!(FrameRun::walked(&cut), FrameRun::walked(&unlike));
            assert!(!FrameRun::new(&laid).same_bytes(&FrameRun::walked(&unlike)));
            assert!(!FrameRun::walked(&unlike).same_bytes(&whole));
        }
    }

    #[test]
    fn a_walked_run_of_no_slice_is_empty() {
        let no_slice: [&[u8]; 0] = [];
        let none = Walk::of(&no_slice);
        let run = FrameRun::walked(&none);
        assert!(run.is_empty());
        assert_eq!(run.len(), 0);
        assert_eq!(run.entries().next(), None);
        assert_eq!(run, FrameRun::empty());
        let mut written = Recording::default();
        let Ok(()) = run.write_to(&mut written);
        assert_eq!((written.writes, written.bytes.len()), (0, 0));
        assert!(Bounded::<FrameRun<'_>, 8, 1>::new(run).is_none());
        // Slices that hold no byte make no byte either.
        let blanks: [&[u8]; 2] = [&[], &[]];
        assert!(FrameRun::walked(&Walk::of(&blanks)).is_empty());
    }

    // A walk whose length says another count than the bytes it hands has had
    // its length prefix written already, so its write stops by name, as a list
    // whose walk is not its count does (docs/adr/0061 §3, docs/adr/0204): a
    // panic where debug assertions are on (docs/adr/0219, D2).
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a byte run's walk handed other bytes than its length")]
    fn a_walk_that_hands_fewer_bytes_than_its_length_panics_by_name() {
        let slices: [&[u8]; 2] = [&[1, 2], &[3]];
        let lying = Walk {
            slices: &slices,
            said: 4,
        };
        let mut written = Recording::default();
        let Ok(()) = FrameRun::walked(&lying).write_to(&mut written);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a byte run's walk handed other bytes than its length")]
    fn a_walk_that_hands_more_bytes_than_its_length_panics_by_name() {
        let slices: [&[u8]; 2] = [&[1, 2], &[3]];
        let lying = Walk {
            slices: &slices,
            said: 2,
        };
        let mut written = Recording::default();
        let Ok(()) = FrameRun::walked(&lying).write_to(&mut written);
    }

    /// A walk that counts how often its length is asked.
    struct Asked<'s> {
        slices: &'s [&'s [u8]],
        asks: core::sync::atomic::AtomicUsize,
    }

    impl RunWalk for Asked<'_> {
        fn len(&self) -> usize {
            self.asks
                .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            self.slices.iter().map(|s| s.len()).sum()
        }

        fn each(&self, mut f: OnBytes<'_>) {
            for slice in self.slices {
                f.call(slice);
            }
        }
    }

    // A walked run asks its walker's length once, where it is made, and keeps
    // the answer: its bound, the length a prefix is written from and the count
    // its write is held to are read from the run, so an encode calls through
    // the walker for its slices alone, in the one function that writes them
    // (docs/adr/0204, decision 8).
    #[test]
    fn a_walked_run_asks_its_walkers_length_once_where_it_is_made() {
        let slices: [&[u8]; 3] = [&[1, 2], &[], &[3]];
        let walk = Asked {
            slices: &slices,
            asks: core::sync::atomic::AtomicUsize::new(0),
        };
        let asks = || walk.asks.load(core::sync::atomic::Ordering::Relaxed);
        let run = FrameRun::walked(&walk);
        assert_eq!(asks(), 1);
        assert_eq!(
            (run.len(), run.entry_count(), run.is_empty()),
            (3, 3, false)
        );
        let bounded = Bounded::<FrameRun<'_>, 8>::new(run).expect("three bytes");
        assert_eq!(bounded.len(), 3);
        let mut written = Recording::default();
        let Ok(()) = bounded.write_to(&mut written);
        assert_eq!(written.bytes.as_slice(), &[1, 2, 3]);
        assert_eq!(written.writes, slices.len());
        assert_eq!(asks(), 1);
    }

    // The length a walked run keeps takes no word of a parts value: a run of
    // either form is three words, the form told by the walker's pointer
    // (docs/adr/0204, decision 7).
    #[test]
    fn a_run_of_either_form_is_three_words() {
        assert_eq!(
            core::mem::size_of::<FrameRun<'_>>(),
            3 * core::mem::size_of::<usize>()
        );
    }

    #[test]
    fn bytes_and_text_read_as_what_they_borrow_and_lend_its_place() {
        let frame: &[u8] = &[1, 2, 3];
        let bytes = Bytes::<'_, 4, 1>::try_from(frame).expect("three bytes");
        assert_eq!(bytes, frame);
        assert_eq!(bytes.as_slice().as_ptr(), frame.as_ptr());
        assert_eq!(bytes.len(), 3);
        let text = Text::<'_, 4>::try_from("ab").expect("two bytes");
        assert_eq!(text, "ab");
        assert_eq!(text.as_str(), "ab");
        // A slice read as bytes lends what the frame holds: `FrameBytes` is the
        // place a table writes, two words, whatever the compiler makes a slice.
        assert_eq!(
            core::mem::size_of::<Bytes<'_, 4>>(),
            2 * core::mem::size_of::<usize>()
        );
        let mut buf = [0u8; 8];
        let mut sink = crate::codec::SliceSink::new(&mut buf);
        bytes.write_to(&mut sink).expect("room for three bytes");
        assert_eq!(&sink.into_written()[..], frame);
        let id: Bounded<crate::table::FrameBytes<'_>, 2, 2> = (&[7u8, 8]).into();
        assert_eq!(id, [7, 8]);
    }

    /// A text a sender gathers from pieces is held to its bound by the bytes
    /// of its pieces together, once, and refused past it with the error a text
    /// of one piece is refused with (docs/adr/0180, amendment of 2026-12-17).
    #[test]
    fn a_text_in_pieces_is_bounded_by_the_bytes_of_its_pieces_together() {
        use crate::codec::CodecError;
        use crate::table::{FrameText, FrameTextRun};
        let pieces = [FrameText::new("ns/"), FrameText::new("key")];
        // Each piece holds three bytes, inside a bound of five; together they
        // hold six, past it.
        assert!(Bounded::<FrameTextRun<'_>, 5>::new(FrameTextRun::new(&pieces)).is_none());
        assert_eq!(
            Bounded::<FrameTextRun<'_>, 5>::try_from(FrameTextRun::new(&pieces)).err(),
            Some(CodecError::LengthOutOfRange)
        );
        assert_eq!(
            Text::<'_, 5>::try_from("ns/key").err(),
            Some(CodecError::LengthOutOfRange),
            "the one text of the same bytes is refused with the same error"
        );
        let held = Bounded::<FrameTextRun<'_>, 6>::try_from(FrameTextRun::new(&pieces))
            .expect("six bytes lie inside a bound of six");
        assert_eq!(held.len(), 6);
        assert!(held == "ns/key");
        assert!(held != "keyns/");
        // The fewest bytes are counted on the sum too.
        assert!(Bounded::<FrameTextRun<'_>, 8, 7>::new(FrameTextRun::new(&pieces)).is_none());
        assert!(Bounded::<FrameTextRun<'_>, 8, 6>::new(FrameTextRun::new(&pieces)).is_some());
        assert!(Bounded::<FrameTextRun<'_>, 8, 1>::new(FrameTextRun::empty()).is_none());
    }

    /// A text in pieces is written by the write of a run: each piece by one
    /// write, in order, so the pieces in another order are another text, and
    /// one piece is the run of one, as a text a frame lends is.
    #[test]
    fn a_text_in_pieces_is_written_in_order_by_the_write_of_a_run() {
        use crate::table::{FrameText, FrameTextRun};
        let pieces = [
            FrameText::new("ns/"),
            FrameText::new(""),
            FrameText::new("key"),
        ];
        let run = FrameTextRun::new(&pieces);
        let mut gathered = Recording::default();
        let Ok(()) = run.write_to(&mut gathered);
        assert_eq!(gathered.bytes.as_slice(), b"ns/key");
        assert_eq!(gathered.writes, pieces.len());
        let mut as_run = Recording::default();
        let Ok(()) = run.as_run().write_to(&mut as_run);
        assert_eq!(as_run.bytes, gathered.bytes);
        assert_eq!(as_run.writes, gathered.writes);
        let swapped = [FrameText::new("key"), FrameText::new("ns/")];
        let mut other = Recording::default();
        let Ok(()) = FrameTextRun::new(&swapped).write_to(&mut other);
        assert_eq!(other.bytes.as_slice(), b"keyns/");
        let whole = FrameText::new("ns/key");
        let mut of_one = Recording::default();
        let Ok(()) = FrameTextRun::one(&whole).write_to(&mut of_one);
        assert_eq!(of_one.bytes, gathered.bytes);
        assert_eq!(of_one.writes, 1);
        let mut lent = Recording::default();
        let Ok(()) = whole.write_to(&mut lent);
        assert_eq!(lent.bytes, gathered.bytes);
        assert_eq!(lent.writes, 1);
        // The pieces read back in order, and the run's bytes are theirs.
        assert!(run
            .pieces()
            .iter()
            .map(|piece| piece.as_str())
            .eq(["ns/", "", "key"]));
        assert!(run.entries().eq(*b"ns/key"));
        assert_eq!(run, FrameTextRun::one(&whole));
        assert_ne!(run, FrameTextRun::new(&swapped));
        // A text a value holds is lent to the parts as a run of its one piece.
        let text = Text::<'_, 8>::try_from("ns/key").expect("six bytes lie inside eight");
        let lent_run = Bounded::<FrameTextRun<'_>, 8>::lent(&text);
        assert!(lent_run == "ns/key");
        let mut through = Recording::default();
        let Ok(()) = lent_run.write_to(&mut through);
        assert_eq!(through.bytes, gathered.bytes);
        assert_eq!(through.writes, 1);
    }
}
