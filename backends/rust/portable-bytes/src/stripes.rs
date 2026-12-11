// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A run its host lends cut into stripes of one length, and a map whose values
//! lie in one (docs/adr/0206, D4).
//!
//! A bound of a machine's variable may be a value the machine reads when it is
//! opened (`bytes[@room]`), so the storage of a value held at each slot of a
//! collection is a run of that value times the slots of the collection, lent by
//! whoever opens the machine: the value held in slot `s` is the stripe
//! `[s * width, (s + 1) * width)` of the run, its length kept in the slot. That
//! is the row-major layout of an array whose extents are given at run time (C99
//! 6.7.6.2): the place of a stripe is computed from the extents, and nothing is
//! taken from a heap. An entry of a map stays in its slot from the put that
//! inserts it to the remove that takes it out (docs/adr/0154, D2), so the stripe
//! a slot names is the entry's while the entry is held, and a put that replaces
//! a value writes its stripe in place.

use core::fmt;

use crate::map::{
    BoundedMap, Keyed, MapCursor, MapKey, MapOrder, MapStorage, PutOrder, PutOutcome, RemoveOutcome,
};
use crate::CapacityExceeded;

/// A run of `T` its host lends, cut into [`Self::count`] stripes of
/// [`Self::width`] each, numbered from 0: stripe `s` is the elements
/// `[s * width, (s + 1) * width)` of the run (docs/adr/0206, D4). A run longer
/// than the stripes need is used to its need, and the rest is left as it was.
pub struct Stripes<'a, T> {
    run: &'a mut [T],
    width: usize,
    count: usize,
}

/// Why a run was refused where it is cut into stripes ([`Stripes::over`]), or
/// where stripes are given to a map ([`StripedMap::over`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripesRefused {
    /// The stripes' count times their width is past what an index counts.
    Overflow {
        /// How many stripes were asked for.
        count: usize,
        /// How long each was to be.
        width: usize,
    },
    /// The run is shorter than the stripes need.
    Short {
        /// How many elements the stripes need.
        needs: usize,
        /// How many the run holds.
        lent: usize,
    },
    /// A map was given fewer stripes than the slots it may take.
    TooFew {
        /// How many stripes there are.
        stripes: usize,
        /// How many slots the map may take.
        slots: usize,
    },
}

impl fmt::Display for StripesRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow { count, width } => write!(
                f,
                "{count} stripes of {width} elements are past what an index counts"
            ),
            Self::Short { needs, lent } => write!(
                f,
                "the stripes need a run of {needs} elements, and one of {lent} was lent"
            ),
            Self::TooFew { stripes, slots } => write!(
                f,
                "a map that may take {slots} slots was given {stripes} stripes"
            ),
        }
    }
}

impl<'a, T> Stripes<'a, T> {
    /// `count` stripes of `width` elements over `run`: the first
    /// `count * width` elements of it, refused where that product is past what an
    /// index counts ([`StripesRefused::Overflow`]) or longer than the run
    /// ([`StripesRefused::Short`]).
    pub fn over(run: &'a mut [T], count: usize, width: usize) -> Result<Self, StripesRefused> {
        let needs = count
            .checked_mul(width)
            .ok_or(StripesRefused::Overflow { count, width })?;
        let lent = run.len();
        if lent < needs {
            return Err(StripesRefused::Short { needs, lent });
        }
        let (run, _) = run.split_at_mut(needs);
        Ok(Self { run, width, count })
    }

    /// How many elements each stripe holds at most.
    pub const fn width(&self) -> usize {
        self.width
    }

    /// How many stripes the run is cut into.
    pub const fn count(&self) -> usize {
        self.count
    }

    /// The stripe numbered `number`, whole; none past the last.
    pub fn stripe(&self, number: usize) -> Option<&[T]> {
        if number >= self.count {
            return None;
        }
        // Below `count`, so the stripe ends within the `count * width` elements
        // of the run, a product `over` checked.
        let start = number * self.width;
        self.run.get(start..start + self.width)
    }

