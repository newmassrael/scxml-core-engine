// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A page of a view, read by the machine that holds it (docs/adr/0194, D6):
//! `events.page(<the parameters>, after, limit)`, the whole `expr` of an
//! `<assign>` to a variable of the record the view's page is.
//!
//! `events` is the variable that holds the view, the values of its parameters
//! come in the order the view declares them, `after` is `null` or a place that
//! holds the record of the view's seek key, and `limit` is the most rows the
//! page shows. Every other read of a view without one value, whose viewer or
//! whose parameters make it many, is one a document cannot make
//! ([`misread`], `view/read-mismatch`): the certification of what leaves a
//! machine (`forge::view::flows`) refuses what no expression is judged for.
//!
//! What is asked of the text of an expression, and what of the view, is
//! answered here, for the judge (`forge::static_datamodel`), the certification
//! and the lowering (`forge::static_lowering`) alike.

use std::ops::Range;

use super::held::{ResolvedPage, ViewIdentity};
use crate::forge::expr::{parse_to_ast, ExprKind, TypedExpr};
use crate::forge::model::{EnumRef, SceType};
use crate::forge::value_type::{TypeIdentity, TypeScope, ValueType};
use crate::model::HeldView;

/// The method of a variable that holds a view that reads a page of it.
pub const PAGE: &str = "page";

/// A page of a view a document reads, as it is written.
#[derive(Debug, Clone)]
pub struct PageCall<'v> {
    /// The variable that holds the view.
    pub held: &'v HeldView,
    /// The bytes of the callee, `events.page`, in the trimmed expression.
    pub callee: Range<usize>,
    /// The bytes of each argument in the trimmed expression, in their order.
    pub args: Vec<Range<usize>>,
}

/// The view of `views` whose page the call `callee` reads, where it is one.
pub(super) fn page_of<'v>(callee: &TypedExpr, views: &'v [HeldView]) -> Option<&'v HeldView> {
    let ExprKind::Member { object, property } = &callee.kind else {
        return None;
    };
    let ExprKind::Ident(name) = &object.kind else {
        return None;
    };
    views
        .iter()
        .find(|held| property == PAGE && held.id == *name)
}

/// The page the whole of `expr` reads of a view of `views`; `None` for any
/// other expression, one that does not parse among them, which the judge of it
/// says.
pub fn whole_call<'v>(expr: &str, views: &'v [HeldView]) -> Option<PageCall<'v>> {
    if views.is_empty() {
        return None;
    }
    let ast = parse_to_ast(expr.trim()).ok()?;
    let ExprKind::Call { callee, args, .. } = &ast.kind else {
        return None;
    };
    Some(PageCall {
        held: page_of(callee, views)?,
        callee: callee.span.clone()?,
        args: args
            .iter()
            .map(|arg| arg.span.clone())
            .collect::<Option<_>>()?,
    })
}

/// A read of a view a document cannot make.
#[derive(Debug, Clone)]
pub struct Misread<'v> {
    pub held: &'v HeldView,
    /// The bytes of the read in the trimmed expression, where it has them.
    pub at: Option<Range<usize>>,
    pub reason: String,
}

/// The first read in `expr`, a value of any place but the one a page is taken
/// into whole ([`whole_call`]), of a view of `views` that a document cannot make
/// there: a page of one, and one without one value read as a value. A name for
/// which `bound` answers yes is another's, a loop's.
pub fn misread<'v>(
    expr: &str,
    views: &'v [HeldView],
    bound: &dyn Fn(&str) -> bool,
) -> Option<Misread<'v>> {
    if views.is_empty() {
        return None;
    }
    misread_in(&parse_to_ast(expr.trim()).ok()?, views, bound)
}

fn misread_in<'v>(
    node: &TypedExpr,
    views: &'v [HeldView],
    bound: &dyn Fn(&str) -> bool,
) -> Option<Misread<'v>> {
    if let ExprKind::Call { callee, .. } = &node.kind {
        if let Some(held) = page_of(callee, views).filter(|held| !bound(&held.id)) {
            return Some(Misread {
                held,
                at: node.span.clone(),
                reason: unpaged(held).unwrap_or_else(|| {
                    "a page is taken whole, as the `expr` of an <assign> to a variable of the \
                     view's page record"
                        .to_string()
                }),
            });
        }
    }
    if let ExprKind::Ident(name) = &node.kind {
        let read = views.iter().find(|held| held.id == *name && !bound(name));
        if let Some((held, reason)) = read.and_then(|held| Some((held, valueless(held)?))) {
            return Some(Misread {
                held,
                at: node.span.clone(),
                reason,
            });
        }
    }
    node.children()
        .into_iter()
        .find_map(|child| misread_in(child, views, bound))
}

/// Why the variable `held` is no value a document reads; `None` for one that
/// holds a view of one value, which every expression reads.
pub fn valueless(held: &HeldView) -> Option<String> {
    let view = held.resolved.as_ref()?;
    if view.viewer.is_some() {
        return Some(
            "the view has a viewer, whose value is one per viewer kept and read through a hold, \
             so no expression of the machine reads it (docs/adr/0151, D9)"
                .to_string(),
        );
    }
    view.parameters.then(|| {
        format!(
            "the view declares parameters, whose value is one per binding of them and read as \
             pages: write `{}.{PAGE}(<the parameters>, after, limit)`",
            held.id
        )
    })
}

/// Why a document reads no page of the view `held` holds; `None` for one it
/// does.
pub fn unpaged(held: &HeldView) -> Option<String> {
    let view = held.resolved.as_ref()?;
    if view.viewer.is_some() {
        return Some(
            "the view has a viewer, whose pages a host reads for the one who asks, so no \
             expression of the machine reads one (docs/adr/0151, D9)"
                .to_string(),
        );
    }
    view.page
        .is_none()
        .then(|| "the view declares no <sce:page>".to_string())
}

/// The type a machine whose aliases are `machine`'s holds a value of the
/// parameter of type `ty` in, which the view's document writes in `page`'s
/// scope. `Err` says why the machine holds none.
pub fn argument_type(
    ty: &ValueType,
    page: &ResolvedPage,
    machine: &TypeScope,
) -> Result<ValueType, String> {
    match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            let identity = ViewIdentity {
                machine,
                view: &page.scope,
            };
            machine
                .enums
                .keys()
                .find(|alias| identity.same_enum(alias, &reference.alias))
                .map(|alias| {
                    ValueType::Scalar(SceType::Enum(EnumRef {
                        alias: alias.clone(),
                    }))
                })
                .ok_or_else(|| {
                    format!(
                        "it is a value of `{ty}`, an enum the statechart imports under no alias"
                    )
                })
        }
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_) => Ok(ty.clone()),
        ValueType::Optional { elem } => match &**elem {
            ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Bytes { .. } => {
                Ok(ValueType::Optional {
                    elem: Box::new(argument_type(elem, page, machine)?),
                })
            }
            ValueType::Regexp { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => Err(unpassed(ty)),
        },
        ValueType::Regexp { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::Inductive { .. } => Err(unpassed(ty)),
    }
}

/// Why a parameter of type `ty` is given no value by an expression.
fn unpassed(ty: &ValueType) -> String {
    format!(
        "it is a value of `{ty}`, and a document gives a parameter a number, a truth value, a \
         text, a byte string or a value of an enum, or one that may be absent, or a JSON object \
         of no schema"
    )
}
