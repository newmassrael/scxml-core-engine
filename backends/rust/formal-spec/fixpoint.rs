// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The least fixed point of a monotone operator on the subsets of a finite set
//! (docs/adr/0165, D10; docs/adr/0151, D7 and D11), as Verus reads it.
//!
//! This file holds specification functions and lemmas, and nothing that runs.
//! A file proved against it includes it by path under `cfg(verus_only)` as the
//! module `fixpoint`, and no crate depends on it. It is changed by a commit of
//! its own that names its reason (docs/adr/0115, D11).
//!
//! What it says:
//!
//! - A subset of the numbers `0..n` is the truth of each number, a sequence of
//!   `n` truths; [`within`] is inclusion, [`nothing`] the empty subset and
//!   [`members`] the count of what a subset holds.
//! - An operator is [`is_monotone`] on the subsets of `0..n` when it maps
//!   each to one of them and keeps inclusion. Such an operator has a least
//!   fixed point (Tarski 1955), and on a finite lattice of sets it is reached by
//!   iterating the operator from the empty set (Kleene's iteration; Davey and
//!   Priestley, *Introduction to Lattices and Order*, chapter 8): each step
//!   holds the one before ([`lemma_iterate_ascends`]), a step that adds
//!   nothing is the last that adds anything ([`lemma_a_still_step_stays`]),
//!   and a step that adds something adds a member, of which there are `n`, so
//!   `n` steps reach a fixed point ([`lemma_reaches_its_fixed_point`]).
//! - [`least_fixed_point`] is that iteration of `n` steps, and it is held by
//!   every subset the operator does not enlarge ([`lemma_is_least`]): it is
//!   the least fixed point, and the least pre-fixed point.

use vstd::prelude::*;

verus! {

/// The empty subset of `0..n`.
pub open spec fn nothing(n: nat) -> Seq<bool> {
    Seq::new(n, |v: int| false)
}

/// `x` is included in `y`: two subsets of one set, every member of `x` a
/// member of `y`.
pub open spec fn within(x: Seq<bool>, y: Seq<bool>) -> bool {
    &&& x.len() == y.len()
    &&& forall|v: int| 0 <= v < x.len() && #[trigger] x[v] ==> y[v]
}

/// `f` maps each subset of `0..n` to one, and keeps inclusion.
pub open spec fn is_monotone(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat) -> bool {
    &&& forall|x: Seq<bool>| x.len() == n ==> (#[trigger] f(x)).len() == n
    &&& forall|x: Seq<bool>, y: Seq<bool>|
        x.len() == n && #[trigger] within(x, y) ==> within(f(x), f(y))
}

/// `f` applied `k` times to the empty subset of `0..n`.
pub open spec fn iterate(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, k: nat) -> Seq<bool>
    decreases k,
{
    if k == 0 {
        nothing(n)
    } else {
        f(iterate(f, n, (k - 1) as nat))
    }
}

/// The least fixed point of a monotone `f` on the subsets of `0..n`: `n`
/// steps of its iteration from the empty set.
pub open spec fn least_fixed_point(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat) -> Seq<bool> {
    iterate(f, n, n)
}

/// How many numbers a subset holds.
pub open spec fn members(x: Seq<bool>) -> nat
    decreases x.len(),
{
    if x.len() == 0 {
        0
    } else {
        members(x.drop_last()) + if x.last() {
            1nat
        } else {
            0nat
        }
    }
}

/// Inclusion is transitive.
pub proof fn lemma_within_transitive(x: Seq<bool>, y: Seq<bool>, z: Seq<bool>)
    requires
        within(x, y),
        within(y, z),
    ensures
        within(x, z),
{
    assert forall|v: int| 0 <= v < x.len() && #[trigger] x[v] implies z[v] by {
        assert(y[v]);
    }
}

/// Each step of the iteration is a subset of `0..n`.
pub proof fn lemma_iterate_len(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, k: nat)
    requires
        is_monotone(f, n),
    ensures
        iterate(f, n, k).len() == n,
    decreases k,
{
    if k > 0 {
        lemma_iterate_len(f, n, (k - 1) as nat);
        assert(f(iterate(f, n, (k - 1) as nat)).len() == n);
    }
}

/// Each step of the iteration holds the one before.
pub proof fn lemma_iterate_ascends(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, k: nat)
    requires
        is_monotone(f, n),
    ensures
        within(iterate(f, n, k), iterate(f, n, (k + 1) as nat)),
    decreases k,
{
    lemma_iterate_len(f, n, k);
    lemma_iterate_len(f, n, (k + 1) as nat);
    if k == 0 {
        assert(iterate(f, n, 0) == nothing(n));
        assert forall|v: int| 0 <= v < n && #[trigger] nothing(n)[v] implies iterate(f, n, 1)[v] by {
            assert(!nothing(n)[v]);
        }
    } else {
        lemma_iterate_len(f, n, (k - 1) as nat);
        lemma_iterate_ascends(f, n, (k - 1) as nat);
        assert(((k - 1) as nat) + 1 == k);
        assert(within(f(iterate(f, n, (k - 1) as nat)), f(iterate(f, n, k))));
    }
}

