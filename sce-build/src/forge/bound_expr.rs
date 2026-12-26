// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A bound written as an expression of a generic document's bound parameters
//! (docs/adr/0192, D1), and what the build decides of two of them (D2).
//!
//! ```text
//! bound-expr = term { "+" term }
//! term       = factor { ( "*" | "/" ) factor }
//! factor     = natural | "$" name | "(" bound-expr ")"
//! ```
//!
//! `/` is division rounded down, and its right operand is a positive natural
//! written in digits, never a parameter or an expression of one. There is no
//! subtraction and no limit name: every expression is non-decreasing in each
//! parameter, and a limit is one number per build (docs/adr/0050), passed as
//! the argument of a bound parameter where a document needs it.
//!
//! An expression is held in its normal form ([`BoundExpr`]): a sum of products
//! of a natural and of atoms, each atom a parameter or a division of a
//! normalised numerator by its divisor, the products sorted and each held once
//! with its coefficient. Two expressions of one normal form are one function of
//! their parameters, so the form is what an expression is compared by, printed
//! by and named by in an instance's identity. The form is incomplete: two
//! expressions of one function may have two forms (`(2 * $N) / 2` and `$N`),
//! which the check of a generic refuses as not comparable rather than decides
//! (D2). An instance computes an expression's value in 64-bit unsigned
//! arithmetic (D4).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::nesting::{Depth, TooDeep};

/// One factor of a product of a [`BoundExpr`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundAtom {
    /// `$name`, a bound parameter of the document.
    Param(String),
    /// `numerator / divisor`, rounded down: the numerator in its normal
    /// form, naming at least one parameter, and the divisor at least 2.
    Quotient(Box<BoundExpr>, u64),
}

/// A product of atoms, sorted, an atom held as often as it is a factor.
type Product = Vec<BoundAtom>;

/// A bound expression in its normal form (docs/adr/0192, D2): each product of
/// atoms with its coefficient, at least 1, and the natural added to them.
/// Built only by [`BoundExpr::read`] and the arithmetic below, which keep the
/// form, so two values are equal exactly where their normal forms are.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoundExpr {
    terms: BTreeMap<Product, u64>,
    constant: u64,
}

/// Why a text is no bound expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprRefusal {
    /// The text is not of the grammar, a `$` is followed by no parameter's
    /// spelling, or a number in it, or one it folds, is past 2^64 - 1.
    Malformed,
    /// The right operand of a `/` is no positive natural written in digits:
    /// `written` is that operand as written.
    Divisor { written: String },
    /// Parentheses inside one another, or a quotient divided over and over,
    /// deeper than an expression is read.
    TooDeep,
}

impl From<TooDeep> for ExprRefusal {
    fn from(_: TooDeep) -> Self {
        Self::TooDeep
    }
}

impl BoundExpr {
    /// The natural `value`.
    pub fn natural(value: u64) -> Self {
        Self {
            terms: BTreeMap::new(),
            constant: value,
        }
    }

    /// The bound parameter `name`.
    pub fn parameter(name: &str) -> Self {
        Self::atom(BoundAtom::Param(name.to_string()))
    }

    fn atom(atom: BoundAtom) -> Self {
        Self {
            terms: BTreeMap::from([(vec![atom], 1)]),
            constant: 0,
        }
    }

    /// Read `text`, the expression inside a bound's brackets, into its normal
    /// form.
    pub fn read(text: &str) -> Result<Self, ExprRefusal> {
        let mut reader = Reader {
            text,
            pos: 0,
            depth: Depth::default(),
        };
        let expr = reader.sum()?;
        reader.skip_ws();
        if reader.pos < text.len() {
            return Err(ExprRefusal::Malformed);
        }
        Ok(expr)
    }

    /// The sum of the two, or `None` where a coefficient passes 2^64 - 1.
    pub fn plus(&self, other: &Self) -> Option<Self> {
        let mut sum = self.clone();
        sum.constant = sum.constant.checked_add(other.constant)?;
        for (product, coefficient) in &other.terms {
            sum.add_term(product.clone(), *coefficient)?;
        }
        Some(sum)
    }

