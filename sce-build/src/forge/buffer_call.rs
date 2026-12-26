// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A call of an imported algorithm that returns a text or a byte string, from
//! an algorithm's body (docs/adr/0210).
//!
//! `Callee(a, b)`, with `Callee` an imported algorithm that returns `bytes[M]`
//! or `string[M]`, is the value the callee builds from its arguments (D1). It
//! stands in one place, the whole `expr` of an `<sce:append>` whose target is
//! a buffer the body declares (D2): a byte string appended to a byte buffer, a
//! text to a text buffer, and a text to a byte buffer as its UTF-8 bytes
//! (docs/adr/0187, D1). That is the one place the language receives a byte
//! string or a text whole and keeps it, so the callee writes the value where
//! it stays and no frame holds it at its bound on the way (D8).
//!
//! This module is the one judgment of such a call, asked by every route before
//! any backend renders the body, so the verdict does not depend on the backend
//! that was asked for (D7):
//!
//! * a call anywhere else is refused where it is written, naming the call and
//!   the place it stands: an operand, an argument, a condition, the `init` of
//!   a local, the value of an `<sce:assign>` or of an `<sce:return>`, the
//!   element appended to a `list<T>`, and the statement `<sce:call>`, which
//!   would drop the value where it is made;
//! * a byte string appended to a text buffer is the type mismatch it is for
//!   any byte string (`algorithm/append-type-mismatch`);
//! * the call takes as many arguments as the callee declares parameters
//!   (`algorithm/call-arg-count-mismatch`);
//! * a callee that declares `may-fail` is called only from a body that
//!   declares it, the rule of every call of such an algorithm (D5).
//!
//! The bound of the value, `M`, rides with the import
//! ([`crate::forge::import_context::ImportContext::returned_buffer`]). The append is the append of
//! SCE_FORGE.md section 4.12 and keeps its capacity rule (D4): the room the
//! callee is handed is the smaller of `M` and what the buffer has left.
//!
//! A backend lowers the call only when it is listed in
//! [`crate::forge::codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS`]; every
//! other, and the Interpreter, refuses an algorithm that makes one by name
//! (`generate/unsupported-feature`) after this judgment and before the judges
//! that type the body.

use crate::forge::c11_results::TEXT_BUFFER_TAKES;
use crate::forge::import_context::ImportContext;
use std::ops::Range;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS;
use crate::forge::error::{ExprError, ForgeError, GenerateError, ValidationError};
use crate::forge::expr::{
    host_only_call, parse_to_ast, unreceived_failure_call, ExprKind, Refusal, TypedExpr,
};
use crate::forge::expression_site::{ExpressionSite, WrittenAt};

use crate::forge::model::{
    is_buffer_local, AlgorithmModel, AlgorithmSignature, AlgorithmStmt, AlgorithmValueType,
};
use crate::forge::types::InferredType;
use crate::language::Language;

/// The text or the byte string an imported algorithm returns, as a call of it
/// is judged and lowered by (docs/adr/0210, D4):
/// [`crate::forge::import_context::ImportContext::returned_buffer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnedBuffer {
    /// Whether the value is a text; a byte string otherwise.
    pub text: bool,
    /// The most bytes the value holds: the bound the return's type states, at
    /// the number the build gave its limit name.
    pub bound: u32,
    /// The return's type as the callee writes it, how a refusal names it.
    pub written: String,
}

impl ReturnedBuffer {
    /// What an algorithm of `signature` returns, when it returns a text, a
    /// regular expression or a byte string; `None` for every other return and for none.
    pub fn of(signature: &AlgorithmSignature) -> Option<Self> {
        let returned = signature.return_type.as_ref()?;
        let text = match returned {
            // A regular expression supplied at run time is written out as the
            // text it is held as (docs/adr/0149, D3).
            AlgorithmValueType::Text { .. } | AlgorithmValueType::Regexp { .. } => true,
            AlgorithmValueType::Bytes { .. } => false,
            _ => return None,
        };
        Some(Self {
            text,
            bound: signature.returns_max_size()?,
            written: returned.as_attr(),
        })
    }

    /// The value as a refusal names its kind.
    fn kind(&self) -> &'static str {
        if self.text {
            "a text"
        } else {
            "a byte string"
        }
    }
}