/// Each step of the iteration holds every step before it.
pub proof fn lemma_iterate_ascends_to(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, j: nat, k: nat)
    requires
        is_monotone(f, n),
        j <= k,
    ensures
        within(iterate(f, n, j), iterate(f, n, k)),
    decreases k - j,
{
    lemma_iterate_len(f, n, j);
    if j == k {
        assert(within(iterate(f, n, j), iterate(f, n, k)));
    } else {
        lemma_iterate_ascends(f, n, j);
        lemma_iterate_ascends_to(f, n, (j + 1) as nat, k);
        lemma_within_transitive(iterate(f, n, j), iterate(f, n, (j + 1) as nat), iterate(f, n, k));
    }
}

/// A step that adds nothing is the last that adds anything: every later step
/// is the same subset.
pub proof fn lemma_a_still_step_stays(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, k: nat, j: nat)
    requires
        iterate(f, n, (k + 1) as nat) == iterate(f, n, k),
        k <= j,
    ensures
        iterate(f, n, j) == iterate(f, n, k),
    decreases j - k,
{
    if j > k {
        lemma_a_still_step_stays(f, n, k, (j - 1) as nat);
        assert(iterate(f, n, j) == f(iterate(f, n, (j - 1) as nat)));
        assert(iterate(f, n, (k + 1) as nat) == f(iterate(f, n, k)));
    }
}

/// A subset holds at most as many numbers as its set has.
pub proof fn lemma_members_bounded(x: Seq<bool>)
    ensures
        members(x) <= x.len(),
    decreases x.len(),
{
    if x.len() > 0 {
        lemma_members_bounded(x.drop_last());
    }
}

/// A subset holds at most what a set that includes it holds, and less when
/// that set holds a number it does not.
pub proof fn lemma_members_grow(x: Seq<bool>, y: Seq<bool>)
    requires
        within(x, y),
    ensures
        members(x) <= members(y),
        (exists|v: int| 0 <= v < x.len() && !x[v] && #[trigger] y[v]) ==> members(x) < members(y),
    decreases x.len(),
{
    if x.len() > 0 {
        let (a, b) = (x.drop_last(), y.drop_last());
        assert forall|v: int| 0 <= v < a.len() && #[trigger] a[v] implies b[v] by {
            assert(a[v] == x[v]);
            assert(b[v] == y[v]);
        }
        lemma_members_grow(a, b);
        let last = x.len() - 1;
        assert(x.last() == x[last]);
        assert(y.last() == y[last]);
        if x[last] {
            assert(y[last]);
        }
        if exists|v: int| 0 <= v < x.len() && !x[v] && #[trigger] y[v] {
            let v = choose|v: int| 0 <= v < x.len() && !x[v] && #[trigger] y[v];
            if v < last {
                assert(!a[v] && b[v]);
            }
        }
    }
}

