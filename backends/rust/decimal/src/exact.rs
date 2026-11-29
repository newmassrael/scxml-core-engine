// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The exact arithmetic of decimals over their coefficients (docs/adr/0162,
//! D2 to D5 and D7), proved by Verus (D13; docs/adr/0115, D13).
//!
//! A value of `decimal(p, s)` is its coefficient `c`, an integer of at most
//! `p` digits, the number `c / 10^s`. Each operation here takes coefficients
//! with their scales and the precision of its result, computes the exact
//! result, rounds it once where the operation names a scale and a mode, and
//! answers the coefficient, or [`Failure::Overflow`] where it has more digits
//! than the precision allows. Nothing is computed in binary floating point,
//! and no intermediate is computed in a width it could pass: an alignment, a
//! sum, a difference and a product are computed in 256 bits, a
//! rounding sheds digits by dividing 256 bits by a power of ten of at most 19
//! digits, and a quotient is found by long division, its numerator's digits
//! taken one at a time and never built whole.
//!
//! The contracts are read by Verus and by nothing else: without
//! `cfg(verus_only)` this file is the plain Rust it compiles as, and needs no
//! crate. Each public operation's contract is the specification of
//! `backends/rust/formal-spec/decimal.rs`, which this file includes by path
//! with `compare.rs`:
//!
//! - T1: [`sum`], [`difference`] and [`product`] give the exact result, of
//!   the coefficients aligned to the larger scale, and [`compare`] the order
//!   of the numbers, for every value of their types;
//! - T2: [`quantize`], [`rounding_product`], [`rounding_quotient`] and
//!   [`from_binary`] give the exact result rounded once as each of the five
//!   modes defines it;
//! - T3: that order is a total order of the values of each scale, and across
//!   scales the order of the numbers (the lemmas of `decimal.rs`).
//!
//! The lemmas at the end say why the usual result types of D3 and D4 hold
//! every result. `docs/formal/proofs.json` declares the proof, what it
//! includes, and the changes of this code it must refuse.
//!
//! A loop is no function of this file: its invariant is an attribute on an
//! expression, which stable Rust does not take. Every repetition is a
//! recursion, whose measure its contract states.

use core::cmp::Ordering;

#[cfg(verus_only)]
use vstd::prelude::*;

/// The comparison of every value, a decimal's order among them.
#[cfg(verus_only)]
#[path = "../../formal-spec/compare.rs"]
pub mod order;

/// The specification each operation here is proved to compute.
#[cfg(verus_only)]
#[path = "../../formal-spec/decimal.rs"]
pub mod spec;

/// The five rounding-direction attributes of IEEE 754 (section 4.3), the values
/// of the standard library's `enum:Rounding` (docs/adr/0162, D4).
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// The nearest integer, a tie to the even one.
    TiesToEven,
    /// The nearest integer, a tie to the one of larger magnitude.
    TiesToAway,
    /// The ceiling.
    TowardPositive,
    /// The floor.
    TowardNegative,
    /// The one of the floor and the ceiling nearer zero.
    TowardZero,
}

/// Why an operation has no value, by the names `SCE_FORGE.md` section 3.4.1
/// gives every failure of an operation.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The result has more digits than its type's precision.
    Overflow,
    /// A quotient's divisor is zero.
    DivideByZero,
    /// An input is outside the operation's domain: a binary number that is
    /// not finite, made a decimal.
    Precondition,
}

/// Where the remainder `r` of a division by `d` lies against half the
/// divisor: all that a mode reads of it.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Remainder {
    /// `r` is zero: the division is exact.
    Zero,
    /// `0 < r < d / 2`.
    Below,
    /// `r = d / 2`.
    Tie,
    /// `d / 2 < r < d`.
    Above,
}

/// An unsigned integer of 256 bits, `hi 2^128 + lo`: wide enough for a
/// coefficient aligned by a power of ten, for a sum of two of them, and for a
/// product of two coefficients, each below `10^76 < 2^253`.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Debug, Clone, Copy)]
struct Wide {
    hi: u128,
    lo: u128,
}

/// `10^k`, for `k` at most 38.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(power =>
    requires
        k <= 38,
    ensures
        power as int == spec::pow10(k as nat),
    decreases k,
))]
pub fn ten_to(k: u32) -> u128 {
    if k == 0 {
        return 1;
    }
    let below = ten_to(k - 1);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow10_grows((k - 1) as nat, 37);
    }
    10 * below
}

/// `2^k`, for `k` at most 127.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(power =>
    requires
        k <= 127,
    ensures
        power as int == spec::pow2(k as nat),
    decreases k,
))]
fn two_to(k: u32) -> u128 {
    if k == 0 {
        return 1;
    }
    let below = two_to(k - 1);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow2_grows((k - 1) as nat, 126);
        assert(spec::pow2(127) == 2 * spec::pow2(126));
    }
    2 * below
}

/// The largest coefficient of `precision` digits, `10^precision - 1`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(most =>
    requires
        1 <= precision <= 38,
    ensures
        most as int == spec::pow10(precision as nat) - 1,
        (most as int) < spec::pow10(38),
))]
fn largest(precision: u32) -> u128 {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_pow10_positive(precision as nat);
        spec::lemma_pow10_grows(precision as nat, 38);
    }
    ten_to(precision) - 1
}

/// `x` as a wide integer.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(wide =>
    ensures
        value(wide) == x as int,
))]
fn widen(x: u128) -> Wide {
    Wide { hi: 0, lo: x }
}

/// Whether `a` is below `b`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(less =>
    ensures
        less == (value(a) < value(b)),
))]
fn below(a: Wide, b: Wide) -> bool {
    a.hi < b.hi || (a.hi == b.hi && a.lo < b.lo)
}

/// `a + b`, where it is below `2^256`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(total =>
    requires
        value(a) + value(b) < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
    ensures
        value(total) == value(a) + value(b),
))]
fn plus(a: Wide, b: Wide) -> Wide {
    if a.lo > u128::MAX - b.lo {
        Wide {
            hi: a.hi + b.hi + 1,
            lo: a.lo - (u128::MAX - b.lo) - 1,
        }
    } else {
        Wide {
            hi: a.hi + b.hi,
            lo: a.lo + b.lo,
        }
    }
}

/// `a - b`, where `b` is not above `a`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(rest =>
    requires
        value(a) >= value(b),
    ensures
        value(rest) == value(a) - value(b),
))]
fn minus(a: Wide, b: Wide) -> Wide {
    if a.lo < b.lo {
        Wide {
            hi: a.hi - b.hi - 1,
            lo: u128::MAX - (b.lo - a.lo) + 1,
        }
    } else {
        Wide {
            hi: a.hi - b.hi,
            lo: a.lo - b.lo,
        }
    }
}

/// `10 a`, where it is below `2^256`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(tenfold =>
    requires
        value(a) * 10 < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
    ensures
        value(tenfold) == value(a) * 10,
))]
fn times_ten(a: Wide) -> Wide {
    let twice = plus(a, a);
    let four = plus(twice, twice);
    let eight = plus(four, four);
    plus(eight, twice)
}

/// The two halves of 64 bits of `x`, the high one first.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(halves =>
    ensures
        (halves.0 as int) < 18446744073709551616,
        (halves.1 as int) < 18446744073709551616,
        x as int == halves.0 as int * 18446744073709551616 + halves.1 as int,
))]
fn split(x: u128) -> (u128, u128) {
    #[cfg(verus_only)]
    proof! {
        lemma_divided(x as int, 18446744073709551616);
        assert(x as int / 18446744073709551616 < 18446744073709551616);
    }
    (x / 18446744073709551616, x % 18446744073709551616)
}

/// `a b`, exact.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(whole =>
    ensures
        value(whole) == a as int * b as int,
))]
fn times(a: u128, b: u128) -> Wide {
    let (a1, a0) = split(a);
    let (b1, b0) = split(b);
    #[cfg(verus_only)]
    proof! {
        lemma_halves_multiply(a as int, b as int, a1 as int, a0 as int, b1 as int, b0 as int);
    }
    let low = Wide {
        hi: a1 * b1,
        lo: a0 * b0,
    };
    let (c1, c0) = split(a1 * b0);
    let (d1, d0) = split(a0 * b1);
    let first = Wide {
        hi: c1,
        lo: c0 * 18446744073709551616,
    };
    let second = Wide {
        hi: d1,
        lo: d0 * 18446744073709551616,
    };
    #[cfg(verus_only)]
    proof! {
        assert(value(first) == (a1 * b0) as int * 18446744073709551616);
        assert(value(second) == (a0 * b1) as int * 18446744073709551616);
    }
    plus(plus(low, first), second)
}

