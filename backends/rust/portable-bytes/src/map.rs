// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The value of a `map<K, V>[N]` and of a `set<K>[N]` (docs/adr/0108, D1 to D8):
//! [`BoundedMap`] and [`BoundedSet`], one algorithm for both, the set being the
//! map whose entries carry no value.
//!
//! A map holds at most `N` entries in the order their keys were first put
//! (D2), and each type is (D8):
//!
//! * **an array of `N` entry slots** with a free list of the unused ones, so a
//!   put takes a free slot and a remove gives it back, and no operation moves
//!   an entry;
//! * **a doubly linked order through the slots**, which is the order a walk,
//!   the saved form and the snapshot follow: a put links its slot last, a
//!   replace leaves the links alone, and a remove unlinks its slot;
//! * **an open-addressing index** from the hash of a key to its slot, of twice
//!   the bound, probed linearly, a remove moving back the cells after its key
//!   in place of leaving a tombstone (Algorithm R, D8 as amended 2026-12-09),
//!   so an operation reads at most one cell past the entries held, each slot
//!   keeping the cell that names it, so a clear empties those cells alone;
//!   or, in [`Linear`] storage, no index, a lookup comparing the key with
//!   each key the map holds, or, in [`Sorted`] storage (docs/adr/0263), the
//!   positions of the keys in their order, a lookup halving them.
//!
//! A map whose type names the comparison its keys are walked in
//! (docs/adr/0207, D1), its order `O` ([`MapOrder`]), is walked in that
//! order in place of the order of its puts ([`PutOrder`], the default). A
//! put of an absent key finds the key's place by a binary search under the
//! comparison and is linked there; nothing else calls the comparison (D4).
//! Such a map keeps the array of its order's positions beside its lookup
//! (D5) where it holds its slots, so it is as large as a map of the put
//! order in every storage: the slot numbered `p` holds, where a slot of the
//! put order holds its link back, the link to the slot whose entry stands at
//! position `p`. Which entries the map holds never depends on the
//! comparison: a key is found by the index, or by [`Linear`]'s scan, as in
//! every map.
//!
//! The hash is SipHash-1-3 under a 128-bit key each map is built with
//! ([`MapSeed`]), over the canonical bytes of the key's atoms ([`MapKey`]), so a peer
//! that chooses the keys cannot steer them into one chain of the index
//! without the seed. Nothing a document or a host sees depends on the hash: the
//! order is the links', and a map restored under another seed is the same map.
//!
//! Where a map keeps its slots and its index is a parameter of its type, its
//! storage `S` ([`MapStorage`], D4 "Storage"), not a feature of the build.
//! [`Inline`] holds them in the map, the bound reserved, and never allocates;
//! `Heap`, under the crate's `alloc` feature, grows the slots as the map is
//! filled, up to what the bound needs and never past it, and allots the index
//! whole, twice the bound, at the first put; [`Linear`] holds
//! the slots in the map and keeps no index, for a small bound, where an index
//! buys nothing a scan of a few keys does not: such a map hashes no key and
//! reads no seed to find one, so a program whose maps are all of it carries no
//! hash function, and a lookup makes at most `N` comparisons whatever keys a
//! peer chose. [`Lent`] and [`LentIndexed`] keep the slots, and the second
//! its index too, in a run of memory the host lends for the map's life, sized
//! when the map is built (docs/adr/0154, D1): how many entries such a map may
//! hold, its limit ([`BoundedMap::limit`]), is a value of the map no greater
//! than `N`, and the map value holds no slot, so a map lent nothing costs a few
//! words whatever its bound. Cargo turns a feature
//! on for every crate of a build that depends on this one once any of them asks
//! for it, so a storage chosen by the feature would move every map of the build
//! to the heap; chosen by type, a map that must never allocate stays inline
//! beside one that grows, in one program, as a list does in
//! [`crate::BoundedList`]. `Rows`, of the `alloc` feature too, holds a table a
//! store keeps by its rows (docs/adr/0249, D2): it is `Heap` storage that
//! records which rows the map's operations moved since the store was last
//! given them, so that a write carries those and no other. No map's type
//! leaves its storage unnamed
//! (docs/adr/0086, section 16.3): a generated machine names the storage its
//! deployment chose, as it does for its lists and texts. The map's algorithm is
//! written once, over what any storage gives it.
//!
//! An entry stays in the slot a put took for it until a remove takes it out.
//! In [`Lent`] and [`LentIndexed`] storage each slot keeps a 64-bit
//! generation, which moves each time the slot is freed, and a host reads the
//! slot of an entry as a [`MapSlot`], SCE's one generational index
//! ([`crate::SlotIndex`]): its number below the map's limit and its
//! generation, so a number kept for an entry that was removed finds nothing
//! once another entry takes the slot (docs/adr/0154, D2). A slot whose
//! generation would reach [`crate::SlotIndex::RETIRED`] is retired, never
//! taken again, so that holds with no exception. Every other storage keeps no
//! generation and names no slot, and its slots are as large as they would be
//! without it.
//!
//! A link between slots and a cell of the index name a slot by its number and
//! one, so the link to no slot and the cell of no key are both 0. A map built
//! in a const context ([`BoundedMap::with_seed`] is a `const fn`) with
//! `MapSeed::from_halves(0, 0)` in [`Inline`] storage is then all zero bytes,
//! whatever features the build turns on, the inline slots left uninitialised,
//! and a `static` holding it is placed in `.bss`, not `.data`. Such a map
//! hashes under a key anyone knows until [`BoundedMap::reseed`] gives it a
//! drawn one; because the map is bounded, the worst a chosen set of keys does to
//! it until then is make each lookup a scan of its `N` entries. A map in
//! [`Linear`] storage, built the same way or by `BoundedMap::new`, is all
//! zero bytes too, and holds nothing for an index. A map in `Heap` storage
//! is not all zero when empty: a `Vec` that holds nothing holds a dangling
//! pointer, which is not zero.

use crate::list_storage::{ElementStore as _, InlineElements};
use crate::SlotIndex;
use crate::{BoundedList, SceString};
use core::marker::PhantomData;
use storage::{Generation as _, KeyIndex, Lookup, Record, Slot, SlotStore};

// The storage of a table kept by its rows: what a map records of its own
// changes, and what a store reads of them (docs/adr/0249, D2).
#[cfg(feature = "alloc")]
mod rows;
#[cfg(feature = "alloc")]
pub use rows::{Row, Rows, RowsRefused};

// ── SipHash ─────────────────────────────────────────────────────────────────

/// SipHash with `C` compression rounds and `D` finalization rounds over a
/// 128-bit key (Aumasson and Bernstein, "SipHash: a fast short-input PRF",
/// 2012). A map hashes with SipHash-1-3 ([`SipHash13`]); the rounds are
/// parameters so the one implementation is held to the paper's SipHash-2-4
/// vectors in the tests.
#[derive(Clone)]
struct SipHash<const C: usize, const D: usize> {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    /// The bytes of the message not yet compressed, little-endian, at most 7.
    tail: u64,
    /// How many bytes `tail` holds.
    held: u32,
    /// How many bytes were written in all; its low byte ends the message.
    length: u64,
}

/// The hash of a map's index (docs/adr/0108, D8).
type SipHash13 = SipHash<1, 3>;

impl<const C: usize, const D: usize> SipHash<C, D> {
    fn new(seed: &MapSeed) -> Self {
        Self {
            v0: seed.k0 ^ 0x736f_6d65_7073_6575,
            v1: seed.k1 ^ 0x646f_7261_6e64_6f6d,
            v2: seed.k0 ^ 0x6c79_6765_6e65_7261,
            v3: seed.k1 ^ 0x7465_6462_7974_6573,
            tail: 0,
            held: 0,
            length: 0,
        }
    }

    fn round(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(13);
        self.v1 ^= self.v0;
        self.v0 = self.v0.rotate_left(32);
        self.v2 = self.v2.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(16);
        self.v3 ^= self.v2;
        self.v0 = self.v0.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(21);
        self.v3 ^= self.v0;
        self.v2 = self.v2.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(17);
        self.v1 ^= self.v2;
        self.v2 = self.v2.rotate_left(32);
    }

    fn compress(&mut self, word: u64) {
        self.v3 ^= word;
        for _ in 0..C {
            self.round();
        }
        self.v0 ^= word;
    }

    fn write(&mut self, bytes: &[u8]) {
        self.length = self.length.wrapping_add(bytes.len() as u64);
        for &byte in bytes {
            self.tail |= u64::from(byte) << (8 * self.held);
            self.held += 1;
            if self.held == 8 {
                let word = self.tail;
                self.compress(word);
                self.tail = 0;
                self.held = 0;
            }
        }
    }

    fn finish(mut self) -> u64 {
        let last = ((self.length & 0xff) << 56) | self.tail;
        self.compress(last);
        self.v2 ^= 0xff;
        for _ in 0..D {
            self.round();
        }
        self.v0 ^ self.v1 ^ self.v2 ^ self.v3
    }
}

// ── the seed ────────────────────────────────────────────────────────────────

/// The 128-bit key a map hashes its keys under (docs/adr/0108, D8), drawn for
/// each map when it is built. Where the program has an entropy source the
/// runtime draws it (`sce_rust_runtime::map_seed` with `std`); where it has
/// none the host hands one to the machine it builds, and a host that has no
/// entropy either hands a fixed one, which leaves a map that a peer knowing the
/// seed can flood. Formatted without its bits, so a log never shows it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MapSeed {
    k0: u64,
    k1: u64,
}

impl MapSeed {
    /// The seed of the 16 bytes `bytes`: the first eight its low half and the
    /// last eight its high half, each little-endian, as SipHash reads a key.
    pub const fn new(bytes: [u8; 16]) -> Self {
        let mut k0 = 0u64;
        let mut k1 = 0u64;
        let mut i = 0;
        while i < 8 {
            k0 |= (bytes[i] as u64) << (8 * i);
            k1 |= (bytes[i + 8] as u64) << (8 * i);
            i += 1;
        }
        Self { k0, k1 }
    }

    /// The seed of the two halves of a 128-bit key, low first.
    pub const fn from_halves(low: u64, high: u64) -> Self {
        Self { k0: low, k1: high }
    }

    /// The seed of the map numbered `ordinal` among those one machine holds:
    /// two SipHash-1-3 values of the number under this seed, so each map of a
    /// machine is keyed apart from the others and none of them from the seed
    /// itself.
    pub fn derive(&self, ordinal: u32) -> Self {
        let half = |side: u8| {
            let mut sip = SipHash13::new(self);
            sip.write(&[side]);
            sip.write(&ordinal.to_le_bytes());
            sip.finish()
        };
        Self::from_halves(half(0), half(1))
    }
}

impl core::fmt::Debug for MapSeed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("MapSeed(..)")
    }
}

/// The ordinal the seed of a map or a set held as a map's value is drawn
/// under, from the seed of the map that holds it (docs/adr/0108, D12 item 7):
/// past every ordinal a machine numbers its own maps with, so no inner map is
/// keyed as one of the machine's maps is, and the one the C11 lane draws an
/// inner map's seed under (`SCE_MAP_SEED_INNER_ORDINAL`).
pub const INNER_SEED_ORDINAL: u32 = u32::MAX;

/// The seeds of the maps one machine holds, each drawn from one seed in the
/// order the machine declares its maps ([`MapSeed::derive`]): what a generated
/// machine builds its maps from, given the seed its host or its runtime drew.
#[derive(Clone, Debug)]
pub struct MapSeeds {
    seed: MapSeed,
    drawn: u32,
}

impl MapSeeds {
    /// The seeds drawn from `seed`.
    pub const fn new(seed: MapSeed) -> Self {
        Self { seed, drawn: 0 }
    }

    /// The seed of the next map.
    pub fn draw(&mut self) -> MapSeed {
        let seed = self.seed.derive(self.drawn);
        self.drawn = self.drawn.wrapping_add(1);
        seed
    }
}

/// A map or a set built empty under a seed: what a generated machine builds
/// each of its maps with, whichever of the two it is, the type named where the
/// variable is declared.
pub trait FromSeed {
    /// The empty value keyed by `seed`.
    fn from_seed(seed: MapSeed) -> Self;

    /// [`Self::from_seed`] written at `dst` through its own address, so no
    /// value of it is held anywhere else, in a debug build as in an optimized
    /// one: what a generated machine writes each of its maps with where the
    /// machine lives (docs/adr/0175, D2).
    ///
    /// # Safety
    ///
    /// `dst` is valid for writes of the value and aligned for it, the address
    /// of a place being built taken with [`core::ptr::addr_of_mut!`]; what it
    /// held is overwritten without being dropped.
    unsafe fn write_from_seed(dst: *mut Self, seed: MapSeed);
}

// ── keys ────────────────────────────────────────────────────────────────────

/// One part of a key's canonical form ([`MapKey`], docs/adr/0108, D1): a key
/// is a fixed sequence of atoms, and two keys are one key exactly when they are
/// the same sequence. Each atom is a value of one of the three kinds of exact
/// equality D1 admits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyAtom<'k> {
    /// A fixed-width integer, or the number an enum declares for a value, as the
    /// 128-bit integer it is whatever its width, so a literal, a narrower value
    /// or a wider one is the same atom.
    Integer(i128),
    /// A `bool`.
    Truth(bool),
    /// A text or a byte string, by its bytes: two are one atom when they hold
    /// the same bytes, so a text slice is the atom of the bounded text that
    /// holds the same bytes.
    Bytes(&'k [u8]),
}

impl KeyAtom<'_> {
    /// Write the atom's canonical bytes into the hash: an integer as the 16
    /// little-endian bytes of its value, a `bool` as one byte, a text and a
    /// byte string as its length in eight little-endian bytes and then its
    /// bytes. A key's bytes are its atoms' in order, so no two sequences of
    /// atoms of the same kinds write the same bytes.
    fn hash_into(self, sip: &mut SipHash13) {
        match self {
            Self::Integer(value) => sip.write(&value.to_le_bytes()),
            Self::Truth(value) => sip.write(&[u8::from(value)]),
            Self::Bytes(bytes) => {
                sip.write(&(bytes.len() as u64).to_le_bytes());
                sip.write(bytes);
            }
        }
    }
}

/// A type whose values are keys of a map (docs/adr/0108, D1), by their
/// canonical form: a fixed sequence of [`KeyAtom`]s. A fixed-width integer,
/// a `bool`, a value of an enum, a text and a byte string is one atom; a record
/// is its fields' atoms in the order its schema declares the fields.
///
/// A map compares two keys atom by atom and hashes a key's atoms
/// (docs/adr/0108, D8), both through these two items and nothing else, so
/// its equality and its hash agree by construction. A key may therefore be
/// looked up by a value of another type that has the same atoms: a literal or a
/// value of another width for an integer, a text slice for a bounded text, a
/// payload for the record it is read into. Every call is resolved where the
/// map's code is compiled for the key's type, so comparing two integer keys is
/// comparing two integers.
pub trait MapKey {
    /// How many atoms a key of the type is: one, or for a record the sum of its
    /// fields' ([`RecordAtoms`]). The sequence is fixed (docs/adr/0108, D1), so
    /// the count is the type's and not a value's, and a record's is summed where
    /// it is compiled.
    const ATOMS: usize;
    /// The atom at position `at`, below [`Self::ATOMS`].
    fn atom(&self, at: usize) -> KeyAtom<'_>;
}

macro_rules! integer_key {
    ($($t:ty),*) => {$(
        impl MapKey for $t {
            const ATOMS: usize = 1;
            #[inline]
            fn atom(&self, _at: usize) -> KeyAtom<'_> {
                KeyAtom::Integer(i128::from(*self))
            }
        }
    )*};
}
integer_key!(u8, u16, u32, u64, i8, i16, i32, i64);

impl MapKey for bool {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> KeyAtom<'_> {
        KeyAtom::Truth(*self)
    }
}

macro_rules! bytes_key {
    ($(($($generics:tt)*) $t:ty => |$key:ident| $bytes:expr;)*) => {$(
        impl<$($generics)*> MapKey for $t {
            const ATOMS: usize = 1;
            #[inline]
            fn atom(&self, _at: usize) -> KeyAtom<'_> {
                let $key = self;
                KeyAtom::Bytes($bytes)
            }
        }
    )*};
}
bytes_key! {
    () [u8] => |key| key;
    // A byte-string literal (`b"ab"`), as the slice of its bytes.
    (const L: usize) [u8; L] => |key| key.as_slice();
    () str => |key| key.as_bytes();
    // A text and a byte string of the language, in either storage: a key is its
    // bytes whatever storage holds them (docs/adr/0086, section 16.3).
    (const N: usize, S: crate::ListStorage) SceString<N, S> => |key| key.as_str().as_bytes();
    (const N: usize, S: crate::ListStorage) BoundedList<u8, N, S> => |key| key.as_slice();
    (const N: usize) heapless::String<N> => |key| key.as_str().as_bytes();
}

#[cfg(feature = "alloc")]
impl MapKey for alloc::string::String {
    const ATOMS: usize = 1;
    #[inline]
    fn atom(&self, _at: usize) -> KeyAtom<'_> {
        KeyAtom::Bytes(self.as_bytes())
    }
}

impl<T: MapKey + ?Sized> MapKey for &T {
    const ATOMS: usize = T::ATOMS;
    #[inline]
    fn atom(&self, at: usize) -> KeyAtom<'_> {
        (**self).atom(at)
    }
}

/// How many atoms a record's canonical form is, its fields' summed in the order
/// its schema declares the fields: what a generated record's [`MapKey::ATOMS`]
/// is, `RecordAtoms::<Self>::new().field(|key| &key.a).field(|key| &key.b).atoms()`.
///
/// Each field is named by a function that selects it from the record, which is
/// never called: it gives the field's type, whose [`MapKey::ATOMS`] is added,
/// so the sum is the compiler's, made where the record is compiled, and a
/// generated file holds no arithmetic of its own for it.
pub struct RecordAtoms<R: ?Sized> {
    atoms: usize,
    record: PhantomData<fn(&R)>,
}

impl<R: ?Sized> RecordAtoms<R> {
    /// No field of the record named yet.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            atoms: 0,
            record: PhantomData,
        }
    }

    /// The next field of the record, the one `_select` reads.
    ///
    /// # Panics
    ///
    /// When the record is more atoms than a `usize` counts; evaluated for a
    /// [`MapKey::ATOMS`], that is a build error.
    #[inline]
    #[must_use]
    pub const fn field<T: MapKey + ?Sized>(self, _select: fn(&R) -> &T) -> Self {
        match self.atoms.checked_add(T::ATOMS) {
            Some(atoms) => Self {
                atoms,
                record: PhantomData,
            },
            None => panic!("a record is more atoms than a usize counts"),
        }
    }

    /// The record's atoms, every field named.
    #[inline]
    #[must_use]
    pub const fn atoms(self) -> usize {
        self.atoms
    }
}

impl<R: ?Sized> Default for RecordAtoms<R> {
    fn default() -> Self {
        Self::new()
    }
}

/// The atom at one position of a record's canonical form, its fields' atoms in
/// the order its schema declares the fields: what a generated record's
/// [`MapKey::atom`] is, `FieldAtoms::at(at).field(&self.a).field(&self.b).atom()`.
#[derive(Clone, Copy, Debug)]
pub struct FieldAtoms<'k> {
    rest: usize,
    found: Option<KeyAtom<'k>>,
}

impl<'k> FieldAtoms<'k> {
    /// The atom at position `at` of the record, its fields not yet named.
    #[inline]
    pub const fn at(at: usize) -> Self {
        Self {
            rest: at,
            found: None,
        }
    }

    /// The next field of the record: the atom is this field's when the
    /// position falls among its atoms.
    #[inline]
    #[must_use]
    pub fn field<T: MapKey + ?Sized>(self, field: &'k T) -> Self {
        if self.found.is_some() {
            return self;
        }
        let atoms = T::ATOMS;
        if self.rest < atoms {
            Self {
                rest: 0,
                found: Some(field.atom(self.rest)),
            }
        } else {
            Self {
                rest: self.rest - atoms,
                found: None,
            }
        }
    }

    /// The atom, every field named.
    ///
    /// # Panics
    ///
    /// When the position is not below the record's atoms, which
    /// [`MapKey::atom`] requires of its caller.
    #[inline]
    pub fn atom(self) -> KeyAtom<'k> {
        match self.found {
            Some(atom) => atom,
            None => panic!("a key's atom is read at a position below its atoms"),
        }
    }
}

/// Whether `a` and `b` are one key: the same sequence of atoms ([`MapKey`]).
#[inline]
fn same_key<A: MapKey + ?Sized, B: MapKey + ?Sized>(a: &A, b: &B) -> bool {
    A::ATOMS == B::ATOMS && (0..A::ATOMS).all(|at| a.atom(at) == b.atom(at))
}

/// How `a` stands to `b` in the order a [`Sorted`] map searches its keys in:
/// the atoms of each compared in turn, the first that differs deciding, an
/// integer by its value, a `bool` `false` before `true`, and a text or a byte
/// string by its bytes, a prefix first. Total, and equal exactly where
/// [`same_key`] says one key, since an atom's equality is its ordering's.
fn key_order<A: MapKey + ?Sized, B: MapKey + ?Sized>(a: &A, b: &B) -> core::cmp::Ordering {
    for at in 0..A::ATOMS.min(B::ATOMS) {
        match a.atom(at).cmp(&b.atom(at)) {
            core::cmp::Ordering::Equal => {}
            other => return other,
        }
    }
    A::ATOMS.cmp(&B::ATOMS)
}

/// The hash of `key` under `seed`: SipHash-1-3 of its atoms' canonical bytes.
fn hash_of<Q: MapKey + ?Sized>(seed: &MapSeed, key: &Q) -> u64 {
    let mut sip = SipHash13::new(seed);
    for at in 0..Q::ATOMS {
        key.atom(at).hash_into(&mut sip);
    }
    sip.finish()
}

/// The cell of an index of `len` cells a hash starts its probe at: the high
/// bits of the product, which spreads a hash over any length.
fn home(hash: u64, len: usize) -> usize {
    ((u128::from(hash) * len as u128) >> 64) as usize
}

// ── the map ─────────────────────────────────────────────────────────────────

/// The end of a list of slots: the link to no slot ([`link_to`]).
const NIL: u32 = 0;
/// An index cell that names no slot.
const EMPTY: u32 = 0;

/// The link to the slot numbered `slot`, as a list of slots and a cell of the
/// index hold it: its number and one, so that [`NIL`] and [`EMPTY`] are 0 and
/// an empty map is all zero bytes.
fn link_to(slot: usize) -> u32 {
    slot as u32 + 1
}

/// The number of the slot `link` names, which is not [`NIL`] ([`link_to`]).
fn slot_number(link: u32) -> usize {
    (link - 1) as usize
}

// ── storage ─────────────────────────────────────────────────────────────────

/// Where a map keeps its slots and how it finds the slot of a key
/// (docs/adr/0108, D4 "Storage"), a parameter of its type: [`Inline`], the
/// bound and a hash index reserved in the map itself; `Heap`, the slots
/// grown as the map is filled and the index allotted whole at its first put;
/// [`Linear`], the bound reserved and
/// no index at all; `Rows`, `Heap` storage that records which rows moved
/// (docs/adr/0249, D2); or, in a run of memory the host lends for the map's life
/// (docs/adr/0154, D1), [`Lent`], the slots and no index, and
/// [`LentIndexed`], the slots and a hash index. Sealed: the map's algorithm
/// is written once over what the six give it, and no other storage can break
/// what it relies on.
pub trait MapStorage: storage::Sealed {
    /// What a slot keeps of its key beside the key for the map's lookups: the
    /// key's hash under the map's seed where the map keeps an index, nothing
    /// where it compares keys one by one.
    #[doc(hidden)]
    type Stamp: Copy;
    /// The slots of a map of `N` entries, each a key of `K` and a value of
    /// `V`.
    #[doc(hidden)]
    type Slots<K, V, const N: usize>: storage::SlotStore<K, V, Self::Stamp, Self::Generation>;
    /// How a map of `N` entries finds the slot of a key: the cells of its
    /// index, or nothing where it compares keys one by one.
    #[doc(hidden)]
    type Cells<const N: usize>: storage::KeyIndex<Self::Stamp>;
    /// The storage a copy of a map of this storage is kept in
    /// ([`BoundedMap::to_owned_storage`]), and a map a generated algorithm
    /// builds beside one it is lent (docs/adr/0154, D3): the storage itself
    /// where the map holds its own slots, and where its host lends them, the
    /// storage that holds them in the value and finds a key the same way,
    /// [`Linear`] for [`Lent`] and [`Inline`] for [`LentIndexed`], since a
    /// host lends a run to one map.
    type Owned: MapStorage<Stamp = Self::Stamp>;
    /// What each slot keeps of how many times it was freed (docs/adr/0154,
    /// D2): `u64` where the map names its slots to its host as [`MapSlot`]s,
    /// in [`Lent`] and [`LentIndexed`] storage, and `()` in every other, whose
    /// slots and positions ([`MapCursor`]) are then as large as they would be
    /// with no generation.
    type Generation: storage::Generation;
    /// What a map of this storage records of the changes its operations make
    /// (docs/adr/0249, D2): `()`, nothing, in every storage but `Rows`.
    #[doc(hidden)]
    type Record<K>: storage::Record<K>;
    /// The storage that keeps a map like this one's beside a search of its
    /// keys in order ([`Sorted`], docs/adr/0263, D4), which holds its own
    /// slots: what a map an algorithm builds beside one it is lent takes
    /// where its type names that lookup.
    type ByKey: SearchedByKey<Owned = Self::ByKey>;
    /// The storage that keeps a map like this one's with the lookup of a map
    /// whose type names none: this storage, and what a [`Sorted`] one is kept
    /// over.
    type Plain: MapStorage;

    /// The slots and the index of a copy of a map of this storage, `slots` and
    /// `index`, its order starting at `head` and holding `live` entries, in
    /// its owned storage: a copy of each where the storage is its own owned
    /// storage, as a map's clone has always been.
    #[doc(hidden)]
    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        head: u32,
        live: usize,
    ) -> storage::OwnedParts<Self, K, V, N>;
}

/// A map's storage held in the map, the bound reserved: `N` slots and an index
/// of `2 * N` cells, so the map never allocates, in every configuration of the
/// crate's features. An empty map of it built under the zero seed is all zero
/// bytes (see the [module](self)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inline;

impl storage::Sealed for Inline {}

impl MapStorage for Inline {
    type Stamp = storage::KeyStamp;
    type Slots<K, V, const N: usize> =
        InlineElements<storage::Slot<K, V, storage::KeyStamp, ()>, N>;
    type Cells<const N: usize> = storage::Hashed<[[u32; N]; 2]>;
    type Owned = Inline;
    type Generation = ();
    type Record<K> = ();
    type ByKey = Sorted<Inline>;
    type Plain = Inline;

    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        (slots.duplicate(), index.clone())
    }
}

/// A map's storage on the heap: the slots grow as the map is filled, up to
/// what the bound needs and never past it, so a map of a large bound pays for
/// the slots of the entries it holds; the index is allotted whole, twice the
/// bound, at the map's first put, and never grows, so no put builds it again
/// (docs/adr/0108, D8 as amended 2026-12-09).
#[cfg(feature = "alloc")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heap;

#[cfg(feature = "alloc")]
impl storage::Sealed for Heap {}

#[cfg(feature = "alloc")]
impl MapStorage for Heap {
    type Stamp = storage::KeyStamp;
    type Slots<K, V, const N: usize> = alloc::vec::Vec<storage::Slot<K, V, storage::KeyStamp, ()>>;
    type Cells<const N: usize> = storage::Hashed<alloc::vec::Vec<u32>>;
    type Owned = Heap;
    type Generation = ();
    type Record<K> = ();
    type ByKey = Sorted<Heap>;
    type Plain = Heap;

    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        (slots.clone(), index.clone())
    }
}

/// A map's storage held in the map, the bound reserved, with no index: `N`
/// slots, and a lookup that compares the key with each key the map holds, in
/// the map's order, so it makes at most `N` comparisons (docs/adr/0108, D4
/// "Storage"). For a small bound, where an index buys nothing a scan of a few
/// keys does not: the map hashes no key and no lookup of it reads its seed, so
/// a program whose maps are all of it carries no hash function, and a peer that
/// chooses the keys can make a lookup no worse than the `N` comparisons it
/// always is. What a document or a host sees of the map, its order, what each
/// operation answers, its saved form and its equality with a map of another
/// storage, is what it sees of an [`Inline`] map given the same operations.
///
/// The map keeps the seed it was built with only to hand it on, to the maps
/// drawn from it ([`BoundedMap::derived_seed`]) and to a copy in another
/// storage, so `BoundedMap::<K, V, N, Linear>::new()` builds it with none, all
/// zero bytes, and it never allocates, in every configuration of the crate's
/// features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linear;

impl storage::Sealed for Linear {}

impl MapStorage for Linear {
    type Stamp = ();
    type Slots<K, V, const N: usize> = InlineElements<storage::Slot<K, V, (), ()>, N>;
    type Cells<const N: usize> = storage::Scan;
    type Owned = Linear;
    type Generation = ();
    type Record<K> = ();
    type ByKey = Sorted<Inline>;
    type Plain = Linear;

    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        (slots.duplicate(), *index)
    }
}

/// A storage a [`Sorted`] map is kept over: [`Inline`] and `Heap`, the two
/// that hold their own slots.
pub trait SortedBase: MapStorage + storage::Sealed {
    /// The slots of a sorted map of `N` entries, which keep no stamp.
    #[doc(hidden)]
    type SortedSlots<K, V, const N: usize>: storage::SlotStore<K, V, (), ()>;
    /// The positions of a sorted map's order of `N` entries, beside as many
    /// more, which a copy into a larger bound ranks the copied map's slots in.
    #[doc(hidden)]
    type SortedCells<const N: usize>: storage::CellStore + Clone + PartialEq;

    /// A copy of the slots.
    #[doc(hidden)]
    fn duplicate_slots<K: Clone, V: Clone, const N: usize>(
        slots: &Self::SortedSlots<K, V, N>,
    ) -> Self::SortedSlots<K, V, N>;
}

impl SortedBase for Inline {
    type SortedSlots<K, V, const N: usize> = InlineElements<storage::Slot<K, V, (), ()>, N>;
    type SortedCells<const N: usize> = [[u32; N]; 2];

    fn duplicate_slots<K: Clone, V: Clone, const N: usize>(
        slots: &Self::SortedSlots<K, V, N>,
    ) -> Self::SortedSlots<K, V, N> {
        slots.duplicate()
    }
}

#[cfg(feature = "alloc")]
impl SortedBase for Heap {
    type SortedSlots<K, V, const N: usize> = alloc::vec::Vec<storage::Slot<K, V, (), ()>>;
    type SortedCells<const N: usize> = alloc::vec::Vec<u32>;

    fn duplicate_slots<K: Clone, V: Clone, const N: usize>(
        slots: &Self::SortedSlots<K, V, N>,
    ) -> Self::SortedSlots<K, V, N> {
        slots.clone()
    }
}

/// The storage of a map whose lookup is a binary search of its keys
/// (docs/adr/0263): the slots of `S` and, beside them, the positions of the
/// keys in the order of their atoms ([`key_order`]), so a lookup compares at
/// most as many keys as the binary digits of the entries held, whatever keys a
/// peer chose, and hashes none. A put of an absent key and a remove move the
/// positions after theirs by one. Which entries the map holds, their walk
/// order, what each operation answers, its saved form and its equality with a
/// map of another storage are what they are of a map in `S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sorted<S>(PhantomData<S>);

impl<S> storage::Sealed for Sorted<S> {}

/// A storage whose maps find a key by a binary search of the keys in order:
/// [`Sorted`] and no other. What a function whose cost is declared for such a
/// lookup states of the storage it is lent.
pub trait SearchedByKey: MapStorage {}

impl<S: SortedBase> SearchedByKey for Sorted<S> {}

impl<S: SortedBase> MapStorage for Sorted<S> {
    type Stamp = ();
    type Slots<K, V, const N: usize> = S::SortedSlots<K, V, N>;
    type Cells<const N: usize> = storage::Ranked<S::SortedCells<N>>;
    type Owned = Sorted<S>;
    type Generation = ();
    type Record<K> = ();
    type ByKey = Sorted<S>;
    type Plain = S;

    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        (S::duplicate_slots(slots), index.clone())
    }
}

/// A map's storage in a run of [`LentSlot`]s its host lends for the life
/// `'a` of the map, with no index (docs/adr/0154, D1): the map may hold as many
/// entries as the run has slots, its limit ([`BoundedMap::limit`]), at most
/// `N`, and a lookup compares the key with each key the map holds, as in
/// [`Linear`] storage, so the map hashes no key. The map value holds its seed,
/// the ends of its order, its free list, its count and the run, never a slot:
/// a map of any bound lent no slot is a few words, and one lent `c` slots
/// borrows `c` slots' bytes and no more. What a document or a host sees of
/// the map, its order, what each operation answers, its saved form and its
/// equality with a map of another storage, is what it sees of an [`Inline`]
/// map given the same operations, once the map is lent `N` slots; lent fewer,
/// a put of an absent key answers [`PutOutcome::Full`] once the map holds its
/// limit, as an inline map does once it holds `N`.
///
/// Built by `BoundedMap::over`. A map built any other way
/// ([`BoundedMap::with_seed`], [`FromSeed`]) is lent no slot, its limit 0. A
/// copy of the map, which no run is lent to, is kept in [`Linear`] storage
/// ([`MapStorage::Owned`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lent<'a>(PhantomData<&'a mut ()>);

impl storage::Sealed for Lent<'_> {}

