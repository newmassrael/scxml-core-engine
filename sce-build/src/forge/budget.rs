// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The ticks a `<sce:budget>` declares (docs/adr/0169, D2 item 5): a number,
//! or a term of named limits, read at the build's limits.
//!
//! ```text
//! budget  = product { "+" product }
//! product = factor { "*" factor }
//! factor  = natural | limit "=" natural | "(" budget ")"
//! ```
//!
//! A limit is written as a type's bracket writes a named bound (docs/adr/0050):
//! its name and the number a build that gives the name none takes, so a budget
//! moves with the bounds that move with the name, and a document built without
//! a deployment is the document as written. A name is written with one number
//! wherever the term names it. A term has no subtraction and no division: it is
//! non-decreasing in each limit, as the cost it bounds is. Its value at the
//! build is computed where the document is read, as every named bound is, and
//! is a positive number that fits 64 bits.

use serde::Serialize;

/// The budget a document declares: its value at this build, and the term it is
/// written as where it names a limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DeclaredBudget {
    /// The most ticks the budget allows at this build's limits.
    pub ticks: u64,
    /// The term of named limits the budget is written as, as written, read at
    /// the build's limits into `ticks`; `None` for a budget written as a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
}

impl DeclaredBudget {
    /// The rule a `ticks` that is no budget is refused under.
    pub const RULE: &'static str = "a positive integer that fits in 64 bits, or a term of named \
                                    limits (name=N) joined by + and *, whose value at the \
                                    build's limits is one";

    /// A budget written as the number `ticks`.
    pub fn of(ticks: u64) -> Self {
        Self { ticks, term: None }
    }

    /// Read `text`, a `ticks` as written, at the build's limits
    /// (`crate::limits::resolve`); `None` where it is no budget.
    pub fn read(text: &str) -> Option<Self> {
        let written = text.trim();
        if !written.is_empty() && written.bytes().all(|b| b.is_ascii_digit()) {
            return written
                .parse::<u64>()
                .ok()
                .filter(|&ticks| ticks > 0)
                .map(Self::of);
        }
        let mut reader = Reader {
            text: written,
            pos: 0,
            limits: Vec::new(),
        };
        let value = reader.sum()?;
        reader.skip_ws();
        if reader.pos < written.len() || reader.limits.is_empty() {
            return None;
        }
        let ticks = u64::try_from(value).ok().filter(|&ticks| ticks > 0)?;
        Some(Self {
            ticks,
            term: Some(written.to_string()),
        })
    }

    /// The budget as a document writes it: its term, or its number.
    pub fn written(&self) -> String {
        self.term.clone().unwrap_or_else(|| self.ticks.to_string())
    }
}

/// A reader over the text of one term, its value computed as it is read, and
/// each limit it named with the number written for it.
struct Reader<'t> {
    text: &'t str,
    pos: usize,
    limits: Vec<(String, u32)>,
}

impl Reader<'_> {
    fn skip_ws(&mut self) {
        while self.text[self.pos..].starts_with(|c: char| c.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    /// Whether the next character, past any space, is `c`, which is taken.
    fn take(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.text[self.pos..].starts_with(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn sum(&mut self) -> Option<u128> {
        let mut value = self.product()?;
        while self.take('+') {
            value = value.checked_add(self.product()?)?;
        }
        Some(value)
    }

    fn product(&mut self) -> Option<u128> {
        let mut value = self.factor()?;
        while self.take('*') {
            value = value.checked_mul(self.factor()?)?;
        }
        // Past 64 bits no budget is held: refused as soon as it is passed.
        (value <= u128::from(u64::MAX)).then_some(value)
    }

    fn factor(&mut self) -> Option<u128> {
        if self.take('(') {
            let value = self.sum()?;
            return self.take(')').then_some(value);
        }
        self.skip_ws();
        let rest = &self.text[self.pos..];
        let word_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let word = &rest[..word_len];
        if word.is_empty() {
            return None;
        }
        self.pos += word_len;
        if word.bytes().all(|b| b.is_ascii_digit()) {
            return word.parse::<u64>().ok().map(u128::from);
        }
        if !crate::limits::is_name(word) || !self.take('=') {
            return None;
        }
        self.skip_ws();
        let rest = &self.text[self.pos..];
        let digits_len = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let written = rest[..digits_len].parse::<u32>().ok().filter(|&n| n > 0)?;
        self.pos += digits_len;
        match self.limits.iter().find(|(name, _)| name == word) {
            Some((_, before)) if *before != written => return None,
            Some(_) => {}
            None => self.limits.push((word.to_string(), written)),
        }
        Some(u128::from(crate::limits::resolve(word, written)))
    }
}

#[cfg(test)]
mod tests {
    use super::DeclaredBudget;
    use crate::limits::{self, Limits};

    #[test]
    fn a_number_is_its_own_value_and_names_no_term() {
        assert_eq!(
            DeclaredBudget::read(" 4096 "),
            Some(DeclaredBudget::of(4096))
        );
        for refused in ["0", "18446744073709551616", "", "-1", "many"] {
            assert_eq!(DeclaredBudget::read(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_term_is_read_at_the_numbers_its_limits_are_written_with() {
        let _scope = limits::scope(&Limits::none());
        let read = DeclaredBudget::read("8 * (frame_max=64 * frame_max=64) + 4096")
            .expect("a term of a named limit");
        assert_eq!(read.ticks, 8 * 64 * 64 + 4096);
        assert_eq!(
            read.term.as_deref(),
            Some("8 * (frame_max=64 * frame_max=64) + 4096")
        );
        assert_eq!(read.written(), "8 * (frame_max=64 * frame_max=64) + 4096");
    }

    #[test]
    fn a_term_moves_with_the_number_a_build_gives_its_limit() {
        let moved = Limits::parse(["frame_max=128"]).expect("a limit");
        let _scope = limits::scope(&moved);
        let read = DeclaredBudget::read("8 * frame_max=64").expect("a term of a named limit");
        assert_eq!(read.ticks, 8 * 128);
    }

    #[test]
    fn a_term_that_is_no_budget_is_refused() {
        let _scope = limits::scope(&Limits::none());
        for refused in [
            // A number in a term is held to 64 bits, and so is the term.
            "2 * frame_max=64 * 18446744073709551615",
            // One name, two numbers.
            "frame_max=64 + frame_max=32",
            // A limit is written with its number, a positive one of 32 bits.
            "8 * frame_max",
            "8 * frame_max=0",
            "8 * frame_max=4294967296",
            // A name is a lower-case word.
            "8 * Frame=64",
            // No subtraction, no division, no term without a limit.
            "frame_max=64 - 1",
            "frame_max=64 / 2",
            "8 * 64",
            "(frame_max=64",
            "frame_max=64 +",
        ] {
            assert_eq!(DeclaredBudget::read(refused), None, "{refused}");
        }
    }
}