/// One argument of a call that is the whole of an expression ([`WholeCall`],
/// `forge::generator::WholeListCall`).
#[derive(Debug, Clone)]
pub struct WholeCallArgument {
    /// The argument as written.
    pub written: String,
    /// Where it stands in the expression, trimmed.
    at: Range<usize>,
}

impl WholeCallArgument {
    /// Each of `args`, the arguments of the call that is the whole of
    /// `expression`, trimmed. `None` where one has no place in it.
    pub fn each(expression: &str, args: &[TypedExpr]) -> Option<Vec<Self>> {
        args.iter()
            .map(|arg| {
                let at = arg.span.clone()?;
                Some(Self {
                    written: expression.get(at.clone())?.to_string(),
                    at,
                })
            })
            .collect()
    }

    /// `refusal`, raised while the argument alone was read, placed where the
    /// argument stands in the expression that holds the call.
    pub fn within(&self, mut refusal: Refusal) -> Refusal {
        refusal.span = Some(match refusal.span.take() {
            Some(span) => self.at.start + span.start..self.at.start + span.end,
            None => self.at.clone(),
        });
        refusal
    }
}

/// A call of an imported algorithm that returns a text or a byte string,
/// written as the whole of an expression: the callee, what it returns, and
/// each argument as written.
#[derive(Debug, Clone)]
pub struct WholeCall<'i> {
    pub imp: &'i ImportContext,
    pub returned: &'i ReturnedBuffer,
    pub args: Vec<WholeCallArgument>,
}

/// The call the expression `expr` is, when it is, whole, a call of an
/// imported algorithm that returns a text or a byte string; `None` for any
/// other expression. What the judgment admits as the value of an
/// `<sce:append>` to a buffer, and what a backend that lowers the call reads
/// there.
pub fn whole_call<'i>(expr: &str, imports: &'i [ImportContext]) -> Option<WholeCall<'i>> {
    let written = expr.trim();
    let ast = parse_to_ast(written).ok()?;
    let (alias, args) = named_call(&ast)?;
    let (imp, returned) = callee(imports, alias)?;
    Some(WholeCall {
        imp,
        returned,
        args: WholeCallArgument::each(written, args)?,
    })
}

/// The import `alias` names and what it returns, when it names a callable
/// algorithm that returns a text or a byte string.
fn callee<'i>(
    imports: &'i [ImportContext],
    alias: &str,
) -> Option<(&'i ImportContext, &'i ReturnedBuffer)> {
    let imp = imports
        .iter()
        .find(|imp| imp.alias == alias && imp.is_callable_algorithm())?;
    Some((imp, imp.returned_buffer.as_ref()?))
}

/// The name and the arguments of `node` when it is a call of a bare name,
/// `<name>(args)`.
fn named_call(node: &TypedExpr) -> Option<(&str, &[TypedExpr])> {
    let ExprKind::Call { callee, args, .. } = &node.kind else {
        return None;
    };
    let ExprKind::Ident(name) = &callee.kind else {
        return None;
    };
    Some((name.as_str(), args.as_slice()))
}

/// The kind of buffer an `<sce:append>` names, of the two a call's value is
/// appended to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Buffer {
    /// A `bytes[N]` local that states no `init`.
    Bytes,
    /// A text buffer, a `string[N]` local that states no `init`
    /// (docs/adr/0184, D3).
    Text,
}

/// Where an expression of a body stands: what a call may be the whole of (D2).
#[derive(Debug, Clone, Copy)]
enum Place<'m> {
    /// The value `<sce:append>` appends to the buffer `target`.
    Append { target: &'m str, buffer: Buffer },
    /// Anywhere else.
    Elsewhere,
}

/// One call an algorithm's body makes, as the judgment admitted it.
#[derive(Debug, Clone)]
struct BufferCall<'m> {
    /// The alias the call names its callee by.
    alias: String,
    /// What the callee returns, as a refusal names its kind.
    kind: &'static str,
    /// Where it is written.
    at: WrittenAt<'m>,
}

