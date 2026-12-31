// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rule a parameter's column passes an operator by, and the seek of a page
//! (docs/adr/0194, D3 and D4), proved by Verus with T3 and T4.
//!
//! - [`passes`] is the rule the build's check of a plan (`ViewPlan::verify` in
//!   `sce-build`) holds every operator after a lookup's selection to: a select
//!   gives the lookup's column as a column of its own, and a group holds it in
//!   its by and gives it as a column. T3 is proved of every plan whose operators
//!   it lets pass: the part of the plan's rows whose column holds a value is the
//!   plan of the rows with that value in place.
//! - [`seek_terms`] names the keys of the order a page is sought by: every key
//!   after those a binding fixes, the result key's columns among them, so no two
//!   rows of a binding have one seek key.
//! - [`first_after`] finds where a page begins in a binding's rows, by a descent
//!   in the order: the first row whose seek key is after the key read, never a
//!   count of rows to skip. T4 is proved of the page it begins: a walk reads each
//!   row it does not move once.
//! - [`looked_at`] counts the rows a read of members looks at (the amendment of
//!   2026-12-31, B2). Its loop is a step proved, and is run with its invariant by the
//!   checked caller at the end of this file. T4 is proved of a walk of such reads.
//!
//! Each function's contract is the specification of
//! `backends/rust/formal-spec/view.rs`, which this file includes by path under
//! `cfg(verus_only)`, and which proves T3 and T4. Without `cfg(verus_only)`
//! this file is the plain Rust it compiles as, and needs no crate.
//! `docs/formal/proofs.json` declares the proof, what it includes, and the
//! changes of this code it must refuse.

#[cfg(verus_only)]
use vstd::prelude::*;

// The specification each function here is proved to compute, T3 and T4.
#[cfg(verus_only)]
#[path = "../../formal-spec/view.rs"]
pub mod spec;

/// What an operator after a lookup's selection is to the lookup's column, as
/// the check of a plan reads it off the operator (docs/adr/0194, D3).
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    /// An operator that keeps every column of its input: a filter, a join, a
    /// where, an order and a cut.
    Keeps,
    /// A select, and whether one of its fields gives the column.
    Select { gives: bool },
    /// A group, whether its by holds the column, and whether one of its fields
    /// gives it.
    Group { holds: bool, gives: bool },
}

#[cfg(verus_only)]
verus! {

/// What the specification reads `carry` as.
pub open spec fn pass(carry: Carry) -> spec::Pass {
    match carry {
        Carry::Keeps => spec::Pass::Each { gives: true },
        Carry::Select { gives } => spec::Pass::Each { gives },
        Carry::Group { holds, gives } => spec::Pass::Group { holds, gives },
    }
}

} // verus!

/// Whether the lookup's column passes the operator `carry` reads: T3 is proved
/// of the plans whose every operator after a lookup's selection it lets pass.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(passed =>
    ensures
        passed == spec::lets_pass(pass(carry)),
))]
pub fn passes(carry: Carry) -> bool {
    match carry {
        Carry::Keeps => true,
        Carry::Select { gives } => gives,
        Carry::Group { holds, gives } => holds && gives,
    }
}

/// The keys of an order a page is sought by, from the first up to the end, of an
/// order whose first `fixed` keys a binding fixes, then the `written` keys the
/// document writes and the `appended` keys of the result's key it does not
/// name: every key after the fixed ones.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(terms =>
    requires
        fixed + written + appended <= usize::MAX,
    ensures
        terms.0 as int == spec::seek_range(fixed as int, written as int, appended as int).0,
        terms.1 as int == spec::seek_range(fixed as int, written as int, appended as int).1,
))]
pub fn seek_terms(fixed: usize, written: usize, appended: usize) -> (usize, usize) {
    (fixed, fixed + written + appended)
}

