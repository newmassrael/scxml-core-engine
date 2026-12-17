// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What stands where a `regexp[N]` is held: the one judge of a value stored into, handed to or
//! returned as a regular expression supplied at run time (docs/adr/0149, D3).
//!
//! Every lane holds a `regexp[N]` as it holds a `string[N]`, so its lowerings store, copy and
//! compare one as they do a text, and nothing in the stored bytes says they were checked. What
//! makes every value of the type an I-Regexp within `regexp_nfa_states` is that nothing else is
//! ever put there, which is decided here and nowhere else: a place of the type is given a value
//! by [`judge`], or not at all. A value of it is
//! - a string literal, which the build reads by RFC 9485's grammar and counts, as `regexp(t)` of
//!   a literal is;
//! - `regexp(t)`, which a run checks where it makes one;
//! - a place whose declared type is `regexp[M]` (a variable, an event's field, a field of a
//!   record, an algorithm's parameter or local), each of which was given a value by this rule or by
//!   a decode that checks one;
//! - a call of an algorithm that returns `regexp[M]`;
//! - a choice between two of these (`c ? a : b`, `a ?? b`), and `null` where the place may hold
//!   none;
//!
//! each of at most the bytes the place holds. Anything else, a text above all, is refused where it
//! is written, naming the ways one is given.

use crate::forge::error::ExprError;
use crate::forge::expr::{self, BinOp, ExprKind, Refusal, TypedExpr};
use crate::forge::text_bound::{text_bound, TextBound};
use crate::forge::types::{FuncSig, InferredType, TypeCtx};
use crate::forge::value_type::{bound_order, Bound, BoundOrder, TypeOf, ValueType};

/// The name an algorithm holds a regular expression under, a parameter or a local of
/// `regexp[N]` or `optional<regexp[N]>` ([`TypeCtx::regexps`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexpName {
    /// The most UTF-8 bytes it holds; `None` for a parameter that states no bound.
    pub max: Option<Bound>,
    /// Whether it may hold none.
    pub optional: bool,
}

impl RegexpName {
    /// The name of `ty`, whose outermost bound is `max` where it was taken out of the type (an
    /// algorithm's parameter); `None` for a type that is no regular expression.
    pub(crate) fn of(
        ty: &crate::forge::model::AlgorithmValueType,
        max: Option<&Bound>,
    ) -> Option<Self> {
        ty.is_regexp().then(|| RegexpName {
            max: max.or_else(|| ty.stated_outer_bound()).cloned(),
            optional: ty.optional_elem().is_some(),
        })
    }
}

/// Which slots of an algorithm's signature hold a regular expression, `regexp[N]` or
/// `optional<regexp[N]>`: what a caller reads beside the scalars its signature is typed by, where
/// one is the text it is held as. Every other callee has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegexpSlots {
    /// Whether each parameter takes one, by position: its argument is one by [`judge`].
    pub params: Vec<bool>,
    /// Whether the algorithm returns one, so that a call of it is one.
    pub returned: bool,
}

impl RegexpSlots {
    /// The slots of `signature`.
    pub(crate) fn of(signature: &crate::forge::model::AlgorithmSignature) -> Self {
        RegexpSlots {
            params: signature
                .params
                .iter()
                .map(|param| param.sce_type.is_regexp())
                .collect(),
            returned: signature
                .return_type
                .as_ref()
                .is_some_and(|ty| ty.is_regexp()),
        }
    }
}

/// A place that is given a regular expression.
#[derive(Debug, Clone)]
pub(crate) struct Held<'h> {
    /// The most UTF-8 bytes the place holds; `None` where it states no bound.
    pub max: Option<Bound>,
    /// Whether the place may hold none, `null`.
    pub optional: bool,
    /// What the place is, as a refusal names it: `the variable \`pattern\``.
    pub place: &'h str,
}

impl<'h> Held<'h> {
    /// The place `place`, declared `ty`; `None` for a type that is no regular expression.
    pub(crate) fn of_value(ty: &ValueType, place: &'h str) -> Option<Self> {
        regexp_of(ty).map(|(max, optional)| Held {
            max: Some(max.clone()),
            optional,
            place,
        })
    }