    /// The product of the two, each sum multiplied out, or `None` where a
    /// coefficient passes 2^64 - 1.
    pub fn times(&self, other: &Self) -> Option<Self> {
        let mut product = Self::natural(self.constant.checked_mul(other.constant)?);
        let left = self.weighted();
        let right = other.weighted();
        for (a, x) in &left {
            for (b, y) in &right {
                if a.is_empty() && b.is_empty() {
                    continue;
                }
                let mut atoms: Product = a.iter().chain(b.iter()).cloned().collect();
                atoms.sort();
                product.add_term(atoms, x.checked_mul(*y)?)?;
            }
        }
        Some(product)
    }

    /// The expression divided by `divisor`, at least 1, rounded down: itself
    /// for 1, the number for an expression that names no parameter, and
    /// otherwise the atom of the division.
    pub fn divided(self, divisor: u64) -> Self {
        if divisor == 1 {
            return self;
        }
        if self.terms.is_empty() {
            return Self::natural(self.constant / divisor);
        }
        Self::atom(BoundAtom::Quotient(Box::new(self), divisor))
    }

    /// Each product with its coefficient, the constant among them as the
    /// empty product where it is not 0.
    fn weighted(&self) -> Vec<(Product, u64)> {
        let mut out: Vec<(Product, u64)> = self
            .terms
            .iter()
            .map(|(product, coefficient)| (product.clone(), *coefficient))
            .collect();
        if self.constant > 0 {
            out.push((Vec::new(), self.constant));
        }
        out
    }

    fn add_term(&mut self, product: Product, coefficient: u64) -> Option<()> {
        if coefficient == 0 {
            return Some(());
        }
        let held = self.terms.entry(product).or_insert(0);
        *held = held.checked_add(coefficient)?;
        Some(())
    }

    /// The bound parameters the expression names, each once, in the order of
    /// their names.
    pub fn parameters(&self) -> Vec<&str> {
        let mut out: BTreeSet<&str> = BTreeSet::new();
        self.gather(&mut out);
        out.into_iter().collect()
    }

    fn gather<'e>(&'e self, out: &mut BTreeSet<&'e str>) {
        for atom in self.terms.keys().flatten() {
            match atom {
                BoundAtom::Param(name) => {
                    out.insert(name.as_str());
                }
                BoundAtom::Quotient(numerator, _) => numerator.gather(out),
            }
        }
    }

    /// The parameter the expression is, where it is one alone (`$N`).
    pub fn lone_parameter(&self) -> Option<&str> {
        if self.constant != 0 || self.terms.len() != 1 {
            return None;
        }
        let (product, coefficient) = self.terms.iter().next()?;
        match (product.as_slice(), coefficient) {
            ([BoundAtom::Param(name)], 1) => Some(name.as_str()),
            _ => None,
        }
    }

    /// The number the expression is where it names no parameter.
    pub fn constant_value(&self) -> Option<u64> {
        self.terms.is_empty().then_some(self.constant)
    }

    /// The natural added to the products.
    pub fn constant(&self) -> u64 {
        self.constant
    }

    /// Whether the expression is at most `other` coefficient by coefficient:
    /// each of its products of a coefficient at most the one `other` holds
    /// the product with, and its constant at most `other`'s. Every atom is
    /// a natural, so it is then at most `other` at every value of the
    /// parameters (docs/adr/0169, D2 item 5: a generic compared once).
    pub fn at_most(&self, other: &Self) -> bool {
        self.constant <= other.constant
            && self.terms.iter().all(|(product, coefficient)| {
                other
                    .terms
                    .get(product)
                    .is_some_and(|held| held >= coefficient)
            })
    }

    /// Whether the two hold the same products, each of the same coefficient:
    /// they differ by their constants alone.
    pub fn same_products(&self, other: &Self) -> bool {
        self.terms == other.terms
    }

    /// The least value the expression takes where each parameter is at least
    /// what `min` gives it: its value there, since it is non-decreasing in
    /// each parameter, held at 2^64 - 1 where it passes it.
    pub fn least(&self, min: &dyn Fn(&str) -> u64) -> u64 {
        let mut sum = self.constant;
        for (product, coefficient) in &self.terms {
            let mut term = *coefficient;
            for atom in product {
                let factor = match atom {
                    BoundAtom::Param(name) => min(name),
                    BoundAtom::Quotient(numerator, divisor) => numerator.least(min) / divisor,
                };
                term = term.saturating_mul(factor);
            }
            sum = sum.saturating_add(term);
        }
        sum
    }

    /// The expression with each parameter `at` gives an expression written as
    /// it, every other kept, in its normal form; `None` where a coefficient
    /// passes 2^64 - 1.
    pub fn substituted(&self, at: &dyn Fn(&str) -> Option<BoundExpr>) -> Option<Self> {
        let mut sum = Self::natural(self.constant);
        for (product, coefficient) in &self.terms {
            let mut term = Self::natural(*coefficient);
            for atom in product {
                let factor = match atom {
                    BoundAtom::Param(name) => at(name).unwrap_or_else(|| Self::parameter(name)),
                    BoundAtom::Quotient(numerator, divisor) => {
                        numerator.substituted(at)?.divided(*divisor)
                    }
                };
                term = term.times(&factor)?;
            }
            sum = sum.plus(&term)?;
        }
        Some(sum)
    }
}

