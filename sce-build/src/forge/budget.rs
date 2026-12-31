// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The ticks a `<sce:budget>` declares (docs/adr/0169, D2 item 5): a number,
//! or a term of named limits, read at the build's limits, and in a generic a
//! term of its bound parameters too.
//!
//! A term is written as every term of named limits is
//! (`crate::forge::limit_term`), with `+`, `*` and parentheses: a limit as a
//! type's bracket writes a named bound (docs/adr/0050), its name and the number
//! a build that gives the name none takes, so a budget moves with the bounds
//! that move with the name, and a document built without a deployment is the
//! document as written. A budget takes no `max`: it is a polynomial, which the
//! cost of a generic is compared with coefficient by coefficient. Its value at
//! the build is computed where the document is read, as every named bound is,
//! and is a positive number that fits 64 bits. A term of limits alone whose
//! value the build's limits take past 2^64 - 1 is held at 2^64 - 1, which is
//! less than what is written and so never allows more: a document is not
//! refused, for the size of a number, at limits it is not judged at or whose
//! cost may be far below the budget. One whose value passes 2^64 - 1 with each
//! limit at 1 does so by the numbers written in it, at every build, and is no
//! budget, as a number past 2^64 - 1 is none.
//!
//! A parameter is a bound parameter of the generic algorithm whose signature
//! declares the budget (docs/adr/0166, D1), written as a bound of it is
//! (docs/adr/0192, D1): its budget is then a polynomial of its parameters, which
//! the cost of a call, a polynomial of the same parameters, is compared with
//! once, coefficient by coefficient, where the generic is read
//! (`crate::forge::cost_term::check_generic`), and which each instance writes as
//! its number at its arguments ([`DeclaredBudget::at_arguments`]).

use serde::Serialize;

use crate::forge::bound_expr::BoundExpr;
use crate::forge::limit_term::Written;

/// The budget a document declares: its value at this build, and the term it is
/// written as where it names a limit or a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DeclaredBudget {
    /// The most ticks the budget allows at this build's limits; of a budget
    /// that names a generic's bound parameter, the least it allows at any
    /// instance, each parameter at 1.
    pub ticks: u64,
    /// The term of named limits the budget is written as, as written, read at
    /// the build's limits into `ticks`; `None` for a budget written as a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
}

impl DeclaredBudget {
    /// The rule a `ticks` that is no budget is refused under.
    pub const RULE: &'static str = "a positive integer that fits in 64 bits, or a term of named \
                                    limits (name=N) joined by + and *, whose value with \
                                    each limit at 1 is one; in a generic, a term of its bound \
                                    parameters ($N) as well, whose value at the build's limits \
                                    is one";

    /// A budget written as the number `ticks`.
    pub fn of(ticks: u64) -> Self {
        Self { ticks, term: None }
    }

    /// Read `text`, a `ticks` as written in a document that declares no
    /// bound parameter (a statechart's root), at the build's limits
    /// (`crate::limits::resolve`); `None` where it is no budget.
    pub fn read(text: &str) -> Option<Self> {
        Self::read_in(text, false)
    }

    /// Read `text`, a `ticks` as an algorithm's signature writes it, where a
    /// generic may name its bound parameters (`$N`): a budget of them has the
    /// least value it takes at any instance as its `ticks`, and is written as
    /// its number by each instance. That each `$` names a bound parameter of the
    /// document is held where every use of one is
    /// (`crate::forge::type_param::hold_uses`).
    pub fn read_admitting_parameters(text: &str) -> Option<Self> {
        Self::read_in(text, true)
    }

    fn read_in(text: &str, parameters: bool) -> Option<Self> {
        let written = text.trim();
        if !written.is_empty() && written.bytes().all(|b| b.is_ascii_digit()) {
            return written
                .parse::<u64>()
                .ok()
                .filter(|&ticks| ticks > 0)
                .map(Self::of);
        }
        let read = Read::of(written, parameters)?;
        // A term names a limit or a parameter: one of numbers alone is
        // written as its number.
        if read.limits.is_empty() && read.form.constant_value().is_some() {
            return None;
        }
        let ticks = read.form.least(&|_| 1);
        (ticks > 0).then(|| Self {
            ticks,
            term: Some(written.to_string()),
        })
    }

    /// The budget as a document writes it: its term, or its number.
    pub fn written(&self) -> String {
        self.term.clone().unwrap_or_else(|| self.ticks.to_string())
    }

