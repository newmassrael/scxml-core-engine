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
//! A size has three operations more that no polynomial writes, each a kernel:
//! a factor that applies a function to a polynomial held in this normal form,
//! as a rational normal form holds a function it does not expand as a new
//! variable whose argument is in normal form itself (Moses 1971):
//!
//! - `min`, the least of polynomials none of which is at least another: a
//!   declared bound met with what the field that carries the length can say;
//! - the bytes of a CBOR head's argument (RFC 8949, section 3), 0 below 24, 1
//!   below 2^8, 2 below 2^16, 4 below 2^32 and 8 past it, so that a head is
//!   `1 + cbor_arg(t)` and its one certain byte is a constant of the term;
//! - a quotient rounded up, `ceil(t / d)` for a natural `d` of at least 2,
//!   the whole multiples of `d` taken out first,
//!   `ceil((d*q + r) / d) = q + ceil(r / d)`, so each coefficient of its
//!   argument is below `d`: the cuts of a folded line.
//!
//! Each is monotone in its argument and natural at every natural value, so a
//! term stays monotone in each variable, and a polynomial at least another
//! coefficient by coefficient is still at least it at every value. A monotone
//! function commutes with `max` (`min(max(a, b), c) = max(min(a, c), min(b,
//! c))`), so the argument of a kernel is one polynomial and a term stays the
//! largest of its polynomials.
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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU128;

use crate::forge::bound_expr::BoundExpr;
use crate::forge::value_type::cbor_head_len;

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
    /// A limit the build that compiles the generated tree fixes
    /// (`<sce:build-limit>`, docs/adr/0222): it has no number at generation,
    /// and the code that tree holds reads it from the constant that build
    /// supplies.
    BuildLimit {
        /// The limit's name.
        name: String,
    },
    /// The length of the collection `of` names: a parameter, or an expression
    /// whose length the term is written over; or the length of the largest
    /// encoding of a value of the type `of`, a member of an inductive
    /// document, which no operation of the term writes (docs/adr/0164, D4).
    /// `bound` is the most it holds at this build, `None` where nothing
    /// states one; `limit` names the limit the bound is, where it is one;
    /// `over` the expression of a generic's bound parameters the bound is
    /// written as (docs/adr/0192, D1), where it is one, which has no value
    /// until an instance gives each parameter its number.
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

    /// The atom's value at this build, `None` for a length nothing bounds
    /// and for a limit the build that compiles the tree fixes.
    pub fn at_build(&self) -> Option<u128> {
        match self {
            Self::Limit { value, .. } => Some(u128::from(*value)),
            Self::BuildLimit { .. } => None,
            Self::Size { bound, .. } => bound.map(u128::from),
        }
    }

    /// The node of the atom in the wire form of a term (docs/adr/0118, D5).
    fn tree(&self) -> serde_json::Value {
        match self {
            Self::Limit { name, value } => serde_json::json!({ "limit": name, "value": value }),
            Self::BuildLimit { name } => serde_json::json!({ "build_limit": name }),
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
            Self::Limit { name, .. } | Self::BuildLimit { name } => f.write_str(name),
            Self::Size { of, .. } => write!(f, "|{of}|"),
        }
    }
}

/// A factor of a monomial: an atom, the count of pairs of an atom's value, or
/// a kernel, a function the normal form does not expand applied to a
/// polynomial in normal form.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Factor {
    /// The atom's value.
    Atom(Atom),
    /// `C(x, 2) = x(x-1)/2` of the atom's value `x`: how many pairs of
    /// `x` things there are, the sum `0 + 1 + ... + (x-1)`.
    Pairs(Atom),
    /// The bytes that follow the initial byte of a CBOR head whose argument is
    /// the polynomial's value (RFC 8949, section 3): 0 below 24, 1 below 2^8, 2
    /// below 2^16, 4 below 2^32, 8 past it. The polynomial is no constant.
    CborArgument(Poly),
    /// The polynomial's value divided by the number, at least 2, rounded up.
    /// The polynomial is no constant, and each of its coefficients is below
    /// the number.
    CeilDiv(Poly, u128),
    /// The least of at least two polynomials, none of which is at least
    /// another coefficient by coefficient.
    Least(BTreeSet<Poly>),
}