    /// The place `place` an algorithm's name `name` is.
    pub(crate) fn of_name(name: &RegexpName, place: &'h str) -> Self {
        Held {
            max: name.max.clone(),
            optional: name.optional,
            place,
        }
    }

    /// The type as a refusal spells it.
    fn spelled(&self) -> String {
        let present = match &self.max {
            Some(max) => format!("regexp{max}"),
            None => "regexp".to_string(),
        };
        if self.optional {
            format!("optional<{present}>")
        } else {
            present
        }
    }

    /// Whether a value of at most `bytes` fits the place.
    fn holds(&self, bytes: &Bound) -> bool {
        self.max
            .as_ref()
            .is_none_or(|max| bound_order(bytes, max, &|_| 1) == BoundOrder::Fits)
    }
}

/// The bound of the regular expression a place declared `ty` holds and whether it may hold none;
/// `None` for a type that is no regular expression.
pub(crate) fn regexp_of(ty: &ValueType) -> Option<(&Bound, bool)> {
    match ty {
        TypeOf::Regexp { max } => Some((max, false)),
        TypeOf::Optional { elem } => match &**elem {
            TypeOf::Regexp { max } => Some((max, true)),
            _ => None,
        },
        _ => None,
    }
}

/// [`judge`] of the expression `written`, read against `ctx` as every lowering reads it. A
/// refusal of the expression itself is the one that lowering raises too. Its range is a range of
/// `written.trim()`.
pub(crate) fn judge_written(
    written: &str,
    ctx: &TypeCtx<'_>,
    held: &Held<'_>,
) -> Result<(), Refusal> {
    let node = expr::resolve(written, ctx)?;
    judge(&node, ctx, held, written.trim())
}

/// `node`, typed against `ctx` and parsed from `source`, held to the rule of the place `held` (see
/// the head of this file).
pub(crate) fn judge(
    node: &TypedExpr,
    ctx: &TypeCtx<'_>,
    held: &Held<'_>,
    source: &str,
) -> Result<(), Refusal> {
    match &node.kind {
        ExprKind::StringLit { value } => {
            let bytes = Bound::of(u32::try_from(value.len()).unwrap_or(u32::MAX));
            if !held.holds(&bytes) {
                return Err(past_bound(node, held, &bytes, source));
            }
            expr::judge_regexp_text(value, node, source)
        }
        ExprKind::NullLit if held.optional => Ok(()),
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => {
            judge(consequent, ctx, held, source)?;
            judge(alternate, ctx, held, source)
        }
        ExprKind::Binary {
            op: BinOp::Coalesce,
            left,
            right,
        } => {
            let absent = Held {
                optional: true,
                ..held.clone()
            };
            judge(left, ctx, &absent, source)?;
            judge(right, ctx, held, source)
        }
        ExprKind::Call { callee, args, .. } if expr::is_regexp_made(callee) => match args.first() {
            // The text of it is the build's to check, as a literal written alone is.
            Some(text) if matches!(text.kind, ExprKind::StringLit { .. }) => {
                judge(text, ctx, held, source)
            }
            Some(text) => match text_bound(text, ctx) {
                TextBound::Bounded(bytes) => {
                    let bytes = Bound::of(u32::try_from(bytes).unwrap_or(u32::MAX));
                    if held.holds(&bytes) {
                        Ok(())
                    } else {
                        Err(past_bound(node, held, &bytes, source))
                    }
                }
                TextBound::Unbounded(_) if held.max.is_none() => Ok(()),
                TextBound::Unbounded(why) => Err(ExprError::UnsupportedConstruct {
                    construct: format!(
                        "`regexp(t)` of a text with no bound given to {}, a {}: a regular \
                         expression is held within the bytes its text can have (docs/adr/0149, \
                         D3), and {}",
                        held.place,
                        held.spelled(),
                        why.describe(source)
                    ),
                    observed: Some(why.subexpression(source).to_string()),
                }
                .at(why.span.clone())),
            },
            None => Err(no_regexp(node, held, source)),
        },
        ExprKind::Call { callee, .. } => match signature(callee, ctx) {
            Some(signature) if signature.regexps.returned => {
                if matches!(signature.ret, InferredType::Optional(_)) && !held.optional {
                    return Err(may_be_absent(node, held, source));
                }
                let bytes = signature
                    .ret_bound
                    .map(|bytes| Bound::of(u32::try_from(bytes).unwrap_or(u32::MAX)));
                fits(node, held, bytes, source)
            }
            _ => Err(no_regexp(node, held, source)),
        },
        _ => {
            let Some((max, optional)) =
                expr::place_path(node).and_then(|path| regexp_place(&path, ctx))
            else {
                return Err(no_regexp(node, held, source));
            };
            if optional && !held.optional {
                return Err(may_be_absent(node, held, source));
            }
            fits(node, held, max, source)
        }
    }
}