    /// The stripe numbered `number`, whole, to be written; none past the last.
    pub fn stripe_mut(&mut self, number: usize) -> Option<&mut [T]> {
        if number >= self.count {
            return None;
        }
        let start = number * self.width;
        self.run.get_mut(start..start + self.width)
    }

    /// The first `length` elements of the stripe numbered `number`: the value a
    /// slot holds whose length it keeps. None past the last stripe, and for a
    /// length past the stripe's width.
    pub fn held(&self, number: usize, length: usize) -> Option<&[T]> {
        self.stripe(number)?.get(..length)
    }

    /// The length of `value` where a stripe holds it, refused past the width
    /// ([`CapacityExceeded`], as a byte string refuses past its bound): what a
    /// write of a value of a bound the build could not prove is checked by
    /// where it is written (docs/adr/0206, D5 item 1).
    pub fn fits(&self, value: &[T]) -> Result<u32, CapacityExceeded> {
        if value.len() > self.width {
            return Err(CapacityExceeded);
        }
        u32::try_from(value.len()).map_err(|_| CapacityExceeded)
    }
}

impl<T: Copy> Stripes<'_, T> {
    /// Write `value` at the front of the stripe numbered `number`, answering
    /// its length: refused past the width, and past the last stripe, where
    /// nothing is written.
    pub fn write(&mut self, number: usize, value: &[T]) -> Result<u32, CapacityExceeded> {
        let length = self.fits(value)?;
        let stripe = self.stripe_mut(number).ok_or(CapacityExceeded)?;
        let front = stripe.get_mut(..value.len()).ok_or(CapacityExceeded)?;
        front.copy_from_slice(value);
        Ok(length)
    }
}

impl<T> fmt::Debug for Stripes<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stripes")
            .field("count", &self.count)
            .field("width", &self.width)
            .finish()
    }
}

/// A map whose value at each key is a run of `T` held in the stripe of the
/// slot the entry stands in (docs/adr/0206, D4): `map<K, bytes[@room]>[@n]`
/// holds its keys and each value's length in a [`BoundedMap`] of the storage
/// `S` and its values in [`Stripes`] of `room` bytes, one for each slot the
/// map may take. A [`Lent`](crate::Lent) or a
/// [`LentIndexed`](crate::LentIndexed) map is lent its slots at its open, its
/// limit the open count, and a map of a bound of the build holds its `N`
/// slots; the stripes are lent either way.
///
/// What a document sees of it is what it sees of a map of byte strings or of
/// texts of the bound `width`: its order, what a put and a remove answer, its
/// count and what it holds at each key. A put of a value longer than the width
/// writes nothing ([`CapacityExceeded`]), so the map is as it was.
pub struct StripedMap<'a, K, T, const N: usize, S: MapStorage, O = PutOrder> {
    map: BoundedMap<K, u32, N, S, O>,
    stripes: Stripes<'a, T>,
}

impl<'a, K, T, const N: usize, S: MapStorage, O> StripedMap<'a, K, T, N, S, O> {
    /// The map `map`, emptied, with its values in `stripes`: refused where
    /// there are fewer stripes than the slots the map may take
    /// ([`StripesRefused::TooFew`]).
    pub fn over(
        mut map: BoundedMap<K, u32, N, S, O>,
        stripes: Stripes<'a, T>,
    ) -> Result<Self, StripesRefused> {
        let slots = map.limit();
        if stripes.count() < slots {
            return Err(StripesRefused::TooFew {
                stripes: stripes.count(),
                slots,
            });
        }
        map.clear();
        Ok(Self { map, stripes })
    }

    /// How many entries the map holds.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Whether the map holds no entry.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// How many entries the map may hold ([`BoundedMap::limit`]).
    pub fn limit(&self) -> usize {
        self.map.limit()
    }

