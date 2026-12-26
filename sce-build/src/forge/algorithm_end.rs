// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The end of an algorithm's body that no path reaches (docs/adr/0092, section
//! 6.1 item 4, and its amendment of 2026-12-14).
//!
//! A value of a closed enum is one of its variants and nothing else: a union's
//! tag, which says the case the union is in, a parameter or a local of the
//! enum, a field of a record of it. Where the tests that hold rule out every
//! variant of such a value, no value a run could hold is left, and the point
//! is not reached ([`exhausted`]). A body whose every path to its end passes
//! such a point needs no `<sce:return>` there ([`reaches_end`]): a chain of
//! tests, each block returning, that names every variant of the value it tests
//! ends the body as a `match` with no wildcard arm ends a function. A variant
//! the enum gains later is left at the point, the path reaches the end again,
//! and the body is refused with `algorithm/return-missing` until it handles
//! the variant ([`check_algorithm`]). An open enum
//! (`sce:strict-variants="false"`) holds every number of its underlying type,
//! which no chain of tests names each of, so no test of one leaves a point
//! unreached.
//!
//! Said here, once, for the judge that runs before any backend, and for every
//! backend, the Interpreter's lowering and the formal model, which close such a
//! body after its last statement ([`ends_unreached`], [`unreached_end_reason`]).

use crate::forge::algorithm_types::AlgorithmTypes;
use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::expression_site::WrittenAt;
use crate::forge::import_context::ImportContext;

use crate::forge::model::{AlgorithmModel, AlgorithmStmt};
use crate::forge::narrowing::{after_algorithm_statement, always_returns, Chain, Facts};
use crate::forge::value_type::ScopedEnum;

/// An enum a path holds a value of, with the alias the algorithm's tests write
/// its variants by ([`crate::forge::algorithm_types::AlgorithmTypes::held_enum_at`]).
pub(crate) type HeldEnum<'s> = (&'s str, &'s ScopedEnum);

/// Whether a subject has no case left where `facts` hold: a path that
/// `held_enum_at` says holds a value of a closed enum, every variant of which
/// the tests that hold there rule out
/// ([`crate::forge::narrowing::CaseFact::rules_out_every`]). Such a point is not
/// reached.
pub(crate) fn exhausted<'s>(
    facts: &Facts,
    held_enum_at: &dyn Fn(&str) -> Option<HeldEnum<'s>>,
) -> bool {
    facts.cases().any(|(path, fact)| {
        held_enum_at(path)
            .is_some_and(|(alias, held)| held.strict && fact.rules_out_every(alias, &held.variants))
    })
}

/// Whether a path through `block`, entered where `entry` holds, reaches the
/// block's end: one that passes no `<sce:return>`, no `<sce:if>` whose two
/// blocks each end every path through them, and no point where `exhausted`
/// says a subject has no case left ([`exhausted`]). The facts grow by the one
/// sequencing rule of an algorithm's body ([`after_algorithm_statement`]), and
/// an `<sce:if>`'s blocks are read by its [`Chain`], so a chain of tests of a
/// value whose blocks each return leaves, after it, a subject with no case left
/// once every variant was named.
pub(crate) fn reaches_end(
    block: &[AlgorithmStmt],
    entry: &Facts,
    exhausted: &dyn Fn(&Facts) -> bool,
) -> bool {
    let mut facts = entry.clone();
    for statement in block {
        if exhausted(&facts) {
            return false;
        }
        match statement {
            AlgorithmStmt::Return { .. } => return false,
            AlgorithmStmt::If {
                cond,
                then_body,
                else_body: Some(else_body),
                ..
            } => {
                let chain = Chain::of(&facts, &[cond.as_str()]);
                if !reaches_end(then_body, &chain.block(0), exhausted)
                    && !reaches_end(else_body, &chain.otherwise(), exhausted)
                {
                    return false;
                }
            }
            _ => {}
        }
        facts = after_algorithm_statement(&facts, statement);
    }
    !exhausted(&facts)
}

