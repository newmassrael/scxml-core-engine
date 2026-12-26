// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A term of named limits as a document writes one (docs/adr/0118, D2): the
//! one spelling the ticks of a `<sce:budget>` (docs/adr/0169, D2 item 5) and
//! the `max-iter` of a `<sce:while>` (docs/adr/0169, the amendment of
//! 2026-12-22) are read in.
//!
//! ```text
//! term    = product { "+" product }
//! product = factor { "*" factor }
//! factor  = natural | limit "=" natural | "$" parameter
//!         | "max" "(" term { "," term } ")" | "(" term ")"
//! ```
//!
//! A limit is written as a type's bracket writes a named bound (docs/adr/0050):
//! its name, by which a build gives it a number (`--limit name=N`), and the
//! number a build that gives it none takes, a positive whole number that fits
//! 32 bits. A name is written with one number wherever a term names it, and is
//! a name a build can give: a lower-case letter, then lower-case letters,
//! digits and `_`. A natural fits 64 bits.
//!
//! The operations are those of ADR 0118 D2's algebra a document has a reason to
//! write, `+`, `*` and `max`. The kernels of that algebra (`min`, the
//! argument of a CBOR head, a quotient rounded up and the count of pairs) are
//! what the build derives from a codec's frame and from a loop it counts, and no
//! document writes them; there is no subtraction and no division rounded down,
//! since a term is non-decreasing in each limit, as what it bounds is. Each is
//! refused by name ([`Refusal`]).
//!
//! What a term is read as is its reader's: a budget folds it into a polynomial
//! of a generic's bound parameters, each limit at its number at this build
//! (`crate::forge::budget`), and a loop's bound into a term of ADR 0118 D2
//! whose variables are the limits ([`Written::term`]).

use std::fmt;

use crate::forge::term::{Atom, Term};
use crate::nesting::Depth;

/// A term as it is written, read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// A natural number.
    Natural(u64),
    /// A named limit and the number written for it.
    Limit {
        /// The limit's name.
        name: String,
        /// The number a build that gives the name none takes.
        written: u32,
    },
    /// A bound parameter of a generic (`$N`, docs/adr/0166, D1).
    Parameter(String),
    /// A sum of at least two terms.
    Sum(Vec<Written>),
    /// A product of at least two terms.
    Product(Vec<Written>),
    /// The largest of at least one term.
    Max(Vec<Written>),
}

impl Written {
    /// The term of ADR 0118 D2 the text writes, each limit a variable whose
    /// value is the number this build gives it (`crate::limits::resolve`),
    /// or the one written where the build gives none. `None` where it names
    /// a bound parameter, which is no variable of a build.
    pub fn term(&self) -> Option<Term> {
        let all = |parts: &[Written]| parts.iter().map(Written::term).collect::<Option<Vec<_>>>();
        Some(match self {
            Self::Natural(value) => Term::constant(u128::from(*value)),
            Self::Limit { name, written } => Term::atom(Atom::Limit {
                name: name.clone(),
                value: u64::from(crate::limits::resolve(name, *written)),
            }),
            Self::Parameter(_) => return None,
            Self::Sum(parts) => all(parts)?
                .iter()
                .fold(Term::zero(), |sum, part| sum.plus(part)),
            Self::Product(parts) => all(parts)?
                .iter()
                .fold(Term::constant(1), |product, part| product.times(part)),
            Self::Max(parts) => all(parts)?
                .iter()
                .fold(Term::zero(), |largest, part| largest.max(part)),
        })
    }
}

/// A term read whole, and each limit it names with the number written for it,
/// in the order they are first met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The term as written.
    pub written: Written,
    /// Each limit the term names, once, with its number.
    pub limits: Vec<(String, u32)>,
}