/// `x` divided by `d`, `0 < d < 2^64`, by its four limbs of 64 bits from
/// the high one: the quotient and the remainder.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(parts =>
    requires
        0 < d,
    ensures
        value(x) == value(parts.0) * d as int + parts.1 as int,
        (parts.1 as int) < (d as int),
))]
fn divide_small(x: Wide, d: u64) -> (Wide, u64) {
    let divisor = d as u128;
    let (h1, h0) = split(x.hi);
    let (l1, l0) = split(x.lo);
    #[cfg(verus_only)]
    proof! {
        lemma_limb(h1 as int, divisor as int);
    }
    let q3 = h1 / divisor;
    let r3 = h1 % divisor;
    let t2 = r3 * 18446744073709551616 + h0;
    #[cfg(verus_only)]
    proof! {
        lemma_limb(t2 as int, divisor as int);
    }
    let q2 = t2 / divisor;
    let r2 = t2 % divisor;
    let t1 = r2 * 18446744073709551616 + l1;
    #[cfg(verus_only)]
    proof! {
        lemma_limb(t1 as int, divisor as int);
    }
    let q1 = t1 / divisor;
    let r1 = t1 % divisor;
    let t0 = r1 * 18446744073709551616 + l0;
    #[cfg(verus_only)]
    proof! {
        lemma_limb(t0 as int, divisor as int);
    }
    let q0 = t0 / divisor;
    let r0 = t0 % divisor;
    let quotient = Wide {
        hi: q3 * 18446744073709551616 + q2,
        lo: q1 * 18446744073709551616 + q0,
    };
    #[cfg(verus_only)]
    proof! {
        lemma_limbs_divided(
            x.hi as int, x.lo as int, h1 as int, h0 as int, l1 as int, l0 as int,
            q3 as int, q2 as int, q1 as int, q0 as int,
            r3 as int, r2 as int, r1 as int, r0 as int, divisor as int,
        );
        let whole = (q3 as int * 18446744073709551616 + q2 as int) * 340282366920938463463374607431768211456 + q1 as int * 18446744073709551616 + q0 as int;
        assert(value(quotient) == whole);
        assert(divisor as int == d as int);
        assert(value(x) == value(quotient) * (d as int) + r0 as int) by (nonlinear_arith)
            requires
                value(x) == whole * (divisor as int) + r0 as int,
                value(quotient) == whole,
                divisor as int == d as int,
        ;
    }
    (quotient, r0 as u64)
}

/// `n` with its last `k` digits shed: the quotient `n / 10^k`, and where the
/// remainder lies against half of `10^k`. The digits go at most 19 at a time,
/// each a division by a power of ten that fits 64 bits.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(shed =>
    requires
        k <= 76,
    ensures
        value(shed.0) == value(n) / spec::pow10(k as nat),
        classifies(shed.1, value(n) % spec::pow10(k as nat), spec::pow10(k as nat)),
    decreases k,
))]
fn shed(n: Wide, k: u32) -> (Wide, Remainder) {
    if k == 0 {
        #[cfg(verus_only)]
        proof! {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(value(n), 1, value(n), 0);
        }
        return (n, Remainder::Zero);
    }
    let step: u32 = if k > 19 { 19 } else { k };
    let (high, low) = shed(n, k - step);
    let unit = ten_to(step);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow10_grows(step as nat, 19);
        spec::lemma_pow10_even(step as nat);
        spec::lemma_pow10_positive((step - 1) as nat);
        spec::lemma_pow10_positive((k - step) as nat);
        spec::lemma_pow10_adds(step as nat, (k - step) as nat);
        assert(step as nat + (k - step) as nat == k as nat);
    }
    let (quotient, dropped) = divide_small(high, unit as u64);
    let digits = dropped as u128;
    let rest = if 2 * digits < unit {
        if digits == 0 && matches!(low, Remainder::Zero) {
            Remainder::Zero
        } else {
            Remainder::Below
        }
    } else if 2 * digits == unit {
        if matches!(low, Remainder::Zero) {
            Remainder::Tie
        } else {
            Remainder::Above
        }
    } else {
        Remainder::Above
    };
    #[cfg(verus_only)]
    proof! {
        assert((unit as u64) as int == unit as int);
        assert(digits as int == dropped as int);
        lemma_shed_step(
            value(n), value(high), value(quotient), digits as int, unit as int,
            spec::pow10((k - step) as nat), low, rest,
        );
    }
    (quotient, rest)
}

/// `10 r` divided by `d`, where `10 r < 10 d`: the digit of a long division
/// and its remainder, by as many subtractions of `d` as the digit is.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(parts =>
    requires
        0 < value(d),
        value(tenfold) < value(d) * 10,
    ensures
        value(tenfold) == parts.0 as int * value(d) + value(parts.1),
        value(parts.1) < value(d),
        parts.0 < 10,
    decreases value(tenfold),
))]
fn digit(tenfold: Wide, d: Wide) -> (u128, Wide) {
    if below(tenfold, d) {
        return (0, tenfold);
    }
    let (g, rest) = digit(minus(tenfold, d), d);
    #[cfg(verus_only)]
    proof! {
        assert(value(tenfold) == (g + 1) as int * value(d) + value(rest) && g + 1 < 10)
            by (nonlinear_arith)
            requires
                value(tenfold) - value(d) == g as int * value(d) + value(rest),
                0 <= value(rest),
                value(tenfold) < value(d) * 10,
                0 < value(d),
        ;
    }
    (g + 1, rest)
}

/// Long division carried on for `left` more digits of its numerator, each a
/// zero: `(q d + r) 10^left` divided by `d`, given the quotient `q` so far and
/// its remainder `r < d`; or `None` once the quotient passes `limit`, which
/// no later digit brings it back below.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        0 < value(d),
        value(d) * 10 < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
        value(r) < value(d),
        q <= limit,
        (limit as int) < spec::pow10(38),
    ensures
        match answer {
            Some(parts) => {
                &&& (q as int * value(d) + value(r)) * spec::pow10(left as nat) == parts.0 as int
                    * value(d) + value(parts.1)
                &&& value(parts.1) < value(d)
                &&& parts.0 <= limit
            },
            None => (q as int * value(d) + value(r)) * spec::pow10(left as nat) / value(d) > limit as int,
        },
    decreases left,
))]
fn feed(q: u128, r: Wide, d: Wide, left: u32, limit: u128) -> Option<(u128, Wide)> {
    if left == 0 {
        return Some((q, r));
    }
    let (g, rest) = digit(times_ten(r), d);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        lemma_divided(limit as int - g as int, 10);
        lemma_fed(q as int, value(r), value(d), g as int, value(rest), left as nat, limit as int);
    }
    if g > limit || q > (limit - g) / 10 {
        return None;
    }
    feed(q * 10 + g, rest, d, left - 1, limit)
}

/// `n 10^places` divided by `d` by long division, the numerator's digits
/// taken as the division goes: the quotient and where the remainder lies
/// against half the divisor, or `None` where the quotient passes `limit`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        0 < value(d),
        value(d) * 10 < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
        (limit as int) < spec::pow10(38),
    ensures
        match answer {
            Some(parts) => {
                &&& parts.0 as int == n as int * spec::pow10(places as nat) / value(d)
                &&& classifies(parts.1, n as int * spec::pow10(places as nat) % value(d), value(d))
                &&& parts.0 <= limit
            },
            None => n as int * spec::pow10(places as nat) / value(d) > limit as int,
        },
))]
fn divide_long(n: u128, d: Wide, places: u32, limit: u128) -> Option<(u128, Remainder)> {
    let numerator = widen(n);
    let (q, r) = if below(numerator, d) {
        #[cfg(verus_only)]
        proof! {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n as int, value(d), 0, n as int);
        }
        (0, numerator)
    } else {
        let whole = n / d.lo;
        let left = widen(n % d.lo);
        #[cfg(verus_only)]
        proof! {
            lemma_divided(n as int, d.lo as int);
            assert(value(d) == d.lo as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                n as int, value(d), whole as int, value(left),
            );
        }
        (whole, left)
    };
    #[cfg(verus_only)]
    proof! {
        let p = spec::pow10(places as nat);
        spec::lemma_pow10_positive(places as nat);
        lemma_divided(n as int, value(d));
        assert(n as int == q as int * value(d) + value(r));
        assert((q as int * value(d) + value(r)) * p == n as int * p);
        lemma_scaled_quotient(n as int, p, value(d));
    }
    if q > limit {
        return None;
    }
    match feed(q, r, d, places, limit) {
        None => None,
        Some((quotient, rest)) => {
            #[cfg(verus_only)]
            proof! {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    n as int * spec::pow10(places as nat), value(d), quotient as int, value(rest),
                );
            }
            let half = against_half(rest, d);
            Some((quotient, half))
        }
    }
}