/// The judge of where the body of `m` ends, `imports` the algorithm's own,
/// enriched: a body that returns a value and does not end in a `<sce:return>`,
/// which the parser leaves here where it holds a value whose cases are finite
/// ([`crate::forge::model::algorithm_holds_cases`]), is refused with
/// `algorithm/return-missing` where a path reaches its end ([`reaches_end`]),
/// placed on the condition of its last test, past which that path leaves the
/// body. Judged once, before any backend renders the body.
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    if m.signature.return_type.is_none()
        || matches!(m.body.last(), Some(AlgorithmStmt::Return { .. }))
    {
        return Ok(());
    }
    let types = AlgorithmTypes::collect(m, imports)?;
    let held_enum_at = |path: &str| types.held_enum_at(path);
    let no_case_left = |facts: &Facts| exhausted(facts, &held_enum_at);
    if !reaches_end(&m.body, &Facts::none(), &no_case_left) {
        return Ok(());
    }
    let at = match m.body.last() {
        Some(AlgorithmStmt::If { cond_spelling, .. }) => {
            WrittenAt::attribute(cond_spelling.as_ref())
        }
        _ => WrittenAt::default(),
    };
    Err(at.place(ValidationError::AlgorithmReturnMissing.into()))
}

/// Whether the body of `m` is closed after its last statement by the target's
/// statement that the point is not reached (docs/adr/0092, section 6.1 item 4,
/// and "Decided while landing step 5" item 6): `m` returns a value, and its
/// last statement does not return on every path a target's compiler sees.
/// Only a body that holds a value whose cases are finite is left so by the
/// parser, and the judge proved its end unreached ([`check_algorithm`]) before
/// any target was asked; any other body ends in a `<sce:return>`. One rule for
/// every generated backend, the Interpreter's lowering and the formal model.
pub fn ends_unreached(m: &AlgorithmModel) -> bool {
    m.signature.return_type.is_some() && !always_returns(&m.body)
}