/// The normal form as the grammar spells it, read back as the same form: the
/// products in their order, each a coefficient other than 1 and its atoms
/// joined by ` * `, then the constant; a division in parentheses beside any
/// other factor, its numerator in parentheses unless it is one parameter.
impl fmt::Display for BoundExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        for (product, coefficient) in &self.terms {
            let alone = *coefficient == 1 && product.len() == 1;
            let mut factors: Vec<String> = Vec::new();
            if *coefficient != 1 {
                factors.push(coefficient.to_string());
            }
            for atom in product {
                factors.push(match atom {
                    BoundAtom::Param(name) => format!("${name}"),
                    BoundAtom::Quotient(numerator, divisor) => {
                        let numerator = match numerator.lone_parameter() {
                            Some(name) => format!("${name}"),
                            None => format!("({numerator})"),
                        };
                        if alone {
                            format!("{numerator} / {divisor}")
                        } else {
                            format!("({numerator} / {divisor})")
                        }
                    }
                });
            }
            parts.push(factors.join(" * "));
        }
        if self.constant != 0 || parts.is_empty() {
            parts.push(self.constant.to_string());
        }
        write!(f, "{}", parts.join(" + "))
    }
}

/// A reader over the text of one expression ([`BoundExpr::read`]).
struct Reader<'t> {
    text: &'t str,
    pos: usize,
    /// How deep what it reads nests: a sum and a product are flat in the normal
    /// form, and a quotient holds what it divides.
    depth: Depth,
}

impl<'t> Reader<'t> {
    fn skip_ws(&mut self) {
        let rest = &self.text[self.pos..];
        self.pos += rest.len() - rest.trim_start().len();
    }

    /// Consume `c` after any whitespace, or say it is not there.
    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.text[self.pos..].starts_with(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    /// The run of characters `keep` takes, from here.
    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> &'t str {
        let text = self.text;
        let rest = &text[self.pos..];
        let len = rest.find(|c: char| !keep(c)).unwrap_or(rest.len());
        self.pos += len;
        &rest[..len]
    }

    fn sum(&mut self) -> Result<BoundExpr, ExprRefusal> {
        let mark = self.depth.mark();
        let mut sum = self.term()?;
        while self.eat('+') {
            let term = self.term()?;
            sum = sum.plus(&term).ok_or(ExprRefusal::Malformed)?;
        }
        self.depth.join(mark);
        Ok(sum)
    }

    fn term(&mut self) -> Result<BoundExpr, ExprRefusal> {
        let mark = self.depth.mark();
        let mut product = self.factor()?;
        loop {
            if self.eat('*') {
                let factor = self.factor()?;
                product = product.times(&factor).ok_or(ExprRefusal::Malformed)?;
            } else if self.eat('/') {
                let divisor = self.divisor()?;
                self.depth.close(mark)?;
                product = product.divided(divisor);
            } else {
                self.depth.join(mark);
                return Ok(product);
            }
        }
    }

    /// The right operand of a `/`: a positive natural written in digits.
    fn divisor(&mut self) -> Result<u64, ExprRefusal> {
        self.skip_ws();
        let start = self.pos;
        let digits = self.take_while(|c| c.is_ascii_digit());
        if !digits.is_empty() {
            let value = digits.parse::<u64>().map_err(|_| ExprRefusal::Malformed)?;
            if value > 0 {
                return Ok(value);
            }
            return Err(ExprRefusal::Divisor {
                written: digits.to_string(),
            });
        }
        // Read as a factor, so the refusal names the operand as written.
        self.factor()?;
        Err(ExprRefusal::Divisor {
            written: self.text[start..self.pos].trim().to_string(),
        })
    }