/// The most bytes of the regular expression the place `path` holds, and whether it may hold none:
/// the place's declared type ([`TypeCtx::declared_place`]), or the name of an algorithm's parameter
/// or local ([`TypeCtx::regexp_name`]). `None` for a place of
/// another type and a path that names none.
fn regexp_place(path: &str, ctx: &TypeCtx<'_>) -> Option<(Option<Bound>, bool)> {
    if let Some(place) = ctx.declared_place(path) {
        return regexp_of(&place.ty).map(|(max, optional)| (Some(max.clone()), optional));
    }
    ctx.regexp_name(path).map(|name| (name.max, name.optional))
}

/// The signature of `callee`, a bare name, where `ctx` registers one.
fn signature<'c>(callee: &TypedExpr, ctx: &'c TypeCtx<'_>) -> Option<&'c FuncSig> {
    match &callee.kind {
        ExprKind::Ident(name) => ctx.lookup_func(name),
        _ => None,
    }
}

/// `node`, a regular expression of at most `bytes`, held to the bound of `held`.
fn fits(
    node: &TypedExpr,
    held: &Held<'_>,
    bytes: Option<Bound>,
    source: &str,
) -> Result<(), Refusal> {
    match bytes {
        _ if held.max.is_none() => Ok(()),
        Some(bytes) if held.holds(&bytes) => Ok(()),
        Some(bytes) => Err(past_bound(node, held, &bytes, source)),
        None => Err(ExprError::TypeMismatch {
            expected: format!(
                "a regular expression of {}, a {},",
                held.place,
                held.spelled()
            ),
            got: format!(
                "`{}`, a regular expression of no bound the build knows,",
                observed(node, source)
            ),
            observed: Some(observed(node, source)),
        }
        .at(node.span.clone())),
    }
}

/// The text of `node` in `source`: the whole of it where the node records no range.
fn observed(node: &TypedExpr, source: &str) -> String {
    node.span
        .clone()
        .and_then(|span| source.get(span))
        .unwrap_or(source)
        .trim()
        .to_string()
}

/// The refusal of `node`, which can be `bytes` long, more than `held` holds.
fn past_bound(node: &TypedExpr, held: &Held<'_>, bytes: &Bound, source: &str) -> Refusal {
    ExprError::TypeMismatch {
        expected: format!(
            "a regular expression of {}, a {},",
            held.place,
            held.spelled()
        ),
        got: format!("`{}`, a regexp{bytes},", observed(node, source)),
        observed: Some(observed(node, source)),
    }
    .at(node.span.clone())
}

/// The refusal of `node`, which may be absent, where `held` always holds a value.
fn may_be_absent(node: &TypedExpr, held: &Held<'_>, source: &str) -> Refusal {
    ExprError::TypeMismatch {
        expected: format!(
            "a regular expression of {}, a {},",
            held.place,
            held.spelled()
        ),
        got: format!("`{}`, which may be absent,", observed(node, source)),
        observed: Some(observed(node, source)),
    }
    .at(node.span.clone())
}

/// The refusal of `node`, which nothing made a regular expression.
fn no_regexp(node: &TypedExpr, held: &Held<'_>, source: &str) -> Refusal {
    ExprError::UnsupportedConstruct {
        construct: format!(
            "a value no check made a regular expression, given to {}, a {}: one is given as a string \
             literal the build checks, as `regexp(t)`, or by a place or a call of an algorithm that \
             holds one (docs/adr/0149, D3)",
            held.place,
            held.spelled()
        ),
        observed: Some(observed(node, source)),
    }
    .at(node.span.clone())
}
