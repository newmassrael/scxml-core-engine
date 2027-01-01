// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The storage of a table a store keeps by its rows (docs/adr/0249, D2): a map
//! in [`Rows`] storage says which of its rows moved since the store was last
//! given them, so a write carries those and costs nothing of the rest.
//!
//! A **row** is an entry with its **place**, a number above that of every entry
//! put before it and kept while the entry's value is replaced, so the rows in
//! the order of their places are the map in the order its keys were first put
//! (docs/adr/0108, D2). A map whose type names a comparison is walked in the
//! order that comparison gives its keys, whatever their places.
//!
//! What moved is counted from the moment the map was last **settled**
//! ([`BoundedMap::settle`]), when a store is known to hold every row of it as it
//! is. The container records it, in each operation that changes it, and not the
//! statement that calls the operation: an algorithm that is lent the map writes
//! it by the same operations, so there is no list of writers to keep complete.
//! Since then:
//!
//! * the rows to put ([`BoundedMap::rows_put`]) are the entries inserted,
//!   replaced or lent to be written, each once however often it was;
//! * the rows to remove ([`BoundedMap::rows_removed`]) are the keys whose rows
//!   the store holds and the map does not. A key removed and put again is one
//!   row put, at its new place.
//!
//! A map that was never settled has no such record and says so
//! ([`BoundedMap::is_settled`]): every row of it is to be written, in place of
//! whatever the store holds. That is a map just built, a copy of one, and so a
//! table assigned another map whole, which no store has seen.

use alloc::vec::Vec;

use super::storage::{self, SlotStore as _};
use super::{
    link_to, slot_number, BoundedMap, BoundedSet, MapKey, MapOrder, MapSeed, MapStorage,
    PutOutcome, NIL,
};

/// A map's storage on the heap, as `Heap` is, that records which of its rows
/// moved since a store was last given them (docs/adr/0249, D2): what a table a
/// deployment keeps by its rows is held in. What a document or a host sees of
/// the map is what it sees of one in `Heap` storage given the same operations.
///
/// Beside the entries a settled map keeps two words for each slot it took and
/// the keys of the rows removed, at most as many as its bound: a removed key is
/// kept only while the store holds its row. A map that was never settled keeps
/// neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rows;

impl storage::Sealed for Rows {}

impl MapStorage for Rows {
    type Stamp = storage::KeyStamp;
    type Slots<K, V, const N: usize> = Vec<storage::Slot<K, V, storage::KeyStamp, ()>>;
    type Cells<const N: usize> = storage::Hashed<Vec<u32>>;
    type Owned = Rows;
    type Generation = ();
    type Record<K> = Moves<K>;
    type ByKey = super::Sorted<super::Heap>;
    type Plain = Rows;

    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        (slots.clone(), index.clone())
    }
}

/// What a map in [`Rows`] storage records: nothing until it is settled, and
/// from then on what moved since it last was.
pub struct Moves<K> {
    /// Whether a store was known to hold every row of the map.
    settled: bool,
    /// By the number of its slot, what is known of each row the map holds.
    marks: Vec<Mark>,
    /// The place of the next entry inserted, above that of every entry before.
    next: u64,
    /// The links to the slots written since, each once: a slot that holds no
    /// entry any more is passed over.
    written: Vec<u32>,
    /// The keys taken out since whose rows the store holds, each once, those
    /// put again among them.
    removed: Vec<K>,
}

/// What is known of the row in one slot.
#[derive(Clone, Copy)]
struct Mark {
    /// The entry's place.
    place: u64,
    /// Whether the store holds a row under the entry's key that nothing in
    /// `Moves::removed` names.
    held: bool,
    /// Whether the slot is among `Moves::written`.
    written: bool,
}

impl<K> storage::Record<K> for Moves<K> {
    const NONE: Self = Self {
        settled: false,
        marks: Vec::new(),
        next: 0,
        written: Vec::new(),
        removed: Vec::new(),
    };
    const KEPT: bool = true;

