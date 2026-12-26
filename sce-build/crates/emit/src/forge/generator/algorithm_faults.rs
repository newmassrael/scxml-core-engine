// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a statement of an algorithm's body gets wrong, refused in one way.
//!
//! Every lane lowers a body's statements, and so does the Interpreter
//! ([`crate::forge::static_js_algorithm`]), and each meets the same faults where
//! it lowers: an append to a name that is no buffer, a value a buffer does not
//! take, a text past the bound of the field it is written to, a call of nothing
//! the document imports. The fault is the document's, whichever route meets it,
//! so its code, its words and its place in the document are built here, once.
//! What one language has no form for is no fault of the document, and is refused
//! by the route that lacks it (`generate/unsupported-feature`).

use super::*;
use crate::attribute_spelling::AttributeSpelling;
use crate::forge::algorithm_graph::Written;
use crate::forge::algorithm_union::AlgorithmUnions;
use crate::forge::error::{ExprError, ValidationError};
use crate::forge::expression_site::WrittenAt;
use crate::forge::types::{InferredType, TypeCtx};
use std::collections::HashMap;

/// Where the whole of `written` stands in the document.
fn whole<'a>((text, spelling): Written<'a>) -> WrittenAt<'a> {
    ExpressionSite::new(text, spelling).locate(Some(0..text.trim().len()))
}

/// `construct`, a form the language does not have, refused where `written`
/// stands.
fn no_form(construct: String, written: Written<'_>) -> ForgeError {
    let at = whole(written);
    at.place(
        ExprError::UnsupportedConstruct {
            construct,
            observed: at.observed(),
        }
        .into(),
    )
}

/// An `<sce:append>` whose `target` is none of `buffers`, the buffers the body
/// declares.
pub(crate) fn append_to_no_buffer<'b>(
    target: Written<'_>,
    buffers: impl Iterator<Item = &'b str>,
) -> ForgeError {
    let mut candidates: Vec<String> = buffers.map(str::to_string).collect();
    candidates.sort();
    whole(target).place(
        ValidationError::AlgorithmAppendTargetNotBuffer {
            target: target.0.to_string(),
            candidates,
        }
        .into(),
    )
}

/// Holds `value`, of the type `got`, to what the text buffer `target` is
/// appended with: a text, or an unsigned integer that names a code point
/// (docs/adr/0184, D3).
pub(crate) fn check_text_append(
    target: &str,
    got: InferredType,
    value: Written<'_>,
) -> Result<(), ForgeError> {
    if got == InferredType::Str || got.is_code_point() {
        return Ok(());
    }
    Err(append_of_another_type(
        target,
        &TEXT_BUFFER_TAKES,
        got,
        value,
    ))
}

/// Holds `value`, of the type `got`, to what the byte buffer `target` is
/// appended with: a byte string, a text whose UTF-8 bytes it is
/// (docs/adr/0187, D1), or one byte. A wider integer would silently truncate,
/// so it is refused, and the author narrows it explicitly; an untyped integer
/// literal is a byte.
pub(crate) fn check_byte_append(
    target: &str,
    got: InferredType,
    value: Written<'_>,
) -> Result<(), ForgeError> {
    let taken = match got {
        InferredType::Bytes | InferredType::Str | InferredType::UntypedInt => true,
        InferredType::Int { bits, .. } => bits <= 8,
        _ => false,
    };
    if taken {
        return Ok(());
    }
    Err(append_of_another_type(
        target,
        &BYTE_BUFFER_TAKES,
        got,
        value,
    ))
}

/// The append of `value`, of the type `got`, to the buffer `target`, which
/// takes a value of one of `takes`.
fn append_of_another_type(
    target: &str,
    takes: &[&str],
    got: InferredType,
    value: Written<'_>,
) -> ForgeError {
    let at = whole(value);
    at.place(
        ValidationError::AlgorithmAppendTypeMismatch {
            target: target.to_string(),
            takes: takes.iter().map(|ty| (*ty).to_string()).collect(),
            got: got.describe(),
            observed: at.observed(),
        }
        .into(),
    )
}

/// The name of the record `value` appends to a list of records of `alias`,
/// `held` the alias of the record that name holds: there is no record
/// expression, so any other value is refused (SCE_FORGE.md §4.12).
pub(crate) fn appended_record<'v>(
    alias: &str,
    held: Option<&str>,
    value: Written<'v>,
) -> Result<&'v str, ForgeError> {
    if held == Some(alias) {
        return Ok(value.0.trim());
    }
    Err(no_form(
        format!(
            "an append to a list<record:{alias}> of something other than a record:{alias} \
             parameter, local or foreach item (v1 appends a record by name)"
        ),
        value,
    ))
}