/// What the statement that closes the body of the algorithm `name` at its
/// unreached end says ([`ends_unreached`]), one sentence on every target.
pub fn unreached_end_reason(name: &str) -> String {
    format!("{name}: its tests returned on every variant before the end of its body")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::SceType;
    use crate::forge::value_type::ScopedVariant;

    /// The enum `K` of the variants `a`, `b` and `c`, closed where `strict`.
    fn kind(strict: bool) -> ScopedEnum {
        ScopedEnum {
            identity: String::new(),
            name: "k".into(),
            variants: ["a", "b", "c"]
                .into_iter()
                .zip(0i128..)
                .map(|(name, value)| ScopedVariant {
                    name: name.to_string(),
                    value,
                })
                .collect(),
            underlying: SceType::Uint8,
            strict,
        }
    }

    fn if_returning(cond: &str) -> AlgorithmStmt {
        AlgorithmStmt::If {
            cond: cond.into(),
            cond_spelling: None,
            then_body: vec![AlgorithmStmt::Return {
                expr: Some("1".into()),
                expr_spelling: None,
            }],
            else_body: None,
            else_location: None,
        }
    }

    /// A chain of tests of a value of an enum whose blocks each return leaves no
    /// path to the end of the body once every variant was named, and one while
    /// a variant is left (docs/adr/0092, section 6.1 item 4, and its amendment
    /// of 2026-12-14): the tag of a union (`e.kind`) and a parameter of the
    /// enum (`m`) alike.
    #[test]
    fn a_body_ends_where_every_variant_of_a_value_it_tests_has_returned() {
        let closed = kind(true);
        let held_enum_at = |path: &str| matches!(path, "e.kind" | "m").then_some(("K", &closed));
        let no_case_left = |facts: &Facts| exhausted(facts, &held_enum_at);
        let every = [
            if_returning("e.kind === K.a"),
            if_returning("e.kind === K.b"),
            if_returning("e.kind === K.c"),
        ];
        assert!(!reaches_end(&every, &Facts::none(), &no_case_left));
        // `c` is left after the chain, so its path reaches the end.
        assert!(reaches_end(&every[..2], &Facts::none(), &no_case_left));
        // Two variants named by one test, the third by another.
        let joined = [
            if_returning("e.kind === K.a || e.kind === K.b"),
            if_returning("e.kind === K.c"),
        ];
        assert!(!reaches_end(&joined, &Facts::none(), &no_case_left));
        // An `<sce:if>` and its `<sce:else>` that each end every path.
        let branched = [AlgorithmStmt::If {
            cond: "e.kind === K.a".into(),
            cond_spelling: None,
            then_body: vec![AlgorithmStmt::Return {
                expr: Some("1".into()),
                expr_spelling: None,
            }],
            else_body: Some(vec![
                if_returning("e.kind === K.b"),
                if_returning("e.kind === K.c"),
            ]),
            else_location: None,
        }];
        assert!(!reaches_end(&branched, &Facts::none(), &no_case_left));
        // A test of another subject names no variant of this one.
        let other = [
            if_returning("e.kind === K.a"),
            if_returning("f.kind === K.b"),
            if_returning("e.kind === K.c"),
        ];
        assert!(reaches_end(&other, &Facts::none(), &no_case_left));
        // A parameter of the enum is tested as a tag is, the `!==` of a
        // variant written first among them.
        let value = [
            if_returning("m === K.a || K.b === m"),
            if_returning("m !== K.c"),
        ];
        assert!(reaches_end(&value, &Facts::none(), &no_case_left));
        let value = [
            if_returning("m === K.a || K.b === m"),
            if_returning("m === K.c"),
        ];
        assert!(!reaches_end(&value, &Facts::none(), &no_case_left));
        assert!(reaches_end(&value[..1], &Facts::none(), &no_case_left));
        // A body that holds no value of an enum ends only at a `<sce:return>`.
        assert!(reaches_end(&every, &Facts::none(), &|_: &Facts| false));
        // An open enum holds every number of its underlying type: no chain of
        // tests names each of its values.
        let open = kind(false);
        let open_at = |path: &str| (path == "m").then_some(("K", &open));
        assert!(reaches_end(&value, &Facts::none(), &|facts: &Facts| {
            exhausted(facts, &open_at)
        }));
    }

    /// A body that returns a value and whose last statement does not return on
    /// every path is closed after it, and the closing statement says why, on
    /// every target; a body whose last statement returns, and one that returns
    /// nothing, are not.
    #[test]
    fn a_body_is_closed_where_its_last_statement_does_not_return() {
        use crate::forge::model::{AlgorithmSignature, AlgorithmValueType};
        let algorithm = |returns: bool, body: Vec<AlgorithmStmt>| AlgorithmModel {
            name: "extent".into(),
            signature: AlgorithmSignature {
                params: Vec::new(),
                return_type: returns.then_some(AlgorithmValueType::Scalar(SceType::Uint16)),
                may_fail: false,
                evaluated_at_build: false,
                ensures: Vec::new(),
                budget: None,
                exemptions: Vec::new(),
            },
            consts: Vec::new(),
            body,
            test_vectors: Vec::new(),
            source_location: None,
        };
        let chain = vec![
            if_returning("e.kind === K.a"),
            if_returning("e.kind === K.b"),
        ];
        assert!(ends_unreached(&algorithm(true, chain.clone())));
        assert!(!ends_unreached(&algorithm(false, chain)));
        let returned = vec![
            if_returning("e.kind === K.a"),
            AlgorithmStmt::Return {
                expr: Some("0".into()),
                expr_spelling: None,
            },
        ];
        assert!(!ends_unreached(&algorithm(true, returned)));
        assert_eq!(
            unreached_end_reason("extent"),
            "extent: its tests returned on every variant before the end of its body"
        );
    }
}
