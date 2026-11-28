// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one comparison of every value (docs/adr/0151, D2), written once and read
//! by each operator that orders or ranks values: a view's order and its keys,
//! and the ties of a graph's searches (docs/adr/0165, D2 and D10).
//!
//! It is a total order of each type, and two values compare equal exactly when
//! they are one value under their one deterministic form (docs/adr/0101):
//!
//! * an integer by its number, a negative one before zero whatever its width;
//!   `false` before `true`; a text by its Unicode code points, which is the
//!   order of its UTF-8 bytes, with no collation, and a byte string by its bytes
//!   as unsigned numbers, a prefix before what extends it in both
//!   ([`integer`], [`truth`], [`bytes`]);
//! * every value of parts by one combinator, [`then`], the first part that
//!   differs deciding: a record by its fields in the order its schema declares
//!   them, a value of several record shapes by its tag and then its record, an
//!   optional value by whether it is there and then its value, so an absent
//!   one is first ([`optional`]), and a list by its elements, a prefix first
//!   ([`list`]);
//! * a key of a map (docs/adr/0108, D1) by its atoms, the fixed sequence of
//!   them its type gives it, so a record key by its fields in schema order and
//!   each field by its own comparison ([`keys`]). Two keys compare equal
//!   exactly when they are one key, which is the map's own equality.
//!
//! The scalars, the end of a list and the combinator are proved by Verus
//! against `backends/rust/formal-spec/compare.rs`, which proves each a total
//! order and the combinator to keep one (docs/adr/0165, D8, C0); the loop of
//! [`list`], made of them, is proved over two byte strings by the checked
//! caller of `compare/scalar.rs`. What this module makes
//! of them is each the instance the specification states, part by part, and
//! the test `every_key_compares_by_one_total_order` holds it to the laws.
//! `docs/formal/Compare.tla` states the same comparison for TLC.
//!
//! An enum's value is a key by the number its document declares for it
//! ([`KeyAtom::Integer`]), so enum keys are ordered by those numbers.

mod scalar;

use scalar::ended;
pub use scalar::{byte, integer, then, truth};

use crate::{KeyAtom, MapKey};
use core::cmp::Ordering;

/// Two optional values: an absent one before every value there, two absent
/// ones equal, and two that are there by `by`, which is called only then.
pub fn optional<T: ?Sized>(
    a: Option<&T>,
    b: Option<&T>,
    by: impl FnOnce(&T, &T) -> Ordering,
) -> Ordering {
    then(
        truth(a.is_some(), b.is_some()),
        match (a, b) {
            (Some(a), Some(b)) => by(a, b),
            _ => Ordering::Equal,
        },
    )
}

/// Two lists of `a` and `b` elements, `element(at)` comparing the two
/// elements at position `at`: position by position, the first that differs
/// deciding, and where one list ends first it is first, so a prefix is before
/// what extends it. `element` is called only below the shorter length, and
/// not past the first position that differs.
pub fn list(a: usize, b: usize, mut element: impl FnMut(usize) -> Ordering) -> Ordering {
    let shorter = a.min(b);
    for at in 0..shorter {
        match element(at) {
            Ordering::Equal => {}
            decided => return decided,
        }
    }
    ended(a, b)
}

/// Two byte strings, or the UTF-8 bytes of two texts: the lists of their bytes
/// ([`list`] of [`byte`]), each byte as the unsigned number it is, the first
/// that differs deciding, and a prefix before what extends it. Of two texts,
/// this is the order of their code points, with no collation.
pub fn bytes(a: &[u8], b: &[u8]) -> Ordering {
    list(a.len(), b.len(), |at| byte(a[at], b[at]))
}

/// The kinds of atom in the order [`KeyAtom`] declares them: the tag of an
/// atom as a value of several shapes.
fn kind(atom: KeyAtom<'_>) -> i128 {
    match atom {
        KeyAtom::Integer(_) => 0,
        KeyAtom::Truth(_) => 1,
        KeyAtom::Bytes(_) => 2,
    }
}

/// Two atoms of keys: by their kind, and two of one kind by its comparison.
/// Two keys of one type hold atoms of one kind at each position, so the kind
/// decides only between keys of types that differ there.
pub fn atom(a: KeyAtom<'_>, b: KeyAtom<'_>) -> Ordering {
    then(
        integer(kind(a), kind(b)),
        match (a, b) {
            (KeyAtom::Integer(a), KeyAtom::Integer(b)) => integer(a, b),
            (KeyAtom::Truth(a), KeyAtom::Truth(b)) => truth(a, b),
            (KeyAtom::Bytes(a), KeyAtom::Bytes(b)) => bytes(a, b),
            _ => Ordering::Equal,
        },
    )
}

/// Two keys of a map (docs/adr/0108, D1) as the lists of their atoms, the
/// first atom that differs deciding: a record key by its fields in the order
/// its schema declares them, each field by its own comparison. They compare
/// equal exactly when they are one key, the same sequence of atoms, so a key
/// may be compared with a value of another type that has the same atoms, as a
/// map looks one up.
pub fn keys<A: MapKey + ?Sized, B: MapKey + ?Sized>(a: &A, b: &B) -> Ordering {
    list(a.atoms(), b.atoms(), |at| atom(a.atom(at), b.atom(at)))
}