impl<'a> MapStorage for Lent<'a> {
    type Stamp = ();
    type Slots<K, V, const N: usize> = storage::LentSlots<'a, K, V, (), u64>;
    type Cells<const N: usize> = storage::Scan;
    type Owned = Linear;
    type Generation = u64;
    type Record<K> = ();
    type ByKey = Sorted<Inline>;
    type Plain = Lent<'a>;

    /// Each slot taken copied into the value, at its number, without its
    /// generation, which a copy, naming no slot, does not keep.
    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        _index: &Self::Cells<N>,
        _head: u32,
        _live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        let mut owned = InlineElements::<storage::Slot<K, V, (), ()>, N>::empty();
        for slot in slots.taken() {
            // At most the run's slots, which are at most `N`.
            if owned.push_within(slot.regenerated(()), N).is_err() {
                break;
            }
        }
        (owned, storage::Scan)
    }
}

/// A map's storage in runs its host lends for the life `'a` of the map, its
/// slots ([`LentIndexedSlot`]) and the cells of its hash index
/// ([`LentCell`]), twice as many cells as slots, so a full map leaves the
/// index half empty, as [`Inline`] storage's is (docs/adr/0154, D1). The map
/// may hold as many entries as the run has slots, its limit, at most `N`; it
/// hashes and probes as an inline map does, under its seed. What a document or
/// a host sees of it is what [`Lent`] storage says. A copy of the map is kept
/// in [`Inline`] storage ([`MapStorage::Owned`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LentIndexed<'a>(PhantomData<&'a mut ()>);

impl storage::Sealed for LentIndexed<'_> {}

impl<'a> MapStorage for LentIndexed<'a> {
    type Stamp = storage::KeyStamp;
    type Slots<K, V, const N: usize> = storage::LentSlots<'a, K, V, storage::KeyStamp, u64>;
    type Cells<const N: usize> = storage::Hashed<storage::LentCells<'a>>;
    type Owned = Inline;
    type Generation = u64;
    type Record<K> = ();
    type ByKey = Sorted<Inline>;
    type Plain = LentIndexed<'a>;

    /// Each slot taken copied into the value, at its number, without its
    /// generation, and the index built again at twice the bound from the
    /// slots' stamps, no key hashed again.
    fn owned_parts<K: Clone, V: Clone, const N: usize>(
        slots: &Self::Slots<K, V, N>,
        _index: &Self::Cells<N>,
        head: u32,
        live: usize,
    ) -> storage::OwnedParts<Self, K, V, N> {
        let mut owned = InlineElements::<storage::Slot<K, V, storage::KeyStamp, ()>, N>::empty();
        for slot in slots.taken() {
            // At most the run's slots, which are at most `N`.
            if owned.push_within(slot.regenerated(()), N).is_err() {
                break;
            }
        }
        let mut index = <storage::Hashed<[[u32; N]; 2]> as KeyIndex<storage::KeyStamp>>::VACANT;
        index.refill(owned.held_mut(), head, live, N);
        (owned, index)
    }
}

/// One slot of a map in [`Lent`] storage, held in the run its host lends: an
/// entry of the map or none, and the links of the map's order, as an
/// [`Inline`] map holds a slot in itself. The host builds each empty
/// ([`Self::EMPTY`]), lends the run to `BoundedMap::over`, and reaches what
/// it holds only through the map while the map lives; a map dropped drops the
/// entries it left in the run.
#[repr(transparent)]
pub struct LentSlot<K, V>(Slot<K, V, (), u64>);

impl<K, V> LentSlot<K, V> {
    /// A slot that holds no entry, which a host fills the run it lends with.
    pub const EMPTY: Self = Self(Slot::vacant((), 0));

    /// [`Self::EMPTY`], for a run built by a function
    /// (`core::array::from_fn`).
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    /// Whether the slot holds an entry: none, once the map it was lent to is
    /// dropped.
    pub fn holds_entry(&self) -> bool {
        self.0.entry.is_some()
    }
}

/// One slot of a map in [`LentIndexed`] storage, held in the run of slots its
/// host lends, as [`LentSlot`] is in [`Lent`] storage, with the hash of its
/// key, which a rebuild of the index reads instead of hashing again, and the
/// cell of the index that names it, which a clear empties.
#[repr(transparent)]
pub struct LentIndexedSlot<K, V>(Slot<K, V, storage::KeyStamp, u64>);

impl<K, V> LentIndexedSlot<K, V> {
    /// A slot that holds no entry, which a host fills the run it lends with.
    pub const EMPTY: Self = Self(Slot::vacant(storage::KeyStamp::of(0), 0));

    /// [`Self::EMPTY`], for a run built by a function
    /// (`core::array::from_fn`).
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    /// Whether the slot holds an entry: none, once the map it was lent to is
    /// dropped.
    pub fn holds_entry(&self) -> bool {
        self.0.entry.is_some()
    }
}

/// One cell of the hash index of a map in [`LentIndexed`] storage, held in the
/// run of cells its host lends, twice as many as the slots: the link to the
/// slot of a key, or none. Built empty ([`Self::EMPTY`]); a map built over a
/// run empties every cell of it first, so a run lent again holds nothing of
/// the map it was lent to before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct LentCell(u32);

impl LentCell {
    /// A cell that names no slot.
    pub const EMPTY: Self = Self(EMPTY);

    /// [`Self::EMPTY`].
    pub const fn empty() -> Self {
        Self::EMPTY
    }

    /// Whether the cell names a slot: a cell the map it was lent to left
    /// naming one is emptied by the next map built over the run.
    pub const fn names_slot(self) -> bool {
        self.0 != EMPTY
    }
}

/// Why the runs a host lends a map were refused where the map is built
/// (`BoundedMap::over`): the type holds the bound, the run the limit, and
/// the storage never grows (docs/adr/0154, D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LendRefused {
    /// More slots were lent than the bound of the map's type.
    PastBound {
        /// How many slots were lent.
        lent: usize,
        /// The bound `N` of the map's type.
        bound: usize,
    },
    /// Fewer index cells were lent than twice the slots lent.
    IndexShort {
        /// How many cells were lent.
        cells: usize,
        /// How many the index of the slots lent needs.
        needed: usize,
    },
}

impl core::fmt::Display for LendRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PastBound { lent, bound } => write!(
                f,
                "{lent} slots lent to a map bounded by {bound}, past its bound"
            ),
            Self::IndexShort { cells, needed } => write!(
                f,
                "{cells} index cells lent where the slots lent need {needed}"
            ),
        }
    }
}

/// What [`MapStorage`] is built from, out of reach outside this module: the
/// slot a map holds an entry in, the operations on the slots, and how a map
/// finds the slot of a key, by an index of a key's hash or by comparing keys
/// one by one.
mod storage {
    use core::marker::PhantomData;
    use core::ptr::NonNull;

    use super::{hash_of, home, same_key, slot_number, MapKey, MapSeed, EMPTY, NIL};
    use crate::list_storage::{ElementStore, InlineElements};

    /// The cells of an index written zero are every one `EMPTY`
    /// (`CellStore::write_vacant` of an inline index).
    const _: () = assert!(
        EMPTY == 0,
        "an index written zero is an index of empty cells"
    );

    /// Implemented by [`super::Inline`], `Heap`, [`super::Linear`], `Rows`,
    /// [`super::Lent`] and [`super::LentIndexed`] alone.
    pub trait Sealed {}

    /// One slot of a map: its entry, or none for a slot on the free list; what
    /// the map's lookups keep of its key, its stamp `H` (the key's hash, which a
    /// rebuild of the index reads instead of hashing again, or nothing for a
    /// map with no index); and the links to its neighbours, in the map's order
    /// for a slot in use and on the free list (`next` alone) for one that is
    /// not; and its generation `G` ([`Generation`], docs/adr/0154, D2):
    /// nothing in a storage that names no slot to its host, so its slot is as
    /// large as a slot with no generation, and in one that does, how many times
    /// the slot was freed, which a host's `MapSlot` carries.
    ///
    /// In a map whose type names its order (docs/adr/0207, D5) `next` links a
    /// slot in use to the one after it in that order, and `prev` is no link
    /// of the slot's own: the `prev`s of the slots, read by slot number, are
    /// the array of the order's positions, the slot numbered `p` holding the
    /// link to the slot whose entry stands at position `p`, whatever that
    /// slot itself holds. A map holds no more entries than it has taken
    /// slots, so every position has a slot to stand in.
    #[derive(Clone)]
    pub struct Slot<K, V, H, G> {
        pub(super) entry: Option<(K, V)>,
        pub(super) stamp: H,
        pub(super) prev: u32,
        pub(super) next: u32,
        pub(super) generation: G,
    }

    impl<K, V, H, G> Slot<K, V, H, G> {
        /// The slot that holds no entry, stamped `stamp`, of the generation
        /// `generation`.
        pub(super) const fn vacant(stamp: H, generation: G) -> Self {
            Self {
                entry: None,
                stamp,
                prev: NIL,
                next: NIL,
                generation,
            }
        }

        /// A copy of the slot of the generation `generation`: what a copy of a
        /// map in storage of another generation holds.
        pub(super) fn regenerated<F>(&self, generation: F) -> Slot<K, V, H, F>
        where
            K: Clone,
            V: Clone,
            H: Copy,
        {
            Slot {
                entry: self.entry.clone(),
                stamp: self.stamp,
                prev: self.prev,
                next: self.next,
                generation,
            }
        }
    }

    /// What a map that keeps an index holds of each slot beside its key, the
    /// stamp of [`super::Inline`], `Heap` and [`super::LentIndexed`]
    /// storage: the key's hash under the map's seed, which a rebuild of the
    /// index reads instead of hashing again, and, while the slot holds an
    /// entry, the cell of the index that names it, which a clear empties
    /// without reading another cell (docs/adr/0108, D8 as amended 2026-12-09).
    /// Every write of a cell that names a slot writes the slot's `cell` with
    /// it: the index's taking of an entry, a remove's move of a key back and a
    /// rebuild.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct KeyStamp {
        pub(super) hash: u64,
        pub(super) cell: usize,
    }

    impl KeyStamp {
        /// The stamp of a key of hash `hash`, which no cell names yet: the
        /// index writes the cell where it takes the entry in.
        pub(super) const fn of(hash: u64) -> Self {
            Self { hash, cell: 0 }
        }
    }

    /// What a slot keeps of how many times it was freed (docs/adr/0154, D2):
    /// `u64` in a storage whose map names its slots to its host
    /// ([`super::Lent`], [`super::LentIndexed`]), moved each time the slot is
    /// freed and 0 for one never freed, so a map built empty in a const context
    /// is still all zero bytes; and `()` in every other, which costs a slot and
    /// a position nothing.
    pub trait Generation: Copy + Eq + core::fmt::Debug {
        /// The generation of a slot never freed.
        const FIRST: Self;
        /// Whether a slot keeps one: a clear then frees every slot it took,
        /// moving each one's generation, where a storage that keeps none
        /// gives its slots back.
        const KEPT: bool;
        /// The generation of the slot once it is freed.
        fn moved(self) -> Self;
        /// Whether a slot of this generation is retired: never taken again,
        /// and counted as taken toward the map's limit (docs/adr/0154, D2 as
        /// amended on acceptance). Never, for a slot that keeps no
        /// generation, since no host names it.
        fn retired(self) -> bool;
    }

    impl Generation for () {
        const FIRST: Self = ();
        const KEPT: bool = false;
        fn moved(self) -> Self {}
        fn retired(self) -> bool {
            false
        }
    }

    /// SCE's one rule for a generation ([`crate::SlotIndex`]): the next one
    /// at each free, and a slot whose generation reaches
    /// [`crate::SlotIndex::RETIRED`] retired.
    impl Generation for u64 {
        const FIRST: Self = 0;
        const KEPT: bool = true;
        fn moved(self) -> Self {
            crate::SlotIndex::next_generation(self)
        }
        fn retired(self) -> bool {
            crate::SlotIndex::is_retired(self)
        }
    }

    /// What a map's storage records of the changes its operations make
    /// (docs/adr/0249, D2). Each operation of the map tells it of the slot it
    /// changed, wherever the operation is called from, so no caller keeps a list
    /// of what it wrote. `()` records nothing and costs nothing; `Rows` storage
    /// records which rows a store that holds the map is to be given.
    pub trait Record<K>: Sized {
        /// What a map just built has recorded, and a copy of a map.
        const NONE: Self;
        /// Whether a clear hands over each entry it lets go of
        /// ([`Self::let_go`]), where one that records nothing gives the slots
        /// back with what they hold.
        const KEPT: bool;
        /// The slot numbered `slot`, just taken, holds the entry of a key the
        /// map did not hold.
        fn inserted(&mut self, slot: usize);
        /// The value held in the slot numbered `slot` was replaced where it
        /// stands, or is lent to be written.
        fn written(&mut self, slot: usize);
        /// Empty `entry`, what the slot numbered `slot` holds, whose key the map
        /// then holds no more. One that records nothing drops it where it lies,
        /// so a large value is moved nowhere (docs/adr/0175, D2).
        fn let_go<V>(&mut self, slot: usize, entry: &mut Option<(K, V)>);
        /// The map gives every slot back, each entry handed over before.
        fn given_back(&mut self);
    }

    impl<K> Record<K> for () {
        const NONE: Self = ();
        const KEPT: bool = false;

        #[inline(always)]
        fn inserted(&mut self, _slot: usize) {}

        #[inline(always)]
        fn written(&mut self, _slot: usize) {}

        #[inline(always)]
        fn let_go<V>(&mut self, _slot: usize, entry: &mut Option<(K, V)>) {
            *entry = None;
        }

        #[inline(always)]
        fn given_back(&mut self) {}
    }

    /// The slots and the index of a copy of a map of the storage `S` in its
    /// owned storage (`MapStorage::owned_parts`).
    pub type OwnedParts<S, K, V, const N: usize> = (
        <<S as super::MapStorage>::Owned as super::MapStorage>::Slots<K, V, N>,
        <<S as super::MapStorage>::Owned as super::MapStorage>::Cells<N>,
    );

    /// The slots of a map, numbered from 0 in the order they were first taken.
    pub trait SlotStore<K, V, H, G>: Sized {
        /// The store of a map that has taken no slot.
        const VACANT: Self;
        /// Write [`Self::VACANT`] at `dst` through its own address, so no
        /// value of a store that holds the map's bound in itself is held
        /// anywhere else (docs/adr/0175, D2).
        ///
        /// # Safety
        ///
        /// `dst` is valid for writes of the store and aligned for it, and
        /// holds nothing that needs a drop.
        unsafe fn write_vacant(dst: *mut Self);
        /// The slots taken so far.
        fn taken(&self) -> &[Slot<K, V, H, G>];
        /// The slots taken so far, to write.
        fn taken_mut(&mut self) -> &mut [Slot<K, V, H, G>];
        /// Take the slot after the last one taken, holding `slot`: whether
        /// there was one to take.
        fn take_slot(&mut self, slot: Slot<K, V, H, G>) -> bool;
        /// How many slots the store can take for a map bounded by `bound`:
        /// the bound, or the slots its host lent (docs/adr/0154, D1).
        fn room(&self, bound: usize) -> usize;
        /// Give back every slot, the storage kept for the slots taken next.
        fn give_back(&mut self);
    }

    /// The cells of a map's index, each the link to the slot of a key
    /// (`link_to`), or `EMPTY`.
    pub trait CellStore: Sized {
        /// The cells of a map that holds nothing, every one `EMPTY`.
        const VACANT: Self;
        /// Write [`Self::VACANT`] at `dst` through its own address, as
        /// [`SlotStore::write_vacant`] writes the slots.
        ///
        /// # Safety
        ///
        /// As [`SlotStore::write_vacant`].
        unsafe fn write_vacant(dst: *mut Self);
        /// How many cells there are.
        fn cell_count(&self) -> usize;
        /// The cell `at`.
        fn cell(&self, at: usize) -> u32;
        /// Write `value` into the cell `at`.
        fn set_cell(&mut self, at: usize, value: u32);
        /// Every cell `EMPTY`, `len` of them: an index held on the heap
        /// that holds no cell yet is allotted at that length whole, by one
        /// zeroed allocation, and one that holds cells keeps its length.
        fn reset(&mut self, len: usize);
    }

    /// What a lookup of a key found ([`KeyIndex::find`]).
    pub enum Lookup<P, H> {
        /// The key, in the slot `slot` links to, held at `place` by the index.
        Found { slot: u32, place: P },
        /// Not the key: the key's stamp, which a put of it keeps in its slot,
        /// and the empty cell the search stopped at, where the index has
        /// cells, which the put takes without probing again.
        Absent { stamp: H, vacant: Option<usize> },
    }

    /// How a map whose slots are stamped `H` finds the slot of a key. Each
    /// operation is handed the map's slots and the head of its order; the
    /// slots and the links are the map's to write, and the index reads them.
    pub trait KeyIndex<H>: Sized + PartialEq {
        /// The index of a map that holds nothing.
        const VACANT: Self;
        /// Write [`Self::VACANT`] at `dst` through its own address, as
        /// [`SlotStore::write_vacant`] writes the slots.
        ///
        /// # Safety
        ///
        /// As [`SlotStore::write_vacant`].
        unsafe fn write_vacant(dst: *mut Self);
        /// Where the index holds a key it found, which a remove of it reads.
        type Place: Copy;
        /// Where `key` is among `slots`, whose order starts at `head`, the
        /// map keyed by `seed`; or, where the map does not hold it, its stamp.
        fn find<K: MapKey, V, G, Q: MapKey + ?Sized>(
            &self,
            seed: &MapSeed,
            slots: &[Slot<K, V, H, G>],
            head: u32,
            key: &Q,
        ) -> Lookup<Self::Place, H>;
        /// Take in the entry the map has just linked into its order at `at`,
        /// stamped as [`Self::find`] answered, the map limited to `limit`
        /// (`BoundedMap::limit`), at `vacant`, the empty cell that search
        /// stopped at, where it answered one and nothing was entered or let go
        /// since.
        fn enter<K: MapKey, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, H, G>],
            head: u32,
            at: u32,
            limit: usize,
            vacant: Option<usize>,
        );
        /// Let go of the key found at `place`, whose slot the map has taken out
        /// of its order.
        fn leave<K, V, G>(&mut self, slots: &mut [Slot<K, V, H, G>], place: Self::Place);
        /// Let go of every key of `slots`, the slots the map has taken, which
        /// it frees or gives back next: what a clear does to the index. Only
        /// the cell of each slot that holds an entry is read or written, so
        /// it costs the slots and not the cells (docs/adr/0108, D8 as amended
        /// 2026-12-09).
        fn let_go<K, V, G>(&mut self, slots: &[Slot<K, V, H, G>]);
        /// Every cell emptied, whatever it held, the storage kept: what a map
        /// built over a run of cells its host lends starts with.
        fn empty(&mut self);
        /// Stamp each entry again under `seed` and take them all in again.
        fn restamp<K: MapKey, V, G>(
            &mut self,
            seed: &MapSeed,
            slots: &mut [Slot<K, V, H, G>],
            head: u32,
        );
        /// Whether the index keeps the positions of an order of the keys, which
        /// a copy into a map of another bound ranks rather than searches for.
        const KEEPS_POSITIONS: bool = false;
        /// The link at position `at` of an index that keeps positions.
        fn position_link(&self, _at: usize) -> u32 {
            super::NIL
        }
        /// Take in, into an index that holds no key, the positions of another
        /// map's order of `live` entries, `position` naming the link at each,
        /// `walk` the links of that map in its walk order, which this map
        /// holds at the slots numbered from 0 in that order, the map limited
        /// to `limit`.
        fn adopt(
            &mut self,
            _limit: usize,
            _live: usize,
            _position: impl Fn(usize) -> u32,
            _walk: impl Iterator<Item = u32>,
        ) {
        }
        /// How many cells of the index name a slot, or `None` for an index
        /// that keeps no cells.
        #[cfg(test)]
        fn occupied(&self) -> Option<usize>;
        /// Whether each slot of `slots` that holds an entry is named by the
        /// cell it keeps, which a clear empties: true for an index that keeps
        /// no cells.
        #[cfg(test)]
        fn names_its_slots<K, V, G>(&self, slots: &[Slot<K, V, H, G>]) -> bool;
    }

    /// An open-addressing index (docs/adr/0108, D8): the cells `C`, twice the
    /// map's limit, so a full map leaves it half empty, probed linearly from
    /// the cell a key's hash starts at. A remove leaves no tombstone: it moves
    /// back the cells after the key's that their probes allow, to the next
    /// empty one (Knuth, *The Art of Computer Programming*, vol. 3, section
    /// 6.4, Algorithm R), so every cell that names a slot names a live entry and
    /// a probe reads at most the entries held and one empty cell. Each slot's
    /// stamp is its key's hash under the map's seed and the cell that names it
    /// ([`KeyStamp`]), so a clear empties the cells of the entries alone. The
    /// index is twice the limit from the map's first entry on and never grows:
    /// held in the map or in a host's run from the start, and on the heap
    /// allotted whole at the first put (D8 as amended 2026-12-09).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Hashed<C> {
        pub(super) cells: C,
    }

    impl<C: CellStore> Hashed<C> {
        /// The index again, `len` cells long, with every entry linked from
        /// `head` at the first empty cell its stamp probes.
        fn rebuild<K, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, KeyStamp, G>],
            head: u32,
            len: usize,
        ) {
            crate::steps::add(len as u64);
            self.cells.reset(len);
            if len == 0 {
                return;
            }
            let mut at = head;
            while at != NIL {
                let number = slot_number(at);
                let mut cell = home(slots[number].stamp.hash, len);
                crate::steps::add(1);
                while self.cells.cell(cell) != EMPTY {
                    cell = if cell + 1 == len { 0 } else { cell + 1 };
                    crate::steps::add(1);
                }
                self.name_slot(slots, cell, at);
                at = slots[number].next;
            }
        }

        /// The index at twice the limit, each entry at the cell its stamp
        /// first probes free: an index on the heap holds no cell for a map
        /// that holds nothing.
        pub(super) fn refill<K, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, KeyStamp, G>],
            head: u32,
            live: usize,
            limit: usize,
        ) {
            if live == 0 {
                return;
            }
            self.rebuild(slots, head, limit.saturating_mul(2));
        }

        /// The cell `cell` names the slot `at` links to, and the slot keeps
        /// the cell: every write of a cell that names a slot is this one.
        fn name_slot<K, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, KeyStamp, G>],
            cell: usize,
            at: u32,
        ) {
            self.cells.set_cell(cell, at);
            slots[slot_number(at)].stamp.cell = cell;
        }
    }

    impl<C: CellStore + PartialEq> KeyIndex<KeyStamp> for Hashed<C> {
        const VACANT: Self = Self {
            cells: <C as CellStore>::VACANT,
        };
        type Place = usize;

        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract, for the index's one field,
            // written through its own address.
            unsafe {
                C::write_vacant(core::ptr::addr_of_mut!((*dst).cells));
            }
        }

        /// The probe from the cell the key's hash starts at, past the cells of
        /// other keys, to the key or to an empty cell, which an absent key's
        /// put then takes.
        fn find<K: MapKey, V, G, Q: MapKey + ?Sized>(
            &self,
            seed: &MapSeed,
            slots: &[Slot<K, V, KeyStamp, G>],
            _head: u32,
            key: &Q,
        ) -> Lookup<usize, KeyStamp> {
            let hash = hash_of(seed, key);
            let len = self.cells.cell_count();
            let mut cell = home(hash, len);
            for _ in 0..len {
                crate::steps::add(1);
                let at = self.cells.cell(cell);
                if at == EMPTY {
                    return Lookup::Absent {
                        stamp: KeyStamp::of(hash),
                        vacant: Some(cell),
                    };
                }
                let slot = &slots[slot_number(at)];
                let found = slot.stamp.hash == hash
                    && slot
                        .entry
                        .as_ref()
                        .is_some_and(|(held, _)| same_key(held, key));
                if found {
                    return Lookup::Found {
                        slot: at,
                        place: cell,
                    };
                }
                cell = if cell + 1 == len { 0 } else { cell + 1 };
            }
            Lookup::Absent {
                stamp: KeyStamp::of(hash),
                vacant: None,
            }
        }

        /// The entry takes the empty cell the search for its key stopped at,
        /// `vacant`, and probes for the first empty cell only where it was
        /// handed none. An index on the heap that holds no cell yet is allotted
        /// first, twice the limit, by one zeroed allocation, which the build
        /// that measures counts as the one call it is (docs/adr/0169, R4: a
        /// primitive of the platform, named with its bound); it never grows
        /// after, so no put builds it again.
        fn enter<K, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, KeyStamp, G>],
            head: u32,
            at: u32,
            limit: usize,
            vacant: Option<usize>,
        ) {
            let len = limit.saturating_mul(2);
            if self.cells.cell_count() == 0 && len != 0 {
                crate::steps::add(1);
                self.cells.reset(len);
            }
            if self.cells.cell_count() != len {
                // An index of another length, which no storage holds once it
                // holds an entry, is built again at this one.
                self.rebuild(slots, head, len);
                return;
            }
            if let Some(cell) = vacant.filter(|&cell| cell < len) {
                crate::steps::add(1);
                if self.cells.cell(cell) == EMPTY {
                    self.name_slot(slots, cell, at);
                    return;
                }
            }
            let mut cell = home(slots[slot_number(at)].stamp.hash, len);
            for _ in 0..len {
                crate::steps::add(1);
                if self.cells.cell(cell) == EMPTY {
                    self.name_slot(slots, cell, at);
                    return;
                }
                cell = if cell + 1 == len { 0 } else { cell + 1 };
            }
            // Every cell holds a key, which a limit of half the cells rules
            // out; a rebuild at the same length takes the entry in all the
            // same.
            self.rebuild(slots, head, len);
        }

        /// Let go of the key at `place` by Algorithm R: walk the cells after
        /// it to the next empty one, and move back into the cell left free
        /// each key whose probe starts outside the cells from there to where it
        /// stands, cyclically, so that its probe would otherwise stop at the
        /// free cell short of it; the cell it moved from is then the one left
        /// free, and the key's slot keeps the cell it moved to. The cell left
        /// free last is emptied. Every key is then reached from the cell its
        /// probe starts at with no empty cell between, and no cell names a
        /// slot that holds no entry.
        fn leave<K, V, G>(&mut self, slots: &mut [Slot<K, V, KeyStamp, G>], place: usize) {
            let len = self.cells.cell_count();
            let mut free = place;
            let mut cell = place;
            loop {
                cell = if cell + 1 == len { 0 } else { cell + 1 };
                if cell == place {
                    break;
                }
                crate::steps::add(1);
                let at = self.cells.cell(cell);
                if at == EMPTY {
                    break;
                }
                let start = home(slots[slot_number(at)].stamp.hash, len);
                let reached_past_free = if free <= cell {
                    free < start && start <= cell
                } else {
                    free < start || start <= cell
                };
                if !reached_past_free {
                    self.name_slot(slots, free, at);
                    free = cell;
                }
            }
            self.cells.set_cell(free, EMPTY);
        }

        /// The cell each slot that holds an entry keeps, emptied: as many
        /// cells as entries, and no other read, whatever the index's length.
        fn let_go<K, V, G>(&mut self, slots: &[Slot<K, V, KeyStamp, G>]) {
            for slot in slots {
                if slot.entry.is_some() {
                    self.cells.set_cell(slot.stamp.cell, EMPTY);
                }
            }
        }

        fn empty(&mut self) {
            let len = self.cells.cell_count();
            crate::steps::add(len as u64);
            self.cells.reset(len);
        }

        /// Each entry's hash taken again under `seed`, and the index built
        /// again at its length.
        fn restamp<K: MapKey, V, G>(
            &mut self,
            seed: &MapSeed,
            slots: &mut [Slot<K, V, KeyStamp, G>],
            head: u32,
        ) {
            let mut at = head;
            while at != NIL {
                let slot = &mut slots[slot_number(at)];
                if let Some((key, _)) = &slot.entry {
                    slot.stamp.hash = hash_of(seed, key);
                }
                at = slot.next;
            }
            let len = self.cells.cell_count();
            self.rebuild(slots, head, len);
        }

        #[cfg(test)]
        fn occupied(&self) -> Option<usize> {
            Some(
                (0..self.cells.cell_count())
                    .filter(|&cell| self.cells.cell(cell) != EMPTY)
                    .count(),
            )
        }

        #[cfg(test)]
        fn names_its_slots<K, V, G>(&self, slots: &[Slot<K, V, KeyStamp, G>]) -> bool {
            slots.iter().enumerate().all(|(number, slot)| {
                slot.entry.is_none()
                    || (slot.stamp.cell < self.cells.cell_count()
                        && self.cells.cell(slot.stamp.cell) == super::link_to(number))
            })
        }
    }

    /// The index of a [`super::Sorted`] map (docs/adr/0263, D3): the link to the
    /// slot of each entry at its position in the order of the keys' atoms,
    /// `len` of them, the first half of the cells; the second half is where a
    /// copy ranks the slots of the map it copies. A lookup halves the
    /// positions, a put of an absent key moves those from its place up by one,
    /// and a remove those after its place down by one.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Ranked<C> {
        pub(super) cells: C,
        pub(super) len: u32,
    }

    impl<C: CellStore> Ranked<C> {
        /// The cells of a map limited to `limit`, allotted where none are held:
        /// positions and, beside them, as many ranks. An index held in the map
        /// has them from the start; one on the heap takes them at its first
        /// entry, one zeroed allocation counted as one call, and never grows.
        fn allot(&mut self, limit: usize) {
            if self.cells.cell_count() == 0 && limit != 0 {
                crate::steps::add(1);
                self.cells.reset(limit.saturating_mul(2));
            }
        }

        /// The link at position `at`, which is below the count held.
        fn link(&self, at: usize) -> u32 {
            self.cells.cell(at)
        }

        /// The position `key` stands at, or would take, among the entries of
        /// `slots`: `Ok` where the map holds it, `Err` where it is absent.
        fn search<K: MapKey, V, G, Q: MapKey + ?Sized>(
            &self,
            slots: &[Slot<K, V, (), G>],
            key: &Q,
        ) -> Result<usize, usize> {
            let (mut low, mut high) = (0, self.len as usize);
            while low < high {
                crate::steps::add(1);
                let middle = low + (high - low) / 2;
                let order = slots[slot_number(self.link(middle))]
                    .entry
                    .as_ref()
                    .map(|(held, _)| super::key_order(held, key));
                match order {
                    Some(core::cmp::Ordering::Equal) => return Ok(middle),
                    Some(core::cmp::Ordering::Less) => low = middle + 1,
                    Some(core::cmp::Ordering::Greater) | None => high = middle,
                }
            }
            Err(low)
        }

        /// Put the link `at` at position `place`, those from it moved up.
        fn open(&mut self, place: usize, at: u32) {
            let len = self.len as usize;
            crate::steps::add((len - place) as u64);
            for position in (place..len).rev() {
                let moved = self.link(position);
                self.cells.set_cell(position + 1, moved);
            }
            self.cells.set_cell(place, at);
            self.len += 1;
        }
    }

    impl<C: CellStore + PartialEq> KeyIndex<()> for Ranked<C> {
        const VACANT: Self = Self {
            cells: <C as CellStore>::VACANT,
            len: 0,
        };
        type Place = usize;

        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract, for each field of the index,
            // written through its own address.
            unsafe {
                C::write_vacant(core::ptr::addr_of_mut!((*dst).cells));
                core::ptr::addr_of_mut!((*dst).len).write(0);
            }
        }

        fn find<K: MapKey, V, G, Q: MapKey + ?Sized>(
            &self,
            _seed: &MapSeed,
            slots: &[Slot<K, V, (), G>],
            _head: u32,
            key: &Q,
        ) -> Lookup<usize, ()> {
            match self.search(slots, key) {
                Ok(place) => Lookup::Found {
                    slot: self.link(place),
                    place,
                },
                Err(place) => Lookup::Absent {
                    stamp: (),
                    vacant: Some(place),
                },
            }
        }

        /// The entry takes the position its key's search answered, `vacant`,
        /// and is searched for only where it was handed none.
        fn enter<K: MapKey, V, G>(
            &mut self,
            slots: &mut [Slot<K, V, (), G>],
            _head: u32,
            at: u32,
            limit: usize,
            vacant: Option<usize>,
        ) {
            self.allot(limit);
            let place = match vacant.filter(|&place| place <= self.len as usize) {
                Some(place) => place,
                None => match slots[slot_number(at)].entry.as_ref() {
                    Some((key, _)) => self.search(slots, key).unwrap_or_else(|place| place),
                    None => return,
                },
            };
            self.open(place, at);
        }

        fn leave<K, V, G>(&mut self, _slots: &mut [Slot<K, V, (), G>], place: usize) {
            let len = self.len as usize;
            crate::steps::add(len.saturating_sub(place + 1) as u64);
            for position in place + 1..len {
                let moved = self.link(position);
                self.cells.set_cell(position - 1, moved);
            }
            self.len -= 1;
        }

        /// Every position let go at once: the count is all that says which
        /// cells are positions.
        fn let_go<K, V, G>(&mut self, _slots: &[Slot<K, V, (), G>]) {
            self.len = 0;
        }

        fn empty(&mut self) {
            self.len = 0;
        }

        /// The order of the keys is of their atoms, no seed's.
        fn restamp<K: MapKey, V, G>(
            &mut self,
            _seed: &MapSeed,
            _slots: &mut [Slot<K, V, (), G>],
            _head: u32,
        ) {
        }

        const KEEPS_POSITIONS: bool = true;

        fn position_link(&self, at: usize) -> u32 {
            self.link(at)
        }

        fn adopt(
            &mut self,
            limit: usize,
            live: usize,
            position: impl Fn(usize) -> u32,
            walk: impl Iterator<Item = u32>,
        ) {
            if live == 0 {
                return;
            }
            self.allot(limit);
            crate::steps::add(2 * live as u64);
            // The rank in the walk of each slot of the map copied, by its
            // number, which is below that map's bound and so below `limit`.
            for (rank, link) in walk.enumerate() {
                self.cells.set_cell(limit + slot_number(link), rank as u32);
            }
            for at in 0..live {
                let rank = self.cells.cell(limit + slot_number(position(at)));
                self.cells.set_cell(at, super::link_to(rank as usize));
            }
            self.len = live as u32;
        }

        #[cfg(test)]
        fn occupied(&self) -> Option<usize> {
            Some(self.len as usize)
        }

        #[cfg(test)]
        fn names_its_slots<K, V, G>(&self, slots: &[Slot<K, V, (), G>]) -> bool {
            slots.iter().enumerate().all(|(number, slot)| {
                slot.entry.is_none()
                    || (0..self.len as usize).any(|at| self.link(at) == super::link_to(number))
            })
        }
    }

    /// No index ([`super::Linear`]): a lookup compares the key with each key
    /// the map holds, in the map's order, so it makes at most as many
    /// comparisons as the map's bound whatever keys a peer chose. It hashes
    /// nothing, reads no seed and holds nothing.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Scan;

    impl KeyIndex<()> for Scan {
        const VACANT: Self = Scan;
        type Place = ();

        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract; `Scan` holds nothing.
            unsafe { dst.write(Scan) }
        }

        fn find<K: MapKey, V, G, Q: MapKey + ?Sized>(
            &self,
            _seed: &MapSeed,
            slots: &[Slot<K, V, (), G>],
            head: u32,
            key: &Q,
        ) -> Lookup<(), ()> {
            let mut at = head;
            while at != NIL {
                crate::steps::add(1);
                let slot = &slots[slot_number(at)];
                if slot
                    .entry
                    .as_ref()
                    .is_some_and(|(held, _)| same_key(held, key))
                {
                    return Lookup::Found {
                        slot: at,
                        place: (),
                    };
                }
                at = slot.next;
            }
            Lookup::Absent {
                stamp: (),
                vacant: None,
            }
        }

        fn enter<K, V, G>(
            &mut self,
            _slots: &mut [Slot<K, V, (), G>],
            _head: u32,
            _at: u32,
            _limit: usize,
            _vacant: Option<usize>,
        ) {
        }

        fn leave<K, V, G>(&mut self, _slots: &mut [Slot<K, V, (), G>], _place: ()) {}

        fn let_go<K, V, G>(&mut self, _slots: &[Slot<K, V, (), G>]) {}

        fn empty(&mut self) {}

        fn restamp<K: MapKey, V, G>(
            &mut self,
            _seed: &MapSeed,
            _slots: &mut [Slot<K, V, (), G>],
            _head: u32,
        ) {
        }

        #[cfg(test)]
        fn occupied(&self) -> Option<usize> {
            None
        }

        #[cfg(test)]
        fn names_its_slots<K, V, G>(&self, _slots: &[Slot<K, V, (), G>]) -> bool {
            true
        }
    }

    /// The slots of a map of [`super::Inline`] or [`super::Linear`] storage:
    /// the crate's one inline storage, the count and `N` slots reserved in the
    /// map, which a map written where it lives writes empty through its own
    /// address as a list's is (`ElementStore::write_empty`), its `N` slots
    /// left unwritten.
    impl<K, V, H: Copy, G: Copy, const N: usize> SlotStore<K, V, H, G>
        for InlineElements<Slot<K, V, H, G>, N>
    {
        const VACANT: Self = InlineElements::VACANT;

        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract.
            unsafe { <Self as ElementStore<Slot<K, V, H, G>>>::write_empty(dst) }
        }

        fn taken(&self) -> &[Slot<K, V, H, G>] {
            self.held()
        }

        fn taken_mut(&mut self) -> &mut [Slot<K, V, H, G>] {
            self.held_mut()
        }

        fn take_slot(&mut self, slot: Slot<K, V, H, G>) -> bool {
            self.push_within(slot, N).is_ok()
        }

        fn room(&self, _bound: usize) -> usize {
            N
        }

        fn give_back(&mut self) {
            self.clear_all();
        }
    }

    /// Two rows of `N`, twice the bound, so a full map leaves the index half
    /// empty; held whole from the start.
    impl<const N: usize> CellStore for [[u32; N]; 2] {
        const VACANT: Self = [[EMPTY; N]; 2];

        /// Every cell written zero, which is `EMPTY`, in one write of the
        /// index's bytes where it lives.
        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract; every byte pattern is a `u32`, and
            // a cell of zero bytes is `EMPTY` (asserted where the module
            // begins).
            unsafe { core::ptr::write_bytes(dst, 0, 1) }
        }

        fn cell_count(&self) -> usize {
            2 * N
        }

        fn cell(&self, at: usize) -> u32 {
            self[at / N][at % N]
        }

        fn set_cell(&mut self, at: usize, value: u32) {
            self[at / N][at % N] = value;
        }

        fn reset(&mut self, _len: usize) {
            *self = Self::VACANT;
        }
    }

    #[cfg(feature = "alloc")]
    impl<K, V, H: Copy, G: Copy> SlotStore<K, V, H, G> for alloc::vec::Vec<Slot<K, V, H, G>> {
        const VACANT: Self = alloc::vec::Vec::new();

        /// Three words, which hold no slot: written whole.
        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract.
            unsafe { dst.write(Self::VACANT) }
        }

        fn taken(&self) -> &[Slot<K, V, H, G>] {
            self.as_slice()
        }

        fn taken_mut(&mut self) -> &mut [Slot<K, V, H, G>] {
            self.as_mut_slice()
        }

        fn take_slot(&mut self, slot: Slot<K, V, H, G>) -> bool {
            self.push(slot);
            true
        }

        fn room(&self, bound: usize) -> usize {
            bound
        }

        fn give_back(&mut self) {
            self.clear();
        }
    }

    /// Allotted whole by the map's first put, twice the bound, and never
    /// grown after.
    #[cfg(feature = "alloc")]
    impl CellStore for alloc::vec::Vec<u32> {
        const VACANT: Self = alloc::vec::Vec::new();

        /// Three words, which hold no cell: written whole.
        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract.
            unsafe { dst.write(Self::VACANT) }
        }

        fn cell_count(&self) -> usize {
            self.len()
        }

        fn cell(&self, at: usize) -> u32 {
            self[at]
        }

        fn set_cell(&mut self, at: usize, value: u32) {
            self[at] = value;
        }

        /// The cells kept and emptied where they are `len` long already, and
        /// otherwise allotted again, `len` of them, by one zeroed allocation
        /// (`EMPTY` is zero).
        fn reset(&mut self, len: usize) {
            if self.len() == len {
                self.fill(EMPTY);
            } else {
                *self = alloc::vec![EMPTY; len];
            }
        }
    }

    /// A run of `T`s a host lent for `'a` (docs/adr/0154, D1), held by its
    /// start and its length: the borrow a map was built over, its lifetime kept
    /// by the marker so the run outlives the region, and its elements' type in
    /// no lifetime bound, since a storage names its slots for keys and values of
    /// any type (`MapStorage::Slots`) and could not state that they
    /// outlive `'a`, which the borrow the region was made from already proved.
    /// The start is a raw pointer, so the region is invariant in `T` as the
    /// borrow is.
    pub struct Region<'a, T> {
        base: *mut T,
        len: usize,
        lent: PhantomData<&'a mut ()>,
    }

    impl<'a, T> Region<'a, T> {
        /// The empty run, at an address no element is read at.
        const VACANT: Self = Self {
            base: NonNull::dangling().as_ptr(),
            len: 0,
            lent: PhantomData,
        };

        /// The run `lent`, each of its elements read as the `T` it is laid
        /// out as.
        fn over<U: LaidOutAs<T>>(lent: &'a mut [U]) -> Self {
            Self {
                base: lent.as_mut_ptr().cast::<T>(),
                len: lent.len(),
                lent: PhantomData,
            }
        }

        /// How many elements the run holds.
        pub(super) fn length(&self) -> usize {
            self.len
        }

        /// Where the run starts, which a test holds to the address the host
        /// lent.
        #[cfg(test)]
        pub(super) fn start(&self) -> *const T {
            self.base
        }

        /// The run, to read.
        pub(super) fn whole(&self) -> &[T] {
            // SAFETY: `base` and `len` are those of the `&'a mut [U]` the
            // region was made from (`Self::over`), `U` laid out as `T`
            // (`LaidOutAs`), or the empty run at a dangling, aligned address
            // (`Self::VACANT`): `len` initialised `T`s, aligned, in one
            // allocation. The region took that borrow by value and holds it for
            // `'a`, which it cannot outlive (`lent`), so nothing else reaches
            // the run while it lives, and this view lasts no longer than the
            // borrow of `self`.
            unsafe { core::slice::from_raw_parts(self.base, self.len) }
        }

        /// The run, to write.
        pub(super) fn whole_mut(&mut self) -> &mut [T] {
            // SAFETY: as `Self::whole`; the region holds the borrow it was
            // made from exclusively, and `&mut self` makes this view the only
            // one while it lasts.
            unsafe { core::slice::from_raw_parts_mut(self.base, self.len) }
        }
    }

    // SAFETY: a region is the `&'a mut [T]` it was made from, held by its
    // parts, which is `Send` where `T` is: moving the region moves that
    // exclusive borrow, as moving the reference does.
    unsafe impl<T: Send> Send for Region<'_, T> {}

    // SAFETY: a `&Region` gives out only `&[T]` (`Region::whole`), so sharing
    // it shares the elements as sharing `&mut [T]` does, which is `Sync` where
    // `T` is.
    unsafe impl<T: Sync> Sync for Region<'_, T> {}

    /// A type a host's run holds that is laid out as `T`, so the run is read as
    /// a run of `T` (`Region::over`).
    ///
    /// # Safety
    ///
    /// `Self` is `#[repr(transparent)]` over `T`.
    pub unsafe trait LaidOutAs<T> {}

    // SAFETY: `LentSlot<K, V>` is `#[repr(transparent)]` over `Slot<K, V, (), u64>`.
    unsafe impl<K, V> LaidOutAs<Slot<K, V, (), u64>> for super::LentSlot<K, V> {}

    // SAFETY: `LentIndexedSlot<K, V>` is `#[repr(transparent)]` over
    // `Slot<K, V, KeyStamp, u64>`.
    unsafe impl<K, V> LaidOutAs<Slot<K, V, KeyStamp, u64>> for super::LentIndexedSlot<K, V> {}

    // SAFETY: `LentCell` is `#[repr(transparent)]` over `u32`.
    unsafe impl LaidOutAs<u32> for super::LentCell {}

    /// The slots of a map in lent storage ([`super::Lent`],
    /// [`super::LentIndexed`]): the run its host lent, of which the first
    /// `taken` are the slots the map has taken, never more than the run holds.
    pub struct LentSlots<'a, K, V, H, G> {
        pub(super) region: Region<'a, Slot<K, V, H, G>>,
        pub(super) taken: usize,
    }

    impl<'a, K, V, H, G> LentSlots<'a, K, V, H, G> {
        /// The run `lent`, no slot of it taken: whatever an earlier map left
        /// in it is overwritten as the map takes each slot.
        pub(super) fn over<U: LaidOutAs<Slot<K, V, H, G>>>(lent: &'a mut [U]) -> Self {
            Self {
                region: Region::over(lent),
                taken: 0,
            }
        }
    }

    impl<K, V, H: Copy, G: Copy> SlotStore<K, V, H, G> for LentSlots<'_, K, V, H, G> {
        const VACANT: Self = Self {
            region: Region::VACANT,
            taken: 0,
        };

        /// The run's start and length, and the count: written whole.
        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract.
            unsafe { dst.write(Self::VACANT) }
        }

        fn taken(&self) -> &[Slot<K, V, H, G>] {
            &self.region.whole()[..self.taken]
        }

        fn taken_mut(&mut self) -> &mut [Slot<K, V, H, G>] {
            let taken = self.taken;
            &mut self.region.whole_mut()[..taken]
        }

        fn take_slot(&mut self, slot: Slot<K, V, H, G>) -> bool {
            let at = self.taken;
            match self.region.whole_mut().get_mut(at) {
                Some(place) => {
                    *place = slot;
                    self.taken = at + 1;
                    true
                }
                None => false,
            }
        }

        fn room(&self, _bound: usize) -> usize {
            self.region.length()
        }

        /// Every slot taken dropped of its entry, the run kept whole.
        fn give_back(&mut self) {
            let taken = self.taken;
            for slot in &mut self.region.whole_mut()[..taken] {
                slot.entry = None;
            }
            self.taken = 0;
        }
    }

    /// A map dropped drops the entries it left in its host's run; the slots
    /// stay, holding none, the host's to lend again.
    impl<K, V, H, G> Drop for LentSlots<'_, K, V, H, G> {
        fn drop(&mut self) {
            let taken = self.taken;
            for slot in &mut self.region.whole_mut()[..taken] {
                slot.entry = None;
            }
        }
    }

    /// The cells of a map's index in [`super::LentIndexed`] storage: the run
    /// its host lent, twice as many cells as the slots, never grown, since the
    /// map takes no more entries than the run of slots holds.
    pub struct LentCells<'a>(pub(super) Region<'a, u32>);

    impl<'a> LentCells<'a> {
        /// The run `lent`, read as it holds: a map built over it empties it.
        pub(super) fn over(lent: &'a mut [super::LentCell]) -> Self {
            Self(Region::over(lent))
        }
    }

    impl CellStore for LentCells<'_> {
        const VACANT: Self = Self(Region::VACANT);

        /// The run's start and length: written whole.
        unsafe fn write_vacant(dst: *mut Self) {
            // SAFETY: the caller's contract.
            unsafe { dst.write(Self::VACANT) }
        }

        fn cell_count(&self) -> usize {
            self.0.length()
        }

        fn cell(&self, at: usize) -> u32 {
            self.0.whole()[at]
        }

        fn set_cell(&mut self, at: usize, value: u32) {
            self.0.whole_mut()[at] = value;
        }

        /// Every cell `EMPTY`. The run keeps its length: an index is only ever
        /// asked for the length it holds, twice the slots lent, which is twice
        /// the map's limit.
        fn reset(&mut self, len: usize) {
            debug_assert_eq!(len, self.0.length(), "a lent index is never resized");
            self.0.whole_mut().fill(EMPTY);
        }
    }

    impl PartialEq for LentCells<'_> {
        fn eq(&self, other: &Self) -> bool {
            self.0.whole() == other.0.whole()
        }
    }
}