/// Every call of an algorithm that returns a text or a byte string the body of
/// `m` makes, in the order the body states them, each judged (D2 to D5); the
/// first that breaks a rule is refused where it is written. Empty for an
/// algorithm that imports no such algorithm.
fn calls<'m>(
    m: &'m AlgorithmModel,
    imports: &'m [ImportContext],
) -> Result<Vec<BufferCall<'m>>, ForgeError> {
    if !imports.iter().any(|imp| imp.returned_buffer.is_some()) {
        return Ok(Vec::new());
    }
    let mut buffers = Vec::new();
    declared_buffers(&m.body, &mut buffers);
    let mut walk = Walk {
        algorithm: m,
        imports,
        buffers,
        calls: Vec::new(),
    };
    walk.block(&m.body)?;
    Ok(walk.calls)
}

/// The judgment of every such call the body of `m` makes ([`calls`]): what
/// each route asks before the judges that type the body
/// ([`crate::forge::algorithm_judgement::judge_algorithm_body`]).
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    calls(m, imports).map(|_| ())
}

/// The algorithm `m`, judged ([`calls`]) and refused by name on `lang` when
/// its body makes such a call and `lang` does not lower one (D7), before any
/// judge that types the body reads it.
pub fn reject_in_unsupported_lang(
    m: &AlgorithmModel,
    imports: &[ImportContext],
    lang: Language,
) -> Result<(), ForgeError> {
    let found = calls(m, imports)?;
    if ALGORITHM_BUFFER_CALL_BACKENDS.contains(&lang) {
        return Ok(());
    }
    unlowered(
        m,
        found.first(),
        &format!("the {} lane", lang.canonical_name()),
    )
}

/// The algorithm `m`, judged ([`calls`]) and refused by name for the
/// Interpreter when its body makes such a call: its ECMAScript lowering
/// appends no value a call answers yet (D7).
pub fn reject_in_interpreter(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    let found = calls(m, imports)?;
    unlowered(m, found.first(), "the Interpreter")
}

/// The refusal of `m` by `lane`, which lowers no such call, placed at the
/// first one the body makes; nothing when it makes none.
fn unlowered(
    m: &AlgorithmModel,
    first: Option<&BufferCall<'_>>,
    lane: &str,
) -> Result<(), ForgeError> {
    let Some(call) = first else {
        return Ok(());
    };
    let served: Vec<&'static str> = ALGORITHM_BUFFER_CALL_BACKENDS
        .iter()
        .map(|candidate| candidate.canonical_name())
        .collect();
    let refusal = GenerateError::unsupported_at(
        format!(
            "algorithm '{}' appends {} `{}` returns, and {lane} does not lower a call of an \
             algorithm that returns a text or a byte string yet (docs/adr/0210, D7; lowered \
             for: {})",
            m.name,
            call.kind,
            call.alias,
            served.join(", ")
        ),
        m.source_location.clone(),
    );
    Err(call.at.place(refusal.into()))
}

/// Every byte buffer and text buffer `body` declares, at any depth, with its
/// kind: the buffers a call's value is appended to (D2). A `list<T>` buffer
/// takes an element and no call's value, so it is none of them.
fn declared_buffers<'m>(body: &'m [AlgorithmStmt], out: &mut Vec<(&'m str, Buffer)>) {
    for stmt in body {
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                ..
            } if is_buffer_local(sce_type, init.as_deref()) => match sce_type {
                AlgorithmValueType::Bytes { .. } => out.push((name.as_str(), Buffer::Bytes)),
                AlgorithmValueType::Text { .. } => out.push((name.as_str(), Buffer::Text)),
                _ => {}
            },
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                declared_buffers(then_body, out);
                if let Some(else_body) = else_body {
                    declared_buffers(else_body, out);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                declared_buffers(body, out);
            }
            _ => {}
        }
    }
}

/// The walk of one algorithm's body ([`calls`]).
struct Walk<'m> {
    algorithm: &'m AlgorithmModel,
    imports: &'m [ImportContext],
    buffers: Vec<(&'m str, Buffer)>,
    calls: Vec<BufferCall<'m>>,
}

impl<'m> Walk<'m> {
    fn block(&mut self, body: &'m [AlgorithmStmt]) -> Result<(), ForgeError> {
        body.iter().try_for_each(|stmt| self.statement(stmt))
    }

