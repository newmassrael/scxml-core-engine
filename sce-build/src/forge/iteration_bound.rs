// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The most passes a `<sce:while>` takes, its `max-iter` (docs/adr/0169, D2
//! item 3, as amended 2026-12-09 and 2026-12-22): a number, a term of named
//! limits and numbers (docs/adr/0118, D2) read at the build's limits
//! (`merge_values=512 + 1`), or in a generic an expression of its bound
//! parameters as a type's bracket writes one (`($N + 4) / 5`, docs/adr/0192,
//! D1), which each instance writes as its number (D4).
//!
//! A term is written as every term of named limits is
//! (`crate::forge::limit_term`), and its limits are its variables: the cost
//! of the loop (docs/adr/0169, D2 item 5) is a term of them, and a build that
//! moves one moves the bound with every other bound that names it. A term of
//! numbers alone is written as its number, as a budget's is.

use std::fmt;

use serde::Serialize;

use crate::forge::bound_expr::BoundExpr;
use crate::forge::limit_term::{self, Refusal};
use crate::forge::term::{Atom, Term};
use crate::forge::value_type::Bound;

/// The most passes a loop takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IterationBound {
    /// A number, or a term of named limits and numbers: `max` is its value
    /// at this build's limits.
    Limits {
        /// The term, each limit a variable at its number at this build.
        term: Term,
        /// Its value at this build.
        max: u32,
    },
    /// An expression of a generic's bound parameters, which has no number
    /// until an instance gives each parameter its own.
    Parameters(BoundExpr),
}

/// Why a text is no `max-iter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IterationRefusal {
    /// A number past 32 bits.
    Wide(String),
    /// No term of named limits ([`Refusal`] names why).
    Term(Refusal),
    /// A term that names no limit: it is written as its number.
    Numbers(u128),
    /// A term whose value at this build's limits does not fit 32 bits.
    WideAtBuild(u128),
    /// A text with `$` that is no expression of bound parameters alone: a
    /// lower count, a limit among them, or no expression.
    Parameters,
}

impl IterationRefusal {
    /// The rule a `max-iter` is held to, named in each refusal of one.
    pub const RULE: &'static str = "a non-negative integer that fits in 32 bits, a term of \
        named limits and numbers joined by `+`, `*` and `max` whose value at the build's \
        limits is one (`merge_values=512 + 1`), or an expression of the document's bound \
        parameters as a type's bracket writes one (`$N`, `($N + 4) / 5`)";
}

impl fmt::Display for IterationRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wide(written) => write!(f, "{written} does not fit 32 bits"),
            Self::Term(refusal) => write!(f, "{refusal}"),
            Self::Numbers(value) => write!(
                f,
                "a term that names no limit is written as its number, {value}"
            ),
            Self::WideAtBuild(value) => write!(
                f,
                "its value at this build's limits, {value}, does not fit 32 bits"
            ),
            Self::Parameters => f.write_str(
                "a bound parameter stands in an expression of bound parameters alone, with no \
                 lower count and no limit (docs/adr/0192, D1)",
            ),
        }
    }
}

impl IterationBound {
    /// The number `max`.
    pub fn of(max: u32) -> Self {
        Self::Limits {
            term: Term::constant(u128::from(max)),
            max,
        }
    }

    /// `text`, a `max-iter` as written, read at this build's limits.
    pub fn read(text: &str) -> Result<Self, IterationRefusal> {
        let written = text.trim();
        if !written.is_empty() && written.bytes().all(|b| b.is_ascii_digit()) {
            return written
                .parse::<u32>()
                .map(Self::of)
                .map_err(|_| IterationRefusal::Wide(written.to_string()));
        }
        if written.contains('$') {
            return match Bound::read(written) {
                Ok(Bound {
                    expr: Some(expr),
                    limit: None,
                    min: 0,
                    ..
                }) => Ok(Self::Parameters(expr)),
                _ => Err(IterationRefusal::Parameters),
            };
        }
        let read = limit_term::read(written, false).map_err(IterationRefusal::Term)?;
        let term = read
            .written
            .term()
            .ok_or(IterationRefusal::Term(Refusal::Parameter))?;
        // Every variable of the term is a limit, which has its number.
        let value = term.at_build().unwrap_or(u128::MAX);
        if read.limits.is_empty() {
            return Err(IterationRefusal::Numbers(value));
        }
        let max = u32::try_from(value).map_err(|_| IterationRefusal::WideAtBuild(value))?;
        Ok(Self::Limits { term, max })
    }

    /// The most passes at this build: of an expression of bound parameters,
    /// the greatest a bound ranges over, 2^32 - 1, as a bound of them holds.
    pub fn max(&self) -> u32 {
        match self {
            Self::Limits { max, .. } => *max,
            Self::Parameters(_) => u32::MAX,
        }
    }

    /// The expression of bound parameters the bound is, where it is one.
    pub fn parameters(&self) -> Option<&BoundExpr> {
        match self {
            Self::Parameters(expr) => Some(expr),
            Self::Limits { .. } => None,
        }
    }