impl Factor {
    /// The factor's value where `env` gives each atom its value, `None` where
    /// an atom it reads has none.
    fn value(&self, env: &dyn Fn(&Atom) -> Option<u128>) -> Option<u128> {
        Some(match self {
            Self::Atom(atom) => env(atom)?,
            Self::Pairs(atom) => pairs_of(env(atom)?),
            Self::CborArgument(poly) => cbor_argument_of(poly_value(poly, env)?),
            Self::CeilDiv(poly, by) => poly_value(poly, env)?.div_ceil(*by),
            Self::Least(polys) => {
                let mut least = u128::MAX;
                for poly in polys {
                    least = least.min(poly_value(poly, env)?);
                }
                least
            }
        })
    }

    /// The degree of the factor in its atoms: a CBOR head's argument bytes
    /// are at most 8, of degree 0; a quotient is of its argument's degree, and
    /// the least of several of the least of theirs.
    fn degree(&self) -> u32 {
        match self {
            Self::Atom(_) => 1,
            Self::Pairs(_) => 2,
            Self::CborArgument(_) => 0,
            Self::CeilDiv(poly, _) => poly_degree(poly),
            Self::Least(polys) => polys.iter().map(poly_degree).min().unwrap_or(0),
        }
    }

    /// Push each atom the factor reads onto `out`.
    fn collect_atoms<'t>(&'t self, out: &mut Vec<&'t Atom>) {
        match self {
            Self::Atom(atom) | Self::Pairs(atom) => out.push(atom),
            Self::CborArgument(poly) | Self::CeilDiv(poly, _) => poly_atoms(poly, out),
            Self::Least(polys) => {
                for poly in polys {
                    poly_atoms(poly, out);
                }
            }
        }
    }

    /// The factor with each atom `with` answers replaced by its answer, each
    /// other atom kept, the function of a kernel applied again to its argument
    /// so read ([`Term::substitute`]).
    fn substitute(&self, with: &dyn Fn(&Atom) -> Option<Term>) -> Term {
        let read = |atom: &Atom| with(atom).unwrap_or_else(|| Term::atom(atom.clone()));
        match self {
            Self::Atom(atom) => read(atom),
            Self::Pairs(atom) => read(atom).pairs(),
            Self::CborArgument(poly) => poly_substitute(poly, with).cbor_argument(),
            Self::CeilDiv(poly, by) => poly_substitute(poly, with).ceil_by(*by),
            Self::Least(polys) => polys
                .iter()
                .map(|poly| poly_substitute(poly, with))
                .reduce(|least, next| least.min(&next))
                .unwrap_or_default(),
        }
    }

    /// A bound expression at least the factor, each atom written as `atom`
    /// writes it ([`Term::arms_over`]). A bound expression has no subtraction,
    /// no `min` and no quotient, so each is read as one at least it: `C(x, 2)`
    /// as `x*x`, a CBOR head's argument bytes as 8, a quotient as what it
    /// divides and the least of several as the first of them.
    fn bound_over(&self, atom: &dyn Fn(&Atom) -> Option<BoundExpr>) -> Option<BoundExpr> {
        match self {
            Self::Atom(read) => atom(read),
            Self::Pairs(read) => {
                let x = atom(read)?;
                x.times(&x)
            }
            Self::CborArgument(_) => Some(BoundExpr::natural(8)),
            Self::CeilDiv(poly, _) => poly_bound(poly, atom),
            Self::Least(polys) => poly_bound(polys.first()?, atom),
        }
    }

    /// The node of the factor in the wire form of a term (docs/adr/0118, D5).
    fn tree(&self) -> serde_json::Value {
        match self {
            Self::Atom(atom) => atom.tree(),
            Self::Pairs(atom) => serde_json::json!({ "pairs": atom.tree() }),
            Self::CborArgument(poly) => serde_json::json!({ "cbor_argument": poly_tree(poly) }),
            Self::CeilDiv(poly, by) => serde_json::json!({
                "ceil_div": { "term": poly_tree(poly), "by": wire_number(*by) }
            }),
            Self::Least(polys) => {
                let parts: Vec<serde_json::Value> = polys.iter().map(poly_tree).collect();
                serde_json::json!({ "min": parts })
            }
        }
    }
}

