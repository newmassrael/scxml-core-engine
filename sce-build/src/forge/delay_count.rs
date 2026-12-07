// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `<send>`'s `delayexpr` that joins an integer to the unit it counts
//! (`wait + 'ms'`), read as the count and its unit (docs/adr/0134, decision 1).
//!
//! The text such a join spells is the integer's decimal digits followed by the
//! unit, and the one CSS2 time reader (ARCHITECTURE.md, "Durations (Single
//! Source of Truth)") reads it as the count times the unit's microseconds when
//! the count is not negative and the product fits the largest delay, and as no
//! time otherwise. A backend whose machine computes the microseconds itself
//! ([`crate::forge::static_lowering::StaticTarget::computes_delay_us`]) has
//! the same answers from the integer with checked arithmetic and no text in
//! between, which the Rust runtime holds equal to the text's over every value of
//! every integer type (`helpers::send::delay_of_count`).
//!
//! [`DelayUnit`] is also the unit table the build's own reader of a written
//! `delay` scales by ([`crate::parser::parse_delay_to_us`]), so the build has
//! one.

use crate::forge::expr::{self, BinOp, ExprKind};
use crate::forge::types::{InferredType, TypeCtx};

/// The unit a CSS2 time is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayUnit {
    /// `ms`, either case.
    Milliseconds,
    /// `s`, either case.
    Seconds,
}

impl DelayUnit {
    /// The microseconds one of this unit is.
    pub const fn microseconds(self) -> i64 {
        match self {
            Self::Milliseconds => 1_000,
            Self::Seconds => 1_000_000,
        }
    }

    /// The unit `literal` names when it is joined straight after a count's
    /// decimal digits: `ms` or `s`, either case, with nothing before it and
    /// only ASCII whitespace after it, which the reader drops from the end of a
    /// time. `None` for any other literal, whose join the reader reads as
    /// something else than the count's time (a space before the unit, digits,
    /// a fraction, another word); `tests/durations/count_unit.json` holds the
    /// cases.
    pub fn after_count(literal: &str) -> Option<Self> {
        let unit = literal.trim_end_matches(|c: char| c.is_ascii_whitespace());
        if unit.eq_ignore_ascii_case("ms") {
            Some(Self::Milliseconds)
        } else if unit.eq_ignore_ascii_case("s") {
            Some(Self::Seconds)
        } else {
            None
        }
    }
}

/// The most microseconds a delay is: the largest signed 64-bit count, past
/// which the one duration reader reads a time as none (`MAX_DELAY_US` of the
/// Rust runtime's `helpers::send`, whose `delay_of_count` answers `None` past
/// it).
pub const MAX_DELAY_US: i128 = i64::MAX as i128;

/// A `delayexpr` read as an integer and the unit it counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayCount {
    /// The integer's expression, as the document writes it.
    pub count: String,
    /// The integer's type, as inference gives it.
    pub ty: InferredType,
    /// The unit the integer counts.
    pub unit: DelayUnit,
    /// The values the integer can take when every value it reads holds any
    /// value of its declared type, as the interval analysis proves them
    /// ([`crate::forge::int_ranges::proven_range`]); `None` where it proves
    /// none.
    pub range: Option<(i128, i128)>,
}

impl DelayCount {
    /// Whether every value the integer can take is a time: not negative, and
    /// its microseconds no more than [`MAX_DELAY_US`]. With a count computed by
    /// no operation that can fail, such a delay has no argument error, and the
    /// send raises nothing for it (docs/adr/0168, stage 2).
    pub fn always_a_time(&self) -> bool {
        self.range.is_some_and(|(lo, hi)| {
            lo >= 0
                && hi
                    .checked_mul(i128::from(self.unit.microseconds()))
                    .is_some_and(|us| us <= MAX_DELAY_US)
        })
    }