/// Where `r < d` lies against half of `d`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(rest =>
    requires
        value(r) < value(d),
        value(d) * 10 < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
    ensures
        classifies(rest, value(r), value(d)),
))]
fn against_half(r: Wide, d: Wide) -> Remainder {
    let twice = plus(r, r);
    if r.hi == 0 && r.lo == 0 {
        Remainder::Zero
    } else if below(twice, d) {
        Remainder::Below
    } else if below(d, twice) {
        Remainder::Above
    } else {
        Remainder::Tie
    }
}

/// `2^k` as a wide integer, for `k` at most 192.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(power =>
    requires
        k <= 192,
    ensures
        value(power) == spec::pow2(k as nat),
))]
fn power_of_two(k: u32) -> Wide {
    if k < 128 {
        return Wide {
            hi: 0,
            lo: two_to(k),
        };
    }
    let high = two_to(k - 128);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow2_adds((k - 128) as nat, 128);
        assert((k - 128) as nat + 128 == k as nat);
        assert(spec::pow2((k - 128) as nat) * spec::pow2(128) == high as int * 340282366920938463463374607431768211456);
    }
    Wide { hi: high, lo: 0 }
}

/// Whether a magnitude `q` that a division left, `negative` when the exact
/// result is below zero, is raised by one under `mode` (IEEE 754, section
/// 4.3): `odd` when `q` is odd, and `rest` where the remainder lies.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(up =>
    ensures
        up == raises(negative, odd, rest, mode),
))]
fn raises_magnitude(negative: bool, odd: bool, rest: Remainder, mode: Rounding) -> bool {
    let inexact = !matches!(rest, Remainder::Zero);
    let tie = matches!(rest, Remainder::Tie);
    let above = matches!(rest, Remainder::Above);
    match mode {
        Rounding::TiesToEven => above || (tie && odd),
        Rounding::TiesToAway => above || tie,
        Rounding::TowardPositive => !negative && inexact,
        Rounding::TowardNegative => negative && inexact,
        Rounding::TowardZero => false,
    }
}

/// The coefficient of sign `negative` and magnitude `m`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(c =>
    requires
        (m as int) <= spec::pow10(38),
    ensures
        c as int == signed(negative, m as int),
))]
fn signed_value(negative: bool, m: u128) -> i128 {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
    }
    let held = m as i128;
    if negative {
        -held
    } else {
        held
    }
}

/// The magnitude of a coefficient.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(m =>
    requires
        spec::within(c as int, 38),
    ensures
        m as int == magnitude_of(c as int),
        (m as int) < spec::pow10(38),
))]
fn magnitude(c: i128) -> u128 {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
    }
    if c < 0 {
        (-c) as u128
    } else {
        c as u128
    }
}

/// The result of sign `negative` and magnitude `m`, or `Overflow` where `m`
/// passes `most`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        (most as int) < spec::pow10(38),
    ensures
        outcome(answer, signed(negative, value(m)), most as int),
))]
fn settle(negative: bool, m: Wide, most: u128) -> Result<i128, Failure> {
    if m.hi != 0 || m.lo > most {
        return Err(Failure::Overflow);
    }
    Ok(signed_value(negative, m.lo))
}

/// The magnitude `q` a division left, raised by one where `mode` says, with
/// its sign, or `Overflow` where it passes `most`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        (q as int) < spec::pow10(38),
        (most as int) < spec::pow10(38),
    ensures
        outcome(
            answer,
            signed(negative, q as int + if raises(negative, q % 2 == 1, rest, mode) { 1int } else { 0int }),
            most as int,
        ),
))]
fn finish(
    q: u128,
    rest: Remainder,
    negative: bool,
    mode: Rounding,
    most: u128,
) -> Result<i128, Failure> {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
    }
    let m = if raises_magnitude(negative, q % 2 == 1, rest, mode) {
        q + 1
    } else {
        q
    };
    settle(negative, widen(m), most)
}

/// The larger of two scales, which a sum, a difference and a comparison align
/// both operands to.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(scale =>
    ensures
        scale as nat == spec::larger(sa as nat, sb as nat),
))]
fn common_scale(sa: u32, sb: u32) -> u32 {
    if sa >= sb {
        sa
    } else {
        sb
    }
}

/// The magnitude `m` of a coefficient aligned by `k` places, `m 10^k`,
/// computed in 256 bits.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(aligned =>
    requires
        (m as int) < spec::pow10(38),
        k <= 38,
    ensures
        value(aligned) == m as int * spec::pow10(k as nat),
        value(aligned) < spec::pow10(76),
))]
fn align(m: u128, k: u32) -> Wide {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow10_grows(k as nat, 38);
        spec::lemma_pow10_positive(k as nat);
        lemma_below_both(m as int, spec::pow10(k as nat));
    }
    times(m, ten_to(k))
}

/// The order of two wide integers.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(found =>
    ensures
        found == order::integer(value(x), value(y)),
))]
fn wide_order(x: Wide, y: Wide) -> Ordering {
    if below(x, y) {
        Ordering::Less
    } else if below(y, x) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// The sum of the signed values `x` and `y`, each below `10^76`, or `Overflow`
/// where it passes `most`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        value(x) < spec::pow10(76),
        value(y) < spec::pow10(76),
        (most as int) < spec::pow10(38),
    ensures
        outcome(answer, signed(nx, value(x)) + signed(ny, value(y)), most as int),
))]
fn combined(nx: bool, x: Wide, ny: bool, y: Wide, most: u128) -> Result<i128, Failure> {
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
    }
    if nx == ny {
        settle(nx, plus(x, y), most)
    } else if below(x, y) {
        settle(ny, minus(y, x), most)
    } else {
        settle(nx, minus(x, y), most)
    }
}

/// The sum of `a` of scale `sa` and `b` of scale `sb`, exact at the larger
/// scale, or `Overflow` where it has more than `precision` digits
/// (docs/adr/0162, D3).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        sa <= 38,
        sb <= 38,
        1 <= precision <= 38,
    ensures
        outcome(
            answer,
            spec::sum(a as int, sa as nat, b as int, sb as nat),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn sum(a: i128, sa: u32, b: i128, sb: u32, precision: u32) -> Result<i128, Failure> {
    let scale = common_scale(sa, sb);
    let x = align(magnitude(a), scale - sa);
    let y = align(magnitude(b), scale - sb);
    #[cfg(verus_only)]
    proof! {
        lemma_signed_scaled(a as int, spec::pow10((scale - sa) as nat));
        lemma_signed_scaled(b as int, spec::pow10((scale - sb) as nat));
    }
    combined(a < 0, x, b < 0, y, largest(precision))
}

/// The difference of `a` of scale `sa` and `b` of scale `sb`, exact at the
/// larger scale, or `Overflow` where it has more than `precision` digits
/// (docs/adr/0162, D3).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        sa <= 38,
        sb <= 38,
        1 <= precision <= 38,
    ensures
        outcome(
            answer,
            spec::difference(a as int, sa as nat, b as int, sb as nat),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn difference(a: i128, sa: u32, b: i128, sb: u32, precision: u32) -> Result<i128, Failure> {
    let scale = common_scale(sa, sb);
    let x = align(magnitude(a), scale - sa);
    let y = align(magnitude(b), scale - sb);
    #[cfg(verus_only)]
    proof! {
        lemma_signed_scaled(a as int, spec::pow10((scale - sa) as nat));
        lemma_signed_scaled(b as int, spec::pow10((scale - sb) as nat));
    }
    combined(a < 0, x, b >= 0, y, largest(precision))
}

/// The product of `a` and `b`, exact at the sum of their scales, or
/// `Overflow` where it has more than `precision` digits (docs/adr/0162, D3).
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        1 <= precision <= 38,
    ensures
        outcome(answer, a as int * b as int, spec::pow10(precision as nat) - 1),
))]
pub fn product(a: i128, b: i128, precision: u32) -> Result<i128, Failure> {
    let whole = times(magnitude(a), magnitude(b));
    #[cfg(verus_only)]
    proof! {
        lemma_signed_product(a as int, b as int);
    }
    settle((a < 0) != (b < 0), whole, largest(precision))
}

