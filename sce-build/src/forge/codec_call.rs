// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A call of the decode or the encode of a codec a document imports, from an
//! algorithm's body or a statechart's expression (docs/adr/0205).
//!
//! `<sce:import kind="codec" as="Frame"/>` gives the body two calls:
//! `Frame.decode(b)` reads the byte string `b` whole into the codec's value, and
//! `Frame.encode(v)` writes the value `v` as the codec's bytes. Decode can always
//! fail; encode can fail exactly where the codec declares `sce:encode-may-fail`
//! (docs/adr/0065). This module is the one judgment of such a call, asked by every
//! route before any backend renders the body, so the verdict does not depend on
//! the backend that was asked for (D6):
//!
//! * the callee is `<alias>.decode` or `<alias>.encode` of a codec import, and
//!   takes one argument;
//! * a call that can fail stands only in an algorithm that declares
//!   `<sce:return may-fail="true">`, whose failure carries it to the caller
//!   (`algorithm/codec-call-without-may-fail`, D3);
//! * a decode is the whole `init` of a record local of the codec's own
//!   `record:<alias>`, and an encode the whole value appended to a byte buffer
//!   (D4): the two places a record and a byte string are received whole.
//!
//! A backend lowers the call only when it is listed in
//! [`crate::forge::codegen_matrix::CODEC_CALL_BACKENDS`]; every other, and the
//! Interpreter, refuses an algorithm that makes one by name
//! (`generate/unsupported-feature`) after this judgment and before the judges
//! that type the body. A statechart's call is refused by name where its
//! expression is judged ([`refuse_in_statechart`]) until its lowering lands (D7).

use std::collections::BTreeSet;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::codegen_matrix::CODEC_CALL_BACKENDS;
use crate::forge::error::{ExprError, ForgeError, GenerateError, ValidationError};
use crate::forge::expr::{parse_to_ast, ExprKind, Refusal, TypedExpr};
use crate::forge::expression_site::{ExpressionSite, WrittenAt};
use crate::forge::generator::ImportContext;
use crate::forge::model::{AlgorithmModel, AlgorithmStmt, AlgorithmValueType};
use crate::generator::Language;

/// The two calls a codec answers (D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    /// `<alias>.decode(bytes)`: the byte string read whole into the value.
    Decode,
    /// `<alias>.encode(value)`: the value written as the codec's bytes.
    Encode,
}

impl Method {
    /// The method a call names, when it is one of the two.
    fn named(name: &str) -> Option<Self> {
        match name {
            "decode" => Some(Self::Decode),
            "encode" => Some(Self::Encode),
            _ => None,
        }
    }

    /// Whether a call of this method of `codec` can fail (D3): a decode always
    /// can, since the bytes are the caller's; an encode where the codec declares
    /// `sce:encode-may-fail`, the one statement of its totality (docs/adr/0065).
    fn may_fail(self, codec: &ImportContext) -> bool {
        match self {
            Self::Decode => true,
            Self::Encode => codec
                .codec_model
                .as_ref()
                .is_some_and(|model| model.encode_may_fail),
        }
    }
}

/// Where an expression of a body stands: what a call of a codec may be the
/// whole of (D4).
#[derive(Debug, Clone, Copy)]
enum Place<'m> {
    /// The `init` of a record local of `record:<alias>`.
    RecordInit(&'m str),
    /// The value `<sce:append>` appends to a byte buffer.
    ByteAppend,
    /// Anywhere else.
    Elsewhere,
}

/// One call of a codec an algorithm's body makes, as the judgment admitted it.
#[derive(Debug, Clone)]
struct CodecCall<'m> {
    /// The call as `<alias>.<method>`, how a refusal names it.
    written: String,
    /// Where it is written.
    at: WrittenAt<'m>,
}

/// Every call of a codec the body of `m` makes, in the order the body states
/// them, each judged (D2 to D4); the first that breaks a rule is refused where
/// it is written. Empty for an algorithm that imports no codec.
fn calls<'m>(
    m: &'m AlgorithmModel,
    imports: &'m [ImportContext],
) -> Result<Vec<CodecCall<'m>>, ForgeError> {
    if !imports.iter().any(is_codec) {
        return Ok(Vec::new());
    }
    let mut buffers = Vec::new();
    byte_buffers(&m.body, &mut buffers);
    let mut walk = Walk {
        algorithm: m,
        imports,
        byte_buffers: buffers,
        calls: Vec::new(),
    };
    walk.block(&m.body)?;
    Ok(walk.calls)
}

/// The judgment of every call of a codec the body of `m` makes ([`calls`]):
/// what each route asks before the judges that type the body
/// ([`crate::judge_algorithm_body`]).
pub(crate) fn check_algorithm(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    calls(m, imports).map(|_| ())
}