/// Why a text is no term of named limits, named so its refusal says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The text ends where a number, a limit or `(` is due.
    Incomplete,
    /// A `-`: a term has no subtraction.
    Subtraction,
    /// A `/`: a term has no division rounded down.
    Division,
    /// An operation no document writes in a term (`min(`, `ceil(`).
    Operation(String),
    /// A limit's name written without its number.
    NoNumber(String),
    /// A word that is no limit's name.
    NotAName(String),
    /// A limit's number that is no positive whole number of 32 bits.
    BadNumber {
        /// The limit's name.
        name: String,
        /// What follows its `=`.
        written: String,
    },
    /// A limit written with two numbers.
    TwoNumbers {
        /// The limit's name.
        name: String,
        /// The number written first.
        first: u32,
        /// The other number.
        second: u32,
    },
    /// A natural past 2^64 - 1.
    Natural(String),
    /// A bound parameter where the document declares none to name.
    Parameter,
    /// What no term reads, from where the reading stopped.
    Unread(String),
    /// Parentheses inside one another deeper than a term is read.
    TooDeep,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete => f.write_str("the term ends where a number, a limit or `(` is due"),
            Self::Subtraction => f.write_str(
                "`-` is no operation of a term: a term has no subtraction, so it is \
                 non-decreasing in each limit, as what it bounds is (docs/adr/0118, D2)",
            ),
            Self::Division => f.write_str(
                "`/` is no operation of a term: a term has no division rounded down, so \
                 it is non-decreasing in each limit, as what it bounds is (docs/adr/0118, D2)",
            ),
            Self::Operation(name) => write!(
                f,
                "`{name}(` is no operation a document writes in a term: a term is written \
                 with `+`, `*` and `max` (docs/adr/0118, D2)"
            ),
            Self::NoNumber(name) => write!(
                f,
                "the limit `{name}` is written without its number: `{name}=N`, the number a \
                 build that gives the name none takes (docs/adr/0050)"
            ),
            Self::NotAName(word) => write!(
                f,
                "`{word}` is no limit's name: a lower-case letter, then lower-case letters, \
                 digits and `_`, a name a build gives a number by (docs/adr/0050)"
            ),
            Self::BadNumber { name, written } => write!(
                f,
                "the limit `{name}` is written with `{written}`, which is no positive whole \
                 number that fits 32 bits"
            ),
            Self::TwoNumbers {
                name,
                first,
                second,
            } => write!(
                f,
                "the limit `{name}` is written with two numbers, {first} and {second}"
            ),
            Self::Natural(written) => write!(f, "{written} is past 2^64 - 1"),
            Self::Parameter => f.write_str(
                "`$` names a bound parameter, which only a generic declares (docs/adr/0166, D1)",
            ),
            Self::Unread(rest) => write!(f, "no term reads `{rest}`"),
            Self::TooDeep => f.write_str(&crate::nesting::too_deep("the term nests")),
        }
    }
}

/// `text` read whole as a term, a bound parameter admitted where
/// `parameters` holds.
pub fn read(text: &str, parameters: bool) -> Result<Read, Refusal> {
    let mut reader = Reader {
        text,
        pos: 0,
        limits: Vec::new(),
        parameters,
        depth: Depth::default(),
    };
    let written = reader.sum()?;
    reader.skip_ws();
    if reader.pos < text.len() {
        return Err(reader.stopped());
    }
    Ok(Read {
        written,
        limits: reader.limits,
    })
}