    fn statement(&mut self, stmt: &'m AlgorithmStmt) -> Result<(), ForgeError> {
        match stmt {
            AlgorithmStmt::Var {
                init: Some(init),
                init_spelling,
                ..
            } => self.expression(init, init_spelling.as_ref(), Place::Elsewhere),
            AlgorithmStmt::Var { init: None, .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { expr: None, .. } => Ok(()),
            AlgorithmStmt::RecordVar { fields, .. } | AlgorithmStmt::UnionVar { fields, .. } => {
                fields.iter().try_for_each(|field| {
                    self.expression(&field.expr, field.expr_spelling.as_ref(), Place::Elsewhere)
                })
            }
            AlgorithmStmt::RecordFromCall {
                init,
                init_spelling,
                ..
            }
            | AlgorithmStmt::UnionCopied {
                init,
                init_spelling,
                ..
            } => self.expression(init, init_spelling.as_ref(), Place::Elsewhere),
            AlgorithmStmt::Assign {
                expr,
                expr_spelling,
                ..
            }
            | AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } => self.expression(expr, expr_spelling.as_ref(), Place::Elsewhere),
            AlgorithmStmt::Append {
                target,
                expr,
                expr_spelling,
                ..
            } => {
                let target = target.trim();
                let place = self
                    .buffers
                    .iter()
                    .find(|(name, _)| *name == target)
                    .map_or(Place::Elsewhere, |&(_, buffer)| Place::Append {
                        target,
                        buffer,
                    });
                self.expression(expr, expr_spelling.as_ref(), place)
            }
            AlgorithmStmt::Put {
                key,
                key_spelling,
                expr,
                expr_spelling,
                ..
            } => {
                self.expression(key, key_spelling.as_ref(), Place::Elsewhere)?;
                match expr {
                    Some(expr) => self.expression(expr, expr_spelling.as_ref(), Place::Elsewhere),
                    None => Ok(()),
                }
            }
            AlgorithmStmt::Remove {
                key, key_spelling, ..
            } => self.expression(key, key_spelling.as_ref(), Place::Elsewhere),
            AlgorithmStmt::If {
                cond,
                cond_spelling,
                then_body,
                else_body,
                else_location: _,
            } => {
                self.expression(cond, cond_spelling.as_ref(), Place::Elsewhere)?;
                self.block(then_body)?;
                match else_body {
                    Some(else_body) => self.block(else_body),
                    None => Ok(()),
                }
            }
            AlgorithmStmt::While {
                cond,
                cond_spelling,
                body,
                ..
            } => {
                self.expression(cond, cond_spelling.as_ref(), Place::Elsewhere)?;
                self.block(body)
            }
            AlgorithmStmt::Foreach {
                source,
                source_spelling,
                body,
                ..
            } => {
                self.expression(source, source_spelling.as_ref(), Place::Elsewhere)?;
                self.block(body)
            }
            AlgorithmStmt::Call {
                target,
                target_spelling,
                args,
                ..
            } => {
                // A statement call answers nothing: the text or the byte
                // string would be dropped where it is made. The target names
                // the algorithm by its alias or as `alias.<its name>`.
                let target = target.trim();
                let (alias, name) = match target.split_once('.') {
                    Some((alias, name)) => (alias, Some(name)),
                    None => (target, None),
                };
                if let Some((imp, returned)) = callee(self.imports, alias) {
                    if name.is_none_or(|name| name == imp.document_name) {
                        return Err(WrittenAt::value(target_spelling.as_ref()).place(
                            ForgeError::Expression(ExprError::UnsupportedConstruct {
                                construct: misplaced(alias, returned),
                                observed: Some(target.to_string()),
                            }),
                        ));
                    }
                }
                args.iter().try_for_each(|arg| {
                    self.expression(&arg.expr, arg.spelling.as_ref(), Place::Elsewhere)
                })
            }
            AlgorithmStmt::Require {
                cond,
                cond_spelling,
            } => self.expression(cond, cond_spelling.as_ref(), Place::Elsewhere),
            // docs/adr/0165, amendment of 2026-12-22: the expressions of a
            // graph and the roots of a statement over one.
            AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => {
                crate::forge::algorithm_graph::expressions(stmt)
                    .into_iter()
                    .try_for_each(|(written, spelling)| {
                        self.expression(written, spelling, Place::Elsewhere)
                    })
            }
            // docs/adr/0209, D2: no written document holds a static statement.
            AlgorithmStmt::Static(_) => Ok(()),
        }
    }

