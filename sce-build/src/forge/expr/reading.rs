// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The context each part of an expression is read in (docs/adr/0092, section 6.1,
//! items 2 and 3).
//!
//! A field of a union's case is of the type that case gives it, and two cases may
//! give one name two types, so its type hangs on the case the build has proven where
//! it is read. The case may be proven by the expression itself: the right operand of
//! `a && b` is read where `a` is true, of `a || b` where `a` is false, and the branches
//! of `c ? t : e` where `c` is true and false ([`crate::forge::narrowing`]).
//!
//! So a pass that asks the context for the place a node names
//! ([`TypeCtx::value_of`], [`TypeCtx::declared_place`] and all that is read from them,
//! a type and the bound of a text among it) hands each child of the node the context
//! [`of_children`] answers for it. One that walked them in the context of the whole
//! would find no type where two cases differ, and let the value through unjudged.

use std::ops::Deref;

use super::{BinOp, ExprKind, TypedExpr};
use crate::forge::narrowing::proves;
use crate::forge::types::TypeCtx;

/// The context a part of an expression is read in: the one the expression is read in,
/// or that one with the case the rest of the expression proves.
pub(crate) enum Reading<'c, 'a> {
    Whole(&'c TypeCtx<'a>),
    Proven(Box<TypeCtx<'a>>),
}

impl<'a> Deref for Reading<'_, 'a> {
    type Target = TypeCtx<'a>;

    fn deref(&self) -> &TypeCtx<'a> {
        match self {
            Reading::Whole(ctx) => ctx,
            Reading::Proven(ctx) => ctx,
        }
    }
}

/// `ctx` where `cond`, a part of the same expression, is `when`. Only a case a test
/// proves moves a type, so `ctx` itself where `cond` proves none, or where `ctx` holds
/// no value a union can be read from.
pub(crate) fn where_proven<'c, 'a>(
    cond: &TypedExpr,
    when: bool,
    ctx: &'c TypeCtx<'a>,
) -> Reading<'c, 'a> {
    if ctx.values.is_empty() && ctx.held_records.is_empty() {
        return Reading::Whole(ctx);
    }
    let proven = proves(cond, when);
    if proven.cases().next().is_none() {
        return Reading::Whole(ctx);
    }
    Reading::Proven(Box::new(ctx.proving(ctx.proven.and(&proven))))
}

/// `ctx` where the right operand of `op` is read, whose left one is `left`.
pub(super) fn right_operand<'c, 'a>(
    op: BinOp,
    left: &TypedExpr,
    ctx: &'c TypeCtx<'a>,
) -> Reading<'c, 'a> {
    if op.is_logical() {
        where_proven(left, op == BinOp::And, ctx)
    } else {
        Reading::Whole(ctx)
    }
}