    /// The type the count is lowered at: its own, or an `int64` for a literal
    /// no context typed, the widest an integer literal is written as.
    pub fn slot(&self) -> InferredType {
        match self.ty {
            InferredType::UntypedInt => InferredType::Int {
                signed: true,
                bits: 64,
            },
            ty => ty,
        }
    }
}

/// `written`, a `delayexpr` resolved against `ctx`, read as a count and its
/// unit when it is `<integer> + '<unit>'` ([`DelayUnit::after_count`]); `None`
/// for every other expression, which is read as the text it computes. An
/// expression this reading cannot resolve is none of the form either, and its
/// own lowering judges it.
pub fn delay_count(written: &str, ctx: &TypeCtx<'_>) -> Option<DelayCount> {
    let source = written.trim();
    let tree = expr::resolve(source, ctx).ok()?;
    let ExprKind::Binary {
        op: BinOp::Add,
        left,
        right,
    } = &tree.kind
    else {
        return None;
    };
    if !matches!(left.ty, InferredType::Int { .. } | InferredType::UntypedInt) {
        return None;
    }
    let ExprKind::StringLit { value } = &right.kind else {
        return None;
    };
    let unit = DelayUnit::after_count(value)?;
    let count = source.get(left.span.clone()?)?.trim();
    (!count.is_empty()).then(|| DelayCount {
        count: count.to_string(),
        ty: left.ty,
        unit,
        range: crate::forge::int_ranges::proven_range(left, ctx),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/durations/count_unit.json: the build reads each literal as the
    /// unit the table gives it, or as none.
    #[test]
    fn a_literal_is_read_as_the_unit_the_shared_table_gives_it() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/durations/count_unit.json"
        );
        let table: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(path).expect("the shared count-unit table"),
        )
        .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        assert!(cases.len() >= 10, "the table lost cases: {}", cases.len());
        let mut units = 0;
        for case in cases {
            let literal = case["literal"].as_str().expect("a case's literal is text");
            let want = match case["unit"].as_str() {
                Some("ms") => Some(DelayUnit::Milliseconds),
                Some("s") => Some(DelayUnit::Seconds),
                None if case["unit"].is_null() => None,
                other => panic!("{literal:?}: unit is \"ms\", \"s\" or null, got {other:?}"),
            };
            units += usize::from(want.is_some());
            assert_eq!(DelayUnit::after_count(literal), want, "{literal:?}");
        }
        assert!(
            units > 0 && units < cases.len(),
            "the table names both kinds"
        );
    }

    /// A context that declares `wait` a `uint32`, `level` an `int8`, `ratio`
    /// a `float32` and `name` a text of eight bytes.
    fn ctx() -> TypeCtx<'static> {
        let mut ctx = TypeCtx::new();
        ctx.insert_var(
            "wait",
            InferredType::Int {
                signed: false,
                bits: 32,
            },
        );
        ctx.insert_var(
            "level",
            InferredType::Int {
                signed: true,
                bits: 8,
            },
        );
        ctx.insert_var(
            "since",
            InferredType::Int {
                signed: false,
                bits: 64,
            },
        );
        ctx.insert_var("ratio", InferredType::Float { bits: 32 });
        ctx.insert_var("name", InferredType::Str);
        ctx.insert_string_capacity("name", 8);
        ctx
    }

    /// docs/adr/0168, stage 2: a count is always a time where every value its
    /// type holds is one, at its unit; a count that can be negative, or whose
    /// microseconds can pass the largest delay, is not.
    #[test]
    fn a_count_is_always_a_time_only_where_its_every_value_is_one() {
        let ctx = ctx();
        let always = |written: &str| {
            delay_count(written, &ctx)
                .expect("a count joined to its unit")
                .always_a_time()
        };
        assert!(always("wait + 'ms'"), "a uint32 of milliseconds");
        assert!(
            always("wait + 's'"),
            "a uint32 of seconds stays below the bound"
        );
        assert!(!always("level + 'ms'"), "an int8 can be negative");
        assert!(
            !always("since + 'ms'"),
            "a uint64 can pass the largest delay"
        );
    }

    /// docs/adr/0172, D1a: a count is read at the range each input it reads
    /// declares, and not at its type's. The lease less the time since a receipt
    /// is a time where the lease is declared within the largest delay, and is
    /// none where the lease holds any `uint64`.
    #[test]
    fn a_count_is_read_at_the_range_its_inputs_declare() {
        let uint64 = InferredType::Int {
            signed: false,
            bits: 64,
        };
        let mut ctx = ctx();
        for name in ["heard", "now", "lease"] {
            ctx.insert_var(name, uint64);
        }
        let rearm = "saturatingSub(lease, saturatingSub(now, heard)) + 'ms'";
        let unranged = delay_count(rearm, &ctx).expect("a count joined to its unit");
        assert_eq!(unranged.range, Some((0, i128::from(u64::MAX))));
        assert!(
            !unranged.always_a_time(),
            "a uint64 lease can pass the largest delay"
        );

        // The largest delay in whole milliseconds: 2^63 - 1 microseconds.
        let most_ms = i128::from(i64::MAX / 1000);
        ctx.insert_input_range("lease", (1, most_ms));
        let ranged = delay_count(rearm, &ctx).expect("a count joined to its unit");
        assert_eq!(ranged.range, Some((0, most_ms)));
        assert!(ranged.always_a_time(), "the declared lease is a time");
        ctx.insert_input_range("lease", (1, most_ms + 1));
        assert!(
            !delay_count(rearm, &ctx)
                .expect("a count joined to its unit")
                .always_a_time(),
            "a millisecond past the largest delay is no time"
        );
        ctx.insert_input_range("lease", (1, most_ms));
        assert!(
            !delay_count(
                "saturatingSub(lease, saturatingSub(now, heard)) + 's'",
                &ctx
            )
            .expect("a count joined to its unit")
            .always_a_time(),
            "the same count of seconds can pass the largest delay"
        );

        // A name declared again is a value of its type alone.
        ctx.insert_var("lease", uint64);
        assert_eq!(ctx.input_range("lease"), None);
        assert!(!delay_count(rearm, &ctx)
            .expect("a count joined to its unit")
            .always_a_time());
    }

    /// docs/adr/0134, decision 1: an integer joined to a unit is read as the
    /// count and its unit, the count as written and typed; anything else is
    /// read as the text it computes.
    #[test]
    fn an_integer_joined_to_a_unit_is_a_count_and_anything_else_a_text() {
        let ctx = ctx();
        let count = |written: &str| delay_count(written, &ctx);
        let uint32 = InferredType::Int {
            signed: false,
            bits: 32,
        };
        assert_eq!(
            count("wait + 'ms'"),
            Some(DelayCount {
                count: "wait".to_string(),
                ty: uint32,
                unit: DelayUnit::Milliseconds,
                range: Some((0, i128::from(u32::MAX))),
            })
        );
        assert_eq!(
            count("  level + 'S'  ").map(|c| (c.count, c.unit)),
            Some(("level".to_string(), DelayUnit::Seconds))
        );
        // The integer is the whole left operand, an operation included.
        assert_eq!(
            count("wait * 2 + 'ms '").map(|c| (c.count, c.ty)),
            Some(("wait * 2".to_string(), uint32))
        );
        // A literal no context typed is lowered as the widest integer.
        let literal = count("5 + 's'").expect("a literal count");
        assert_eq!(literal.count, "5");
        assert_eq!(
            literal.slot(),
            InferredType::Int {
                signed: true,
                bits: 64
            }
        );
        for text in [
            "'5s'",
            "name + 'ms'",
            "ratio + 'ms'",
            "'ms' + wait",
            "wait + ' ms'",
            "wait + '0ms'",
            "wait + 'ms' + ''",
            "wait",
            "level > 0 ? wait + 'ms' : '1s'",
        ] {
            assert_eq!(count(text), None, "{text}");
        }
    }
}