/// The order of the numbers `a` of scale `sa` and `b` of scale `sb` denote,
/// whatever their types (docs/adr/0162, D2): both aligned to the larger scale,
/// in 256 bits, and compared.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(found =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        sa <= 38,
        sb <= 38,
    ensures
        found == spec::number(a as int, sa as nat, b as int, sb as nat),
))]
pub fn compare(a: i128, sa: u32, b: i128, sb: u32) -> Ordering {
    let scale = common_scale(sa, sb);
    let left = align(magnitude(a), scale - sa);
    let right = align(magnitude(b), scale - sb);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_pow10_positive((scale - sa) as nat);
        spec::lemma_pow10_positive((scale - sb) as nat);
        lemma_compared_aligned(a as int, sa as nat, b as int, sb as nat, scale as nat);
        lemma_signed_scaled(a as int, spec::pow10((scale - sa) as nat));
        lemma_signed_scaled(b as int, spec::pow10((scale - sb) as nat));
        lemma_nonzero_scaled(a as int, spec::pow10((scale - sa) as nat));
        lemma_nonzero_scaled(b as int, spec::pow10((scale - sb) as nat));
    }
    if a < 0 && b >= 0 {
        Ordering::Less
    } else if a >= 0 && b < 0 {
        Ordering::Greater
    } else if a < 0 {
        wide_order(right, left)
    } else {
        wide_order(left, right)
    }
}

/// `quantize(x, t, mode)` of `x` of scale `s` (docs/adr/0162, D4; IEEE 754,
/// section 5.3.2): exact where `t >= s`, and the exact value rounded once to
/// `t` by `mode` where `t < s`; `Overflow` where it has more than `precision`
/// digits.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(x as int, 38),
        s <= 38,
        t <= 38,
        1 <= precision <= 38,
    ensures
        outcome(
            answer,
            spec::at_scale(x as int, s as nat, t as nat, code(mode)),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn quantize(x: i128, s: u32, t: u32, mode: Rounding, precision: u32) -> Result<i128, Failure> {
    let negative = x < 0;
    let m = magnitude(x);
    if t >= s {
        #[cfg(verus_only)]
        proof! {
            lemma_signed_scaled(x as int, spec::pow10((t - s) as nat));
        }
        return settle(negative, align(m, t - s), largest(precision));
    }
    let (q, rest) = shed(widen(m), s - t);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        let d = spec::pow10((s - t) as nat);
        spec::lemma_pow10_positive((s - t) as nat);
        lemma_divided(m as int, d);
        lemma_quotient_bounds(m as int, d);
        assert(value(q) == q.lo as int);
        assert(signed(negative, m as int) == x as int);
        lemma_rounded_by_magnitude(m as int, d, q.lo as int, m as int % d, negative, rest, mode);
    }
    finish(q.lo, rest, negative, mode, largest(precision))
}

/// `roundingMul(a, b, t, mode)` of `a` of scale `sa` and `b` of scale `sb`
/// (docs/adr/0162, D4): the exact product, even past 38 digits, rounded once to
/// the scale `t` by `mode`; `Overflow` where it has more than `precision`
/// digits.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        sa <= 38,
        sb <= 38,
        t <= 38,
        1 <= precision <= 38,
    ensures
        outcome(
            answer,
            spec::at_scale(a as int * b as int, (sa + sb) as nat, t as nat, code(mode)),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn rounding_product(
    a: i128,
    sa: u32,
    b: i128,
    sb: u32,
    t: u32,
    mode: Rounding,
    precision: u32,
) -> Result<i128, Failure> {
    let negative = (a < 0) != (b < 0);
    let whole = times(magnitude(a), magnitude(b));
    let scale = sa + sb;
    let most = largest(precision);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        lemma_signed_product(a as int, b as int);
        assert(signed(negative, value(whole)) == a as int * b as int);
        assert(scale as nat == (sa + sb) as nat);
    }
    if t >= scale {
        #[cfg(verus_only)]
        proof! {
            let p = spec::pow10((t - scale) as nat);
            spec::lemma_pow10_positive((t - scale) as nat);
            assert((t as nat - (sa + sb) as nat) as nat == (t - scale) as nat);
            assert(spec::at_scale(a as int * b as int, (sa + sb) as nat, t as nat, code(mode))
                == (a as int * b as int) * p);
            assert((a as int * b as int) * p == signed(negative, value(whole)) * p)
                by (nonlinear_arith)
                requires
                    signed(negative, value(whole)) == a as int * b as int,
            ;
            lemma_signed_times(negative, value(whole), p);
        }
        if whole.hi != 0 || whole.lo > 99999999999999999999999999999999999999 {
            #[cfg(verus_only)]
            proof! {
                let p = spec::pow10((t - scale) as nat);
                assert(value(whole) > spec::pow10(38) - 1);
                lemma_past_most(value(whole), p);
                assert(value(whole) * p > most as int);
            }
            return Err(Failure::Overflow);
        }
        #[cfg(verus_only)]
        proof! {
            let p = spec::pow10((t - scale) as nat);
            assert(value(whole) == whole.lo as int);
            assert(value(whole) * p == whole.lo as int * p);
        }
        return settle(negative, align(whole.lo, t - scale), most);
    }
    let (q, rest) = shed(whole, scale - t);
    #[cfg(verus_only)]
    proof! {
        let d = spec::pow10((scale - t) as nat);
        spec::lemma_pow10_positive((scale - t) as nat);
        lemma_divided(value(whole), d);
        lemma_quotient_bounds(value(whole), d);
        lemma_rounded_by_magnitude(value(whole), d, value(q), value(whole) % d, negative, rest, mode);
        assert(((sa + sb) as nat - t as nat) as nat == (scale - t) as nat);
        assert(spec::at_scale(a as int * b as int, (sa + sb) as nat, t as nat, code(mode))
            == spec::rounded(signed(negative, value(whole)), d, code(mode)));
    }
    if q.hi != 0 || q.lo > 99999999999999999999999999999999999999 {
        #[cfg(verus_only)]
        proof! {
            assert(value(q) > most as int);
        }
        return Err(Failure::Overflow);
    }
    #[cfg(verus_only)]
    proof! {
        assert(value(q) == q.lo as int);
    }
    finish(q.lo, rest, negative, mode, most)
}

/// `roundingDiv(a, b, t, mode)` of `a` of scale `sa` and `b` of scale `sb`
/// (docs/adr/0162, D4): the exact quotient rounded once to the scale `t` by
/// `mode`, by long division; `DivideByZero` where `b` is zero and
/// `Overflow` where the result has more than `precision` digits.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        spec::within(a as int, 38),
        spec::within(b as int, 38),
        sa <= 38,
        sb <= 38,
        t <= 38,
        1 <= precision <= 38,
    ensures
        b == 0 ==> answer == Err::<i128, Failure>(Failure::DivideByZero),
        b != 0 ==> outcome(
            answer,
            spec::quotient(a as int, sa as nat, b as int, sb as nat, t as nat, code(mode)),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn rounding_quotient(
    a: i128,
    sa: u32,
    b: i128,
    sb: u32,
    t: u32,
    mode: Rounding,
    precision: u32,
) -> Result<i128, Failure> {
    if b == 0 {
        return Err(Failure::DivideByZero);
    }
    let negative = (a < 0) != (b < 0);
    let divisor = align(magnitude(b), sa);
    let most = largest(precision);
    let dividend = magnitude(a);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow10_positive(sa as nat);
        spec::lemma_pow10_positive((sb + t) as nat);
        lemma_nonzero_scaled(b as int, spec::pow10(sa as nat));
        assert((sb + t) as nat == sb as nat + t as nat);
        lemma_quotient_operands(a as int, sa as nat, b as int, sb as nat, t as nat, code(mode), negative);
    }
    match divide_long(dividend, divisor, sb + t, most) {
        None => {
            #[cfg(verus_only)]
            proof! {
                let n = dividend as int * spec::pow10((sb + t) as nat);
                lemma_product_is_natural(dividend as int, spec::pow10((sb + t) as nat));
                lemma_rounded_at_least(n, value(divisor), negative, code(mode));
            }
            Err(Failure::Overflow)
        }
        Some((q, rest)) => {
            #[cfg(verus_only)]
            proof! {
                let n = dividend as int * spec::pow10((sb + t) as nat);
                lemma_product_is_natural(dividend as int, spec::pow10((sb + t) as nat));
                lemma_divided(n, value(divisor));
                lemma_rounded_by_magnitude(n, value(divisor), q as int, n % value(divisor), negative, rest, mode);
            }
            finish(q, rest, negative, mode, most)
        }
    }
}

