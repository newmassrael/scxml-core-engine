// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How an expression reads a JSON object of no schema (docs/adr/0163,
//! "Amendment (2026-12-25)", A3 and A6). It is held as its one canonical text
//! and is no text of the language, so an expression does three things with one
//! and no more:
//!
//! - `member(v, 'name')` answers the canonical text of the member of that name
//!   at the first level, `optional<string[B]>` for a `v` of `B` bytes, and
//!   never fails;
//! - `===` and `!==` between two compare the canonical texts, whatever the
//!   bounds of each, and an absent one as every optional value is compared
//!   (docs/adr/0055, section 2);
//! - an optional one is tested against `null`, and its `.value` read where a
//!   test proves it present.
//!
//! It is taken whole only by the statement that holds the expression, into a
//! place whose three bounds it fits.

use super::*;
use crate::forge::value_type::ValueType;

/// The name the vocabulary reads one member of a JSON object of no schema by
/// (A3): `member(v, 'name')`, the vocabulary's whatever the document declares,
/// as `matches` is.
pub(crate) const MEMBER_READ: &str = "member";

/// The parameters of `member(v, 'name')`: the object and the member's name.
pub(super) const MEMBER_PARAMS: [InferredType; 2] = [InferredType::JsonObject, InferredType::Str];

/// What `member(v, 'name')` answers: the member's canonical text, or no value
/// where the object has none of that name.
pub(super) const MEMBER_TEXT: InferredType = InferredType::Optional(OptionalElem::Str);

/// The forge runtime's reading of an optional object as its canonical text, by
/// which two optional objects are compared whatever the bounds of each.
const RUST_OPTIONAL_TEXT: &str = "sce_forge_runtime::json_object::text";

/// Whether `callee` names the read of a member.
pub(super) fn is_member_read(callee: &TypedExpr) -> bool {
    matches!(&callee.kind, ExprKind::Ident(name) if name == MEMBER_READ)
}

/// The most bytes of the text a call of `callee` with `args` answers, where it
/// is the read of a member: the bytes the object it reads holds at most, which
/// are the `B` of its declared type (A3). `None` for any other call.
pub(crate) fn member_bound(
    callee: &TypedExpr,
    args: &[TypedExpr],
    ctx: &TypeCtx<'_>,
) -> Option<u64> {
    if !is_member_read(callee) {
        return None;
    }
    let held = ctx.value_of(&place_path(args.first()?)?)?;
    Some(u64::from(held.ty.json_object()?.bytes.max))
}

/// Refuse a read of a member whose first argument is no JSON object of no schema
/// that is present, whose second is no text, or whose name is no string
/// literal: a document states each name it reads (A3), so the names a machine
/// reads are the document's.
pub(super) fn judge_member_read(
    callee: &TypedExpr,
    args: &[TypedExpr],
    source: &str,
) -> Result<(), Refusal> {
    judge_arguments(MEMBER_READ, &MEMBER_PARAMS, callee, args, source)?;
    let name = &args[1];
    if matches!(name.kind, ExprKind::StringLit { .. }) {
        return Ok(());
    }
    let observed = name
        .span
        .clone()
        .and_then(|span| source.get(span))
        .map(str::to_string);
    Err(ExprError::UnsupportedConstruct {
        construct: format!(
            "`{MEMBER_READ}` with the name `{}`, which is no string literal: a document states \
             the name of each member it reads (docs/adr/0163, \"Amendment (2026-12-25)\", A3)",
            observed.as_deref().unwrap_or_default()
        ),
        observed,
    }
    .at(name.span.clone()))
}

/// Whether `ty` is a JSON object of no schema, or an optional one.
fn is_object(ty: InferredType) -> bool {
    matches!(
        ty,
        InferredType::JsonObject | InferredType::Optional(OptionalElem::JsonObject)
    )
}

/// Whether `===` or `!==` of `left` and `right` compares two JSON objects of no
/// schema, each present or optional, so that each stands in it (A6). A test
/// against `null` compares none.
pub(super) fn compares_two(left: &TypedExpr, right: &TypedExpr) -> bool {
    is_object(left.ty) && is_object(right.ty)
}