/// The name of the union `value` appends to a list of unions of `alias`: a
/// union of the list's own document, by the name of the parameter, local or
/// loop item that holds it, as a union is handed to a call (docs/adr/0099,
/// "Still open" item 2). Any other value is refused.
pub(crate) fn appended_union<'v>(
    alias: &str,
    unions: &AlgorithmUnions<'_>,
    value: Written<'v>,
) -> Result<&'v str, ForgeError> {
    let name = value.0.trim();
    let same_union = unions
        .alias_of(name)
        .and_then(|held| unions.union(held))
        .zip(unions.union(alias))
        .is_some_and(|(held, listed)| held.identity == listed.identity);
    if same_union {
        return Ok(name);
    }
    Err(no_form(
        format!(
            "an append to a list<union:{alias}> of something other than a union:{alias} \
             parameter, local or foreach item (a union is appended by the name that holds it)"
        ),
        value,
    ))
}

/// An `<sce:assign>` of a whole record: v1 updates one a field at a time
/// (SCE_FORGE.md §4.12), and has no record expression to assign from.
pub(crate) fn whole_record_assigned(target: Written<'_>) -> ForgeError {
    let name = target.0.trim();
    no_form(
        format!(
            "an assignment to the whole record `{name}` (v1 updates a record one field at a \
             time: `{name}.<field>`)"
        ),
        target,
    )
}

/// The refusal of `value`, which [`judge_text_write`] did not admit to the text
/// field `field` of a record.
pub(crate) fn text_refused(
    refusal: TextRefusal,
    field: &RecordField,
    value: Written<'_>,
) -> ForgeError {
    match refusal {
        TextRefusal::Unreadable(refusal) => ExpressionSite::new(value.0, value.1).place(refusal),
        TextRefusal::Shape(what) => no_form(
            format!(
                "{what} written to the string field `{}` ({TEXT_WRITE_SOURCES})",
                field.id
            ),
            value,
        ),
        TextRefusal::TooLong { held, what } => {
            let bound = field
                .max_size
                .expect("resolve_record refuses a string field with no bound");
            let at = whole(value);
            at.place(
                ExprError::TypeMismatch {
                    expected: format!(
                        "a string of at most {bound} UTF-8 bytes (the bound of `{}`)",
                        field.id
                    ),
                    got: format!("{what} of up to {held} bytes"),
                    observed: at.observed(),
                }
                .into(),
            )
        }
    }
}

/// An `<sce:foreach>` whose `source` is no sequence `ctx` declares and no
/// collection of `imports`.
pub(crate) fn walk_of_no_sequence(
    source: Written<'_>,
    ctx: &TypeCtx<'_>,
    imports: &[ImportContext],
) -> ForgeError {
    let mut candidates: Vec<String> = ctx
        .vars
        .iter()
        .filter(|(_, ty)| ty.is_walked())
        .map(|(name, _)| (*name).to_string())
        .collect();
    candidates.extend(
        imports
            .iter()
            .filter(|imp| imp.kind == "bounded-collection")
            .map(|imp| imp.alias.clone()),
    );
    candidates.sort();
    whole(source).place(
        ValidationError::AlgorithmForeachSourceNotIterable {
            src: source.0.to_string(),
            candidates,
        }
        .into(),
    )
}

/// A return of `value` from an algorithm that returns a record of `alias`,
/// which is returned by name or as the whole value of a call (SCE_FORGE.md
/// §4.12).
pub(crate) fn returned_no_record(alias: &str, value: Written<'_>) -> ForgeError {
    no_form(
        format!(
            "a record:{alias} return that is neither a record:{alias} parameter or local nor \
             the whole call of an algorithm that returns one (a record is returned by name or \
             as the value of a call)"
        ),
        value,
    )
}

/// A return of `value` from an algorithm that builds the text it returns in a
/// buffer (docs/adr/0184, D3), which `value` does not name.
pub(crate) fn returned_no_text_buffer(value: Written<'_>) -> ForgeError {
    no_form(
        "a string return that is not the text buffer the body builds (a body that builds its \
         text in a buffer returns the buffer, by name, from every return)"
            .to_string(),
        value,
    )
}

