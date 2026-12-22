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
//!   (D4): the two places a record and a byte string are received whole;
//! * an encode writes a parameter or a local of the codec's own
//!   `record:<alias>`, named by its name (D2, D7): a record is no value of an
//!   expression, and what holds one is a name.
//!
//! A backend lowers the call only when it is listed in
//! [`crate::forge::codegen_matrix::CODEC_CALL_BACKENDS`]; every other, and the
//! Interpreter, refuses an algorithm that makes one by name
//! (`generate/unsupported-feature`) after this judgment and before the judges
//! that type the body. A statechart's call is refused by name where its
//! expression is judged ([`refuse_in_statechart`]) until its lowering lands (D7).
//!
//! A backend that lowers the call holds the value of a codec, `record:<alias>`,
//! in the type the codec's own unit declares (D1). What it holds so is said
//! here too ([`held_value`]), with the functions a body calls of it
//! ([`signatures`]) and the call as the backend's lowering reads it
//! ([`whole_call`]), so the judges that type the body and the backend that
//! renders it read one account of the call.

use std::collections::BTreeSet;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::codegen_matrix::CODEC_CALL_BACKENDS;
use crate::forge::error::{ExprError, ForgeError, GenerateError, Spanned, ValidationError};
use crate::forge::expr::{parse_to_ast, ExprKind, Refusal, TypedExpr};
use crate::forge::expression_site::{ExpressionSite, WrittenAt};
use crate::forge::generator::{ImportContext, RecordField};
use crate::forge::model::{
    AlgorithmBinding, AlgorithmModel, AlgorithmStmt, AlgorithmValueType, BitSize, CodecModel,
    EntryType, SceType,
};
use crate::forge::types::{FuncSig, InferredType};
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
        records: records(m),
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
/// any judge that types the body reads it. A backend that lowers one holds
/// the value of a codec whole, and refuses it as a part ([`held_whole`]).
pub(crate) fn reject_in_unsupported_lang(
    m: &AlgorithmModel,
    imports: &[ImportContext],
    lang: Language,
) -> Result<(), ForgeError> {
    let found = calls(m, imports)?;
    if CODEC_CALL_BACKENDS.contains(&lang) {
        return held_whole(m, imports);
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

/// The fields `record:<alias>` holds on `lang` (D1, D7), `codec` the codec an
/// algorithm imports under `alias`: each field of the codec, in the order its
/// unit declares them, typed as the codec types it. `Err` is the sentence the
/// backend refuses an algorithm that names the record by
/// ([`ImportContext::record_composed`]), where it renders the record, whether
/// or not the body calls the codec: a backend that holds the value of no codec
/// ([`record_unheld`]), or a codec whose value the backend does not hold yet.
///
/// A backend holds the value in the type the codec's own unit declares, and
/// builds, reads and writes it by its fields, so it holds a codec whose unit
/// type is its fields and nothing else: a positional codec whose every field
/// is a number or a `bool` of a size the field states itself, with no variant,
/// no flag input and no field a `sce:present-if` gates.
pub(crate) fn held_value(
    codec: &CodecModel,
    alias: &str,
    lang: Language,
) -> Result<Vec<RecordField>, String> {
    if !CODEC_CALL_BACKENDS.contains(&lang) {
        return Err(record_unheld(&codec.name, alias));
    }
    if let Some(why) = first_unheld(codec) {
        return Err(format!(
            "`record:{alias}` is the value of the codec `{}`, which {why}; an algorithm holds the \
             value of a codec whose every field is a number or a `bool` of a fixed size, a `vle` \
             or a `quic-varint`, and of no other codec yet (docs/adr/0205, D7)",
            codec.name
        ));
    }
    Ok(codec
        .fields
        .iter()
        .map(|field| RecordField {
            id: field.id.clone(),
            ty: EntryType::Scalar(field.sce_type.clone()),
            max_size: None,
            limit: None,
            swift_enum_unlowered: None,
        })
        .collect())
}

/// The first thing of `codec` that keeps its unit type from being its fields
/// and nothing else, each a number or a `bool` ([`held_value`]), as a refusal
/// says it of the codec; `None` for a codec whose value is held.
fn first_unheld(codec: &CodecModel) -> Option<String> {
    if !codec.encoding.is_positional() {
        return Some("is not laid out by position".to_string());
    }
    if codec.variant.is_some() {
        return Some("holds a variant".to_string());
    }
    if let Some(input) = codec.flag_inputs.first() {
        return Some(format!(
            "takes the flag input `{}` from the codec that holds it",
            input.name
        ));
    }
    if codec.fields.is_empty() {
        return Some("declares no field".to_string());
    }
    codec.fields.iter().find_map(|field| {
        let part = match &field.bit_size {
            BitSize::Repeat { .. } => Some("a list".to_string()),
            BitSize::TlvChain { .. } => Some("a chain".to_string()),
            BitSize::Embed => Some("an embedded codec".to_string()),
            BitSize::Tail | BitSize::LengthRef { .. } => Some(field.sce_type.as_attr()),
            BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                let scalar = field.sce_type.is_numeric() || field.sce_type == SceType::Bool;
                (!scalar).then(|| field.sce_type.as_attr())
            }
        };
        if let Some(part) = part {
            return Some(format!("declares the field `{}` as {part}", field.id));
        }
        field.present_if.as_ref().map(|_| {
            format!(
                "holds the field `{}` only where its `sce:present-if` says",
                field.id
            )
        })
    })
}

/// The decode and the encode of each codec of `imports` whose value the
/// backend at hand holds ([`held_value`]), as the functions a body calls:
/// `<alias>.decode`, a byte string to the codec's value, which can always
/// fail, and `<alias>.encode`, the value to its bytes, at most the codec's
/// most encoded bytes ([`most_encoded_bytes`]), which can fail where the codec
/// says (D2, D3). What the judges that type a body are taught the call by. A
/// codec whose value the backend does not hold has neither: an algorithm that
/// names its value is refused by name before any call of it is typed.
pub(crate) fn signatures(imports: &[ImportContext]) -> Vec<(String, FuncSig)> {
    let mut functions = Vec::new();
    for codec in imports.iter().filter(|import| is_codec(import)) {
        let Some(record) = codec.record.as_ref().filter(|record| record.codec_value) else {
            continue;
        };
        let value = InferredType::Record(record.id);
        functions.push((
            format!("{}.{}", codec.alias, method_name(Method::Decode)),
            FuncSig {
                may_fail: Method::Decode.may_fail(codec),
                ..FuncSig::new(vec![InferredType::Bytes], value)
            },
        ));
        functions.push((
            format!("{}.{}", codec.alias, method_name(Method::Encode)),
            FuncSig {
                may_fail: Method::Encode.may_fail(codec),
                ret_bound: most_encoded_bytes(codec),
                ..FuncSig::new(vec![value], InferredType::Bytes)
            },
        ));
    }
    functions
}

/// The most bytes an encode of `codec` writes (D2): the largest frame of the
/// codec, [`crate::forge::codec_size::largest_encoded_bytes`] as the import's
/// enrichment answered it ([`ImportContext::codec_largest_encoded_bytes`],
/// docs/adr/0065 §6 R9). A judge that proves an append of the call within its
/// buffer's bound trusts the number, so it is the one that refuses where it
/// cannot be sure. It is the frame as the language bounds it, which the
/// encode of every node stays within, and not the frame one deployment's
/// capacities leave a node ([`ImportContext::codec_largest_written_bytes`]):
/// an algorithm is a fact of the language, and the bound of a call in it is.
///
/// `None` for a codec with no largest frame: the call then states no bound on
/// what it answers, and an append of it is judged as one nothing bounds, which
/// stands only beside a failure `capacity-exceeded` the algorithm declares
/// (D4).
fn most_encoded_bytes(codec: &ImportContext) -> Option<u64> {
    codec
        .codec_largest_encoded_bytes
        .as_ref()
        .and_then(|largest| largest.as_ref().ok())
        .copied()
}

/// A parameter, a local or the return of an algorithm, as [`held_whole`]
/// reads it: how a refusal names it, its type, and where the type is written.
struct Slot<'m> {
    what: String,
    ty: &'m AlgorithmValueType,
    spelling: Option<&'m AttributeSpelling>,
}

