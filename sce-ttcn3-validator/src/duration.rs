// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The argument of `T.start` a start's `durationexpr` owes
//! (docs/SCE_TEST_PROFILE.md §4.7, §9.2 E10), read from the document by a
//! reader of this crate's own.
//!
//! The expression is seconds over decimal integers and module parameters,
//! joined by `+`, `-`, `*` and `/`, the latter two binding tighter, each
//! grouping to the left, and parentheses. Its value is one fraction, a/b + c/d
//! being (a*d + c*b) / (b*d), a/b - c/d (a*d - c*b) / (b*d), a/b * c/d
//! (a*c) / (b*d) and a/b / c/d (a*d) / (b*c), each factor of one left out, and
//! the export owes `int2float(N * 1000000 / D) / 1000000.0` of its numerator
//! `N` and its denominator `D` (`int2float(N * 1000000) / 1000000.0` with
//! no denominator), every operation of either in parentheses: TTCN-3's
//! integer arithmetic computes the duration the document's runtimes compute.

/// One side of a fraction as written, `None` where it is one.
type Side = Option<String>;

struct Fraction {
    numerator: String,
    denominator: Side,
}

/// `term` times `factor`.
fn by(term: String, factor: &Side) -> String {
    match factor {
        Some(factor) => format!("({term} * {factor})"),
        None => term,
    }
}

/// `left` times `right`.
fn product(left: &Side, right: &Side) -> Side {
    match (left, right) {
        (Some(left), right) => Some(by(left.clone(), right)),
        (None, right) => right.clone(),
    }
}

fn combined(left: Fraction, operator: char, right: Fraction) -> Fraction {
    let (a, b) = (left.numerator, left.denominator);
    let (c, d) = (right.numerator, right.denominator);
    match operator {
        '*' => Fraction {
            numerator: format!("({a} * {c})"),
            denominator: product(&b, &d),
        },
        '/' => Fraction {
            numerator: by(a, &d),
            denominator: product(&b, &Some(c)),
        },
        _ => Fraction {
            numerator: format!("({} {operator} {})", by(a, &d), by(c, &b)),
            denominator: product(&b, &d),
        },
    }
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn skip_space(&mut self) {
        while self
            .chars
            .get(self.at)
            .is_some_and(|c| c.is_ascii_whitespace())
        {
            self.at += 1;
        }
    }

    fn eat(&mut self, wanted: &[char]) -> Option<char> {
        self.skip_space();
        let found = *self.chars.get(self.at)?;
        if wanted.contains(&found) {
            self.at += 1;
            Some(found)
        } else {
            None
        }
    }

    fn sum(&mut self) -> Option<Fraction> {
        let mut fraction = self.product()?;
        while let Some(operator) = self.eat(&['+', '-']) {
            fraction = combined(fraction, operator, self.product()?);
        }
        Some(fraction)
    }

    fn product(&mut self) -> Option<Fraction> {
        let mut fraction = self.factor()?;
        while let Some(operator) = self.eat(&['*', '/']) {
            fraction = combined(fraction, operator, self.factor()?);
        }
        Some(fraction)
    }

    fn factor(&mut self) -> Option<Fraction> {
        if self.eat(&['(']).is_some() {
            let fraction = self.sum()?;
            self.eat(&[')'])?;
            return Some(fraction);
        }
        self.skip_space();
        let start = self.at;
        let first = *self.chars.get(start)?;
        let numerator = if first.is_ascii_digit() {
            while self.chars.get(self.at).is_some_and(char::is_ascii_digit) {
                self.at += 1;
            }
            let digits: String = self.chars[start..self.at].iter().collect();
            digits.parse::<u64>().ok()?.to_string()
        } else if first.is_ascii_alphabetic() || first == '_' {
            while self
                .chars
                .get(self.at)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                self.at += 1;
            }
            self.chars[start..self.at].iter().collect()
        } else {
            return None;
        };
        Some(Fraction {
            numerator,
            denominator: None,
        })
    }
}

/// The TTCN-3 argument of `T.start` the document's `durationexpr`
/// `written` owes, or `None` where `written` is no such expression.
pub fn owed(written: &str) -> Option<String> {
    let mut reader = Reader {
        chars: written.chars().collect(),
        at: 0,
    };
    let fraction = reader.sum()?;
    reader.skip_space();
    if reader.at != reader.chars.len() {
        return None;
    }
    Some(match fraction.denominator {
        Some(denominator) => format!(
            "int2float({} * 1000000 / {denominator}) / 1000000.0",
            fraction.numerator
        ),
        None => format!("int2float({} * 1000000) / 1000000.0", fraction.numerator),
    })
}

#[cfg(test)]
mod tests {
    use super::owed;

    /// The argument owed is the expression's one fraction, each operation in
    /// parentheses, and nothing for what is no such expression.
    #[test]
    fn a_duration_expression_owes_its_fraction_in_microseconds() {
        assert_eq!(
            owed("lease / per").as_deref(),
            Some("int2float(lease * 1000000 / per) / 1000000.0")
        );
        assert_eq!(
            owed(" lease*3/2 ").as_deref(),
            Some("int2float((lease * 3) * 1000000 / 2) / 1000000.0")
        );
        assert_eq!(
            owed("a / b + c / d").as_deref(),
            Some("int2float(((a * d) + (c * b)) * 1000000 / (b * d)) / 1000000.0")
        );
        assert_eq!(
            owed("per - lease").as_deref(),
            Some("int2float((per - lease) * 1000000) / 1000000.0")
        );
        assert_eq!(owed("lease /"), None);
        assert_eq!(owed("1.5"), None);
    }
}
