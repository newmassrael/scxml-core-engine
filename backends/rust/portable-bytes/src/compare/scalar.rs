// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The comparison of the scalar types and the one combinator every other
//! comparison is made of (docs/adr/0151, D2), over integers, truths and bytes
//! alone, and proved by Verus (docs/adr/0165, D8, C0; docs/adr/0115, D13).
//!
//! The contracts are read by Verus and by nothing else: without
//! `cfg(verus_only)` this file is the plain Rust it compiles as, and needs no
//! crate. Each function's contract is the specification of
//! `backends/rust/formal-spec/compare.rs`, which this file includes by path
//! under `cfg(verus_only)` and which proves each of those comparisons a total
//! order and the combinator to keep one. `docs/formal/proofs.json` declares
//! the proof, what it includes, and the changes of this code it must refuse.
//!
//! A loop is no function of this file, as in every file proved here: its
//! invariant is an attribute on an expression, which stable Rust does not
//! take. The loop that compares two lists is `compare::list`'s, made of
//! [`ended`] and the comparison of the elements, and the checked caller at
//! the end of this file runs it over two byte strings with [`byte`], so
//! that a byte string's comparison, made of these functions, is proved to be
//! the specification's list of bytes.

use core::cmp::Ordering;

#[cfg(verus_only)]
use vstd::prelude::*;

/// The specification each function here is proved to compute.
#[cfg(verus_only)]
#[path = "../../../formal-spec/compare.rs"]
pub mod spec;

/// Two integers of any width, by their number: a negative one before zero.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(order =>
    ensures
        order == spec::integer(a as int, b as int),
))]
pub fn integer(a: i128, b: i128) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a == b {
        Ordering::Equal
    } else {
        Ordering::Greater
    }
}

/// Two truths: `false` before `true`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(order =>
    ensures
        order == spec::truth(a, b),
))]
pub fn truth(a: bool, b: bool) -> Ordering {
    if a == b {
        Ordering::Equal
    } else if b {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// Two bytes, each as the unsigned number it is: the elements of a byte
/// string, and of a text as its UTF-8 bytes, whose order is the order of its
/// code points.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(order =>
    ensures
        order == spec::byte(a, b),
))]
pub fn byte(a: u8, b: u8) -> Ordering {
    integer(a as i128, b as i128)
}

/// Two lists of `a` and `b` elements, equal as far as the shorter goes: the
/// one that ends there is first, as an absent value is, so a prefix is before
/// what extends it.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(order =>
    ensures
        order == spec::integer(a as int, b as int),
))]
pub fn ended(a: usize, b: usize) -> Ordering {
    let shorter = if a < b { a } else { b };
    truth(shorter < a, shorter < b)
}

/// The one combinator: the first part that differs decides, and `second` is
/// what decides only where `first` is equal. A record is compared by it over
/// its fields in the order its schema declares them, a value of several record
/// shapes over its tag and then its record, an optional value over whether it
/// is there and then its value, and a list over its elements.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(decided =>
    ensures
        decided == spec::then(first, second),
        first != Ordering::Equal ==> decided == first,
        first == Ordering::Equal ==> decided == second,
))]
pub fn then(first: Ordering, second: Ordering) -> Ordering {
    match first {
        Ordering::Equal => second,
        decided => decided,
    }
}

#[cfg(verus_only)]
verus! {

/// Two byte strings compared as `compare::list` compares two lists, by [`byte`]
/// at each position below the shorter length, the first that differs deciding,
/// and then by [`ended`]: the specification's list of bytes, a prefix before
/// what extends it.
fn a_byte_string_is_compared_as_its_list_of_bytes(a: &[u8], b: &[u8]) -> (order: Ordering)
    ensures
        order == spec::list_from(a@, b@, spec::by_byte(), 0),
{
    let shorter = if a.len() < b.len() { a.len() } else { b.len() };
    let mut at: usize = 0;
    while at < shorter
        invariant
            at <= shorter,
            shorter <= a@.len(),
            shorter <= b@.len(),
            shorter == a@.len() || shorter == b@.len(),
            spec::list_from(a@, b@, spec::by_byte(), 0)
                == spec::list_from(a@, b@, spec::by_byte(), at as int),
        decreases shorter - at,
    {
        match byte(a[at], b[at]) {
            Ordering::Equal => {
                at = at + 1;
            },
            decided => {
                return decided;
            },
        }
    }
    ended(a.len(), b.len())
}

}