/// The value of a codec a backend holds in an algorithm ([`held_value`])
/// stands whole: a parameter, a local or what the algorithm returns is of
/// `record:<alias>` itself. As a part of another value, the element of a
/// list, the present value of an optional one, a key or a value of a map, it
/// is refused by name where the type is written, since no backend holds a
/// value of a codec's own unit type inside another yet (D7).
fn held_whole(m: &AlgorithmModel, imports: &[ImportContext]) -> Result<(), ForgeError> {
    let held: Vec<&ImportContext> = imports
        .iter()
        .filter(|import| {
            is_codec(import)
                && import
                    .record
                    .as_ref()
                    .is_some_and(|record| record.codec_value)
        })
        .collect();
    if held.is_empty() {
        return Ok(());
    }
    let mut slots: Vec<Slot<'_>> = m
        .signature
        .params
        .iter()
        .map(|param| Slot {
            what: format!("the parameter `{}`", param.name),
            ty: &param.sce_type,
            spelling: param.type_spelling.as_ref(),
        })
        .collect();
    typed_locals(&m.body, &mut slots);
    if let Some(ty) = &m.signature.return_type {
        slots.push(Slot {
            what: "the return".to_string(),
            ty,
            spelling: None,
        });
    }
    for slot in slots {
        let Some(codec) = part_of(slot.ty, &held) else {
            continue;
        };
        let refusal = GenerateError::unsupported_at(
            format!(
                "algorithm '{}': {} is of type {}, which holds `record:{}`, the value of a \
                 codec, as a part of another value; an algorithm holds the value of a codec \
                 whole, as a parameter, a local or what it returns (docs/adr/0205, D7)",
                m.name,
                slot.what,
                slot.ty.as_attr(),
                codec.alias
            ),
            m.source_location.clone(),
        );
        return Err(WrittenAt::value(slot.spelling).place(refusal.into()));
    }
    Ok(())
}