/// `toDecimal` of the finite binary number of sign `negative`, significand
/// `significand` and exponent `exponent`, `(-1)^negative significand
/// 2^exponent` (docs/adr/0162, D7; IEEE 754, section 5.4.2): its exact value,
/// a finite decimal fraction, rounded once to the scale `t` by `mode`;
/// `Overflow` where it has more than `precision` digits. A zero of either
/// sign is `0`, a decimal having no negative zero.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(verus_only, verus_spec(answer =>
    requires
        -1100 <= exponent <= 1100,
        t <= 38,
        1 <= precision <= 38,
    ensures
        outcome(
            answer,
            spec::binary(negative, significand as int, exponent as int, t as nat, code(mode)),
            spec::pow10(precision as nat) - 1,
        ),
))]
pub fn from_binary(
    negative: bool,
    significand: u64,
    exponent: i32,
    t: u32,
    mode: Rounding,
    precision: u32,
) -> Result<i128, Failure> {
    let most = largest(precision);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_powers();
        spec::lemma_pow10_positive(t as nat);
    }
    if significand == 0 {
        #[cfg(verus_only)]
        proof! {
            lemma_binary_zero(negative, exponent as int, t as nat, code(mode));
        }
        return Ok(0);
    }
    if exponent >= 0 {
        if exponent >= 127 {
            #[cfg(verus_only)]
            proof! {
                lemma_binary_past_most(negative, significand as int, exponent as int, t as nat, code(mode));
            }
            return Err(Failure::Overflow);
        }
        let whole = times(significand as u128, two_to(exponent as u32));
        #[cfg(verus_only)]
        proof! {
            assert((exponent as u32) as nat == exponent as nat);
            assert((significand as u128) as int == significand as int);
            lemma_binary_whole(negative, significand as int, exponent as int, t as nat, code(mode), value(whole));
        }
        if whole.hi != 0 || whole.lo > 99999999999999999999999999999999999999 {
            #[cfg(verus_only)]
            proof! {
                lemma_past_most(value(whole), spec::pow10(t as nat));
            }
            return Err(Failure::Overflow);
        }
        #[cfg(verus_only)]
        proof! {
            assert(value(whole) == whole.lo as int);
        }
        return settle(negative, align(whole.lo, t), most);
    }
    let shift = (-exponent) as u32;
    #[cfg(verus_only)]
    proof! {
        assert(shift as int == -(exponent as int));
        assert((significand as u128) as int == significand as int);
    }
    if shift > 192 {
        #[cfg(verus_only)]
        proof! {
            lemma_binary_far_below_one(negative, significand as int, shift as nat, t as nat, mode);
        }
        return finish(0, Remainder::Below, negative, mode, most);
    }
    let divisor = power_of_two(shift);
    #[cfg(verus_only)]
    proof! {
        spec::lemma_pow2_grows(shift as nat, 192);
        spec::lemma_pow2_positive(shift as nat);
        lemma_binary_fraction(negative, significand as int, exponent as int, t as nat, code(mode));
    }
    match divide_long(significand as u128, divisor, t, most) {
        None => {
            #[cfg(verus_only)]
            proof! {
                let n = significand as int * spec::pow10(t as nat);
                lemma_product_is_natural(significand as int, spec::pow10(t as nat));
                lemma_rounded_at_least(n, value(divisor), negative, code(mode));
            }
            Err(Failure::Overflow)
        }
        Some((q, rest)) => {
            #[cfg(verus_only)]
            proof! {
                let n = significand as int * spec::pow10(t as nat);
                lemma_product_is_natural(significand as int, spec::pow10(t as nat));
                lemma_divided(n, value(divisor));
                lemma_rounded_by_magnitude(n, value(divisor), q as int, n % value(divisor), negative, rest, mode);
            }
            finish(q, rest, negative, mode, most)
        }
    }
}

#[cfg(verus_only)]
verus! {

/// The number a wide integer is.
spec fn value(x: Wide) -> int {
    x.hi as int * 340282366920938463463374607431768211456 + x.lo as int
}

/// The magnitude of an integer.
pub open spec fn magnitude_of(c: int) -> int {
    if c < 0 {
        -c
    } else {
        c
    }
}

/// The integer of sign `negative` and magnitude `m`.
pub open spec fn signed(negative: bool, m: int) -> int {
    if negative {
        -m
    } else {
        m
    }
}

/// The carrier of a mode, as `decimal.rs` numbers them.
pub open spec fn code(mode: Rounding) -> int {
    match mode {
        Rounding::TiesToEven => 0,
        Rounding::TiesToAway => 1,
        Rounding::TowardPositive => 2,
        Rounding::TowardNegative => 3,
        Rounding::TowardZero => 4,
    }
}

/// What an operation answers of an exact result `exact` and the largest
/// magnitude `most` its type holds: the coefficient where it holds it, and
/// `Overflow` where it does not; never another failure.
pub open spec fn outcome(answer: Result<i128, Failure>, exact: int, most: int) -> bool {
    match answer {
        Ok(c) => c as int == exact && -most <= exact <= most,
        Err(failure) => failure == Failure::Overflow && (exact > most || exact < -most),
    }
}

/// `rest` says where `r`, a remainder of a division by `d`, lies.
spec fn classifies(rest: Remainder, r: int, d: int) -> bool {
    &&& 0 <= r < d
    &&& match rest {
        Remainder::Zero => r == 0,
        Remainder::Below => 0 < r && 2 * r < d,
        Remainder::Tie => 0 < r && 2 * r == d,
        Remainder::Above => d < 2 * r,
    }
}

/// Whether `mode` raises a magnitude `q` a division left by one, as IEEE 754
/// defines each mode: `negative` when the exact result is below zero, `odd`
/// when `q` is odd, `rest` where the remainder lies.
spec fn raises(negative: bool, odd: bool, rest: Remainder, mode: Rounding) -> bool {
    if mode == Rounding::TiesToEven {
        rest is Above || (rest is Tie && odd)
    } else if mode == Rounding::TiesToAway {
        rest is Above || rest is Tie
    } else if mode == Rounding::TowardPositive {
        !negative && !(rest is Zero)
    } else if mode == Rounding::TowardNegative {
        negative && !(rest is Zero)
    } else {
        mode != Rounding::TowardZero
    }
}

/// `x` divided by `d > 0`: the quotient and the remainder, the remainder
/// below the divisor.
proof fn lemma_divided(x: int, d: int)
    requires
        d > 0,
    ensures
        x == (x / d) * d + x % d,
        0 <= x % d < d,
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x, d);
    vstd::arithmetic::div_mod::lemma_mod_bound(x, d);
    assert(d * (x / d) == (x / d) * d) by (nonlinear_arith);
}

/// The quotient of `x >= 0` by `d >= 1` is no larger than `x`.
proof fn lemma_quotient_bounds(x: int, d: int)
    requires
        x >= 0,
        d >= 1,
    ensures
        0 <= x / d <= x,
{
    lemma_divided(x, d);
    assert(0 <= x / d <= x) by (nonlinear_arith)
        requires
            x == (x / d) * d + x % d,
            0 <= x % d < d,
            x >= 0,
            d >= 1,
    ;
}

/// `m < 10^38` times `p <= 10^38` is below `10^76`.
proof fn lemma_below_both(m: int, p: int)
    requires
        0 <= m < spec::pow10(38),
        1 <= p <= spec::pow10(38),
        spec::pow10(76) == spec::pow10(38) * spec::pow10(38),
    ensures
        0 <= m * p < spec::pow10(76),
{
    let ten = spec::pow10(38);
    assert(0 <= m * p < ten * ten) by (nonlinear_arith)
        requires
            0 <= m < ten,
            1 <= p <= ten,
    ;
}

/// One step of a division by limbs: `t < d 2^64` divided by `0 < d < 2^64`
/// leaves a quotient below `2^64` and a remainder below `d`.
proof fn lemma_limb(t: int, d: int)
    requires
        0 < d < 18446744073709551616,
        0 <= t < d * 18446744073709551616,
    ensures
        t == (t / d) * d + t % d,
        0 <= t % d < d,
        0 <= t / d < 18446744073709551616,
{
    lemma_divided(t, d);
    assert(0 <= t / d < 18446744073709551616) by (nonlinear_arith)
        requires
            t == (t / d) * d + t % d,
            0 <= t % d < d,
            0 <= t < d * 18446744073709551616,
            d > 0,
    ;
}

