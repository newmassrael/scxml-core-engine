// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rules a client takes a unit or a page of a value by (docs/adr/0152, D7), over numbers and
//! answers alone. These are the rules a value is told wrong or twice by, so they are here by
//! themselves and proved by Verus (docs/adr/0115, D13), as `https::client_mailbox` is. What a
//! client holds, and the bytes a page is compared by, are the module `holding`'s.
//!
//! The contracts and the proofs are read by Verus and by nothing else: without `cfg(verus_only)`
//! this file is the plain Rust it compiles as, and needs no crate. `docs/formal/proofs.json`
//! declares the proof, and the changes of this code that it must refuse.
//!
//! `docs/formal/Subscriptions.tla` is the protocol these refine: [`takes_move`] is the rule of
//! its `UnitTakes` for one value, and [`takes_page`] its `PageTakes`.

#[cfg(verus_only)]
use vstd::prelude::*;

/// Whether a unit's move of a value from the version `from` to the version `to` is taken by a
/// client that holds the value whole at `held` (`None`: not whole): only from the version held,
/// and to one no lower.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(taken =>
    ensures
        taken == (held == Some(from) && from <= to),
))]
pub fn takes_move(held: Option<u64>, from: u64, to: u64) -> bool {
    match held {
        Some(at) => at == from && from <= to,
        None => false,
    }
}

/// Whether a page is taken: a first page (`first`, it starts after no key) when the cursor its
/// request named is the one the client holds now (`named_is_held`), and a later page when it
/// continues the reset the client is reading (`continues_read`: its generation, the version of
/// its first page and the key it starts after are the cursor's).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(taken =>
    ensures
        taken == if first { named_is_held } else { continues_read },
))]
pub fn takes_page(first: bool, named_is_held: bool, continues_read: bool) -> bool {
    if first {
        named_is_held
    } else {
        continues_read
    }
}

#[cfg(verus_only)]
verus! {

/// A unit is taken only from the version the client holds the value whole at, to one no lower,
/// and every such unit is taken: none is put on a value held at another version, or on one being
/// read in pages.
fn a_unit_is_taken_only_from_the_version_held(held: Option<u64>, from: u64, to: u64) -> (taken: bool)
    ensures
        taken ==> held == Some(from) && from <= to,
        held == Some(from) && from <= to ==> taken,
{
    takes_move(held, from, to)
}

/// A unit taken again, as a repeat of the answer that carried it, moves nothing: once taken, the
/// version held is the one it ends at, from which it is taken only when it starts there too.
fn a_unit_taken_again_moves_nothing(held: u64, from: u64, to: u64) -> (again: bool)
    requires
        held == from,
        from <= to,
    ensures
        again ==> from == to,
{
    takes_move(Some(to), from, to)
}

/// Units taken in from answers in any order, repeats among them: the version held never falls,
/// and each unit taken starts where the one before it ended, so what the client holds is the
/// value at a version, moved whole from one version to the next (`Exact` of
/// `docs/formal/Subscriptions.tla`).
fn units_in_any_order_never_move_the_version_back(start: u64, units: &[(u64, u64)]) -> (end: u64)
    ensures
        end >= start,
{
    let mut held = start;
    let mut i: usize = 0;
    while i < units.len()
        invariant
            held >= start,
            i <= units.len(),
        decreases units.len() - i,
    {
        let (from, to) = units[i];
        if takes_move(Some(held), from, to) {
            held = to;
        }
        i += 1;
    }
    held
}

/// A page of another read is never taken into the one the client holds, and a first page only
/// answers the request whose cursor the client still holds.
fn a_page_is_taken_only_by_the_read_it_continues(first: bool, named_is_held: bool, continues_read: bool) -> (taken: bool)
    ensures
        taken && first ==> named_is_held,
        taken && !first ==> continues_read,
{
    takes_page(first, named_is_held, continues_read)
}

}