/// An `<sce:call>` as its document writes it.
#[derive(Clone, Copy)]
pub(crate) struct WrittenCall<'a> {
    pub target: Written<'a>,
    pub args: &'a [CallArg],
    /// Where `args` is written, the whole attribute: each argument holds where
    /// it is written inside it.
    pub args_spelling: Option<&'a AttributeSpelling>,
}

/// What `call` reaches: refused where its target names nothing the body may
/// call, or where it hands the target another number of arguments than it
/// takes. What the target names decides how many there are, so it is asked
/// first.
pub(super) fn called<'a>(
    call: WrittenCall<'a>,
    imports: &'a [ImportContext],
    receives_failures: bool,
) -> Result<CallTarget<'a>, ForgeError> {
    let (name, spelling) = call.target;
    let callee = resolve_call_target(
        name,
        &ExpressionSite::new(name, spelling),
        imports,
        receives_failures,
    )?;
    if call.args.len() != callee.arity() {
        // About the call's shape, so about `args` as a whole, or, with no
        // `args` written, about the call's target.
        return Err(WrittenAt::attribute(call.args_spelling.or(spelling)).place(
            ValidationError::AlgorithmCallArgCountMismatch {
                target: name.to_string(),
                actual: call.args.len(),
                expected: callee.arity(),
            }
            .into(),
        ));
    }
    Ok(callee)
}

/// What a route says of an argument as written, landing in the slot named,
/// whose lowering met a refusal: the document's own fault, for the caller to
/// place where the argument stands, or else that the route's language has no
/// lowering for what the document says rightly.
pub(super) type Refused<'f> =
    dyn Fn(&str, expr::Expected, expr::Refusal) -> Result<expr::Refusal, ForgeError> + 'f;

/// [`Refused`] of a lane, which places every refusal its lowering meets.
pub(super) fn own_fault(
    _: &str,
    _: expr::Expected,
    refusal: expr::Refusal,
) -> Result<expr::Refusal, ForgeError> {
    Ok(refusal)
}

/// Each argument of `call`, handed to `callee`, in `language`: a union by the
/// name that holds it, as the expression form hands it (docs/adr/0092, "Decided
/// while handing a union from one algorithm to another"), a list by the place
/// that holds it and a record's text by its field, each lent as the expression
/// form lends it, and any other value into the slot its parameter declares.
pub(super) fn handed(
    callee: &CallTarget<'_>,
    call: WrittenCall<'_>,
    language: ExprTarget,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
    refused: &Refused<'_>,
) -> Result<Vec<String>, ForgeError> {
    let target = call.target.0.trim();
    call.args
        .iter()
        .enumerate()
        .map(|(i, arg)| {
            let site = ExpressionSite::new(&arg.expr, arg.spelling.as_ref());
            if let Some(param) = callee.list_parameter(i) {
                return expr::transpile_list_argument(
                    &arg.expr, language, ctx, renames, target, param,
                )
                .map_err(|refusal| site.place(refusal));
            }
            if let Some(param) = callee.union_parameter(i) {
                return expr::transpile_union_argument(&arg.expr, language, ctx, target, param)
                    .map_err(|refusal| site.place(refusal));
            }
            let param = callee.parameter(i);
            expr::transpile_argument(&arg.expr, language, ctx, renames, param).map_err(|refusal| {
                match refused(&arg.expr, param, refusal) {
                    Ok(own) => site.place(own),
                    Err(lack) => lack,
                }
            })
        })
        .collect()
}

/// The algorithm `call` reaches and each argument it is handed, in `language`:
/// the statement judged and lowered as every lane judges and lowers it
/// ([`called`], [`handed`]), for the route that writes the call as an expression
/// of its own. `None` for a method of a bounded collection, which that route
/// spells or refuses itself.
pub(crate) fn algorithm_called<'a>(
    call: WrittenCall<'a>,
    imports: &'a [ImportContext],
    language: ExprTarget,
    ctx: &TypeCtx<'_>,
    renames: &HashMap<&str, &str>,
    refused: &Refused<'_>,
) -> Result<Option<(&'a ImportContext, Vec<String>)>, ForgeError> {
    let callee = called(call, imports, ctx.receives_failures)?;
    let args = handed(&callee, call, language, ctx, renames, refused)?;
    Ok(match callee {
        CallTarget::Algorithm(import) => Some((import, args)),
        CallTarget::CollectionMethod { .. } => None,
    })
}