    /// The expression `expr`, written at `spelling`, standing at `place`. An
    /// expression this pass cannot read is left to the passes that report it.
    fn expression(
        &mut self,
        expr: &'m str,
        spelling: Option<&'m AttributeSpelling>,
        place: Place<'m>,
    ) -> Result<(), ForgeError> {
        let Ok(ast) = parse_to_ast(expr) else {
            return Ok(());
        };
        let site = ExpressionSite::new(expr, spelling);
        self.node(&ast, &site, place)
    }

    /// `node` and every call below it; `place` is where `node` stands when it
    /// is the whole of its expression, and every node below it stands
    /// elsewhere.
    fn node(
        &mut self,
        node: &TypedExpr,
        site: &ExpressionSite<'m>,
        place: Place<'m>,
    ) -> Result<(), ForgeError> {
        let called = named_call(node).and_then(|(alias, args)| {
            callee(self.imports, alias).map(|(imp, returned)| (imp, returned, args))
        });
        let Some((imp, returned, args)) = called else {
            return node
                .children()
                .into_iter()
                .try_for_each(|child| self.node(child, site, Place::Elsewhere));
        };
        let alias = imp.alias.as_str();
        let Place::Append { target, buffer } = place else {
            return Err(site.place(refuse(node, misplaced(alias, returned))));
        };
        let at = site.locate(node.span.clone());
        // A text buffer holds UTF-8 because every append to it is a whole text
        // or one encoded scalar value (docs/adr/0184, D3): a byte string is no
        // text, from a call as from anywhere.
        if buffer == Buffer::Text && !returned.text {
            return Err(at.place(
                ValidationError::AlgorithmAppendTypeMismatch {
                    target: target.to_string(),
                    takes: TEXT_BUFFER_TAKES.iter().map(|t| t.to_string()).collect(),
                    got: InferredType::Bytes.describe(),
                    observed: at.observed(),
                }
                .into(),
            ));
        }
        // A slot no algorithm of this backend fills refuses the call as it
        // refuses every call of the callee (SCE_FORGE.md section 4.12, "Where a
        // list crosses").
        if let Some(slot) = imp
            .host_only
            .as_ref()
            .filter(|_| imp.record_slots.is_none())
        {
            return Err(at.place(host_only_call(alias, slot, at.observed()).into()));
        }
        let expected = imp.algorithm_arity();
        if args.len() != expected {
            return Err(at.place(
                ValidationError::AlgorithmCallArgCountMismatch {
                    target: alias.to_string(),
                    actual: args.len(),
                    expected,
                }
                .into(),
            ));
        }
        // A failure is no value (docs/adr/0099): it is the caller's own, which
        // only a body that declares `may-fail` hands on (D5).
        if imp.may_fail && !self.algorithm.signature.may_fail {
            return Err(at.place(unreceived_failure_call(alias, at.observed()).into()));
        }
        self.calls.push(BufferCall {
            alias: alias.to_string(),
            kind: returned.kind(),
            at,
        });
        args.iter()
            .try_for_each(|arg| self.node(arg, site, Place::Elsewhere))
    }
}

/// Why a call of `alias`, which returns `returned`, does not stand where it
/// is written (D2).
fn misplaced(alias: &str, returned: &ReturnedBuffer) -> String {
    let buffers = if returned.text {
        "a text buffer or a byte buffer"
    } else {
        "a byte buffer"
    };
    format!(
        "the call `{alias}(…)` of an algorithm that returns {} ({}): it stands only as the \
         whole value appended to {buffers}, `<sce:append target=\"buffer\" \
         expr=\"{alias}(…)\"/>`, where the callee writes it into the room the buffer has left \
         (docs/adr/0210, D2)",
        returned.kind(),
        returned.written
    )
}

/// A refusal placed on `node`.
fn refuse(node: &TypedExpr, what: String) -> Refusal {
    ExprError::UnsupportedConstruct {
        construct: what,
        observed: None,
    }
    .at(node.span.clone())
}