/// The codec of `held` whose value `ty` holds as a part; `None` for a type
/// that is a record itself, and for one that names no value of them.
fn part_of<'i>(ty: &AlgorithmValueType, held: &[&'i ImportContext]) -> Option<&'i ImportContext> {
    if ty.record_alias().is_some() {
        return None;
    }
    let named = ty.record_aliases();
    held.iter()
        .copied()
        .find(|import| named.contains(&import.alias.as_str()))
}

/// Every local `body` declares with `<sce:var type>`, at any depth, a record
/// local aside, which is of `record:<alias>` itself.
fn typed_locals<'m>(body: &'m [AlgorithmStmt], out: &mut Vec<Slot<'m>>) {
    for stmt in body {
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type,
                type_spelling,
                ..
            } => out.push(Slot {
                what: format!("the local `{name}`"),
                ty: sce_type,
                spelling: type_spelling.as_ref(),
            }),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                typed_locals(then_body, out);
                if let Some(else_body) = else_body {
                    typed_locals(else_body, out);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                typed_locals(body, out);
            }
            _ => {}
        }
    }
}

/// A call of a codec that is the whole of an expression (D4), as a backend
/// that lowers it reads it ([`whole_call`]).
#[derive(Debug, Clone, Copy)]
pub(crate) enum WholeCall<'e> {
    /// `<alias>.decode(<bytes>)`, the init of a record local of the codec.
    Decode {
        /// The byte string read whole.
        bytes: Argument<'e>,
    },
    /// `<alias>.encode(<value>)`, the value appended to a byte buffer.
    Encode {
        /// The codec the call is of.
        codec: &'e ImportContext,
        /// The value written: a record of the codec, by the name that holds it.
        value: Argument<'e>,
        /// Whether the encode can fail (D3).
        may_fail: bool,
    },
}

/// The one argument of a call of a codec, as it is written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Argument<'e> {
    /// The argument's text.
    pub(crate) text: &'e str,
    /// Where it starts in the expression the call is the whole of, trimmed.
    at: usize,
}