    /// A row at a new place, which the store does not hold as the map does: it
    /// holds none under the key, or one under a key that was removed, which
    /// `removed` then names already.
    fn inserted(&mut self, slot: usize) {
        if !self.settled {
            return;
        }
        let place = self.next;
        self.next = place.saturating_add(1);
        let mark = Mark {
            place,
            held: false,
            written: false,
        };
        match self.marks.get_mut(slot) {
            // The slot was freed and is taken again: it stands among the
            // written ones where it stood there before.
            Some(before) => {
                *before = Mark {
                    written: before.written,
                    ..mark
                }
            }
            // Slots are taken in the order of their numbers.
            None => self.marks.push(mark),
        }
        self.written(slot);
    }

    fn written(&mut self, slot: usize) {
        if let Some(mark) = self.marks.get_mut(slot) {
            if !mark.written {
                mark.written = true;
                self.written.push(link_to(slot));
            }
        }
    }

    fn let_go<V>(&mut self, slot: usize, entry: &mut Option<(K, V)>) {
        let gone = entry.take();
        if let (Some(mark), Some((key, _))) = (self.marks.get_mut(slot), gone) {
            if mark.held {
                mark.held = false;
                self.removed.push(key);
            }
        }
    }

    fn given_back(&mut self) {
        self.marks.clear();
        self.written.clear();
    }
}

/// One row of a table kept by its rows (docs/adr/0249, D1): an entry of the
/// map and its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'t, K, V> {
    pub key: &'t K,
    /// Above the place of every entry put before it.
    pub place: u64,
    pub value: &'t V,
}

/// Why rows are no table of the map's type ([`BoundedMap::from_rows`]): a store
/// that gives them lost, repeated or moved one, or holds the rows of a table of
/// a larger bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowsRefused {
    /// Two rows are of one key.
    KeyTwice,
    /// More rows were given than the bound of the map's type.
    PastBound {
        /// The bound `N`.
        bound: usize,
    },
    /// A row's place is not above that of the row before it.
    OutOfPlace,
}

impl core::fmt::Display for RowsRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::KeyTwice => f.write_str("two rows are of one key"),
            Self::PastBound { bound } => {
                write!(f, "more rows than the table's bound of {bound}")
            }
            Self::OutOfPlace => f.write_str("a row's place is not above the one before it"),
        }
    }
}

impl<K, V, const N: usize, O> BoundedMap<K, V, N, Rows, O> {
    /// Whether the map was settled ([`Self::settle`]) since it was built: what
    /// moved since is then [`Self::rows_put`] and [`Self::rows_removed`]. One
    /// that never was is written whole ([`Self::rows`]), in place of whatever
    /// the store holds.
    pub fn is_settled(&self) -> bool {
        self.record.settled
    }

    /// Every row of the table, in the map's order: what a store is given of one
    /// that was never settled, whose rows then take their places in that order.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_, K, V>> + '_ {
        let mut at = self.head;
        let mut walked = 0;
        core::iter::from_fn(move || {
            while at != NIL {
                let number = slot_number(at);
                let slot = &self.slots.taken()[number];
                at = slot.next;
                let position = walked;
                walked += 1;
                if let Some((key, value)) = &slot.entry {
                    let place = self
                        .record
                        .marks
                        .get(number)
                        .map_or(position, |mark| mark.place);
                    return Some(Row { key, place, value });
                }
            }
            None
        })
    }

    /// The rows inserted, replaced or lent to be written since the map was last
    /// settled and held now, each once. It reads those and no other, and
    /// answers none of a map that was never settled.
    pub fn rows_put(&self) -> impl Iterator<Item = Row<'_, K, V>> + '_ {
        self.record.written.iter().filter_map(|&at| {
            crate::steps::add(1);
            let number = slot_number(at);
            let (key, value) = self.slots.taken().get(number)?.entry.as_ref()?;
            let place = self.record.marks.get(number)?.place;
            Some(Row { key, place, value })
        })
    }

    /// Say that a store holds every row of the map as it is now, so that what
    /// moves is counted from here on. It costs what moved since the last time,
    /// and the whole table the first.
    pub fn settle(&mut self) {
        let slots = self.slots.taken();
        if self.record.settled {
            for at in self.record.written.drain(..) {
                crate::steps::add(1);
                let number = slot_number(at);
                let held = slots.get(number).is_some_and(|slot| slot.entry.is_some());
                if let Some(mark) = self.record.marks.get_mut(number) {
                    mark.held = held;
                    mark.written = false;
                }
            }
            self.record.removed.clear();
            return;
        }
        // The places `Self::rows` gave them.
        let free = Mark {
            place: 0,
            held: false,
            written: false,
        };
        let mut marks = alloc::vec![free; slots.len()];
        let (mut at, mut place) = (self.head, 0);
        while at != NIL {
            crate::steps::add(1);
            let number = slot_number(at);
            marks[number] = Mark {
                place,
                held: true,
                written: false,
            };
            place += 1;
            at = slots[number].next;
        }
        self.record = Moves {
            settled: true,
            marks,
            next: place,
            written: Vec::new(),
            removed: Vec::new(),
        };
    }
}