    /// The most elements a value it holds may have: the stripes' width.
    pub fn width(&self) -> usize {
        self.stripes.width()
    }

    /// Empty the map; its slots and its stripes are kept for the entries it
    /// takes next.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// The position of the first entry in the map's order, or `None` for an
    /// empty map.
    pub fn first(&self) -> Option<MapCursor<S::Generation>> {
        self.map.first()
    }

    /// The position of the entry after `at`, or `None` after the last.
    pub fn next_after(&self, at: MapCursor<S::Generation>) -> Option<MapCursor<S::Generation>> {
        self.map.next_after(at)
    }

    /// The key of the entry at `at`.
    ///
    /// # Panics
    ///
    /// As [`BoundedMap::key_at`].
    pub fn key_at(&self, at: MapCursor<S::Generation>) -> &K {
        self.map.key_at(at)
    }

    /// The value of the entry at `at`, where its stripe holds it.
    ///
    /// # Panics
    ///
    /// As [`BoundedMap::value_at`].
    pub fn value_at(&self, at: MapCursor<S::Generation>) -> &[T] {
        let length = *self.map.value_at(at) as usize;
        self.stripes
            .held(at.slot_number() as usize, length)
            .unwrap_or(&[])
    }

    /// The entries in the map's order, each its key and its value.
    pub fn iter(&self) -> StripedIter<'_, 'a, K, T, N, S, O> {
        StripedIter {
            map: self,
            at: self.first(),
        }
    }
}

impl<K: MapKey, T, const N: usize, S: MapStorage, O> StripedMap<'_, K, T, N, S, O> {
    /// Whether `key` is one of its keys.
    pub fn contains_key<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.map.contains_key(key)
    }

    /// The value at `key`, where its stripe holds it, or `None` where the key
    /// is absent.
    pub fn get<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<&[T]> {
        let at = self.map.find(key).position()?;
        Some(self.value_at(at))
    }
}

impl<K: MapKey, T, const N: usize, S: MapStorage, O: MapOrder<K>> StripedMap<'_, K, T, N, S, O> {
    /// Take the entry at `key` out of the map, the others keeping their order
    /// and their slots; the stripe of its slot is the next entry's to take it.
    /// Under the order the map's own remove unlinks a slot by
    /// ([`BoundedMap::remove`]).
    pub fn remove<Q: MapKey + ?Sized>(&mut self, key: &Q) -> RemoveOutcome {
        self.map.remove(key)
    }
}

impl<K: MapKey, T: Copy, const N: usize, S: MapStorage, O: MapOrder<K>>
    StripedMap<'_, K, T, N, S, O>
{
    /// Set the value at `key` to a copy of `value`, written in the stripe of
    /// the slot the entry stands in, as [`BoundedMap::put`] sets it: a key that
    /// is present keeps its place and its slot, and one that is absent takes a
    /// slot while the map holds fewer entries than its limit; into a full map
    /// an absent key is not put ([`PutOutcome::Full`]). A value longer than
    /// the width is refused before anything is written ([`CapacityExceeded`]),
    /// so the map is as it was.
    pub fn put(&mut self, key: K, value: &[T]) -> Result<PutOutcome, CapacityExceeded> {
        let length = self.stripes.fits(value)?;
        let mut found = self.map.find(&key);
        let outcome = self.map.put_found(&mut found, key, length);
        if outcome != PutOutcome::Full {
            if let Some(at) = found.position() {
                self.stripes.write(at.slot_number() as usize, value)?;
            }
        }
        Ok(outcome)
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O> StripedMap<'_, K, u8, N, S, O> {
    /// The text at `key` of a map of texts, whose stripes hold the UTF-8 of
    /// each, or `None` where the key is absent.
    pub fn get_text<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<&str> {
        self.get(key).map(text_of)
    }
}

impl<K, const N: usize, S: MapStorage, O> StripedMap<'_, K, u8, N, S, O> {
    /// The text of the entry at `at` of a map of texts.
    ///
    /// # Panics
    ///
    /// As [`BoundedMap::value_at`].
    pub fn text_at(&self, at: MapCursor<S::Generation>) -> &str {
        text_of(self.value_at(at))
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O: MapOrder<K>> StripedMap<'_, K, u8, N, S, O> {
    /// [`Self::put`] of a text, its UTF-8 written whole or not at all, so a
    /// stripe never holds part of a character.
    pub fn put_text(&mut self, key: K, value: &str) -> Result<PutOutcome, CapacityExceeded> {
        self.put(key, value.as_bytes())
    }
}

/// The text a stripe holds, written whole from a text by [`StripedMap::put_text`]
/// and so UTF-8; the empty text for bytes that are not, which no put writes.
fn text_of(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or("")
}

impl<K: MapKey, T, const N: usize, S: MapStorage, O> Keyed for StripedMap<'_, K, T, N, S, O> {
    fn count(&self) -> u32 {
        self.map.count()
    }
    fn holds<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.map.contains_key(key)
    }
}

