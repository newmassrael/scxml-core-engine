// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The result type of a decimal operation holds every exact result, and is
//! the least type that does (docs/adr/0162, D3 and D4).
//!
//! The rule is a function of two finite parameters, so it is judged over
//! every one of the 779 types and every pair of them, for each operation of
//! D3 (`-a`, `a + b`, `a - b`, `a * b`, `c ? a : b`) and of D4 (`quantize`,
//! `roundingMul`, `roundingDiv`, at each scale from 0 to 38): the type the
//! build gives holds the largest magnitude the operation can return, rounded
//! away from zero where it rounds, and the type one digit narrower does not.
//! Past 38 digits the result is `decimal(38, s)`, checked, or refused where
//! the record refuses it.
//!
//! The largest magnitudes are computed here with decimal digits of their own
//! (`Digits`), and not with the arithmetic the build computes them with, so
//! that a wrong rule and a wrong arithmetic are not one mistake.

use sce_build::forge::decimal_result::{self, DecimalRefusal, DecimalResult};
use sce_build::forge::value_type::DecimalType;

/// The most digits a decimal has.
const MOST: usize = 38;

fn decimal(precision: u8, scale: u8) -> DecimalType {
    DecimalType::new(precision, scale).expect("parameters of the grammar")
}

/// Every type of the grammar, `decimal(p, s)` with `1 <= p <= 38` and
/// `0 <= s <= p`.
fn every_type() -> Vec<DecimalType> {
    (1..=38u8)
        .flat_map(|precision| (0..=precision).map(move |scale| decimal(precision, scale)))
        .collect()
}

/// A natural number as its decimal digits, the most significant first, with
/// no leading zero; zero has none.
#[derive(Clone, Debug)]
struct Digits(Vec<u8>);

impl Digits {
    fn trimmed(mut digits: Vec<u8>) -> Self {
        let first = digits
            .iter()
            .position(|&digit| digit != 0)
            .unwrap_or(digits.len());
        digits.drain(..first);
        Digits(digits)
    }

    /// `10^count - 1`, the largest coefficient of `count` digits.
    fn nines(count: usize) -> Self {
        Digits(vec![9; count])
    }

    fn count(&self) -> usize {
        self.0.len()
    }

    /// This number times `10^zeros`.
    fn shifted(&self, zeros: usize) -> Self {
        let mut digits = self.0.clone();
        if !digits.is_empty() {
            digits.resize(digits.len() + zeros, 0);
        }
        Digits(digits)
    }

    fn plus(&self, other: &Self) -> Self {
        let (a, b) = (&self.0, &other.0);
        let longer = a.len().max(b.len());
        let at = |digits: &[u8], place: usize| {
            if place < digits.len() {
                digits[digits.len() - 1 - place]
            } else {
                0
            }
        };
        let mut sum = Vec::with_capacity(longer + 1);
        let mut carry = 0;
        for place in 0..longer {
            let total = at(a, place) + at(b, place) + carry;
            sum.push(total % 10);
            carry = total / 10;
        }
        sum.push(carry);
        sum.reverse();
        Digits::trimmed(sum)
    }