/// Two subsets one of which includes the other are one subset, or the larger
/// holds a number the smaller does not.
pub proof fn lemma_grown_or_same(x: Seq<bool>, y: Seq<bool>)
    requires
        within(x, y),
    ensures
        x == y || exists|v: int| 0 <= v < x.len() && !x[v] && #[trigger] y[v],
{
    if !exists|v: int| 0 <= v < x.len() && !x[v] && #[trigger] y[v] {
        assert forall|v: int| 0 <= v < x.len() implies x[v] == y[v] by {
            if !x[v] {
                assert(!y[v]);
            }
        }
        assert(x =~= y);
    }
}

/// While every step adds something, `k` steps hold at least `k` numbers.
pub proof fn lemma_steps_add_members(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, k: nat)
    requires
        is_monotone(f, n),
        forall|j: nat| j < k ==> #[trigger] iterate(f, n, j) != iterate(f, n, (j + 1) as nat),
    ensures
        members(iterate(f, n, k)) >= k,
    decreases k,
{
    if k > 0 {
        let j = (k - 1) as nat;
        assert(((j + 1) as nat) == k);
        assert(iterate(f, n, j) != iterate(f, n, (j + 1) as nat));
        lemma_steps_add_members(f, n, j);
        lemma_iterate_ascends(f, n, j);
        lemma_grown_or_same(iterate(f, n, j), iterate(f, n, k));
        lemma_members_grow(iterate(f, n, j), iterate(f, n, k));
    }
}

/// `n` steps reach a fixed point: the next step adds nothing.
pub proof fn lemma_reaches_its_fixed_point(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat)
    requires
        is_monotone(f, n),
    ensures
        least_fixed_point(f, n).len() == n,
        f(least_fixed_point(f, n)) == least_fixed_point(f, n),
{
    let next = (n + 1) as nat;
    lemma_iterate_len(f, n, n);
    lemma_iterate_len(f, n, next);
    assert(iterate(f, n, next) == f(iterate(f, n, n)));
    if iterate(f, n, next) != iterate(f, n, n) {
        assert forall|j: nat| j < next implies #[trigger] iterate(f, n, j) != iterate(
            f,
            n,
            (j + 1) as nat,
        ) by {
            if iterate(f, n, j) == iterate(f, n, (j + 1) as nat) {
                lemma_a_still_step_stays(f, n, j, n);
                lemma_a_still_step_stays(f, n, j, next);
            }
        }
        lemma_steps_add_members(f, n, next);
        lemma_members_bounded(iterate(f, n, next));
        assert(false);
    }
}

/// The least fixed point is held by every subset the operator does not
/// enlarge: it is below every pre-fixed point, so it is the least fixed point.
pub proof fn lemma_is_least(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, p: Seq<bool>)
    requires
        is_monotone(f, n),
        p.len() == n,
        within(f(p), p),
    ensures
        within(least_fixed_point(f, n), p),
{
    lemma_iterate_below(f, n, p, n);
}

/// Every step of the iteration is held by a subset the operator does not
/// enlarge.
pub proof fn lemma_iterate_below(f: spec_fn(Seq<bool>) -> Seq<bool>, n: nat, p: Seq<bool>, k: nat)
    requires
        is_monotone(f, n),
        p.len() == n,
        within(f(p), p),
    ensures
        within(iterate(f, n, k), p),
    decreases k,
{
    lemma_iterate_len(f, n, k);
    if k == 0 {
        assert forall|v: int| 0 <= v < n && #[trigger] nothing(n)[v] implies p[v] by {
            assert(!nothing(n)[v]);
        }
    } else {
        lemma_iterate_len(f, n, (k - 1) as nat);
        lemma_iterate_below(f, n, p, (k - 1) as nat);
        assert(within(f(iterate(f, n, (k - 1) as nat)), f(p)));
        lemma_within_transitive(iterate(f, n, k), f(p), p);
    }
}

} // verus!
