// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A decimal and its arithmetic (docs/adr/0162, D2 to D4, D7), as Verus reads
//! them, and the laws the proofs of the arithmetic stand on (D13).
//!
//! This file holds specification functions and lemmas, and nothing that runs.
//! The file proved against it, `backends/rust/decimal/src/exact.rs`, includes
//! it by path under `cfg(verus_only)` beside `compare.rs`, which it reads as
//! `order`: a decimal is ordered by the one comparison of every value
//! (docs/adr/0151, D2), and a total order is that file's. No crate depends on
//! this file. It is changed by a commit of its own that names its reason
//! (docs/adr/0115, D11).
//!
//! What it says:
//!
//! - A value of `decimal(p, s)` is its coefficient `c`, the number `c / 10^s`
//!   ([`pow10`]); a coefficient of `p` digits is [`within`] `p` digits.
//! - A sum and a difference are of the coefficients aligned to the larger scale
//!   ([`sum`], [`difference`]); a product is the product of the coefficients,
//!   at the sum of the scales.
//! - Two decimals are ordered as the numbers they denote ([`number`]): by
//!   their coefficients multiplied across by the other's power of ten, which
//!   is the order of two fractions of positive denominators. Within one scale
//!   it is a total order of the coefficients ([`lemma_number_is_total_at`]);
//!   across scales it reverses, it is transitive, and it is equal exactly when
//!   the numbers are one ([`lemma_number_reverses`],
//!   [`lemma_number_is_transitive`]).
//! - A rounding of the exact quotient `n / d`, `d > 0`, by one of IEEE 754's
//!   five rounding-direction attributes (section 4.3), each by its definition
//!   ([`rounded`]): `toward_negative` is the floor, `toward_positive` the
//!   ceiling, `toward_zero` the one of the two nearer zero, and the two
//!   nearest modes the nearer integer, a tie going to the even one or to the
//!   one of larger magnitude. The modes are numbered by the carriers of
//!   `enum:Rounding` (D4): `ties_to_even` 0, `ties_to_away` 1,
//!   `toward_positive` 2, `toward_negative` 3, `toward_zero` 4. Each gives
//!   the floor or the integer after it ([`lemma_rounded_between`]).
//! - `quantize` is a value at another scale ([`at_scale`]), a rounding product
//!   is the exact product at the scale named ([`at_scale`] of the product),
//!   a rounding quotient is the exact quotient at the scale named
//!   ([`quotient`]), and a binary number made a decimal is the exact value of
//!   its sign, significand and exponent at the scale named ([`binary`]).

use super::order::{integer, is_total_order, reversed};
use core::cmp::Ordering;
use vstd::prelude::*;