/// The four steps of a division by limbs make the division of the whole.
proof fn lemma_limbs_divided(
    hi: int,
    lo: int,
    h1: int,
    h0: int,
    l1: int,
    l0: int,
    q3: int,
    q2: int,
    q1: int,
    q0: int,
    r3: int,
    r2: int,
    r1: int,
    r0: int,
    d: int,
)
    requires
        hi == h1 * 18446744073709551616 + h0,
        lo == l1 * 18446744073709551616 + l0,
        h1 == q3 * d + r3,
        r3 * 18446744073709551616 + h0 == q2 * d + r2,
        r2 * 18446744073709551616 + l1 == q1 * d + r1,
        r1 * 18446744073709551616 + l0 == q0 * d + r0,
    ensures
        hi * 340282366920938463463374607431768211456 + lo == ((q3 * 18446744073709551616 + q2) * 340282366920938463463374607431768211456 + q1 * 18446744073709551616 + q0) * d + r0,
{
    assert(hi == (q3 * 18446744073709551616 + q2) * d + r2) by (nonlinear_arith)
        requires
            hi == h1 * 18446744073709551616 + h0,
            h1 == q3 * d + r3,
            r3 * 18446744073709551616 + h0 == q2 * d + r2,
    ;
    assert(r2 * 340282366920938463463374607431768211456 + lo == (q1 * 18446744073709551616 + q0) * d + r0) by (nonlinear_arith)
        requires
            lo == l1 * 18446744073709551616 + l0,
            r2 * 18446744073709551616 + l1 == q1 * d + r1,
            r1 * 18446744073709551616 + l0 == q0 * d + r0,
    ;
    assert(hi * 340282366920938463463374607431768211456 + lo == ((q3 * 18446744073709551616 + q2) * 340282366920938463463374607431768211456 + q1 * 18446744073709551616 + q0) * d + r0)
        by (nonlinear_arith)
        requires
            hi == (q3 * 18446744073709551616 + q2) * d + r2,
            r2 * 340282366920938463463374607431768211456 + lo == (q1 * 18446744073709551616 + q0) * d + r0,
    ;
}

/// Two numbers of two limbs each multiply limb by limb, each partial product
/// fitting 128 bits.
proof fn lemma_halves_multiply(a: int, b: int, a1: int, a0: int, b1: int, b0: int)
    requires
        0 <= a1 < 18446744073709551616,
        0 <= a0 < 18446744073709551616,
        0 <= b1 < 18446744073709551616,
        0 <= b0 < 18446744073709551616,
        a == a1 * 18446744073709551616 + a0,
        b == b1 * 18446744073709551616 + b0,
    ensures
        0 <= a1 * b1 < 340282366920938463463374607431768211456,
        0 <= a0 * b0 < 340282366920938463463374607431768211456,
        0 <= a1 * b0 < 340282366920938463463374607431768211456,
        0 <= a0 * b1 < 340282366920938463463374607431768211456,
        a * b == a1 * b1 * 340282366920938463463374607431768211456 + (a1 * b0) * 18446744073709551616 + (a0 * b1) * 18446744073709551616 + a0 * b0,
        a * b < 115792089237316195423570985008687907853269984665640564039457584007913129639936,
{
    assert(0 <= a1 * b1 < 340282366920938463463374607431768211456) by (nonlinear_arith)
        requires
            0 <= a1 < 18446744073709551616,
            0 <= b1 < 18446744073709551616,
    ;
    assert(0 <= a0 * b0 < 340282366920938463463374607431768211456) by (nonlinear_arith)
        requires
            0 <= a0 < 18446744073709551616,
            0 <= b0 < 18446744073709551616,
    ;
    assert(0 <= a1 * b0 < 340282366920938463463374607431768211456) by (nonlinear_arith)
        requires
            0 <= a1 < 18446744073709551616,
            0 <= b0 < 18446744073709551616,
    ;
    assert(0 <= a0 * b1 < 340282366920938463463374607431768211456) by (nonlinear_arith)
        requires
            0 <= a0 < 18446744073709551616,
            0 <= b1 < 18446744073709551616,
    ;
    assert(a * b == a1 * b1 * 340282366920938463463374607431768211456 + (a1 * b0) * 18446744073709551616 + (a0 * b1) * 18446744073709551616 + a0 * b0)
        by (nonlinear_arith)
        requires
            a == a1 * 18446744073709551616 + a0,
            b == b1 * 18446744073709551616 + b0,
    ;
    assert(a * b < 115792089237316195423570985008687907853269984665640564039457584007913129639936) by (nonlinear_arith)
        requires
            0 <= a < 340282366920938463463374607431768211456,
            0 <= b < 340282366920938463463374607431768211456,
    ;
}

/// One step of shedding: `n` shed of `p` digits' worth is `high`, and `high`
/// divided by `d`, an even power of ten, is `q` and `g`. Then `n` divided by
/// `d p` is `q`, and `rest`, read off `g` and whether the first remainder
/// was zero, says where the whole remainder lies.
proof fn lemma_shed_step(
    n: int,
    high: int,
    q: int,
    g: int,
    d: int,
    p: int,
    low: Remainder,
    rest: Remainder,
)
    requires
        0 <= n,
        p >= 1,
        d >= 2,
        d % 2 == 0,
        high == n / p,
        classifies(low, n % p, p),
        high == q * d + g,
        0 <= g < d,
        rest == (if 2 * g < d {
            if g == 0 && low is Zero {
                Remainder::Zero
            } else {
                Remainder::Below
            }
        } else if 2 * g == d {
            if low is Zero {
                Remainder::Tie
            } else {
                Remainder::Above
            }
        } else {
            Remainder::Above
        }),
    ensures
        q == n / (d * p),
        classifies(rest, n % (d * p), d * p),
{
    lemma_divided(n, p);
    let r1 = n % p;
    let r = g * p + r1;
    assert(n == q * (d * p) + r) by (nonlinear_arith)
        requires
            n == (n / p) * p + r1,
            n / p == q * d + g,
            r == g * p + r1,
    ;
    assert(0 <= r < d * p) by (nonlinear_arith)
        requires
            0 <= g < d,
            0 <= r1 < p,
            r == g * p + r1,
    ;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n, d * p, q, r);
    if 2 * g < d {
        assert(2 * g <= d - 2);
        assert(2 * r < d * p) by (nonlinear_arith)
            requires
                2 * g <= d - 2,
                0 <= r1 < p,
                r == g * p + r1,
        ;
        if g > 0 {
            assert(r >= p) by (nonlinear_arith)
                requires
                    g >= 1,
                    r1 >= 0,
                    r == g * p + r1,
                    p >= 1,
            ;
        }
    } else if 2 * g == d {
        assert(2 * r == d * p + 2 * r1) by (nonlinear_arith)
            requires
                2 * g == d,
                r == g * p + r1,
        ;
        assert(r >= p) by (nonlinear_arith)
            requires
                2 * g == d,
                d >= 2,
                r1 >= 0,
                r == g * p + r1,
                p >= 1,
        ;
    } else {
        assert(2 * r > d * p) by (nonlinear_arith)
            requires
                2 * g > d,
                r1 >= 0,
                r == g * p + r1,
                p >= 1,
        ;
    }
}

/// `x >= a d` with `d > 0` has a quotient by `d` of at least `a`.
proof fn lemma_quotient_at_least(x: int, a: int, d: int)
    requires
        d > 0,
        a * d <= x,
    ensures
        a <= x / d,
{
    lemma_divided(x, d);
    assert(a <= x / d) by (nonlinear_arith)
        requires
            x == (x / d) * d + x % d,
            x % d < d,
            a * d <= x,
            d > 0,
    ;
}

/// One digit of a long division: `(q d + r) 10^left` is `((10 q + g) d + rest)
/// 10^(left - 1)` where `10 r = g d + rest`; and where `10 q + g` passes
/// `limit`, so does the quotient of the whole.
proof fn lemma_fed(q: int, r: int, d: int, g: int, rest: int, left: nat, limit: int)
    requires
        left >= 1,
        d > 0,
        q >= 0,
        0 <= g,
        0 <= rest,
        r * 10 == g * d + rest,
    ensures
        (q * d + r) * spec::pow10(left) == ((q * 10 + g) * d + rest) * spec::pow10((left - 1) as nat),
        q * 10 + g > limit ==> (q * d + r) * spec::pow10(left) / d > limit,
{
    let below = spec::pow10((left - 1) as nat);
    spec::lemma_pow10_positive((left - 1) as nat);
    assert(spec::pow10(left) == 10 * below);
    assert((q * d + r) * (10 * below) == ((q * 10 + g) * d + rest) * below) by (nonlinear_arith)
        requires
            r * 10 == g * d + rest,
    ;
    if q * 10 + g > limit {
        let whole = ((q * 10 + g) * d + rest) * below;
        assert((q * 10 + g) * below * d <= whole) by (nonlinear_arith)
            requires
                whole == ((q * 10 + g) * d + rest) * below,
                rest >= 0,
                below >= 1,
        ;
        lemma_quotient_at_least(whole, (q * 10 + g) * below, d);
        assert((q * 10 + g) * below >= q * 10 + g) by (nonlinear_arith)
            requires
                q * 10 + g >= 0,
                below >= 1,
        ;
    }
}