    fn factor(&mut self) -> Result<BoundExpr, ExprRefusal> {
        if self.eat('(') {
            self.depth.enter()?;
            let inner = self.sum()?;
            self.depth.leave();
            if !self.eat(')') {
                return Err(ExprRefusal::Malformed);
            }
            return Ok(inner);
        }
        // What follows holds nothing, and is counted with no height.
        self.depth.close(self.depth.mark())?;
        if self.eat('$') {
            let name = self.take_while(|c| c.is_ascii_alphanumeric() || c == '_');
            if !crate::forge::value_type::is_parameter_name(name) {
                return Err(ExprRefusal::Malformed);
            }
            return Ok(BoundExpr::parameter(name));
        }
        let digits = self.take_while(|c| c.is_ascii_digit());
        if digits.is_empty() {
            return Err(ExprRefusal::Malformed);
        }
        digits
            .parse::<u64>()
            .map(BoundExpr::natural)
            .map_err(|_| ExprRefusal::Malformed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> BoundExpr {
        BoundExpr::read(text).unwrap_or_else(|why| panic!("{text}: {why:?}"))
    }

    #[test]
    fn an_expression_is_printed_in_its_normal_form_and_read_back_as_it() {
        for (written, normal) in [
            ("$N", "$N"),
            ("(4 * $N + 2) / 3", "(4 * $N + 2) / 3"),
            ("2*$N", "2 * $N"),
            ("$N * 2", "2 * $N"),
            ("$N + $N", "2 * $N"),
            ("($N + 1) * 2", "2 * $N + 2"),
            ("$N / 3 * $M", "$M * ($N / 3)"),
            ("2 * ($N / 3)", "2 * ($N / 3)"),
            ("$N / 1", "$N"),
            ("(4 + 8) / 3 + $N", "$N + 4"),
            ("$M * $N + $N * $M", "2 * $M * $N"),
        ] {
            let expr = read(written);
            assert_eq!(expr.to_string(), normal, "{written}");
            assert_eq!(read(normal), expr, "{normal} reads back as {written}");
        }
    }

    #[test]
    fn a_divisor_is_a_positive_natural_written_in_digits() {
        assert_eq!(
            BoundExpr::read("$N / $M"),
            Err(ExprRefusal::Divisor {
                written: "$M".to_string()
            })
        );
        assert_eq!(
            BoundExpr::read("$N / 0"),
            Err(ExprRefusal::Divisor {
                written: "0".to_string()
            })
        );
        assert_eq!(
            BoundExpr::read("$N / (2 + 1)"),
            Err(ExprRefusal::Divisor {
                written: "(2 + 1)".to_string()
            })
        );
        for malformed in [
            "",
            "$",
            "$9",
            "$N - 1",
            "$N +",
            "($N",
            "18446744073709551616 + $N",
        ] {
            assert_eq!(
                BoundExpr::read(malformed),
                Err(ExprRefusal::Malformed),
                "{malformed}"
            );
        }
    }

    #[test]
    fn the_value_and_the_least_value_of_an_expression() {
        // The value at an instance's arguments is the expression with each
        // parameter substituted by a number, which folds to one (D4).
        let base64 = read("(4 * $N + 2) / 3");
        let value = |expr: &BoundExpr, n: u64| {
            expr.substituted(&|name| (name == "N").then(|| BoundExpr::natural(n)))
                .and_then(|at| at.constant_value())
        };
        assert_eq!(value(&base64, 32), Some(43));
        assert_eq!(value(&base64, 256), Some(342));
        assert_eq!(value(&read("$N * $N"), 1 << 32), None);
        assert_eq!(value(&read("$N + $M"), 1), None);
        assert_eq!(base64.least(&|_| 1), 2);
        assert_eq!(read("$N * $N").least(&|_| u64::MAX), u64::MAX);
    }

    #[test]
    fn a_parameter_is_substituted_by_an_expression_in_normal_form() {
        let expr = read("2 * $M + 1");
        let at = |name: &str| (name == "M").then(|| read("$N + 3"));
        assert_eq!(expr.substituted(&at), Some(read("2 * $N + 7")));
        assert_eq!(expr.parameters(), vec!["M"]);
        assert_eq!(read("$N").lone_parameter(), Some("N"));
        assert_eq!(read("$N + 0").lone_parameter(), Some("N"));
        assert_eq!(read("$N + 1").lone_parameter(), None);
        assert_eq!(read("4 * 8").constant_value(), Some(32));
        assert_eq!(read("0 * $N").constant_value(), Some(0));
    }
}