impl<K: MapKey, V, const N: usize, O> BoundedMap<K, V, N, Rows, O> {
    /// The keys of the rows the store holds and the map holds no more, each
    /// once: those removed since the map was last settled and not put again. It
    /// reads what was removed and no other entry.
    pub fn rows_removed(&self) -> impl Iterator<Item = &K> + '_ {
        self.record
            .removed
            .iter()
            .filter(|key| !self.contains_key(*key))
    }
}

impl<K: MapKey, V, const N: usize, O: MapOrder<K>> BoundedMap<K, V, N, Rows, O> {
    /// The table of the rows `rows`, each a key, its place and its value, given
    /// in the order of their places, its keys hashed under `seed` and settled:
    /// what a store that kept it by its rows gives back. A map whose type names
    /// a comparison is walked in its order, found again from the keys.
    ///
    /// # Errors
    ///
    /// The first row that could not be read, as `rows` answers it, or why the
    /// rows are no table of this type ([`RowsRefused`]).
    pub fn from_rows<E: From<RowsRefused>>(
        seed: MapSeed,
        rows: impl IntoIterator<Item = Result<(K, u64, V), E>>,
    ) -> Result<Self, E> {
        let mut table = Self::with_seed(seed);
        let mut marks: Vec<Mark> = Vec::new();
        let mut unplaced = Vec::new();
        let mut last: Option<u64> = None;
        for (given, row) in rows.into_iter().enumerate() {
            let (key, place, value) = row?;
            if last.is_some_and(|last| place <= last) {
                return Err(RowsRefused::OutOfPlace.into());
            }
            if given == N {
                return Err(RowsRefused::PastBound { bound: N }.into());
            }
            last = Some(place);
            if O::PLACES {
                unplaced.push((key, place, value));
            } else {
                table.restore(&mut marks, key, place, value)?;
            }
        }
        for (key, place, value) in in_order(unplaced, |a, b| O::before(&a.0, &b.0)) {
            table.restore(&mut marks, key, place, value)?;
        }
        table.record = Moves {
            settled: true,
            marks,
            next: last.map_or(0, |last| last.saturating_add(1)),
            written: Vec::new(),
            removed: Vec::new(),
        };
        Ok(table)
    }

    /// Put the row last in the map's order, into the slot after the last one
    /// taken, its mark after theirs.
    fn restore(
        &mut self,
        marks: &mut Vec<Mark>,
        key: K,
        place: u64,
        value: V,
    ) -> Result<(), RowsRefused> {
        match self.put_last(key, value) {
            PutOutcome::Inserted => {
                marks.push(Mark {
                    place,
                    held: true,
                    written: false,
                });
                Ok(())
            }
            PutOutcome::Replaced => Err(RowsRefused::KeyTwice),
            PutOutcome::Full => Err(RowsRefused::PastBound { bound: N }),
        }
    }
}