/// The quotient of `n p` by `d`, `p >= 1`, is at least that of `n`.
proof fn lemma_scaled_quotient(n: int, p: int, d: int)
    requires
        n >= 0,
        p >= 1,
        d > 0,
    ensures
        n / d <= (n * p) / d,
{
    assert(n <= n * p) by (nonlinear_arith)
        requires
            n >= 0,
            p >= 1,
    ;
    vstd::arithmetic::div_mod::lemma_div_is_ordered(n, n * p, d);
}

/// The magnitude of `n >= 0` of either sign rounded over `d > 0` by any mode
/// is at least the floor of `n / d`.
proof fn lemma_rounded_at_least(n: int, d: int, negative: bool, mode: int)
    requires
        n >= 0,
        d > 0,
    ensures
        magnitude_of(spec::rounded(signed(negative, n), d, mode)) >= n / d,
{
    lemma_divided(n, d);
    lemma_quotient_bounds(n, d);
    let q = n / d;
    let r = n % d;
    spec::lemma_rounded_between(signed(negative, n), d, mode);
    if negative {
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
}

/// A signed magnitude scaled by `p` is the integer scaled.
proof fn lemma_signed_scaled(c: int, p: int)
    ensures
        signed(c < 0, magnitude_of(c) * p) == c * p,
        signed(c >= 0, magnitude_of(c) * p) == -(c * p),
{
    if c < 0 {
        assert(-((-c) * p) == c * p) by (nonlinear_arith);
    }
}

/// A coefficient that is not zero scaled by `p >= 1` is not zero, and of its
/// sign.
proof fn lemma_nonzero_scaled(c: int, p: int)
    requires
        p >= 1,
    ensures
        c != 0 ==> magnitude_of(c) * p >= 1,
        magnitude_of(c) * p >= 0,
{
    assert(magnitude_of(c) * p >= 0 && (magnitude_of(c) >= 1 ==> magnitude_of(c) * p >= 1))
        by (nonlinear_arith)
        requires
            magnitude_of(c) >= 0,
            p >= 1,
    ;
}

/// A signed magnitude times `p` is the magnitude times `p`, of that sign.
proof fn lemma_signed_times(negative: bool, m: int, p: int)
    ensures
        signed(negative, m) * p == signed(negative, m * p),
{
    if negative {
        assert((-m) * p == -(m * p)) by (nonlinear_arith);
    }
}

/// The product of two coefficients is the product of their magnitudes, of the
/// sign their signs make.
proof fn lemma_signed_product(a: int, b: int)
    ensures
        signed((a < 0) != (b < 0), magnitude_of(a) * magnitude_of(b)) == a * b,
{
    if a < 0 && b < 0 {
        assert((-a) * (-b) == a * b) by (nonlinear_arith);
    } else if a < 0 {
        assert(-((-a) * b) == a * b) by (nonlinear_arith);
    } else if b < 0 {
        assert(-(a * (-b)) == a * b) by (nonlinear_arith);
    }
}

/// A magnitude past `10^38 - 1` scaled by `p >= 1` is past every precision's
/// largest coefficient.
proof fn lemma_past_most(m: int, p: int)
    requires
        m > spec::pow10(38) - 1,
        p >= 1,
    ensures
        m * p > spec::pow10(38) - 1,
{
    spec::lemma_pow10_positive(38);
    assert(m * p >= m) by (nonlinear_arith)
        requires
            m >= 0,
            p >= 1,
    ;
}

/// A product of two natural numbers is natural.
proof fn lemma_product_is_natural(x: int, y: int)
    requires
        x >= 0,
        y >= 0,
    ensures
        x * y >= 0,
{
    assert(x * y >= 0) by (nonlinear_arith)
        requires
            x >= 0,
            y >= 0,
    ;
}

/// The magnitude `n` a division by `d` left as `q` and `r`, raised as `mode`
/// says, with its sign, is the exact quotient of `n` of that sign rounded by
/// `mode` (IEEE 754, section 4.3).
proof fn lemma_rounded_by_magnitude(
    n: int,
    d: int,
    q: int,
    r: int,
    negative: bool,
    rest: Remainder,
    mode: Rounding,
)
    requires
        d > 0,
        n >= 0,
        q >= 0,
        n == q * d + r,
        classifies(rest, r, d),
    ensures
        signed(negative, q + if raises(negative, q % 2 == 1, rest, mode) { 1int } else { 0int })
            == spec::rounded(signed(negative, n), d, code(mode)),
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n, d, q, r);
    assert(n - q * d == r);
    if r == 0 {
        assert(-n == (-q) * d + 0) by (nonlinear_arith)
            requires
                n == q * d + r,
                r == 0,
        ;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-n, d, -q, 0);
        assert(-n - (-q) * d == 0) by (nonlinear_arith)
            requires
                -n == (-q) * d + 0,
        ;
    } else {
        assert(-n == (-q - 1) * d + (d - r)) by (nonlinear_arith)
            requires
                n == q * d + r,
        ;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-n, d, -q - 1, d - r);
        assert(-n - (-q - 1) * d == d - r) by (nonlinear_arith)
            requires
                -n == (-q - 1) * d + (d - r),
        ;
        assert(((-q - 1) % 2 == 0) == (q % 2 == 1));
    }
}

/// The operands of a quotient as its long division takes them: the magnitude
/// of the dividend aligned by the divisor's scale and the places of the
/// result, over the magnitude of the divisor aligned by the dividend's scale,
/// of the sign their signs make.
proof fn lemma_quotient_operands(
    a: int,
    sa: nat,
    b: int,
    sb: nat,
    t: nat,
    mode: int,
    negative: bool,
)
    requires
        b != 0,
        negative == ((a < 0) != (b < 0)),
    ensures
        spec::quotient(a, sa, b, sb, t, mode) == spec::rounded(
            signed(negative, magnitude_of(a) * spec::pow10(sb + t)),
            magnitude_of(b) * spec::pow10(sa),
            mode,
        ),
{
    let p = spec::pow10(sb + t);
    lemma_signed_scaled(a, p);
    if b < 0 {
        assert(-a * p == -(a * p)) by (nonlinear_arith);
        assert(-b * spec::pow10(sa) == magnitude_of(b) * spec::pow10(sa));
    }
}

/// A binary zero of either sign is the decimal zero, at every scale and under
/// every mode.
proof fn lemma_binary_zero(negative: bool, e: int, t: nat, mode: int)
    ensures
        spec::binary(negative, 0, e, t, mode) == 0,
{
    assert(signed(negative, 0) == 0);
    if e < 0 {
        let d = spec::pow2((-e) as nat);
        spec::lemma_pow2_positive((-e) as nat);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(0, d, 0, 0);
        spec::lemma_rounded_between(0, d, mode);
    }
}

/// A binary number of exponent `e >= 0` is the integer `w = m 2^e` of its
/// sign, scaled by `10^t`.
proof fn lemma_binary_whole(negative: bool, m: int, e: int, t: nat, mode: int, w: int)
    requires
        e >= 0,
        w == m * spec::pow2(e as nat),
    ensures
        spec::binary(negative, m, e, t, mode) == signed(negative, w * spec::pow10(t)),
{
    let two = spec::pow2(e as nat);
    let ten = spec::pow10(t);
    assert(signed(negative, m) * two * ten == signed(negative, w * ten)) by (nonlinear_arith)
        requires
            w == m * two,
            signed(negative, m) == if negative { -m } else { m },
            signed(negative, w * ten) == if negative { -(w * ten) } else { w * ten },
    ;
}

/// A binary number of exponent `e < 0` is its significand of its sign scaled
/// by `10^t`, rounded over `2^-e`.
proof fn lemma_binary_fraction(negative: bool, m: int, e: int, t: nat, mode: int)
    requires
        e < 0,
    ensures
        spec::binary(negative, m, e, t, mode) == spec::rounded(
            signed(negative, m * spec::pow10(t)),
            spec::pow2((-e) as nat),
            mode,
        ),
{
    lemma_signed_times(negative, m, spec::pow10(t));
}