/// Where a page begins among a binding's rows, from `lo` up to `hi`: the first
/// row whose seek key is after the key read, `after_cmp` holding, for each row
/// in the order, how its seek key compares with that key (below 0 before it, 0
/// equal, above 0 after it). Found by a descent in the order, halving the rows
/// that may hold it.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(first =>
    requires
        lo <= hi <= after_cmp@.len(),
        spec::ascending_cmp(after_cmp@),
        forall|i: int| 0 <= i < lo ==> after_cmp@[i] <= 0,
        forall|i: int| hi <= i < after_cmp@.len() ==> after_cmp@[i] > 0,
    ensures
        lo <= first <= hi,
        spec::begins_after(after_cmp@, first as int),
    decreases hi - lo,
))]
pub fn first_after(after_cmp: &[i8], lo: usize, hi: usize) -> usize {
    if lo >= hi {
        return lo;
    }
    let mid = lo + (hi - lo) / 2;
    if after_cmp[mid] > 0 {
        first_after(after_cmp, lo, mid)
    } else {
        first_after(after_cmp, mid + 1, hi)
    }
}

/// How many rows of a list a read looks at from its first on (docs/adr/0194, the
/// amendment of 2026-12-31, B2), `shows` saying of each row of the list whether
/// the read shows it: until `limit` of them are shown, `examines` rows are
/// looked at, or the list ends.
pub fn looked_at(shows: &[bool], limit: usize, examines: usize) -> usize {
    let mut looked = 0;
    let mut shown = 0;
    while look(shows, limit, examines, &mut looked, &mut shown) {}
    looked
}

/// Look at the next row of the list of [`looked_at`], where the read goes on, and
/// say whether it did: `looked` rows were looked at before, and `shown` of them
/// shown.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(goes =>
    requires
        *old(looked) <= shows@.len(),
    ensures
        goes == (*old(looked) < shows@.len() && *old(looked) < examines && *old(shown) < limit),
        goes ==> *final(looked) == *old(looked) + 1,
        !goes ==> *final(looked) == *old(looked) && *final(shown) == *old(shown),
        *final(looked) <= shows@.len(),
        spec::looked(shows@, limit as int, examines as int, *final(looked) as int, *final(shown) as int)
            == spec::looked(shows@, limit as int, examines as int, *old(looked) as int, *old(shown) as int),
))]
fn look(
    shows: &[bool],
    limit: usize,
    examines: usize,
    looked: &mut usize,
    shown: &mut usize,
) -> bool {
    if *looked >= shows.len() || *looked >= examines || *shown >= limit {
        return false;
    }
    if shows[*looked] {
        *shown += 1;
    }
    *looked += 1;
    true
}

#[cfg(verus_only)]
verus! {

/// The loop of [`looked_at`] run with its invariant, which is an attribute on an
/// expression that stable Rust does not take: it looks at as many rows as the
/// specification says, no more than the list has and than the read may, and one at
/// least where there is one to look at.
fn checked_looked_at(shows: &[bool], limit: usize, examines: usize) -> (rows: usize)
    ensures
        rows as int == spec::looked(shows@, limit as int, examines as int, 0, 0),
        rows <= shows@.len(),
        rows <= examines,
        shows@.len() > 0 && limit > 0 && examines > 0 ==> rows > 0,
{
    let mut looked: usize = 0;
    let mut shown: usize = 0;
    loop
        invariant
            looked <= shows@.len(),
            spec::looked(shows@, limit as int, examines as int, looked as int, shown as int)
                == spec::looked(shows@, limit as int, examines as int, 0, 0),
        ensures
            looked as int == spec::looked(shows@, limit as int, examines as int, looked as int, shown as int),
        decreases shows@.len() - looked,
    {
        if !look(shows, limit, examines, &mut looked, &mut shown) {
            break;
        }
    }
    proof {
        spec::lemma_looked(shows@, limit as int, examines as int, 0, 0);
    }
    looked
}

} // verus!