verus! {

/// `10^k`.
pub open spec fn pow10(k: nat) -> int
    decreases k,
{
    if k == 0 {
        1
    } else {
        10 * pow10((k - 1) as nat)
    }
}

/// `2^k`.
pub open spec fn pow2(k: nat) -> int
    decreases k,
{
    if k == 0 {
        1
    } else {
        2 * pow2((k - 1) as nat)
    }
}

/// A coefficient of at most `digits` digits: a value of `decimal(digits, s)`
/// for every scale `s`.
pub open spec fn within(c: int, digits: nat) -> bool {
    -(pow10(digits) - 1) <= c && c <= pow10(digits) - 1
}

/// The larger of two scales: the scale of a sum, a difference and a
/// comparison.
pub open spec fn larger(a: nat, b: nat) -> nat {
    if a >= b {
        a
    } else {
        b
    }
}

/// The coefficient `c` of scale `s` at the scale `to`, `to >= s`: the same
/// number.
pub open spec fn aligned(c: int, s: nat, to: nat) -> int {
    c * pow10((to - s) as nat)
}

/// The coefficient of the sum of `a` of scale `sa` and `b` of scale `sb`, at
/// the larger scale.
pub open spec fn sum(a: int, sa: nat, b: int, sb: nat) -> int {
    aligned(a, sa, larger(sa, sb)) + aligned(b, sb, larger(sa, sb))
}

/// The coefficient of the difference of `a` of scale `sa` and `b` of scale
/// `sb`, at the larger scale.
pub open spec fn difference(a: int, sa: nat, b: int, sb: nat) -> int {
    aligned(a, sa, larger(sa, sb)) - aligned(b, sb, larger(sa, sb))
}

/// The order of the numbers `a / 10^sa` and `b / 10^sb`: of the coefficients
/// multiplied across by the other's power of ten.
pub open spec fn number(a: int, sa: nat, b: int, sb: nat) -> Ordering {
    integer(a * pow10(sb), b * pow10(sa))
}

/// The order of the values of one scale `s`, as a comparison.
pub open spec fn by_number_at(s: nat) -> spec_fn(int, int) -> Ordering {
    |a: int, b: int| number(a, s, b, s)
}

/// The floor of `n / d`, `d > 0`: Verus's division of integers is Euclidean,
/// which is the floor where the divisor is positive.
pub open spec fn floor(n: int, d: int) -> int {
    n / d
}

/// The ceiling of `n / d`, `d > 0`.
pub open spec fn ceiling(n: int, d: int) -> int {
    -((-n) / d)
}

/// The integer nearest `n / d`, `d > 0`; a tie goes to the one of larger
/// magnitude where `away`, and to the even one where not.
pub open spec fn nearest(n: int, d: int, away: bool) -> int {
    let f = n / d;
    let twice = 2 * (n - f * d);
    if twice < d {
        f
    } else if twice > d {
        f + 1
    } else if away {
        if n >= 0 {
            f + 1
        } else {
            f
        }
    } else if f % 2 == 0 {
        f
    } else {
        f + 1
    }
}

/// `n / d`, `d > 0`, rounded to an integer by the mode whose carrier is
/// `mode`.
pub open spec fn rounded(n: int, d: int, mode: int) -> int {
    if mode == 0 {
        nearest(n, d, false)
    } else if mode == 1 {
        nearest(n, d, true)
    } else if mode == 2 {
        ceiling(n, d)
    } else if mode == 3 {
        floor(n, d)
    } else if n >= 0 {
        floor(n, d)
    } else {
        ceiling(n, d)
    }
}

/// The coefficient `c` of scale `s` at the scale `t`: exact where `t >= s`,
/// and rounded by `mode` where `t < s`. It is `quantize` (D4), and with `c` a
/// product of coefficients and `s` the sum of their scales, `roundingMul`.
pub open spec fn at_scale(c: int, s: nat, t: nat, mode: int) -> int {
    if t >= s {
        c * pow10((t - s) as nat)
    } else {
        rounded(c, pow10((s - t) as nat), mode)
    }
}

/// The quotient of `a` of scale `sa` by `b` of scale `sb`, `b != 0`, at the
/// scale `t`, rounded once by `mode`: `a 10^(sb + t) / (b 10^sa)`, its
/// divisor made positive.
pub open spec fn quotient(a: int, sa: nat, b: int, sb: nat, t: nat, mode: int) -> int {
    if b > 0 {
        rounded(a * pow10(sb + t), b * pow10(sa), mode)
    } else {
        rounded(-a * pow10(sb + t), -b * pow10(sa), mode)
    }
}

/// The binary number of sign `negative`, significand `m` and exponent `e`,
/// `(-1)^negative m 2^e`, at the scale `t`: exact where `e >= 0`, and rounded
/// once by `mode` where `e < 0` (IEEE 754, section 5.4.2).
pub open spec fn binary(negative: bool, m: int, e: int, t: nat, mode: int) -> int {
    let n = if negative {
        -m
    } else {
        m
    };
    if e >= 0 {
        n * pow2(e as nat) * pow10(t)
    } else {
        rounded(n * pow10(t), pow2((-e) as nat), mode)
    }
}

/// A power of ten is positive.
pub proof fn lemma_pow10_positive(k: nat)
    ensures
        pow10(k) >= 1,
    decreases k,
{
    if k > 0 {
        lemma_pow10_positive((k - 1) as nat);
    }
}

/// `10^(a + b)` is `10^a 10^b`.
pub proof fn lemma_pow10_adds(a: nat, b: nat)
    ensures
        pow10(a + b) == pow10(a) * pow10(b),
    decreases b,
{
    if b > 0 {
        lemma_pow10_adds(a, (b - 1) as nat);
        assert(pow10(a + b) == 10 * pow10((a + b - 1) as nat));
        assert((a + b - 1) as nat == a + (b - 1) as nat);
        assert(pow10(b) == 10 * pow10((b - 1) as nat));
        assert(10 * (pow10(a) * pow10((b - 1) as nat)) == pow10(a) * (10 * pow10(
            (b - 1) as nat,
        ))) by (nonlinear_arith);
    }
}

/// A larger power of ten is no smaller.
pub proof fn lemma_pow10_grows(a: nat, b: nat)
    requires
        a <= b,
    ensures
        pow10(a) <= pow10(b),
    decreases b - a,
{
    if a < b {
        lemma_pow10_grows(a, (b - 1) as nat);
        lemma_pow10_positive((b - 1) as nat);
    }
}

/// A power of ten past the zeroth is even: ten times the one before.
pub proof fn lemma_pow10_even(k: nat)
    requires
        k >= 1,
    ensures
        pow10(k) == 10 * pow10((k - 1) as nat),
        pow10(k) % 2 == 0,
{
}

/// A power of two is positive.
pub proof fn lemma_pow2_positive(k: nat)
    ensures
        pow2(k) >= 1,
    decreases k,
{
    if k > 0 {
        lemma_pow2_positive((k - 1) as nat);
    }
}

/// `2^(a + b)` is `2^a 2^b`.
pub proof fn lemma_pow2_adds(a: nat, b: nat)
    ensures
        pow2(a + b) == pow2(a) * pow2(b),
    decreases b,
{
    if b > 0 {
        lemma_pow2_adds(a, (b - 1) as nat);
        assert(pow2(a + b) == 2 * pow2((a + b - 1) as nat));
        assert((a + b - 1) as nat == a + (b - 1) as nat);
        assert(pow2(b) == 2 * pow2((b - 1) as nat));
        assert(2 * (pow2(a) * pow2((b - 1) as nat)) == pow2(a) * (2 * pow2((b - 1) as nat)))
            by (nonlinear_arith);
    }
}

/// A larger power of two is no smaller.
pub proof fn lemma_pow2_grows(a: nat, b: nat)
    requires
        a <= b,
    ensures
        pow2(a) <= pow2(b),
    decreases b - a,
{
    if a < b {
        lemma_pow2_grows(a, (b - 1) as nat);
        lemma_pow2_positive((b - 1) as nat);
    }
}

/// The powers the arithmetic's widths are judged by, as numbers.
pub proof fn lemma_powers()
    ensures
        pow10(19) == 10000000000000000000,
        pow10(37) == 10000000000000000000000000000000000000,
        pow10(38) == 100000000000000000000000000000000000000,
        pow10(76) == 10000000000000000000000000000000000000000000000000000000000000000000000000000,
        pow2(64) == 18446744073709551616,
        pow2(127) == 170141183460469231731687303715884105728,
        pow2(128) == 340282366920938463463374607431768211456,
        pow2(191) == 3138550867693340381917894711603833208051177722232017256448,
        pow2(192) == 6277101735386680763835789423207666416102355444464034512896,
{
    // Each power is evaluated by itself, by Verus's interpreter of the
    // definitions, so no query unfolds a definition 77 or 193 times.
    assert(pow10(19) == 10000000000000000000) by (compute_only);
    assert(pow10(37) == 10000000000000000000000000000000000000) by (compute_only);
    assert(pow10(38) == 100000000000000000000000000000000000000) by (compute_only);
    assert(pow10(76) == 10000000000000000000000000000000000000000000000000000000000000000000000000000) by (compute_only);
    assert(pow2(64) == 18446744073709551616) by (compute_only);
    assert(pow2(127) == 170141183460469231731687303715884105728) by (compute_only);
    assert(pow2(128) == 340282366920938463463374607431768211456) by (compute_only);
    assert(pow2(191) == 3138550867693340381917894711603833208051177722232017256448) by (compute_only);
    assert(pow2(192) == 6277101735386680763835789423207666416102355444464034512896) by (compute_only);
}

/// Each mode rounds `n / d` to its floor or to the integer after it.
pub proof fn lemma_rounded_between(n: int, d: int, mode: int)
    requires
        d > 0,
    ensures
        n / d <= rounded(n, d, mode) <= n / d + 1,
        n % d == 0 ==> rounded(n, d, mode) == n / d,
{
    let q = n / d;
    let r = n % d;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n, d);
    vstd::arithmetic::div_mod::lemma_mod_bound(n, d);
    assert(n == q * d + r);
    if r == 0 {
        assert(-n == (-q) * d + 0) by (nonlinear_arith)
            requires
                n == q * d + r,
                r == 0,
        ;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-n, d, -q, 0);
    } else {
        assert(-n == (-q - 1) * d + (d - r)) by (nonlinear_arith)
            requires
                n == q * d + r,
        ;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-n, d, -q - 1, d - r);
    }
}