    /// The budget as a polynomial of the bound parameters it names, each named
    /// limit at its number at this build: what the cost of a generic is
    /// compared with, coefficient by coefficient. A number, and a term of
    /// limits alone, is its `ticks`.
    pub fn form(&self) -> BoundExpr {
        self.term
            .as_deref()
            .and_then(|term| Read::of(term, true))
            .map_or_else(|| BoundExpr::natural(self.ticks), |read| read.form)
    }

    /// Whether the budget names a bound parameter of a generic, so has no
    /// value until an instance gives each its number.
    pub fn over_parameters(&self) -> bool {
        self.form().constant_value().is_none()
    }

    /// Each bound parameter `text`, a `ticks` as written, names after a `$`,
    /// once each, in the order of their names: the uses of a generic's
    /// parameters a budget makes.
    pub fn parameters_in(text: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find('$') {
            let after = &rest[at + 1..];
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            out.push(&after[..len]);
            rest = &after[len..];
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// `text`, a `ticks` a generic writes, as its instance writes it, each
    /// bound parameter at the number `argument` gives it (docs/adr/0192, D4):
    /// its number where it names no limit, and else the term with each
    /// parameter written as its number, read at the instance's build as any
    /// term of limits is. `None` where it names no parameter, where a
    /// parameter has no argument, or where it is no budget at them: the
    /// instance writes it as it is, and its own read refuses it.
    pub fn at_arguments(text: &str, argument: &dyn Fn(&str) -> Option<u32>) -> Option<String> {
        let names = Self::parameters_in(text);
        if names.is_empty() {
            return None;
        }
        let mut written = text.trim().to_string();
        for name in names {
            let value = argument(name)?;
            written = crate::forge::check_once::write_word(
                &written,
                &format!("${name}"),
                &value.to_string(),
            );
        }
        let read = Read::of(&written, false)?;
        if read.limits.is_empty() {
            read.form.constant_value().map(|ticks| ticks.to_string())
        } else {
            Some(written)
        }
    }
}

/// One term read whole: its polynomial, each named limit at its number at
/// this build, and each limit it named with the number written for it.
struct Read {
    form: BoundExpr,
    limits: Vec<(String, u32)>,
}

impl Read {
    /// `text` read whole as a term of named limits (`crate::forge::limit_term`),
    /// a parameter admitted where `parameters` holds; `None` where it is no
    /// term, it takes the largest of terms, which no polynomial a generic's
    /// cost is compared with coefficient by coefficient writes, or a value in
    /// it passes 2^64 - 1 and not for the build's limits alone
    /// ([`past_by_limits`]), where it is held at that.
    fn of(text: &str, parameters: bool) -> Option<Self> {
        let read = crate::forge::limit_term::read(text, parameters).ok()?;
        let at_build = |name: &str, written: u32| crate::limits::resolve(name, written);
        let form = polynomial(&read.written, &at_build)
            .or_else(|| past_by_limits(&read.written).then(|| BoundExpr::natural(u64::MAX)))?;
        Some(Self {
            form,
            limits: read.limits,
        })
    }
}

/// Whether the limits of the build are all that takes the value of `written`,
/// a term that has none at the build, past 2^64 - 1: it names no parameter, and
/// has a value with each limit at 1. A term only grows with a limit, so at some
/// limits it has a value and at higher ones it is more than 2^64 - 1.
fn past_by_limits(written: &Written) -> bool {
    polynomial(written, &|_, _| 1).is_some_and(|form| form.constant_value().is_some())
}

/// The polynomial `written` writes, each limit at the number `limit` gives its
/// name and the number written for it: `None` for a `max`, or where a value
/// passes 2^64 - 1.
fn polynomial(written: &Written, limit: &dyn Fn(&str, u32) -> u32) -> Option<BoundExpr> {
    let joined = |parts: &[Written], join: fn(&BoundExpr, &BoundExpr) -> Option<BoundExpr>| {
        let (first, rest) = parts.split_first()?;
        rest.iter()
            .try_fold(polynomial(first, limit)?, |sofar, part| {
                join(&sofar, &polynomial(part, limit)?)
            })
    };
    match written {
        Written::Natural(value) => Some(BoundExpr::natural(*value)),
        Written::Limit { name, written } => {
            Some(BoundExpr::natural(u64::from(limit(name, *written))))
        }
        Written::Parameter(name) => Some(BoundExpr::parameter(name)),
        Written::Sum(parts) => joined(parts, BoundExpr::plus),
        Written::Product(parts) => joined(parts, BoundExpr::times),
        Written::Max(_) => None,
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
            // A number in a term is held to 64 bits, and so is the term where
            // no lower limit gives it a value.
            "2 * frame_max=64 * 18446744073709551615",
            "frame_max=64 * 18446744073709551616",
            "frame_max=64 + 18446744073709551615",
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

    /// A term of limits whose value the build's limits take past 2^64 - 1 is held
    /// at 2^64 - 1, at the same term, and is its value again at lower ones; a
    /// number written past it is no budget at any.
    #[test]
    fn a_term_a_builds_limits_take_past_64_bits_is_held_at_the_largest_number() {
        let term = "frame_max=64 * frame_max=64 * kept=8 + 1";
        let ticks = |limits: &[&str]| {
            let _scope = limits::scope(&Limits::parse(limits.iter().copied()).expect("limits"));
            let read = DeclaredBudget::read(term).expect("a term of limits is a budget");
            assert_eq!(read.written(), term);
            assert_eq!(read.form().constant_value(), Some(read.ticks));
            assert!(!read.over_parameters());
            read.ticks
        };
        assert_eq!(ticks(&[]), 64 * 64 * 8 + 1);
        // 3 * 2^62 + 1 fits 64 bits, and 4 * 2^62 + 1 does not.
        assert_eq!(
            ticks(&["frame_max=2147483648", "kept=3"]),
            3 * (1 << 62) + 1
        );
        assert_eq!(ticks(&["frame_max=2147483648", "kept=4"]), u64::MAX);
        assert_eq!(
            ticks(&["frame_max=4294967295", "kept=4294967295"]),
            u64::MAX
        );
        let _scope = limits::scope(&Limits::none());
        assert_eq!(DeclaredBudget::read("18446744073709551616"), None);
    }

    /// A budget of a bound parameter is compared coefficient by coefficient, so
    /// one of its coefficients past 2^64 - 1 is refused and not held there.
    #[test]
    fn a_generic_budget_a_limit_takes_past_64_bits_is_refused() {
        let term = "$N * frame_max=64 * frame_max=64 * kept=8";
        let read = |limits: &[&str]| {
            let _scope = limits::scope(&Limits::parse(limits.iter().copied()).expect("limits"));
            DeclaredBudget::read_admitting_parameters(term)
        };
        assert!(read(&[]).is_some());
        assert_eq!(read(&["frame_max=2147483648", "kept=4"]), None);
    }

    #[test]
    fn a_generic_budget_is_a_polynomial_of_its_parameters() {
        let _scope = limits::scope(&Limits::none());
        assert_eq!(
            DeclaredBudget::read("64 * $N"),
            None,
            "a document that declares no bound parameter writes none"
        );
        let read = DeclaredBudget::read_admitting_parameters("64 * $N * $N + 8 * frame_max=64")
            .expect("a term of a parameter and a limit");
        assert!(read.over_parameters());
        // Its least at any instance: each parameter at 1.
        assert_eq!(read.ticks, 64 + 8 * 64);
        assert_eq!(read.form().to_string(), "64 * $N * $N + 512");
        assert_eq!(read.written(), "64 * $N * $N + 8 * frame_max=64");
        let limited = DeclaredBudget::read("8 * frame_max=64").expect("a term of a limit");
        assert!(!limited.over_parameters());
        assert_eq!(limited.form().constant_value(), Some(512));
        for refused in ["$", "64 * $", "64 * $1", "$N - 1", "$N / 2"] {
            assert_eq!(
                DeclaredBudget::read_admitting_parameters(refused),
                None,
                "{refused}"
            );
        }
    }

    #[test]
    fn an_instance_writes_a_generic_budget_at_its_arguments() {
        let _scope = limits::scope(&Limits::none());
        let at = |name: &str| (name == "N").then_some(16);
        assert_eq!(
            DeclaredBudget::parameters_in("64 * $N * $N + $M"),
            ["M", "N"]
        );
        assert_eq!(
            DeclaredBudget::at_arguments("64 * $N * $N + 3", &at).as_deref(),
            Some("16387")
        );
        assert_eq!(
            DeclaredBudget::at_arguments("8 * $N * frame_max=64", &at).as_deref(),
            Some("8 * 16 * frame_max=64")
        );
        assert_eq!(DeclaredBudget::at_arguments("4096", &at), None);
        assert_eq!(
            DeclaredBudget::at_arguments("$M + 1", &at),
            None,
            "a parameter with no argument is written as it is"
        );
    }
}