/// A binary number of significand at least one and exponent at least 127 is
/// past `10^38 - 1` at every scale: `2^127 > 10^38`.
proof fn lemma_binary_past_most(negative: bool, m: int, e: int, t: nat, mode: int)
    requires
        m >= 1,
        e >= 127,
    ensures
        magnitude_of(spec::binary(negative, m, e, t, mode)) > spec::pow10(38) - 1,
{
    spec::lemma_powers();
    spec::lemma_pow2_grows(127, e as nat);
    spec::lemma_pow10_positive(t);
    let two = spec::pow2(e as nat);
    let ten = spec::pow10(t);
    lemma_binary_whole(negative, m, e, t, mode, m * two);
    assert(m * two * ten >= two) by (nonlinear_arith)
        requires
            m >= 1,
            two >= 1,
            ten >= 1,
    ;
}

/// A binary number of exponent below `-192` is below half a unit of the last
/// place at every scale to 38: at the scale, its quotient is zero and its
/// remainder below half the divisor.
proof fn lemma_binary_far_below_one(negative: bool, m: int, shift: nat, t: nat, mode: Rounding)
    requires
        1 <= m < 18446744073709551616,
        shift > 192,
        t <= 38,
    ensures
        signed(negative, 0 + if raises(negative, 0int % 2 == 1, Remainder::Below, mode) { 1int } else { 0int })
            == spec::binary(negative, m, -(shift as int), t, code(mode)),
{
    spec::lemma_powers();
    spec::lemma_pow10_grows(t, 38);
    spec::lemma_pow10_positive(t);
    spec::lemma_pow2_grows(192, shift);
    let n = m * spec::pow10(t);
    let d = spec::pow2(shift);
    assert(0 < n < 3138550867693340381917894711603833208051177722232017256448) by (nonlinear_arith)
        requires
            n == m * spec::pow10(t),
            1 <= m < 18446744073709551616,
            1 <= spec::pow10(t) <= spec::pow10(38),
            spec::pow10(38) == 100000000000000000000000000000000000000,
    ;
    assert(2 * n < d);
    lemma_binary_fraction(negative, m, -(shift as int), t, code(mode));
    assert((-(-(shift as int))) as nat == shift);
    lemma_rounded_by_magnitude(n, d, 0, n, negative, Remainder::Below, mode);
}

/// Two coefficients aligned to their larger scale compare as the numbers they
/// denote: each side of `number` is its aligned coefficient times the power of
/// ten of the smaller scale.
proof fn lemma_compared_aligned(a: int, sa: nat, b: int, sb: nat, s: nat)
    requires
        s == spec::larger(sa, sb),
    ensures
        spec::number(a, sa, b, sb) == order::integer(
            a * spec::pow10((s - sa) as nat),
            b * spec::pow10((s - sb) as nat),
        ),
{
    let m = (sa + sb - s) as nat;
    spec::lemma_pow10_adds((s - sa) as nat, m);
    spec::lemma_pow10_adds((s - sb) as nat, m);
    spec::lemma_pow10_positive(m);
    assert((s - sa) as nat + m == sb);
    assert((s - sb) as nat + m == sa);
    let x = a * spec::pow10((s - sa) as nat);
    let y = b * spec::pow10((s - sb) as nat);
    let pm = spec::pow10(m);
    assert(a * spec::pow10(sb) == x * pm) by (nonlinear_arith)
        requires
            spec::pow10(sb) == spec::pow10((s - sa) as nat) * pm,
            x == a * spec::pow10((s - sa) as nat),
    ;
    assert(b * spec::pow10(sa) == y * pm) by (nonlinear_arith)
        requires
            spec::pow10(sa) == spec::pow10((s - sb) as nat) * pm,
            y == b * spec::pow10((s - sb) as nat),
    ;
    assert((x * pm < y * pm) == (x < y) && (x * pm == y * pm) == (x == y)) by (nonlinear_arith)
        requires
            pm > 0,
    ;
}

/// D3: a sum and a difference of `decimal(pa, sa)` and `decimal(pb, sb)` hold
/// one digit more than the larger integer part of the two at the larger
/// scale, the usual precision of their result.
proof fn a_sum_holds_one_digit_past_its_larger_operand(
    a: int,
    pa: nat,
    sa: nat,
    b: int,
    pb: nat,
    sb: nat,
)
    requires
        spec::within(a, pa),
        spec::within(b, pb),
        sa <= pa,
        sb <= pb,
    ensures
        spec::within(
            spec::sum(a, sa, b, sb),
            (spec::larger((pa - sa) as nat, (pb - sb) as nat) + spec::larger(sa, sb) + 1) as nat,
        ),
        spec::within(
            spec::difference(a, sa, b, sb),
            (spec::larger((pa - sa) as nat, (pb - sb) as nat) + spec::larger(sa, sb) + 1) as nat,
        ),
{
    let s = spec::larger(sa, sb);
    let digits = (spec::larger((pa - sa) as nat, (pb - sb) as nat) + s) as nat;
    an_aligned_coefficient_holds_its_integer_digits(a, pa, sa, s, digits);
    an_aligned_coefficient_holds_its_integer_digits(b, pb, sb, s, digits);
    spec::lemma_pow10_positive(digits);
    assert(spec::pow10(digits + 1) == 10 * spec::pow10(digits));
}

/// A coefficient of `decimal(p, s)` aligned to the scale `to >= s` holds the
/// digits of its integer part and the scale `to`, and so any number of digits
/// past those.
proof fn an_aligned_coefficient_holds_its_integer_digits(
    c: int,
    p: nat,
    s: nat,
    to: nat,
    digits: nat,
)
    requires
        spec::within(c, p),
        s <= p,
        s <= to,
        p - s + to <= digits,
    ensures
        spec::within(spec::aligned(c, s, to), digits),
{
    let k = (to - s) as nat;
    spec::lemma_pow10_adds(p, k);
    spec::lemma_pow10_positive(k);
    spec::lemma_pow10_positive(p);
    spec::lemma_pow10_grows(p + k, digits);
    let big = spec::pow10(p);
    let scale = spec::pow10(k);
    assert(-(big * scale - 1) <= c * scale <= big * scale - 1) by (nonlinear_arith)
        requires
            -(big - 1) <= c <= big - 1,
            scale >= 1,
    ;
}

/// D3: a product of `decimal(pa, sa)` and `decimal(pb, sb)` holds `pa + pb`
/// digits, the usual precision of its result.
proof fn a_product_holds_the_digits_of_both_operands(a: int, pa: nat, b: int, pb: nat)
    requires
        spec::within(a, pa),
        spec::within(b, pb),
    ensures
        spec::within(a * b, pa + pb),
{
    spec::lemma_pow10_adds(pa, pb);
    spec::lemma_pow10_positive(pa);
    spec::lemma_pow10_positive(pb);
    let x = spec::pow10(pa);
    let y = spec::pow10(pb);
    assert(-(x * y - 1) <= a * b <= x * y - 1) by (nonlinear_arith)
        requires
            -(x - 1) <= a <= x - 1,
            -(y - 1) <= b <= y - 1,
            x >= 1,
            y >= 1,
    ;
}

/// D4: `quantize` of `decimal(p, s)` to fewer fraction digits `t < s` holds
/// one integer digit more than the operand, the digit a rounding may carry
/// into (`9.99` to `10.0`): the usual precision of its result.
proof fn a_quantize_to_fewer_digits_carries_into_one_more(c: int, p: nat, s: nat, t: nat, mode: Rounding)
    requires
        spec::within(c, p),
        t < s,
        s <= p,
    ensures
        spec::within(spec::at_scale(c, s, t, code(mode)), (p - s + t + 1) as nat),
{
    let k = (s - t) as nat;
    let kept = (p - k) as nat;
    let d = spec::pow10(k);
    let top = spec::pow10(kept);
    spec::lemma_pow10_adds(kept, k);
    spec::lemma_pow10_even(k);
    spec::lemma_pow10_positive((k - 1) as nat);
    spec::lemma_pow10_positive(kept);
    assert(kept + k == p);
    assert(spec::pow10(p) == top * d);
    assert(spec::pow10(kept + 1) == 10 * top);
    lemma_divided(c, d);
    assert(c / d <= top - 1) by (nonlinear_arith)
        requires
            c == (c / d) * d + c % d,
            0 <= c % d,
            c <= top * d - 1,
            d > 0,
    ;
    assert(-(top * d) + 1 == (-top) * d + 1) by (nonlinear_arith);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(-(top * d) + 1, d, -top, 1);
    vstd::arithmetic::div_mod::lemma_div_is_ordered(-(top * d) + 1, c, d);
    spec::lemma_rounded_between(c, d, code(mode));
}

} // verus!