/// `items` in the order `before` gives them, two that are neither before the
/// other as they stood: a merge of runs of doubling length (Knuth, volume 3,
/// section 5.2.4). An order that breaks the laws of one misplaces items and
/// loses none, as a put under it does (docs/adr/0207, D5), where the sort of
/// the standard library may panic.
fn in_order<T>(items: Vec<T>, before: impl Fn(&T, &T) -> bool) -> impl Iterator<Item = T> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    let mut merged: Vec<usize> = Vec::with_capacity(items.len());
    let mut run = 1;
    while run < items.len() {
        merged.clear();
        for pair in order.chunks(run.saturating_mul(2)) {
            let (mut left, mut right) = pair.split_at(run.min(pair.len()));
            while let (Some((&first, lefts)), Some((&second, rights))) =
                (left.split_first(), right.split_first())
            {
                if before(&items[second], &items[first]) {
                    merged.push(second);
                    right = rights;
                } else {
                    merged.push(first);
                    left = lefts;
                }
            }
            merged.extend_from_slice(left);
            merged.extend_from_slice(right);
        }
        core::mem::swap(&mut order, &mut merged);
        run = run.saturating_mul(2);
    }
    let mut items: Vec<Option<T>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(move |at| items[at].take())
}

/// The rows of a set in [`Rows`] storage, those of a map whose entries carry no
/// value.
impl<K, const N: usize, O> BoundedSet<K, N, Rows, O> {
    /// Whether the set was settled since it was built ([`BoundedMap::is_settled`]).
    pub fn is_settled(&self) -> bool {
        self.0.is_settled()
    }

    /// Every row of the set, in its order ([`BoundedMap::rows`]).
    pub fn rows(&self) -> impl Iterator<Item = Row<'_, K, ()>> + '_ {
        self.0.rows()
    }

    /// The rows put since the set was last settled ([`BoundedMap::rows_put`]).
    pub fn rows_put(&self) -> impl Iterator<Item = Row<'_, K, ()>> + '_ {
        self.0.rows_put()
    }

    /// Say that a store holds every row of the set as it is now
    /// ([`BoundedMap::settle`]).
    pub fn settle(&mut self) {
        self.0.settle();
    }
}

impl<K: MapKey, const N: usize, O> BoundedSet<K, N, Rows, O> {
    /// The keys whose rows the store holds and the set holds no more
    /// ([`BoundedMap::rows_removed`]).
    pub fn rows_removed(&self) -> impl Iterator<Item = &K> + '_ {
        self.0.rows_removed()
    }
}