    fn times(&self, other: &Self) -> Self {
        let mut columns = vec![0u32; self.count() + other.count()];
        for (i, &x) in self.0.iter().rev().enumerate() {
            for (j, &y) in other.0.iter().rev().enumerate() {
                columns[i + j] += u32::from(x) * u32::from(y);
            }
        }
        let mut digits = Vec::with_capacity(columns.len() + 1);
        let mut carry = 0;
        for column in columns {
            let total = column + carry;
            digits.push((total % 10) as u8);
            carry = total / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
        digits.reverse();
        Digits::trimmed(digits)
    }

    /// The ceiling of this number over `10^places`.
    fn ceiling_shed(&self, places: usize) -> Self {
        let kept = self.count().saturating_sub(places);
        let inexact = self.0[kept..].iter().any(|&digit| digit != 0);
        let quotient = Digits::trimmed(self.0[..kept].to_vec());
        if inexact {
            quotient.plus(&Digits(vec![1]))
        } else {
            quotient
        }
    }

    /// The digits of the ceiling of this number times `10^exponent`.
    fn digits_at(&self, exponent: isize) -> usize {
        if exponent >= 0 {
            self.shifted(exponent.unsigned_abs()).count()
        } else {
            self.ceiling_shed(exponent.unsigned_abs()).count()
        }
    }
}

/// The digits of the largest results that depend on a precision or two and
/// an exponent alone, computed once.
struct Extremes {
    /// `ceil((10^p - 1) 10^e)` for `-38 <= e <= 76`, at `[p][e + 38]`.
    scaled: Vec<Vec<usize>>,
    /// `ceil((10^p1 - 1) (10^p2 - 1) 10^e)` for `-76 <= e <= 38`, at
    /// `[p1][p2][e + 76]`.
    product_scaled: Vec<Vec<Vec<usize>>>,
}

impl Extremes {
    fn new() -> Self {
        let scaled = (0..=MOST)
            .map(|p| {
                (-38..=76isize)
                    .map(|e| Digits::nines(p).digits_at(e))
                    .collect()
            })
            .collect();
        let product_scaled = (0..=MOST)
            .map(|p1| {
                (0..=MOST)
                    .map(|p2| {
                        let product = Digits::nines(p1).times(&Digits::nines(p2));
                        (-76..=38isize).map(|e| product.digits_at(e)).collect()
                    })
                    .collect()
            })
            .collect();
        Extremes {
            scaled,
            product_scaled,
        }
    }
}

/// What the record makes of a result of D3 past 38 digits at `scale`:
/// `decimal(38, scale)`, checked, unless that type has fewer integer digits
/// than each operand.
fn capped(scale: u8, a: DecimalType, b: DecimalType) -> DecimalResult {
    let integer = MOST as u8 - scale;
    if integer < a.precision() - a.scale() && integer < b.precision() - b.scale() {
        DecimalResult::Refused(DecimalRefusal::IntegerDigits)
    } else {
        DecimalResult::Checked(decimal(MOST as u8, scale))
    }
}

/// The build's answer `given` for a result whose largest magnitude has
/// `digits` digits at `scale`: of 38 digits at most, the type of exactly
/// those digits, which holds the extremes while the type one digit narrower
/// does not; past them, `past`.
fn judge(
    given: DecimalResult,
    digits: usize,
    scale: u8,
    past: DecimalResult,
    what: &dyn Fn() -> String,
    failures: &mut Vec<String>,
) {
    match given {
        DecimalResult::Exact(ty) if digits <= MOST => {
            let precision = usize::from(ty.precision());
            if ty.scale() != scale {
                failures.push(format!("{}: {ty} is not at the scale {scale}", what()));
            }
            if precision < digits {
                failures.push(format!(
                    "{}: {ty} does not hold its largest result, of {digits} digits",
                    what()
                ));
            }
            if precision > digits {
                failures.push(format!(
                    "{}: {ty} is not the least type, decimal({}, {scale}) holds its largest result, of {digits} digits",
                    what(),
                    precision - 1
                ));
            }
        }
        other if digits > MOST && other == past => {}
        other => failures.push(format!(
            "{}: is {other:?}, where its largest result has {digits} digits at the scale {scale}",
            what()
        )),
    }
}

/// Every operation with `a` as its first operand.
fn judge_operand(
    a: DecimalType,
    types: &[DecimalType],
    extremes: &Extremes,
    failures: &mut Vec<String>,
) {
    let (pa, sa) = (usize::from(a.precision()), a.scale());
    if decimal_result::negation(a) != DecimalResult::Exact(a) {
        failures.push(format!("-{a}: is {:?}", decimal_result::negation(a)));
    }
    for t in 0..=MOST as u8 {
        judge(
            decimal_result::quantize(a, t),
            extremes.scaled[pa][(isize::from(t) - isize::from(sa) + 38) as usize],
            t,
            DecimalResult::Checked(decimal(MOST as u8, t)),
            &|| format!("quantize({a}, {t})"),
            failures,
        );
    }
    for &b in types {
        let (pb, sb) = (usize::from(b.precision()), b.scale());
        let scale = sa.max(sb);
        let aligned_a = Digits::nines(pa).shifted(usize::from(scale - sa));
        let aligned_b = Digits::nines(pb).shifted(usize::from(scale - sb));
        let sum = aligned_a.plus(&aligned_b).count();
        judge(
            decimal_result::sum(a, b),
            sum,
            scale,
            capped(scale, a, b),
            &|| format!("{a} + {b}"),
            failures,
        );
        judge(
            decimal_result::difference(a, b),
            sum,
            scale,
            capped(scale, a, b),
            &|| format!("{a} - {b}"),
            failures,
        );
        judge(
            decimal_result::conditional(a, b),
            aligned_a.count().max(aligned_b.count()),
            scale,
            DecimalResult::Refused(DecimalRefusal::NoCommonType),
            &|| format!("c ? {a} : {b}"),
            failures,
        );
        let product_scale = sa + sb;
        if usize::from(product_scale) > MOST {
            let given = decimal_result::product(a, b);
            if given != DecimalResult::Refused(DecimalRefusal::FractionDigits) {
                failures.push(format!("{a} * {b}: is {given:?}, past 38 fraction digits"));
            }
        } else {
            judge(
                decimal_result::product(a, b),
                extremes.product_scaled[pa][pb][76],
                product_scale,
                capped(product_scale, a, b),
                &|| format!("{a} * {b}"),
                failures,
            );
        }
        for t in 0..=MOST as u8 {
            let exponent = isize::from(t) - isize::from(product_scale);
            judge(
                decimal_result::rounding_product(a, b, t),
                extremes.product_scaled[pa][pb][(exponent + 76) as usize],
                t,
                DecimalResult::Checked(decimal(MOST as u8, t)),
                &|| format!("roundingMul({a}, {b}, {t})"),
                failures,
            );
            let exponent = isize::from(sb) - isize::from(sa) + isize::from(t);
            judge(
                decimal_result::rounding_quotient(a, b, t),
                extremes.scaled[pa][(exponent + 38) as usize],
                t,
                DecimalResult::Checked(decimal(MOST as u8, t)),
                &|| format!("roundingDiv({a}, {b}, {t})"),
                failures,
            );
        }
    }
}

#[test]
fn a_rounding_carries_into_one_more_digit() {
    // quantize(9.99, 1, Rounding.ties_to_even) of decimal(3, 2) is 10.0.
    assert_eq!(
        decimal_result::quantize(decimal(3, 2), 1),
        DecimalResult::Exact(decimal(3, 1))
    );
    // To more fraction digits nothing carries.
    assert_eq!(
        decimal_result::quantize(decimal(3, 2), 4),
        DecimalResult::Exact(decimal(5, 4))
    );
}

#[test]
fn the_result_type_is_the_least_and_not_the_closed_form() {
    // decimal(1, 0) + decimal(1, 1) is at most 9.9, where the closed form says
    // decimal(3, 1).
    assert_eq!(
        decimal_result::sum(decimal(1, 0), decimal(1, 1)),
        DecimalResult::Exact(decimal(2, 1))
    );
    assert_eq!(
        decimal_result::sum(decimal(9, 2), decimal(9, 2)),
        DecimalResult::Exact(decimal(10, 2))
    );
    assert_eq!(
        decimal_result::product(decimal(9, 2), decimal(5, 3)),
        DecimalResult::Exact(decimal(14, 5))
    );
    // 9999999.99 / 0.001 is the integer 9999999990: nothing carries.
    assert_eq!(
        decimal_result::rounding_quotient(decimal(9, 2), decimal(5, 3), 2),
        DecimalResult::Exact(decimal(12, 2))
    );
}

#[test]
fn a_result_past_38_digits_is_checked_or_refused_by_name() {
    assert_eq!(
        decimal_result::product(decimal(38, 0), decimal(38, 0)),
        DecimalResult::Checked(decimal(38, 0))
    );
    assert_eq!(
        decimal_result::product(decimal(38, 20), decimal(38, 18)),
        DecimalResult::Refused(DecimalRefusal::IntegerDigits)
    );
    assert_eq!(
        decimal_result::product(decimal(38, 20), decimal(38, 19)),
        DecimalResult::Refused(DecimalRefusal::FractionDigits)
    );
    assert_eq!(
        decimal_result::conditional(decimal(38, 0), decimal(38, 38)),
        DecimalResult::Refused(DecimalRefusal::NoCommonType)
    );
    assert_eq!(
        decimal_result::sum(decimal(38, 0), decimal(1, 0)),
        DecimalResult::Checked(decimal(38, 0))
    );
    assert_eq!(
        decimal_result::rounding_quotient(decimal(38, 0), decimal(1, 1), 0),
        DecimalResult::Checked(decimal(38, 0))
    );
    for refused in [
        decimal_result::quantize(decimal(9, 2), 39),
        decimal_result::rounding_product(decimal(9, 2), decimal(9, 2), 39),
        decimal_result::rounding_quotient(decimal(9, 2), decimal(9, 2), 39),
    ] {
        assert_eq!(refused, DecimalResult::Refused(DecimalRefusal::Scale));
    }
}

#[test]
fn every_type_and_every_pair_has_the_least_type_of_its_extremes() {
    let types = every_type();
    assert_eq!(types.len(), 779);
    let extremes = Extremes::new();
    let workers = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|worker| {
                let (types, extremes) = (&types, &extremes);
                scope.spawn(move || {
                    let mut failures = Vec::new();
                    for &a in types.iter().skip(worker).step_by(workers) {
                        judge_operand(a, types, extremes, &mut failures);
                    }
                    failures
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a worker ends"))
            .collect()
    });
    assert!(
        failures.is_empty(),
        "{} results of another type than their extremes', the first: {:#?}",
        failures.len(),
        &failures[..failures.len().min(20)]
    );
}