impl fmt::Display for Factor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Atom(atom) => write!(f, "{atom}"),
            Self::Pairs(atom) => write!(f, "C({atom},2)"),
            Self::CborArgument(poly) => write!(f, "cbor_arg({})", poly_text(poly)),
            Self::CeilDiv(poly, by) => write!(f, "ceil(({}) / {by})", poly_text(poly)),
            Self::Least(polys) => {
                let parts: Vec<String> = polys.iter().map(poly_text).collect();
                write!(f, "min({})", parts.join(", "))
            }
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

/// The bytes that follow the initial byte of a CBOR head whose argument is
/// `value`: its head's length ([`cbor_head_len`]) less that byte. An argument
/// past 2^64 - 1, which no head writes, is counted at the most a head takes.
fn cbor_argument_of(value: u128) -> u128 {
    u128::from(cbor_head_len(u64::try_from(value).unwrap_or(u64::MAX)) - 1)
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
        Self {
            arms: vec![constant_poly(value)],
        }
    }

    /// The variable `atom`.
    pub fn atom(atom: Atom) -> Self {
        Self {
            arms: vec![factor_poly(Factor::Atom(atom))],
        }
    }

    /// A bound a document writes: the limit `limit` names, whose number at this
    /// build is `value` (`name=N`, docs/adr/0077 section 8), or the number
    /// `value` where it names none.
    pub fn bound(limit: Option<&str>, value: u64) -> Self {
        match limit {
            Some(name) => Self::atom(Atom::Limit {
                name: name.to_string(),
                value,
            }),
            None => Self::constant(u128::from(value)),
        }
    }

    /// How many pairs of the term's value there are, `C(t, 2) = t(t-1)/2`:
    /// the sum `0 + 1 + ... + (t-1)`. Exact where the term is a constant or
    /// an atom; through a sum by Vandermonde's identity,
    /// `C(a + b, 2) = C(a, 2) + a*b + C(b, 2)`, and through a coefficient by
    /// `C(c*m, 2) = c^2*C(m, 2) + C(c, 2)*m`; a monomial of more than one
    /// factor, or of a kernel, counts as its square, which is at least its
    /// pairs. Of the largest of several polynomials, the largest of their
    /// pairs, since the count is monotone.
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

    /// The smaller of the two: for each arm of one and each arm of the other,
    /// the least of the two, the largest of those
    /// (`min(max(a, b), c) = max(min(a, c), min(b, c))`, the naturals under
    /// `min` and `max` being a distributive lattice). Of two polynomials one
    /// of which is at least the other coefficient by coefficient, the other;
    /// of two numbers, the smaller; else the kernel of their least.
    pub fn min(&self, other: &Self) -> Self {
        let mut arms = Vec::with_capacity(self.arms.len() * other.arms.len());
        for a in &self.arms {
            for b in &other.arms {
                arms.push(least([a.clone(), b.clone()]));
            }
        }
        Self::normal(arms)
    }

    /// The length of a CBOR head whose argument is the term's value (RFC 8949,
    /// section 3): its initial byte, and the 0, 1, 2, 4 or 8 bytes the argument
    /// takes after it. A number's head is that number of bytes.
    pub fn cbor_head(&self) -> Self {
        Self::constant(1).plus(&self.cbor_argument())
    }

    /// The bytes that follow the initial byte of a CBOR head whose argument is
    /// the term's value, of each arm, the largest of them: the count is
    /// monotone, so it commutes with `max`.
    fn cbor_argument(&self) -> Self {
        let arms = self
            .arms
            .iter()
            .map(|arm| match constant_of(arm) {
                Some(value) => constant_poly(cbor_argument_of(value)),
                None => factor_poly(Factor::CborArgument(arm.clone())),
            })
            .collect();
        Self::normal(arms)
    }

    /// The term's value divided by `by`, rounded up: of each arm, the whole
    /// multiples of `by` its coefficients hold taken out exactly,
    /// `ceil((by*q + r) / by) = q + ceil(r / by)`, and the rest the kernel of
    /// its quotient, or the number it is where it is one.
    pub fn ceil_div(&self, by: NonZeroU128) -> Self {
        self.ceil_by(by.get())
    }

    /// [`Self::ceil_div`] by `by`, at least 1.
    fn ceil_by(&self, by: u128) -> Self {
        if by == 1 {
            return self.clone();
        }
        Self::normal(self.arms.iter().map(|arm| ceil_poly(arm, by)).collect())
    }

    /// The term as a constant and a sum of atoms, each with its coefficient:
    /// where it is one polynomial each of whose monomials is the constant or
    /// one atom to the first power, the atoms in the order of [`Atom`].
    /// `None` for any other term: the largest of two polynomials, a product
    /// of atoms, a kernel.
    pub fn linear(&self) -> Option<(u128, Vec<(&Atom, u128)>)> {
        let [poly] = self.arms.as_slice() else {
            return None;
        };
        let mut constant = 0;
        let mut atoms = Vec::new();
        for (monomial, coefficient) in poly {
            let mut factors = monomial.iter();
            match (factors.next(), factors.next()) {
                (None, _) => constant = *coefficient,
                (Some((Factor::Atom(atom), 1)), None) => atoms.push((atom, *coefficient)),
                _ => return None,
            }
        }
        Some((constant, atoms))
    }

    /// The sum of every term of `terms`, 0 for none.
    pub fn sum<'t>(terms: impl IntoIterator<Item = &'t Term>) -> Self {
        terms
            .into_iter()
            .fold(Self::zero(), |sum, term| sum.plus(term))
    }

    /// The term with each atom `with` answers replaced by its answer, each
    /// other atom kept: a callee's term read at its caller's arguments. A
    /// kernel is applied again to its argument so read, so it folds to a
    /// number where the argument is one.
    pub fn substitute(&self, with: &dyn Fn(&Atom) -> Option<Term>) -> Self {
        self.arms
            .iter()
            .map(|arm| poly_substitute(arm, with))
            .reduce(|largest, next| largest.max(&next))
            .unwrap_or_default()
    }

    /// The term's value where `env` gives each atom its value, `None` where
    /// an atom it reads has none.
    pub fn value(&self, env: &dyn Fn(&Atom) -> Option<u128>) -> Option<u128> {
        let mut largest = 0u128;
        for arm in &self.arms {
            largest = largest.max(poly_value(arm, env)?);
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
    /// (docs/adr/0169, D2 item 5). A factor a bound expression does not write
    /// is read as one at least it, so each arm stays at least the term's
    /// ([`Factor::bound_over`]). `None` where `atom` writes no atom the
    /// term reads, or a coefficient passes 2^64 - 1.
    pub fn arms_over(&self, atom: &dyn Fn(&Atom) -> Option<BoundExpr>) -> Option<Vec<BoundExpr>> {
        self.arms.iter().map(|arm| poly_bound(arm, atom)).collect()
    }

    /// Each atom the term reads, once, in order.
    pub fn atoms(&self) -> Vec<&Atom> {
        let mut out: Vec<&Atom> = Vec::new();
        for arm in &self.arms {
            poly_atoms(arm, &mut out);
        }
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
        self.arms.iter().map(poly_degree).max().unwrap_or(0)
    }

    /// The term written as an integer expression of a target language: each
    /// atom as `atom` writes it, a product as its factors joined by `*` (each
    /// in parentheses where there is more than one), a sum as its terms joined
    /// by `+`, and the larger of two arms as `max` writes it. `None` where
    /// `atom` writes no atom the term reads, or the term counts the pairs of
    /// one or reads a kernel, which no statement's own ticks do: a generated
    /// count of the ticks a statement spends (docs/adr/0169, D2 item 5) is
    /// written so.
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
                        _ => return None,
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
    /// `product`, `pairs`, `min`, `cbor_argument`, `ceil_div`, `const`, `limit`
    /// and `size` nodes, which a consumer evaluates at its own values without
    /// reading an expression language.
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

/// The polynomial of the natural `value`: no monomial for 0.
fn constant_poly(value: u128) -> Poly {
    let mut poly = Poly::new();
    if value > 0 {
        poly.insert(Monomial::new(), value);
    }
    poly
}

/// The polynomial of the one factor `factor`.
fn factor_poly(factor: Factor) -> Poly {
    let mut monomial = Monomial::new();
    monomial.insert(factor, 1);
    let mut poly = Poly::new();
    poly.insert(monomial, 1);
    poly
}

/// The number `poly` is, where it reads no atom.
fn constant_of(poly: &Poly) -> Option<u128> {
    match poly.len() {
        0 => Some(0),
        1 => poly.get(&Monomial::new()).copied(),
        _ => None,
    }
}

/// The value of `poly` where `env` gives each atom its value, `None` where an
/// atom it reads has none.
fn poly_value(poly: &Poly, env: &dyn Fn(&Atom) -> Option<u128>) -> Option<u128> {
    let mut sum = 0u128;
    for (monomial, coefficient) in poly {
        let mut product = *coefficient;
        for (factor, power) in monomial {
            let base = factor.value(env)?;
            for _ in 0..*power {
                product = product.saturating_mul(base);
            }
        }
        sum = sum.saturating_add(product);
    }
    Some(sum)
}

/// The largest total power of a monomial of `poly`.
fn poly_degree(poly: &Poly) -> u32 {
    poly.keys().map(monomial_degree).max().unwrap_or(0)
}

/// Push each atom `poly` reads onto `out`.
fn poly_atoms<'t>(poly: &'t Poly, out: &mut Vec<&'t Atom>) {
    for monomial in poly.keys() {
        for factor in monomial.keys() {
            factor.collect_atoms(out);
        }
    }
}

/// `poly` with each atom `with` answers replaced by its answer
/// ([`Term::substitute`]).
fn poly_substitute(poly: &Poly, with: &dyn Fn(&Atom) -> Option<Term>) -> Term {
    let mut value = Term::zero();
    for (monomial, coefficient) in poly {
        let mut product = Term::constant(*coefficient);
        for (factor, power) in monomial {
            let base = factor.substitute(with);
            for _ in 0..*power {
                product = product.times(&base);
            }
        }
        value = value.plus(&product);
    }
    value
}

/// `poly` as a bound expression at least it ([`Term::arms_over`]).
fn poly_bound(poly: &Poly, atom: &dyn Fn(&Atom) -> Option<BoundExpr>) -> Option<BoundExpr> {
    let mut sum = BoundExpr::natural(0);
    for (monomial, coefficient) in poly {
        let mut product = BoundExpr::natural(u64::try_from(*coefficient).ok()?);
        for (factor, power) in monomial {
            let factor = factor.bound_over(atom)?;
            for _ in 0..*power {
                product = product.times(&factor)?;
            }
        }
        sum = sum.plus(&product)?;
    }
    Some(sum)
}

/// `ceil(poly / by)` for `by` at least 2: `poly = by*q + r` with each
/// coefficient of `r` below `by`, so `q + ceil(r / by)`, exact since `by*q` is a
/// multiple of `by` at every value; `ceil(r / by)` a number where `r` is one,
/// else its kernel.
fn ceil_poly(poly: &Poly, by: u128) -> Poly {
    let mut quotient = Poly::new();
    let mut rest = Poly::new();
    for (monomial, coefficient) in poly {
        add_into(&mut quotient, monomial.clone(), coefficient / by);
        add_into(&mut rest, monomial.clone(), coefficient % by);
    }
    let rest = match constant_of(&rest) {
        Some(value) => constant_poly(value.div_ceil(by)),
        None => factor_poly(Factor::CeilDiv(rest, by)),
    };
    for (monomial, coefficient) in rest {
        add_into(&mut quotient, monomial, coefficient);
    }
    quotient
}

/// The least of `polys` as one polynomial. The parts of a kernel of a least
/// among them are parts of this one; a part at least another coefficient by
/// coefficient, and so at every value, is dropped, which keeps the smaller of
/// two numbers and drops a part equal to one kept. One part left is the least;
/// more are the kernel of their least.
fn least(polys: impl IntoIterator<Item = Poly>) -> Poly {
    let mut kept: Vec<Poly> = Vec::new();
    for poly in polys {
        let parts: Vec<Poly> = match least_parts(&poly) {
            Some(parts) => parts.iter().cloned().collect(),
            None => vec![poly],
        };
        for part in parts {
            if kept.iter().any(|held| dominates(&part, held)) {
                continue;
            }
            kept.retain(|held| !dominates(held, &part));
            kept.push(part);
        }
    }
    if kept.len() == 1 {
        kept.remove(0)
    } else {
        factor_poly(Factor::Least(kept.into_iter().collect()))
    }
}

/// The parts of `poly` where it is the kernel of a least alone, once.
fn least_parts(poly: &Poly) -> Option<&BTreeSet<Poly>> {
    let mut monomials = poly.iter();
    let (Some((monomial, 1)), None) = (monomials.next(), monomials.next()) else {
        return None;
    };
    let mut factors = monomial.iter();
    match (factors.next(), factors.next()) {
        (Some((Factor::Least(parts), 1)), None) => Some(parts),
        _ => None,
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
                let tree = factor.tree();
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
                Atom::BuildLimit { .. } => None,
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

    /// A limit the build that compiles the tree fixes has no number at
    /// generation, is written as its own node, and a sum of such limits is
    /// read back as its constant and each limit's coefficient. Turns red if
    /// the limit is given a number, or a term that is not such a sum (a
    /// product, a largest of two, a kernel) is read as one.
    #[test]
    fn a_build_limit_has_no_number_and_a_sum_of_them_is_linear() {
        let late = Term::atom(Atom::BuildLimit {
            name: "schema_max".to_string(),
        });
        let frame = Term::constant(14).plus(&late);
        assert_eq!(frame.at_build(), None);
        assert_eq!(frame.to_string(), "schema_max + 14");
        assert_eq!(
            frame.tree(),
            serde_json::json!({ "sum": [{ "build_limit": "schema_max" }, { "const": 14 }] })
        );
        let limit = Atom::BuildLimit {
            name: "schema_max".to_string(),
        };
        assert_eq!(frame.linear(), Some((14, vec![(&limit, 1)])));
        assert_eq!(frame.plus(&late).linear(), Some((14, vec![(&limit, 2)])));
        assert_eq!(late.linear(), Some((0, vec![(&limit, 1)])));
        assert_eq!(Term::constant(7).linear(), Some((7, Vec::new())));
        assert_eq!(late.times(&late).linear(), None);
        assert_eq!(frame.max(&Term::constant(100)).linear(), None);
        assert_eq!(Term::constant(300).min(&late).linear(), None);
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

    /// A limit whose value each test gives ([`at`]).
    fn limit(name: &str) -> Term {
        Term::atom(Atom::Limit {
            name: name.to_string(),
            value: 0,
        })
    }

    /// The value of `term` where each limit `values` names has the value it
    /// gives.
    fn at(term: &Term, values: &[(&str, u128)]) -> u128 {
        term.value(&|atom| match atom {
            Atom::Limit { name, .. } => values
                .iter()
                .find(|(given, _)| *given == name.as_str())
                .map(|(_, value)| *value),
            _ => None,
        })
        .expect("every limit the term reads has a value")
    }

    /// Every argument from 0 to 40, and those about each step of a CBOR head,
    /// about 2^64 - 1 and past it, ascending.
    fn grid() -> Vec<u128> {
        let steps: [u128; 18] = [
            22,
            23,
            24,
            25,
            255,
            256,
            257,
            65_535,
            65_536,
            65_537,
            (1 << 32) - 1,
            1 << 32,
            (1 << 32) + 1,
            u128::from(u64::MAX) - 1,
            u128::from(u64::MAX),
            u128::from(u64::MAX) + 1,
            u128::MAX / 2,
            u128::MAX,
        ];
        let mut grid: Vec<u128> = (0..=40).chain(steps).collect();
        grid.sort_unstable();
        grid.dedup();
        grid
    }

    /// `f` never falls where its argument rises, over `arguments` in
    /// ascending order. Two neighbours at a time suffice, since `<=` is
    /// transitive.
    fn assert_rises(what: &str, f: &dyn Fn(u128) -> u128, arguments: &[u128]) {
        for pair in arguments.windows(2) {
            let (low, high) = (f(pair[0]), f(pair[1]));
            assert!(
                low <= high,
                "{what} falls from {low} at {} to {high} at {}",
                pair[0],
                pair[1]
            );
        }
    }

    /// Turns red if an operation of two parts, `min` among them, falls where
    /// one part rises with the other held, at any point of the grid.
    #[test]
    fn every_operation_of_two_parts_rises_with_each_part() {
        type Operation = fn(&Term, &Term) -> Term;
        let operations: [(&str, Operation); 4] = [
            ("plus", Term::plus),
            ("times", Term::times),
            ("max", Term::max),
            ("min", Term::min),
        ];
        let grid = grid();
        for (name, operation) in operations {
            let term = operation(&limit("a"), &limit("b"));
            for &held in &grid {
                assert_rises(
                    &format!("{name} of a and b = {held}"),
                    &|a| at(&term, &[("a", a), ("b", held)]),
                    &grid,
                );
                assert_rises(
                    &format!("{name} of a = {held} and b"),
                    &|b| at(&term, &[("a", held), ("b", b)]),
                    &grid,
                );
            }
        }
    }

    /// A CBOR head is its initial byte and the bytes of its argument, which
    /// rise with the argument over every argument to 70000 and each step, and
    /// are the lengths RFC 8949 gives. Turns red if a step is misplaced or a
    /// head is counted without its initial byte.
    #[test]
    fn a_cbor_head_rises_with_its_argument_and_is_its_rfc_length() {
        let head = limit("n").cbor_head();
        let mut arguments: Vec<u128> = (0..=70_000).chain(grid()).collect();
        arguments.sort_unstable();
        arguments.dedup();
        assert_rises("cbor_head", &|n| at(&head, &[("n", n)]), &arguments);
        for (n, length) in [
            (0, 1),
            (23, 1),
            (24, 2),
            (255, 2),
            (256, 3),
            (65_535, 3),
            (65_536, 5),
            ((1u128 << 32) - 1, 5),
            (1u128 << 32, 9),
            (u128::from(u64::MAX), 9),
        ] {
            assert_eq!(at(&head, &[("n", n)]), length, "the head of {n}");
        }
        assert_eq!(head.to_string(), "1 + cbor_arg(n)");
        assert_eq!(head.degree(), 0);
        assert_eq!(Term::constant(300).cbor_head(), Term::constant(3));
    }

    /// A quotient rounded up rises with what it divides, for every divisor
    /// from 1 to 80, and is the least `q` with `q * by` at least it; its
    /// argument's whole multiples of the divisor come out of the kernel.
    /// Turns red if the quotient rounds down, or the multiples taken out are
    /// counted twice or lost.
    #[test]
    fn a_quotient_rounded_up_rises_and_takes_out_its_whole_multiples() {
        let grid = grid();
        for by in 1..=80u128 {
            let term = limit("x").ceil_div(NonZeroU128::new(by).expect("at least 1"));
            assert_rises(
                &format!("ceil(x / {by})"),
                &|x| at(&term, &[("x", x)]),
                &grid,
            );
            for x in 0..=200u128 {
                assert_eq!(at(&term, &[("x", x)]), x.div_ceil(by), "ceil({x} / {by})");
            }
        }
        let seventy = NonZeroU128::new(70).expect("70");
        // (140x + 75) / 70 rounded up is 2x + 2: no kernel is left.
        let whole = limit("x")
            .times(&Term::constant(140))
            .plus(&Term::constant(75))
            .ceil_div(seventy);
        assert_eq!(
            whole,
            limit("x")
                .times(&Term::constant(2))
                .plus(&Term::constant(2))
        );
        // (x + 71) / 70 rounded up is 1 + ceil((x + 1) / 70), at every x.
        let line = limit("x").plus(&Term::constant(71)).ceil_div(seventy);
        assert_eq!(line.to_string(), "ceil((x + 1) / 70) + 1");
        assert_eq!(line.degree(), 1);
        for x in 0..=300u128 {
            assert_eq!(at(&line, &[("x", x)]), (x + 71).div_ceil(70), "at {x}");
        }
        assert_eq!(Term::constant(141).ceil_div(seventy), Term::constant(3));
    }

    /// The least of terms keeps no part another is at most, takes in the parts
    /// of a least among them, and is the largest of the leasts of the arms.
    /// Turns red if a dominated part is kept or the smaller one dropped.
    #[test]
    fn the_least_drops_a_part_at_least_another_and_takes_in_a_least() {
        let x = limit("x");
        let capped = x.min(&Term::constant(255));
        assert_eq!(capped.to_string(), "min(255, x)");
        for (value, least) in [(0, 0), (32, 32), (255, 255), (300, 255)] {
            assert_eq!(at(&capped, &[("x", value)]), least, "at {value}");
        }
        assert_eq!(x.min(&x.plus(&Term::constant(1))), x);
        assert_eq!(Term::constant(9).min(&Term::constant(4)), Term::constant(4));
        assert_eq!(x.min(&Term::zero()), Term::zero());
        let three = capped.min(&limit("y"));
        assert_eq!(three.to_string(), "min(255, x, y)");
        assert_eq!(at(&three, &[("x", 300), ("y", 7)]), 7);
        let spread = x.max(&limit("y")).min(&Term::constant(10));
        assert_eq!(spread.to_string(), "max(min(10, x), min(10, y))");
        assert_eq!(at(&spread, &[("x", 3), ("y", 20)]), 10);
        assert_eq!(at(&spread, &[("x", 3), ("y", 4)]), 4);
    }

    /// A kernel read at a caller's argument applies its function again, and
    /// folds to a number where the argument is one. Turns red if a kernel's
    /// argument is left unread by `Term::substitute`.
    #[test]
    fn a_kernel_is_read_at_its_callers_argument() {
        let seventy = NonZeroU128::new(70).expect("70");
        let p = size("p", 64);
        let callee = p
            .plus(&Term::constant(1))
            .ceil_div(seventy)
            .plus(&p.cbor_head())
            .plus(&p.min(&Term::constant(100)));
        let doubled = callee.substitute(&|atom| match atom {
            Atom::Size { of, .. } if of == "p" => Some(size("q", 35).times(&Term::constant(2))),
            _ => None,
        });
        // At |q| = 35: ceil(71 / 70) + head(70) + min(70, 100) = 2 + 2 + 70.
        assert_eq!(doubled.at_build(), Some(74));
        // At 300: ceil(301 / 70) + head(300) + min(300, 100) = 5 + 3 + 100.
        assert_eq!(
            callee.substitute(&|_| Some(Term::constant(300))),
            Term::constant(108)
        );
    }

    /// Each kernel has a node of the wire form, and is read by a bound
    /// expression as one at least it: the least as its first part, a head's
    /// argument as 8 bytes, a quotient as what it divides.
    #[test]
    fn a_kernel_is_written_as_its_node_and_bounded_by_an_expression() {
        let x = Term::atom(Atom::Limit {
            name: "x".to_string(),
            value: 4,
        });
        let seventy = NonZeroU128::new(70).expect("70");
        assert_eq!(
            x.min(&Term::constant(255)).tree(),
            serde_json::json!({ "min": [{ "const": 255 }, { "limit": "x", "value": 4 }] })
        );
        assert_eq!(
            x.cbor_head().tree(),
            serde_json::json!({
                "sum": [{ "const": 1 }, { "cbor_argument": { "limit": "x", "value": 4 } }]
            })
        );
        let line = x.plus(&Term::constant(1)).ceil_div(seventy);
        assert_eq!(
            line.tree(),
            serde_json::json!({
                "ceil_div": {
                    "term": { "sum": [{ "limit": "x", "value": 4 }, { "const": 1 }] },
                    "by": 70
                }
            })
        );
        let n = |_: &Atom| Some(BoundExpr::parameter("N"));
        assert_eq!(
            x.min(&Term::constant(255))
                .plus(&x.cbor_head())
                .arms_over(&n),
            Some(vec![BoundExpr::natural(264)])
        );
        assert_eq!(
            line.arms_over(&n),
            BoundExpr::parameter("N")
                .plus(&BoundExpr::natural(1))
                .map(|arm| vec![arm])
        );
        assert_eq!(
            x.cbor_head()
                .render(&|_| Some("x".to_string()), &|a, _| a.to_string()),
            None,
            "no statement's own ticks read a kernel, so none is written"
        );
    }
}