/// What [`BoundedMap::put`] did (docs/adr/0108, D4), which a statechart's
/// `<sce:put outcome>` writes as the variant of the same name of the standard
/// `put_outcome` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    /// The key was absent, and its entry now stands in the map's order: the
    /// last, or at its place in the order the map's type names
    /// (docs/adr/0207, D4).
    Inserted,
    /// The key was present, and its value is replaced where it stands.
    Replaced,
    /// The key was absent and the map holds its limit, its bound or the slots
    /// its host lent it (docs/adr/0154, D1): the map is as it was.
    Full,
}

/// What [`BoundedMap::remove`] did (docs/adr/0108, D4), which a statechart's
/// `<sce:remove outcome>` writes as the variant of the same name of the
/// standard `remove_outcome` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveOutcome {
    /// The key was present, and its entry is gone; the others keep their order.
    Removed,
    /// The key was absent: the map is as it was.
    Absent,
}

/// The slot an entry of a map in [`Lent`] or [`LentIndexed`] storage is held
/// in (docs/adr/0154, D2): SCE's one generational index, [`SlotIndex`], its
/// number (`slot`) from 0 and below the map's limit ([`BoundedMap::limit`]),
/// and the generation of the slot, which moves each time the slot is freed. An
/// entry keeps its slot from the put that inserts it to the remove that takes
/// it out (no operation of the map moves an entry, docs/adr/0108, D8), so a
/// host may index a table of its own by the number; the generation tells a
/// number kept for an entry that was removed from the entry that took the slot
/// after it, which [`BoundedMap::at_slot`] does not answer for it. The name a
/// pool's slot, a link and a door's handle cross an interface by is the same
/// type (docs/adr/0111, D4, as amended 2026-12-05).
///
/// A number names a slot of the map that answered it. A copy of the map
/// ([`BoundedMap::to_owned_storage`]) holds each entry at the same number, in
/// storage that keeps no generation and names no slot; a map built again from
/// a saved form holds them at slots of its own. A generation is 64 bits, and a
/// slot whose generation would reach [`SlotIndex::RETIRED`] is retired, never
/// taken again and counted as taken toward the map's limit, so no slot is named
/// twice by one generation (docs/adr/0154, D2 as amended on acceptance).
pub type MapSlot = SlotIndex;

/// A position in a map's order, which a walk of the map steps through
/// ([`BoundedMap::first`], [`BoundedMap::next_after`]) and reads the entry at
/// ([`BoundedMap::key_at`], [`BoundedMap::value_at`]) without holding a borrow
/// of the map between two reads. It stays where it is while the map is not
/// written; a generated machine walks a copy of a map its loop writes
/// (docs/adr/0108, D6 item 3).
///
/// `G` is the generation its map's slots keep (`MapStorage::Generation`):
/// `()` in every storage but the two a host lends, so a position is one
/// `u32`, and `u64` in those, where a position read before its slot was
/// freed and taken again names no entry and answers its [`MapSlot`]
/// (docs/adr/0154, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapCursor<G = ()> {
    /// The link to the slot of the entry (`link_to`), never `NIL`.
    link: u32,
    /// The generation of that slot when the position was read.
    generation: G,
}

impl<G> MapCursor<G> {
    /// The number of the slot the entry at this position is held in, from 0
    /// and below the map's bound: a position kept as one number, which
    /// [`BoundedMap::position_of_slot`] reads back while the map is not
    /// written. What a caller that ranks a map's entries keeps of each
    /// (docs/adr/0165, D5), in place of a copy of its key.
    pub fn slot_number(self) -> u32 {
        self.link - 1
    }
}

impl MapCursor<u64> {
    /// The slot of the entry at this position (docs/adr/0154, D2).
    pub fn slot(self) -> MapSlot {
        SlotIndex::new(self.link - 1, self.generation)
    }
}

/// What a search of a map for a key found ([`BoundedMap::find`],
/// docs/adr/0161, D2): the position of the key's entry, or the key absent with
/// the stamp an insert of it keeps. It holds no borrow of the map, so the code
/// between a search and what is done through it may read the map; what it
/// names stays true while nothing removes from the map, clears it or puts
/// another key into it, which the generator that keeps one proves
/// (docs/adr/0161, D1).
///
/// `G` is the generation the map's slots keep and `H` the stamp each slot
/// keeps of its key (`MapStorage::Generation`, `MapStorage::Stamp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapFound<G, H>(Found<G, H>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found<G, H> {
    /// The key's entry is at this position.
    At(MapCursor<G>),
    /// The key is absent; an insert of it keeps this stamp, and takes the
    /// empty cell of the index the search stopped at, where it has one.
    Vacant(H, Option<usize>),
}

impl<G: Copy, H> MapFound<G, H> {
    /// Whether the search found the key held.
    pub fn is_found(&self) -> bool {
        matches!(self.0, Found::At(_))
    }

    /// The position of the key's entry, or `None` where it is absent.
    pub fn position(&self) -> Option<MapCursor<G>> {
        match self.0 {
            Found::At(at) => Some(at),
            Found::Vacant(..) => None,
        }
    }
}

/// The order a map walks its entries in (docs/adr/0207, D1), a parameter of
/// the map's type: [`PutOrder`], the order each key was first put
/// (docs/adr/0108, D2), which a map's type names where it names none, or a
/// type that states a comparison of two keys. A generated machine declares
/// one for each comparison its maps' types name, whose [`Self::before`] calls
/// the algorithm the document imports.
///
/// A comparison is a strict total order whose ties are the key's equality
/// (D3), which the build proves of the algorithm. The map relies on it for
/// the order of its walk and for nothing else (D5): a put of an absent key
/// calls it to find the key's place, once for each halving of the entries
/// held, and no lookup, replace, remove, walk or copy calls it. One that
/// breaks the laws can misplace an entry in the walk; it can neither lose an
/// entry, nor hold a key twice, nor pass the bound.
pub trait MapOrder<K: ?Sized> {
    /// Whether a put of an absent key is placed by [`Self::before`]: `false`
    /// for [`PutOrder`] alone, which places every key last and keeps no
    /// positions.
    #[doc(hidden)]
    const PLACES: bool = true;

    /// Whether `a` is walked before `b`.
    fn before(a: &K, b: &K) -> bool;
}

/// The order each key was first put in (docs/adr/0108, D2): the order of a
/// map whose type names none, kept in the links between its slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PutOrder;

impl<K: ?Sized> MapOrder<K> for PutOrder {
    const PLACES: bool = false;

    /// No key is before another: each is walked after every key put before
    /// it.
    fn before(_a: &K, _b: &K) -> bool {
        false
    }
}

/// A map of at most `N` entries, each a key of `K` and a value of `V`, no two
/// keys alike, in the order each key was first put (docs/adr/0108) or, where
/// its type names one, in the order `O` of a comparison of its keys
/// ([`MapOrder`], docs/adr/0207): the value of a `map<K, V>[N]` and of a
/// `map<K, V, order:<alias>>[N]`, its slots and its index kept in the storage
/// `S` ([`Inline`], `Heap`, [`Linear`], `Rows`, [`Lent`] or [`LentIndexed`]),
/// which the type always names (docs/adr/0086, section 16.3). See the
/// [module](self) for how it holds them.
pub struct BoundedMap<K, V, const N: usize, S: MapStorage, O = PutOrder> {
    seed: MapSeed,
    slots: S::Slots<K, V, N>,
    /// How the map finds the slot of a key: an index of twice the bound at
    /// most, so a full map leaves it half empty, or nothing in [`Linear`]
    /// storage.
    index: S::Cells<N>,
    head: u32,
    tail: u32,
    free: u32,
    live: u32,
    /// What the storage records of the changes made to the map: nothing but in
    /// `Rows` storage.
    record: S::Record<K>,
    /// The order the map is walked in, which its type names and no value of
    /// it holds.
    order: PhantomData<fn() -> O>,
}

impl<K, V, const N: usize, S: MapStorage, O> BoundedMap<K, V, N, S, O> {
    /// The bound the type declares.
    pub const CAPACITY: usize = N;

    /// A bound the link to each slot holds as a `u32` ([`link_to`]), with
    /// [`NIL`] apart and the largest value left unused, the bound C11's map
    /// holds too: named where a map is built, so a bound past it does not
    /// compile.
    const NUMBERED: () = assert!(N < (u32::MAX - 1) as usize, "a map's bound is a uint32");

    /// The empty map, its keys hashed under `seed`.
    ///
    /// A `const fn` for every storage, so a `static` can hold a map. Built
    /// with `MapSeed::from_halves(0, 0)` in [`Inline`] storage, the map is all
    /// zero bytes, its inline slots uninitialised, and the `static` is placed
    /// in `.bss`, not `.data` (see the [module](self)). Its keys then hash
    /// under a key anyone knows until [`Self::reseed`] gives it a drawn one, and
    /// a peer that chooses them can make each lookup a scan of the `N` entries,
    /// no worse, the map being bounded (docs/adr/0108, D8). In `Heap` storage
    /// the empty map is not all zero: its `Vec`s hold a dangling pointer, which
    /// is not zero. In [`Linear`] storage no lookup reads the seed: the map
    /// keeps it only to hand on ([`Self::derived_seed`]). In [`Lent`] and
    /// [`LentIndexed`] storage the map built so is lent no slot, its limit 0;
    /// such a map is built over the run its host lends by `over`.
    pub const fn with_seed(seed: MapSeed) -> Self {
        let () = Self::NUMBERED;
        Self {
            seed,
            slots: <S::Slots<K, V, N> as SlotStore<K, V, S::Stamp, S::Generation>>::VACANT,
            index: <S::Cells<N> as KeyIndex<S::Stamp>>::VACANT,
            head: NIL,
            tail: NIL,
            free: NIL,
            live: 0,
            record: <S::Record<K> as Record<K>>::NONE,
            order: PhantomData,
        }
    }

    /// [`Self::with_seed`] written at `dst`, each field through its own
    /// address, so no value of the map is held anywhere else, in a debug build
    /// as in an optimized one: what a machine writes a map variable with where
    /// the machine lives (docs/adr/0175, D2). In [`Inline`] storage the map
    /// holds its bound in itself, and a map built by value and moved is a copy of
    /// that bound on the stack; written here, its slots are left unwritten and
    /// its index is written empty where it stands.
    ///
    /// # Safety
    ///
    /// `dst` is valid for writes of the map and aligned for it, the address of
    /// a place being built taken with [`core::ptr::addr_of_mut!`]; what it held
    /// is overwritten without being dropped.
    pub unsafe fn write_with_seed(dst: *mut Self, seed: MapSeed) {
        let () = Self::NUMBERED;
        // SAFETY: the caller's contract, for each field of the map in turn,
        // written through its own address.
        unsafe {
            core::ptr::addr_of_mut!((*dst).seed).write(seed);
            <S::Slots<K, V, N> as SlotStore<K, V, S::Stamp, S::Generation>>::write_vacant(
                core::ptr::addr_of_mut!((*dst).slots),
            );
            <S::Cells<N> as KeyIndex<S::Stamp>>::write_vacant(core::ptr::addr_of_mut!(
                (*dst).index
            ));
            core::ptr::addr_of_mut!((*dst).head).write(NIL);
            core::ptr::addr_of_mut!((*dst).tail).write(NIL);
            core::ptr::addr_of_mut!((*dst).free).write(NIL);
            core::ptr::addr_of_mut!((*dst).live).write(0);
            core::ptr::addr_of_mut!((*dst).record).write(<S::Record<K> as Record<K>>::NONE);
            core::ptr::addr_of_mut!((*dst).order).write(PhantomData);
        }
    }

    /// The empty map of the seed this one was built with: what a variable is
    /// declared with again before its machine starts.
    pub fn empty_like(&self) -> Self {
        Self::with_seed(self.seed)
    }

    /// The seed numbered `ordinal` drawn from the one this map was built with
    /// ([`MapSeed::derive`]): what a map an algorithm builds for itself is
    /// keyed by, from the map its caller lent it (docs/adr/0108, D8). The
    /// seed itself is not handed out.
    pub fn derived_seed(&self, ordinal: u32) -> MapSeed {
        self.seed.derive(ordinal)
    }

    /// The seed of each map or set this map holds as a value (docs/adr/0108,
    /// D12 item 7): drawn from this map's own under [`INNER_SEED_ORDINAL`],
    /// one ordinal at every depth, each depth's seed drawn from the one above
    /// it, as the C11 lane draws it (`sce_map_seed_of_inner`). What an empty
    /// value put at a key is built under ([`FromSeed`]).
    pub fn inner_seed(&self) -> MapSeed {
        self.seed.derive(INNER_SEED_ORDINAL)
    }

    /// How many entries the map holds.
    pub fn len(&self) -> usize {
        self.live as usize
    }

    /// Whether the map holds no entry.
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// How many entries the map may hold (docs/adr/0154, D1): the bound `N`,
    /// or, in [`Lent`] and [`LentIndexed`] storage, the slots its host lent
    /// it, at most `N`. A put of an absent key into a map that holds its limit
    /// answers [`PutOutcome::Full`].
    pub fn limit(&self) -> usize {
        self.slots.room(N)
    }

    /// Empty the map, which then takes up to its limit of entries again. Its
    /// storage is kept for the entries it takes next. In a storage whose slots
    /// keep a generation ([`Lent`], [`LentIndexed`]) every slot it took is
    /// freed, so a [`MapSlot`] read for an entry it held names no entry
    /// (docs/adr/0154, D2), and the puts after it take the slots from the
    /// first, but a slot retired, which no put takes again; in every other its
    /// slots are given back.
    ///
    /// A clear costs the slots the map took, at most its limit: the cell of
    /// each entry is emptied as its slot is let go, and no other cell of the
    /// index is read (docs/adr/0108, D8 as amended 2026-12-09).
    pub fn clear(&mut self) {
        crate::steps::add(self.slots.taken().len() as u64);
        self.index.let_go(self.slots.taken());
        if <S::Record<K> as Record<K>>::KEPT {
            for (number, slot) in self.slots.taken_mut().iter_mut().enumerate() {
                self.record.let_go(number, &mut slot.entry);
            }
            self.record.given_back();
        }
        let mut free = NIL;
        if <S::Generation as storage::Generation>::KEPT {
            for (number, slot) in self.slots.taken_mut().iter_mut().enumerate().rev() {
                if slot.entry.take().is_some() {
                    slot.generation = slot.generation.moved();
                }
                slot.prev = NIL;
                if slot.generation.retired() {
                    slot.next = NIL;
                } else {
                    slot.next = free;
                    free = link_to(number);
                }
            }
        } else {
            self.slots.give_back();
        }
        self.head = NIL;
        self.tail = NIL;
        self.free = free;
        self.live = 0;
    }