/// The algorithm `m`, judged ([`calls`]) and refused by name on `lang` when
/// its body calls a codec and `lang` does not lower such a call (D6), before
/// any judge that types the body reads it.
pub(crate) fn reject_in_unsupported_lang(
    m: &AlgorithmModel,
    imports: &[ImportContext],
    lang: Language,
) -> Result<(), ForgeError> {
    let found = calls(m, imports)?;
    if CODEC_CALL_BACKENDS.contains(&lang) {
        return Ok(());
    }
    unlowered(
        m,
        found.first(),
        &format!("the {} lane", lang.canonical_name()),
    )
}

/// The algorithm `m`, judged ([`calls`]) and refused by name for the
/// Interpreter when its body calls a codec: its ECMAScript lowering calls none
/// yet (D7).
pub(crate) fn reject_in_interpreter(
    m: &AlgorithmModel,
    imports: &[ImportContext],
) -> Result<(), ForgeError> {
    let found = calls(m, imports)?;
    unlowered(m, found.first(), "the Interpreter")
}

/// The refusal of `m` by `lane`, which lowers no call of a codec, placed at
/// the first one the body makes; nothing when it makes none.
fn unlowered(
    m: &AlgorithmModel,
    first: Option<&CodecCall<'_>>,
    lane: &str,
) -> Result<(), ForgeError> {
    let Some(call) = first else {
        return Ok(());
    };
    let refusal = GenerateError::unsupported_at(
        format!(
            "algorithm '{}' calls `{}` of a codec it imports, and {lane} does not lower a call \
             of a codec in an algorithm yet (docs/adr/0205, D7; lowered for: {})",
            m.name,
            call.written,
            served()
        ),
        m.source_location.clone(),
    );
    Err(call.at.place(refusal.into()))
}

/// The backends [`CODEC_CALL_BACKENDS`] lists, as a refusal names them.
fn served() -> String {
    let served: Vec<&'static str> = CODEC_CALL_BACKENDS
        .iter()
        .map(|candidate| candidate.canonical_name())
        .collect();
    if served.is_empty() {
        "no backend".to_string()
    } else {
        served.join(", ")
    }
}

/// Why `record:<alias>`, the value of the codec `codec` an algorithm imports
/// under `alias` (D1), is no record the backend at hand holds in an algorithm:
/// the sentence the backend refuses an algorithm that names the record by
/// ([`ImportContext::record_composed`]), where it renders the record, whether or
/// not the body calls the codec.
pub(crate) fn record_unheld(codec: &str, alias: &str) -> String {
    format!(
        "`record:{alias}` is the value of the codec `{codec}`, which this backend does not \
         hold in an algorithm yet (docs/adr/0205, D7; held by: {})",
        served()
    )
}

/// A call of a codec in a statechart's expression `expr`, `codecs` the
/// aliases of the codecs the statechart imports: refused by name, on every
/// backend, since no backend lowers a statechart's call of a codec yet (D7). A
/// failure of one will raise `error.execution` and end the block it stands in,
/// as a failed call of an algorithm does, and that lowering is the step that
/// admits it.
pub(crate) fn refuse_in_statechart(expr: &str, codecs: &BTreeSet<String>) -> Result<(), Refusal> {
    if codecs.is_empty() {
        return Ok(());
    }
    let Ok(ast) = parse_to_ast(expr) else {
        return Ok(());
    };
    refuse_statechart_node(&ast, codecs)
}

fn refuse_statechart_node(node: &TypedExpr, codecs: &BTreeSet<String>) -> Result<(), Refusal> {
    if let Some((alias, method, _)) = member_call(node) {
        if codecs.contains(alias) {
            return Err(refuse(
                node,
                format!(
                    "the call `{alias}.{method}(…)` of the codec `{alias}`: no backend lowers a \
                     statechart's call of a codec yet (docs/adr/0205, D7; lowered for: no \
                     backend)"
                ),
            ));
        }
    }
    node.children()
        .into_iter()
        .try_for_each(|child| refuse_statechart_node(child, codecs))
}

/// Whether `import` is of a codec.
fn is_codec(import: &ImportContext) -> bool {
    import.kind == "codec"
}

/// The object, the method and the arguments of `node` when it is a call of a
/// method of a bare name, `<name>.<method>(args)`.
fn member_call(node: &TypedExpr) -> Option<(&str, &str, &[TypedExpr])> {
    let ExprKind::Call { callee, args, .. } = &node.kind else {
        return None;
    };
    let ExprKind::Member { object, property } = &callee.kind else {
        return None;
    };
    let ExprKind::Ident(name) = &object.kind else {
        return None;
    };
    Some((name.as_str(), property.as_str(), args.as_slice()))
}