/// The context each child of `expr`, read in `ctx`, is read in, in the order of
/// [`TypedExpr::children`]. A pass that rewrites a child asks before it rewrites any, so
/// a test it rewrites still proves what it proved for the operands after it.
pub(super) fn of_children<'c, 'a>(expr: &TypedExpr, ctx: &'c TypeCtx<'a>) -> Vec<Reading<'c, 'a>> {
    match &expr.kind {
        ExprKind::Binary { op, left, .. } => {
            vec![Reading::Whole(ctx), right_operand(*op, left, ctx)]
        }
        ExprKind::Conditional { condition, .. } => vec![
            Reading::Whole(ctx),
            where_proven(condition, true, ctx),
            where_proven(condition, false, ctx),
        ],
        ExprKind::NumberLit(_)
        | ExprKind::StringLit { .. }
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::NullLit
        | ExprKind::Ident(_)
        | ExprKind::Raw(_)
        | ExprKind::Unary { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::Call { .. }
        | ExprKind::BytesView { .. }
        | ExprKind::Checked { .. }
        | ExprKind::Total { .. }
        | ExprKind::Decimal { .. } => expr
            .children()
            .iter()
            .map(|_| Reading::Whole(ctx))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::forge::model::SceType;
    use crate::forge::narrowing::proves_written;
    use crate::forge::text_bound::{text_bound_of, TextBound};
    use crate::forge::types::{EnumScope, FuncSig};
    use crate::forge::value_path::Place;
    use crate::forge::value_type::{
        Bound, ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope,
        ValueType, WrittenType,
    };

    /// The cases of a union, each with the fields its record has.
    type Cases<'t> = [(&'t str, &'t [(&'t str, &'t str)])];

    /// Two cases that give each of their fields two types.
    const FACT: &Cases<'static> = &[
        (
            "count",
            &[
                ("size", "uint8"),
                ("note", "string[4]"),
                ("tags", "list<uint8>[3]"),
                ("part", "union:Shape"),
            ],
        ),
        (
            "label",
            &[
                ("size", "string[16]"),
                ("note", "string[9]"),
                ("tags", "list<string[4]>[3]"),
                ("part", "string[4]"),
            ],
        ),
    ];

    /// The cases of the part one case of a fact holds, itself a union of two that give
    /// one field two types.
    const SHAPE: &Cases<'static> = &[
        ("dot", &[("width", "uint8")]),
        ("line", &[("width", "string[4]")]),
    ];

    fn ty(written: &str) -> ValueType {
        WrittenType::read(written)
            .and_then(WrittenType::bounded)
            .unwrap_or_else(|refused| panic!("{written}: {refused:?}"))
    }

    /// The union `name` of `cases`, whose tag is `kind`, and whose records name their
    /// own types in `held`.
    fn union(name: &str, cases: &Cases<'_>, held: &TypeScope) -> ScopedUnion {
        let variants: Vec<ScopedVariant> = cases
            .iter()
            .zip(0..)
            .map(|((case, _), value)| ScopedVariant {
                name: case.to_string(),
                value,
            })
            .collect();
        let mut scope = TypeScope::default();
        scope.enums.insert(
            "Tag".to_string(),
            ScopedEnum {
                identity: format!("{name}_kind"),
                name: format!("{name}_kind"),
                variants: variants.clone(),
                underlying: SceType::Uint8,
                strict: true,
            },
        );
        for (case, fields) in cases {
            scope.records.insert(
                case.to_string(),
                ScopedRecord {
                    identity: case.to_string(),
                    name: case.to_string(),
                    fields: fields
                        .iter()
                        .map(|(id, of)| (id.to_string(), ty(of)))
                        .collect(),
                    scope: held.clone(),
                    ..ScopedRecord::default()
                },
            );
        }
        ScopedUnion {
            identity: name.to_string(),
            name: name.to_string(),
            tag: "kind".to_string(),
            tag_enum: "Tag".to_string(),
            cases: variants
                .into_iter()
                .map(|variant| ScopedCase {
                    record: Some(variant.name.clone()),
                    variant,
                })
                .collect(),
            scope,
        }
    }

    /// A machine that holds `fact`, a union of [`FACT`], names the enum of its tag
    /// `Kind` and the one of its part's `Form`, and calls `short`, whose one parameter is
    /// a text of at most 6 bytes.
    fn ctx() -> TypeCtx<'static> {
        let shape = union("shape", SHAPE, &TypeScope::default());
        let mut parts = TypeScope::default();
        parts.unions.insert("Shape".to_string(), shape.clone());
        let fact = union("fact", FACT, &parts);
        let mut ctx = TypeCtx::new();
        let mut scope = TypeScope::default();
        for (alias, of) in [("Kind", &fact), ("Form", &shape)] {
            let tag = of.scope.enums["Tag"].clone();
            let variants: Vec<String> = tag.variants.iter().map(|v| v.name.clone()).collect();
            ctx.insert_enum(
                alias,
                EnumScope {
                    variants: Box::leak(variants.into_boxed_slice()),
                    qualified_type: alias,
                    source_name: alias,
                    carrier: InferredType::Int {
                        signed: false,
                        bits: 8,
                    },
                    to_number: "to_number",
                    from_number: "from_number",
                    open: false,
                    names_roundings: false,
                },
            );
            scope.enums.insert(alias.to_string(), tag);
        }
        scope.unions.insert("Fact".to_string(), fact);
        let scope: &'static TypeScope = Box::leak(Box::new(scope));

        ctx.reject_unknown_callees = true;
        ctx.reject_unknown_identifiers = true;
        ctx.receives_failures = true;
        ctx.value_scope = Some(scope);
        ctx.insert_var("fact", InferredType::Unknown);
        ctx.insert_value(
            "fact",
            Place::of(ValueType::Union {
                alias: "Fact".to_string(),
            }),
        );
        let mut short = FuncSig::new(vec![InferredType::Str], InferredType::Bool);
        short.bounds = vec![Some(Bound::of(6))];
        ctx.insert_func("short", short);
        ctx
    }

    /// The type each read of the field `field` in `written` has, in the order written.
    fn types_of(field: &str, written: &str) -> Vec<InferredType> {
        fn walk(node: &TypedExpr, field: &str, found: &mut Vec<InferredType>) {
            if matches!(&node.kind, ExprKind::Member { property, .. } if property == field) {
                found.push(node.ty);
            }
            for child in node.children() {
                walk(child, field, found);
            }
        }
        let mut read = parse_to_ast(written).expect(written);
        infer_types(&mut read, &ctx());
        let mut found = Vec::new();
        walk(&read, field, &mut found);
        found
    }

    /// A field two cases give two types is of the one the expression proves where it is
    /// read, and of neither where it proves none. Turns red if `infer_types` reads an
    /// operand or a branch in the context of the whole.
    #[test]
    fn a_cases_field_has_the_type_of_the_case_the_expression_proves() {
        let number = InferredType::Int {
            signed: false,
            bits: 8,
        };
        for (field, written, typed) in [
            (
                "size",
                "fact.kind === Kind.count && fact.size > 3",
                vec![number],
            ),
            (
                "size",
                "fact.kind !== Kind.count && fact.size === 'x'",
                vec![InferredType::Str],
            ),
            (
                "size",
                "fact.kind !== Kind.count || fact.size > 3",
                vec![number],
            ),
            (
                "size",
                "fact.kind === Kind.count ? fact.size > 3 : fact.size === 'x'",
                vec![number, InferredType::Str],
            ),
            (
                "width",
                "fact.kind === Kind.count && fact.part.kind === Form.dot && fact.part.width > 3",
                vec![number],
            ),
            (
                "size",
                "fact.size === fact.size",
                vec![InferredType::Unknown; 2],
            ),
        ] {
            assert_eq!(types_of(field, written), typed, "{written}");
        }
    }

    /// A read under a test is judged alike where one expression holds both and where a
    /// block holds the read under the test: what the block refuses the expression
    /// refuses in the same words, and what it takes the expression takes. Turns red if a
    /// judge walks an operand or a branch in the context of the whole.
    #[test]
    fn a_read_is_judged_alike_inside_an_expression_and_under_a_block() {
        let ctx = ctx();
        let judged = |written: &str, ctx: &TypeCtx<'_>| {
            resolve(written, ctx)
                .map(|_| ())
                .map_err(|refusal| refusal.error.to_string())
        };
        for (case, read, refused) in [
            ("count", "fact.size > 3", None),
            ("count", "short(fact.note)", None),
            ("count", "len(fact.tags) > 0", None),
            ("count", "fact.tags[0] === 1", None),
            ("label", "fact.size === fact.note", None),
            ("label", "fact.tags[0] === 'a'", None),
            ("count", "fact.part.kind === Form.dot", None),
            ("count", "fact.size.of === 1", Some("fact.size")),
            ("label", "fact.size.of === 1", Some("fact.size")),
            ("label", "short(fact.note)", Some("string[9]")),
            ("count", "fact.tags === fact.tags", Some("as an operand")),
            ("label", "fact.tags === fact.tags", Some("as an operand")),
            ("count", "fact.part.width > 3", Some("fact.part.width")),
        ] {
            let test = format!("fact.kind === Kind.{case}");
            let within = ctx.proving(proves_written(&test, true));
            let under_a_block = judged(read, &within);
            match refused {
                None => assert_eq!(under_a_block, Ok(()), "{case}: {read}"),
                Some(why) => assert!(
                    under_a_block.as_ref().is_err_and(|said| said.contains(why)),
                    "{case}: {read}: {under_a_block:?}"
                ),
            }
            for whole in [
                format!("{test} && {read}"),
                format!("fact.kind !== Kind.{case} || {read}"),
                format!("{test} ? {read} : false"),
            ] {
                assert_eq!(judged(&whole, &ctx), under_a_block, "{whole}");
            }
        }
    }

    /// The text a branch gives is bounded by the case the condition proves. Turns red if
    /// `text_bound` asks for a branch's place in the context of the whole.
    #[test]
    fn a_branch_is_bounded_by_the_case_its_condition_proves() {
        let bound = |written: &str| text_bound_of(written, &ctx()).expect(written);
        assert_eq!(
            bound("fact.kind === Kind.count ? fact.note : 'x'"),
            TextBound::Bounded(4)
        );
        assert_eq!(
            bound("fact.kind === Kind.count ? fact.note : fact.note"),
            TextBound::Bounded(9)
        );
    }

    /// What is sized by the declared bound of a place is sized in a branch by the case its
    /// condition proves: the buffer of a C join, a Rust delay's, and the extent a C list
    /// is read within. The two cases of a fact bound `note` at 4 and at 9 and hold two
    /// lists in `tags`. Turns red if one of the three passes walks a branch in the context
    /// of the whole, where the place has no type and so no bound.
    #[test]
    fn a_branch_is_sized_by_the_case_its_condition_proves() {
        let joins = JoinBuffers::default();
        let mut ctx: TypeCtx<'_> = ctx();
        ctx.join_buffers = Some(&joins);
        let c = |written: &str, slot: InferredType| {
            ctx.open_statement();
            transpile_into(written, ExprTarget::C, &ctx, &HashMap::new(), slot)
                .unwrap_or_else(|refusal| panic!("{written}: {refusal:?}"))
        };
        for (case, buffer) in [("count", 6), ("label", 11)] {
            let joined = format!("fact.kind === Kind.{case} ? 'a' + fact.note : 'b'");
            let said = c(&joined, InferredType::Str);
            assert!(
                said.contains(&format!(
                    "SCE_FORGE_CONCAT(&sm->scratch.joined[0], {buffer}, "
                )),
                "{joined}: {said}"
            );
        }
        let read = "fact.kind === Kind.count ? fact.tags[5] : 0";
        let said = c(
            read,
            InferredType::Int {
                signed: false,
                bits: 8,
            },
        );
        assert!(
            said.contains("sce_forge_checked_held_index_from_i(&sce_failure_, 5, "),
            "{read}: {said}"
        );
        for (case, buffer) in [("count", 6), ("label", 11)] {
            let delay = format!("fact.kind === Kind.{case} ? fact.note + 'ms' : '0s'");
            let lent = transpile_into_lent(&delay, ExprTarget::Rust, &ctx, &HashMap::new())
                .unwrap_or_else(|refusal| panic!("{delay}: {refusal:?}"))
                .text;
            assert!(
                lent.contains(&format!("sce_delay_text!({buffer}, ")) && !lent.contains("format!"),
                "{delay}: {lent}"
            );
        }
    }

    /// Every machine reads the field of the case the same expression proves as it reads
    /// it under a block, through a union a case holds too. Turns red if a test of the
    /// tag is spelled for the target before the union is read, since the variant it
    /// names is then no longer told.
    #[test]
    fn a_machine_reads_the_field_of_the_case_the_expression_proves() {
        let ctx = ctx();
        for target in ExprTarget::ALL {
            let lowered = |written: &str, ctx: &TypeCtx<'_>| {
                transpile_into(written, target, ctx, &HashMap::new(), InferredType::Bool)
                    .unwrap_or_else(|refusal| panic!("{target:?}: {written}: {refusal:?}"))
            };
            for (test, read) in [
                ("fact.kind === Kind.count", "fact.size > 3"),
                (
                    "fact.kind === Kind.count && fact.part.kind === Form.dot",
                    "fact.part.width > 3",
                ),
            ] {
                let within = ctx.proving(proves_written(test, true));
                let alone = lowered(read, &within);
                let whole = lowered(&format!("{test} && {read}"), &ctx);
                assert!(whole.contains(&alone), "{target:?}: {whole} holds {alone}");
            }
        }
    }
}