impl<K: MapKey, const N: usize, O: MapOrder<K>> BoundedSet<K, N, Rows, O> {
    /// The set of the rows `rows`, each a key and its place, given in the order
    /// of their places, and settled ([`BoundedMap::from_rows`]).
    ///
    /// # Errors
    ///
    /// As [`BoundedMap::from_rows`].
    pub fn from_rows<E: From<RowsRefused>>(
        seed: MapSeed,
        rows: impl IntoIterator<Item = Result<(K, u64), E>>,
    ) -> Result<Self, E> {
        let rows = rows
            .into_iter()
            .map(|row| row.map(|(key, place)| (key, place, ())));
        BoundedMap::from_rows(seed, rows).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use alloc::collections::BTreeMap;

    use super::super::{Heap, PutOrder, RemoveOutcome};
    use super::*;

    const SEED: MapSeed = MapSeed::from_halves(0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210);

    /// The bound of the tables run here, small, so one is full often.
    const BOUND: usize = 12;

    /// The keys the runs draw from, twice the bound.
    const KEYS: u16 = 24;

    /// The lower key first.
    struct Ascending;

    impl MapOrder<u16> for Ascending {
        fn before(a: &u16, b: &u16) -> bool {
            a < b
        }
    }

    /// A deterministic source of operations: xorshift64.
    struct Xorshift(u64);

    impl Xorshift {
        fn draw(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn below(&mut self, bound: u16) -> u16 {
            (self.draw() % u64::from(bound)) as u16
        }
    }

    /// What a store holds of a table: each row's place and value under its key.
    type Held = BTreeMap<u16, (u64, u32)>;

    /// The rows `held`, in the order of their places.
    fn by_place(held: &Held) -> Vec<Result<(u16, u64, u32), RowsRefused>> {
        let mut rows: Vec<(u16, u64, u32)> = held
            .iter()
            .map(|(&key, &(place, value))| (key, place, value))
            .collect();
        rows.sort_by_key(|&(_, place, _)| place);
        rows.into_iter().map(Ok).collect()
    }

    /// Write into `held` what moved in `table`, as a store does. A row removed is
    /// one it holds.
    fn write<O>(table: &BoundedMap<u16, u32, BOUND, Rows, O>, held: &mut Held) {
        if !table.is_settled() {
            assert_eq!(table.rows_put().count() + table.rows_removed().count(), 0);
            held.clear();
            held.extend(table.rows().map(|row| (*row.key, (row.place, *row.value))));
            return;
        }
        for key in table.rows_removed() {
            assert!(
                held.remove(key).is_some(),
                "the store holds no row of {key}"
            );
        }
        for row in table.rows_put() {
            held.insert(*row.key, (row.place, *row.value));
        }
    }

    /// The entries of `map` in its order.
    fn entries<S: MapStorage, O>(map: &BoundedMap<u16, u32, BOUND, S, O>) -> Vec<(u16, u32)> {
        map.iter().map(|(&key, &value)| (key, value)).collect()
    }

    /// Operations drawn over a few keys on a table and on a map in `Heap` storage
    /// alike, with writes between: each answers what the map answers, and the
    /// rows a store holds after a write are the table, which it gives back.
    fn a_store_given_what_moved_holds_the_table<O: MapOrder<u16>>() {
        let mut random = Xorshift(0x9e37_79b9_7f4a_7c15);
        let mut table = BoundedMap::<u16, u32, BOUND, Rows, O>::with_seed(SEED);
        let mut model = BoundedMap::<u16, u32, BOUND, Heap, O>::with_seed(SEED);
        let mut held = Held::new();
        let (mut whole, mut parts, mut again) = (0, 0, 0);
        for step in 0..20_000u32 {
            let key = random.below(KEYS);
            match random.below(32) {
                0..=9 => assert_eq!(table.put(key, step), model.put(key, step)),
                10..=11 => {
                    let mut found = table.find(&key);
                    let outcome = table.put_found(&mut found, key, step);
                    assert_eq!(outcome, model.put(key, step));
                }
                12..=14 => {
                    for value in [table.get_mut(&key), model.get_mut(&key)]
                        .into_iter()
                        .flatten()
                    {
                        *value = step;
                    }
                }
                15..=20 => assert_eq!(table.remove(&key), model.remove(&key)),
                21..=22 => {
                    // The entry that stands in some slot, where one does.
                    let number = u32::from(key) % BOUND as u32;
                    if let Some(at) = table.position_of_slot(number) {
                        let gone = *table.key_at(at);
                        assert_eq!(table.remove_at(at), RemoveOutcome::Removed);
                        assert_eq!(model.remove(&gone), RemoveOutcome::Removed);
                    }
                }
                23 => {
                    table.clear();
                    model.clear();
                }
                // Assigned a copy, which no store has seen.
                24 => table = table.clone(),
                // Written, and kept: the store's rows are the table's.
                25..=28 => {
                    if table.is_settled() {
                        parts += 1;
                    } else {
                        whole += 1;
                    }
                    write(&table, &mut held);
                    table.settle();
                    assert_eq!(table.rows_put().count() + table.rows_removed().count(), 0);
                }
                // Written, and not kept: the next write carries it all again.
                29..=30 => {
                    let mut lost = held.clone();
                    write(&table, &mut lost);
                    again += 1;
                }
                // Let go of, and restored from what the store holds.
                _ => {
                    table = BoundedMap::from_rows(SEED, by_place(&held)).expect("a table's rows");
                    assert_eq!(table.rows_put().count() + table.rows_removed().count(), 0);
                    model.clear();
                    for (key, value) in entries(&table) {
                        assert_eq!(model.put(key, value), PutOutcome::Inserted);
                    }
                }
            }
            assert_eq!(entries(&table), entries(&model), "step {step}");
            let mut after = held.clone();
            write(&table, &mut after);
            let restored: BoundedMap<u16, u32, BOUND, Rows, O> =
                BoundedMap::from_rows(SEED, by_place(&after)).expect("a table's rows");
            assert_eq!(entries(&restored), entries(&table), "step {step}");
            assert!(
                restored
                    .rows()
                    .map(|row| (*row.key, row.place))
                    .eq(table.rows().map(|row| (*row.key, row.place))),
                "step {step}: a row keeps its place"
            );
        }
        assert!(whole > 100 && parts > 1_000 && again > 1_000);
    }

    /// docs/adr/0249, D2: what a table says moved, applied to the rows as the
    /// store held them when the table was last settled, is the table as it is, its
    /// order included, after any sequence of operations, of writes kept and
    /// lost, and of restores: in the order of the puts and in one a comparison
    /// names. Red if an operation that changes the table records nothing (a
    /// value lent, a put through a search, a clear), if a key removed and put
    /// again keeps its old place or is removed from the store with what it was
    /// put as, or if a copy says it is what the store holds.
    #[test]
    fn what_moved_makes_the_rows_of_a_store_the_table() {
        a_store_given_what_moved_holds_the_table::<PutOrder>();
        a_store_given_what_moved_holds_the_table::<Ascending>();
    }

    /// A write carries each row once: one replaced twice is one put, one inserted
    /// and removed since the last write is none, one removed and put again is
    /// one put and no removal, and a set's rows are its keys.
    #[test]
    fn a_row_moved_often_is_given_once() {
        let mut table = BoundedMap::<u16, u32, BOUND, Rows>::with_seed(SEED);
        for key in 0..4 {
            assert_eq!(table.put(key, 0), PutOutcome::Inserted);
        }
        assert!(!table.is_settled());
        let places: Vec<u64> = table.rows().map(|row| row.place).collect();
        assert_eq!(places, [0, 1, 2, 3]);
        table.settle();

        assert_eq!(table.put(1, 1), PutOutcome::Replaced);
        assert_eq!(table.put(1, 2), PutOutcome::Replaced);
        assert_eq!(table.remove(&2u16), RemoveOutcome::Removed);
        assert_eq!(table.put(2, 9), PutOutcome::Inserted);
        assert_eq!(table.remove(&3u16), RemoveOutcome::Removed);
        assert_eq!(table.put(7, 7), PutOutcome::Inserted);
        assert_eq!(table.remove(&7u16), RemoveOutcome::Removed);
        let mut put: Vec<(u16, u64, u32)> = table
            .rows_put()
            .map(|row| (*row.key, row.place, *row.value))
            .collect();
        put.sort_unstable();
        assert_eq!(put, [(1, 1, 2), (2, 4, 9)]);
        assert_eq!(table.rows_removed().copied().collect::<Vec<_>>(), [3]);

        let mut set = BoundedSet::<u16, BOUND, Rows>::with_seed(SEED);
        assert_eq!(set.put(5), PutOutcome::Inserted);
        set.settle();
        assert_eq!(set.put(5), PutOutcome::Replaced);
        assert_eq!(set.put(6), PutOutcome::Inserted);
        assert_eq!(set.remove(&5u16), RemoveOutcome::Removed);
        assert_eq!(set.rows_removed().copied().collect::<Vec<_>>(), [5]);
        let rows: Vec<(u16, u64)> = set.rows_put().map(|row| (*row.key, row.place)).collect();
        assert_eq!(rows, [(6, 1)]);
        assert!(set.rows().map(|row| (*row.key, row.place)).eq(rows));
        let back: Result<BoundedSet<u16, BOUND, Rows>, RowsRefused> =
            BoundedSet::from_rows(SEED, [Ok((6, 1))]);
        assert_eq!(back, Ok(set));
    }

    /// A map copied into another storage is the map there, its entries in its
    /// order and each found under its key, and what moved in the one is not the
    /// other's: a table that takes a map whole is one no store has seen. Red if the
    /// copy keeps what the map it copies recorded.
    #[test]
    fn a_map_copied_into_another_storage_is_one_no_store_has_seen() {
        type Table<S> = BoundedMap<u16, u32, BOUND, S, Ascending>;
        let mut table = Table::<Rows>::with_seed(SEED);
        for key in [7, 3, 5] {
            assert_eq!(table.put(key, u32::from(key)), PutOutcome::Inserted);
        }
        table.settle();
        assert_eq!(table.put(4, 4), PutOutcome::Inserted);

        let kept: Table<Heap> = table.in_storage();
        assert_eq!(entries(&kept), [(3, 3), (4, 4), (5, 5), (7, 7)]);
        assert_eq!(kept.get(&5u16), Some(&5));
        let back: Table<Rows> = kept.in_storage();
        assert_eq!(entries(&back), entries(&table));
        assert!(!back.is_settled());

        let mut set = BoundedSet::<u16, BOUND, Rows>::with_seed(SEED);
        assert_eq!(set.put(9), PutOutcome::Inserted);
        set.settle();
        let copy: BoundedSet<u16, BOUND, Rows> = set.in_storage();
        assert!(copy.iter().eq([&9]));
        assert!(!copy.is_settled());
    }

    /// What a store gives back that is no table of the type is refused by what is
    /// wrong with it, and so is a row it could not read, before a map is made of
    /// any. Red if a repeated key replaces the row before it, which is a table
    /// that never was, or if a row past the bound is left out.
    #[test]
    fn rows_that_are_no_table_are_refused() {
        type Table<O> = Result<BoundedMap<u16, u32, 2, Rows, O>, RowsRefused>;
        type Given<'a> = &'a [(u16, u64, u32)];
        fn refused<O: MapOrder<u16>>(rows: Given) -> Option<RowsRefused> {
            let table: Table<O> = BoundedMap::from_rows(SEED, rows.iter().copied().map(Ok));
            table.err()
        }
        let cases: [(Given, Option<RowsRefused>); 5] = [
            (&[(4, 0, 0), (3, 9, 0)], None),
            (&[(4, 0, 0), (4, 1, 0)], Some(RowsRefused::KeyTwice)),
            (&[(4, 1, 0), (3, 1, 0)], Some(RowsRefused::OutOfPlace)),
            (&[(4, 1, 0), (3, 0, 0)], Some(RowsRefused::OutOfPlace)),
            (
                &[(4, 0, 0), (3, 1, 0), (2, 2, 0)],
                Some(RowsRefused::PastBound { bound: 2 }),
            ),
        ];
        for (rows, why) in cases {
            assert_eq!(refused::<PutOrder>(rows), why, "{rows:?}");
            assert_eq!(refused::<Ascending>(rows), why, "{rows:?}");
        }
        let unread: Table<PutOrder> =
            BoundedMap::from_rows(SEED, [Ok((4, 0, 0)), Err(RowsRefused::KeyTwice)]);
        assert_eq!(unread.err(), Some(RowsRefused::KeyTwice));
    }

    /// The merge orders any items, keeps equal ones as they stood, and answers
    /// each item once under a comparison that is no order.
    #[test]
    fn a_merge_orders_and_loses_nothing() {
        let mut random = Xorshift(7);
        for length in 0..40u16 {
            let items: Vec<(u16, u16)> = (0..length).map(|at| (random.below(9), at)).collect();
            let mut sorted = items.clone();
            sorted.sort_by_key(|&(key, _)| key);
            let merged: Vec<(u16, u16)> = in_order(items.clone(), |a, b| a.0 < b.0).collect();
            assert_eq!(merged, sorted);
            let mut any: Vec<(u16, u16)> = in_order(items, |_, _| true).collect();
            any.sort_by_key(|&(key, at)| (key, at));
            assert_eq!(any, sorted);
        }
    }
}