    /// The term of limits and numbers the bound is (docs/adr/0118, D2), where
    /// it is one.
    pub fn term(&self) -> Option<&Term> {
        match self {
            Self::Limits { term, .. } => Some(term),
            Self::Parameters(_) => None,
        }
    }
}

impl fmt::Display for IterationBound {
    /// The bound as a page writes it after `while max`: a number as it is,
    /// a term in brackets, each limit at its number at this build
    /// (`[1 + merge_values=512]`), and an expression of bound parameters in
    /// brackets; read back by [`IterationBound::read`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limits { term, max } if term.atoms().is_empty() => write!(f, "{max}"),
            Self::Limits { term, max } => {
                let written = term.render(
                    &|atom| match atom {
                        Atom::Limit { name, value } => Some(format!("{name}={value}")),
                        Atom::BuildLimit { .. } | Atom::Size { .. } => None,
                    },
                    &|a, b| format!("max({a}, {b})"),
                );
                match written {
                    Some(written) => write!(f, "[{written}]"),
                    // A term of limits holds no other atom and no kernel.
                    None => write!(f, "{max}"),
                }
            }
            Self::Parameters(expr) => write!(f, "[{expr}]"),
        }
    }
}

/// A loop's bound crosses the forge-AST as a bound does: the number the build
/// holds, or the spelling of an expression of bound parameters
/// (docs/adr/0169, the amendment of 2026-12-09, item 1). The limits of a term
/// are the document's, as a named bound's name is.
impl Serialize for IterationBound {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Limits { max, .. } => serializer.serialize_u32(*max),
            Self::Parameters(expr) => serializer.serialize_str(&expr.to_string()),
        }
    }
}

#[cfg(test)]
impl schemars::JsonSchema for IterationBound {
    fn schema_name() -> String {
        "IterationBound".to_string()
    }

    fn is_referenceable() -> bool {
        false
    }

    fn json_schema(gen: &mut schemars::gen::SchemaGenerator) -> schemars::schema::Schema {
        // The shape `Serialize` writes, a bound's.
        <Bound as schemars::JsonSchema>::json_schema(gen)
    }
}

#[cfg(test)]
mod tests {
    use super::{IterationBound, IterationRefusal};
    use crate::forge::limit_term::Refusal;
    use crate::limits::{self, Limits};

    #[test]
    fn a_term_of_limits_is_valued_at_the_build_and_written_back_as_read() {
        let _scope = limits::scope(&Limits::none());
        let bound = IterationBound::read("merge_values=512 + 1").expect("a term of a limit");
        assert_eq!(bound.max(), 513);
        assert_eq!(bound.to_string(), "[1 + merge_values=512]");
        let page = bound.to_string();
        let again = IterationBound::read(page.trim_start_matches('[').trim_end_matches(']'))
            .expect("the page's bound reads back");
        assert_eq!(again, bound);
        assert_eq!(IterationBound::read(" 8 "), Ok(IterationBound::of(8)));
        assert_eq!(IterationBound::of(8).to_string(), "8");
        let named = IterationBound::read("merge_values=512").expect("a named limit");
        assert_eq!(named.to_string(), "[merge_values=512]");
    }

    #[test]
    fn a_term_moves_with_the_number_a_build_gives_its_limit() {
        let moved = Limits::parse(["merge_values=1024"]).expect("a limit");
        let _scope = limits::scope(&moved);
        let bound = IterationBound::read("merge_values=512 * 2 + 1").expect("a term of a limit");
        assert_eq!(bound.max(), 2049);
        assert_eq!(
            bound.term().map(ToString::to_string).as_deref(),
            Some("2*merge_values + 1")
        );
    }

    #[test]
    fn a_text_that_is_no_bound_of_passes_is_refused_by_name() {
        let _scope = limits::scope(&Limits::none());
        let refused = |text: &str| IterationBound::read(text).expect_err(text);
        assert_eq!(
            refused("4294967296"),
            IterationRefusal::Wide("4294967296".to_string())
        );
        assert_eq!(
            refused("merge_values=512 - 1"),
            IterationRefusal::Term(Refusal::Subtraction)
        );
        assert_eq!(refused("4 * 8"), IterationRefusal::Numbers(32));
        assert_eq!(
            refused("merge_values=65536 * merge_values=65536"),
            IterationRefusal::WideAtBuild(1 << 32)
        );
        assert_eq!(refused("2..$N"), IterationRefusal::Parameters);
        assert_eq!(refused("$N + merge_values=4"), IterationRefusal::Parameters);
        assert!(
            refused("merge_values=512 - 1")
                .to_string()
                .contains("no subtraction"),
            "the refusal names what the term does not hold"
        );
    }

    #[test]
    fn a_generic_bound_is_its_expression_until_an_instance_gives_its_number() {
        let bound = IterationBound::read("($N + 4) / 5").expect("an expression of a parameter");
        assert_eq!(bound.max(), u32::MAX);
        assert_eq!(
            bound.parameters().map(ToString::to_string).as_deref(),
            Some("($N + 4) / 5")
        );
        assert_eq!(bound.to_string(), "[($N + 4) / 5]");
    }
}
