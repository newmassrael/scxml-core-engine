// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The names an algorithm's body calls and reads (docs/SCE_ACCEPTED_SUBSET.md
//! section 3.4.1), judged before any rule of a type and before any backend reads
//! the body.
//!
//! A name nothing declares is the document's own fault on every backend. It has no
//! type, so a rule of types that is asked first says the type is wrong: an
//! `<sce:append expr="thirded(n)"/>` was refused as a value of an unknown type.
//! And a backend that lowers less than the others, asked first, says what it does
//! not lower, which leaves the author to change the backend and meet the name on
//! the next one. Every lowering refuses the same names where it reads an expression
//! ([`crate::forge::expr`]), by the same rule; what this adds is that nothing
//! else of the body is judged before them.
//!
//! Three names of a body are judged where they are read, since each names a place
//! and no value: the target a statement writes, the source a `<sce:foreach>` walks,
//! and what a graph and a statement over one read, whose expressions stand in the
//! scope of an entry ([`crate::forge::algorithm_graph`]).

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::ForgeError;
use crate::forge::expr::judge_names;
use crate::forge::expression_site::ExpressionSite;
use crate::forge::model::AlgorithmStmt;
use crate::forge::types::TypeCtx;

/// Whether what an `<sce:call>` names is something the document can call, its
/// `target` as written and where it is: the refusal of one that is not.
pub(crate) type JudgeCallee<'j> = dyn Fn(&str, &ExpressionSite<'_>) -> Result<(), ForgeError> + 'j;

/// Every name `body` calls and reads held to `ctx`, the scope its expressions
/// are lowered in, and every `<sce:call>`'s target to `callee`: the refusal of the
/// first, in the order the body is written, that nothing declares.
pub(crate) fn check(
    body: &[AlgorithmStmt],
    ctx: &TypeCtx<'_>,
    callee: &JudgeCallee<'_>,
) -> Result<(), ForgeError> {
    body.iter()
        .try_for_each(|stmt| statement(stmt, ctx, callee))
}

fn statement(
    stmt: &AlgorithmStmt,
    ctx: &TypeCtx<'_>,
    callee: &JudgeCallee<'_>,
) -> Result<(), ForgeError> {
    let read = |expr: &str, spelling: Option<&AttributeSpelling>| -> Result<(), ForgeError> {
        judge_names(expr, ctx).map_err(|refusal| ExpressionSite::new(expr, spelling).place(refusal))
    };
    match stmt {
        AlgorithmStmt::Var {
            init: Some(init),
            init_spelling,
            ..
        } => read(init, init_spelling.as_ref()),
        AlgorithmStmt::Var { init: None, .. } => Ok(()),
        AlgorithmStmt::RecordVar { fields, .. } | AlgorithmStmt::UnionVar { fields, .. } => fields
            .iter()
            .try_for_each(|field| read(&field.expr, field.expr_spelling.as_ref())),
        AlgorithmStmt::RecordFromCall {
            init,
            init_spelling,
            ..
        }
        | AlgorithmStmt::UnionCopied {
            init,
            init_spelling,
            ..
        } => read(init, init_spelling.as_ref()),
        AlgorithmStmt::Assign {
            expr,
            expr_spelling,
            ..
        }
        | AlgorithmStmt::Append {
            expr,
            expr_spelling,
            ..
        } => read(expr, expr_spelling.as_ref()),
        AlgorithmStmt::Put {
            key,
            key_spelling,
            expr,
            expr_spelling,
            ..
        } => {
            read(key, key_spelling.as_ref())?;
            match expr {
                Some(expr) => read(expr, expr_spelling.as_ref()),
                None => Ok(()),
            }
        }
        AlgorithmStmt::Remove {
            key, key_spelling, ..
        } => read(key, key_spelling.as_ref()),
        AlgorithmStmt::Clear { .. } => Ok(()),
        AlgorithmStmt::If {
            cond,
            cond_spelling,
            then_body,
            else_body,
            else_location: _,
        } => {
            read(cond, cond_spelling.as_ref())?;
            check(then_body, ctx, callee)?;
            check(else_body.as_deref().unwrap_or_default(), ctx, callee)
        }
        AlgorithmStmt::While {
            cond,
            cond_spelling,
            body,
            ..
        } => {
            read(cond, cond_spelling.as_ref())?;
            check(body, ctx, callee)
        }
        AlgorithmStmt::Foreach { body, .. } => check(body, ctx, callee),
        AlgorithmStmt::Return {
            expr: Some(expr),
            expr_spelling,
        } => read(expr, expr_spelling.as_ref()),
        AlgorithmStmt::Return { expr: None, .. } => Ok(()),
        AlgorithmStmt::Call {
            target,
            target_spelling,
            args,
            ..
        } => {
            callee(
                target,
                &ExpressionSite::new(target, target_spelling.as_ref()),
            )?;
            args.iter()
                .try_for_each(|arg| read(&arg.expr, arg.spelling.as_ref()))
        }
        AlgorithmStmt::Require {
            cond,
            cond_spelling,
        } => read(cond, cond_spelling.as_ref()),
        AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => Ok(()),
        // docs/adr/0209, D2: no written document holds a static statement.
        AlgorithmStmt::Static(_) => Ok(()),
    }
}
