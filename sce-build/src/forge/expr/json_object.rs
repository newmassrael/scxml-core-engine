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
//! The text of a member is compared with a string literal as any optional text is,
//! and a literal no member's text can be is refused where it is written
//! ([`reject_texts_of_no_member`]).
//!
//! It is taken whole only by the statement that holds the expression, into a
//! place whose three bounds it fits.

use super::*;
use crate::literal_escape::ecmascript_string_literal;

use crate::forge::value_type::ValueType;
use sce_json_text::object::{member, HeapRoom, Refusal as NotRead};

/// The name the vocabulary reads one member of a JSON object of no schema by
/// (A3): `member(v, 'name')`, the vocabulary's whatever the document declares,
/// as `matches` is.
pub const MEMBER_READ: &str = "member";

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

/// What a side of a comparison may be: a value one of its `??` or of its
/// conditionals gives, or the side itself.
enum Given<'e> {
    /// The text of a member, or no value.
    Member,
    /// The text of a string literal, and where the document writes it.
    Literal {
        text: &'e str,
        at: &'e Option<std::ops::Range<usize>>,
    },
    /// No value.
    Null,
    /// A value the document does not tell.
    Untold,
}

/// Each value `side` may be, in the order written, into `found`.
fn given_by<'e>(side: &'e TypedExpr, found: &mut Vec<Given<'e>>) {
    let given = match &side.kind {
        ExprKind::Binary {
            op: BinOp::Coalesce,
            left: first,
            right: second,
        }
        | ExprKind::Conditional {
            consequent: first,
            alternate: second,
            ..
        } => {
            given_by(first, found);
            given_by(second, found);
            return;
        }
        ExprKind::StringLit { value } => Given::Literal {
            text: value,
            at: &side.span,
        },
        ExprKind::NullLit => Given::Null,
        ExprKind::Call { callee, .. } if is_member_read(callee) => Given::Member,
        ExprKind::Call { .. }
        | ExprKind::NumberLit(_)
        | ExprKind::BytesLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::Ident(_)
        | ExprKind::Raw(_)
        | ExprKind::Binary { .. }
        | ExprKind::Unary { .. }
        | ExprKind::Member { .. }
        | ExprKind::Index { .. }
        | ExprKind::BytesView { .. }
        | ExprKind::Checked { .. }
        | ExprKind::Total { .. }
        | ExprKind::Decimal { .. } => Given::Untold,
    };
    found.push(given);
}

/// Refuse a string literal that `===` or `!==` compares with the text of a member
/// and that no member's text can be, since that text is canonical (A3): the
/// comparison would never hold, as one of `null` with a value that is never absent
/// would not, and is refused by the same code. The refusal names the literal that
/// was meant.
///
/// It is refused on either side, and where a `??` or a branch of a conditional
/// gives it. One the other side may be without a member's text, by a default it
/// writes itself (`(member(v, 'due') ?? 'none') === 'none'`) or by a value the
/// document does not tell, is left alone, since that comparison can hold.
pub(super) fn reject_texts_of_no_member(expr: &TypedExpr, source: &str) -> Result<(), Refusal> {
    if let ExprKind::Binary {
        op: BinOp::StrictEq | BinOp::StrictNeq,
        left,
        right,
    } = &expr.kind
    {
        let (mut on_left, mut on_right) = (Vec::new(), Vec::new());
        given_by(left, &mut on_left);
        given_by(right, &mut on_right);
        for (side, other) in [(&on_left, &on_right), (&on_right, &on_left)] {
            if !other.iter().any(|given| matches!(given, Given::Member)) {
                continue;
            }
            for given in side {
                let Given::Literal { text, at } = given else {
                    continue;
                };
                let may_be_it = other.iter().any(|given| match given {
                    Given::Member | Given::Null => false,
                    Given::Literal { text: beside, .. } => beside == text,
                    Given::Untold => true,
                });
                if !may_be_it {
                    judge_text(text, at, source)?;
                }
            }
        }
    }
    expr.children()
        .into_iter()
        .try_for_each(|child| reject_texts_of_no_member(child, source))
}

/// Refuse `text`, a string literal the document writes `at`, where it is the
/// canonical text of no JSON value. The message names the literal of the one it
/// spells another way, or, where it is no JSON text, of the string it is.
fn judge_text(
    text: &str,
    at: &Option<std::ops::Range<usize>>,
    source: &str,
) -> Result<(), Refusal> {
    let (why, meant) = match canonical(text) {
        Ok(held) if held == text => return Ok(()),
        Ok(held) => ("another spelling of a JSON value".to_string(), Some(held)),
        Err(NotRead::NotJson) => ("no JSON text".to_string(), canonical(&quoted(text)).ok()),
        Err(refused) => (format!("a JSON text that {refused}"), None),
    };
    let written = ecmascript_string_literal(text);
    Err(ExprError::TypeMismatch {
        expected: match meant {
            Some(meant) => format!("the canonical text `{}`", ecmascript_string_literal(&meant)),
            None => "the canonical text of a JSON value".to_string(),
        },
        got: format!("`{written}`, {why} and so the text of no member,"),
        observed: at
            .clone()
            .and_then(|span| source.get(span))
            .map(str::to_string),
    }
    .at(at.clone()))
}