/// How a value of `ty` is read, as the refusal of one as an operand says it,
/// where `ty` is a JSON object of no schema or an optional one; `None` for any
/// other.
pub(super) fn read_as(ty: &ValueType) -> Option<&'static str> {
    ty.json_object().map(|_| {
        "a JSON object of no schema is compared by `===` or `!==` with another, read by \
         `member(v, 'name')`, and taken whole only into a place whose three bounds it fits"
    })
}

/// `member(v, 'name')` on Rust: the runtime's read of the object, which answers
/// the member's text borrowed from the object's own, an `Option<&str>`, as an
/// expression reads every optional text ([`rust_optional::view`]).
pub(super) fn rust_member_read(args: &[TypedExpr]) -> Result<RustExpr, Refusal> {
    let [object, name] = args else {
        return Err(ExprError::ArgumentCount {
            callee: MEMBER_READ.to_string(),
            expected: MEMBER_PARAMS.len(),
            actual: args.len(),
        }
        .at(None));
    };
    Ok(emit_rust(object, InferredType::Unknown)?
        .method("member", vec![emit_rust(name, InferredType::Str)?]))
}

/// `left === right` (or `!==` where `equal` is false) of two JSON objects of no
/// schema on Rust, by their canonical texts. The two may be of different bounds,
/// which are two types there, so the texts are compared and not the values; and
/// where either may be absent both are read as optional texts, whose equality is
/// total. `None` for any other node.
pub(super) fn rust_equality(expr: &TypedExpr) -> Result<Option<RustExpr>, Refusal> {
    let ExprKind::Binary {
        op: op @ (BinOp::StrictEq | BinOp::StrictNeq),
        left,
        right,
    } = &expr.kind
    else {
        return Ok(None);
    };
    if !compares_two(left, right) {
        return Ok(None);
    }
    let optional = left.ty.is_optional() || right.ty.is_optional();
    let text = |side: &TypedExpr| -> Result<RustExpr, Refusal> {
        let held = emit_rust(side, InferredType::Unknown)?;
        Ok(match (side.ty.is_optional(), optional) {
            (true, _) => {
                RustExpr::path_call(RUST_OPTIONAL_TEXT, vec![held.prefixed(RustUnOp::Ref)])
            }
            (false, true) => rust_optional::present_expr(held.method("as_str", Vec::new())),
            (false, false) => held.method("as_str", Vec::new()),
        })
    };
    Ok(Some(rust_optional::equality(
        text(left)?,
        text(right)?,
        *op == BinOp::StrictEq,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::text_bound::{present_bound, TextBound};
    use crate::forge::value_path::Place;
    use crate::forge::value_type::WrittenType;

    /// The scope of a machine that holds two objects of different bounds, one
    /// that may be absent, a text and a number.
    fn scope() -> TypeCtx<'static> {
        let mut ctx = TypeCtx::new();
        ctx.reject_unknown_callees = true;
        for (name, ty) in [
            ("extra", "json_object[64, depth 4, members 8]"),
            ("small", "json_object[8, depth 1, members 2]"),
            ("last", "optional<json_object[32, depth 2, members 4]>"),
            ("kept", "optional<json_object[64, depth 4, members 8]>"),
            ("due", "string[16]"),
            ("count", "uint32"),
        ] {
            let ty = WrittenType::read(ty)
                .expect(ty)
                .bounded()
                .expect("every bound is stated");
            ctx.insert_var(name, InferredType::of_value(&ty));
            ctx.insert_value(name, Place::of(ty));
        }
        ctx
    }

    fn rust(text: &str) -> Result<String, Refusal> {
        transpile_typed(
            text,
            ExprTarget::Rust,
            &scope(),
            &HashMap::new(),
            InferredType::Unknown,
        )
    }

    /// A3: a member is read as its text borrowed from the object, an optional
    /// text, which the forms of every optional value read.
    #[test]
    fn a_member_is_read_as_an_optional_text() {
        for (text, spelled) in [
            ("member(extra, 'due')", "extra.member(\"due\")"),
            (
                "member(extra, 'due') === null",
                "extra.member(\"due\").is_none()",
            ),
            (
                "member(extra, 'due') === 'null'",
                "extra.member(\"due\") == Some(\"null\")",
            ),
            (
                "member(extra, 'state') !== '\"done\"'",
                "extra.member(\"state\") != Some(\"\\\"done\\\"\")",
            ),
            (
                "member(extra, 'due') ?? due",
                "match extra.member(\"due\") { Some(sce_present) => sce_present, None => &due[..] }",
            ),
            (
                "last !== null && member(last.value, 'due') === null",
                "last.is_some() && \
                 sce_forge_runtime::optional::proven_ref(&last).member(\"due\").is_none()",
            ),
        ] {
            assert_eq!(rust(text).expect(text), spelled, "{text}");
        }
    }

    /// A3: the text is of at most the bytes the object holds.
    #[test]
    fn a_members_text_is_bounded_by_its_object() {
        let ctx = scope();
        for (text, bytes) in [
            ("member(extra, 'due')", 64),
            ("member(small, 'due')", 8),
            ("member(last.value, 'due')", 32),
        ] {
            let mut read = parse_to_ast(text).expect(text);
            infer_types(&mut read, &ctx);
            assert_eq!(read.ty, MEMBER_TEXT, "{text}");
            assert!(
                matches!(present_bound(&read, &ctx), TextBound::Bounded(max) if max == bytes),
                "{text}"
            );
        }
    }

    /// A3: an object and a name the document states, or a refusal at what is
    /// neither.
    #[test]
    fn a_member_of_no_object_or_of_no_literal_name_is_refused() {
        let refused = |text: &str| rust(text).expect_err(text).error;
        for (text, got) in [
            ("member(due, 'due')", "string"),
            ("member(count, 'due')", "uint32"),
            (
                "member(last, 'due')",
                "optional<json_object>, which may be absent (read it with `.value` where a \
                 `!== null` test proves it present)",
            ),
        ] {
            match refused(text) {
                ExprError::TypeMismatch {
                    expected, got: is, ..
                } => {
                    assert_eq!(expected, "json_object", "{text}");
                    assert_eq!(is, got, "{text}");
                }
                other => panic!("{text}: {other:?}"),
            }
        }
        for text in ["member(extra)", "member(extra, 'due', 'x')"] {
            assert!(
                matches!(refused(text), ExprError::ArgumentCount { expected: 2, .. }),
                "{text}"
            );
        }
        let computed = refused("member(extra, due)").to_string();
        assert!(
            computed.contains("with the name `due`, which is no string literal"),
            "{computed}"
        );
    }

    /// A6: two objects are compared by their texts, whatever the bounds of each
    /// and whether each may be absent.
    #[test]
    fn two_objects_are_compared_by_their_texts() {
        for (text, spelled) in [
            ("extra === small", "extra.as_str() == small.as_str()"),
            ("extra !== small", "extra.as_str() != small.as_str()"),
            (
                "last === kept",
                "sce_forge_runtime::json_object::text(&last) == \
                 sce_forge_runtime::json_object::text(&kept)",
            ),
            (
                "extra === last",
                "Some(extra.as_str()) == sce_forge_runtime::json_object::text(&last)",
            ),
            (
                "last !== null && last.value === extra",
                "last.is_some() && \
                 sce_forge_runtime::optional::proven_ref(&last).as_str() == extra.as_str()",
            ),
            ("last === null", "last.is_none()"),
        ] {
            assert_eq!(rust(text).expect(text), spelled, "{text}");
        }
    }

    /// A6 and A7: no order, no text beside one, no part of an expression that
    /// makes one, and an absent one read nowhere.
    #[test]
    fn an_object_is_no_other_operand() {
        for text in [
            "extra < small",
            "extra === due",
            "due !== extra",
            "last === due",
            "extra + 'x'",
            "count > 0 ? extra : small",
            "last ?? extra",
            "len(extra)",
            "!extra",
        ] {
            let refused = rust(text).expect_err(text).error;
            assert!(
                matches!(
                    refused,
                    ExprError::UnsupportedConstruct { .. } | ExprError::TypeMismatch { .. }
                ),
                "{text}: {refused:?}"
            );
        }
        let ordered = rust("extra < small")
            .expect_err("no order")
            .error
            .to_string();
        assert!(
            ordered.contains("a value of `json_object[64, depth 4, members 8]`, as an operand")
                && ordered.contains("compared by `===` or `!==` with another"),
            "{ordered}"
        );
        assert!(matches!(
            rust("last.value === extra").expect_err("unproven").error,
            ExprError::OptionalReadUnproven {
                elem: OptionalElem::JsonObject,
                ..
            }
        ));
    }
}