/// Every byte buffer `body` declares, at any depth: a `bytes` local that
/// states no `init`, the one place an encode writes (D4).
fn byte_buffers<'m>(body: &'m [AlgorithmStmt], out: &mut Vec<&'m str>) {
    for stmt in body {
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type: AlgorithmValueType::Bytes { .. },
                init: None,
                ..
            } => out.push(name.as_str()),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                byte_buffers(then_body, out);
                if let Some(else_body) = else_body {
                    byte_buffers(else_body, out);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                byte_buffers(body, out);
            }
            _ => {}
        }
    }
}

/// The walk of one algorithm's body ([`calls`]).
struct Walk<'m> {
    algorithm: &'m AlgorithmModel,
    imports: &'m [ImportContext],
    byte_buffers: Vec<&'m str>,
    calls: Vec<CodecCall<'m>>,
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
                alias,
                init,
                init_spelling,
                ..
            } => self.expression(
                init,
                init_spelling.as_ref(),
                Place::RecordInit(alias.as_str()),
            ),
            AlgorithmStmt::UnionCopied {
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
                let place = if self.byte_buffers.contains(&target.trim()) {
                    Place::ByteAppend
                } else {
                    Place::Elsewhere
                };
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
                // A statement call answers nothing: a decode's value or an
                // encode's bytes would be dropped where they are made.
                let target = target.trim();
                if let Some((alias, method)) = target.split_once('.') {
                    if self.codec(alias).is_some() {
                        return Err(WrittenAt::value(target_spelling.as_ref()).place(
                            ForgeError::Expression(ExprError::UnsupportedConstruct {
                                construct: misplaced(alias, method),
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
        let of_codec = member_call(node).and_then(|(alias, method, args)| {
            self.codec(alias).map(|codec| (alias, method, args, codec))
        });
        let Some((alias, method, args, codec)) = of_codec else {
            return node
                .children()
                .into_iter()
                .try_for_each(|child| self.node(child, site, Place::Elsewhere));
        };
        let written = format!("{alias}.{method}");
        let at = site.locate(node.span.clone());
        let Some(method) = Method::named(method) else {
            return Err(site.place(refuse(node, misplaced(alias, method))));
        };
        if args.len() != 1 {
            return Err(at.place(
                ValidationError::AlgorithmCallArgCountMismatch {
                    target: written,
                    actual: args.len(),
                    expected: 1,
                }
                .into(),
            ));
        }
        if method.may_fail(codec) && !self.algorithm.signature.may_fail {
            return Err(at.place(
                ValidationError::AlgorithmCodecCallWithoutMayFail {
                    algorithm: self.algorithm.name.clone(),
                    call: written,
                }
                .into(),
            ));
        }
        let stands = match (method, place) {
            (Method::Decode, Place::RecordInit(record)) => record == alias,
            (Method::Encode, Place::ByteAppend) => true,
            (Method::Decode | Method::Encode, _) => false,
        };
        if !stands {
            return Err(site.place(refuse(node, misplaced(alias, method_name(method)))));
        }
        self.calls.push(CodecCall { written, at });
        args.iter()
            .try_for_each(|arg| self.node(arg, site, Place::Elsewhere))
    }

    /// The codec import `alias` names, when it names one.
    fn codec(&self, alias: &str) -> Option<&'m ImportContext> {
        self.imports
            .iter()
            .find(|import| is_codec(import) && import.alias == alias)
    }
}

/// How a call of `method` names it.
fn method_name(method: Method) -> &'static str {
    match method {
        Method::Decode => "decode",
        Method::Encode => "encode",
    }
}

/// Why a call of `<alias>.<method>` does not stand where it is written (D4).
fn misplaced(alias: &str, method: &str) -> String {
    match method {
        "decode" => format!(
            "the call `{alias}.decode(…)` stands only as the whole init of a record local of \
             record:{alias}, `<sce:var name=\"v\" type=\"record:{alias}\" \
             init=\"{alias}.decode(bytes)\"/>` (docs/adr/0205, D4)"
        ),
        "encode" => format!(
            "the call `{alias}.encode(…)` stands only as the whole value appended to a byte \
             buffer, `<sce:append target=\"buffer\" expr=\"{alias}.encode(value)\"/>` \
             (docs/adr/0205, D4)"
        ),
        other => format!(
            "the call `{alias}.{other}(…)`: a codec answers `{alias}.decode(bytes)` and \
             `{alias}.encode(value)`, and no other call (docs/adr/0205, D2)"
        ),
    }
}

/// A refusal placed on `node`.
fn refuse(node: &TypedExpr, what: String) -> Refusal {
    ExprError::UnsupportedConstruct {
        construct: what,
        observed: None,
    }
    .at(node.span.clone())
}
