// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A bound as a term of its named limits (docs/adr/0118, D2), the one algebra of
//! every bound and every cost (docs/adr/0169, D2 item 5 and Open question 2).
//!
//! A term is built from natural constants and variables under `+`, `*`,
//! `max` and the count of pairs, `C(x, 2) = x(x-1)/2`. A variable is a named limit (docs/adr/0050), whose value at a build is
//! the number the build gives it, or the length of the collection a parameter is
//! handed (`|known|`), whose value at a build is the bound the parameter states,
//! and which has none where it states none. Every such term is monotone in each
//! variable, so its value at larger values is never smaller: its value at a
//! build's limits bounds every input those limits admit. The count of pairs is
//! the one factor that is no product of atoms: the sum `0 + 1 + ... + (x-1)`
//! a loop whose start moves one further each pass of the loop around it runs
//! (docs/adr/0169, the amendment of 2026-12-11), which no polynomial with
//! natural coefficients writes without doubling it. It is a factor of the
//! binomial basis Hoffmann, Aehlig and Hofmann's resource analysis writes its
//! bounds in, monotone and natural at every natural value as an atom is.
//!
//! A term is held in a normal form: the largest of a set of polynomials with
//! natural coefficients, a sum distributed over a `max` and a product
//! multiplied out. The form is what a term is printed by (`128*|known|^2 + 3`)
//! and compared by. A polynomial that another is at least coefficient by
//! coefficient is dropped, since the other is at least it at every value; past
//! [`MAX_ARMS`] arms the arms are merged into the polynomial of the largest
//! coefficient of each monomial, which is at least each of them: an
//! over-approximation, never an under-count.
//!
//! Arithmetic saturates at 2^128 - 1 and a value is reported at most
//! 2^64 - 1: a number past either is past every budget, so saturating is an
//! over-approximation as well.

use std::collections::BTreeMap;
use std::fmt;

use crate::forge::bound_expr::BoundExpr;

/// The most polynomials a term keeps before it merges them.
pub const MAX_ARMS: usize = 32;

/// A variable of a term.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Atom {
    /// A named limit (docs/adr/0050): `value` is the number this build gives it.
    Limit {
        /// The limit's name.
        name: String,
        /// Its number at this build.
        value: u64,
    },
    /// The length of the collection `of` names: a parameter, or an expression
    /// whose length the term is written over. `bound` is the most it holds at
    /// this build, `None` where nothing states one; `limit` names the limit
    /// the bound is, where it is one; `over` the expression of a generic's
    /// bound parameters the bound is written as (docs/adr/0192, D1), where it
    /// is one, which has no value until an instance gives each parameter its
    /// number.
    Size {
        /// What the length is of, as written.
        of: String,
        /// Its bound at this build.
        bound: Option<u64>,
        /// The limit the bound is, if it names one.
        limit: Option<String>,
        /// The expression of bound parameters the bound is, if it is one.
        over: Option<BoundExpr>,
    },
}

impl Atom {
    /// The length of `of`, with no bound.
    pub fn unbounded(of: &str) -> Self {
        Self::Size {
            of: of.to_string(),
            bound: None,
            limit: None,
            over: None,
        }
    }

    /// The atom's value at this build, `None` for a length nothing bounds.
    pub fn at_build(&self) -> Option<u128> {
        match self {
            Self::Limit { value, .. } => Some(u128::from(*value)),
            Self::Size { bound, .. } => bound.map(u128::from),
        }
    }

    /// The node of the atom in the wire form of a term (docs/adr/0118, D5).
    fn tree(&self) -> serde_json::Value {
        match self {
            Self::Limit { name, value } => serde_json::json!({ "limit": name, "value": value }),
            Self::Size {
                of, bound, limit, ..
            } => {
                let bound = match (bound, limit) {
                    (Some(value), Some(name)) => {
                        serde_json::json!({ "limit": name, "value": value })
                    }
                    (Some(value), None) => serde_json::json!({ "const": value }),
                    (None, _) => serde_json::Value::Null,
                };
                serde_json::json!({ "size": of, "bound": bound })
            }
        }
    }
}