impl Argument<'_> {
    /// `refusal` of the argument, raised at a range of its own text, as a
    /// refusal of the expression the call is the whole of: at that range of
    /// the expression, or at the whole argument where it names none.
    pub(crate) fn within(self, refusal: Refusal) -> Refusal {
        let span = match refusal.span {
            Some(span) => span.start + self.at..span.end + self.at,
            None => self.at..self.at + self.text.len(),
        };
        Spanned {
            error: refusal.error,
            span: Some(span),
        }
    }
}

/// `expr` when the whole of it is the decode or the encode of a codec of
/// `imports` with one argument: the call a backend lowers where the judgment
/// let it stand ([`check_algorithm`]). `None` for any other expression.
pub(crate) fn whole_call<'e>(expr: &'e str, imports: &'e [ImportContext]) -> Option<WholeCall<'e>> {
    let (alias, method, argument) = whole_member_call(expr)?;
    let codec = imports
        .iter()
        .find(|import| is_codec(import) && import.alias == alias)?;
    Some(match method {
        Method::Decode => WholeCall::Decode { bytes: argument },
        Method::Encode => WholeCall::Encode {
            codec,
            value: argument,
            may_fail: method.may_fail(codec),
        },
    })
}

/// `expr` when the whole of it is `<name>.decode(<argument>)` or
/// `<name>.encode(<argument>)`: the name, the method, and the argument as it
/// is written.
fn whole_member_call(expr: &str) -> Option<(String, Method, Argument<'_>)> {
    let written = expr.trim();
    let ast = parse_to_ast(written).ok()?;
    let (name, method, args) = member_call(&ast)?;
    let method = Method::named(method)?;
    let [argument] = args else {
        return None;
    };
    let span = argument.span.clone()?;
    let text = written.get(span.clone())?;
    Some((
        name.to_string(),
        method,
        Argument {
            text,
            at: span.start,
        },
    ))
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

/// Every parameter and local of `m` that holds a record, by name, with the
/// alias of its `record:<alias>`: what an encode writes (D2).
fn records(m: &AlgorithmModel) -> Vec<(&str, &str)> {
    let params = m.signature.params.iter().filter_map(|param| {
        param
            .sce_type
            .record_alias()
            .map(|alias| (param.name.as_str(), alias))
    });
    let locals = m
        .body_bindings()
        .into_iter()
        .filter_map(|binding| match binding {
            AlgorithmBinding::RecordLocal { name, alias } => Some((name, alias)),
            _ => None,
        });
    params.chain(locals).collect()
}

/// The walk of one algorithm's body ([`calls`]).
struct Walk<'m> {
    algorithm: &'m AlgorithmModel,
    imports: &'m [ImportContext],
    byte_buffers: Vec<&'m str>,
    /// Each parameter and local that holds a record, with its alias
    /// ([`records`]).
    records: Vec<(&'m str, &'m str)>,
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
        if method == Method::Encode && !self.holds(&args[0], alias) {
            return Err(site.place(refuse(&args[0], unwritten(alias))));
        }
        self.calls.push(CodecCall { written, at });
        args.iter()
            .try_for_each(|arg| self.node(arg, site, Place::Elsewhere))
    }

    /// Whether `argument` is the name of a parameter or a local of
    /// `record:<alias>`: the value an encode of the codec `alias` writes.
    fn holds(&self, argument: &TypedExpr, alias: &str) -> bool {
        let ExprKind::Ident(name) = &argument.kind else {
            return false;
        };
        self.records
            .iter()
            .any(|(held, of)| *held == name.as_str() && *of == alias)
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

/// Why the argument of `<alias>.encode` is no value the encode writes (D2).
fn unwritten(alias: &str) -> String {
    format!(
        "an argument of `{alias}.encode(…)` that is not the name of a parameter or a local of \
         record:{alias}: the encode writes the value such a name holds, \
         `{alias}.encode(value)` (docs/adr/0205, D2)"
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{CodecEncoding, CountRef, EnumRef, FlagInput, PresentIfPredicate};

    /// The codec a fixture's `<datamodel>` and root attributes `root` declare.
    fn codec(root: &str, datamodel: &str) -> CodecModel {
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                      sce:kind="codec" name="probe_frame" {root}><datamodel>{datamodel}</datamodel></scxml>"#
        );
        let label = crate::DocumentLabel {
            identifier: "probe_frame",
            diagnostic_label: ".scxml-fixture",
        };
        match crate::forge::parser::parse_forge(&xml, label) {
            Ok(Some(crate::forge::model::ForgeDocument::Codec(model))) => model,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    /// A kind, a count read as a `vle` and an offset read as a `quic-varint`.
    const NUMBERS: &str = r#"
        <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
        <sce:field id="count" sce:type="uint32" sce:byte="1" sce:bit-size="vle"/>
        <sce:field id="offset" sce:type="uint64" sce:byte="2" sce:bit-size="quic-varint"/>"#;

    /// D7: a backend that lowers the call holds the value of a codec of
    /// numbers as its fields, in the codec's order, each of the codec's type.
    /// Turns red where `held_value` holds no field, or types one otherwise.
    #[test]
    fn the_value_of_a_codec_of_numbers_is_its_fields() {
        let model = codec(r#"sce:encode-may-fail="true""#, NUMBERS);
        for lang in CODEC_CALL_BACKENDS {
            let fields = held_value(&model, "Frame", *lang).expect("a codec of numbers is held");
            let held: Vec<(&str, &EntryType)> = fields
                .iter()
                .map(|field| (field.id.as_str(), &field.ty))
                .collect();
            assert_eq!(
                held,
                vec![
                    ("kind", &EntryType::Scalar(SceType::Uint8)),
                    ("count", &EntryType::Scalar(SceType::Uint32)),
                    ("offset", &EntryType::Scalar(SceType::Uint64)),
                ],
                "{lang:?}"
            );
        }
    }

    /// D1: a backend that lowers no call of a codec holds no value of one, and
    /// says so by name. Turns red where `held_value` does not ask
    /// `CODEC_CALL_BACKENDS`.
    #[test]
    fn a_backend_that_lowers_no_call_holds_no_value_of_a_codec() {
        let model = codec("", NUMBERS);
        let unlisted: Vec<Language> = crate::forge::codegen_matrix::emitting_in_part(
            crate::forge::model::ForgeKind::Algorithm,
        )
        .filter(|lang| !CODEC_CALL_BACKENDS.contains(lang))
        .collect();
        assert!(!unlisted.is_empty(), "every backend lowers the call");
        for lang in unlisted {
            let why = held_value(&model, "Frame", lang).expect_err("the lane holds none");
            assert_eq!(why, record_unheld("probe_frame", "Frame"), "{lang:?}");
        }
    }

    /// D7: a codec whose unit type is more than its fields of numbers is no
    /// value a backend holds yet, and the refusal names what of it is not held.
    /// Turns red where `first_unheld` lets the named shape through.
    #[test]
    fn a_codec_that_holds_more_than_numbers_is_refused_by_what_it_holds() {
        let Some(lang) = CODEC_CALL_BACKENDS.first().copied() else {
            panic!("no backend lowers a call of a codec");
        };
        let said = |root: &str, datamodel: &str| {
            held_value(&codec(root, datamodel), "Frame", lang)
                .expect_err("the codec's value is not held")
        };
        let bytes = said(
            r#"sce:encode-may-fail="true""#,
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                          sce:length-field="len" sce:max-size="8"/>"#,
        );
        for piece in [
            "`record:Frame`",
            "the codec `probe_frame`",
            "declares the field `data` as bytes",
            "docs/adr/0205",
        ] {
            assert!(bytes.contains(piece), "the refusal says {piece}: {bytes}");
        }
        let tail = said(
            "",
            r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:field id="rest" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="16"/>"#,
        );
        assert!(
            tail.contains("declares the field `rest` as bytes"),
            "{tail}"
        );

        // Each other shape, set on the model of the codec of numbers.
        type Reshape = fn(&mut CodecModel);
        let reshaped: [(Reshape, &str); 7] = [
            (
                |model| model.encoding = CodecEncoding::Cbor,
                "is not laid out by position",
            ),
            (
                |model| {
                    model.flag_inputs.push(FlagInput {
                        name: "more".into(),
                        width: 1,
                    })
                },
                "takes the flag input `more`",
            ),
            (|model| model.fields.clear(), "declares no field"),
            (
                |model| model.fields[1].bit_size = BitSize::Embed,
                "declares the field `count` as an embedded codec",
            ),
            (
                |model| {
                    model.fields[1].bit_size = BitSize::Repeat {
                        count_ref: CountRef::UntilEof,
                    }
                },
                "declares the field `count` as a list",
            ),
            (
                |model| {
                    model.fields[0].sce_type = SceType::Enum(EnumRef {
                        alias: "Kind".into(),
                    })
                },
                "declares the field `kind` as enum:Kind",
            ),
            (
                |model| {
                    model.fields[2].present_if = Some(PresentIfPredicate {
                        scope: Default::default(),
                        field_id: "kind".into(),
                        flag_name: "more".into(),
                        entry_id: None,
                        entry_id_text: String::new(),
                        negate: false,
                        or_with: None,
                    })
                },
                "holds the field `offset` only where its `sce:present-if` says",
            ),
        ];
        for (reshape, piece) in reshaped {
            let mut model = codec("", NUMBERS);
            reshape(&mut model);
            let why = held_value(&model, "Frame", lang).expect_err("the codec's value is not held");
            assert!(why.contains(piece), "the refusal says {piece}: {why}");
        }
    }

    /// D4: the call a backend lowers is read off the whole of the expression,
    /// its argument as it is written and where. Turns red where
    /// `whole_member_call` reads a call below the top, or loses the place of
    /// the argument.
    #[test]
    fn a_whole_call_is_read_with_its_argument_as_written() {
        let (name, method, argument) =
            whole_member_call("  Frame.decode( raw )  ").expect("a decode of one argument");
        assert_eq!((name.as_str(), method), ("Frame", Method::Decode));
        assert_eq!((argument.text, argument.at), ("raw", 14));
        let (name, method, argument) =
            whole_member_call("Frame.encode(value)").expect("an encode of one argument");
        assert_eq!((name.as_str(), method), ("Frame", Method::Encode));
        assert_eq!((argument.text, argument.at), ("value", 13));
        for other in [
            "Frame.decode(a, b)",
            "Frame.decode()",
            "Frame.size(raw)",
            "len(Frame.decode(raw))",
            "Frame.decode(raw) + 1",
            "decode(raw)",
        ] {
            assert!(
                whole_member_call(other).is_none(),
                "`{other}` is no whole call of a codec"
            );
        }
    }

    /// A refusal of the argument is placed in the expression the call is the
    /// whole of: at its own range moved to where the argument starts, or at
    /// the whole argument where it names none. Turns red where `within` keeps
    /// the range it was handed.
    #[test]
    fn a_refusal_of_the_argument_is_placed_in_the_whole_expression() {
        let (_, _, argument) =
            whole_member_call("Frame.decode(raw + nope)").expect("a decode of one argument");
        let unknown = || ExprError::UnknownIdentifier {
            name: "nope".into(),
            candidates: Vec::new(),
        };
        assert_eq!(
            argument.within(unknown().at(Some(6..10))).span,
            Some(19..23)
        );
        assert_eq!(argument.within(unknown().at(None)).span, Some(13..23));
    }

    /// A codec written field by field: a `vle` and then two numbers of eight
    /// bytes, each `sce:byte` its place in the order. Its largest frame is the
    /// `vle`'s five bytes and eight and eight, twenty-one. The figure a buffer
    /// is sized by reads each `sce:byte` as the byte the field starts at, ends
    /// the two numbers at byte ten and adds the five, fifteen.
    const IN_TURN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="frame">
  <datamodel>
    <sce:field id="seq" sce:type="uint32" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="sent" sce:type="uint64" sce:byte="1" sce:bit-size="64"/>
    <sce:field id="acked" sce:type="uint64" sce:byte="2" sce:bit-size="64"/>
  </datamodel>
</scxml>
"#;

    /// The largest frame of [`IN_TURN`].
    const IN_TURN_LARGEST: u64 = 21;

    /// An algorithm that imports the codec of `frame.scxml` as `Frame` and
    /// writes a value of it.
    const WRITER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="write_frame" version="1.0">
  <sce:import kind="codec" src="frame.scxml" as="Frame"/>
  <sce:signature>
    <sce:param name="value" type="record:Frame"/>
    <sce:return type="bytes[64]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[64]"/>
    <sce:append target="out" expr="Frame.encode(value)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

    /// The imports of [`WRITER`] beside the codec document `codec`, read as
    /// a backend that lowers the call reads them before it types the body.
    fn imported(codec: &str) -> Vec<ImportContext> {
        let Some(lang) = CODEC_CALL_BACKENDS.first() else {
            panic!("no backend lowers a call of a codec");
        };
        let dir = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(dir.path().join("frame.scxml"), codec).expect("write the codec");
        let label = crate::DocumentLabel {
            identifier: "write_frame",
            diagnostic_label: "write_frame.scxml",
        };
        let parsed = match crate::forge::parser::parse_forge_with_imports(WRITER, label) {
            Ok(Some(parsed)) => parsed,
            Ok(None) => panic!("the writer is no forge document"),
            Err(located) => panic!("the writer does not parse: {:?}", located.error),
        };
        let options = crate::ForgeCompileOptions::default();
        let mut imports =
            match crate::forge::generator::resolve_imports(&parsed.imports, lang, &options) {
                Ok(imports) => imports,
                Err(refused) => panic!("the writer's imports have no identity: {refused:?}"),
            };
        if let Err(located) = crate::validate_and_enrich_imports(
            &mut imports,
            &parsed.imports,
            dir.path(),
            lang,
            &options,
            "write_frame.scxml",
        ) {
            panic!("the writer's imports are refused: {:?}", located.error);
        }
        imports
    }

    /// What the encode of the codec `Frame` of `imports` is typed as.
    fn encode_of(imports: &[ImportContext]) -> FuncSig {
        signatures(imports)
            .into_iter()
            .find_map(|(name, signature)| (name == "Frame.encode").then_some(signature))
            .expect("the encode of a codec whose value is held")
    }

    /// D2: an encode answers at most the largest frame of its codec, the
    /// number a judge that proves an append within its buffer's bound trusts:
    /// each field of a codec written field by field at its own width, whatever
    /// byte its `sce:byte` names. The frame this node's encode writes, which a
    /// buffer of the codec is reserved at, is that one size and no figure of
    /// its own. Turns red where `signatures` states no bound of the encode, and
    /// where a field written in turn is counted up to the byte it names.
    #[test]
    fn an_encode_answers_at_most_the_largest_frame_of_its_codec() {
        let imports = imported(IN_TURN);
        let written = imports
            .iter()
            .find(|import| import.alias == "Frame")
            .and_then(|codec| codec.codec_largest_written_bytes.clone());
        assert_eq!(
            written,
            Some(Ok(IN_TURN_LARGEST)),
            "a buffer of the codec is sized by the frame its encode writes"
        );
        assert_eq!(encode_of(&imports).ret_bound, Some(IN_TURN_LARGEST));
    }

    /// D4: the encode of a codec with no largest frame states no bound on what
    /// it answers, whatever this node's encode is measured to write, so an
    /// append of it is proved within no bound. Turns red where
    /// `most_encoded_bytes` answers a number for a codec whose largest frame
    /// is refused, or for one nothing measured.
    #[test]
    fn an_encode_of_a_codec_with_no_largest_frame_states_no_bound() {
        let mut imports = imported(IN_TURN);
        let unbounded = crate::forge::codec_size::Unbounded::Missing {
            subject: "field 'payload' (sce:bit-size=\"tail\")".to_string(),
            declaration: "sce:max-size",
        };
        for none in [Some(Err(unbounded)), None] {
            let codec = imports
                .iter_mut()
                .find(|import| import.alias == "Frame")
                .expect("the codec the writer imports");
            assert_eq!(
                codec.codec_largest_written_bytes,
                Some(Ok(IN_TURN_LARGEST)),
                "the frame this node writes is measured all the same"
            );
            codec.codec_largest_encoded_bytes = none;
            assert_eq!(encode_of(&imports).ret_bound, None);
        }
    }
}