/// The canonical text of the JSON value `text` says, or why it says none a member
/// holds: the text a machine reads of a member `text` is the value of, by the one
/// reader of the type, which every machine reads one by, at bounds no literal of a
/// document reaches.
fn canonical(text: &str) -> Result<String, NotRead> {
    const ANY: usize = usize::MAX;
    let object = format!("{{\"\":{text}}}");
    let mut room = HeapRoom::new(&object, ANY, ANY, ANY);
    let mut held = String::new();
    room.room()
        .read(&object)?
        .write(&mut held)
        .unwrap_or_else(|never| match never {});
    match member(&held, "") {
        // A text that goes on past its value (`1,"b":2`) gives the object more
        // than the one member.
        Some(value) if held.len() == value.len() + "{\"\":}".len() => Ok(value.to_string()),
        Some(_) | None => Err(NotRead::NotJson),
    }
}

/// The JSON string of `text`, written as every JSON text of SCE is.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    sce_json_text::write_quoted(&mut out, text).unwrap_or_else(|never| match never {});
    out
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

    /// A3: a literal no member's text can be is refused on either side of either
    /// comparison, and where a default or a branch gives it, naming the literal that
    /// was meant. Red if a comparison that never holds is read.
    #[test]
    fn a_literal_that_is_no_canonical_text_is_refused() {
        for (text, written, meant) in [
            // Another spelling of a number, and of a value with white space.
            ("member(extra, 'n') === '1.0'", "'1.0'", "'1'"),
            ("member(extra, 'n') !== '1e2'", "'1e2'", "'100'"),
            ("'1.0' === member(extra, 'n')", "'1.0'", "'1'"),
            ("'1.0' !== member(extra, 'n')", "'1.0'", "'1'"),
            ("member(extra, 'n') === ' 1'", "' 1'", "'1'"),
            // Members in another order.
            (
                r#"member(extra, 'at') === '{"b":1,"a":2}'"#,
                r#"'{"b":1,"a":2}'"#,
                r#"'{"a":2,"b":1}'"#,
            ),
            // An unquoted word, and the empty string.
            ("member(extra, 'state') === 'open'", "'open'", r#"'"open"'"#),
            ("member(extra, 'state') === ''", "''", r#"'""'"#),
            // What starts as a JSON value and goes on past it.
            (
                r#"member(extra, 'n') === '1,"b":2'"#,
                r#"'1,"b":2'"#,
                r#"'"1,\\"b\\":2"'"#,
            ),
            // One a default or a branch gives.
            (
                "member(extra, 'state') === (count > 0 ? '\"open\"' : 'closed')",
                "'closed'",
                r#"'"closed"'"#,
            ),
            (
                "(member(extra, 'state') ?? '\"closed\"') === 'open'",
                "'open'",
                r#"'"open"'"#,
            ),
            (
                "member(extra, 'state') === (member(small, 'state') ?? 'open')",
                "'open'",
                r#"'"open"'"#,
            ),
            // Inside a larger expression.
            (
                "count > 0 && member(extra, 'state') === 'open'",
                "'open'",
                r#"'"open"'"#,
            ),
        ] {
            let refused = resolve(text, &scope()).expect_err(text);
            let ExprError::TypeMismatch {
                expected, observed, ..
            } = &refused.error
            else {
                panic!("{text}: {refused:?}");
            };
            assert_eq!(*expected, format!("the canonical text `{meant}`"), "{text}");
            assert_eq!(observed.as_deref(), Some(written), "{text}");
        }
    }

    /// A3: a JSON text of a value no object holds has no canonical text to name, and
    /// the refusal says why.
    #[test]
    fn a_literal_of_a_value_no_object_holds_says_why() {
        for (text, why) in [
            (
                "member(extra, 'n') === '1e9999999999'",
                "a JSON text that holds a number whose exponent is past 999999999 either way",
            ),
            (
                r#"member(extra, 's') === '"\\u0000"'"#,
                "a JSON text that holds a text with U+0000",
            ),
        ] {
            let refused = resolve(text, &scope()).expect_err(text).error.to_string();
            assert!(refused.contains(why), "{text}: {refused}");
            assert!(
                refused.contains("where the canonical text of a JSON value is expected"),
                "{text}: {refused}"
            );
        }
    }

    /// A3: a canonical literal is compared, and so is one the other side can be
    /// without a member's text. Red if a comparison that can hold is refused.
    #[test]
    fn a_comparison_that_can_hold_is_read() {
        for text in [
            "member(extra, 'n') === '1'",
            "'100' !== member(extra, 'n')",
            r#"member(extra, 'at') === '{"a":2,"b":1}'"#,
            r#"member(extra, 'state') === '"open"'"#,
            r#"member(extra, 'state') === '""'"#,
            "member(extra, 'state') === 'null'",
            "member(extra, 'state') === 'true'",
            // A variable, whose value nobody knows.
            "member(extra, 'state') === due",
            "(member(extra, 'state') ?? due) === 'open'",
            // A default of the document's own.
            "(member(extra, 'state') ?? 'none') === 'none'",
            // No member's text.
            "due === 'open'",
        ] {
            if let Err(refused) = resolve(text, &scope()) {
                panic!("{text}: {refused:?}");
            }
        }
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