/// A reader over the text of one term, and each limit it named with the
/// number written for it.
struct Reader<'t> {
    text: &'t str,
    pos: usize,
    limits: Vec<(String, u32)>,
    /// Whether a `$` names a bound parameter, as in a generic's signature.
    parameters: bool,
    /// How many parentheses it is inside of.
    depth: Depth,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn skip_ws(&mut self) {
        while self.rest().starts_with(|c: char| c.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    /// Whether the next character, past any space, is `c`, which is taken.
    fn take(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.rest().starts_with(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    /// The word at the reader, letters, digits and `_`, taken.
    fn word(&mut self) -> String {
        self.skip_ws();
        let rest = self.rest();
        let len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let word = rest[..len].to_string();
        self.pos += len;
        word
    }

    /// Why the reading stops where it does: an operation no term holds, the
    /// end of the text where more is due, or what is left.
    fn stopped(&mut self) -> Refusal {
        self.skip_ws();
        match self.rest().chars().next() {
            None => Refusal::Incomplete,
            Some('-') => Refusal::Subtraction,
            Some('/') => Refusal::Division,
            Some(_) => Refusal::Unread(self.rest().to_string()),
        }
    }

    fn sum(&mut self) -> Result<Written, Refusal> {
        let mut parts = vec![self.product()?];
        while self.take('+') {
            parts.push(self.product()?);
        }
        Ok(one_or(parts, Written::Sum))
    }

    fn product(&mut self) -> Result<Written, Refusal> {
        let mut parts = vec![self.factor()?];
        while self.take('*') {
            parts.push(self.factor()?);
        }
        Ok(one_or(parts, Written::Product))
    }

    /// The reader goes into what a parenthesis holds.
    fn enter(&mut self) -> Result<(), Refusal> {
        self.depth.enter().map_err(|_| Refusal::TooDeep)
    }

    fn factor(&mut self) -> Result<Written, Refusal> {
        if self.take('(') {
            self.enter()?;
            let inner = self.sum()?;
            self.depth.leave();
            return if self.take(')') {
                Ok(inner)
            } else {
                Err(self.stopped())
            };
        }
        if self.take('$') {
            if !self.parameters {
                return Err(Refusal::Parameter);
            }
            let name = self.word();
            return if crate::forge::value_type::is_parameter_name(&name) {
                Ok(Written::Parameter(name))
            } else {
                Err(Refusal::Unread(format!("${name}")))
            };
        }
        let word = self.word();
        if word.is_empty() {
            return Err(self.stopped());
        }
        if word.bytes().all(|b| b.is_ascii_digit()) {
            return word
                .parse::<u64>()
                .map(Written::Natural)
                .map_err(|_| Refusal::Natural(word));
        }
        if self.take('(') {
            if word != "max" {
                return Err(Refusal::Operation(word));
            }
            self.enter()?;
            let mut parts = vec![self.sum()?];
            while self.take(',') {
                parts.push(self.sum()?);
            }
            self.depth.leave();
            return if self.take(')') {
                Ok(Written::Max(parts))
            } else {
                Err(self.stopped())
            };
        }
        if !crate::limits::is_name(&word) {
            return Err(Refusal::NotAName(word));
        }
        if !self.take('=') {
            return Err(Refusal::NoNumber(word));
        }
        self.skip_ws();
        let digits = self.word();
        let written = digits
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0 && digits.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| Refusal::BadNumber {
                name: word.clone(),
                written: digits.clone(),
            })?;
        match self.limits.iter().find(|(name, _)| *name == word) {
            Some((_, first)) if *first != written => {
                return Err(Refusal::TwoNumbers {
                    name: word,
                    first: *first,
                    second: written,
                });
            }
            Some(_) => {}
            None => self.limits.push((word.clone(), written)),
        }
        Ok(Written::Limit {
            name: word,
            written,
        })
    }
}

/// The one part alone, or the parts joined by `join`.
fn one_or(mut parts: Vec<Written>, join: fn(Vec<Written>) -> Written) -> Written {
    if parts.len() == 1 {
        parts.remove(0)
    } else {
        join(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::{read, Refusal, Written};
    use crate::limits::{self, Limits};

    fn limit(name: &str, written: u32) -> Written {
        Written::Limit {
            name: name.to_string(),
            written,
        }
    }

    #[test]
    fn a_term_is_read_as_it_is_written() {
        let read = read("merge_values=512 * 2 + max(1, frame_max=64)", false).expect("a term");
        assert_eq!(
            read.written,
            Written::Sum(vec![
                Written::Product(vec![limit("merge_values", 512), Written::Natural(2)]),
                Written::Max(vec![Written::Natural(1), limit("frame_max", 64)]),
            ])
        );
        assert_eq!(
            read.limits,
            [
                ("merge_values".to_string(), 512),
                ("frame_max".to_string(), 64)
            ]
        );
    }

    /// A term's limits are its variables: its value is at the number the
    /// build gives each, and its text names each by its name.
    #[test]
    fn a_term_is_valued_at_the_numbers_a_build_gives_its_limits() {
        let term = |text: &str| {
            read(text, false)
                .expect("a term")
                .written
                .term()
                .expect("a term of limits")
        };
        {
            let _scope = limits::scope(&Limits::none());
            let written = term("merge_values=512 * 2 + 1");
            assert_eq!(written.at_build(), Some(1025));
            assert_eq!(written.to_string(), "2*merge_values + 1");
            assert_eq!(
                term("max(merge_values=512, frame_max=64 * 9) + 1").at_build(),
                Some(577)
            );
        }
        let moved = Limits::parse(["merge_values=1024"]).expect("a limit");
        let _scope = limits::scope(&moved);
        assert_eq!(term("merge_values=512 * 2 + 1").at_build(), Some(2049));
        assert_eq!(
            term("max(merge_values=512, frame_max=64 * 9) + 1").at_build(),
            Some(1025)
        );
    }

    #[test]
    fn what_no_term_holds_is_refused_by_name() {
        let refused = |text: &str| read(text, false).expect_err(text);
        assert_eq!(refused("merge_values=512 - 1"), Refusal::Subtraction);
        assert_eq!(refused("(merge_values=512 - 1) * 2"), Refusal::Subtraction);
        assert_eq!(refused("merge_values=512 / 2"), Refusal::Division);
        assert_eq!(
            refused("min(merge_values=512, 4)"),
            Refusal::Operation("min".to_string())
        );
        assert_eq!(
            refused("merge_values + 1"),
            Refusal::NoNumber("merge_values".to_string())
        );
        assert_eq!(
            refused("Merge=512 + 1"),
            Refusal::NotAName("Merge".to_string())
        );
        assert_eq!(
            refused("merge_values=0 + 1"),
            Refusal::BadNumber {
                name: "merge_values".to_string(),
                written: "0".to_string()
            }
        );
        assert_eq!(
            refused("merge_values=4294967296"),
            Refusal::BadNumber {
                name: "merge_values".to_string(),
                written: "4294967296".to_string()
            }
        );
        assert_eq!(
            refused("merge_values=512 + merge_values=256"),
            Refusal::TwoNumbers {
                name: "merge_values".to_string(),
                first: 512,
                second: 256
            }
        );
        assert_eq!(
            refused("18446744073709551616 * merge_values=1"),
            Refusal::Natural("18446744073709551616".to_string())
        );
        assert_eq!(refused("$N + 1"), Refusal::Parameter);
        assert_eq!(refused("merge_values=512 +"), Refusal::Incomplete);
        assert_eq!(refused(""), Refusal::Incomplete);
        assert_eq!(
            refused("(merge_values=512"),
            Refusal::Incomplete,
            "a parenthesis left open"
        );
        assert_eq!(
            refused("merge_values=512 % 2"),
            Refusal::Unread("% 2".to_string())
        );
    }

    #[test]
    fn a_parameter_is_read_where_a_generic_names_one() {
        let read = read("64 * $N", true).expect("a term of a parameter");
        assert_eq!(
            read.written,
            Written::Product(vec![
                Written::Natural(64),
                Written::Parameter("N".to_string())
            ])
        );
        assert_eq!(
            read.written.term(),
            None,
            "a parameter is no variable of a build"
        );
    }
}