impl fmt::Display for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limit { name, .. } => f.write_str(name),
            Self::Size { of, .. } => write!(f, "|{of}|"),
        }
    }
}

/// A factor of a monomial: an atom, or the count of pairs of an atom's value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Factor {
    /// The atom's value.
    Atom(Atom),
    /// `C(x, 2) = x(x-1)/2` of the atom's value `x`: how many pairs of
    /// `x` things there are, the sum `0 + 1 + ... + (x-1)`.
    Pairs(Atom),
}

impl Factor {
    /// The atom the factor reads.
    fn atom(&self) -> &Atom {
        match self {
            Self::Atom(atom) | Self::Pairs(atom) => atom,
        }
    }

    /// The factor's value where its atom's value is `value`.
    fn value(&self, value: u128) -> u128 {
        match self {
            Self::Atom(_) => value,
            Self::Pairs(_) => pairs_of(value),
        }
    }

    /// The degree of the factor in its atom.
    fn degree(&self) -> u32 {
        match self {
            Self::Atom(_) => 1,
            Self::Pairs(_) => 2,
        }
    }
}

impl fmt::Display for Factor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Atom(atom) => write!(f, "{atom}"),
            Self::Pairs(atom) => write!(f, "C({atom},2)"),
        }
    }
}

/// `C(value, 2)`, saturating.
fn pairs_of(value: u128) -> u128 {
    let less = value.saturating_sub(1);
    if value.is_multiple_of(2) {
        (value / 2).saturating_mul(less)
    } else {
        value.saturating_mul(less / 2)
    }
}

/// A product of factors, each with its power.
type Monomial = BTreeMap<Factor, u32>;

/// A polynomial: each monomial with its coefficient, the constant the empty
/// monomial's. No coefficient is 0.
type Poly = BTreeMap<Monomial, u128>;

/// A term in its normal form: the largest of its polynomials, at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    arms: Vec<Poly>,
}

impl Default for Term {
    fn default() -> Self {
        Self::zero()
    }
}

impl Term {
    /// The term 0.
    pub fn zero() -> Self {
        Self {
            arms: vec![Poly::new()],
        }
    }

    /// The natural `value`.
    pub fn constant(value: u128) -> Self {
        let mut poly = Poly::new();
        if value > 0 {
            poly.insert(Monomial::new(), value);
        }
        Self { arms: vec![poly] }
    }

    /// The variable `atom`.
    pub fn atom(atom: Atom) -> Self {
        Self::factor(Factor::Atom(atom))
    }

    /// The monomial of the one factor `factor`.
    fn factor(factor: Factor) -> Self {
        let mut monomial = Monomial::new();
        monomial.insert(factor, 1);
        let mut poly = Poly::new();
        poly.insert(monomial, 1);
        Self { arms: vec![poly] }
    }

    /// How many pairs of the term's value there are, `C(t, 2) = t(t-1)/2`:
    /// the sum `0 + 1 + ... + (t-1)`. Exact where the term is a constant or
    /// an atom; through a sum by Vandermonde's identity,
    /// `C(a + b, 2) = C(a, 2) + a*b + C(b, 2)`, and through a coefficient by
    /// `C(c*m, 2) = c^2*C(m, 2) + C(c, 2)*m`; a monomial of more than one
    /// factor counts as its square, which is at least its pairs. Of the
    /// largest of several polynomials, the largest of their pairs, since the
    /// count is monotone.
    pub fn pairs(&self) -> Self {
        let mut arms = Vec::with_capacity(self.arms.len());
        for arm in &self.arms {
            let mut sum = Poly::new();
            let monomials: Vec<(&Monomial, u128)> = arm.iter().map(|(m, c)| (m, *c)).collect();
            for (at, (monomial, coefficient)) in monomials.iter().enumerate() {
                // C(c*m, 2) = c^2*C(m, 2) + C(c, 2)*m.
                let square = coefficient.saturating_mul(*coefficient);
                for (pairs, times) in monomial_pairs(monomial) {
                    add_into(&mut sum, pairs, square.saturating_mul(times));
                }
                add_into(&mut sum, (*monomial).clone(), pairs_of(*coefficient));
                // Each product of two distinct monomials once.
                for (other, by) in &monomials[at + 1..] {
                    let product = monomial_times(monomial, other);
                    add_into(&mut sum, product, coefficient.saturating_mul(*by));
                }
            }
            arms.push(sum);
        }
        Self::normal(arms)
    }