/// `m[k]` of a map whose values lie in stripes, as a machine reads it: the
/// value at `key`, lent where its stripe holds it, or `None` where the key is
/// absent, which the read fails on as a read of [`crate::map::value`] does.
pub fn value<'m, K: MapKey, T, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &'m StripedMap<'_, K, T, N, S, O>,
    key: &Q,
) -> Option<&'m [T]> {
    map.get(key)
}

/// [`value`] of a map of texts, whose stripes hold the UTF-8 of each.
pub fn text<'m, K: MapKey, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &'m StripedMap<'_, K, u8, N, S, O>,
    key: &Q,
) -> Option<&'m str> {
    map.get_text(key)
}

impl<K: fmt::Debug, T: fmt::Debug, const N: usize, S: MapStorage, O> fmt::Debug
    for StripedMap<'_, K, T, N, S, O>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// The entries of a [`StripedMap`] in its order ([`StripedMap::iter`]).
pub struct StripedIter<'m, 'a, K, T, const N: usize, S: MapStorage, O> {
    map: &'m StripedMap<'a, K, T, N, S, O>,
    at: Option<MapCursor<S::Generation>>,
}

impl<'m, K, T, const N: usize, S: MapStorage, O> Iterator for StripedIter<'m, '_, K, T, N, S, O> {
    type Item = (&'m K, &'m [T]);

    fn next(&mut self) -> Option<Self::Item> {
        let at = self.at?;
        self.at = self.map.next_after(at);
        Some((self.map.key_at(at), self.map.value_at(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{LentCell, LentIndexed, LentIndexedSlot, MapSeed};
    use crate::Inline;

    type Instances<'a> = StripedMap<'a, u32, u8, 8, LentIndexed<'a>, PutOrder>;

    fn slots<const C: usize>() -> [LentIndexedSlot<u32, u32>; C] {
        core::array::from_fn(|_| LentIndexedSlot::empty())
    }

    /// Stripe `s` is the elements `[s * width, (s + 1) * width)` of the run,
    /// and the run is used to the stripes' need and no further.
    #[test]
    fn a_run_is_cut_into_stripes_row_by_row() {
        let mut run: [u8; 14] = core::array::from_fn(|i| i as u8);
        let stripes = Stripes::over(&mut run, 3, 4).expect("12 of 14 elements");
        assert_eq!(stripes.stripe(0), Some(&[0, 1, 2, 3][..]));
        assert_eq!(stripes.stripe(1), Some(&[4, 5, 6, 7][..]));
        assert_eq!(stripes.stripe(2), Some(&[8, 9, 10, 11][..]));
        assert_eq!(stripes.stripe(3), None, "three stripes, numbered from 0");
        assert_eq!(stripes.held(1, 2), Some(&[4, 5][..]));
        assert_eq!(stripes.held(1, 5), None, "no stripe holds past its width");
    }

    /// A run shorter than the stripes need is refused, and so is a product
    /// past what an index counts; a run of no stripes, or of stripes of no
    /// width, needs nothing.
    #[test]
    fn a_run_short_of_its_stripes_is_refused() {
        let mut run = [0u8; 11];
        assert_eq!(
            Stripes::over(&mut run, 3, 4).err(),
            Some(StripesRefused::Short {
                needs: 12,
                lent: 11
            })
        );
        assert_eq!(
            Stripes::over(&mut run, usize::MAX, 2).err(),
            Some(StripesRefused::Overflow {
                count: usize::MAX,
                width: 2
            })
        );
        let mut none: [u8; 0] = [];
        assert!(Stripes::over(&mut none, 5, 0).is_ok());
        assert!(Stripes::over(&mut none, 0, 5).is_ok());
    }

    /// A put writes its value in the stripe of the slot its entry takes, a put
    /// of a key held rewrites that stripe, and the map is a map: a full one
    /// refuses an absent key and is as it was.
    #[test]
    fn a_put_writes_its_value_in_the_stripe_of_its_slot() {
        let mut slots = slots::<2>();
        let mut cells = [LentCell::EMPTY; 4];
        let mut bytes = [0u8; 8];
        let map = BoundedMap::<u32, u32, 8, LentIndexed<'_>, PutOrder>::over(
            MapSeed::from_halves(1, 2),
            &mut slots,
            &mut cells,
        )
        .expect("two slots and four cells");
        let stripes = Stripes::over(&mut bytes, 2, 4).expect("two stripes of four");
        let mut map: Instances<'_> =
            StripedMap::over(map, stripes).expect("a stripe for each slot");
        assert_eq!(map.put(7, b"ab"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put(9, b"xyz"), Ok(PutOutcome::Inserted));
        assert_eq!(map.get(&7u32), Some(&b"ab"[..]));
        assert_eq!(map.put(7, b"q"), Ok(PutOutcome::Replaced));
        assert_eq!(map.get(&7u32), Some(&b"q"[..]));
        assert_eq!(map.put(10, b"r"), Ok(PutOutcome::Full));
        assert!(!map.contains_key(&10u32));
        assert_eq!(map.count(), 2);
        assert_eq!(map.get(&9u32), Some(&b"xyz"[..]));
    }

    /// A value longer than the width is refused before anything is written:
    /// the map holds what it held, at the key it was put at and every other.
    #[test]
    fn a_value_past_the_width_leaves_the_map_as_it_was() {
        let mut slots = slots::<2>();
        let mut cells = [LentCell::EMPTY; 4];
        let mut bytes = [0u8; 6];
        let map = BoundedMap::<u32, u32, 8, LentIndexed<'_>, PutOrder>::over(
            MapSeed::from_halves(3, 4),
            &mut slots,
            &mut cells,
        )
        .expect("two slots and four cells");
        let mut map: Instances<'_> =
            StripedMap::over(map, Stripes::over(&mut bytes, 2, 3).expect("two of three"))
                .expect("a stripe for each slot");
        assert_eq!(map.put(1, b"abc"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put(1, b"abcd"), Err(CapacityExceeded));
        assert_eq!(map.put(2, b"wxyz"), Err(CapacityExceeded));
        assert_eq!(map.get(&1u32), Some(&b"abc"[..]));
        assert!(!map.contains_key(&2u32));
        assert_eq!(map.len(), 1);
    }

    /// A removed entry's slot is taken by the next put, which writes its own
    /// value over the stripe; the walk is the order of the puts.
    #[test]
    fn a_slot_freed_by_a_remove_takes_the_next_value_and_the_walk_keeps_the_order() {
        let mut slots = slots::<2>();
        let mut cells = [LentCell::EMPTY; 4];
        let mut bytes = [0u8; 8];
        let map = BoundedMap::<u32, u32, 8, LentIndexed<'_>, PutOrder>::over(
            MapSeed::from_halves(5, 6),
            &mut slots,
            &mut cells,
        )
        .expect("two slots and four cells");
        let mut map: Instances<'_> =
            StripedMap::over(map, Stripes::over(&mut bytes, 2, 4).expect("two of four"))
                .expect("a stripe for each slot");
        assert_eq!(map.put(7, b"long"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put(9, b"xyz"), Ok(PutOutcome::Inserted));
        assert_eq!(map.remove(&7u32), RemoveOutcome::Removed);
        assert_eq!(map.put(11, b"zz"), Ok(PutOutcome::Inserted));
        assert_eq!(map.get(&11u32), Some(&b"zz"[..]));
        let mut walked = map.iter();
        assert_eq!(walked.next(), Some((&9, &b"xyz"[..])));
        assert_eq!(walked.next(), Some((&11, &b"zz"[..])));
        assert_eq!(walked.next(), None);
        map.clear();
        assert!(map.is_empty());
        assert_eq!(map.first(), None);
    }

    /// A map of a bound of the build holds its `N` slots, and its values are
    /// stripes all the same; a map of texts reads back each text it was put.
    #[test]
    fn a_map_of_the_build_holds_its_texts_in_stripes() {
        let mut bytes = [0u8; 9];
        let map =
            BoundedMap::<u16, u32, 3, Inline, PutOrder>::with_seed(MapSeed::from_halves(7, 8));
        let mut map = StripedMap::over(
            map,
            Stripes::over(&mut bytes, 3, 3).expect("three of three"),
        )
        .expect("a stripe for each of the three slots");
        assert_eq!(map.put_text(1, "ab"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put_text(2, "\u{e9}"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put_text(3, "four"), Err(CapacityExceeded));
        assert_eq!(map.get_text(&1u16), Some("ab"));
        assert_eq!(map.get_text(&2u16), Some("\u{e9}"));
        let at = map.first().expect("two entries");
        assert_eq!(map.text_at(at), "ab");
        assert_eq!(map.width(), 3);
        assert_eq!(map.limit(), 3);
    }

    /// A machine's read of `m[k]` is the value its stripe holds, as a byte
    /// string or as a text, and nothing where the key is absent.
    #[test]
    fn a_read_at_a_key_is_the_stripe_of_its_entry() {
        let mut bytes = [0u8; 6];
        let map =
            BoundedMap::<u16, u32, 2, Inline, PutOrder>::with_seed(MapSeed::from_halves(3, 4));
        let mut map = StripedMap::over(map, Stripes::over(&mut bytes, 2, 3).expect("two of three"))
            .expect("a stripe for each of the two slots");
        assert_eq!(map.put(4, b"xyz"), Ok(PutOutcome::Inserted));
        assert_eq!(map.put_text(5, "ok"), Ok(PutOutcome::Inserted));
        assert_eq!(value(&map, &4u16), Some(&b"xyz"[..]));
        assert_eq!(text(&map, &5u16), Some("ok"));
        assert_eq!(value(&map, &6u16), None);
        assert_eq!(text(&map, &6u16), None);
    }

    /// A map given fewer stripes than the slots it may take is refused, and the
    /// refusal says how many of each.
    #[test]
    fn a_map_given_fewer_stripes_than_its_slots_is_refused() {
        let mut bytes = [0u8; 4];
        let map =
            BoundedMap::<u16, u32, 3, Inline, PutOrder>::with_seed(MapSeed::from_halves(9, 9));
        let refused =
            StripedMap::over(map, Stripes::over(&mut bytes, 2, 2).expect("two of two")).err();
        assert_eq!(
            refused,
            Some(StripesRefused::TooFew {
                stripes: 2,
                slots: 3
            })
        );
        let mut said = heapless::String::<64>::new();
        let written = core::fmt::write(
            &mut said,
            format_args!("{}", refused.expect("refused above")),
        );
        assert!(written.is_ok());
        assert_eq!(
            said.as_str(),
            "a map that may take 3 slots was given 2 stripes"
        );
    }
}