/// Two decimals compare as their reverse reversed.
pub proof fn lemma_number_reverses(a: int, sa: nat, b: int, sb: nat)
    ensures
        number(a, sa, b, sb) == reversed(number(b, sb, a, sa)),
{
}

/// Of three decimals of any scales, the first below the second below the third
/// is below the third.
pub proof fn lemma_number_is_transitive(a: int, sa: nat, b: int, sb: nat, c: int, sc: nat)
    requires
        number(a, sa, b, sb) == Ordering::Less,
        number(b, sb, c, sc) == Ordering::Less,
    ensures
        number(a, sa, c, sc) == Ordering::Less,
{
    let (pa, pb, pc) = (pow10(sa), pow10(sb), pow10(sc));
    lemma_pow10_positive(sa);
    lemma_pow10_positive(sb);
    lemma_pow10_positive(sc);
    assert(a * pb < b * pa);
    assert(b * pc < c * pb);
    assert(a * pb * pc < b * pa * pc) by (nonlinear_arith)
        requires
            a * pb < b * pa,
            pc > 0,
    ;
    assert(b * pc * pa < c * pb * pa) by (nonlinear_arith)
        requires
            b * pc < c * pb,
            pa > 0,
    ;
    assert(a * pc * pb < c * pa * pb) by (nonlinear_arith)
        requires
            a * pb * pc < b * pa * pc,
            b * pc * pa < c * pb * pa,
    ;
    assert(a * pc < c * pa) by (nonlinear_arith)
        requires
            a * pc * pb < c * pa * pb,
            pb > 0,
    ;
}