    /// The entries, in the map's order.
    pub fn iter(&self) -> Iter<'_, K, V, N, S, O> {
        Iter {
            map: self,
            at: self.head,
            left: self.len(),
        }
    }

    /// The position of the first entry, or `None` for an empty map.
    pub fn first(&self) -> Option<MapCursor<S::Generation>> {
        (self.head != NIL).then(|| self.cursor(self.head))
    }

    /// The position of the entry after `at`, or `None` after the last.
    pub fn next_after(&self, at: MapCursor<S::Generation>) -> Option<MapCursor<S::Generation>> {
        let next = self.slots.taken().get(slot_number(at.link))?.next;
        (next != NIL).then(|| self.cursor(next))
    }

    /// A copy of the map in the storage that holds its own slots
    /// ([`MapStorage::Owned`], docs/adr/0154, D3): each entry in the slot of
    /// the same number, in the same order, under the same seed, so the copy
    /// answers every operation as the map does. What a map whose host lent its
    /// slots is copied by, the run being lent to one map, its slots' generations
    /// left behind, since the copy names no slot; what a walk of a generated
    /// algorithm copies its map by, whatever storage the map is in. For a map
    /// that holds its own slots it is its [`Clone`], the slots and the index
    /// copied as they stand.
    pub fn to_owned_storage(&self) -> BoundedMap<K, V, N, S::Owned, O>
    where
        K: Clone,
        V: Clone,
    {
        let (slots, index) = S::owned_parts(&self.slots, &self.index, self.head, self.len());
        BoundedMap {
            seed: self.seed,
            slots,
            index,
            head: self.head,
            tail: self.tail,
            free: self.free,
            live: self.live,
            record: <<S::Owned as MapStorage>::Record<K> as Record<K>>::NONE,
            order: PhantomData,
        }
    }

    /// The key of the entry at `at`.
    ///
    /// # Panics
    ///
    /// When no entry is at `at`: the map was written since the position was
    /// read, which a walk of a map it writes does on a copy instead.
    pub fn key_at(&self, at: MapCursor<S::Generation>) -> &K {
        &self.entry_at(at).0
    }

    /// The value of the entry at `at`.
    ///
    /// # Panics
    ///
    /// As [`Self::key_at`].
    pub fn value_at(&self, at: MapCursor<S::Generation>) -> &V {
        &self.entry_at(at).1
    }

    /// The position of the entry held in the slot numbered `number`
    /// ([`MapCursor::slot_number`]), or `None` where that slot holds no
    /// entry or the number names no slot the map took.
    pub fn position_of_slot(&self, number: u32) -> Option<MapCursor<S::Generation>> {
        let slot = self.slots.taken().get(number as usize)?;
        slot.entry.as_ref()?;
        Some(MapCursor {
            link: link_to(number as usize),
            generation: slot.generation,
        })
    }

    fn entry_at(&self, at: MapCursor<S::Generation>) -> &(K, V) {
        match self
            .slots
            .taken()
            .get(slot_number(at.link))
            .filter(|slot| slot.generation == at.generation)
            .and_then(|slot| slot.entry.as_ref())
        {
            Some(entry) => entry,
            None => panic!("a map position names no entry: the map was written during its walk"),
        }
    }

    /// The slot `at` links to, which is not [`NIL`].
    fn slot(&self, at: u32) -> &Slot<K, V, S::Stamp, S::Generation> {
        &self.slots.taken()[slot_number(at)]
    }

    /// The position of the entry in the slot `at` links to.
    fn cursor(&self, at: u32) -> MapCursor<S::Generation> {
        MapCursor {
            link: at,
            generation: self.slot(at).generation,
        }
    }

    /// The slot `at` links to, to write.
    fn slot_mut(&mut self, at: u32) -> &mut Slot<K, V, S::Stamp, S::Generation> {
        &mut self.slots.taken_mut()[slot_number(at)]
    }

    /// Take a slot for an entry, from the free list or past the slots taken so
    /// far, and give the link to it, which the map then links into its order
    /// ([`Self::link_last`], [`Self::link_at`]). `None` when no slot is left,
    /// which a map that holds fewer than its limit has but where a slot was
    /// retired (docs/adr/0154, D2). A freed slot keeps its generation, and
    /// its `prev`, which in a map whose type names its order is a position
    /// of that order and no link of the slot's own.
    fn take(&mut self, key: K, value: V, stamp: S::Stamp) -> Option<u32> {
        if self.free != NIL {
            let at = self.free;
            let slot = self.slot_mut(at);
            let free = slot.next;
            slot.entry = Some((key, value));
            slot.stamp = stamp;
            slot.next = NIL;
            self.free = free;
            return Some(at);
        }
        let at = self.slots.taken().len();
        let slot = Slot {
            entry: Some((key, value)),
            stamp,
            prev: NIL,
            next: NIL,
            generation: <S::Generation as storage::Generation>::FIRST,
        };
        if at >= N || !self.slots.take_slot(slot) {
            return None;
        }
        Some(link_to(at))
    }

    /// Link the slot `at`, just taken, last in the order of the puts.
    fn link_last(&mut self, at: u32) {
        let tail = self.tail;
        self.slot_mut(at).prev = tail;
        if tail == NIL {
            self.head = at;
        } else {
            self.slot_mut(tail).next = at;
        }
        self.tail = at;
    }

    /// Link the slot `at`, just taken, at the position `place` of the order
    /// of a map whose type names its order, which holds `live` entries before
    /// it (docs/adr/0207, D5): the positions from `place` on move up by one,
    /// the position takes the slot, and the slot is linked between the
    /// entries that now stand before and after it. `place` is at most
    /// `live`, and the map has taken more slots than `live`, the one at `at`
    /// among them.
    fn link_at(&mut self, at: u32, place: usize, live: usize) {
        debug_assert!(
            place <= live,
            "a place is a position of the order or its end"
        );
        let slots = self.slots.taken_mut();
        let before = if place == 0 {
            NIL
        } else {
            slots[place - 1].prev
        };
        let after = if place >= live {
            NIL
        } else {
            slots[place].prev
        };
        crate::steps::add(live.saturating_sub(place) as u64);
        let mut position = live;
        while position > place {
            slots[position].prev = slots[position - 1].prev;
            position -= 1;
        }
        slots[place].prev = at;
        slots[slot_number(at)].next = after;
        if before == NIL {
            self.head = at;
        } else {
            slots[slot_number(before)].next = at;
        }
        if after == NIL {
            self.tail = at;
        }
    }

    /// Take the slot `at` out of the order of the puts, its neighbours
    /// becoming each other's.
    fn unlink(&mut self, at: u32) {
        let (prev, next) = (self.slot(at).prev, self.slot(at).next);
        if prev == NIL {
            self.head = next;
        } else {
            self.slot_mut(prev).next = next;
        }
        if next == NIL {
            self.tail = prev;
        } else {
            self.slot_mut(next).prev = prev;
        }
        self.slot_mut(at).prev = NIL;
    }

    /// Take the slot `at` out of the order of a map whose type names its
    /// order (docs/adr/0207, D5): its position is found by a scan of the
    /// positions for its link, which compares integers and calls no
    /// comparison, the positions after it move down by one, and the entries
    /// that stood before and after it are linked to each other.
    fn unplace(&mut self, at: u32) {
        let live = self.len();
        // The positions scanned to the slot's and those moved after it: every
        // position of the order, once.
        crate::steps::add(live as u64);
        let after = self.slot(at).next;
        let slots = self.slots.taken_mut();
        let mut place = 0;
        while place < live && slots[place].prev != at {
            place += 1;
        }
        // Every entry the map holds stands at one position, which the put
        // that inserted it gave it.
        debug_assert!(place < live, "a live slot stands at a position");
        if place >= live {
            return;
        }
        let before = if place == 0 {
            NIL
        } else {
            slots[place - 1].prev
        };
        let mut position = place;
        while position + 1 < live {
            slots[position].prev = slots[position + 1].prev;
            position += 1;
        }
        slots[live - 1].prev = NIL;
        if before == NIL {
            self.head = after;
        } else {
            slots[slot_number(before)].next = after;
        }
        if after == NIL {
            self.tail = before;
        }
    }

    /// Put the slot `at`, taken out of the map's order, on the free list, its
    /// entry dropped and its generation moved on (docs/adr/0154, D2); a slot
    /// whose generation reaches the retired one goes on no list, never taken
    /// again.
    fn free_slot(&mut self, at: u32) {
        let free = self.free;
        let number = slot_number(at);
        let slot = &mut self.slots.taken_mut()[number];
        self.record.let_go(number, &mut slot.entry);
        slot.generation = slot.generation.moved();
        if slot.generation.retired() {
            slot.next = NIL;
        } else {
            slot.next = free;
            self.free = at;
        }
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage, O> BoundedMap<K, V, N, S, O> {
    /// Whether `key` is a key of the map.
    pub fn contains_key<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.link_of(key).is_some()
    }

    /// The value at `key`, or `None` where it is absent.
    pub fn get<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<&V> {
        let at = self.link_of(key)?;
        self.slot(at).entry.as_ref().map(|(_, value)| value)
    }

    /// The value at `key`, lent to be changed where the map holds it, or
    /// `None` where it is absent: what a write into a value the map holds goes
    /// through (docs/adr/0108, D12 item 2). The key, its slot, its place in the
    /// map's order, the index and the free slots are all left as they are, so a
    /// value that is itself a map, a set or a list is written without being
    /// taken out and put back.
    pub fn get_mut<Q: MapKey + ?Sized>(&mut self, key: &Q) -> Option<&mut V> {
        let at = self.link_of(key)?;
        self.record.written(slot_number(at));
        self.slot_mut(at).entry.as_mut().map(|(_, value)| value)
    }

    /// Search the map for `key` once (docs/adr/0161, D2): the position of its
    /// entry, or its absence with the stamp an insert of it keeps, which
    /// [`Self::value_found`] and [`Self::put_found`] act through without
    /// searching again.
    pub fn find<Q: MapKey + ?Sized>(&self, key: &Q) -> MapFound<S::Generation, S::Stamp> {
        match self
            .index
            .find(&self.seed, self.slots.taken(), self.head, key)
        {
            Lookup::Found { slot, .. } => MapFound(Found::At(self.cursor(slot))),
            Lookup::Absent { stamp, vacant } => MapFound(Found::Vacant(stamp, vacant)),
        }
    }

    /// The value at the key `found` was searched for, or `None` where it was
    /// absent.
    ///
    /// # Panics
    ///
    /// Where the position `found` names holds no entry, as [`Self::value_at`].
    pub fn value_found(&self, found: &MapFound<S::Generation, S::Stamp>) -> Option<&V> {
        found.position().map(|at| self.value_at(at))
    }

    /// Key the map by `seed` from now on, its entries and their order as they
    /// were: each entry's hash is taken again under `seed` and the index is
    /// built again at its length; a map in [`Linear`]
    /// storage, which hashes no key, keeps the seed to hand on. What a map
    /// built in a const context under a known seed (`with_seed`) is given a
    /// drawn seed by, once the program has one (docs/adr/0108, D8).
    pub fn reseed(&mut self, seed: MapSeed) {
        self.seed = seed;
        self.index
            .restamp(&self.seed, self.slots.taken_mut(), self.head);
    }

    /// The link to the slot of `key`, or `None` where the map does not hold
    /// it.
    fn link_of<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<u32> {
        match self
            .index
            .find(&self.seed, self.slots.taken(), self.head, key)
        {
            Lookup::Found { slot, .. } => Some(slot),
            Lookup::Absent { .. } => None,
        }
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage, O: MapOrder<K>> BoundedMap<K, V, N, S, O> {
    /// Set the value at `key` to `value`: a key that is present keeps its place
    /// and takes the value, and one that is absent goes last, or at its place
    /// in the order the map's type names (docs/adr/0207, D4), while the map
    /// holds fewer entries than its limit ([`Self::limit`]). Into a full map
    /// an absent key is not put, and the map is as it was
    /// ([`PutOutcome::Full`]).
    pub fn put(&mut self, key: K, value: V) -> PutOutcome {
        self.put_link(key, value).0
    }

    /// [`Self::put`], answering beside its outcome the link to the slot the
    /// key's entry is held in after it, `None` with [`PutOutcome::Full`].
    fn put_link(&mut self, key: K, value: V) -> (PutOutcome, Option<u32>) {
        let (stamp, vacant) = match self
            .index
            .find(&self.seed, self.slots.taken(), self.head, &key)
        {
            Lookup::Found { slot, .. } => {
                self.replace(slot, value);
                return (PutOutcome::Replaced, Some(slot));
            }
            Lookup::Absent { stamp, vacant } => (stamp, vacant),
        };
        self.insert_absent(key, value, stamp, vacant)
    }

    /// [`Self::put`] of an entry that stands after every entry the map holds
    /// in its order, which a copy of a map of the same order takes each entry
    /// by, in the order it walks them (`widened_map`): an absent key goes
    /// last whatever the order, and no comparison is called (docs/adr/0207,
    /// D4).
    fn put_last(&mut self, key: K, value: V) -> PutOutcome {
        let (stamp, vacant) = match self
            .index
            .find(&self.seed, self.slots.taken(), self.head, &key)
        {
            Lookup::Found { slot, .. } => {
                self.replace(slot, value);
                return PutOutcome::Replaced;
            }
            Lookup::Absent { stamp, vacant } => (stamp, vacant),
        };
        let live = self.len();
        if live >= self.limit() {
            return PutOutcome::Full;
        }
        self.insert_at(key, value, stamp, live, vacant).0
    }

    /// [`Self::put_last`] of an entry the index is not told of, into a map
    /// whose index takes the whole order at once when every entry is in
    /// ([`Self::widened_map`]).
    fn put_unindexed(&mut self, key: K, value: V) -> PutOutcome {
        let Lookup::Absent { stamp, .. } =
            self.index
                .find(&self.seed, self.slots.taken(), self.head, &key)
        else {
            return PutOutcome::Replaced;
        };
        let live = self.len();
        if live >= self.limit() {
            return PutOutcome::Full;
        }
        let Some(at) = self.take(key, value, stamp) else {
            return PutOutcome::Full;
        };
        self.record.inserted(slot_number(at));
        if O::PLACES {
            self.link_at(at, live, live);
        } else {
            self.link_last(at);
        }
        self.live += 1;
        PutOutcome::Inserted
    }

    /// [`Self::put`] at the key `found` was searched for, with no search of
    /// its own (docs/adr/0161, D2): the value written where the entry stands
    /// ([`PutOutcome::Replaced`]), or the key inserted under the stamp the
    /// search kept ([`PutOutcome::Inserted`], or [`PutOutcome::Full`] at the
    /// limit, the map as it was). Afterwards `found` names the key's entry.
    ///
    /// `found` is the map's search for `key` with nothing between that removed
    /// from the map, cleared it or put another key into it, which a debug build
    /// asserts.
    pub fn put_found(
        &mut self,
        found: &mut MapFound<S::Generation, S::Stamp>,
        key: K,
        value: V,
    ) -> PutOutcome {
        match found.0 {
            Found::At(at) => {
                debug_assert!(
                    same_key(self.key_at(at), &key),
                    "a put through a search names the key it searched for"
                );
                self.replace(at.link, value);
                PutOutcome::Replaced
            }
            Found::Vacant(stamp, vacant) => {
                debug_assert!(
                    self.link_of(&key).is_none(),
                    "a put through a search that found the key absent finds it absent"
                );
                let (outcome, at) = self.insert_absent(key, value, stamp, vacant);
                if let Some(at) = at {
                    *found = MapFound(Found::At(self.cursor(at)));
                }
                outcome
            }
        }
    }

    /// Replace the value held in the slot `at` links to, where it stands.
    fn replace(&mut self, at: u32, value: V) {
        self.record.written(slot_number(at));
        if let Some(entry) = self.slot_mut(at).entry.as_mut() {
            entry.1 = value;
        }
    }

    /// Insert `key`, which the map does not hold, under `stamp`, its hash
    /// where the map keeps an index, while the map holds fewer entries than
    /// its limit, answering the link to its slot: last in the order of the
    /// puts, and in an order the map's type names at the place a binary
    /// search under its comparison finds ([`Self::place_of`], docs/adr/0207,
    /// D5). A full map calls no comparison. `vacant` is the empty cell of the
    /// index the search for the key stopped at, which the key takes.
    fn insert_absent(
        &mut self,
        key: K,
        value: V,
        stamp: S::Stamp,
        vacant: Option<usize>,
    ) -> (PutOutcome, Option<u32>) {
        let live = self.len();
        if live >= self.limit() {
            return (PutOutcome::Full, None);
        }
        let place = if O::PLACES { self.place_of(&key) } else { live };
        self.insert_at(key, value, stamp, place, vacant)
    }

    /// Insert `key`, which the map does not hold, under `stamp`, at the
    /// position `place` of its order, the map holding fewer entries than its
    /// limit; a map of the order of the puts links it last, and `place` is
    /// its count. The index takes it at `vacant`, the empty cell the search
    /// for the key stopped at, where there is one.
    fn insert_at(
        &mut self,
        key: K,
        value: V,
        stamp: S::Stamp,
        place: usize,
        vacant: Option<usize>,
    ) -> (PutOutcome, Option<u32>) {
        let live = self.len();
        let limit = self.limit();
        let Some(at) = self.take(key, value, stamp) else {
            return (PutOutcome::Full, None);
        };
        self.record.inserted(slot_number(at));
        if O::PLACES {
            self.link_at(at, place, live);
        } else {
            self.link_last(at);
        }
        self.index
            .enter(self.slots.taken_mut(), self.head, at, limit, vacant);
        self.live += 1;
        (PutOutcome::Inserted, Some(at))
    }

    /// The position `key`, which the map does not hold, takes in the order
    /// the map's type names (docs/adr/0207, D5): the first position whose key
    /// `key` is before, and the end where it is before none, found by
    /// halving the positions, one call of the comparison for each probe. The
    /// answer is a position of the order or its end whatever the comparison
    /// answers.
    fn place_of(&self, key: &K) -> usize {
        let slots = self.slots.taken();
        let (mut low, mut high) = (0, self.len());
        while low < high {
            crate::steps::add(1);
            let middle = low + (high - low) / 2;
            let before = slots[slot_number(slots[middle].prev)]
                .entry
                .as_ref()
                .is_some_and(|(held, _)| O::before(key, held));
            if before {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low
    }

    /// Take the entry at `key` out of the map, the others keeping their order
    /// and their slots; a key that is absent leaves the map as it was. No
    /// comparison is called (docs/adr/0207, D4).
    pub fn remove<Q: MapKey + ?Sized>(&mut self, key: &Q) -> RemoveOutcome {
        let Lookup::Found { slot, place } =
            self.index
                .find(&self.seed, self.slots.taken(), self.head, key)
        else {
            return RemoveOutcome::Absent;
        };
        self.take_out(slot, place);
        RemoveOutcome::Removed
    }

    /// Take the entry at `at` out of the map, the others keeping their order
    /// and their slots, as [`Self::remove`] of its key does; a position that
    /// names no entry, since the map was written after it was read, leaves the
    /// map as it was. What removes an entry a caller holds the position of,
    /// with no copy of its key (docs/adr/0165, D2: a prune).
    pub fn remove_at(&mut self, at: MapCursor<S::Generation>) -> RemoveOutcome {
        let Some((key, _)) = self
            .slots
            .taken()
            .get(slot_number(at.link))
            .filter(|slot| slot.generation == at.generation)
            .and_then(|slot| slot.entry.as_ref())
        else {
            return RemoveOutcome::Absent;
        };
        let Lookup::Found { slot, place } =
            self.index
                .find(&self.seed, self.slots.taken(), self.head, key)
        else {
            return RemoveOutcome::Absent;
        };
        self.take_out(slot, place);
        RemoveOutcome::Removed
    }

    /// Take the entry in the slot `slot` links to out of the map's order and
    /// its index, which found it at `place`.
    fn take_out(&mut self, slot: u32, place: <S::Cells<N> as storage::KeyIndex<S::Stamp>>::Place) {
        if O::PLACES {
            self.unplace(slot);
        } else {
            self.unlink(slot);
        }
        self.free_slot(slot);
        self.live -= 1;
        self.index.leave(self.slots.taken_mut(), place);
    }
}

/// The slots of a map in storage whose slots keep a generation, [`Lent`] and
/// [`LentIndexed`] (docs/adr/0154, D2): what a host reads of where each entry
/// is held. A storage that keeps none names no slot, and costs nothing for it.
impl<K, V, const N: usize, S: MapStorage<Generation = u64>, O> BoundedMap<K, V, N, S, O> {
    /// The entry held in `slot`, or `None` where the slot holds none, where
    /// it holds an entry put after the one `slot` was read for (its
    /// generation has moved since), or where the number names no slot the map
    /// took.
    pub fn at_slot(&self, slot: MapSlot) -> Option<(&K, &V)> {
        let held = self.slots.taken().get(slot.slot as usize)?;
        if held.generation != slot.generation {
            return None;
        }
        held.entry.as_ref().map(|(key, value)| (key, value))
    }

    /// The [`MapSlot`] of the slot `at` links to.
    fn map_slot(&self, at: u32) -> MapSlot {
        SlotIndex::new(at - 1, self.slot(at).generation)
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage<Generation = u64>, O> BoundedMap<K, V, N, S, O> {
    /// The slot of the entry at `key` (docs/adr/0154, D2), or `None` where
    /// the map does not hold it.
    pub fn slot_of<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<MapSlot> {
        self.link_of(key).map(|at| self.map_slot(at))
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage<Generation = u64>, O: MapOrder<K>>
    BoundedMap<K, V, N, S, O>
{
    /// [`Self::put`], answering beside its outcome the slot the key's entry is
    /// held in after it (docs/adr/0154, D2): the slot it was put in, or the
    /// one it stands in where its value was replaced; `None` with
    /// [`PutOutcome::Full`].
    pub fn put_slot(&mut self, key: K, value: V) -> (PutOutcome, Option<MapSlot>) {
        let (outcome, at) = self.put_link(key, value);
        (outcome, at.map(|at| self.map_slot(at)))
    }
}

impl<K: MapKey, V, const N: usize, S: MapStorage<Owned = S>, O: MapOrder<K>>
    BoundedMap<K, V, N, S, O>
{
    /// The entries of a map of at most `M` entries, in its order, each key and
    /// value made by `key` and `value` of the one it holds, in a map of `N`:
    /// the copy a machine makes of a map into a place of a larger bound, or of
    /// texts of larger bounds, which its build proved the map fits
    /// (docs/adr/0108, D2). The fit of the bounds is a build error where it
    /// does not hold ([`crate::Fits`]), and a copy of a key is the same key, so
    /// no entry is refused. The copy hashes under the seed of the map it copies,
    /// whose storage may be another than its own; its own holds its slots, a
    /// run lent to one map being no place to copy into (docs/adr/0154, D3).
    ///
    /// The two maps are of one order, which a map is taken whole only into a
    /// place of (docs/adr/0207, D1), so the copy takes each entry last, in
    /// the order the map copied walks them, and calls no comparison.
    pub fn widened_map<K2, V2, const M: usize, S2: MapStorage>(
        from: &BoundedMap<K2, V2, M, S2, O>,
        mut key: impl FnMut(&K2) -> K,
        mut value: impl FnMut(&V2) -> V,
    ) -> Self {
        let () = crate::Fits::<M, N>::OK;
        let mut map = Self::with_seed(from.seed);
        // A map that keeps its keys in order takes the order the map copied
        // already holds, ranked, rather than searching each key's place and
        // moving the positions after it (docs/adr/0263, D3): the copy then
        // costs what the walk of it does.
        let adopts = <S::Cells<N> as KeyIndex<S::Stamp>>::KEEPS_POSITIONS
            && <S2::Cells<M> as KeyIndex<S2::Stamp>>::KEEPS_POSITIONS;
        for (k, v) in from.iter() {
            // At most `M <= N` keys, none of them alike.
            let put = if adopts {
                map.put_unindexed(key(k), value(v))
            } else {
                map.put_last(key(k), value(v))
            };
            if put != PutOutcome::Inserted {
                break;
            }
        }
        if adopts {
            let limit = map.limit();
            let live = map.len();
            let walk = core::iter::successors((from.head != NIL).then_some(from.head), |&at| {
                let next = from.slot(at).next;
                (next != NIL).then_some(next)
            });
            map.index
                .adopt(limit, live, |at| from.index.position_link(at), walk);
        }
        map
    }
}

impl<K: MapKey + Clone, V: Clone, const N: usize, S: MapStorage, O: MapOrder<K>>
    BoundedMap<K, V, N, S, O>
{
    /// A copy of the map in `S2`, a storage that holds its own slots: the same
    /// entries in the same order, hashed under the same seed
    /// ([`BoundedMap::widened_map`]). What a machine that keeps a map in one
    /// storage where it is a variable and in another where a place holds it
    /// takes a map whole by (docs/adr/0249, D2). Where the two are one storage
    /// [`Clone`] is the cheaper copy.
    pub fn in_storage<S2: MapStorage<Owned = S2>>(&self) -> BoundedMap<K, V, N, S2, O> {
        BoundedMap::widened_map(self, K::clone, V::clone)
    }
}

impl<'a, K, V, const N: usize, O> BoundedMap<K, V, N, Lent<'a>, O> {
    /// The empty map over the run of slots `slots` its host lends for the
    /// map's life (docs/adr/0154, D1): its limit is the run's length, which may
    /// be 0, and a run longer than the bound `N` is refused
    /// ([`LendRefused::PastBound`]). The map hashes no key: `seed` is kept
    /// only to hand on, to the maps drawn from it ([`Self::derived_seed`]) and
    /// to a copy ([`Self::to_owned_storage`]). Whatever an earlier map left in
    /// the run is overwritten as this one takes each slot.
    pub fn over(seed: MapSeed, slots: &'a mut [LentSlot<K, V>]) -> Result<Self, LendRefused> {
        let () = Self::NUMBERED;
        if slots.len() > N {
            return Err(LendRefused::PastBound {
                lent: slots.len(),
                bound: N,
            });
        }
        Ok(Self {
            seed,
            slots: storage::LentSlots::over(slots),
            index: storage::Scan,
            head: NIL,
            tail: NIL,
            free: NIL,
            live: 0,
            record: (),
            order: PhantomData,
        })
    }
}

impl<'a, K, V, const N: usize, O> BoundedMap<K, V, N, LentIndexed<'a>, O> {
    /// The empty map over the run of slots `slots` and the run of index cells
    /// `cells` its host lends for the map's life, its keys hashed under `seed`
    /// (docs/adr/0154, D1): its limit is the length of `slots`, which may be
    /// 0, and its index the first twice as many cells of `cells`, each emptied.
    /// A run of slots longer than the bound `N` is refused
    /// ([`LendRefused::PastBound`]), and a run of cells shorter than twice the
    /// slots ([`LendRefused::IndexShort`]).
    pub fn over(
        seed: MapSeed,
        slots: &'a mut [LentIndexedSlot<K, V>],
        cells: &'a mut [LentCell],
    ) -> Result<Self, LendRefused> {
        let () = Self::NUMBERED;
        if slots.len() > N {
            return Err(LendRefused::PastBound {
                lent: slots.len(),
                bound: N,
            });
        }
        let needed = slots.len().saturating_mul(2);
        if cells.len() < needed {
            return Err(LendRefused::IndexShort {
                cells: cells.len(),
                needed,
            });
        }
        let (cells, _) = cells.split_at_mut(needed);
        let mut index = storage::Hashed {
            cells: storage::LentCells::over(cells),
        };
        index.empty();
        Ok(Self {
            seed,
            slots: storage::LentSlots::over(slots),
            index,
            head: NIL,
            tail: NIL,
            free: NIL,
            live: 0,
            record: (),
            order: PhantomData,
        })
    }
}

impl<K, V, const N: usize, S: MapStorage, O> FromSeed for BoundedMap<K, V, N, S, O> {
    fn from_seed(seed: MapSeed) -> Self {
        Self::with_seed(seed)
    }

    unsafe fn write_from_seed(dst: *mut Self, seed: MapSeed) {
        // SAFETY: the caller's contract.
        unsafe { Self::write_with_seed(dst, seed) }
    }
}

/// A list hashes nothing, so its empty value is the one whatever the seed: what
/// a map whose value is a list puts at a key that names no value
/// (docs/adr/0108, D12 item 4), as it puts the empty map or set of a map of
/// those.
impl<T, const N: usize, S: crate::ListStorage> FromSeed for BoundedList<T, N, S> {
    fn from_seed(_seed: MapSeed) -> Self {
        Self::new()
    }

    unsafe fn write_from_seed(dst: *mut Self, _seed: MapSeed) {
        // SAFETY: the caller's contract.
        unsafe { Self::write_empty(dst) }
    }
}

impl<K, V, const N: usize, O> BoundedMap<K, V, N, Linear, O> {
    /// The empty map in [`Linear`] storage, which needs no seed, since none of
    /// its lookups reads one: a `const fn`, all zero bytes, so a `static`
    /// holding it is placed in `.bss`. The seed it hands on
    /// ([`Self::derived_seed`]) is then the zero seed, which anyone knows,
    /// until [`Self::reseed`] gives it one.
    pub const fn new() -> Self {
        Self::with_seed(MapSeed::from_halves(0, 0))
    }
}

/// The empty map in [`Linear`] storage ([`BoundedMap::new`]).
impl<K, V, const N: usize, O> Default for BoundedMap<K, V, N, Linear, O> {
    fn default() -> Self {
        Self::new()
    }
}

/// A copy holds the entries in the same slots and the same order, under the
/// same seed, in storage of the same kind ([`BoundedMap::to_owned_storage`]).
/// A map in storage its host lends is copied into the storage that holds its
/// own slots, the run being lent to one map (docs/adr/0154, D3).
impl<K: Clone, V: Clone, const N: usize, S: MapStorage<Owned = S>, O> Clone
    for BoundedMap<K, V, N, S, O>
{
    fn clone(&self) -> Self {
        self.to_owned_storage()
    }
}

/// Formatted as its entries in order, `{7: 5, 9: -2}`.
impl<K: core::fmt::Debug, V: core::fmt::Debug, const N: usize, S: MapStorage, O> core::fmt::Debug
    for BoundedMap<K, V, N, S, O>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

/// Two maps are equal when they hold equal entries in one order, whatever
/// their seeds and whatever storage each keeps them in: what a host compares
/// two snapshots by. A document compares no two maps (docs/adr/0108, D2). The
/// two are of one type but for their storage, so of one order
/// (docs/adr/0207, D1).
impl<K: PartialEq, V: PartialEq, const N: usize, S: MapStorage, S2: MapStorage, O>
    PartialEq<BoundedMap<K, V, N, S2, O>> for BoundedMap<K, V, N, S, O>
{
    fn eq(&self, other: &BoundedMap<K, V, N, S2, O>) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .zip(other.iter())
                .all(|((k1, v1), (k2, v2))| k1 == k2 && v1 == v2)
    }
}

impl<K: Eq, V: Eq, const N: usize, S: MapStorage, O> Eq for BoundedMap<K, V, N, S, O> {}

/// The entries of a map in its order, each its key and its value.
pub struct Iter<'m, K, V, const N: usize, S: MapStorage, O = PutOrder> {
    map: &'m BoundedMap<K, V, N, S, O>,
    at: u32,
    left: usize,
}

impl<'m, K, V, const N: usize, S: MapStorage, O> Iterator for Iter<'m, K, V, N, S, O> {
    type Item = (&'m K, &'m V);

    fn next(&mut self) -> Option<Self::Item> {
        while self.at != NIL {
            let slot = self.map.slot(self.at);
            self.at = slot.next;
            if let Some((key, value)) = &slot.entry {
                self.left = self.left.saturating_sub(1);
                return Some((key, value));
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<K, V, const N: usize, S: MapStorage, O> ExactSizeIterator for Iter<'_, K, V, N, S, O> {}

impl<'m, K, V, const N: usize, S: MapStorage, O> IntoIterator for &'m BoundedMap<K, V, N, S, O> {
    type Item = (&'m K, &'m V);
    type IntoIter = Iter<'m, K, V, N, S, O>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// ── the set ─────────────────────────────────────────────────────────────────

/// A set of at most `N` keys of `K`, no two alike, in the order each was first
/// put (docs/adr/0108, D1) or in the order `O` its type names
/// (docs/adr/0207, D1): the value of a `set<K>[N]` and of a
/// `set<K, order:<alias>>[N]`, the map whose entries carry no value, kept in
/// the storage `S` as a map is.
pub struct BoundedSet<K, const N: usize, S: MapStorage, O = PutOrder>(BoundedMap<K, (), N, S, O>);

impl<K, const N: usize, S: MapStorage, O> BoundedSet<K, N, S, O> {
    /// The bound the type declares.
    pub const CAPACITY: usize = N;

    /// The empty set, its keys hashed under `seed`: a `const fn`, all zero
    /// bytes under `MapSeed::from_halves(0, 0)` in [`Inline`] storage, as
    /// [`BoundedMap::with_seed`] says.
    pub const fn with_seed(seed: MapSeed) -> Self {
        Self(BoundedMap::with_seed(seed))
    }

    /// [`Self::with_seed`] written at `dst` through its own address, as
    /// [`BoundedMap::write_with_seed`] writes a map.
    ///
    /// # Safety
    ///
    /// As [`BoundedMap::write_with_seed`].
    pub unsafe fn write_with_seed(dst: *mut Self, seed: MapSeed) {
        // SAFETY: the caller's contract; the set's one field is its map.
        unsafe { BoundedMap::write_with_seed(core::ptr::addr_of_mut!((*dst).0), seed) }
    }

    /// The empty set of the seed this one was built with.
    pub fn empty_like(&self) -> Self {
        Self(self.0.empty_like())
    }

    /// The seed numbered `ordinal` drawn from the one this set was built with
    /// ([`BoundedMap::derived_seed`]).
    pub fn derived_seed(&self, ordinal: u32) -> MapSeed {
        self.0.derived_seed(ordinal)
    }

    /// How many keys the set holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the set holds no key.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many keys the set may hold: its bound, or the slots its host lent
    /// it ([`BoundedMap::limit`]).
    pub fn limit(&self) -> usize {
        self.0.limit()
    }

    /// Empty the set ([`BoundedMap::clear`]).
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// A copy of the set in the storage that holds its own slots, each key in
    /// the slot it holds here ([`BoundedMap::to_owned_storage`]).
    pub fn to_owned_storage(&self) -> BoundedSet<K, N, S::Owned, O>
    where
        K: Clone,
    {
        BoundedSet(self.0.to_owned_storage())
    }

    /// The keys, in the set's order.
    pub fn iter(&self) -> SetIter<'_, K, N, S, O> {
        SetIter(self.0.iter())
    }

    /// The position of the first key, or `None` for an empty set.
    pub fn first(&self) -> Option<MapCursor<S::Generation>> {
        self.0.first()
    }

    /// The position of the key after `at`, or `None` after the last.
    pub fn next_after(&self, at: MapCursor<S::Generation>) -> Option<MapCursor<S::Generation>> {
        self.0.next_after(at)
    }

    /// The key at `at`.
    ///
    /// # Panics
    ///
    /// As [`BoundedMap::key_at`].
    pub fn key_at(&self, at: MapCursor<S::Generation>) -> &K {
        self.0.key_at(at)
    }

    /// The position of the key held in the slot numbered `number`, or `None`
    /// where that slot holds none ([`BoundedMap::position_of_slot`]).
    pub fn position_of_slot(&self, number: u32) -> Option<MapCursor<S::Generation>> {
        self.0.position_of_slot(number)
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O> BoundedSet<K, N, S, O> {
    /// Whether `key` is in the set.
    pub fn contains_key<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.0.contains_key(key)
    }

    /// Search the set for `key` once ([`BoundedMap::find`]).
    pub fn find<Q: MapKey + ?Sized>(&self, key: &Q) -> MapFound<S::Generation, S::Stamp> {
        self.0.find(key)
    }

    /// Key the set by `seed` from now on, its keys and their order as they
    /// were ([`BoundedMap::reseed`]).
    pub fn reseed(&mut self, seed: MapSeed) {
        self.0.reseed(seed);
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O: MapOrder<K>> BoundedSet<K, N, S, O> {
    /// Put `key` in the set: a key it holds stays where it is
    /// ([`PutOutcome::Replaced`]), and one it does not goes last, or at its
    /// place in the order the set's type names (docs/adr/0207, D4), while the
    /// set holds fewer than `N` ([`PutOutcome::Full`] otherwise, the set as it
    /// was).
    pub fn put(&mut self, key: K) -> PutOutcome {
        self.0.put(key, ())
    }

    /// Take `key` out of the set, the others keeping their order.
    pub fn remove<Q: MapKey + ?Sized>(&mut self, key: &Q) -> RemoveOutcome {
        self.0.remove(key)
    }

    /// Take the key at `at` out of the set ([`BoundedMap::remove_at`]).
    pub fn remove_at(&mut self, at: MapCursor<S::Generation>) -> RemoveOutcome {
        self.0.remove_at(at)
    }

    /// [`Self::put`] of the key `found` was searched for, with no search of
    /// its own ([`BoundedMap::put_found`]).
    pub fn put_found(
        &mut self,
        found: &mut MapFound<S::Generation, S::Stamp>,
        key: K,
    ) -> PutOutcome {
        self.0.put_found(found, key, ())
    }
}

/// The slots of a set in storage whose slots keep a generation, as a map's
/// (docs/adr/0154, D2).
impl<K, const N: usize, S: MapStorage<Generation = u64>, O> BoundedSet<K, N, S, O> {
    /// The key held in `slot`, or `None` where the slot holds none or a key
    /// put after the one `slot` was read for ([`BoundedMap::at_slot`]).
    pub fn at_slot(&self, slot: MapSlot) -> Option<&K> {
        self.0.at_slot(slot).map(|(key, ())| key)
    }
}

impl<K: MapKey, const N: usize, S: MapStorage<Generation = u64>, O> BoundedSet<K, N, S, O> {
    /// The slot `key` is held in, or `None` where the set does not hold it
    /// ([`BoundedMap::slot_of`]).
    pub fn slot_of<Q: MapKey + ?Sized>(&self, key: &Q) -> Option<MapSlot> {
        self.0.slot_of(key)
    }
}

impl<K: MapKey, const N: usize, S: MapStorage<Generation = u64>, O: MapOrder<K>>
    BoundedSet<K, N, S, O>
{
    /// [`Self::put`], answering beside its outcome the slot the key is held in
    /// after it ([`BoundedMap::put_slot`]).
    pub fn put_slot(&mut self, key: K) -> (PutOutcome, Option<MapSlot>) {
        self.0.put_slot(key, ())
    }
}

impl<K: MapKey, const N: usize, S: MapStorage<Owned = S>, O: MapOrder<K>> BoundedSet<K, N, S, O> {
    /// The keys of a set of at most `M`, in its order, each made by `key` of
    /// the one it holds, in a set of `N` ([`BoundedMap::widened_map`]), the
    /// set copied kept in any storage and of the same order.
    pub fn widened_map<K2, const M: usize, S2: MapStorage>(
        from: &BoundedSet<K2, M, S2, O>,
        key: impl FnMut(&K2) -> K,
    ) -> Self {
        Self(BoundedMap::widened_map(&from.0, key, |_| ()))
    }
}

impl<K: MapKey + Clone, const N: usize, S: MapStorage, O: MapOrder<K>> BoundedSet<K, N, S, O> {
    /// A copy of the set in `S2`, a storage that holds its own slots
    /// ([`BoundedMap::in_storage`]).
    pub fn in_storage<S2: MapStorage<Owned = S2>>(&self) -> BoundedSet<K, N, S2, O> {
        BoundedSet(self.0.in_storage())
    }
}

impl<'a, K, const N: usize, O> BoundedSet<K, N, Lent<'a>, O> {
    /// The empty set over the run of slots `slots` its host lends for the
    /// set's life (`BoundedMap::over` in [`Lent`] storage).
    pub fn over(seed: MapSeed, slots: &'a mut [LentSlot<K, ()>]) -> Result<Self, LendRefused> {
        BoundedMap::<K, (), N, Lent<'a>, O>::over(seed, slots).map(Self)
    }
}

impl<'a, K, const N: usize, O> BoundedSet<K, N, LentIndexed<'a>, O> {
    /// The empty set over the runs of slots and index cells its host lends
    /// for the set's life (`BoundedMap::over` in [`LentIndexed`] storage).
    pub fn over(
        seed: MapSeed,
        slots: &'a mut [LentIndexedSlot<K, ()>],
        cells: &'a mut [LentCell],
    ) -> Result<Self, LendRefused> {
        BoundedMap::<K, (), N, LentIndexed<'a>, O>::over(seed, slots, cells).map(Self)
    }
}

impl<K, const N: usize, S: MapStorage, O> FromSeed for BoundedSet<K, N, S, O> {
    fn from_seed(seed: MapSeed) -> Self {
        Self::with_seed(seed)
    }

    unsafe fn write_from_seed(dst: *mut Self, seed: MapSeed) {
        // SAFETY: the caller's contract.
        unsafe { Self::write_with_seed(dst, seed) }
    }
}

impl<K, const N: usize, O> BoundedSet<K, N, Linear, O> {
    /// The empty set in [`Linear`] storage, all zero bytes, as
    /// [`BoundedMap::new`] says.
    pub const fn new() -> Self {
        Self(BoundedMap::<K, (), N, Linear, O>::new())
    }
}

/// The empty set in [`Linear`] storage ([`BoundedSet::new`]).
impl<K, const N: usize, O> Default for BoundedSet<K, N, Linear, O> {
    fn default() -> Self {
        Self::new()
    }
}

/// A copy holds the keys in the same slots and the same order, in storage
/// that holds its own slots, as a map's copy does.
impl<K: Clone, const N: usize, S: MapStorage<Owned = S>, O> Clone for BoundedSet<K, N, S, O> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// Two sets are equal when they hold equal keys in one order, whatever their
/// seeds and storage, as two maps are.
impl<K: PartialEq, const N: usize, S: MapStorage, S2: MapStorage, O>
    PartialEq<BoundedSet<K, N, S2, O>> for BoundedSet<K, N, S, O>
{
    fn eq(&self, other: &BoundedSet<K, N, S2, O>) -> bool {
        self.0 == other.0
    }
}

impl<K: Eq, const N: usize, S: MapStorage, O> Eq for BoundedSet<K, N, S, O> {}

/// Formatted as its keys in order, `{"red", "blue"}`.
impl<K: core::fmt::Debug, const N: usize, S: MapStorage, O> core::fmt::Debug
    for BoundedSet<K, N, S, O>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// The keys of a set in its order.
pub struct SetIter<'s, K, const N: usize, S: MapStorage, O = PutOrder>(Iter<'s, K, (), N, S, O>);

impl<'s, K, const N: usize, S: MapStorage, O> Iterator for SetIter<'s, K, N, S, O> {
    type Item = &'s K;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(key, ())| key)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<K, const N: usize, S: MapStorage, O> ExactSizeIterator for SetIter<'_, K, N, S, O> {}

impl<'s, K, const N: usize, S: MapStorage, O> IntoIterator for &'s BoundedSet<K, N, S, O> {
    type Item = &'s K;
    type IntoIter = SetIter<'s, K, N, S, O>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// ── what an expression reads ────────────────────────────────────────────────

/// A map or a set, as the reads of a statechart's expression take either
/// (docs/adr/0108, D3): how many entries it holds and whether a key is one of
/// them.
pub trait Keyed {
    /// How many entries it holds, a `uint32` as a list's length is.
    fn count(&self) -> u32;
    /// Whether `key` is one of its keys.
    fn holds<Q: MapKey + ?Sized>(&self, key: &Q) -> bool;
}

impl<K: MapKey, V, const N: usize, S: MapStorage, O> Keyed for BoundedMap<K, V, N, S, O> {
    fn count(&self) -> u32 {
        self.live
    }
    fn holds<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.contains_key(key)
    }
}

impl<K: MapKey, const N: usize, S: MapStorage, O> Keyed for BoundedSet<K, N, S, O> {
    fn count(&self) -> u32 {
        self.0.count()
    }
    fn holds<Q: MapKey + ?Sized>(&self, key: &Q) -> bool {
        self.0.contains_key(key)
    }
}

/// `len(m)`: how many entries `map` holds.
pub fn count<M: Keyed + ?Sized>(map: &M) -> u32 {
    map.count()
}

/// `has(m, k)`: whether `key` is a key of `map`.
pub fn holds<M: Keyed + ?Sized, Q: MapKey + ?Sized>(map: &M, key: &Q) -> bool {
    map.holds(key)
}

/// `m[k].field`: the value at `key`, lent, for a read of a part of it; `None`
/// where the key is absent, which the read fails on as an index outside a list
/// does.
pub fn value<'m, K: MapKey, V, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &'m BoundedMap<K, V, N, S, O>,
    key: &Q,
) -> Option<&'m V> {
    map.get(key)
}

/// `m[k]`: the value at `key`, a copy the place it is written to takes; `None`
/// where the key is absent.
pub fn value_cloned<K: MapKey, V: Clone, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &BoundedMap<K, V, N, S, O>,
    key: &Q,
) -> Option<V> {
    map.get(key).cloned()
}

/// `m[k]` as the place a nested write changes, the `target` of
/// `<sce:put target="m[k]">` and its kin (docs/adr/0108, D12): the value at
/// `key`, lent to be written where the map holds it ([`BoundedMap::get_mut`]);
/// `None` where the key is absent, which the write fails on as a read of
/// [`value`] does (D12 item 3), no entry being made for it.
pub fn value_mut<'m, K: MapKey, V, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &'m mut BoundedMap<K, V, N, S, O>,
    key: &Q,
) -> Option<&'m mut V> {
    map.get_mut(key)
}

/// `m[k].field` in an algorithm that does not declare `may-fail`, where the
/// build proved `key` held (a guard of `has(m, k)` with nothing between that
/// writes the map or the key, docs/adr/0108, D6 item 2): the value at `key`,
/// lent, read as a proven index of a list is read.
///
/// # Panics
///
/// Where `key` is absent, which the proof the build made rules out.
pub fn held<'m, K: MapKey, V, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &'m BoundedMap<K, V, N, S, O>,
    key: &Q,
) -> &'m V {
    match map.get(key) {
        Some(value) => value,
        None => panic!("a key the build proved held is absent from the map"),
    }
}

/// `m[k]` where the build proved `key` held ([`held`]): a copy of the value
/// at `key`.
///
/// # Panics
///
/// As [`held`].
pub fn held_cloned<K: MapKey, V: Clone, Q: MapKey + ?Sized, const N: usize, S: MapStorage, O>(
    map: &BoundedMap<K, V, N, S, O>,
    key: &Q,
) -> V {
    held(map, key).clone()
}

// ── what an expression reads through a search ───────────────────────────────
//
// The search of a map for a key an algorithm makes once, where it would make
// it again with nothing between that can move the key's entry, is the map's
// own `find` (docs/adr/0161); the reads below act through what it found.

/// `has(m, k)` through the search `found` of `m` for `k` ([`holds`]).
pub fn found_holds<G: Copy, H>(found: &MapFound<G, H>) -> bool {
    found.is_found()
}

/// `m[k].field` through the search `found` of `map` for `k` ([`value`]).
pub fn found_value<'m, K: MapKey, V, const N: usize, S: MapStorage, O>(
    map: &'m BoundedMap<K, V, N, S, O>,
    found: &MapFound<S::Generation, S::Stamp>,
) -> Option<&'m V> {
    map.value_found(found)
}

/// `m[k]` through the search `found` of `map` for `k` ([`value_cloned`]).
pub fn found_value_cloned<K: MapKey, V: Clone, const N: usize, S: MapStorage, O>(
    map: &BoundedMap<K, V, N, S, O>,
    found: &MapFound<S::Generation, S::Stamp>,
) -> Option<V> {
    map.value_found(found).cloned()
}

/// `m[k].field` where the build proved `k` held, through the search `found`
/// of `map` for it ([`held`]).
///
/// # Panics
///
/// Where `found` found the key absent, which the proof the build made rules
/// out.
pub fn found_held<'m, K: MapKey, V, const N: usize, S: MapStorage, O>(
    map: &'m BoundedMap<K, V, N, S, O>,
    found: &MapFound<S::Generation, S::Stamp>,
) -> &'m V {
    match map.value_found(found) {
        Some(value) => value,
        None => panic!("a key the build proved held is absent from the map"),
    }
}

/// `m[k]` where the build proved `k` held, through the search `found` of
/// `map` for it ([`held_cloned`]).
///
/// # Panics
///
/// As [`found_held`].
pub fn found_held_cloned<K: MapKey, V: Clone, const N: usize, S: MapStorage, O>(
    map: &BoundedMap<K, V, N, S, O>,
    found: &MapFound<S::Generation, S::Stamp>,
) -> V {
    found_held(map, found).clone()
}

#[cfg(test)]
mod tests {
    use super::storage::{CellStore, KeyStamp, Scan};
    use super::*;

    const SEED: MapSeed = MapSeed::from_halves(0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210);
    const OTHER_SEED: MapSeed = MapSeed::from_halves(0x0f1e_2d3c_4b5a_6978, 0x8796_a5b4_c3d2_e1f0);

    /// The key of the paper's vectors: the bytes 0 to 15.
    fn paper_key() -> MapSeed {
        let mut bytes = [0u8; 16];
        for (i, byte) in bytes.iter_mut().enumerate() {
            *byte = i as u8;
        }
        MapSeed::new(bytes)
    }

    fn sip24(seed: &MapSeed, message: &[u8]) -> u64 {
        let mut sip = SipHash::<2, 4>::new(seed);
        sip.write(message);
        sip.finish()
    }

    /// The one implementation of the rounds, held to the SipHash-2-4 vectors of
    /// the reference: the paper's own (Appendix A, a message of the bytes 0 to
    /// 14) and the empty message of its reference implementation's table, both
    /// under the key of the bytes 0 to 15. SipHash-1-3 is the same code with
    /// other round counts.
    #[test]
    fn siphash_meets_the_reference_vectors() {
        let key = paper_key();
        assert_eq!(sip24(&key, &[]), 0x726f_db47_dd0e_0e31);
        let message: [u8; 15] = core::array::from_fn(|i| i as u8);
        assert_eq!(sip24(&key, &message), 0xa129_ca61_49be_45e5);
        // A message written in pieces hashes as the same message written whole.
        let mut pieces = SipHash::<2, 4>::new(&key);
        pieces.write(&message[..3]);
        pieces.write(&message[3..11]);
        pieces.write(&message[11..]);
        assert_eq!(pieces.finish(), 0xa129_ca61_49be_45e5);
        // SipHash-1-3 is another function of the same key and message.
        let mut sip13 = SipHash13::new(&key);
        sip13.write(&message);
        assert_ne!(sip13.finish(), 0xa129_ca61_49be_45e5);
    }

    /// Two values are one key exactly when they are the same atoms: an
    /// integer whatever its width, a text whatever holds it, and two texts
    /// whose bytes run together alike are not one key. A key hashes as the
    /// same key held in another type does.
    #[test]
    fn keys_are_equal_by_their_atoms() {
        assert!(same_key(&7u8, &7i32));
        assert!(same_key(&7u64, &7u16));
        assert!(!same_key(&7u32, &8u32));
        assert!(!same_key(&-1i32, &u32::MAX));
        let held = SceString::<8, Inline>::from_text("red").expect("fits");
        assert!(same_key(&held, "red"));
        assert!(!same_key(&held, "re"));
        assert!(!same_key(&held, "redd"));
        // A byte string, held or written as a literal, is the key of its bytes.
        let bytes = BoundedList::<u8, 4, Inline>::from_slice(&[0x00, 0xff]).expect("fits");
        assert!(same_key(&bytes, b"\x00\xff"));
        assert!(same_key(&bytes, &[0x00u8, 0xff][..]));
        assert!(!same_key(&bytes, b"\x00\xff\x00"));
        assert!(same_key(&true, &true));
        assert!(!same_key(&true, &false));
        assert_eq!(hash_of(&SEED, &held), hash_of(&SEED, "red"));
        assert_eq!(hash_of(&SEED, &7u8), hash_of(&SEED, &7i64));
        // Atoms of two kinds are two keys, and so are two sequences of atoms
        // of two lengths.
        assert!(!same_key(&true, &1u8));
        assert!(!same_key(&Pair { low: 1, high: 0 }, &1u64));
    }

    /// A record is its fields' atoms in the order its schema declares them:
    /// equal field by field, hashed as its fields' canonical bytes written one
    /// after the other, and read past its last atom by no position.
    #[test]
    fn a_record_key_is_its_fields_atoms_in_order() {
        let pair = Pair { low: 1, high: 2 };
        assert_eq!(Pair::ATOMS, 2);
        assert_eq!(pair.atom(0), KeyAtom::Integer(1));
        assert_eq!(pair.atom(1), KeyAtom::Integer(2));
        assert!(same_key(&pair, &Pair { low: 1, high: 2 }));
        assert!(!same_key(&pair, &Pair { low: 2, high: 1 }));
        let mut sip = SipHash13::new(&SEED);
        sip.write(&1i128.to_le_bytes());
        sip.write(&2i128.to_le_bytes());
        assert_eq!(hash_of(&SEED, &pair), sip.finish());
        let mut sip = SipHash13::new(&SEED);
        sip.write(&3u64.to_le_bytes());
        sip.write(b"red");
        assert_eq!(hash_of(&SEED, "red"), sip.finish());
    }

    /// docs/adr/0161, D2: a put through a search answers as a put does, with
    /// no search of its own: an absent key is inserted under the stamp the
    /// search kept and the search then names its entry, a present one takes
    /// the value where it stands, a put of another key between leaves the
    /// position, and a full map refuses the insert and stays as it was.
    fn puts_through_a_search<S: MapStorage>(map: &mut BoundedMap<u32, u32, 3, S>) {
        let mut one = map.find(&1u32);
        assert!(!one.is_found());
        assert_eq!(map.value_found(&one), None);
        assert_eq!(map.put_found(&mut one, 1, 10), PutOutcome::Inserted);
        assert!(one.is_found());
        assert_eq!(map.value_found(&one), Some(&10));
        assert_eq!(map.put_found(&mut one, 1, 11), PutOutcome::Replaced);
        assert_eq!(map.put(2, 20), PutOutcome::Inserted);
        assert_eq!(map.value_found(&one), Some(&11));
        assert_eq!(map.find(&2u8).position(), map.find(&2u32).position());
        let mut three = map.find(&3u32);
        assert_eq!(map.put_found(&mut three, 3, 30), PutOutcome::Inserted);
        let mut four = map.find(&4u32);
        assert_eq!(map.put_found(&mut four, 4, 40), PutOutcome::Full);
        assert!(!four.is_found());
        assert!(map
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(1, 11), (2, 20), (3, 30)]));
        assert_eq!(map.len(), 3);
    }

    #[test]
    fn a_put_through_a_search_answers_as_a_put() {
        puts_through_a_search(&mut BoundedMap::<u32, u32, 3, Inline>::with_seed(SEED));
        puts_through_a_search(&mut BoundedMap::<u32, u32, 3, Linear>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        puts_through_a_search(&mut BoundedMap::<u32, u32, 3, Rows>::with_seed(SEED));
        let mut slots: [LentSlot<u32, u32>; 3] = core::array::from_fn(|_| LentSlot::empty());
        let mut lent =
            BoundedMap::<u32, u32, 3, Lent<'_>>::over(SEED, &mut slots).expect("3 slots");
        puts_through_a_search(&mut lent);
        let mut slots: [LentIndexedSlot<u32, u32>; 3] =
            core::array::from_fn(|_| LentIndexedSlot::empty());
        let mut cells = [LentCell::EMPTY; 6];
        let mut indexed =
            BoundedMap::<u32, u32, 3, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("3 slots");
        puts_through_a_search(&mut indexed);

        let mut set = BoundedSet::<u32, 2, Linear>::with_seed(SEED);
        let mut seven = set.find(&7u32);
        assert!(!seven.is_found());
        assert_eq!(set.put_found(&mut seven, 7), PutOutcome::Inserted);
        assert!(seven.is_found() && set.contains_key(&7u32));
        assert_eq!(set.put_found(&mut seven, 7), PutOutcome::Replaced);
        assert_eq!(set.len(), 1);
    }

    /// docs/adr/0161, D2: a debug build refuses a put through a search that a
    /// put of the same key since has made stale.
    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a put through a search that found the key absent finds it absent")]
    fn a_stale_search_is_refused_where_it_is_used() {
        let mut map = BoundedMap::<u32, u32, 3, Inline>::with_seed(SEED);
        let mut stale = map.find(&1u32);
        assert_eq!(map.put(1, 10), PutOutcome::Inserted);
        let _ = map.put_found(&mut stale, 1, 11);
    }

    /// A record's atom is read only below its atoms.
    #[test]
    #[should_panic(expected = "a key's atom is read at a position below its atoms")]
    fn a_record_has_no_atom_past_its_last() {
        let _ = Pair { low: 1, high: 2 }.atom(2);
    }

    /// A record of two keys, written field by field.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Pair {
        low: u64,
        high: u64,
    }

    impl MapKey for Pair {
        const ATOMS: usize = RecordAtoms::<Self>::new()
            .field(|key| &key.low)
            .field(|key| &key.high)
            .atoms();
        fn atom(&self, at: usize) -> KeyAtom<'_> {
            FieldAtoms::at(at).field(&self.low).field(&self.high).atom()
        }
    }

    /// A record key is its fields in order: the halves swapped are another key.
    #[test]
    fn a_record_key_is_its_fields_in_order() {
        let mut seen = BoundedMap::<Pair, u32, 4, Inline>::with_seed(SEED);
        let one = Pair { low: 1, high: 0 };
        let swapped = Pair { low: 0, high: 1 };
        assert_eq!(seen.put(one, 1), PutOutcome::Inserted);
        assert_eq!(seen.put(swapped, 1), PutOutcome::Inserted);
        assert_eq!(seen.put(Pair { low: 11, high: 1 }, 1), PutOutcome::Inserted);
        assert_eq!(seen.put(Pair { low: 1, high: 11 }, 1), PutOutcome::Inserted);
        assert_eq!(seen.put(one, 2), PutOutcome::Replaced);
        assert_eq!(seen.get(&one), Some(&2));
        assert_eq!(seen.get(&swapped), Some(&1));
        assert_eq!(seen.len(), 4);
    }

    /// docs/adr/0108, D2 and D4: a put of a key that is present replaces its
    /// value where it stands, a removed key put again goes last, a full map
    /// answers `Full` and is as it was, and a key it holds is replaced however
    /// full it is.
    #[test]
    fn a_map_keeps_the_order_its_keys_were_first_put() {
        let mut map = BoundedMap::<u8, u8, 3, Inline>::with_seed(SEED);
        assert_eq!(map.put(1, 10), PutOutcome::Inserted);
        assert_eq!(map.put(2, 20), PutOutcome::Inserted);
        assert_eq!(map.put(3, 30), PutOutcome::Inserted);
        assert_eq!(map.put(1, 11), PutOutcome::Replaced);
        let entries = |map: &BoundedMap<u8, u8, 3, Inline>| -> heapless::Vec<(u8, u8), 3> {
            map.iter().map(|(k, v)| (*k, *v)).collect()
        };
        assert_eq!(entries(&map).as_slice(), &[(1, 11), (2, 20), (3, 30)]);
        let before = map.clone();
        assert_eq!(map.put(4, 40), PutOutcome::Full);
        assert_eq!(map, before);
        assert_eq!(map.put(2, 21), PutOutcome::Replaced);
        assert_eq!(map.remove(&1), RemoveOutcome::Removed);
        assert_eq!(map.remove(&1), RemoveOutcome::Absent);
        assert_eq!(map.put(1, 12), PutOutcome::Inserted);
        assert_eq!(entries(&map).as_slice(), &[(2, 21), (3, 30), (1, 12)]);
        map.clear();
        assert!(map.is_empty());
        assert_eq!(map.first(), None);
        assert_eq!(map.put(5, 50), PutOutcome::Inserted);
        assert_eq!(entries(&map).as_slice(), &[(5, 50)]);
    }

    /// docs/adr/0108, D8: a remove moves no entry. Each other entry stays in
    /// the slot it was put in, and a walk by positions meets them in order.
    #[test]
    fn a_remove_moves_no_entry() {
        let mut map = BoundedMap::<u16, u16, 8, Inline>::with_seed(SEED);
        for key in 0..8u16 {
            assert_eq!(map.put(key, key * 10), PutOutcome::Inserted);
        }
        let slot_of = |map: &BoundedMap<u16, u16, 8, Inline>, key: u16| {
            let mut at = map.first();
            while let Some(cursor) = at {
                if *map.key_at(cursor) == key {
                    return Some(cursor);
                }
                at = map.next_after(cursor);
            }
            None
        };
        let before: heapless::Vec<Option<MapCursor>, 8> =
            (0..8u16).map(|key| slot_of(&map, key)).collect();
        assert_eq!(map.remove(&3), RemoveOutcome::Removed);
        assert_eq!(map.remove(&6), RemoveOutcome::Removed);
        for key in (0..8u16).filter(|key| *key != 3 && *key != 6) {
            assert_eq!(slot_of(&map, key), before[key as usize], "key {key}");
            let cursor = slot_of(&map, key).expect("held");
            assert_eq!(*map.value_at(cursor), key * 10);
        }
        // The slot a remove gave back is the one the next put takes.
        assert_eq!(map.put(100, 1), PutOutcome::Inserted);
        assert_eq!(slot_of(&map, 100), before[6]);
    }

    /// docs/adr/0165, D5: a position kept as the number of its slot reads
    /// back the entry it named while the map is not written, and an entry is
    /// taken out at its position as a remove of its key takes it, the others
    /// keeping their order and their slots. A number of a slot that holds no
    /// entry, freed or never taken, reads nothing, and a position read before
    /// its entry was removed removes nothing. In a storage that hashes its keys,
    /// one that compares them one by one, and one its host lends.
    #[test]
    fn an_entry_is_read_and_removed_by_the_number_of_its_slot() {
        fn check<S: MapStorage>(map: &mut BoundedMap<u16, u16, 8, S>) {
            for key in 0..6u16 {
                assert_eq!(map.put(key, key * 10), PutOutcome::Inserted);
            }
            let mut numbers = [0u32; 6];
            let mut at = map.first();
            while let Some(cursor) = at {
                numbers[*map.key_at(cursor) as usize] = cursor.slot_number();
                at = map.next_after(cursor);
            }
            for key in 0..6u16 {
                let cursor = map.position_of_slot(numbers[key as usize]).expect("held");
                assert_eq!(
                    (*map.key_at(cursor), *map.value_at(cursor)),
                    (key, key * 10)
                );
            }
            assert!(map.position_of_slot(7).is_none(), "a slot never taken");
            let two = map.position_of_slot(numbers[2]).expect("held");
            assert_eq!(map.remove_at(two), RemoveOutcome::Removed);
            assert_eq!(map.remove_at(two), RemoveOutcome::Absent);
            assert!(map.position_of_slot(numbers[2]).is_none(), "a slot freed");
            assert!(!map.contains_key(&2u16));
            let four = map.position_of_slot(numbers[4]).expect("held");
            assert_eq!(map.remove_at(four), RemoveOutcome::Removed);
            let keys: heapless::Vec<u16, 8> = map.iter().map(|(key, _)| *key).collect();
            assert_eq!(&keys[..], &[0, 1, 3, 5]);
            for key in [0u16, 1, 3, 5] {
                let cursor = map.position_of_slot(numbers[key as usize]).expect("kept");
                assert_eq!(*map.key_at(cursor), key);
                assert_eq!(map.get(&key), Some(&(key * 10)));
            }
            assert_eq!(map.len(), 4);
        }
        check(&mut BoundedMap::<u16, u16, 8, Inline>::with_seed(SEED));
        check(&mut BoundedMap::<u16, u16, 8, Linear>::with_seed(SEED));
        let mut slots: [LentSlot<u16, u16>; 8] = lent_run();
        check(&mut BoundedMap::<u16, u16, 8, Lent<'_>>::over(SEED, &mut slots).expect("the bound"));

        let mut set = BoundedSet::<u16, 4, Inline>::with_seed(SEED);
        assert_eq!(set.put(9), PutOutcome::Inserted);
        assert_eq!(set.put(4), PutOutcome::Inserted);
        let nine = set.first().expect("held");
        let number = nine.slot_number();
        assert_eq!(*set.key_at(set.position_of_slot(number).expect("held")), 9);
        assert_eq!(set.remove_at(nine), RemoveOutcome::Removed);
        assert!(set.position_of_slot(number).is_none());
        assert!(!set.contains_key(&9u16) && set.contains_key(&4u16));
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
    }

    /// docs/adr/0108, D2 and D8: the order survives any sequence of puts,
    /// removes and clears, in every storage. Many operations, drawn over a few
    /// keys so each is put, replaced and removed again and again, run on a map
    /// and on a list of its entries in order; after each the two hold the same
    /// entries in the same order, and each key the list holds is found and each
    /// it does not is not. Over a small bound, so the map is full often and its
    /// removes move cells back often.
    #[test]
    fn order_survives_any_sequence_of_puts_removes_and_clears() {
        any_sequence_keeps_the_order(BoundedMap::<u16, u32, ORDER_BOUND, Inline>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_order(BoundedMap::<u16, u32, ORDER_BOUND, Heap>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_order(BoundedMap::<u16, u32, ORDER_BOUND, Rows>::with_seed(SEED));
        any_sequence_keeps_the_order(BoundedMap::<u16, u32, ORDER_BOUND, Linear>::with_seed(SEED));
        any_sequence_keeps_the_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Sorted<Inline>>::with_seed(SEED),
        );
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Sorted<Heap>>::with_seed(SEED),
        );
        let mut slots: [LentSlot<u16, u32>; ORDER_BOUND] = lent_run();
        any_sequence_keeps_the_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u16, u32>; ORDER_BOUND] = indexed_run();
        let mut cells = [LentCell::EMPTY; 2 * ORDER_BOUND];
        any_sequence_keeps_the_order(
            BoundedMap::<u16, u32, ORDER_BOUND, LentIndexed<'_>>::over(
                SEED, &mut slots, &mut cells,
            )
            .expect("as many slots as the bound"),
        );
    }

    /// The bound of the maps `any_sequence_keeps_the_order` runs on.
    const ORDER_BOUND: usize = 12;

    /// A run of `C` empty slots, which a host lends a map in [`Lent`] storage.
    fn lent_run<K, V, const C: usize>() -> [LentSlot<K, V>; C] {
        core::array::from_fn(|_| LentSlot::empty())
    }

    /// A run of `C` empty slots, which a host lends a map in [`LentIndexed`]
    /// storage.
    fn indexed_run<K, V, const C: usize>() -> [LentIndexedSlot<K, V>; C] {
        core::array::from_fn(|_| LentIndexedSlot::empty())
    }

    /// docs/adr/0263, D4: a map of the sorted lookup answers as an inline map
    /// does ([`answers_as_inline`]).
    #[test]
    fn a_sorted_map_answers_as_an_inline_map_does() {
        const BOUND: usize = ANSWER_BOUND;
        let mut sorted = BoundedMap::<u16, u32, BOUND, Sorted<Inline>>::with_seed(SEED);
        let inline = answers_as_inline(&mut sorted);
        let crossed =
            BoundedMap::<u16, u32, BOUND, Inline>::widened_map(&sorted, Clone::clone, Clone::clone);
        assert!(crossed == inline);
        #[cfg(feature = "alloc")]
        {
            let mut heap = BoundedMap::<u16, u32, BOUND, Sorted<Heap>>::with_seed(SEED);
            let _ = answers_as_inline(&mut heap);
        }
    }

    /// docs/adr/0263, D3: a copy into a sorted map of a larger bound takes the
    /// positions of the source over, and finds each of its keys after and
    /// before a put of its own.
    #[test]
    fn a_sorted_map_copied_into_a_larger_one_finds_each_key() {
        let mut narrow = BoundedMap::<u16, u32, 8, Sorted<Inline>>::with_seed(SEED);
        for key in [40u16, 10, 70, 20, 60, 30, 50] {
            assert_eq!(narrow.put(key, u32::from(key) + 1), PutOutcome::Inserted);
        }
        assert_eq!(narrow.remove(&20), RemoveOutcome::Removed);
        let mut wide = BoundedMap::<u16, u32, 16, Sorted<Inline>>::widened_map(
            &narrow,
            Clone::clone,
            Clone::clone,
        );
        assert_eq!(wide.put(25, 26), PutOutcome::Inserted);
        for key in [10u16, 25, 30, 40, 50, 60, 70] {
            assert_eq!(wide.get(&key), Some(&(u32::from(key) + 1)), "key {key}");
        }
        for absent in [0u16, 20, 35, 80] {
            assert_eq!(wide.get(&absent), None, "key {absent}");
        }
        assert!(wide.index.names_its_slots(wide.slots.taken()));
    }

    /// The sequence of `order_survives_any_sequence_of_puts_removes_and_clears`
    /// on `map`, empty and kept in the storage `S`. After each operation each
    /// key the model holds is held in a slot below the map's limit, which reads
    /// back its entry (docs/adr/0154, D2).
    fn any_sequence_keeps_the_order<S: MapStorage>(mut map: BoundedMap<u16, u32, ORDER_BOUND, S>) {
        const BOUND: usize = ORDER_BOUND;
        let mut model: heapless::Vec<(u16, u32), BOUND> = heapless::Vec::new();
        let mut random = Xorshift(0x9e37_79b9_7f4a_7c15);
        for step in 0..20_000u32 {
            let draw = random.draw();
            let key = (draw % 24) as u16;
            let value = (draw >> 32) as u32;
            match (draw >> 8) % 16 {
                0..=8 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model[at].1 = value;
                            PutOutcome::Replaced
                        }
                        None if model.len() == BOUND => PutOutcome::Full,
                        None => {
                            model.push((key, value)).expect("below the bound");
                            PutOutcome::Inserted
                        }
                    };
                    assert_eq!(map.put(key, value), expected, "step {step}");
                }
                9..=14 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model.remove(at);
                            RemoveOutcome::Removed
                        }
                        None => RemoveOutcome::Absent,
                    };
                    assert_eq!(map.remove(&key), expected, "step {step}");
                }
                _ => {
                    model.clear();
                    map.clear();
                }
            }
            assert_eq!(map.len(), model.len(), "step {step}");
            assert!(
                map.iter().map(|(k, v)| (*k, *v)).eq(model.iter().copied()),
                "step {step}"
            );
            for probe in 0..24u16 {
                let held = model.iter().find(|(k, _)| *k == probe).map(|(_, v)| v);
                assert_eq!(map.get(&probe), held, "step {step}, key {probe}");
            }
            for (key, value) in &model {
                let at = map.link_of(key).expect("a key the model holds");
                assert!(slot_number(at) < map.limit(), "step {step}");
                let held = map.slot(at).entry.as_ref().map(|(k, v)| (k, v));
                assert_eq!(held, Some((key, value)), "step {step}");
            }
            if let Some(cells) = map.index.occupied() {
                assert_eq!(cells, map.len(), "step {step}");
            }
            assert!(map.index.names_its_slots(map.slots.taken()), "step {step}");
        }
    }

    /// The cell of the index each key starts its probe at, for an index of
    /// `len` cells, under `seed`.
    fn home_of(seed: &MapSeed, key: u32, len: usize) -> usize {
        home(hash_of(seed, &key), len)
    }

    /// docs/adr/0108, D8: the hash is keyed. Keys chosen so that all of them
    /// start their probe at one cell under one seed are found all the same, and
    /// under another seed they start at many cells: a peer that does not know a
    /// map's seed cannot choose keys that make every lookup a scan.
    #[test]
    fn keys_chosen_to_collide_under_one_seed_spread_under_another() {
        const BOUND: usize = 16;
        let len = 2 * BOUND;
        let mut colliding: heapless::Vec<u32, 8> = heapless::Vec::new();
        let mut key = 0u32;
        while !colliding.is_full() {
            if home_of(&SEED, key, len) == 0 {
                colliding.push(key).expect("not full");
            }
            key += 1;
        }
        // Under the seed they were chosen for, one chain, and every key found.
        let mut flooded = BoundedMap::<u32, u32, BOUND, Inline>::with_seed(SEED);
        for (i, key) in colliding.iter().enumerate() {
            assert_eq!(flooded.put(*key, i as u32), PutOutcome::Inserted);
        }
        for (i, key) in colliding.iter().enumerate() {
            assert_eq!(flooded.get(key), Some(&(i as u32)));
        }
        // Under another seed, they spread.
        let mut cells: heapless::Vec<usize, 8> = colliding
            .iter()
            .map(|key| home_of(&OTHER_SEED, *key, len))
            .collect();
        cells.sort_unstable();
        let distinct = cells.windows(2).filter(|pair| pair[0] != pair[1]).count() + 1;
        assert!(distinct >= 3, "{cells:?}");
    }

    /// docs/adr/0108, D8 as amended 2026-12-09: a remove moves back the cells
    /// after its key's (Algorithm R) and leaves no tombstone. Keys whose probes
    /// start at the last cell of the index and at the first, so their run
    /// wraps past the end, are put and then removed in eight orders; after
    /// each remove every key left is found where its probe reaches it, every
    /// key taken out is absent, and the index names as many cells as the map
    /// holds entries, so no cell outlives its key. Turns red if a key is moved
    /// back past the cell its probe starts at, if one is left where a probe
    /// stops short of it, or if a removed key's cell is kept.
    #[test]
    fn a_remove_moves_back_the_cells_after_its_key_and_leaves_none_behind() {
        const BOUND: usize = 8;
        let len = 2 * BOUND;
        let mut keys: heapless::Vec<u32, BOUND> = heapless::Vec::new();
        let mut key = 0u32;
        while !keys.is_full() {
            let wanted = if keys.len() % 2 == 0 { len - 1 } else { 0 };
            if home_of(&OTHER_SEED, key, len) == wanted {
                keys.push(key).expect("not full");
            }
            key += 1;
        }
        // The `step`-th key a rotation removes: 3 is prime to the bound, so
        // each rotation removes every key once.
        let removed_at = |rotation: usize, step: usize| keys[(rotation + step * 3) % BOUND];
        for rotation in 0..BOUND {
            let mut map = BoundedMap::<u32, u32, BOUND, Inline>::with_seed(OTHER_SEED);
            for (value, key) in keys.iter().enumerate() {
                assert_eq!(map.put(*key, value as u32), PutOutcome::Inserted);
            }
            for step in 0..BOUND {
                let gone = removed_at(rotation, step);
                assert_eq!(
                    map.remove(&gone),
                    RemoveOutcome::Removed,
                    "rotation {rotation}, step {step}"
                );
                assert_eq!(
                    map.index.occupied(),
                    Some(map.len()),
                    "rotation {rotation}, step {step}"
                );
                assert!(
                    map.index.names_its_slots(map.slots.taken()),
                    "rotation {rotation}, step {step}: a key moved back keeps its cell"
                );
                for (value, key) in keys.iter().enumerate() {
                    let removed = (0..=step).any(|done| removed_at(rotation, done) == *key);
                    let held = (!removed).then_some(value as u32);
                    assert_eq!(
                        map.get(key).copied(),
                        held,
                        "rotation {rotation}, step {step}, key {key}"
                    );
                }
            }
            assert!(map.is_empty());
        }
    }

    /// docs/adr/0108, D8 as amended 2026-12-09: a clear empties the cell of
    /// each entry, the one its slot keeps, and reads no other. Keys whose
    /// probes start at the last cell of the index and at the first are put,
    /// every third is removed so that the keys after it move back, and the map
    /// is cleared, three times over, in each storage that keeps an index:
    /// afterwards no cell names a slot and no key is found. Turns red if a
    /// clear leaves a cell that names a slot, or if a key a remove moved back
    /// does not keep the cell it moved to, which the clear then misses.
    #[test]
    fn a_clear_empties_the_cell_of_each_entry_and_no_other() {
        const BOUND: usize = 8;
        fn check<S: MapStorage>(mut map: BoundedMap<u32, u32, BOUND, S>, keys: &[u32]) {
            for round in 0..3u32 {
                for (value, key) in keys.iter().enumerate() {
                    assert_eq!(
                        map.put(*key, value as u32),
                        PutOutcome::Inserted,
                        "round {round}, key {key}"
                    );
                }
                for key in keys.iter().step_by(3) {
                    assert_eq!(map.remove(key), RemoveOutcome::Removed, "round {round}");
                }
                assert!(
                    map.index.names_its_slots(map.slots.taken()),
                    "round {round}: each entry is named by the cell it keeps"
                );
                map.clear();
                assert!(map.is_empty(), "round {round}");
                assert_eq!(
                    map.index.occupied(),
                    Some(0),
                    "round {round}: a clear leaves no cell naming a slot"
                );
                for key in keys {
                    assert!(!map.contains_key(key), "round {round}, key {key}");
                }
            }
        }
        let len = 2 * BOUND;
        let mut keys: heapless::Vec<u32, BOUND> = heapless::Vec::new();
        let mut key = 0u32;
        while !keys.is_full() {
            let wanted = if keys.len() % 2 == 0 { len - 1 } else { 0 };
            if home_of(&SEED, key, len) == wanted {
                keys.push(key).expect("not full");
            }
            key += 1;
        }
        check(
            BoundedMap::<u32, u32, BOUND, Inline>::with_seed(SEED),
            &keys,
        );
        let mut slots: [LentIndexedSlot<u32, u32>; BOUND] = indexed_run();
        let mut cells = [LentCell::EMPTY; 2 * BOUND];
        check(
            BoundedMap::<u32, u32, BOUND, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("as many slots as the bound"),
            &keys,
        );
        #[cfg(feature = "alloc")]
        check(BoundedMap::<u32, u32, BOUND, Heap>::with_seed(SEED), &keys);
    }

    /// A set is the map whose entries carry no value: a key it holds is
    /// `Replaced` and stays where it was, one past the bound is `Full`, and a
    /// text set is probed by a text slice.
    #[test]
    fn a_set_holds_keys_in_the_order_they_were_first_put() {
        type Tag = SceString<8, Inline>;
        let tag = |text: &str| Tag::from_text(text).expect("fits");
        let mut tags = BoundedSet::<Tag, 3, Inline>::with_seed(SEED);
        assert_eq!(tags.put(tag("red")), PutOutcome::Inserted);
        assert_eq!(tags.put(tag("blue")), PutOutcome::Inserted);
        assert_eq!(tags.put(tag("red")), PutOutcome::Replaced);
        assert!(holds(&tags, "red"));
        assert_eq!(count(&tags), 2);
        assert_eq!(tags.remove("red"), RemoveOutcome::Removed);
        assert_eq!(tags.put(tag("red")), PutOutcome::Inserted);
        assert_eq!(tags.put(tag("green")), PutOutcome::Inserted);
        assert_eq!(tags.put(tag("pink")), PutOutcome::Full);
        assert!(tags.iter().map(Tag::as_str).eq(["blue", "red", "green"]));
        let mut at = tags.first();
        let mut walked = 0;
        while let Some(cursor) = at {
            assert!(holds(&tags, tags.key_at(cursor)));
            walked += 1;
            at = tags.next_after(cursor);
        }
        assert_eq!(walked, 3);
    }

    /// The reads an expression lowers to: `len`, `has`, `m[k]` and `m[k].f`.
    #[test]
    fn the_reads_of_an_expression_answer_what_the_map_holds() {
        let mut amounts = BoundedMap::<u32, i32, 3, Inline>::with_seed(SEED);
        assert_eq!(count(&amounts), 0);
        assert!(!holds(&amounts, &7));
        assert_eq!(value_cloned(&amounts, &7), None);
        assert_eq!(amounts.put(7, 5), PutOutcome::Inserted);
        assert_eq!(count(&amounts), 1);
        assert!(holds(&amounts, &7));
        assert!(holds(&amounts, &7u8));
        assert_eq!(value_cloned(&amounts, &7), Some(5));
        assert_eq!(value(&amounts, &7), Some(&5));
    }

    /// docs/adr/0108, D2: a map taken whole into a place of a larger bound, its
    /// texts into larger bounds, holds the same entries in the same order; a set
    /// likewise. A text lent where a map holds it compares with one held.
    #[test]
    fn a_map_copied_into_a_larger_bound_keeps_its_entries_in_order() {
        let word = |text: &str| SceString::<4, Inline>::from_text(text).expect("fits");
        let mut small = BoundedMap::<SceString<4, Inline>, u8, 2, Inline>::with_seed(SEED);
        assert_eq!(small.put(word("b"), 2), PutOutcome::Inserted);
        assert_eq!(small.put(word("a"), 1), PutOutcome::Inserted);
        let wide = BoundedMap::<SceString<8, Inline>, u8, 4, Inline>::widened_map(
            &small,
            SceString::<8, Inline>::widened,
            Clone::clone,
        );
        assert!(wide
            .iter()
            .map(|(k, v)| (k.as_str(), *v))
            .eq([("b", 2), ("a", 1)]));
        assert_eq!(wide.get("a"), Some(&1));
        let mut tags = BoundedSet::<u8, 2, Inline>::with_seed(SEED);
        assert_eq!(tags.put(9), PutOutcome::Inserted);
        assert_eq!(tags.put(3), PutOutcome::Inserted);
        let wider = BoundedSet::<u8, 5, Inline>::widened_map(&tags, Clone::clone);
        assert!(wider.iter().copied().eq([9, 3]));
        let lent = small.key_at(small.first().expect("an entry"));
        assert!(lent == word("b"));
        assert!(word("b") == lent);
        assert!(lent != SceString::<8, Inline>::from_text("a").expect("fits"));
    }

    /// The seeds of one machine's maps are drawn apart from one another and
    /// from the seed they are drawn from, and a seed is never formatted.
    #[test]
    fn the_seeds_of_a_machine_s_maps_are_drawn_apart() {
        let mut seeds = MapSeeds::new(SEED);
        let first = seeds.draw();
        let second = seeds.draw();
        assert_ne!(first, second);
        assert_ne!(first, SEED);
        assert_eq!(first, SEED.derive(0));
        let mut text: heapless::String<32> = heapless::String::new();
        core::fmt::write(&mut text, format_args!("{first:?}")).expect("fits");
        assert_eq!(text.as_str(), "MapSeed(..)");
    }

    /// docs/adr/0108, D6 item 2 and D8: a read the build proved held reads
    /// the value at its key, and a map an algorithm builds for itself is keyed
    /// by a seed drawn from the one it was lent, as a machine's maps are drawn
    /// from its seed.
    #[test]
    fn a_proven_read_reads_its_key_and_a_derived_seed_is_drawn_apart() {
        let mut map = BoundedMap::<u32, u64, 4, Inline>::with_seed(SEED);
        assert_eq!(map.put(7, 70), PutOutcome::Inserted);
        assert_eq!(*held(&map, &7u32), 70);
        assert_eq!(held_cloned(&map, &7u32), 70);
        assert_eq!(map.derived_seed(0), SEED.derive(0));
        assert_ne!(map.derived_seed(0), map.derived_seed(1));
        let set = BoundedSet::<u8, 2, Inline>::with_seed(OTHER_SEED);
        assert_eq!(set.derived_seed(3), OTHER_SEED.derive(3));
    }

    /// docs/adr/0108, D12 items 4 and 7: the empty value a map of maps puts at a
    /// key is keyed by the seed the map draws under the ordinal no machine's own
    /// map is numbered by, and a map held at that depth draws the next depth's
    /// the same way; the empty list a map of lists puts is the empty list
    /// whatever the seed.
    #[test]
    fn an_empty_value_put_at_a_key_is_keyed_by_the_inner_seed() {
        let mut regions = BoundedMap::<
            u32,
            BoundedMap<u8, BoundedSet<u8, 2, Inline>, 2, Inline>,
            3,
            Inline,
        >::with_seed(SEED);
        assert_eq!(regions.inner_seed(), SEED.derive(INNER_SEED_ORDINAL));
        assert_eq!(regions.inner_seed(), SEED.derive(u32::MAX));
        assert_ne!(regions.inner_seed(), SEED.derive(0));
        let inner_seed = regions.inner_seed();
        assert_eq!(
            regions.put(7, FromSeed::from_seed(inner_seed)),
            PutOutcome::Inserted
        );
        let faces = value_mut(&mut regions, &7u32).expect("held");
        assert_eq!(faces.derived_seed(0), inner_seed.derive(0));
        assert_eq!(faces.inner_seed(), inner_seed.derive(INNER_SEED_ORDINAL));
        let deeper = faces.inner_seed();
        assert_eq!(
            faces.put(1, FromSeed::from_seed(deeper)),
            PutOutcome::Inserted
        );
        assert_eq!(
            value(faces, &1u8).map(|kinds| kinds.derived_seed(0)),
            Some(deeper.derive(0))
        );
        let mut samples =
            BoundedMap::<u32, BoundedList<u16, 3, Inline>, 2, Inline>::with_seed(SEED);
        assert_eq!(
            samples.put(1, FromSeed::from_seed(samples.inner_seed())),
            PutOutcome::Inserted
        );
        assert_eq!(value(&samples, &1u32).map(|list| list.len()), Some(0));
    }

    /// A proven read of a key that is absent is no value: it panics, as a
    /// proven index past a list's end does.
    #[test]
    #[should_panic(expected = "a key the build proved held is absent from the map")]
    fn a_proven_read_of_an_absent_key_panics() {
        let map = BoundedMap::<u32, u64, 4, Inline>::with_seed(SEED);
        let _ = held(&map, &7u32);
    }

    /// An empty heap map built in a const context under the zero seed.
    #[cfg(feature = "alloc")]
    const ZEROED: BoundedMap<u32, u32, 4, Heap> = BoundedMap::with_seed(MapSeed::from_halves(0, 0));

    /// A `static` holding the heap map built in a const context.
    #[cfg(feature = "alloc")]
    static HELD: BoundedMap<u32, u32, 4, Heap> = ZEROED;

    /// A `static` holding a heap set built in a const context.
    #[cfg(feature = "alloc")]
    static HELD_SET: BoundedSet<u8, 4, Heap> = BoundedSet::with_seed(MapSeed::from_halves(0, 0));

    /// An empty inline map built in a const context under the zero seed, in
    /// every configuration of the crate's features.
    const ZEROED_INLINE: BoundedMap<u32, u32, 4, Inline> =
        BoundedMap::with_seed(MapSeed::from_halves(0, 0));

    /// A `static` holding an inline map built in a const context, which is
    /// inline whatever features the build turns on.
    static HELD_INLINE: BoundedMap<u32, u32, 4, Inline> =
        BoundedMap::with_seed(MapSeed::from_halves(0, 0));

    /// A `static` holding an inline set built in a const context.
    static HELD_INLINE_SET: BoundedSet<u8, 4, Inline> =
        BoundedSet::with_seed(MapSeed::from_halves(0, 0));

    /// The empty map a const context builds under the zero seed is zero in
    /// every field: no slot linked, none free, no entry counted,
    /// and every cell of its index empty, the link to no slot and the empty
    /// cell both being 0. In inline storage, under every configuration of the
    /// crate's features, its index is held whole and zero, so a `static`
    /// holding the map is all zero bytes, its inline slots uninitialised; a
    /// heap map built so is checked as it is.
    #[test]
    fn an_empty_map_built_in_a_const_context_is_zero() {
        #[cfg(feature = "alloc")]
        {
            let map = &HELD;
            assert_eq!((map.head, map.tail, map.free), (0, 0, 0));
            assert_eq!(map.live, 0);
            assert_eq!(map.seed, MapSeed::from_halves(0, 0));
            assert!(map.slots.is_empty());
            assert!((0..map.index.cells.cell_count()).all(|cell| map.index.cells.cell(cell) == 0));
            let set = &HELD_SET.0;
            assert_eq!((set.head, set.tail, set.free), (0, 0, 0));
            assert_eq!(set.live, 0);
            assert!(map.first().is_none() && map.iter().next().is_none());
        }

        let inline = &HELD_INLINE;
        assert_eq!((inline.head, inline.tail, inline.free), (0, 0, 0));
        assert_eq!(inline.live, 0);
        assert_eq!(inline.seed, MapSeed::from_halves(0, 0));
        assert!(inline.slots.taken().is_empty());
        assert_eq!(inline.index.cells.cell_count(), 8);
        assert_eq!(inline.index.cells, [[0u32; 4]; 2]);
        let inline_set = &HELD_INLINE_SET.0;
        assert_eq!(
            (inline_set.head, inline_set.tail, inline_set.free),
            (0, 0, 0)
        );
        assert_eq!(inline_set.live, 0);
        assert_eq!(inline_set.index.cells, [[0u32; 4]; 2]);
        assert!(inline.first().is_none() && HELD_INLINE_SET.iter().next().is_none());
    }

    /// The value `FromSeed::write_from_seed` writes under `seed` into a slot
    /// whose every byte was `0xA5` before: a field the write left alone holds
    /// that pattern, which no empty map, set or list holds.
    fn written_where_it_lives<M: FromSeed>(seed: MapSeed) -> M {
        let mut slot = core::mem::MaybeUninit::<M>::uninit();
        // SAFETY: the slot's own address, valid and aligned for an `M`, filled
        // with a pattern and then written once; `write_from_seed` wrote every
        // field of it, which the callers' reads then hold it to.
        unsafe {
            core::ptr::write_bytes(slot.as_mut_ptr(), 0xA5, 1);
            M::write_from_seed(slot.as_mut_ptr(), seed);
            slot.assume_init()
        }
    }

    /// docs/adr/0175, D2: a map, a set and a list written where they live
    /// (`BoundedMap::write_with_seed`, `FromSeed::write_from_seed`) are the
    /// values built by value under the same seed, every field written: no
    /// entry, no link, every cell of an inline index empty, the
    /// seed the one handed on, and room for the bound and no more.
    #[test]
    fn a_map_written_where_it_lives_is_the_map_built_under_its_seed() {
        let mut inline: BoundedMap<u32, u32, 4, Inline> = written_where_it_lives(SEED);
        assert_eq!(
            (inline.head, inline.tail, inline.free, inline.live),
            (0, 0, 0, 0)
        );
        assert_eq!(inline.index.cells, [[EMPTY; 4]; 2]);
        assert!(inline.slots.taken().is_empty());
        assert_eq!(
            inline.derived_seed(3),
            BoundedMap::<u32, u32, 4, Inline>::with_seed(SEED).derived_seed(3)
        );
        for key in 0..4u32 {
            assert_eq!(inline.put(key, key * 10), PutOutcome::Inserted);
        }
        assert_eq!(inline.put(9, 0), PutOutcome::Full);
        assert_eq!(inline.get(&2u32), Some(&20));

        let mut linear: BoundedMap<u32, u32, 4, Linear> = written_where_it_lives(SEED);
        assert_eq!(
            (linear.head, linear.tail, linear.free, linear.live),
            (0, 0, 0, 0)
        );
        for key in 0..4u32 {
            assert_eq!(linear.put(key, key * 10), PutOutcome::Inserted);
        }
        assert_eq!(linear, inline);

        let mut set: BoundedSet<u8, 2, Inline> = written_where_it_lives(SEED);
        assert!(set.is_empty());
        assert_eq!(set.put(7), PutOutcome::Inserted);
        assert_eq!(set.put(8), PutOutcome::Inserted);
        assert_eq!(set.put(9), PutOutcome::Full);
        assert_eq!(
            set.derived_seed(1),
            BoundedSet::<u8, 2, Inline>::with_seed(SEED).derived_seed(1)
        );

        let mut list: BoundedList<u16, 3, Inline> = written_where_it_lives(SEED);
        assert!(list.is_empty());
        assert_eq!(list.push(5), Ok(()));
        assert_eq!(list.as_slice(), &[5]);

        #[cfg(feature = "alloc")]
        {
            let mut heap: BoundedMap<u32, u32, 4, Heap> = written_where_it_lives(SEED);
            assert_eq!((heap.head, heap.tail, heap.free, heap.live), (0, 0, 0, 0));
            assert_eq!(heap.index.cells.cell_count(), 0);
            for key in 0..4u32 {
                assert_eq!(heap.put(key, key * 10), PutOutcome::Inserted);
            }
            assert_eq!(heap.put(9, 0), PutOutcome::Full);
            assert_eq!(heap, inline);
        }
    }

    /// docs/adr/0108, D4 "Storage" and D8 as amended 2026-12-09: an inline
    /// map holds its bound in itself, its index whole from the start and never
    /// grown, the slots reserved in the value, whatever features the build
    /// turns on; a heap map holds no cell until its first put, which allots
    /// its index whole, twice the bound, and no later put changes its length,
    /// so none builds it again.
    #[test]
    fn an_inline_map_holds_its_bound_in_itself_and_a_heap_map_allots_its_index_at_its_first_put() {
        const BOUND: usize = 16;
        let mut inline = BoundedMap::<u64, u64, BOUND, Inline>::with_seed(SEED);
        assert_eq!(inline.index.cells.cell_count(), 2 * BOUND);
        assert!(
            core::mem::size_of::<BoundedMap<u64, u64, BOUND, Inline>>()
                >= BOUND * core::mem::size_of::<Slot<u64, u64, u64, ()>>() + 2 * BOUND * 4
        );
        for key in 0..BOUND as u64 {
            assert_eq!(inline.put(key, key), PutOutcome::Inserted);
            assert_eq!(inline.index.cells.cell_count(), 2 * BOUND);
        }
        assert_eq!(inline.put(99, 0), PutOutcome::Full);
        #[cfg(feature = "alloc")]
        {
            let mut heap = BoundedMap::<u64, u64, BOUND, Heap>::with_seed(SEED);
            assert_eq!(heap.index.cells.cell_count(), 0);
            assert_eq!(heap.put(0, 0), PutOutcome::Inserted);
            assert_eq!(heap.index.cells.cell_count(), 2 * BOUND);
            for key in 1..BOUND as u64 {
                assert_eq!(heap.put(key, key), PutOutcome::Inserted);
                assert_eq!(heap.index.cells.cell_count(), 2 * BOUND);
            }
            assert_eq!(heap.put(99, 0), PutOutcome::Full);
            assert_eq!(heap.index.cells.cell_count(), 2 * BOUND);
            assert_eq!(heap, inline);
            heap.clear();
            assert_eq!(heap.index.cells.cell_count(), 2 * BOUND);
            assert_eq!(heap.index.occupied(), Some(0));
        }
    }

    /// docs/adr/0108, D2: a map is copied whole from one storage into another,
    /// its entries in its order, and two maps of different storages holding the
    /// same entries in one order are equal; a set likewise. A copy of an inline
    /// map is an inline map holding the same entries.
    #[test]
    fn a_map_crosses_between_storages_with_its_entries_in_order() {
        let mut inline = BoundedMap::<u32, u8, 4, Inline>::with_seed(SEED);
        assert_eq!(inline.put(9, 1), PutOutcome::Inserted);
        assert_eq!(inline.put(3, 2), PutOutcome::Inserted);
        assert_eq!(inline.put(9, 3), PutOutcome::Replaced);
        let default =
            BoundedMap::<u32, u8, 4, Inline>::widened_map(&inline, Clone::clone, Clone::clone);
        assert!(default.iter().map(|(k, v)| (*k, *v)).eq([(9, 3), (3, 2)]));
        assert!(default == inline && inline == default);
        assert_eq!(default.derived_seed(0), SEED.derive(0));
        let back =
            BoundedMap::<u32, u8, 4, Inline>::widened_map(&default, Clone::clone, Clone::clone);
        assert!(back == inline);
        let wide =
            BoundedMap::<u32, u8, 6, Inline>::widened_map(&inline, Clone::clone, Clone::clone);
        assert!(wide.iter().map(|(k, v)| (*k, *v)).eq([(9, 3), (3, 2)]));
        let mut other = BoundedMap::<u32, u8, 4, Inline>::with_seed(OTHER_SEED);
        assert_eq!(other.put(3, 2), PutOutcome::Inserted);
        assert_eq!(other.put(9, 3), PutOutcome::Inserted);
        assert!(other != inline, "the same entries in another order");
        let copy = inline.clone();
        assert_eq!(copy.index, inline.index);
        assert!(copy == inline);

        let mut tags = BoundedSet::<u8, 3, Inline>::with_seed(SEED);
        assert_eq!(tags.put(5), PutOutcome::Inserted);
        assert_eq!(tags.put(1), PutOutcome::Inserted);
        let wider = BoundedSet::<u8, 4, Inline>::widened_map(&tags, Clone::clone);
        assert!(wider.iter().copied().eq([5, 1]));
        let same = BoundedSet::<u8, 3, Inline>::widened_map(&tags, Clone::clone);
        assert!(same == tags && tags == same);
        let copied = tags.clone();
        assert!(copied.iter().copied().eq([5, 1]));
    }

    /// docs/adr/0108, D8: a map given another seed holds what it held. After
    /// `reseed` every key it held is found with its value and every other is
    /// absent, its order is the one before, each entry's hash is its key's
    /// under the new seed, and the index names the cells of its entries alone;
    /// puts and removes go on as before. A full map likewise, which still refuses one
    /// more key and still replaces one it holds; and a set.
    #[test]
    fn a_reseeded_map_holds_what_it_held_in_its_order() {
        let mut map = BoundedMap::<u32, u32, 8, Inline>::with_seed(SEED);
        for key in 0..6u32 {
            assert_eq!(map.put(key * 7, key), PutOutcome::Inserted);
        }
        assert_eq!(map.remove(&14), RemoveOutcome::Removed);
        assert_eq!(map.index.occupied(), Some(5));
        let before: heapless::Vec<(u32, u32), 8> = map.iter().map(|(k, v)| (*k, *v)).collect();
        map.reseed(OTHER_SEED);
        assert_eq!(map.seed, OTHER_SEED);
        assert_eq!(map.index.occupied(), Some(5));
        assert!(map.iter().map(|(k, v)| (*k, *v)).eq(before.iter().copied()));
        for (key, value) in &before {
            assert_eq!(map.get(key), Some(value), "key {key}");
        }
        for absent in [14u32, 1, 100] {
            assert!(!map.contains_key(&absent), "key {absent}");
        }
        let mut at = map.head;
        while at != NIL {
            let slot = map.slot(at);
            let (key, _) = slot.entry.as_ref().expect("a linked slot holds an entry");
            assert_eq!(slot.stamp.hash, hash_of(&OTHER_SEED, key));
            at = slot.next;
        }
        assert_eq!(map.put(14, 9), PutOutcome::Inserted);
        assert_eq!(map.remove(&0), RemoveOutcome::Removed);
        assert!(map
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(7, 1), (21, 3), (28, 4), (35, 5), (14, 9)]));

        let mut full = BoundedMap::<u32, u32, 4, Inline>::with_seed(SEED);
        for key in 0..4u32 {
            assert_eq!(full.put(key, key), PutOutcome::Inserted);
        }
        full.reseed(OTHER_SEED);
        for key in 0..4u32 {
            assert_eq!(full.get(&key), Some(&key), "key {key}");
        }
        assert_eq!(full.put(9, 9), PutOutcome::Full);
        assert_eq!(full.put(2, 20), PutOutcome::Replaced);
        assert!(full
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(0, 0), (1, 1), (2, 20), (3, 3)]));

        let mut tags = BoundedSet::<u8, 4, Inline>::with_seed(SEED);
        assert_eq!(tags.put(3), PutOutcome::Inserted);
        assert_eq!(tags.put(1), PutOutcome::Inserted);
        tags.reseed(OTHER_SEED);
        assert!(tags.contains_key(&3u8) && tags.contains_key(&1u8));
        assert!(!tags.contains_key(&2u8));
        assert!(tags.iter().copied().eq([3, 1]));
    }

    /// A map built in a const context under the zero seed and given `SEED`
    /// before its first put is the map built under `SEED`: each operation
    /// answers alike, the two hold the same entries in the same order, each key
    /// sits at the same cell of the index, and the seeds drawn from them are
    /// the same. A set likewise.
    #[test]
    fn an_empty_map_reseeded_is_the_map_built_under_that_seed() {
        let mut reseeded = ZEROED_INLINE;
        reseeded.reseed(SEED);
        let mut built = BoundedMap::<u32, u32, 4, Inline>::with_seed(SEED);
        for key in [5u32, 9, 2] {
            assert_eq!(reseeded.put(key, key + 1), built.put(key, key + 1));
        }
        assert_eq!(reseeded.remove(&9), built.remove(&9));
        assert_eq!(reseeded.put(11, 0), built.put(11, 0));
        assert_eq!(reseeded, built);
        assert_eq!(reseeded.derived_seed(0), built.derived_seed(0));
        assert_eq!(
            reseeded.index.cells.cell_count(),
            built.index.cells.cell_count()
        );
        assert!((0..built.index.cells.cell_count())
            .all(|cell| reseeded.index.cells.cell(cell) == built.index.cells.cell(cell)));
        for key in [5u32, 9, 2, 11, 0] {
            assert_eq!(reseeded.get(&key), built.get(&key), "key {key}");
        }

        let mut tags = HELD_INLINE_SET.clone();
        tags.reseed(SEED);
        assert_eq!(tags.put(4), PutOutcome::Inserted);
        assert!(tags.contains_key(&4u8));
        assert_eq!(tags.derived_seed(0), SEED.derive(0));
    }

    /// docs/adr/0108, D12 item 2: a value changed where the map holds it keeps
    /// its key's place. After writes through `get_mut` every entry is in the
    /// slot it was in and in the order it was in, the index, the links, the
    /// free slot and the counts are as they were, and only the values written
    /// are new; a key that is absent lends nothing. The slot a remove freed is
    /// still the one the next put takes. In every storage.
    #[test]
    fn a_value_changed_in_place_keeps_its_slot_and_its_place() {
        a_value_changed_in_place_keeps_its_slot(BoundedMap::<u16, u32, 6, Inline>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        a_value_changed_in_place_keeps_its_slot(BoundedMap::<u16, u32, 6, Heap>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        a_value_changed_in_place_keeps_its_slot(BoundedMap::<u16, u32, 6, Rows>::with_seed(SEED));
        a_value_changed_in_place_keeps_its_slot(BoundedMap::<u16, u32, 6, Linear>::with_seed(SEED));
        let mut slots: [LentSlot<u16, u32>; 6] = lent_run();
        a_value_changed_in_place_keeps_its_slot(
            BoundedMap::<u16, u32, 6, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
    }

    /// The writes of `a_value_changed_in_place_keeps_its_slot_and_its_place`
    /// on `map`, empty and kept in the storage `S`, whose index is copied to
    /// be compared.
    fn a_value_changed_in_place_keeps_its_slot<S: MapStorage>(mut map: BoundedMap<u16, u32, 6, S>)
    where
        <S as MapStorage>::Cells<6>: Clone,
    {
        const BOUND: usize = 6;
        let placed = |map: &BoundedMap<u16, u32, BOUND, S>| {
            let mut entries: heapless::Vec<(u16, u32, MapCursor<S::Generation>), BOUND> =
                heapless::Vec::new();
            let mut at = map.first();
            while let Some(cursor) = at {
                entries
                    .push((*map.key_at(cursor), *map.value_at(cursor), cursor))
                    .expect("within the bound");
                at = map.next_after(cursor);
            }
            entries
        };
        for key in 0..5u16 {
            assert_eq!(map.put(key, u32::from(key) * 10), PutOutcome::Inserted);
        }
        let freed = placed(&map)
            .iter()
            .find(|(key, _, _)| *key == 1)
            .map(|(_, _, cursor)| *cursor);
        assert_eq!(map.remove(&1u16), RemoveOutcome::Removed);
        let before = placed(&map);
        let links = (map.head, map.tail, map.free, map.live);
        let index = map.index.clone();

        *map.get_mut(&3u16).expect("held") = 333;
        // A key of another width that writes the same bytes is the same key.
        *map.get_mut(&0u8).expect("held by its bytes") += 1;
        assert!(map.get_mut(&1u16).is_none(), "a removed key lends nothing");
        assert!(map.get_mut(&9u16).is_none(), "an absent key lends nothing");

        let after = placed(&map);
        assert_eq!(after.len(), before.len());
        for ((key, old, cursor), (key_after, new, cursor_after)) in before.iter().zip(after.iter())
        {
            assert_eq!((key, cursor), (key_after, cursor_after), "key {key}");
            let expected = match *key {
                3 => 333,
                0 => *old + 1,
                _ => *old,
            };
            assert_eq!(*new, expected, "key {key}");
        }
        assert_eq!((map.head, map.tail, map.free, map.live), links);
        assert!(map.index == index, "the index is as it was");
        assert_eq!(map.get(&3u16), Some(&333));
        assert_eq!(map.put(7, 70), PutOutcome::Inserted);
        let last = placed(&map)
            .last()
            .map(|(key, _, cursor)| (*key, cursor.link));
        assert_eq!(last, freed.map(|cursor| (7, cursor.link)));
    }

    /// docs/adr/0108, D12 items 2 and 3: a place at a key the map does not hold
    /// is none, as the value at it is: `value_mut` answers `None` where
    /// `value` does, before the key is put and after it is removed, and leaves
    /// the map as it was; at a key the map holds, what is written through it
    /// is what `value` reads next.
    #[test]
    fn a_place_at_an_absent_key_is_none_as_its_value_is() {
        let mut amounts = BoundedMap::<u32, i32, 3, Inline>::with_seed(SEED);
        assert_eq!(value(&amounts, &7u32), None);
        assert_eq!(value_mut(&mut amounts, &7u32), None);
        assert!(amounts.is_empty());
        assert_eq!(amounts.put(7, 5), PutOutcome::Inserted);
        assert_eq!(amounts.put(9, 6), PutOutcome::Inserted);
        assert_eq!(amounts.remove(&9u32), RemoveOutcome::Removed);
        assert_eq!(value(&amounts, &9u32), None);
        assert_eq!(value_mut(&mut amounts, &9u32), None);
        assert_eq!(count(&amounts), 1);
        *value_mut(&mut amounts, &7u32).expect("held") = -3;
        assert_eq!(value(&amounts, &7u32), Some(&-3));
        assert_eq!(value_cloned(&amounts, &7u8), Some(-3));
        assert!(amounts.iter().map(|(k, v)| (*k, *v)).eq([(7, -3)]));
    }

    /// docs/adr/0108, D12: a map whose value is a map is a value like any
    /// other. A put into an inner map answers the inner map's outcome, `Full`
    /// when the inner map is full (item 5); a write at an outer key that is
    /// absent finds no place and makes no entry (item 3). A copy holds equal
    /// inner maps in their order and compares equal, and a write into the
    /// copy's inner map leaves the original's as it was; the same inner
    /// entries in another order are another value. An inner map keyed by the
    /// outer map's seed derived (item 7) draws its own seeds from that one. In
    /// every storage.
    #[test]
    fn a_map_of_maps_is_copied_whole_and_written_in_place() {
        a_map_of_maps_in::<Inline>();
        #[cfg(feature = "alloc")]
        a_map_of_maps_in::<Heap>();
        #[cfg(feature = "alloc")]
        a_map_of_maps_in::<Rows>();
        a_map_of_maps_in::<Linear>();
    }

    /// The map of maps of `a_map_of_maps_is_copied_whole_and_written_in_place`,
    /// both levels kept in the storage `S`.
    fn a_map_of_maps_in<S: MapStorage<Owned = S>>() {
        let faces_of = |regions: &BoundedMap<u32, BoundedMap<u8, u16, 2, S>, 3, S>, region: u32| {
            let mut faces: heapless::Vec<(u8, u16), 2> = heapless::Vec::new();
            for (face, weight) in regions.get(&region).into_iter().flatten() {
                faces
                    .push((*face, *weight))
                    .expect("within the inner bound");
            }
            faces
        };
        let mut regions = BoundedMap::<u32, BoundedMap<u8, u16, 2, S>, 3, S>::with_seed(SEED);
        let inner_seed = regions.derived_seed(1);
        assert_eq!(
            regions.put(7, BoundedMap::with_seed(inner_seed)),
            PutOutcome::Inserted
        );
        assert_eq!(
            regions.put(4, BoundedMap::with_seed(inner_seed)),
            PutOutcome::Inserted
        );
        let mut put = |region: u32, face: u8, weight: u16| {
            value_mut(&mut regions, &region).map(|faces| faces.put(face, weight))
        };
        assert_eq!(put(7, 9, 90), Some(PutOutcome::Inserted));
        assert_eq!(put(7, 2, 20), Some(PutOutcome::Inserted));
        assert_eq!(put(7, 5, 50), Some(PutOutcome::Full));
        assert_eq!(put(7, 9, 91), Some(PutOutcome::Replaced));
        assert_eq!(put(4, 9, 1), Some(PutOutcome::Inserted));
        assert_eq!(put(8, 1, 1), None);
        assert_eq!(regions.len(), 2);
        assert!(!regions.contains_key(&8u32));
        assert!(regions.iter().map(|(region, _)| *region).eq([7, 4]));
        assert_eq!(faces_of(&regions, 7).as_slice(), &[(9, 91), (2, 20)]);
        assert_eq!(faces_of(&regions, 4).as_slice(), &[(9, 1)]);

        let copy = regions.clone();
        assert_eq!(copy, regions);
        assert_eq!(faces_of(&copy, 7).as_slice(), &[(9, 91), (2, 20)]);
        let mut changed = regions.clone();
        assert_eq!(
            changed.get_mut(&7u32).map(|faces| faces.remove(&9u8)),
            Some(RemoveOutcome::Removed)
        );
        assert_ne!(changed, regions);
        assert_eq!(faces_of(&changed, 7).as_slice(), &[(2, 20)]);
        assert_eq!(faces_of(&regions, 7).as_slice(), &[(9, 91), (2, 20)]);
        let mut reordered = regions.clone();
        let faces = reordered.get_mut(&7u32).expect("held");
        assert_eq!(faces.remove(&9u8), RemoveOutcome::Removed);
        assert_eq!(faces.put(9, 91), PutOutcome::Inserted);
        assert_ne!(reordered, regions);

        assert_eq!(
            regions.get(&7u32).map(|faces| faces.derived_seed(0)),
            Some(inner_seed.derive(0))
        );
    }

    /// docs/adr/0108, D8 and D12 item 7: a seed is derived as the C11 lane's
    /// `sce_map_seed_derive` derives it, two SipHash-1-3 values under the seed,
    /// of a side byte (0, then 1) followed by the ordinal's four little-endian
    /// bytes, so an inner map is keyed from its outer map's seed alike on every
    /// lane. The halves are the function's values under `SEED`, the seed the
    /// C11 lane's own map tests start their maps with.
    #[test]
    fn a_derived_seed_is_the_one_every_lane_derives() {
        assert_eq!(
            SEED.derive(0),
            MapSeed::from_halves(0xbe0c_97ec_4d02_272d, 0xac1c_1e65_c25b_faa3)
        );
        assert_eq!(
            SEED.derive(1),
            MapSeed::from_halves(0xbbf2_e616_ed4f_55e8, 0xc818_9588_b142_684c)
        );
    }

    /// The bound of the maps `answers_as_inline` runs.
    const ANSWER_BOUND: usize = 5;

    /// One sequence of puts, replaces, removes, writes in place and clears,
    /// run on `other` and on an [`Inline`] map built empty beside it: each
    /// operation answers alike, a put the same slot; after each the two maps
    /// are equal both ways, walk their entries in one order, hold each entry at
    /// the same position, and find, miss and place the same keys. Answers the
    /// inline map as the sequence left it.
    fn answers_as_inline<S: MapStorage>(
        other: &mut BoundedMap<u16, u32, ANSWER_BOUND, S>,
    ) -> BoundedMap<u16, u32, ANSWER_BOUND, Inline> {
        let mut inline = BoundedMap::<u16, u32, ANSWER_BOUND, Inline>::with_seed(SEED);
        let mut random = Xorshift(0x2545_f491_4f6c_dd1d);
        for step in 0..5_000u32 {
            let draw = random.draw();
            let key = (draw % 9) as u16;
            let value = (draw >> 32) as u32;
            match (draw >> 8) % 16 {
                0..=7 => {
                    assert_eq!(other.put(key, value), inline.put(key, value), "step {step}");
                }
                8..=11 => {
                    assert_eq!(other.remove(&key), inline.remove(&key), "step {step}");
                }
                12..=14 => {
                    let write = |held: &mut u32| {
                        *held = held.wrapping_add(value);
                        *held
                    };
                    let written = other.get_mut(&key).map(write);
                    assert_eq!(written, inline.get_mut(&key).map(write), "step {step}");
                }
                _ => {
                    other.clear();
                    inline.clear();
                }
            }
            assert!(*other == inline, "step {step}: equal one way");
            assert!(inline == *other, "step {step}: equal the other way");
            assert!(other.iter().eq(inline.iter()), "step {step}");
            let mut at = (other.first(), inline.first());
            while let (Some(here), Some(there)) = at {
                assert_eq!(here.link, there.link, "step {step}");
                assert_eq!(other.key_at(here), inline.key_at(there), "step {step}");
                assert_eq!(other.value_at(here), inline.value_at(there), "step {step}");
                at = (other.next_after(here), inline.next_after(there));
            }
            assert!(at.0.is_none() && at.1.is_none(), "step {step}");
            for probe in 0..9u16 {
                assert_eq!(
                    other.get(&probe),
                    inline.get(&probe),
                    "step {step}, key {probe}"
                );
                assert_eq!(
                    other.link_of(&probe),
                    inline.link_of(&probe),
                    "step {step}, key {probe}"
                );
            }
        }
        inline
    }

    /// docs/adr/0108, D4 "Storage": a map with no index answers every
    /// operation as a map with one does. One sequence of puts, replaces,
    /// removes, writes in place and clears, run on a [`Linear`] and an
    /// [`Inline`] map, answers alike at every step ([`answers_as_inline`]).
    /// Each copies into the other's storage and back as the same map, and two
    /// sets likewise.
    #[test]
    fn a_linear_map_answers_as_an_inline_map_does() {
        const BOUND: usize = ANSWER_BOUND;
        let mut linear = BoundedMap::<u16, u32, BOUND, Linear>::new();
        let inline = answers_as_inline(&mut linear);
        let crossed =
            BoundedMap::<u16, u32, BOUND, Inline>::widened_map(&linear, Clone::clone, Clone::clone);
        assert!(crossed == inline);
        let back = BoundedMap::<u16, u32, BOUND, Linear>::widened_map(
            &crossed,
            Clone::clone,
            Clone::clone,
        );
        assert!(back == linear);

        let mut linear_tags = BoundedSet::<u8, 3, Linear>::default();
        let mut inline_tags = BoundedSet::<u8, 3, Inline>::with_seed(SEED);
        for key in [4u8, 1, 4, 7, 2, 1] {
            assert_eq!(linear_tags.put(key), inline_tags.put(key), "key {key}");
        }
        assert_eq!(linear_tags.remove(&4u8), inline_tags.remove(&4u8));
        assert_eq!(linear_tags.put(9), inline_tags.put(9));
        assert!(linear_tags == inline_tags && inline_tags == linear_tags);
        assert!(linear_tags.iter().copied().eq([1, 7, 9]));
    }

    /// A `static` holding a map with no index, built by its `new`, which names
    /// no seed.
    static HELD_LINEAR: BoundedMap<u64, u32, 4, Linear> = BoundedMap::<u64, u32, 4, Linear>::new();

    /// A `static` holding a set with no index, built by its `new`.
    static HELD_LINEAR_SET: BoundedSet<u8, 4, Linear> = BoundedSet::<u8, 4, Linear>::new();

    /// docs/adr/0108, D4 "Storage": an empty map with no index is zero in every
    /// field, so a `static` holding it is all zero bytes, its slots
    /// uninitialised, under every configuration of the crate's features; it
    /// holds nothing for an index and its slots keep no hash, so it is smaller
    /// than an inline map of the same bound. Built under a seed, it is the
    /// same empty map but for the seed it hands on.
    #[test]
    fn an_empty_linear_map_is_zero_and_holds_no_index() {
        let map = &HELD_LINEAR;
        assert_eq!((map.head, map.tail, map.free, map.live), (0, 0, 0, 0));
        assert_eq!(map.seed, MapSeed::from_halves(0, 0));
        assert!(map.slots.taken().is_empty());
        assert!(map.first().is_none() && map.iter().next().is_none());
        let set = &HELD_LINEAR_SET.0;
        assert_eq!((set.head, set.tail, set.free, set.live), (0, 0, 0, 0));
        assert_eq!(set.seed, MapSeed::from_halves(0, 0));
        assert!(set.slots.taken().is_empty());

        assert_eq!(core::mem::size_of::<Scan>(), 0);
        assert_eq!(core::mem::size_of_val(&map.index), 0);
        assert!(
            core::mem::size_of::<Slot<u64, u32, (), ()>>()
                < core::mem::size_of::<Slot<u64, u32, u64, ()>>()
        );
        assert!(
            core::mem::size_of::<BoundedMap<u64, u32, 4, Linear>>()
                < core::mem::size_of::<BoundedMap<u64, u32, 4, Inline>>()
        );

        let seeded = BoundedMap::<u64, u32, 4, Linear>::with_seed(SEED);
        assert_eq!(
            (seeded.head, seeded.tail, seeded.free, seeded.live),
            (0, 0, 0, 0)
        );
        assert_eq!(seeded.derived_seed(0), SEED.derive(0));
        assert!(seeded == *map);
        let defaulted = BoundedMap::<u64, u32, 4, Linear>::default();
        assert_eq!(defaulted.seed, MapSeed::from_halves(0, 0));
        assert!(defaulted == *map);
    }

    /// A key that counts how many times its atom is read ([`MapKey`]),
    /// whatever reads it: a hash, or a comparison with another key.
    struct Watched<'c> {
        key: u32,
        reads: &'c core::cell::Cell<u32>,
    }

    impl MapKey for Watched<'_> {
        const ATOMS: usize = 1;
        fn atom(&self, at: usize) -> KeyAtom<'_> {
            self.reads.set(self.reads.get() + 1);
            self.key.atom(at)
        }
    }

    /// docs/adr/0108, D4 "Storage": a map with no index hashes no key. A key's
    /// atom is read for a [`Linear`] map only to be compared with a key the
    /// map holds, so an empty one is read, written in place, removed from and
    /// put into without an atom read once, and a reseed of one that holds keys
    /// reads none; an [`Inline`] map, which hashes each key it is handed, reads
    /// the key's atom on each of the same operations.
    #[test]
    fn a_linear_map_hashes_no_key() {
        let reads = core::cell::Cell::new(0u32);
        let counter = &reads;
        let watched = move |key: u32| Watched {
            key,
            reads: counter,
        };

        let mut linear: BoundedMap<Watched<'_>, u8, 3, Linear> = BoundedMap::with_seed(SEED);
        assert!(linear.get(&watched(1)).is_none());
        assert!(!linear.contains_key(&watched(1)));
        assert!(linear.get_mut(&watched(1)).is_none());
        assert_eq!(linear.remove(&watched(1)), RemoveOutcome::Absent);
        assert_eq!(linear.put(watched(1), 10), PutOutcome::Inserted);
        assert_eq!(
            reads.get(),
            0,
            "an empty map compares no key and hashes none"
        );
        assert_eq!(linear.put(watched(2), 20), PutOutcome::Inserted);
        assert_eq!(linear.put(watched(3), 30), PutOutcome::Inserted);
        reads.set(0);
        linear.reseed(OTHER_SEED);
        assert_eq!(reads.get(), 0, "a reseed hashes no key");
        assert_eq!(linear.get(&watched(3)), Some(&30));
        assert!(reads.get() > 0, "a lookup compares the key with those held");

        let mut inline: BoundedMap<Watched<'_>, u8, 3, Inline> = BoundedMap::with_seed(SEED);
        reads.set(0);
        assert!(inline.get(&watched(1)).is_none());
        assert_eq!(reads.get(), 1, "an inline map hashes the key it looks up");
        assert_eq!(inline.put(watched(1), 10), PutOutcome::Inserted);
        assert_eq!(inline.put(watched(2), 20), PutOutcome::Inserted);
        reads.set(0);
        inline.reseed(OTHER_SEED);
        assert_eq!(
            reads.get(),
            2,
            "an inline map hashes each key it holds again"
        );
    }

    /// docs/adr/0154, D1: a map its host lends as many slots as its bound
    /// answers every operation as an inline map does, in both lent storages
    /// ([`answers_as_inline`]): alike at every step, each entry at the same
    /// position and the same slot. Copied into its owned storage it is equal to
    /// both, each entry at the slot it held, and a write into the copy leaves
    /// the lent map as it was.
    #[test]
    fn a_lent_map_answers_as_an_inline_map_does() {
        let mut slots: [LentSlot<u16, u32>; ANSWER_BOUND] = lent_run();
        let mut lent = BoundedMap::<u16, u32, ANSWER_BOUND, Lent<'_>>::over(SEED, &mut slots)
            .expect("as many slots as the bound");
        assert_eq!(lent.limit(), ANSWER_BOUND);
        let inline = answers_as_inline(&mut lent);
        let mut copy: BoundedMap<u16, u32, ANSWER_BOUND, Linear> = lent.to_owned_storage();
        assert!(copy == lent && copy == inline);
        for (key, _) in inline.iter() {
            assert_eq!(copy.link_of(key), lent.link_of(key), "key {key}");
        }
        copy.clear();
        assert!(lent == inline);

        let mut slots: [LentIndexedSlot<u16, u32>; ANSWER_BOUND] = indexed_run();
        let mut cells = [LentCell::EMPTY; 2 * ANSWER_BOUND];
        let mut indexed = BoundedMap::<u16, u32, ANSWER_BOUND, LentIndexed<'_>>::over(
            SEED, &mut slots, &mut cells,
        )
        .expect("as many slots as the bound");
        let inline = answers_as_inline(&mut indexed);
        let mut copy: BoundedMap<u16, u32, ANSWER_BOUND, Inline> = indexed.to_owned_storage();
        assert!(copy == indexed && copy == inline);
        for (key, _) in inline.iter() {
            assert_eq!(copy.link_of(key), indexed.link_of(key), "key {key}");
            assert_eq!(copy.get(key), indexed.get(key), "key {key}");
        }
        copy.clear();
        assert!(indexed == inline);
    }

    /// docs/adr/0154, D1: a map lent fewer slots than its bound holds as many
    /// entries as it was lent, its limit. One more absent key is `Full` and
    /// leaves the map as it was, a key it holds is still replaced, and the slot
    /// a remove freed takes the next key; every slot it answers is below the
    /// limit. In both lent storages, the indexed one lent more cells than it
    /// needs.
    #[test]
    fn a_lent_map_holds_as_many_entries_as_it_was_lent() {
        let mut slots: [LentSlot<u32, u32>; 3] = lent_run();
        holds_its_limit(
            BoundedMap::<u32, u32, 8, Lent<'_>>::over(SEED, &mut slots).expect("3 within 8"),
        );
        let mut slots: [LentIndexedSlot<u32, u32>; 3] = indexed_run();
        let mut cells = [LentCell::EMPTY; 7];
        holds_its_limit(
            BoundedMap::<u32, u32, 8, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("3 within 8"),
        );
    }

    /// The puts of `a_lent_map_holds_as_many_entries_as_it_was_lent` on `map`,
    /// empty, bounded by 8 and lent 3 slots.
    fn holds_its_limit<S: MapStorage<Generation = u64>>(mut map: BoundedMap<u32, u32, 8, S>) {
        assert_eq!(map.limit(), 3);
        assert_eq!(BoundedMap::<u32, u32, 8, S>::CAPACITY, 8);
        for key in 0..3u32 {
            let (outcome, slot) = map.put_slot(key, key * 10);
            assert_eq!(outcome, PutOutcome::Inserted);
            assert_eq!(slot.map(|slot| slot.slot), Some(key));
        }
        assert_eq!(map.put_slot(9, 90), (PutOutcome::Full, None));
        assert!(map
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(0, 0), (1, 10), (2, 20)]));
        assert_eq!(map.put(1, 11), PutOutcome::Replaced);
        assert_eq!(map.remove(&0u32), RemoveOutcome::Removed);
        let (outcome, slot) = map.put_slot(9, 90);
        assert_eq!(outcome, PutOutcome::Inserted);
        assert_eq!(slot.map(|slot| slot.slot), Some(0));
        assert_eq!(map.put(10, 100), PutOutcome::Full);
        assert!(map
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(1, 11), (2, 20), (9, 90)]));
        for key in [1u32, 2, 9] {
            let slot = map.slot_of(&key).expect("held");
            assert!((slot.slot as usize) < map.limit(), "key {key}");
        }
        assert_eq!(map.get(&10u32), None);
    }

    /// docs/adr/0154, D1: a map lent no slot borrows no byte and holds nothing:
    /// a put of any key is `Full`, every read misses, and a clear leaves it so.
    /// The value of a lent map holds no slot, so it is as large whatever its
    /// bound, and smaller than four inline slots; a map in lent storage built
    /// by `with_seed` is the map lent no slot. In both lent storages.
    #[test]
    fn a_map_lent_no_slot_borrows_no_byte_and_holds_nothing() {
        let mut none: [LentSlot<u64, u64>; 0] = [];
        holds_nothing(
            &mut BoundedMap::<u64, u64, 4096, Lent<'_>>::over(SEED, &mut none)
                .expect("no slot is within any bound"),
        );
        let mut none: [LentIndexedSlot<u64, u64>; 0] = [];
        let mut cells: [LentCell; 0] = [];
        holds_nothing(
            &mut BoundedMap::<u64, u64, 4096, LentIndexed<'_>>::over(SEED, &mut none, &mut cells)
                .expect("no slot is within any bound"),
        );
        holds_nothing(&mut BoundedMap::<u64, u64, 4096, Lent<'static>>::with_seed(
            SEED,
        ));
        holds_nothing(&mut BoundedMap::<u64, u64, 4096, LentIndexed<'static>>::with_seed(SEED));
        assert_eq!(
            core::mem::size_of::<BoundedMap<u64, u64, 4096, Lent<'static>>>(),
            core::mem::size_of::<BoundedMap<u64, u64, 1, Lent<'static>>>()
        );
        assert_eq!(
            core::mem::size_of::<BoundedMap<u64, u64, 4096, LentIndexed<'static>>>(),
            core::mem::size_of::<BoundedMap<u64, u64, 1, LentIndexed<'static>>>()
        );
        assert!(
            core::mem::size_of::<BoundedMap<u64, u64, 4096, LentIndexed<'static>>>()
                < 4 * core::mem::size_of::<Slot<u64, u64, u64, ()>>()
        );
        assert_eq!(core::mem::size_of::<[LentSlot<u64, u64>; 0]>(), 0);
    }

    /// The operations of `a_map_lent_no_slot_borrows_no_byte_and_holds_nothing`
    /// on `map`, lent no slot.
    fn holds_nothing<S: MapStorage<Generation = u64>>(map: &mut BoundedMap<u64, u64, 4096, S>) {
        assert_eq!(map.limit(), 0);
        assert_eq!(map.put_slot(1, 1), (PutOutcome::Full, None));
        assert_eq!(map.get(&1u64), None);
        assert_eq!(map.remove(&1u64), RemoveOutcome::Absent);
        assert_eq!(map.slot_of(&1u64), None);
        assert_eq!(map.at_slot(SlotIndex::new(0, 0)), None);
        assert!(map.is_empty() && map.first().is_none());
        map.clear();
        assert_eq!(map.put(2, 2), PutOutcome::Full);
        assert!(map.is_empty());
    }

    /// docs/adr/0154, D1: the type holds the bound and the run the limit, so a
    /// run of more slots than the bound is refused where the map is built, as
    /// is a run of index cells shorter than twice the slots; a run of as many
    /// slots as the bound is taken, and of more cells than the index needs,
    /// whose first twice the slots it keeps. The refusal names the counts.
    #[test]
    fn a_run_past_the_bound_or_an_index_short_of_its_slots_is_refused() {
        let mut five: [LentSlot<u8, u8>; 5] = lent_run();
        assert_eq!(
            BoundedMap::<u8, u8, 4, Lent<'_>>::over(SEED, &mut five).err(),
            Some(LendRefused::PastBound { lent: 5, bound: 4 })
        );
        let mut four: [LentSlot<u8, u8>; 4] = lent_run();
        let lent = BoundedMap::<u8, u8, 4, Lent<'_>>::over(SEED, &mut four)
            .expect("as many slots as the bound");
        assert_eq!(lent.limit(), 4);

        let mut past: [LentIndexedSlot<u8, u8>; 5] = indexed_run();
        let mut cells = [LentCell::EMPTY; 10];
        assert_eq!(
            BoundedMap::<u8, u8, 4, LentIndexed<'_>>::over(SEED, &mut past, &mut cells).err(),
            Some(LendRefused::PastBound { lent: 5, bound: 4 })
        );
        let mut slots: [LentIndexedSlot<u8, u8>; 3] = indexed_run();
        let mut short = [LentCell::EMPTY; 5];
        assert_eq!(
            BoundedMap::<u8, u8, 4, LentIndexed<'_>>::over(SEED, &mut slots, &mut short).err(),
            Some(LendRefused::IndexShort {
                cells: 5,
                needed: 6
            })
        );
        let mut enough = [LentCell::EMPTY; 9];
        let indexed = BoundedMap::<u8, u8, 4, LentIndexed<'_>>::over(SEED, &mut slots, &mut enough)
            .expect("six of nine cells");
        assert_eq!(indexed.limit(), 3);
        assert_eq!(indexed.index.cells.cell_count(), 6);

        let mut text: heapless::String<64> = heapless::String::new();
        core::fmt::write(
            &mut text,
            format_args!(
                "{}",
                LendRefused::IndexShort {
                    cells: 5,
                    needed: 6
                }
            ),
        )
        .expect("fits");
        assert_eq!(
            text.as_str(),
            "5 index cells lent where the slots lent need 6"
        );
    }

    /// docs/adr/0154, D2, and docs/adr/0108, D8: an entry keeps its slot from
    /// the put that inserts it to the remove that takes it out. Other keys put
    /// and removed, its value replaced and written in place, and a reseed leave
    /// it where it was; the slot reads back the entry, by `at_slot` and by the
    /// position a walk reads it at, and a replace answers the slot the key
    /// stands in. In every storage.
    #[test]
    fn an_entry_keeps_its_slot_until_it_is_removed() {
        let mut slots: [LentSlot<u32, u32>; 6] = lent_run();
        stays_in_its_slot(
            BoundedMap::<u32, u32, 6, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u32, u32>; 6] = indexed_run();
        let mut cells = [LentCell::EMPTY; 12];
        stays_in_its_slot(
            BoundedMap::<u32, u32, 6, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("as many slots as the bound"),
        );
    }

    /// The operations of `an_entry_keeps_its_slot_until_it_is_removed` on
    /// `map`, empty.
    fn stays_in_its_slot<S: MapStorage<Generation = u64>>(mut map: BoundedMap<u32, u32, 6, S>) {
        let (outcome, kept) = map.put_slot(7, 70);
        assert_eq!(outcome, PutOutcome::Inserted);
        let kept = kept.expect("an empty map takes a key");
        assert_eq!(kept, SlotIndex::new(0, 0));
        for key in 0..4u32 {
            assert_eq!(map.put(key, key), PutOutcome::Inserted);
        }
        assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
        assert_eq!(map.remove(&3u32), RemoveOutcome::Removed);
        assert_eq!(map.put(10, 0), PutOutcome::Inserted);
        assert_eq!(map.put_slot(7, 71), (PutOutcome::Replaced, Some(kept)));
        *map.get_mut(&7u32).expect("held") += 1;
        map.reseed(OTHER_SEED);
        assert_eq!(map.slot_of(&7u32), Some(kept));
        assert_eq!(map.at_slot(kept), Some((&7, &72)));
        let mut at = map.first();
        let mut walked = None;
        while let Some(cursor) = at {
            if *map.key_at(cursor) == 7 {
                walked = Some(cursor.slot());
            }
            at = map.next_after(cursor);
        }
        assert_eq!(walked, Some(kept));
    }

    /// docs/adr/0154, D2: a slot freed moves its generation, so a [`MapSlot`]
    /// read for an entry that was removed reads nothing, though the slot holds
    /// another entry since, whose own number is the old one's with the next
    /// generation. A clear frees every slot, no number of an entry it held
    /// reads anything, and the next put takes the first slot; a number of no
    /// slot the map took reads nothing. In every storage.
    #[test]
    fn a_slot_taken_again_does_not_answer_its_old_number() {
        let mut slots: [LentSlot<u32, u32>; 4] = lent_run();
        answers_none_to_an_old_number(
            BoundedMap::<u32, u32, 4, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u32, u32>; 4] = indexed_run();
        let mut cells = [LentCell::EMPTY; 8];
        answers_none_to_an_old_number(
            BoundedMap::<u32, u32, 4, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("as many slots as the bound"),
        );
    }

    /// The operations of `a_slot_taken_again_does_not_answer_its_old_number`
    /// on `map`, empty.
    fn answers_none_to_an_old_number<S: MapStorage<Generation = u64>>(
        mut map: BoundedMap<u32, u32, 4, S>,
    ) {
        let first = map.put_slot(1, 10).1.expect("room");
        let second = map.put_slot(2, 20).1.expect("room");
        assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
        assert_eq!(map.at_slot(first), None);
        let again = map.put_slot(3, 30).1.expect("room");
        assert_eq!(again.slot, first.slot);
        assert_eq!(again.generation, first.generation + 1);
        assert_eq!(map.at_slot(first), None);
        assert_eq!(map.at_slot(again), Some((&3, &30)));
        assert_eq!(map.at_slot(second), Some((&2, &20)));
        assert_eq!(map.first().map(MapCursor::<u64>::slot), Some(second));
        map.clear();
        assert_eq!(map.at_slot(second), None);
        assert_eq!(map.at_slot(again), None);
        let after = map.put_slot(4, 40).1.expect("room");
        assert_eq!(after.slot, 0);
        assert_ne!(after, again);
        assert_eq!(map.at_slot(after), Some((&4, &40)));
        assert_eq!(map.at_slot(SlotIndex::new(3, 0)), None);
        assert_eq!(map.at_slot(SlotIndex::new(u32::MAX, 0)), None);
        assert_eq!(map.at_slot(SlotIndex::NONE), None);
    }

    /// docs/adr/0154, D2: a position read before its entry was removed names
    /// no entry once another entry takes the slot, as a position read before
    /// any write of a map is no position of the map after it: it panics, where
    /// it would read the other entry, the slot's generation having moved.
    #[test]
    #[should_panic(expected = "a map position names no entry")]
    fn a_position_read_before_its_slot_was_taken_again_names_no_entry() {
        let mut slots: [LentSlot<u32, u32>; 2] = lent_run();
        let mut map =
            BoundedMap::<u32, u32, 2, Lent<'_>>::over(SEED, &mut slots).expect("within the bound");
        assert_eq!(map.put(1, 10), PutOutcome::Inserted);
        let stale = map.first().expect("an entry");
        assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
        assert_eq!(map.put(2, 20), PutOutcome::Inserted);
        let _ = map.key_at(stale);
    }

    /// docs/adr/0154, D2 as amended on acceptance: a slot whose generation
    /// would reach the retired one is retired when it is freed, by a remove or
    /// by a clear, and no put takes it again. It counts as taken toward the
    /// limit, so a map lent two slots, one of them retired, holds one entry and
    /// answers `Full` for a second; a number of either generation the retired
    /// slot had reads nothing, and the slot the map can still take moves on as
    /// before. In both lent storages. (A slot reaches the last generation here
    /// by the test writing it, where a map would need 2^64 - 1 frees of it.)
    #[test]
    fn a_slot_whose_generation_would_wrap_is_retired_and_never_taken_again() {
        let mut slots: [LentSlot<u32, u32>; 2] = lent_run();
        retires_at_the_last_generation(
            BoundedMap::<u32, u32, 2, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u32, u32>; 2] = indexed_run();
        let mut cells = [LentCell::EMPTY; 4];
        retires_at_the_last_generation(
            BoundedMap::<u32, u32, 2, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("as many slots as the bound"),
        );
    }

    /// The operations of
    /// `a_slot_whose_generation_would_wrap_is_retired_and_never_taken_again` on
    /// `map`, empty and lent two slots.
    fn retires_at_the_last_generation<S: MapStorage<Generation = u64>>(
        mut map: BoundedMap<u32, u32, 2, S>,
    ) {
        let last = SlotIndex::RETIRED - 1;
        let first = map.put_slot(1, 10).1.expect("room");
        assert_eq!(first, SlotIndex::new(0, 0));
        map.slots.taken_mut()[0].generation = last;
        let held = map.slot_of(&1u32).expect("held");
        assert_eq!(held, SlotIndex::new(0, last));
        assert_eq!(map.at_slot(first), None);
        assert_eq!(map.put(2, 20), PutOutcome::Inserted);
        assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
        assert_eq!(map.slots.taken()[0].generation, SlotIndex::RETIRED);
        assert_eq!(map.at_slot(held), None);
        assert_eq!(map.at_slot(SlotIndex::new(0, SlotIndex::RETIRED)), None);
        assert_eq!(map.put_slot(3, 30), (PutOutcome::Full, None));
        assert_eq!((map.len(), map.limit()), (1, 2));
        assert_eq!(map.remove(&2u32), RemoveOutcome::Removed);
        assert_eq!(map.put_slot(3, 30).1, Some(SlotIndex::new(1, 1)));
        assert_eq!(map.put(4, 40), PutOutcome::Full);
        map.clear();
        assert_eq!(map.slots.taken()[0].generation, SlotIndex::RETIRED);
        assert_eq!(map.put_slot(5, 50).1, Some(SlotIndex::new(1, 2)));
        assert_eq!(map.put(6, 60), PutOutcome::Full);
        assert!(map.iter().map(|(k, v)| (*k, *v)).eq([(5, 50)]));
        // A slot that holds an entry at the last generation is retired by a
        // clear as by a remove: then the map takes nothing at all.
        map.slots.taken_mut()[1].generation = last;
        map.clear();
        assert_eq!(map.slots.taken()[1].generation, SlotIndex::RETIRED);
        assert_eq!(map.put_slot(7, 70), (PutOutcome::Full, None));
        assert!(map.is_empty());
        assert_eq!(map.at_slot(SlotIndex::new(1, last)), None);
    }

    /// docs/adr/0154, D3: a clone of a map that holds its own slots is the
    /// copy it always was, its slots and its index copied as they stand after a
    /// remove, so a position read from one is a
    /// position of the other and the slot a remove freed is the one the copy's
    /// next put takes; the copy is its own. A map whose host lent its slots is
    /// copied into its owned storage with each entry at the same number, and
    /// the slot its remove freed is the one that copy's next put takes too.
    #[test]
    fn a_copy_holds_each_entry_at_the_slot_it_held() {
        let mut map = BoundedMap::<u32, u32, 4, Inline>::with_seed(SEED);
        for key in 0..4u32 {
            assert_eq!(map.put(key, key * 10), PutOutcome::Inserted);
        }
        assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
        assert_eq!(map.index.occupied(), Some(3));
        let mut copy = map.clone();
        assert_eq!(copy.index, map.index, "the index as it stands");
        assert_eq!(copy.slots.taken().len(), map.slots.taken().len());
        assert_eq!(
            (copy.head, copy.tail, copy.free),
            (map.head, map.tail, map.free)
        );
        assert_eq!(copy.first(), map.first());
        assert_eq!(copy.put(9, 90), PutOutcome::Inserted);
        assert_eq!(copy.link_of(&9u32), Some(link_to(1)));
        assert_eq!(map.get(&9u32), None);
        assert_eq!(map.len(), 3);

        let mut slots: [LentIndexedSlot<u32, u32>; 4] = indexed_run();
        let mut cells = [LentCell::EMPTY; 8];
        let mut lent =
            BoundedMap::<u32, u32, 4, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("as many slots as the bound");
        for key in 0..4u32 {
            assert_eq!(lent.put(key, key * 10), PutOutcome::Inserted);
        }
        assert_eq!(lent.remove(&1u32), RemoveOutcome::Removed);
        let mut owned: BoundedMap<u32, u32, 4, Inline> = lent.to_owned_storage();
        for key in [0u32, 2, 3] {
            let slot = lent.slot_of(&key).expect("held");
            assert_eq!(owned.link_of(&key), Some(slot.slot + 1), "key {key}");
            assert_eq!(owned.get(&key), Some(&(key * 10)), "key {key}");
        }
        assert_eq!(owned.put(9, 90), PutOutcome::Inserted);
        assert_eq!(owned.link_of(&9u32), Some(link_to(1)));
        assert_eq!(lent.get(&9u32), None);
    }

    /// The slot of a map in storage that holds its own slots laid out as it
    /// was before any storage kept a generation (docs/adr/0154, D2): its entry,
    /// its stamp and its two links, and nothing more.
    #[allow(dead_code)]
    struct SlotWithoutGeneration<K, V, H> {
        entry: Option<(K, V)>,
        stamp: H,
        prev: u32,
        next: u32,
    }

    /// docs/adr/0154, D2: a storage that names no slot to its host pays
    /// nothing for the slots that do. The slot of an [`Inline`], [`Heap`] and
    /// [`Linear`] map is as large as one with no generation, for keys and
    /// values of several widths, a position of such a map is one `u32`, and
    /// an inline map is as large as its slots and index with no generation
    /// make it; a lent map's slot carries its generation, and its position
    /// carries one too.
    #[test]
    fn a_storage_that_names_no_slot_pays_nothing_for_a_generation() {
        fn same<K, V, H>() {
            assert_eq!(
                core::mem::size_of::<Slot<K, V, H, ()>>(),
                core::mem::size_of::<SlotWithoutGeneration<K, V, H>>()
            );
            assert_eq!(
                core::mem::align_of::<Slot<K, V, H, ()>>(),
                core::mem::align_of::<SlotWithoutGeneration<K, V, H>>()
            );
        }
        same::<u32, u32, u64>();
        same::<u64, u64, u64>();
        same::<u8, (), u64>();
        same::<u16, u32, ()>();
        same::<u64, u64, ()>();
        same::<SceString<8, Inline>, u32, u64>();
        assert_eq!(core::mem::size_of::<Slot<u64, u64, u64, ()>>(), 40);
        assert_eq!(core::mem::size_of::<Slot<u32, u32, (), ()>>(), 20);
        assert_eq!(
            core::mem::size_of::<heapless::Vec<Slot<u64, u64, u64, ()>, 16>>(),
            core::mem::size_of::<heapless::Vec<SlotWithoutGeneration<u64, u64, u64>, 16>>()
        );
        assert_eq!(core::mem::size_of::<MapCursor>(), 4);
        assert_eq!(core::mem::size_of::<MapCursor<()>>(), 4);
        let wide = core::mem::align_of::<u64>();
        assert_eq!(
            core::mem::size_of::<MapCursor<u64>>(),
            (4 + 8usize).next_multiple_of(wide)
        );
        assert_eq!(
            core::mem::size_of::<LentSlot<u32, u32>>(),
            (core::mem::size_of::<Slot<u32, u32, (), ()>>() + 8).next_multiple_of(wide)
        );
    }

    /// docs/adr/0154, D1, what the `unsafe` of a lent run rests on: the map
    /// reads and writes its host's run at the run's address and length and no
    /// further, and takes no more slots than the run holds, through a long
    /// sequence of puts, removes and clears; the host's slot and cell are laid
    /// out as the slot and the cell the map reads them as. A map over a run is
    /// sent and shared between threads where its keys and values are, as the
    /// borrow it holds is.
    #[test]
    fn a_lent_map_reaches_only_the_run_it_was_lent() {
        assert_eq!(
            core::mem::size_of::<LentSlot<u64, u32>>(),
            core::mem::size_of::<Slot<u64, u32, (), u64>>()
        );
        assert_eq!(
            core::mem::align_of::<LentSlot<u64, u32>>(),
            core::mem::align_of::<Slot<u64, u32, (), u64>>()
        );
        assert_eq!(
            core::mem::size_of::<LentIndexedSlot<u8, u16>>(),
            core::mem::size_of::<Slot<u8, u16, KeyStamp, u64>>()
        );
        assert_eq!(
            core::mem::align_of::<LentIndexedSlot<u8, u16>>(),
            core::mem::align_of::<Slot<u8, u16, KeyStamp, u64>>()
        );
        assert_eq!(
            core::mem::size_of::<LentCell>(),
            core::mem::size_of::<u32>()
        );
        assert_eq!(
            core::mem::align_of::<LentCell>(),
            core::mem::align_of::<u32>()
        );

        let mut slots: [LentIndexedSlot<u32, u32>; 3] = indexed_run();
        let mut cells = [LentCell::EMPTY; 6];
        let (slots_at, cells_at) = (slots.as_ptr() as usize, cells.as_ptr() as usize);
        let mut map =
            BoundedMap::<u32, u32, 8, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("within the bound");
        assert_eq!(map.slots.region.start() as usize, slots_at);
        assert_eq!(map.slots.region.length(), 3);
        assert_eq!(map.index.cells.0.start() as usize, cells_at);
        assert_eq!(map.index.cells.0.length(), 6);
        let mut random = Xorshift(0x51ed_27a3_9e1b_c40d);
        for step in 0..2_000u32 {
            let draw = random.draw();
            let key = (draw % 6) as u32;
            match (draw >> 8) % 8 {
                0..=4 => {
                    let _ = map.put(key, step);
                }
                5 | 6 => {
                    let _ = map.remove(&key);
                }
                _ => map.clear(),
            }
            assert!(map.slots.taken <= map.slots.region.length(), "step {step}");
            assert!(map.len() <= map.limit(), "step {step}");
            assert_eq!(map.slots.region.start() as usize, slots_at, "step {step}");
        }

        fn sendable<T: Send + Sync>() {}
        sendable::<BoundedMap<u32, u32, 8, Lent<'static>>>();
        sendable::<BoundedMap<u32, u32, 8, LentIndexed<'static>>>();
        sendable::<BoundedSet<u32, 8, Lent<'static>>>();
    }

    /// A value that counts the drops of its kind.
    struct Counted<'c>(&'c core::cell::Cell<u32>);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    /// docs/adr/0154, D1: the entries of a lent map are the map's. A remove, a
    /// replace and a clear drop the values they take out, and a map dropped
    /// drops the entries it left in its host's run, so the run lent again
    /// holds none of them and the map built over it starts empty.
    #[test]
    fn a_lent_map_drops_the_entries_it_leaves_in_its_run() {
        let drops = core::cell::Cell::new(0u32);
        let mut slots: [LentSlot<u32, Counted<'_>>; 4] = lent_run();
        {
            let mut map = BoundedMap::<u32, Counted<'_>, 4, Lent<'_>>::over(SEED, &mut slots)
                .expect("as many slots as the bound");
            for key in 0..3u32 {
                assert_eq!(map.put(key, Counted(&drops)), PutOutcome::Inserted);
            }
            assert_eq!(map.remove(&1u32), RemoveOutcome::Removed);
            assert_eq!(drops.get(), 1);
            assert_eq!(map.put(0, Counted(&drops)), PutOutcome::Replaced);
            assert_eq!(drops.get(), 2);
        }
        assert_eq!(
            drops.get(),
            4,
            "the map dropped drops the two entries it held"
        );
        assert!(slots.iter().all(|slot| !slot.holds_entry()));
        let mut map = BoundedMap::<u32, Counted<'_>, 4, Lent<'_>>::over(SEED, &mut slots)
            .expect("lent again");
        assert!(map.is_empty() && map.get(&0u32).is_none());
        assert_eq!(map.put(5, Counted(&drops)), PutOutcome::Inserted);
        map.clear();
        assert_eq!(drops.get(), 5);
    }

    /// docs/adr/0154, D1: a run lent again holds nothing of the map it was
    /// lent to before. The cells an indexed map left naming its slots are
    /// emptied by the map built over them next, which finds none of the keys
    /// the first held and takes them again from its first slot.
    #[test]
    fn a_run_lent_again_holds_nothing_of_the_map_before() {
        let mut slots: [LentIndexedSlot<u32, u32>; 3] = indexed_run();
        let mut cells = [LentCell::EMPTY; 6];
        assert!(!LentCell::EMPTY.names_slot());
        {
            let mut first =
                BoundedMap::<u32, u32, 3, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                    .expect("as many slots as the bound");
            for key in [5u32, 6, 7] {
                assert_eq!(first.put(key, key), PutOutcome::Inserted);
            }
        }
        assert!(cells.iter().any(|cell| cell.names_slot()));
        assert!(slots.iter().all(|slot| !slot.holds_entry()));
        let mut again =
            BoundedMap::<u32, u32, 3, LentIndexed<'_>>::over(SEED, &mut slots, &mut cells)
                .expect("lent again");
        for key in [5u32, 6, 7] {
            assert_eq!(again.get(&key), None, "key {key}");
        }
        assert_eq!(again.put_slot(6, 60).1.map(|slot| slot.slot), Some(0));
        assert_eq!(again.get(&6u32), Some(&60));
        assert_eq!(again.len(), 1);
    }

    /// docs/adr/0154, D1 and D2: a set lent its slots answers as an inline set
    /// given the same puts and removes, the same slot for each, reads a key
    /// back by its slot, and is copied into its owned storage with each key at
    /// its slot; an indexed set lent two slots holds two keys.
    #[test]
    fn a_lent_set_holds_its_keys_in_the_slots_it_was_lent() {
        let mut slots: [LentSlot<u8, ()>; 3] = lent_run();
        let mut tags = BoundedSet::<u8, 3, Lent<'_>>::over(SEED, &mut slots)
            .expect("as many slots as the bound");
        let mut inline = BoundedSet::<u8, 3, Inline>::with_seed(SEED);
        for key in [4u8, 1, 4, 7, 2, 1] {
            let (outcome, slot) = tags.put_slot(key);
            assert_eq!(outcome, inline.put(key), "key {key}");
            assert_eq!(
                slot.map(|slot| slot.slot + 1),
                inline.0.link_of(&key),
                "key {key}"
            );
        }
        assert_eq!(tags.remove(&4u8), inline.remove(&4u8));
        assert_eq!(tags.put(9), inline.put(9));
        assert!(tags == inline && inline == tags);
        assert_eq!(tags.limit(), 3);
        let held = tags.slot_of(&7u8).expect("held");
        assert_eq!(tags.at_slot(held), Some(&7));
        let copy: BoundedSet<u8, 3, Linear> = tags.to_owned_storage();
        assert!(copy == tags);
        assert_eq!(copy.0.link_of(&7u8), Some(held.slot + 1));

        let mut pair: [LentIndexedSlot<u8, ()>; 2] = indexed_run();
        let mut cells = [LentCell::EMPTY; 4];
        let mut two = BoundedSet::<u8, 3, LentIndexed<'_>>::over(SEED, &mut pair, &mut cells)
            .expect("two slots within three");
        assert_eq!(two.put(1), PutOutcome::Inserted);
        assert_eq!(two.put(2), PutOutcome::Inserted);
        assert_eq!(two.put(3), PutOutcome::Full);
        assert!(two.contains_key(&2u8) && !two.contains_key(&3u8));
        assert!(two.iter().copied().eq([1, 2]));
    }

    // ── an order the type names (docs/adr/0207) ─────────────────────────────

    /// The higher key first: a comparison a map's type names as its order.
    struct Descending;

    impl MapOrder<u32> for Descending {
        fn before(a: &u32, b: &u32) -> bool {
            a > b
        }
    }

    /// The lower key first.
    struct Ascending;

    impl MapOrder<u16> for Ascending {
        fn before(a: &u16, b: &u16) -> bool {
            a < b
        }
    }

    /// The bound of the maps `walks_in_its_order` runs on.
    const PLACED_BOUND: usize = 4;

    /// The entries of `map` in the order it walks them.
    fn walked<S: MapStorage>(
        map: &BoundedMap<u32, i32, PLACED_BOUND, S, Descending>,
    ) -> heapless::Vec<(u32, i32), PLACED_BOUND> {
        map.iter().map(|(k, v)| (*k, *v)).collect()
    }

    /// docs/adr/0207, D4 and D5: a map whose type names its order is walked in
    /// it, in every storage. Keys put out of order are walked in order, by
    /// its entries and by its positions; a replace keeps its place; a key
    /// removed and put again takes its place by key and not the last; a full
    /// map answers `Full` and replaces a key it holds; the slot a remove
    /// freed takes the next key, which stands at its own place; and a cleared
    /// map orders what it is put next.
    #[test]
    fn a_map_whose_type_names_its_order_is_walked_in_it() {
        walks_in_its_order(
            BoundedMap::<u32, i32, PLACED_BOUND, Inline, Descending>::with_seed(SEED),
        );
        #[cfg(feature = "alloc")]
        walks_in_its_order(BoundedMap::<u32, i32, PLACED_BOUND, Heap, Descending>::with_seed(SEED));
        #[cfg(feature = "alloc")]
        walks_in_its_order(BoundedMap::<u32, i32, PLACED_BOUND, Rows, Descending>::with_seed(SEED));
        walks_in_its_order(
            BoundedMap::<u32, i32, PLACED_BOUND, Linear, Descending>::with_seed(SEED),
        );
        let mut slots: [LentSlot<u32, i32>; PLACED_BOUND] = lent_run();
        walks_in_its_order(
            BoundedMap::<u32, i32, PLACED_BOUND, Lent<'_>, Descending>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u32, i32>; PLACED_BOUND] = indexed_run();
        let mut cells = [LentCell::EMPTY; 2 * PLACED_BOUND];
        walks_in_its_order(
            BoundedMap::<u32, i32, PLACED_BOUND, LentIndexed<'_>, Descending>::over(
                SEED, &mut slots, &mut cells,
            )
            .expect("as many slots as the bound"),
        );
    }

    /// The puts and removes of
    /// `a_map_whose_type_names_its_order_is_walked_in_it` on `map`, empty.
    fn walks_in_its_order<S: MapStorage>(
        mut map: BoundedMap<u32, i32, PLACED_BOUND, S, Descending>,
    ) {
        assert_eq!(map.put(2, 20), PutOutcome::Inserted);
        assert_eq!(map.put(5, 50), PutOutcome::Inserted);
        assert_eq!(map.put(3, 30), PutOutcome::Inserted);
        assert_eq!(walked(&map).as_slice(), &[(5, 50), (3, 30), (2, 20)]);
        assert_eq!(map.put(3, 31), PutOutcome::Replaced);
        assert_eq!(walked(&map).as_slice(), &[(5, 50), (3, 31), (2, 20)]);
        let mut keys: heapless::Vec<u32, PLACED_BOUND> = heapless::Vec::new();
        let mut at = map.first();
        while let Some(cursor) = at {
            keys.push(*map.key_at(cursor)).expect("within the bound");
            at = map.next_after(cursor);
        }
        assert_eq!(keys.as_slice(), &[5, 3, 2]);
        assert_eq!(map.remove(&5u32), RemoveOutcome::Removed);
        assert_eq!(walked(&map).as_slice(), &[(3, 31), (2, 20)]);
        assert_eq!(map.put(5, 51), PutOutcome::Inserted);
        assert_eq!(map.put(1, 10), PutOutcome::Inserted);
        assert_eq!(
            walked(&map).as_slice(),
            &[(5, 51), (3, 31), (2, 20), (1, 10)]
        );
        assert_eq!(map.put(4, 40), PutOutcome::Full);
        assert_eq!(map.put(2, 21), PutOutcome::Replaced);
        assert_eq!(
            walked(&map).as_slice(),
            &[(5, 51), (3, 31), (2, 21), (1, 10)]
        );
        assert_eq!(map.remove(&5u32), RemoveOutcome::Removed);
        assert_eq!(map.put(4, 40), PutOutcome::Inserted);
        assert_eq!(
            walked(&map).as_slice(),
            &[(4, 40), (3, 31), (2, 21), (1, 10)]
        );
        assert_eq!(map.remove(&9u32), RemoveOutcome::Absent);
        for (key, value) in [(4u32, 40), (3, 31), (2, 21), (1, 10)] {
            assert_eq!(map.get(&key), Some(&value), "key {key}");
        }
        assert_eq!(map.get(&5u32), None);
        map.clear();
        assert!(map.is_empty() && map.first().is_none());
        assert_eq!(map.put(7, 70), PutOutcome::Inserted);
        assert_eq!(map.put(8, 80), PutOutcome::Inserted);
        assert_eq!(walked(&map).as_slice(), &[(8, 80), (7, 70)]);
    }

    /// docs/adr/0207, D5: the order survives any sequence of puts, removes and
    /// clears, in every storage, as the order of the puts does
    /// (`order_survives_any_sequence_of_puts_removes_and_clears`): after each
    /// operation the map walks the entries of a list kept sorted by key, the
    /// positions of its order name each slot it walks, in the order, and
    /// every key is found or missed as the list holds it.
    #[test]
    fn a_named_order_survives_any_sequence_of_puts_removes_and_clears() {
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Inline, Ascending>::with_seed(SEED),
        );
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Heap, Ascending>::with_seed(SEED),
        );
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Rows, Ascending>::with_seed(SEED),
        );
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Linear, Ascending>::with_seed(SEED),
        );
        any_sequence_keeps_the_named_order(BoundedMap::<
            u16,
            u32,
            ORDER_BOUND,
            Sorted<Inline>,
            Ascending,
        >::with_seed(SEED));
        #[cfg(feature = "alloc")]
        any_sequence_keeps_the_named_order(BoundedMap::<
            u16,
            u32,
            ORDER_BOUND,
            Sorted<Heap>,
            Ascending,
        >::with_seed(SEED));
        let mut slots: [LentSlot<u16, u32>; ORDER_BOUND] = lent_run();
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, Lent<'_>, Ascending>::over(SEED, &mut slots)
                .expect("as many slots as the bound"),
        );
        let mut slots: [LentIndexedSlot<u16, u32>; ORDER_BOUND] = indexed_run();
        let mut cells = [LentCell::EMPTY; 2 * ORDER_BOUND];
        any_sequence_keeps_the_named_order(
            BoundedMap::<u16, u32, ORDER_BOUND, LentIndexed<'_>, Ascending>::over(
                SEED, &mut slots, &mut cells,
            )
            .expect("as many slots as the bound"),
        );
    }

    /// The sequence of
    /// `a_named_order_survives_any_sequence_of_puts_removes_and_clears` on
    /// `map`, empty and kept in the storage `S`.
    fn any_sequence_keeps_the_named_order<S: MapStorage>(
        mut map: BoundedMap<u16, u32, ORDER_BOUND, S, Ascending>,
    ) {
        const BOUND: usize = ORDER_BOUND;
        let mut model: heapless::Vec<(u16, u32), BOUND> = heapless::Vec::new();
        let mut random = Xorshift(0x6a09_e667_f3bc_c908);
        for step in 0..20_000u32 {
            let draw = random.draw();
            let key = (draw % 24) as u16;
            let value = (draw >> 32) as u32;
            match (draw >> 8) % 16 {
                0..=8 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model[at].1 = value;
                            PutOutcome::Replaced
                        }
                        None if model.len() == BOUND => PutOutcome::Full,
                        None => {
                            let place = model
                                .iter()
                                .position(|(k, _)| key < *k)
                                .unwrap_or(model.len());
                            model.insert(place, (key, value)).expect("below the bound");
                            PutOutcome::Inserted
                        }
                    };
                    assert_eq!(map.put(key, value), expected, "step {step}");
                }
                9..=14 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model.remove(at);
                            RemoveOutcome::Removed
                        }
                        None => RemoveOutcome::Absent,
                    };
                    assert_eq!(map.remove(&key), expected, "step {step}");
                }
                _ => {
                    model.clear();
                    map.clear();
                }
            }
            assert_eq!(map.len(), model.len(), "step {step}");
            assert!(
                map.iter().map(|(k, v)| (*k, *v)).eq(model.iter().copied()),
                "step {step}"
            );
            let mut at = map.head;
            let mut last = NIL;
            for (position, slot) in map.slots.taken().iter().enumerate().take(map.len()) {
                assert_eq!(slot.prev, at, "step {step}, position {position}");
                last = at;
                at = map.slot(at).next;
            }
            assert_eq!(at, NIL, "step {step}");
            assert_eq!(map.tail, last, "step {step}");
            for probe in 0..24u16 {
                let held = model.iter().find(|(k, _)| *k == probe).map(|(_, v)| v);
                assert_eq!(map.get(&probe), held, "step {step}, key {probe}");
            }
            if let Some(cells) = map.index.occupied() {
                assert_eq!(cells, map.len(), "step {step}");
            }
            assert!(map.index.names_its_slots(map.slots.taken()), "step {step}");
        }
    }

    /// docs/adr/0207, D4: nothing but a put of an absent key calls the
    /// comparison, and such a put calls it once for each halving of the
    /// entries held. A put into a full map, a replace, a lookup, a remove, a
    /// walk, a copy, a copy into a larger bound, a reseed and a clear call it
    /// never.
    #[test]
    fn nothing_but_a_put_of_an_absent_key_calls_the_comparison() {
        use core::sync::atomic::{AtomicUsize, Ordering};
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        struct Counted;
        impl MapOrder<u32> for Counted {
            fn before(a: &u32, b: &u32) -> bool {
                CALLS.fetch_add(1, Ordering::Relaxed);
                a < b
            }
        }
        let calls = || CALLS.swap(0, Ordering::Relaxed);
        let mut map = BoundedMap::<u32, u32, 16, Inline, Counted>::with_seed(SEED);
        assert_eq!(map.put(8, 0), PutOutcome::Inserted);
        assert_eq!(calls(), 0, "an empty map holds no key to compare with");
        for key in [4u32, 12, 2, 6, 10, 14, 1, 3, 5, 7, 9, 11, 13, 15, 16] {
            let held = map.len();
            assert_eq!(map.put(key, 0), PutOutcome::Inserted);
            let most = (usize::BITS - held.leading_zeros()) as usize;
            let made = calls();
            assert!(
                (1..=most).contains(&made),
                "{made} calls placed a key among {held}, which {most} halvings place"
            );
        }
        assert!(map.iter().map(|(k, _)| *k).eq(1..=16u32));
        assert_eq!(map.put(99, 0), PutOutcome::Full);
        assert_eq!(map.put(8, 1), PutOutcome::Replaced);
        assert!(map.contains_key(&3u32) && map.get(&99u32).is_none());
        assert_eq!(map.remove(&5u32), RemoveOutcome::Removed);
        assert_eq!(map.remove(&5u32), RemoveOutcome::Absent);
        assert_eq!(map.iter().count(), 15);
        let copy = map.clone();
        assert!(copy == map);
        let wide = BoundedMap::<u32, u32, 32, Inline, Counted>::widened_map(
            &map,
            Clone::clone,
            Clone::clone,
        );
        assert!(wide.iter().eq(map.iter()));
        map.reseed(OTHER_SEED);
        assert!(wide.iter().eq(map.iter()));
        map.clear();
        assert_eq!(
            calls(),
            0,
            "only a put of an absent key into a map with room calls the comparison"
        );
    }

    /// One more than the bound of the maps `holds_what_it_was_given` runs on:
    /// what a walk of one is cut at, so a walk that met an entry twice would
    /// end.
    const PAST_ORDER_BOUND: usize = ORDER_BOUND + 1;

    /// docs/adr/0207, D5: a comparison that is no strict total order can
    /// misplace an entry in the walk and nothing else. Under one that answers
    /// `true` for every pair, and under one that is neither transitive nor
    /// connected, a map given any sequence of puts, removes and clears holds
    /// the entries it was given and no other, each found by its key, each met
    /// once by a walk, and never more than its bound.
    #[test]
    fn a_comparison_that_is_no_order_loses_no_entry() {
        struct Always;
        impl MapOrder<u16> for Always {
            fn before(_a: &u16, _b: &u16) -> bool {
                true
            }
        }
        struct Tangled;
        impl MapOrder<u16> for Tangled {
            fn before(a: &u16, b: &u16) -> bool {
                ((a ^ b) & 1) == 1 && (a % 3) < 2
            }
        }
        holds_what_it_was_given(
            BoundedMap::<u16, u32, ORDER_BOUND, Inline, Always>::with_seed(SEED),
        );
        holds_what_it_was_given(
            BoundedMap::<u16, u32, ORDER_BOUND, Inline, Tangled>::with_seed(SEED),
        );
        holds_what_it_was_given(
            BoundedMap::<u16, u32, ORDER_BOUND, Linear, Tangled>::with_seed(SEED),
        );
    }

    /// The sequence of `a_comparison_that_is_no_order_loses_no_entry` on
    /// `map`, empty, of the order `O`.
    fn holds_what_it_was_given<S: MapStorage, O: MapOrder<u16>>(
        mut map: BoundedMap<u16, u32, ORDER_BOUND, S, O>,
    ) {
        let mut model: heapless::Vec<(u16, u32), ORDER_BOUND> = heapless::Vec::new();
        let mut random = Xorshift(0xbb67_ae85_84ca_a73b);
        for step in 0..10_000u32 {
            let draw = random.draw();
            let key = (draw % 24) as u16;
            let value = (draw >> 32) as u32;
            match (draw >> 8) % 16 {
                0..=8 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model[at].1 = value;
                            PutOutcome::Replaced
                        }
                        None if model.len() == ORDER_BOUND => PutOutcome::Full,
                        None => {
                            model.push((key, value)).expect("below the bound");
                            PutOutcome::Inserted
                        }
                    };
                    assert_eq!(map.put(key, value), expected, "step {step}");
                }
                9..=14 => {
                    let expected = match model.iter().position(|(k, _)| *k == key) {
                        Some(at) => {
                            model.remove(at);
                            RemoveOutcome::Removed
                        }
                        None => RemoveOutcome::Absent,
                    };
                    assert_eq!(map.remove(&key), expected, "step {step}");
                }
                _ => {
                    model.clear();
                    map.clear();
                }
            }
            assert_eq!(map.len(), model.len(), "step {step}");
            assert_eq!(
                map.iter().take(PAST_ORDER_BOUND).count(),
                model.len(),
                "step {step}"
            );
            for probe in 0..24u16 {
                let held = model.iter().find(|(k, _)| *k == probe).map(|(_, v)| v);
                assert_eq!(map.get(&probe), held, "step {step}, key {probe}");
                let met = map
                    .iter()
                    .take(PAST_ORDER_BOUND)
                    .filter(|(k, _)| **k == probe)
                    .count();
                assert_eq!(met, usize::from(held.is_some()), "step {step}, key {probe}");
            }
        }
    }

    /// docs/adr/0207, D1 and D5: a copy of a map of a named order is of that
    /// order. A map lent its slots, copied into the storage that holds its
    /// own, a copy of that and a copy into a larger bound each walk the
    /// entries in the order, place a key put into them, and leave the map
    /// they were copied from as it was; a set is ordered as a map is.
    #[test]
    fn a_copy_of_a_map_of_a_named_order_is_of_that_order() {
        let mut slots: [LentSlot<u32, i32>; PLACED_BOUND] = lent_run();
        let mut lent =
            BoundedMap::<u32, i32, PLACED_BOUND, Lent<'_>, Descending>::over(SEED, &mut slots)
                .expect("as many slots as the bound");
        for key in [2u32, 9, 5] {
            assert_eq!(lent.put(key, 0), PutOutcome::Inserted);
        }
        assert_eq!(lent.remove(&9u32), RemoveOutcome::Removed);
        let mut copy: BoundedMap<u32, i32, PLACED_BOUND, Linear, Descending> =
            lent.to_owned_storage();
        assert!(copy == lent);
        assert_eq!(copy.put(3, 0), PutOutcome::Inserted);
        assert_eq!(copy.put(7, 0), PutOutcome::Inserted);
        assert!(copy.iter().map(|(k, _)| *k).eq([7u32, 5, 3, 2]));
        assert!(lent.iter().map(|(k, _)| *k).eq([5u32, 2]));
        let mut again = copy.clone();
        assert_eq!(again.remove(&5u32), RemoveOutcome::Removed);
        assert_eq!(again.put(6, 0), PutOutcome::Inserted);
        assert!(again.iter().map(|(k, _)| *k).eq([7u32, 6, 3, 2]));
        let mut wide = BoundedMap::<u32, i32, 8, Inline, Descending>::widened_map(
            &copy,
            Clone::clone,
            Clone::clone,
        );
        assert!(wide.iter().eq(copy.iter()));
        assert_eq!(wide.put(4, 0), PutOutcome::Inserted);
        assert_eq!(wide.put(8, 0), PutOutcome::Inserted);
        assert!(wide.iter().map(|(k, _)| *k).eq([8u32, 7, 5, 4, 3, 2]));
        assert!(copy.iter().map(|(k, _)| *k).eq([7u32, 5, 3, 2]));

        let mut offered = BoundedSet::<u16, 3, Inline, Ascending>::with_seed(SEED);
        for key in [7u16, 2, 5] {
            assert_eq!(offered.put(key), PutOutcome::Inserted);
        }
        assert!(offered.iter().copied().eq([2u16, 5, 7]));
        assert_eq!(offered.put(5), PutOutcome::Replaced);
        assert_eq!(offered.put(9), PutOutcome::Full);
        assert_eq!(offered.remove(&2u16), RemoveOutcome::Removed);
        assert_eq!(offered.put(9), PutOutcome::Inserted);
        assert!(offered.iter().copied().eq([5u16, 7, 9]));
        let wider = BoundedSet::<u16, 5, Inline, Ascending>::widened_map(&offered, Clone::clone);
        assert!(wider.iter().eq(offered.iter()));
        assert!(wider.contains_key(&7u16) && !wider.contains_key(&2u16));
    }

    /// An empty inline map of a named order built in a const context under
    /// the zero seed.
    static HELD_PLACED: BoundedMap<u32, i32, 4, Inline, Descending> =
        BoundedMap::with_seed(MapSeed::from_halves(0, 0));

    /// docs/adr/0207, D5: the positions of a named order are held where the
    /// slots are, so a map of one is as large as a map of the put order in
    /// every storage, the empty one a const context builds under the zero
    /// seed is zero in every field, and one written where it lives is the
    /// map built under its seed, which then orders what it is put.
    #[test]
    fn a_map_of_a_named_order_is_as_large_as_a_map_of_the_put_order() {
        use core::mem::size_of;
        assert_eq!(
            size_of::<BoundedMap<u32, i32, 8, Inline, Descending>>(),
            size_of::<BoundedMap<u32, i32, 8, Inline>>()
        );
        assert_eq!(
            size_of::<BoundedMap<u32, i32, 8, Linear, Descending>>(),
            size_of::<BoundedMap<u32, i32, 8, Linear>>()
        );
        assert_eq!(
            size_of::<BoundedMap<u32, i32, 8, Lent<'static>, Descending>>(),
            size_of::<BoundedMap<u32, i32, 8, Lent<'static>>>()
        );
        assert_eq!(
            size_of::<BoundedMap<u32, i32, 8, LentIndexed<'static>, Descending>>(),
            size_of::<BoundedMap<u32, i32, 8, LentIndexed<'static>>>()
        );
        #[cfg(feature = "alloc")]
        assert_eq!(
            size_of::<BoundedMap<u32, i32, 8, Heap, Descending>>(),
            size_of::<BoundedMap<u32, i32, 8, Heap>>()
        );
        let held = &HELD_PLACED;
        assert_eq!((held.head, held.tail, held.free, held.live), (0, 0, 0, 0));
        assert!(held.slots.taken().is_empty());
        assert_eq!(held.index.cells, [[0u32; 4]; 2]);
        let mut written: BoundedMap<u32, i32, 4, Inline, Descending> = written_where_it_lives(SEED);
        assert_eq!(
            (written.head, written.tail, written.free, written.live),
            (0, 0, 0, 0)
        );
        assert_eq!(written.put(1, 10), PutOutcome::Inserted);
        assert_eq!(written.put(2, 20), PutOutcome::Inserted);
        assert!(written
            .iter()
            .map(|(k, v)| (*k, *v))
            .eq([(2u32, 20), (1, 10)]));
    }
}