    /// Whether the term is 0.
    pub fn is_zero(&self) -> bool {
        self.arms.iter().all(Poly::is_empty)
    }

    /// The sum of the two.
    pub fn plus(&self, other: &Self) -> Self {
        let mut arms = Vec::with_capacity(self.arms.len() * other.arms.len());
        for a in &self.arms {
            for b in &other.arms {
                let mut sum = a.clone();
                for (monomial, coefficient) in b {
                    add_into(&mut sum, monomial.clone(), *coefficient);
                }
                arms.push(sum);
            }
        }
        Self::normal(arms)
    }

    /// The product of the two, each sum multiplied out.
    pub fn times(&self, other: &Self) -> Self {
        let mut arms = Vec::with_capacity(self.arms.len() * other.arms.len());
        for a in &self.arms {
            for b in &other.arms {
                arms.push(poly_times(a, b));
            }
        }
        Self::normal(arms)
    }

    /// The larger of the two.
    pub fn max(&self, other: &Self) -> Self {
        let mut arms = self.arms.clone();
        arms.extend(other.arms.iter().cloned());
        Self::normal(arms)
    }

    /// The sum of every term of `terms`, 0 for none.
    pub fn sum<'t>(terms: impl IntoIterator<Item = &'t Term>) -> Self {
        terms
            .into_iter()
            .fold(Self::zero(), |sum, term| sum.plus(term))
    }

    /// The term with each atom `with` answers replaced by its answer, each
    /// other atom kept: a callee's term read at its caller's arguments.
    pub fn substitute(&self, with: &dyn Fn(&Atom) -> Option<Term>) -> Self {
        let mut result: Option<Self> = None;
        for arm in &self.arms {
            let mut value = Self::zero();
            for (monomial, coefficient) in arm {
                let mut product = Self::constant(*coefficient);
                for (read, power) in monomial {
                    let atom = read.atom();
                    let base = with(atom).unwrap_or_else(|| Self::atom(atom.clone()));
                    let factor = match read {
                        Factor::Atom(_) => base,
                        Factor::Pairs(_) => base.pairs(),
                    };
                    for _ in 0..*power {
                        product = product.times(&factor);
                    }
                }
                value = value.plus(&product);
            }
            result = Some(match result {
                Some(sofar) => sofar.max(&value),
                None => value,
            });
        }
        result.unwrap_or_default()
    }

    /// The term's value where `env` gives each atom its value, `None` where
    /// an atom it reads has none.
    pub fn value(&self, env: &dyn Fn(&Atom) -> Option<u128>) -> Option<u128> {
        let mut largest = 0u128;
        for arm in &self.arms {
            let mut sum = 0u128;
            for (monomial, coefficient) in arm {
                let mut product = *coefficient;
                for (read, power) in monomial {
                    let base = read.value(env(read.atom())?);
                    for _ in 0..*power {
                        product = product.saturating_mul(base);
                    }
                }
                sum = sum.saturating_add(product);
            }
            largest = largest.max(sum);
        }
        Some(largest)
    }

    /// The term's value at this build's limits and bounds, `None` where a
    /// length it reads has no bound.
    pub fn at_build(&self) -> Option<u128> {
        self.value(&Atom::at_build)
    }

    /// Each polynomial of the term as a bound expression (docs/adr/0192, D2),
    /// each atom written as `atom` writes it: the arms a generic's cost is
    /// compared by, coefficient by coefficient, with its budget
    /// (docs/adr/0169, D2 item 5). `None` where `atom` writes no atom the
    /// term reads, or a coefficient passes 2^64 - 1.
    pub fn arms_over(&self, atom: &dyn Fn(&Atom) -> Option<BoundExpr>) -> Option<Vec<BoundExpr>> {
        self.arms
            .iter()
            .map(|arm| {
                let mut sum = BoundExpr::natural(0);
                for (monomial, coefficient) in arm {
                    let mut product = BoundExpr::natural(u64::try_from(*coefficient).ok()?);
                    for (read, power) in monomial {
                        let factor = atom(read.atom())?;
                        // C(x, 2) is at most x*x: a bound expression has no
                        // subtraction, and the arm stays at least the term.
                        let factor = match read {
                            Factor::Atom(_) => factor,
                            Factor::Pairs(_) => factor.times(&factor)?,
                        };
                        for _ in 0..*power {
                            product = product.times(&factor)?;
                        }
                    }
                    sum = sum.plus(&product)?;
                }
                Some(sum)
            })
            .collect()
    }

    /// Each atom the term reads, once, in order.
    pub fn atoms(&self) -> Vec<&Atom> {
        let mut out: Vec<&Atom> = self
            .arms
            .iter()
            .flat_map(|arm| arm.keys())
            .flat_map(|monomial| monomial.keys())
            .map(Factor::atom)
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Each atom the term reads that has no value at this build, once.
    pub fn unbounded_atoms(&self) -> Vec<&Atom> {
        self.atoms()
            .into_iter()
            .filter(|atom| atom.at_build().is_none())
            .collect()
    }

    /// The largest total power of a monomial: the degree printed for the
    /// reader (docs/adr/0169, D2 item 5, "Why a value and not a class").
    pub fn degree(&self) -> u32 {
        self.arms
            .iter()
            .flat_map(|arm| arm.keys())
            .map(monomial_degree)
            .max()
            .unwrap_or(0)
    }

    /// The term written as an integer expression of a target language: each
    /// atom as `atom` writes it, a product as its factors joined by `*` (each
    /// in parentheses where there is more than one), a sum as its terms joined
    /// by `+`, and the larger of two arms as `max` writes it. `None` where
    /// `atom` writes no atom the term reads, or the term counts the pairs of
    /// one, which no statement's own ticks do: a generated count of the ticks a
    /// statement spends (docs/adr/0169, D2 item 5) is written so.
    pub fn render(
        &self,
        atom: &dyn Fn(&Atom) -> Option<String>,
        max: &dyn Fn(&str, &str) -> String,
    ) -> Option<String> {
        let mut written: Option<String> = None;
        for arm in &self.arms {
            let mut terms = Vec::with_capacity(arm.len());
            for (monomial, coefficient) in arm {
                let mut factors = Vec::new();
                if *coefficient != 1 || monomial.is_empty() {
                    factors.push(coefficient.to_string());
                }
                for (read, power) in monomial {
                    let factor = match read {
                        Factor::Atom(read) => atom(read)?,
                        Factor::Pairs(_) => return None,
                    };
                    for _ in 0..*power {
                        factors.push(factor.clone());
                    }
                }
                // An atom stands in parentheses among other factors, so the
                // operators it is written with bind inside it.
                let coefficient_first = usize::from(*coefficient != 1 || monomial.is_empty());
                terms.push(if factors.len() == 1 {
                    factors.remove(0)
                } else {
                    factors
                        .iter()
                        .enumerate()
                        .map(|(at, factor)| {
                            if at < coefficient_first {
                                factor.clone()
                            } else {
                                format!("({factor})")
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" * ")
                });
            }
            let sum = if terms.is_empty() {
                "0".to_string()
            } else {
                terms.join(" + ")
            };
            written = Some(match written {
                Some(sofar) => max(&sofar, &sum),
                None => sum,
            });
        }
        Some(written.unwrap_or_else(|| "0".to_string()))
    }

    /// The wire form of the term (docs/adr/0118, D5): a tree of `max`, `sum`,
    /// `product`, `pairs`, `const`, `limit` and `size` nodes, which a consumer
    /// evaluates at its own values without reading an expression language.
    pub fn tree(&self) -> serde_json::Value {
        let mut arms: Vec<serde_json::Value> = self.arms.iter().map(poly_tree).collect();
        if arms.len() == 1 {
            arms.remove(0)
        } else {
            serde_json::json!({ "max": arms })
        }
    }

    /// Hold `arms` in the normal form: no arm another is at least, the arms
    /// sorted, at most [`MAX_ARMS`] of them.
    fn normal(arms: Vec<Poly>) -> Self {
        let mut kept: Vec<Poly> = Vec::with_capacity(arms.len());
        for arm in arms {
            if kept.iter().any(|held| dominates(held, &arm)) {
                continue;
            }
            kept.retain(|held| !dominates(&arm, held));
            kept.push(arm);
        }
        if kept.len() > MAX_ARMS {
            let mut merged = Poly::new();
            for arm in &kept {
                for (monomial, coefficient) in arm {
                    let held = merged.entry(monomial.clone()).or_insert(0);
                    *held = (*held).max(*coefficient);
                }
            }
            kept = vec![merged];
        }
        if kept.is_empty() {
            kept.push(Poly::new());
        }
        kept.sort();
        Self { arms: kept }
    }
}

/// Add `coefficient` of `monomial` into `poly`.
fn add_into(poly: &mut Poly, monomial: Monomial, coefficient: u128) {
    if coefficient == 0 {
        return;
    }
    let held = poly.entry(monomial).or_insert(0);
    *held = held.saturating_add(coefficient);
}

/// The product of two polynomials.
fn poly_times(a: &Poly, b: &Poly) -> Poly {
    let mut product = Poly::new();
    for (left, x) in a {
        for (right, y) in b {
            add_into(
                &mut product,
                monomial_times(left, right),
                x.saturating_mul(*y),
            );
        }
    }
    product
}

/// The product of two monomials.
fn monomial_times(left: &Monomial, right: &Monomial) -> Monomial {
    let mut monomial = left.clone();
    for (factor, power) in right {
        let held = monomial.entry(factor.clone()).or_insert(0);
        *held = held.saturating_add(*power);
    }
    monomial
}

/// The total degree of `monomial`, a count of pairs of degree two.
fn monomial_degree(monomial: &Monomial) -> u32 {
    monomial
        .iter()
        .map(|(factor, power)| factor.degree().saturating_mul(*power))
        .sum()
}

/// `C(m, 2)` of the monomial `m` as monomials with their coefficients: none
/// for the constant 1, the pairs of an atom read once, and the monomial's
/// square, at least its pairs, for any other.
fn monomial_pairs(monomial: &Monomial) -> Vec<(Monomial, u128)> {
    let mut factors = monomial.iter();
    match (factors.next(), factors.next()) {
        (None, _) => Vec::new(),
        (Some((Factor::Atom(atom), 1)), None) => {
            let mut pairs = Monomial::new();
            pairs.insert(Factor::Pairs(atom.clone()), 1);
            vec![(pairs, 1)]
        }
        _ => vec![(monomial_times(monomial, monomial), 1)],
    }
}

/// Whether `held` is at least `other` coefficient by coefficient, and so at
/// every value of the atoms.
fn dominates(held: &Poly, other: &Poly) -> bool {
    other
        .iter()
        .all(|(monomial, coefficient)| held.get(monomial).is_some_and(|c| c >= coefficient))
}

/// A number of the wire form, at most 2^64 - 1.
fn wire_number(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

/// The wire form of one polynomial.
fn poly_tree(poly: &Poly) -> serde_json::Value {
    let mut terms: Vec<serde_json::Value> = ordered(poly)
        .into_iter()
        .map(|(monomial, coefficient)| {
            let mut factors: Vec<serde_json::Value> = Vec::new();
            if coefficient != 1 || monomial.is_empty() {
                factors.push(serde_json::json!({ "const": wire_number(coefficient) }));
            }
            for (factor, power) in monomial {
                let tree = match factor {
                    Factor::Atom(atom) => atom.tree(),
                    Factor::Pairs(atom) => serde_json::json!({ "pairs": atom.tree() }),
                };
                for _ in 0..*power {
                    factors.push(tree.clone());
                }
            }
            if factors.len() == 1 {
                factors.remove(0)
            } else {
                serde_json::json!({ "product": factors })
            }
        })
        .collect();
    match terms.len() {
        0 => serde_json::json!({ "const": 0 }),
        1 => terms.remove(0),
        _ => serde_json::json!({ "sum": terms }),
    }
}

/// The monomials of `poly` in the order a reader reads them: the highest
/// degree first, the constant last.
fn ordered(poly: &Poly) -> Vec<(&Monomial, u128)> {
    let mut terms: Vec<(&Monomial, u128)> = poly.iter().map(|(m, c)| (m, *c)).collect();
    terms.sort_by(|(a, _), (b, _)| {
        monomial_degree(b)
            .cmp(&monomial_degree(a))
            .then_with(|| a.cmp(b))
    });
    terms
}

/// One polynomial as a reader reads it: `128*|known|^2 + 5*|known| + 3`.
fn poly_text(poly: &Poly) -> String {
    let terms: Vec<String> = ordered(poly)
        .into_iter()
        .map(|(monomial, coefficient)| {
            let mut factors: Vec<String> = Vec::new();
            if coefficient != 1 || monomial.is_empty() {
                factors.push(coefficient.to_string());
            }
            for (factor, power) in monomial {
                factors.push(if *power == 1 {
                    factor.to_string()
                } else {
                    format!("{factor}^{power}")
                });
            }
            factors.join("*")
        })
        .collect();
    if terms.is_empty() {
        "0".to_string()
    } else {
        terms.join(" + ")
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let arms: Vec<String> = self.arms.iter().map(poly_text).collect();
        if arms.len() == 1 {
            f.write_str(&arms[0])
        } else {
            write!(f, "max({})", arms.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(of: &str, bound: u64) -> Term {
        Term::atom(Atom::Size {
            of: of.to_string(),
            bound: Some(bound),
            limit: None,
            over: None,
        })
    }

    #[test]
    fn a_nested_walk_is_printed_with_its_power_and_valued_at_its_bound() {
        // |known| * (1 + |known| * 3), multiplied out.
        let known = size("known", 4096);
        let inner = Term::constant(1).plus(&known.times(&Term::constant(3)));
        let term = known.times(&inner);
        assert_eq!(term.to_string(), "3*|known|^2 + |known|");
        assert_eq!(term.at_build(), Some(3 * 4096 * 4096 + 4096));
        assert_eq!(term.degree(), 2);
    }

    #[test]
    fn a_term_is_written_as_an_expression_of_a_target_language() {
        let x = size("x", 4);
        let term = Term::constant(2)
            .times(&x)
            .times(&x)
            .plus(&Term::constant(3))
            .max(&x.times(&Term::constant(100)));
        let written = term.render(
            &|atom| match atom {
                Atom::Size { of, .. } => Some(format!("{of}.len() as u64")),
                Atom::Limit { value, .. } => Some(value.to_string()),
            },
            &|a, b| format!("max({a}, {b})"),
        );
        assert_eq!(
            written.as_deref(),
            Some("max(3 + 2 * (x.len() as u64) * (x.len() as u64), 100 * (x.len() as u64))")
        );
        assert_eq!(
            x.render(&|_| Some("n".to_string()), &|a, _| a.to_string())
                .as_deref(),
            Some("n")
        );
        assert_eq!(
            term.render(&|_| None, &|a, _| a.to_string()),
            None,
            "an atom it cannot write leaves the term unwritten"
        );
    }

    #[test]
    fn a_branch_keeps_the_larger_arm_and_drops_the_dominated_one() {
        let x = size("x", 8);
        let small = Term::constant(2).plus(&x);
        let large = Term::constant(3).plus(&x.times(&Term::constant(2)));
        assert_eq!(small.max(&large), large);
        // Neither is at least the other everywhere: both arms stay.
        let other = Term::constant(100);
        let both = large.max(&other);
        assert_eq!(both.to_string(), "max(2*|x| + 3, 100)");
        assert_eq!(both.at_build(), Some(100));
    }

    #[test]
    fn a_length_with_no_bound_has_no_value_and_is_named() {
        let term = Term::atom(Atom::unbounded("data")).plus(&Term::constant(1));
        assert_eq!(term.at_build(), None);
        assert_eq!(term.unbounded_atoms(), vec![&Atom::unbounded("data")]);
        // Valued at a run's own length, it has one.
        assert_eq!(term.value(&|_| Some(5)), Some(6));
    }

    #[test]
    fn a_callee_term_is_read_at_its_callers_argument() {
        let callee = size("p", 64).times(&Term::constant(2));
        let caller = callee.substitute(&|atom| match atom {
            Atom::Size { of, .. } if of == "p" => Some(size("q", 16)),
            _ => None,
        });
        assert_eq!(caller.to_string(), "2*|q|");
        assert_eq!(caller.at_build(), Some(32));
    }

    #[test]
    fn the_wire_form_is_a_tree_of_its_nodes() {
        let term = Term::constant(1).plus(&Term::atom(Atom::Limit {
            name: "peers".to_string(),
            value: 4,
        }));
        assert_eq!(
            term.tree(),
            serde_json::json!({ "sum": [{ "limit": "peers", "value": 4 }, { "const": 1 }] })
        );
    }

    /// Turns red if a count of pairs is read as its square or as nothing, or
    /// a sum's pairs lose the products of its parts (`Term::pairs`).
    #[test]
    fn the_pairs_of_a_length_are_counted_exactly_and_through_a_sum() {
        let n = size("n", 64);
        let pairs = n.pairs();
        assert_eq!(pairs.to_string(), "C(|n|,2)");
        assert_eq!(pairs.at_build(), Some(64 * 63 / 2));
        assert_eq!(pairs.degree(), 2);
        assert_eq!(
            pairs.atoms(),
            vec![&Atom::Size {
                of: "n".to_string(),
                bound: Some(64),
                limit: None,
                over: None,
            }]
        );
        // C(2n + 3, 2) = 4*C(n,2) + C(2,2)*n + 2*3*n + C(3,2), exact at each n.
        let sum = n.times(&Term::constant(2)).plus(&Term::constant(3)).pairs();
        assert_eq!(sum.to_string(), "4*C(|n|,2) + 7*|n| + 3");
        for at in [0u128, 1, 2, 5, 64] {
            let whole = 2 * at + 3;
            assert_eq!(
                sum.value(&|_| Some(at)),
                Some(whole * (whole - 1) / 2),
                "at {at}"
            );
        }
        assert_eq!(Term::constant(5).pairs(), Term::constant(10));
        assert_eq!(Term::constant(1).pairs(), Term::zero());
        // A product counts as its square, at least its pairs.
        let product = n.times(&n).pairs();
        assert_eq!(product.to_string(), "|n|^4");
        // Read at a caller's argument, the pairs are of the argument.
        let caller = pairs.substitute(&|atom| match atom {
            Atom::Size { of, .. } if of == "n" => Some(size("m", 8).plus(&Term::constant(1))),
            _ => None,
        });
        assert_eq!(caller.to_string(), "C(|m|,2) + |m|");
        assert_eq!(caller.at_build(), Some(9 * 8 / 2));
        assert_eq!(
            pairs.tree(),
            serde_json::json!({ "pairs": { "size": "n", "bound": { "const": 64 } } })
        );
        assert_eq!(
            pairs.render(&|_| Some("n".to_string()), &|a, _| a.to_string()),
            None,
            "no statement's own ticks count pairs, so none is written"
        );
    }

    #[test]
    fn past_the_most_arms_the_arms_merge_into_one_at_least_each() {
        let x = size("x", 2);
        let mut term = Term::zero();
        // One arm more than the most kept, each k*|x| + (100 - k), none at
        // least another: the last one added merges them all.
        for k in 0..=(MAX_ARMS as u128) {
            let arm = x.times(&Term::constant(k)).plus(&Term::constant(100 - k));
            term = term.max(&arm);
        }
        assert_eq!(term.to_string(), format!("{MAX_ARMS}*|x| + 100"));
    }
}