/// Within one scale, decimals compare by their coefficients, a total order of
/// the values of every type of that scale.
pub proof fn lemma_number_is_total_at(s: nat)
    ensures
        is_total_order(by_number_at(s)),
{
    let cmp = by_number_at(s);
    let p = pow10(s);
    lemma_pow10_positive(s);
    assert forall|a: int, b: int| #[trigger] cmp(a, b) == reversed(cmp(b, a)) by {
        assert(cmp(a, b) == number(a, s, b, s));
        assert(cmp(b, a) == number(b, s, a, s));
    }
    assert forall|a: int, b: int| (#[trigger] cmp(a, b) == Ordering::Equal) <==> a == b by {
        assert(cmp(a, b) == number(a, s, b, s));
        assert((a * p == b * p) <==> a == b) by (nonlinear_arith)
            requires
                p > 0,
        ;
    }
    assert forall|a: int, b: int, c: int|
        #![trigger cmp(a, b), cmp(b, c)]
        cmp(a, b) == Ordering::Less && cmp(b, c) == Ordering::Less implies cmp(a, c)
            == Ordering::Less by {
        assert(cmp(a, b) == number(a, s, b, s));
        assert(cmp(b, c) == number(b, s, c, s));
        assert(cmp(a, c) == number(a, s, c, s));
    }
}

} // verus!
