// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An imported algorithm, lowered to the ECMAScript function a lowered
//! `sce-static` document calls (docs/SCE_ACCEPTED_SUBSET.md §2.15,
//! [`crate::forge::static_js`]).
//!
//! A `sce-static` statechart calls an algorithm from a guard or an assignment,
//! and a generated machine reaches it where the algorithm's own generation put
//! it. The Interpreter has no generated unit to link, so the function travels
//! in the lowered document, installed by the same `<data>` that installs the
//! runtime library, and is called as `$SceStatic.algorithms.<name>`.
//!
//! ⚠ One rule for what a body means: its expressions go through the forge
//! expression lowerer against the typing every backend uses
//! ([`AlgorithmTypes`]), so a name, an operand type and a checked integer
//! operation are judged here exactly as they are for Kotlin. What this module
//! owns is the statement shapes, and it refuses, by name, every statement and
//! every signature it does not yet spell.
//!
//! ⚠ Two refusals that must not be taken for one another. What a document gets
//! wrong is refused here with the code, the words and the place in the document
//! every lane refuses it with ([`Body::told`],
//! [`crate::forge::generator::algorithm_faults`]): a name nothing declares, an
//! append to no buffer, a text past its field's bound. What the document says
//! rightly and ECMAScript has no lowering for is refused as
//! `generate/unsupported-feature` ([`lacks_a_lowering`]), which tells an author
//! that another lane generates it.
//!
//! # Values
//!
//! A number, a truth value and a string are what the script engine calls them,
//! and an integer is exact: a Number where a Number holds it, a BigInt where it
//! does not, so a function computes in the width of its types and a hash whose
//! intermediate product passes 2^53 is the hash. A BigInt leaves a function as
//! the value it is, and a statechart that takes it from a call is the one that
//! checks it ([`TypeCtx::exact_integers`]). A list and `bytes` are arrays, a
//! text buffer the string it holds (docs/adr/0184, D3), a record a plain object
//! of its schema's fields, and none is changed in place:
//! an `<sce:append>` and a field assignment are an assignment of the whole
//! value, written again (`$SceStatic.append`, `$SceStatic.set`), so a record or a
//! list a caller handed in is never changed under it — a parameter is read-only
//! on every backend, and a copy a body took of one is its own. A constant is a
//! `var` of a function that closes over it, built once when the algorithm is
//! installed.
//!
//! # Unions
//!
//! A value of `union:U` is the plain object of its wire form (docs/adr/0092,
//! section 2.1 and section 7, the Interpreter row): the tag's key holding the
//! declared name of the case's variant, which is what a value of the tag's enum
//! is here, beside the fields of the case's record. So the tag is `u.kind` and
//! a field of a case `u.f`, the read every proven read is, whichever cases the
//! narrowing leaves; the judge that runs before any backend
//! (`forge::narrowing::check_algorithm`) has admitted each read only
//! where its cases are proven, and runs before this lowering too ([`judge`]).
//! A union local is the object built whole as the case its tag names
//! ([`AlgorithmUnions::built`]), never written afterwards, and a union is
//! returned by name. The end of a body no path reaches ([`ends_unreached`])
//! throws, the script engine's statement that the point is not reached, with
//! no failure name: it is no failure an algorithm reports.
//!
//! # Maps and sets
//!
//! A map or a set (docs/adr/0108, D5) is what a statechart holds one as
//! ([`crate::forge::static_js`]): the array of its entries in the order their
//! keys were first put, `[key, value]` of a map and the key of a set, read by
//! `len`, `has` and `m[k]` through the library, and never changed in place.
//! One whose type names the comparison its keys are walked in (docs/adr/0207,
//! D1 and D6) is the array in that order: a put hands the library the function
//! the body's own import of the comparison is installed as, and the library
//! places an absent key by it, as it does for a statechart. A
//! local starts as the empty array and a `<sce:put>`, a `<sce:remove>` and a
//! `<sce:clear>` write it again, a put held to the bound the local states. A
//! parameter lent to be read is the caller's array itself, which nothing
//! writes. One declared `inout` arrives in a holder, `{map, capacity}`, the
//! caller's array and its variable's bound: the function reads the array into
//! a local of the parameter's name, writes that local as it writes a map local,
//! holding a put to the capacity, and leaves the array it ends with in the
//! holder however it returns, which the caller writes back into its variable
//! once the call has returned (D6 item 2). A `<sce:foreach>` walks the array
//! the map held when the loop began, which a write in its body replaces and
//! never changes, so no copy is taken (D6 item 3).
//!
//! # Imports
//!
//! What a body's expressions are typed against includes the documents it
//! imports: a record's fields come from its event-schema, and a call is typed
//! by the signature of the algorithm it names. [`Imports`] reads them the way
//! every backend does, and gives each callable algorithm its spelling here,
//! `$SceStatic.algorithms.<name>`; the callee itself is lowered and installed
//! beside the function that calls it ([`crate::forge::static_js`]).
//!
//! # Failures
//!
//! A failure is a throw. A `may-fail` algorithm's checked operation, a text it
//! stores in a local past the bound of the local's type among them, throws from
//! the library, a text returned past the bound of the return's type throws from
//! it whatever the algorithm declares (docs/adr/0184, D1), a `<sce:require>` throws where its condition does not hold, a
//! call of an algorithm that fails throws through the caller, and the
//! expression of the statechart that called the algorithm fails as it does for
//! an overflow of its own: the statement is skipped, the guard is false, and
//! `error.execution` is raised (§scxml-5.9.1, 3.12.2).

use crate::forge::algorithm_end::{ends_unreached, unreached_end_reason};
use crate::forge::algorithm_graph::Written;
use crate::forge::algorithm_types::{order_record_fields, AlgorithmTypes};
use crate::forge::algorithm_union::AlgorithmUnions;
use crate::forge::const_fold::{self, ConstSite, ConstValue};
use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::expr::{self, Expected, ExprTarget};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::generator::algorithm_faults::{self, WrittenCall};
use crate::forge::generator::{
    judge_text_write, judge_whole_list_call, returned_text_bound, whole_list_call,
    whole_list_call_arguments, TextSource,
};
use crate::forge::import_context::{ImportContext, RecordField, RecordImport};
use crate::forge::js_names::{HELD_ERROR, RUNTIME_GLOBAL};
use crate::forge::model::{
    is_buffer_local, AlgorithmBinding, AlgorithmConstType, AlgorithmModel, AlgorithmStmt,
    AlgorithmValueType, ForgeImport, RecordFieldInit, SceType,
};
use crate::forge::narrowing::{
    after_algorithm_statement, loop_entry, present_record_of, proves_written, Chain, Facts,
};
use crate::forge::static_js::{map_present, LOWERED_DATAMODEL};
use crate::forge::types::{InferredType, OptionalElem, TypeCtx};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The language the imports are read in. An import is read once, for every
/// fact the typing needs — a record's fields, a callee's parameters and whether
/// it can fail, an enum's variants — and those are the same for every backend.
/// The enrichment also builds what only a backend's own rendering reads (an
/// `include`, a qualified type name), and there is no `Language` for the
/// Interpreter on purpose: one would put it in every forge kind and every
/// conformance run ([`crate::forge::expr::ExprTarget::ALL`]). So the reading is
/// asked in one language, and what is language-specific in its answer is never
/// read here: the only such field the lowering needs, a callee's spelling, is
/// replaced ([`Imports::resolve`]).
const ENRICHMENT_LANGUAGE: crate::generator::Language = crate::generator::Language::Kotlin;

/// The name the lowered document calls `document_name` by: its own name, with
/// anything an identifier cannot hold made `_`.
pub fn symbol(document_name: &str) -> String {
    document_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// `text` as a single-quoted ECMAScript string: the one ECMAScript quoter
/// ([`crate::literal_escape::ecmascript_string_literal`]), which the expression emitter
/// writes a string literal for the Interpreter through too.
fn quoted(text: &str) -> String {
    crate::literal_escape::ecmascript_string_literal(text)
}

fn refuse(algorithm: &str, what: impl std::fmt::Display) -> GenerateError {
    GenerateError::unsupported(format!(
        "the algorithm `{algorithm}`: {what} has no ecmascript lowering yet"
    ))
}

/// [`refuse`], as the error a statement of the body hands on beside what the
/// document itself gets wrong, which keeps its own code.
fn refusal(algorithm: &str, what: impl std::fmt::Display) -> ForgeError {
    refuse(algorithm, what).into()
}

/// Whether `error` says that ECMAScript has no lowering for what a document
/// says rightly, and not that the document is wrong: what the caller of an
/// algorithm is told where it calls it, since the algorithm's own document
/// holds nothing to repair. An error placed at a row is about that row of the
/// algorithm's document, whatever it says, so it is told there.
pub(crate) fn lacks_a_lowering(error: &ForgeError) -> bool {
    match error {
        ForgeError::Generate(error) => {
            matches!(**error, GenerateError::UnsupportedFeature { .. })
        }
        ForgeError::Positioned { .. }
        | ForgeError::Xml(_)
        | ForgeError::Validation(_)
        | ForgeError::Expression(_)
        | ForgeError::Import(_)
        | ForgeError::Manifest(_)
        | ForgeError::Scxml(_)
        | ForgeError::Mesh(_)
        | ForgeError::Cli(_)
        | ForgeError::Profile(_)
        | ForgeError::Io { .. } => false,
    }
}

/// Whether a scalar type is a value this lowering can hold in a local, an
/// element of a list or a field: a number, a truth value, a string or a value of
/// an enum. A `bytes` value is a scalar to the model but a list of numbers here,
/// held by a parameter, a buffer and a return and by nothing else. A value of an
/// enum is the name its document declares for the variant, a string: what the
/// Interpreter holds a statechart's enum value as, and what `<alias>.<variant>`
/// is lowered to ([`crate::forge::expr`]), so a statechart hands an algorithm the
/// value it holds and takes back the one the algorithm returns as it is
/// (docs/SCE_ACCEPTED_SUBSET.md §2.15).
fn has_a_value_form(ty: &SceType) -> bool {
    !matches!(ty, SceType::Bytes)
}

/// A build-time value as ECMAScript writes it: an integer a Number holds
/// exactly as a Number and another as a BigInt, as an expression's literal is.
fn const_literal(algorithm: &str, name: &str, value: ConstValue) -> Result<String, GenerateError> {
    Ok(match value {
        ConstValue::U8(v) => v.to_string(),
        ConstValue::U16(v) => v.to_string(),
        ConstValue::U32(v) => v.to_string(),
        ConstValue::I8(v) => v.to_string(),
        ConstValue::I16(v) => v.to_string(),
        ConstValue::I32(v) => v.to_string(),
        ConstValue::U64(v) if v <= 9_007_199_254_740_991 => v.to_string(),
        ConstValue::U64(v) => format!("{v}n"),
        ConstValue::I64(v) if v.unsigned_abs() <= 9_007_199_254_740_991 => v.to_string(),
        ConstValue::I64(v) => format!("{v}n"),
        ConstValue::F32(v) if v.is_finite() => format!("{v:?}"),
        ConstValue::F64(v) if v.is_finite() => format!("{v:?}"),
        ConstValue::F32(_) | ConstValue::F64(_) => {
            return Err(refuse(
                algorithm,
                format!("the constant `{name}`, which holds a value ECMAScript has no literal for"),
            ))
        }
        ConstValue::Bool(v) => v.to_string(),
    })
}

/// The constants of `m`, each as a `var` — a table folded at build time as an
/// array, a scalar as its value — evaluated here as every backend's are
/// ([`crate::forge::const_fold`]).
fn consts(m: &AlgorithmModel) -> Result<String, GenerateError> {
    let mut budget = const_fold::Budget::default();
    let mut out = String::new();
    for constant in &m.consts {
        check_name(&m.name, &constant.name)?;
        let site = ConstSite {
            algorithm: &m.name,
            const_name: &constant.name,
        };
        let literal = |value: ConstValue| const_literal(&m.name, &constant.name, value);
        let value = match (&constant.sce_type, &constant.fold, &constant.init) {
            (AlgorithmConstType::Array { len, .. }, Some(fold), None) => {
                let values = const_fold::evaluate_fold(fold, &mut budget, site)?;
                if values.len() as u32 != *len {
                    return Err(refuse(
                        &m.name,
                        format!(
                            "the constant `{}`, whose fold gives {} elements where it declares {len}",
                            constant.name,
                            values.len()
                        ),
                    ));
                }
                let elements = values
                    .into_iter()
                    .map(literal)
                    .collect::<Result<Vec<_>, _>>()?;
                format!("[{}]", elements.join(", "))
            }
            (AlgorithmConstType::Scalar(ty), None, Some(init)) => {
                literal(const_fold::evaluate_scalar_init(init, ty, site)?)?
            }
            _ => {
                return Err(refuse(
                    &m.name,
                    format!(
                        "the constant `{}`, which is neither a fold nor a scalar",
                        constant.name
                    ),
                ))
            }
        };
        out.push_str(&format!("var {} = {value}; ", constant.name));
    }
    Ok(out)
}

/// A name of the function an algorithm becomes is no word ECMAScript
/// reserves. A parameter, a local, a constant and what a loop binds are asked
/// where the document is read (`validation/reserved-code-identifier`, the
/// Interpreter's column of `scxml_identifier::spellings_of`, docs/adr/0213
/// step 5d), so a document that reaches the lowering holds none; this is the
/// guard that keeps a model built some other way from being written as one.
///
/// No other name is kept: the function reads the library, and through it each
/// object of the language it needs, under a name no parameter or local can
/// take ([`RUNTIME_GLOBAL`], docs/adr/0213, D11), so a local `Math` hides
/// nothing the function reads.
fn check_name(algorithm: &str, name: &str) -> Result<(), GenerateError> {
    if crate::reader_names::is_ecmascript_reserved_word(name) {
        return Err(GenerateError::unsupported(format!(
            "the algorithm `{algorithm}`: the name `{name}` is one ECMAScript keeps, so it \
             cannot be a variable of the function it becomes; rename it"
        )));
    }
    Ok(())
}

/// The documents an algorithm imports, read for what its body is typed against.
pub struct Imports {
    contexts: Vec<ImportContext>,
}

impl Imports {
    /// `imports`, resolved from `base_dir` — the directory of the document that
    /// wrote them — and read as every backend reads them.
    ///
    /// A callable algorithm is called here as the library installs it:
    /// `$SceStatic.algorithms.<symbol>`. A call of it that fails is a throw, so
    /// nothing wraps it ([`crate::forge::expr`]).
    ///
    /// An import that is no document, or is one of another kind, is refused as
    /// every backend refuses it, in `label`, the document that wrote it, or in
    /// the document it names. What the language the imports are read in has no
    /// lowering for says nothing of ECMAScript, so it is refused in this
    /// lowering's own words.
    pub fn resolve(
        algorithm: &str,
        imports: &[ForgeImport],
        base_dir: &Path,
        label: &str,
    ) -> Result<Self, Located<ForgeError>> {
        let refuse = |refusal: Located<ForgeError>| {
            if !lacks_a_lowering(&refusal.error) {
                return refusal;
            }
            let why = GenerateError::unsupported(format!(
                "the algorithm `{algorithm}`: its imports cannot be read: {}",
                refusal.error
            ));
            Located::in_file(why.into(), label)
        };
        let options = crate::compile_options::ForgeCompileOptions::default();
        let mut contexts =
            crate::forge::generator::resolve_imports(imports, &ENRICHMENT_LANGUAGE, &options)
                .map_err(|error| refuse(Located::in_file(error, label)))?;
        crate::validate_and_enrich_imports(
            &mut contexts,
            imports,
            base_dir,
            &ENRICHMENT_LANGUAGE,
            &options,
            label,
        )
        .map_err(refuse)?;
        for context in &mut contexts {
            if context.is_callable_algorithm() {
                context.qualified_call = format!(
                    "{RUNTIME_GLOBAL}.algorithms.{}",
                    symbol(&context.document_name)
                );
            }
            // A value of an enum is its declared name here, so the enum's two
            // conversions read the library's table of its names and numbers.
            if context.kind == "enum" {
                let variants: Vec<(String, i128)> = context
                    .enum_variants
                    .iter()
                    .cloned()
                    .zip(context.enum_texts.iter().map(|text| text.value))
                    .collect();
                (context.enum_to_number, context.enum_from_number) =
                    crate::forge::static_js::enum_number_symbols(&variants);
            }
        }
        Ok(Self { contexts })
    }

    /// Each document the algorithm imports, read as every backend reads it:
    /// what its body is typed against.
    pub fn contexts(&self) -> &[ImportContext] {
        &self.contexts
    }

    /// Each callable algorithm's alias, and what a call of it is written as.
    fn renames(&self) -> HashMap<&str, &str> {
        self.contexts
            .iter()
            .filter(|context| context.is_callable_algorithm())
            .map(|context| (context.alias.as_str(), context.qualified_call.as_str()))
            .collect()
    }

    /// Whether the import `alias` names a bounded-collection.
    fn is_bounded_collection(&self, alias: &str) -> bool {
        self.contexts
            .iter()
            .any(|context| context.alias == alias && context.kind == "bounded-collection")
    }

    /// The record type the import `alias` names.
    fn record(&self, alias: &str) -> Option<&RecordImport> {
        self.contexts
            .iter()
            .find(|context| context.alias == alias)
            .and_then(|context| context.record.as_ref())
    }

    /// What the algorithm the import `alias` names is installed as: the
    /// function a put into a map whose order is that alias hands the library
    /// (docs/adr/0207, D5). `None` for an alias no callable algorithm goes by.
    fn comparison(&self, alias: &str) -> Option<String> {
        self.contexts
            .iter()
            .find(|context| context.alias == alias && context.is_callable_algorithm())
            .map(|context| context.qualified_call.clone())
    }

    /// Why the schema the import `alias` names is no record an algorithm holds
    /// yet, when its field is a composition ([`crate::forge::import_context::ImportContext::record_composed`]).
    fn record_composed(&self, alias: &str) -> Option<&str> {
        self.contexts
            .iter()
            .find(|context| context.alias == alias)
            .and_then(|context| context.record_composed.as_deref())
    }
}

/// What a buffer local holds: the elements it is appended to with.
#[derive(Clone, Copy)]
enum BufferElement<'a> {
    /// A byte.
    Byte,
    /// A fixed-width number or a truth value.
    Scalar(&'a SceType),
    /// A record of the schema imported under this alias, appended by name.
    Record(&'a str),
    /// A union of the document imported under this alias, appended by the name
    /// of the parameter, local or loop item that holds it (docs/adr/0099,
    /// "Still open" item 2).
    Union(&'a str),
    /// A text a text buffer is built of (docs/adr/0184, D3): the string it
    /// holds, appended a text or a code point at a time, its bound counted in
    /// the UTF-8 bytes `len` reads.
    Text,
}

/// A `bytes` or `list<T>` local, or a `string[N]` one that states no `init`: it
/// starts empty, is appended to forward-only, and is returned by name
/// (SCE_FORGE.md §4.12; docs/adr/0184, D3).
#[derive(Clone, Copy)]
struct Buffer<'a> {
    capacity: u32,
    element: BufferElement<'a>,
    /// The type the local declares, which a list taken whole from a call is
    /// held to ([`judge_whole_list_call`]).
    declared: &'a AlgorithmValueType,
}

/// Every buffer local of `stmts`, nested bodies included, by name: the locals
/// [`is_buffer_local`] names, as every lane reads them. A text local that
/// states its `init` is a value and starts at it.
fn collect_buffers<'a>(stmts: &'a [AlgorithmStmt], out: &mut HashMap<&'a str, Buffer<'a>>) {
    for stmt in stmts {
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                ..
            } if is_buffer_local(sce_type, init.as_deref()) => {
                // A buffer states its bound in its type (docs/adr/0086).
                let Some(capacity) = sce_type.stated_outer_bound().map(|bound| bound.max) else {
                    continue;
                };
                let element = match sce_type {
                    AlgorithmValueType::Bytes { .. } => Some(BufferElement::Byte),
                    AlgorithmValueType::List { elem, .. } => match &**elem {
                        AlgorithmValueType::Scalar(elem) => Some(BufferElement::Scalar(elem)),
                        AlgorithmValueType::Record { alias } => Some(BufferElement::Record(alias)),
                        AlgorithmValueType::Union { alias } => Some(BufferElement::Union(alias)),
                        AlgorithmValueType::Text { .. }
                        | AlgorithmValueType::Regexp { .. }
                        | AlgorithmValueType::Bytes { .. }
                        | AlgorithmValueType::Optional { .. }
                        | AlgorithmValueType::List { .. }
                        | AlgorithmValueType::Map { .. }
                        | AlgorithmValueType::Set { .. }
                        | AlgorithmValueType::Decimal(_)
                        | AlgorithmValueType::Param { .. }
                        | AlgorithmValueType::JsonObject(_)
                        | AlgorithmValueType::Inductive { .. } => None,
                    },
                    AlgorithmValueType::Text { .. } => Some(BufferElement::Text),
                    AlgorithmValueType::Scalar(_)
                    | AlgorithmValueType::Regexp { .. }
                    | AlgorithmValueType::Optional { .. }
                    | AlgorithmValueType::Record { .. }
                    | AlgorithmValueType::Union { .. }
                    | AlgorithmValueType::Map { .. }
                    | AlgorithmValueType::Set { .. }
                    | AlgorithmValueType::Decimal(_)
                    | AlgorithmValueType::Param { .. }
                    | AlgorithmValueType::JsonObject(_)
                    | AlgorithmValueType::Inductive { .. } => None,
                };
                if let Some(element) = element {
                    out.insert(
                        name,
                        Buffer {
                            capacity,
                            element,
                            declared: sce_type,
                        },
                    );
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_buffers(then_body, out);
                if let Some(else_body) = else_body {
                    collect_buffers(else_body, out);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                collect_buffers(body, out)
            }
            _ => {}
        }
    }
}

/// A map or a set the body holds (docs/adr/0108, D5): a parameter, `inout` or
/// not, or a local, each the array of its entries ([`lower`]).
struct MapHeld {
    /// The most entries a put leaves in it, as ECMAScript reads it: a local's
    /// stated bound, or the capacity the holder of an `inout` parameter carries
    /// from the caller's variable, since the parameter states none. `None` for
    /// a parameter lent to be read, which no statement writes.
    capacity: Option<String>,
    /// Whether it is a set, each entry of which is the key itself.
    set: bool,
}

/// What lowering one body reads and does not change.
struct Body<'a> {
    algorithm: &'a str,
    ctx: &'a TypeCtx<'a>,
    renames: &'a HashMap<&'a str, &'a str>,
    return_ty: InferredType,
    /// The bound of the text the algorithm returns, which a text returned whole
    /// is held to where it is returned (docs/adr/0184, D1). `None` for an
    /// algorithm that returns no text.
    returned_bound: Option<u32>,
    imports: &'a Imports,
    /// Every record parameter, local and foreach item, by name, and the alias
    /// of the schema that types it.
    records: HashMap<&'a str, &'a str>,
    /// Every optional record parameter and local (docs/adr/0055, step 9), by
    /// name, and the alias of the schema that types it: `null` or the plain
    /// object a record is, held whole, and written a field at a time only
    /// where a test proves it present.
    optional_records: HashMap<&'a str, &'a str>,
    /// Every buffer local.
    buffers: HashMap<&'a str, Buffer<'a>>,
    /// The parameters a `foreach` reads: a list, or bytes.
    iterable: HashSet<&'a str>,
    /// The type the signature returns, which says how a `return` hands a value
    /// back: whole and by name, or as the expression it is
    /// ([`Body::returned`]).
    returns: Option<&'a AlgorithmValueType>,
    /// The buffer the body returns, a text built in one (docs/adr/0184, D3)
    /// among them ([`AlgorithmModel::output_buffer`]).
    output: Option<&'a str>,
    /// The unions the parameters and locals hold, and the case a union local
    /// builds (docs/adr/0092, Landing order step 5).
    unions: AlgorithmUnions<'a>,
    /// Every map and set parameter and local, by name (docs/adr/0108, D5).
    maps: HashMap<&'a str, MapHeld>,
    /// Whether the algorithm declares `may-fail`: a code point appended to a
    /// text buffer (docs/adr/0184, D3) and a text stored whole in a local
    /// ([`Body::held_whole`]) are checked only where it does.
    may_fail: bool,
}

impl Body<'_> {
    /// `value`, stored whole in the local `name` (SCE_FORGE.md §3.4.1): held
    /// to the bound the local's type states where the algorithm declares
    /// `may-fail`, a text of more UTF-8 bytes throwing `capacity-exceeded` as
    /// an append past a buffer's capacity does, and an absent value held as it
    /// is. In an algorithm that does not, the judge proved each such value
    /// within the bound ([`judge`]), and a local that states none holds the
    /// value as it is.
    fn held_whole(&self, name: &str, value: String) -> String {
        let Some(bound) = self.ctx.stated_lengths.get(name).filter(|_| self.may_fail) else {
            return value;
        };
        let held = |text: &str| format!("{RUNTIME_GLOBAL}.bounded({text}, {})", bound.max);
        if self.ctx.lookup_var(name).is_optional() {
            map_present(&value, &held)
        } else {
            held(&value)
        }
    }

    /// `written` as ECMAScript, in the slot of type `slot`, read where `proven`
    /// holds (docs/adr/0055): a `.value` the narrowing admitted is the read of
    /// the present value it is.
    fn slot_at(
        &self,
        written: Written<'_>,
        slot: InferredType,
        proven: &Facts,
    ) -> Result<String, ForgeError> {
        self.reading(proven, |ctx| {
            expr::transpile_into(written.0, ExprTarget::Js, ctx, self.renames, slot)
                .map_err(|refusal| {
                    let own = expr::judge_into(written.0, ctx, Expected::Slot(slot)).err();
                    self.told(written.0, own, &refusal)
                })
                .map_err(|told| placed(written, told))
        })
    }

    /// `written` as ECMAScript where it is lent whole to a reader that keeps
    /// none of it, an `<sce:append>` of a text: a record's text field is read
    /// there as the body reads it, which no operand is
    /// ([`expr::transpile_argument`]).
    fn lent_text(&self, written: Written<'_>, proven: &Facts) -> Result<String, ForgeError> {
        let text = Expected::Slot(InferredType::Str);
        self.reading(proven, |ctx| {
            expr::transpile_argument(written.0, ExprTarget::Js, ctx, self.renames, text)
                .map_err(|refusal| self.argument_told(written.0, text, &refusal, ctx))
                .map_err(|told| placed(written, told))
        })
    }

    /// `read`, handed what the body's expressions are typed against where
    /// `proven` holds.
    fn reading<T>(&self, proven: &Facts, read: impl FnOnce(&TypeCtx<'_>) -> T) -> T {
        if proven.is_empty() {
            read(self.ctx)
        } else {
            read(&self.ctx.proving(proven.clone()))
        }
    }

    /// What is told of `written`, whose lowering met `refusal`, `own` what the
    /// judge every backend asks before it emits refuses it as
    /// ([`expr::judge_into`]): the document's own fault where there is one, for
    /// the caller to place. Where the judge admits the expression the document
    /// is right, and ECMAScript has no lowering for it, which is what the error
    /// says.
    fn told(
        &self,
        written: &str,
        own: Option<expr::Refusal>,
        refusal: &expr::Refusal,
    ) -> Result<expr::Refusal, ForgeError> {
        own.ok_or_else(|| {
            GenerateError::unsupported(format!(
                "the algorithm `{}`: `{}` has no ecmascript lowering: {}",
                self.algorithm,
                written.trim(),
                refusal.error
            ))
            .into()
        })
    }

    /// [`Self::told`] of `written` where it is handed to a parameter `param`
    /// says the type of.
    fn argument_told(
        &self,
        written: &str,
        param: Expected,
        refusal: &expr::Refusal,
        ctx: &TypeCtx<'_>,
    ) -> Result<expr::Refusal, ForgeError> {
        self.told(
            written,
            expr::judge_argument(written, ctx, param).err(),
            refusal,
        )
    }

    /// The value written to the `string` field `dest` of a record, judged as
    /// every backend judges it ([`judge_text_write`]) and held to the field's
    /// bound where it is written, so the Interpreter fails a text past it as
    /// the generated backends refuse one (SCE_FORGE.md §4.12). It is read where
    /// `proven` holds.
    fn text_write(
        &self,
        rhs: Written<'_>,
        dest: &RecordField,
        proven: &Facts,
    ) -> Result<String, ForgeError> {
        let bound = dest
            .max_size
            .expect("resolve_record refuses a string field with no bound");
        // A record the body names, and the element `xs[]` of a list of records
        // read at an index (SCE_FORGE.md §4.12).
        let record_of = |name: &str| {
            match name.strip_suffix(crate::forge::value_path::ELEMENT) {
                Some(list) => self.ctx.indexed_element_alias(list),
                None => self.records.get(name).copied(),
            }
            .and_then(|alias| self.imports.record(alias))
        };
        let source = judge_text_write(rhs.0, dest, &record_of)
            .map_err(|refusal| algorithm_faults::text_refused(refusal, dest, rhs))?;
        let text = match source {
            // The absent value of a field that may be absent holds no text: it is
            // `null`, and nothing is bounded (docs/adr/0055).
            TextSource::Absent => return Ok("null".to_string()),
            TextSource::Literal => self.slot_at(rhs, InferredType::Str, proven)?,
            // A record is a plain object, and a field that may be absent holds
            // `null` or its text: the present value a test proved is the member
            // itself, as a proven `.value` reads anywhere (docs/adr/0055).
            TextSource::Field { record, field } | TextSource::PresentField { record, field } => {
                format!("{record}[{}]", quoted(&field.id))
            }
            // The field of the element read at an index, read as the body reads
            // the element, an index outside the list failing as it fails there.
            TextSource::ElementField { .. } => self.lent_text(rhs, proven)?,
        };
        Ok(format!("{RUNTIME_GLOBAL}.bounded({text}, {bound})"))
    }

    /// The members of a plain object that holds a value of `record`, one per
    /// field in the schema's order, each `'<id>': <value>` with the value the
    /// `<sce:set>` of `ordered` that names the field gives
    /// ([`order_record_fields`]), read where `proven` holds: what a record local
    /// is, and what a union local holds beside its tag.
    fn field_values(
        &self,
        record: &RecordImport,
        ordered: &[&RecordFieldInit],
        proven: &Facts,
    ) -> Result<Vec<String>, ForgeError> {
        record
            .fields
            .iter()
            .zip(ordered)
            .map(|(field, set)| {
                let given = (set.expr.as_str(), set.expr_spelling.as_ref());
                let value = if field.holds_text() {
                    self.text_write(given, field, proven)?
                } else {
                    self.slot_at(given, InferredType::of_field(&field.ty), proven)?
                };
                Ok(format!("{}: {value}", quoted(&field.id)))
            })
            .collect()
    }

    /// The value written to the field `field` of a record of the schema imported
    /// as `alias`, which lands in `slot`: a text judged and held to its bound as
    /// a record's text is written everywhere ([`Self::text_write`]), any other
    /// value the expression it is.
    fn field_written(
        &self,
        alias: &str,
        field: &str,
        rhs: Written<'_>,
        slot: InferredType,
        proven: &Facts,
    ) -> Result<String, ForgeError> {
        let text_field = self
            .imports
            .record(alias)
            .and_then(|record| record.field(field))
            .filter(|f| f.holds_text());
        match text_field {
            Some(text_field) => self.text_write(rhs, text_field, proven),
            None => self.slot_at(rhs, slot, proven),
        }
    }

    /// The value a `<sce:return>` of `written` hands back, as the signature's
    /// return says it is handed back, which every lane reads the same: a value
    /// held whole by its name, and any other as the expression it is.
    fn returned(&self, written: Written<'_>, proven: &Facts) -> Result<String, ForgeError> {
        let name = written.0.trim();
        let by_name = match self.returns {
            // The parser held every return of a byte string and a list to the
            // buffer the body builds, and the judge every return of a union to
            // the name of one (docs/adr/0092, "Decided while landing step 5"
            // item 4).
            Some(
                AlgorithmValueType::Bytes { .. }
                | AlgorithmValueType::List { .. }
                | AlgorithmValueType::Union { .. },
            ) => true,
            // The array of a map's entries (docs/adr/0108, D5), by the name the
            // judge held the return to.
            Some(AlgorithmValueType::Map { .. } | AlgorithmValueType::Set { .. }) => true,
            // A record is returned by its name, or as the value of a call
            // (SCE_FORGE.md §4.12).
            Some(AlgorithmValueType::Record { alias }) => {
                let named = self.records.get(name) == Some(&alias.as_str());
                if !named && expr::whole_call_callee(written.0).is_none() {
                    return Err(algorithm_faults::returned_no_record(alias, written));
                }
                named
            }
            // A text built in a buffer is returned as the buffer, from every
            // return (docs/adr/0184, D3); any other text is a value.
            Some(AlgorithmValueType::Text { .. }) => {
                if self.output.is_some_and(|buffer| buffer != name) {
                    return Err(algorithm_faults::returned_no_text_buffer(written));
                }
                self.output.is_some()
            }
            // A record returned where a record may be absent is the present
            // value it is, by its name (docs/adr/0055, step 9).
            Some(AlgorithmValueType::Optional { elem }) => {
                elem.record_alias().is_some() && self.records.contains_key(name)
            }
            // A decimal, a JSON object and a value of an inductive document are
            // held by no algorithm the Interpreter lowers, and were refused with
            // the signature ([`holds`]).
            Some(
                AlgorithmValueType::Scalar(_)
                | AlgorithmValueType::Regexp { .. }
                | AlgorithmValueType::Decimal(_)
                | AlgorithmValueType::JsonObject(_)
                | AlgorithmValueType::Inductive { .. },
            )
            | None => false,
            Some(AlgorithmValueType::Param { .. }) => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        };
        if by_name {
            return Ok(name.to_string());
        }
        // A text buffer's appends held it to the bound the return states; any
        // other text is held to it here (docs/adr/0184, D1).
        let value = self.slot_at(written, self.return_ty, proven)?;
        Ok(match self.returned_bound {
            Some(bound) => format!("{RUNTIME_GLOBAL}.bounded({value}, {bound})"),
            None => value,
        })
    }

    /// The statements of one block, entered with `entry` proven present
    /// (docs/adr/0055): each read where what the ones before it prove holds, as
    /// `forge::narrowing::check_algorithm` judged them.
    fn statements(
        &self,
        stmts: &[AlgorithmStmt],
        depth: usize,
        entry: &Facts,
    ) -> Result<Vec<String>, ForgeError> {
        let mut proven = entry.clone();
        let mut lowered = Vec::with_capacity(stmts.len());
        for stmt in stmts {
            lowered.push(self.statement(stmt, depth, &proven)?);
            proven = after_algorithm_statement(&proven, stmt);
        }
        Ok(lowered)
    }

    /// The record type the schema `alias` names, or the refusal that says it
    /// is not one this body imports.
    fn record_import(&self, alias: &str) -> Result<&RecordImport, GenerateError> {
        // A schema whose field is a list, a record or an optional over either is
        // a record no algorithm holds yet, refused by name (docs/adr/0086,
        // section 7.3).
        if let Some(composed) = self.imports.record_composed(alias) {
            return Err(GenerateError::unsupported(composed.to_string()));
        }
        self.imports.record(alias).ok_or_else(|| {
            refuse(
                self.algorithm,
                format!("the record `{alias}`, which no event-schema import names"),
            )
        })
    }

    /// The map or set `target` a `<sce:put>`, a `<sce:remove>` or a
    /// `<sce:clear>` writes (docs/adr/0108, D5): its place and the most
    /// entries it holds. Only a local and an `inout` parameter are written,
    /// which the parser held every such statement to; any other name is
    /// refused here all the same rather than written.
    fn map_written(
        &self,
        element: &str,
        target: &str,
    ) -> Result<(crate::forge::value_path::Place, &str), ForgeError> {
        let capacity = self
            .maps
            .get(target)
            .and_then(|held| held.capacity.as_deref())
            .ok_or_else(|| {
                refusal(
                    self.algorithm,
                    format!(
                        "{element}, whose target is no map or set local and no inout map or set \
                         parameter"
                    ),
                )
            })?;
        let place = self
            .ctx
            .value_of(target)
            .filter(crate::forge::value_path::Place::is_keyed)
            .ok_or_else(|| {
                refusal(
                    self.algorithm,
                    format!("{element}, whose target this build did not type"),
                )
            })?;
        Ok((place, capacity))
    }

    /// The type the library reads the map or set at `place` by where a
    /// `<sce:remove>` or a `<sce:clear>` writes it
    /// ([`crate::forge::js_names::map_descriptor`]): its key, and no order,
    /// since a remove finds its key by the key's text and calls no comparison
    /// (docs/adr/0207, D4).
    fn read_descriptor(
        &self,
        element: &str,
        place: &crate::forge::value_path::Place,
    ) -> Result<String, ForgeError> {
        crate::forge::js_names::map_descriptor(place, self.ctx.value_scope).ok_or_else(|| {
            refusal(
                self.algorithm,
                format!(
                    "{element}, whose key of type `{}` has no ecmascript spelling",
                    place.ty
                ),
            )
        })
    }

    /// The type the library reads the map or set at `place` by where a
    /// `<sce:put>` writes it ([`crate::forge::static_js::put_descriptor`],
    /// docs/adr/0207, D5 and D6): for one whose type names the comparison its
    /// keys are walked in, its key and the function that comparison is
    /// installed as, which this body's own import of it names, so a put of an
    /// absent key places it where a statechart that holds the map would.
    fn put_descriptor(
        &self,
        element: &str,
        place: &crate::forge::value_path::Place,
    ) -> Result<String, ForgeError> {
        crate::forge::static_js::put_descriptor(place, self.ctx.value_scope, &|alias| {
            self.imports.comparison(alias)
        })
        .ok_or_else(|| {
            refusal(
                self.algorithm,
                format!(
                    "{element}, whose key of type `{}` has no ecmascript spelling, or whose \
                     order names no algorithm this body imports",
                    place.ty
                ),
            )
        })
    }

    /// `written`, a key or a value of type `ty` an `<sce:put>` or an
    /// `<sce:remove>` of the map `element` names hands the library, read where
    /// `proven` holds: a number, a truth value, a value of an enum (its
    /// declared name) and a text as the expressions they are, a text held to
    /// the bound its type states as a record's field is, and a record by the
    /// name of the parameter, local or loop item that holds it, the plain
    /// object no algorithm changes in place. A byte string is the array of
    /// numbers an algorithm holds it as, which a statechart's map does not
    /// hold, and is refused by name with every other type.
    fn map_part(
        &self,
        element: &str,
        written: Written<'_>,
        ty: &crate::forge::value_type::ValueType,
        proven: &Facts,
    ) -> Result<String, ForgeError> {
        use crate::forge::value_type::ValueType;
        let name = written.0.trim();
        match ty {
            ValueType::Record { .. } => {
                let named = self.records.contains_key(name)
                    || self
                        .ctx
                        .value_of(name)
                        .is_some_and(|place| matches!(place.ty, ValueType::Record { .. }));
                if named {
                    Ok(name.to_string())
                } else {
                    Err(refusal(
                        self.algorithm,
                        format!(
                            "{element} of `{name}`, which is not a record parameter, local or \
                             loop item"
                        ),
                    ))
                }
            }
            ValueType::Text { max } | ValueType::Regexp { max } => Ok(format!(
                "{RUNTIME_GLOBAL}.bounded({}, {})",
                self.slot_at(written, InferredType::Str, proven)?,
                max.max
            )),
            ValueType::Scalar(scalar) if has_a_value_form(scalar) => {
                self.slot_at(written, InferredType::from_sce_type(scalar), proven)
            }
            ValueType::Scalar(_)
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => Err(refusal(
                self.algorithm,
                format!("{element} of `{name}`, a key or a value of type `{ty}`"),
            )),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }

    /// `statement`, with `depth` the number of `<sce:foreach>` it sits in, which
    /// names the loop's counter, read where `proven` holds (docs/adr/0055).
    fn statement(
        &self,
        stmt: &AlgorithmStmt,
        depth: usize,
        proven: &Facts,
    ) -> Result<String, ForgeError> {
        let lowered = |written: Written<'_>, ty: InferredType| self.slot_at(written, ty, proven);
        Ok(match stmt {
            // A map or a set local starts as the array of no entries
            // (docs/adr/0108, D5); its bound is what a put is held to.
            AlgorithmStmt::Var { name, .. } if self.maps.contains_key(name.as_str()) => {
                check_name(self.algorithm, name)?;
                format!("var {name} = [];")
            }
            // A buffer starts empty; its capacity is what an append is held to.
            // A text buffer is the empty string, every other the empty array.
            AlgorithmStmt::Var { name, .. } if self.buffers.contains_key(name.as_str()) => {
                check_name(self.algorithm, name)?;
                match self.buffers[name.as_str()].element {
                    BufferElement::Text => format!("var {name} = '';"),
                    BufferElement::Byte
                    | BufferElement::Scalar(_)
                    | BufferElement::Record(_)
                    | BufferElement::Union(_) => format!("var {name} = [];"),
                }
            }
            AlgorithmStmt::Var {
                name,
                sce_type,
                init: Some(init),
                init_spelling,
                ..
            } => {
                check_name(self.algorithm, name)?;
                // A local that may be absent is `null` or its present value
                // (docs/adr/0055).
                let ty = match (sce_type.scalar(), sce_type.optional_elem()) {
                    (Some(ty), _) if has_a_value_form(ty) => InferredType::from_sce_type(ty),
                    (None, Some(elem)) if holds(sce_type) => {
                        InferredType::Optional(OptionalElem::of_value(elem))
                    }
                    _ => {
                        return Err(refusal(
                            self.algorithm,
                            format!("the local `{name}` of type `{}`", sce_type.as_attr()),
                        ))
                    }
                };
                let value = self.held_whole(name, lowered((init, init_spelling.as_ref()), ty)?);
                format!("var {name} = {value};")
            }
            AlgorithmStmt::Var { name, sce_type, .. } => {
                return Err(refusal(
                    self.algorithm,
                    format!("the buffer `{name}` of type `{}`", sce_type.as_attr()),
                ))
            }
            // A record built whole: one value per field of the schema, written
            // in the schema's order.
            AlgorithmStmt::RecordVar {
                name,
                name_spelling,
                alias,
                fields,
                ..
            } => {
                check_name(self.algorithm, name)?;
                let record = self.record_import(alias)?;
                let declared: Vec<&str> = record.fields.iter().map(|f| f.id.as_str()).collect();
                let ordered = order_record_fields(
                    fields,
                    &declared,
                    alias,
                    format!("<sce:var name=\"{name}\">"),
                    "name",
                    name,
                    name_spelling.as_ref(),
                )?;
                let members = self.field_values(record, &ordered, proven)?;
                format!("var {name} = {{{}}};", members.join(", "))
            }
            // A union built whole as the case its tag names (docs/adr/0092,
            // section 6.1 item 5): the plain object of its wire form, the tag's
            // key holding the declared name of the case's variant, beside the
            // fields of the case's record, each given as a record local's is.
            // The judge held the build to its case and fields, and refuses a
            // write of the local, so it is declared once and never changed.
            AlgorithmStmt::UnionVar {
                name,
                name_spelling,
                alias,
                fields,
                ..
            } => {
                check_name(self.algorithm, name)?;
                let built = self
                    .unions
                    .built(name, name_spelling.as_ref(), alias, fields)?;
                let tag = self
                    .unions
                    .union(alias)
                    .map(|union| union.tag.as_str())
                    .ok_or_else(|| {
                        refusal(
                            self.algorithm,
                            format!(
                                "the union local `{name}` of `union:{alias}`, a union whose \
                                 document was not read"
                            ),
                        )
                    })?;
                let mut members = vec![format!(
                    "{}: {}",
                    quoted(tag),
                    quoted(&built.case.variant.name)
                )];
                if let Some(record_alias) = built.record.as_deref() {
                    let record = self.record_import(record_alias)?;
                    members.extend(self.field_values(record, &built.fields, proven)?);
                }
                format!("var {name} = {{{}}};", members.join(", "))
            }
            // A union copied whole from an element of a list of its union at an
            // index (docs/adr/0099, section 5.2): the library's checked read,
            // which throws for an index outside the list before the local is
            // declared. The object is the list's own, which no algorithm writes,
            // as a union handed to a call is ("Decided while landing step 5"
            // item 3 of docs/adr/0092).
            AlgorithmStmt::UnionCopied {
                name,
                init,
                init_spelling,
                ..
            } => {
                check_name(self.algorithm, name)?;
                let copied = lowered((init, init_spelling.as_ref()), InferredType::Unknown)?;
                format!("var {name} = {copied};")
            }
            // A record received whole from a call, or copied whole from the
            // element of a list of its record at an index (SCE_FORGE.md §4.12),
            // judged as every backend judges the copy: the library's checked
            // read, which throws for an index outside the list before the local
            // is declared. The object is the list's own: a field written to the
            // local writes the local again with that field changed, never the
            // object the list holds.
            AlgorithmStmt::RecordFromCall {
                name,
                alias,
                init,
                init_spelling,
                ..
            } => {
                check_name(self.algorithm, name)?;
                let record = self.record_import(alias)?;
                let value = if expr::reads_an_element_whole(init) {
                    let site = ExpressionSite::new(init, init_spelling.as_ref());
                    let same_record = |listed: &str| {
                        self.record_import(listed)
                            .is_ok_and(|held| held.id == record.id)
                    };
                    expr::judge_record_element_copy(init, alias, self.ctx, &same_record)
                        .map_err(|refusal| site.place(refusal))?;
                    expr::transpile_record_element_copy(
                        init,
                        ExprTarget::Js,
                        self.ctx,
                        self.renames,
                    )
                    .map_err(|refusal| site.place(refusal))?
                } else {
                    lowered(
                        (init, init_spelling.as_ref()),
                        InferredType::Record(record.id),
                    )?
                };
                format!("var {name} = {value};")
            }
            AlgorithmStmt::Assign {
                target,
                target_spelling,
                expr,
                expr_spelling,
            } => {
                let written = (target.as_str(), target_spelling.as_ref());
                let rhs = (expr.as_str(), expr_spelling.as_ref());
                let target = target.trim();
                // A list local takes whole the list an imported algorithm
                // returns (SCE_FORGE.md §4.12, "Where a list crosses"), judged as
                // every lane judges it: the array the call answers, which no
                // algorithm changes in place, since an append writes the local
                // again ([`whole_list_call`]).
                if let Some((buffer, call)) = self
                    .buffers
                    .get(target)
                    .filter(|buffer| buffer.declared.list_elem().is_some())
                    .zip(whole_list_call(expr, self.imports.contexts()))
                {
                    let args = self.reading(proven, |ctx| {
                        judge_whole_list_call(&call, (target, buffer.declared), ctx, rhs)?;
                        whole_list_call_arguments(
                            &call,
                            ExprTarget::Js,
                            ctx,
                            self.renames,
                            rhs,
                            &|written, param, refusal| {
                                self.argument_told(written, param, &refusal, ctx)
                            },
                        )
                    })?;
                    return Ok(format!(
                        "{target} = {}({});",
                        call.imp.qualified_call,
                        args.join(", ")
                    ));
                }
                // A field of the present value of an optional record
                // (`x.value.f`, written where a test proves it present) is the
                // object `x` holds, written again with that field changed. The
                // place is three names deep, which is no assignment target of the
                // expression layer, so it is typed as the read of it is.
                let present = present_record_of(target).and_then(|root| {
                    let alias = self.optional_records.get(root)?;
                    Some((root, *alias, target.rsplit_once('.')?.1.trim()))
                });
                if let Some((root, alias, field)) = present {
                    let slot = expr::infer_expr_type(target, self.ctx).map_err(|refusal| {
                        ExpressionSite::new(written.0, written.1).place(refusal)
                    })?;
                    let value = self.field_written(alias, field, rhs, slot, proven)?;
                    return Ok(field_set(root, field, &value));
                }
                if self.records.contains_key(target) {
                    return Err(algorithm_faults::whole_record_assigned(written));
                }
                // A record put into an optional record is the object it is, by
                // its name: there is no record expression (SCE_FORGE.md §4.12).
                if self.optional_records.contains_key(target) {
                    let name = expr.trim();
                    if self.records.contains_key(name) || self.optional_records.contains_key(name) {
                        return Ok(format!("{target} = {name};"));
                    }
                }
                let slot = self.reading(proven, |ctx| {
                    expr::transpile_lvalue(written.0, ExprTarget::Js, ctx, self.renames)
                        .map(|(_, slot)| slot)
                        .map_err(|refusal| ExpressionSite::new(written.0, written.1).place(refusal))
                })?;
                // A field of a record is the record, written again with that
                // field changed.
                if let Some((root, field)) = target.split_once('.') {
                    let (root, field) = (root.trim(), field.trim());
                    let Some(alias) = self.records.get(root) else {
                        return Err(refusal(
                            self.algorithm,
                            format!("an assignment to the member `{target}`"),
                        ));
                    };
                    let value = self.field_written(alias, field, rhs, slot, proven)?;
                    return Ok(field_set(root, field, &value));
                }
                let value = self.held_whole(target, lowered(rhs, slot)?);
                format!("{target} = {value};")
            }
            // The buffer written again with the element at its end. One that is
            // already full fails `capacity-exceeded`, as the bounded backends do
            // (SCE_FORGE.md §4.12): a body that outgrows the bound it declared
            // is wrong there, and passing it here would hide that.
            AlgorithmStmt::Append {
                target,
                target_spelling,
                expr,
                expr_spelling,
            } => {
                let written = (target.as_str(), target_spelling.as_ref());
                let value = (expr.as_str(), expr_spelling.as_ref());
                let target = target.trim();
                let Some(buffer) = self.buffers.get(target) else {
                    return Err(algorithm_faults::append_to_no_buffer(
                        written,
                        self.buffers.keys().copied(),
                    ));
                };
                let appended = || {
                    expr::infer_lent_type(value.0, self.ctx)
                        .map_err(|refusal| ExpressionSite::new(value.0, value.1).place(refusal))
                };
                let element = match buffer.element {
                    // A text is appended whole, and a code point as the
                    // character it names, the one to four UTF-8 bytes it
                    // encodes to, whole or not at all against the bound. A
                    // `may-fail` body checks that the code point is a Unicode
                    // scalar value and fails `out-of-range` where it is not
                    // (docs/adr/0184, D3); in any other body the range the
                    // judge proved holds it to one.
                    BufferElement::Text => {
                        let ty = appended()?;
                        algorithm_faults::check_text_append(written.0, ty, value)?;
                        if matches!(ty, InferredType::Str) {
                            return Ok(format!(
                                "{target} = {RUNTIME_GLOBAL}.appendText({target}, {}, {});",
                                buffer.capacity,
                                self.lent_text(value, proven)?
                            ));
                        }
                        let append = if self.may_fail {
                            "appendScalar"
                        } else {
                            "appendCodePoint"
                        };
                        return Ok(format!(
                            "{target} = {RUNTIME_GLOBAL}.{append}({target}, {}, {});",
                            buffer.capacity,
                            lowered(
                                value,
                                InferredType::Int {
                                    signed: false,
                                    bits: 32,
                                },
                            )?
                        ));
                    }
                    // A `bytes` value extends the buffer, a text extends it
                    // by its UTF-8 bytes (docs/adr/0187, D1), and a byte is
                    // pushed, as the expression's own type says.
                    BufferElement::Byte => {
                        let ty = appended()?;
                        algorithm_faults::check_byte_append(written.0, ty, value)?;
                        if matches!(ty, InferredType::Bytes) {
                            return Ok(format!(
                                "{target} = {RUNTIME_GLOBAL}.extend({target}, {}, {});",
                                buffer.capacity,
                                lowered(value, InferredType::Bytes)?
                            ));
                        }
                        if matches!(ty, InferredType::Str) {
                            return Ok(format!(
                                "{target} = {RUNTIME_GLOBAL}.extend({target}, {}, \
                                 {RUNTIME_GLOBAL}.utf8Bytes({}));",
                                buffer.capacity,
                                self.lent_text(value, proven)?
                            ));
                        }
                        lowered(
                            value,
                            InferredType::Int {
                                signed: false,
                                bits: 8,
                            },
                        )?
                    }
                    BufferElement::Scalar(elem) => {
                        lowered(value, InferredType::from_sce_type(elem))?
                    }
                    BufferElement::Record(alias) => {
                        let held = self.records.get(expr.trim()).copied();
                        algorithm_faults::appended_record(alias, held, value)?.to_string()
                    }
                    BufferElement::Union(alias) => {
                        algorithm_faults::appended_union(alias, &self.unions, value)?.to_string()
                    }
                };
                format!(
                    "{target} = {RUNTIME_GLOBAL}.append({target}, {}, {element});",
                    buffer.capacity
                )
            }
            // The block is read where the condition holds, the `<sce:else>`
            // where it does not (docs/adr/0055).
            AlgorithmStmt::If {
                cond,
                cond_spelling,
                then_body,
                else_body,
                else_location: _,
            } => {
                let chain = Chain::of(proven, &[cond.as_str()]);
                let mut text = format!(
                    "if ({}) {{ {} }}",
                    lowered((cond, cond_spelling.as_ref()), InferredType::Bool)?,
                    self.statements(then_body, depth, &chain.block(0))?
                        .join(" ")
                );
                if let Some(else_body) = else_body {
                    text.push_str(&format!(
                        " else {{ {} }}",
                        self.statements(else_body, depth, &chain.otherwise())?
                            .join(" ")
                    ));
                }
                text
            }
            // The condition is read where every turn starts, and the body where
            // it holds besides.
            AlgorithmStmt::While {
                cond,
                cond_spelling,
                body,
                ..
            } => {
                let turn = loop_entry(proven, body);
                format!(
                    "while ({}) {{ {} }}",
                    self.slot_at((cond, cond_spelling.as_ref()), InferredType::Bool, &turn)?,
                    self.statements(body, depth, &turn.and(&proves_written(cond, true)))?
                        .join(" ")
                )
            }
            // Each element of a list or of bytes, in order. The item is a local
            // of the function, and a record item is changed, as any record is,
            // by writing it again.
            AlgorithmStmt::Foreach {
                item,
                source,
                source_spelling,
                key,
                body,
                ..
            } => {
                check_name(self.algorithm, item)?;
                let written = (source.as_str(), source_spelling.as_ref());
                let source = source.trim();
                if self.imports.is_bounded_collection(source) {
                    // Not a gap to close: a `sce-static` statechart has no
                    // variable of this kind, so nothing could hand the
                    // function one to loop over; the table a statechart holds
                    // is a map, walked below (docs/adr/0108, D9).
                    return Err(refusal(
                        self.algorithm,
                        format!("<sce:foreach item=\"{item}\" in=\"{source}\">, a loop over a bounded-collection import, which a sce-static statechart cannot hold"),
                    ));
                }
                // A map or a set is walked by its entries in the order their
                // keys were first put (docs/adr/0108, D5): a map's item is each
                // value and its key each key, a set's item each key. The walk
                // reads the array the map held when the loop began, which a
                // put, a remove or a clear in the body replaces and never
                // changes (D6 item 3), so the array is held under a name of the
                // loop's own and no copy is taken.
                if let Some(held) = self.maps.get(source) {
                    let walked = format!("$w{depth}");
                    let counter = format!("$i{depth}");
                    let entry = format!("{walked}[{counter}]");
                    let mut bound = vec![if held.set {
                        format!("var {item} = {entry};")
                    } else {
                        format!("var {item} = {entry}[1];")
                    }];
                    if let Some(key) = key.as_deref().map(str::trim) {
                        check_name(self.algorithm, key)?;
                        if held.set {
                            return Err(refusal(
                                self.algorithm,
                                format!(
                                    "<sce:foreach in=\"{source}\" key=\"{key}\">, a key of a walk \
                                     over a set, whose item is its key"
                                ),
                            ));
                        }
                        bound.push(format!("var {key} = {entry}[0];"));
                    }
                    return Ok(format!(
                        "var {walked} = {source}; for (var {counter} = 0; {counter} < \
                         {walked}.length; {counter}++) {{ {} {} }}",
                        bound.join(" "),
                        self.statements(body, depth + 1, &loop_entry(proven, body))?
                            .join(" ")
                    ));
                }
                if let Some(key) = key {
                    return Err(refusal(
                        self.algorithm,
                        format!(
                            "<sce:foreach in=\"{source}\" key=\"{}\">, a key of a walk over no \
                             map",
                            key.trim()
                        ),
                    ));
                }
                if !self.iterable.contains(source) {
                    if !self.ctx.lookup_var(source).is_walked() {
                        return Err(algorithm_faults::walk_of_no_sequence(
                            written,
                            self.ctx,
                            self.imports.contexts(),
                        ));
                    }
                    // A sequence every lane walks and this lowering does not
                    // yet: a list a record holds.
                    return Err(refusal(
                        self.algorithm,
                        format!("<sce:foreach item=\"{item}\" in=\"{source}\">, which is not a list or bytes parameter or a list buffer"),
                    ));
                }
                let counter = format!("$i{depth}");
                format!(
                    "for (var {counter} = 0; {counter} < {source}.length; {counter}++) \
                     {{ var {item} = {source}[{counter}]; {} }}",
                    self.statements(body, depth + 1, &loop_entry(proven, body))?
                        .join(" ")
                )
            }
            // A map's statements write the map local or the `inout` parameter
            // again, as a buffer's append does: the library answers a new
            // array and never changes the one it is handed (docs/adr/0108, D3,
            // D5 and D10). One that names an outcome writes the map and the
            // outcome from the one answer; a put that names none fails
            // `capacity-exceeded` on a full map, as an append to a full buffer
            // does, and a remove that names none of a key that is absent
            // writes the map as it was.
            AlgorithmStmt::Put {
                target,
                key,
                key_spelling,
                expr,
                expr_spelling,
                outcome,
                ..
            } => {
                let map = target.trim();
                let element = format!("<sce:put target=\"{map}\">");
                let (place, capacity) = self.map_written(&element, map)?;
                let descriptor = self.put_descriptor(&element, &place)?;
                let key_place = place.map_key().ok_or_else(|| {
                    refusal(
                        self.algorithm,
                        format!("{element}, whose target has no key"),
                    )
                })?;
                let key = (key.as_str(), key_spelling.as_ref());
                let key = self.map_part(&element, key, &key_place.ty, proven)?;
                let value = match (place.map_value(), expr) {
                    (Some(value), Some(expr)) => {
                        let expr = (expr.as_str(), expr_spelling.as_ref());
                        format!(", {}", self.map_part(&element, expr, &value.ty, proven)?)
                    }
                    (None, None) => String::new(),
                    (Some(_), None) | (None, Some(_)) => {
                        return Err(refusal(
                            self.algorithm,
                            format!("{element}, which puts a value into a set or none into a map"),
                        ))
                    }
                };
                match outcome.as_deref().map(str::trim) {
                    Some(outcome) => format!(
                        "{{ var $wrote = {RUNTIME_GLOBAL}.mapPut({map}, {descriptor}, \
                         {capacity}, {key}{value}); {map} = $wrote.map; {outcome} = \
                         $wrote.outcome; }}"
                    ),
                    None => format!(
                        "{map} = {RUNTIME_GLOBAL}.mapPutOrFail({map}, {descriptor}, {capacity}, \
                         {key}{value});"
                    ),
                }
            }
            AlgorithmStmt::Remove {
                target,
                key,
                key_spelling,
                outcome,
                ..
            } => {
                let map = target.trim();
                let element = format!("<sce:remove target=\"{map}\">");
                let (place, _) = self.map_written(&element, map)?;
                let descriptor = self.read_descriptor(&element, &place)?;
                let key_place = place.map_key().ok_or_else(|| {
                    refusal(
                        self.algorithm,
                        format!("{element}, whose target has no key"),
                    )
                })?;
                let key = (key.as_str(), key_spelling.as_ref());
                let key = self.map_part(&element, key, &key_place.ty, proven)?;
                let removed = format!("{RUNTIME_GLOBAL}.mapRemove({map}, {descriptor}, {key})");
                match outcome.as_deref().map(str::trim) {
                    Some(outcome) => format!(
                        "{{ var $wrote = {removed}; {map} = $wrote.map; {outcome} = \
                         $wrote.outcome; }}"
                    ),
                    None => format!("{map} = {removed}.map;"),
                }
            }
            AlgorithmStmt::Clear { target, .. } => {
                let map = target.trim();
                let element = format!("<sce:clear target=\"{map}\">");
                let (place, _) = self.map_written(&element, map)?;
                // Held to a key the library reads, as a put and a remove are.
                self.read_descriptor(&element, &place)?;
                format!("{map} = [];")
            }
            // docs/adr/0209, D2: an instance holds the statements a static
            // statement makes, so none reaches a lowering.
            AlgorithmStmt::Static(_) => {
                return Err(refusal(
                    self.algorithm,
                    "a static statement of a generic, which only an instance decides \
                     (docs/adr/0209, D2),",
                ))
            }
            // docs/adr/0165, D7: refused by its name where the body is judged
            // ([`judge`]), so none reaches a lowering.
            AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => {
                return Err(refusal(
                    self.algorithm,
                    "a graph or a statement over one, which the ECMAScript lowering does not \
                     spell (docs/adr/0165, D7),",
                ))
            }
            // The body goes on only where the condition holds, and fails
            // `precondition` where it does not (SCE_FORGE.md §3.4.1).
            AlgorithmStmt::Require {
                cond,
                cond_spelling,
            } => format!(
                "{RUNTIME_GLOBAL}.require({}, {});",
                lowered((cond, cond_spelling.as_ref()), InferredType::Bool)?,
                quoted(cond.trim())
            ),
            // A call is judged as every lane judges the statement, against the
            // signature of the algorithm it names; what it answers is not kept,
            // and what it fails with is thrown through this function.
            AlgorithmStmt::Call {
                target,
                target_spelling,
                args,
                args_spelling,
            } => {
                let call = WrittenCall {
                    target: (target, target_spelling.as_ref()),
                    args,
                    args_spelling: args_spelling.as_ref(),
                };
                let called = self.reading(proven, |ctx| {
                    algorithm_faults::algorithm_called(
                        call,
                        self.imports.contexts(),
                        ExprTarget::Js,
                        ctx,
                        self.renames,
                        &|written, param, refusal| {
                            self.argument_told(written, param, &refusal, ctx)
                        },
                    )
                })?;
                let Some((callee, args)) = called else {
                    return Err(refusal(
                        self.algorithm,
                        format!(
                            "<sce:call target=\"{}\">, a method of a bounded-collection import, \
                             which a sce-static statechart cannot hold,",
                            target.trim()
                        ),
                    ));
                };
                format!("{}({});", callee.qualified_call, args.join(", "))
            }
            AlgorithmStmt::Return {
                expr: Some(expr),
                expr_spelling,
            } => {
                let returned = self.returned((expr, expr_spelling.as_ref()), proven)?;
                format!("return {returned};")
            }
            AlgorithmStmt::Return { expr: None, .. } => "return;".to_string(),
        })
    }
}

/// The error of `written` for what is `told` of it ([`Body::told`]): the
/// document's own fault where it is written, or that ECMAScript lowers it not.
fn placed(written: Written<'_>, told: Result<expr::Refusal, ForgeError>) -> ForgeError {
    match told {
        Ok(own) => ExpressionSite::new(written.0, written.1).place(own),
        Err(lack) => lack,
    }
}

/// The statement that writes the field `field` of the record `root` holds: the
/// record written again with that field changed.
fn field_set(root: &str, field: &str, value: &str) -> String {
    format!(
        "{root} = {RUNTIME_GLOBAL}.set({root}, {}, {value});",
        quoted(field)
    )
}

/// Whether `ty` is a parameter or a return this lowering can hold.
///
/// A composition no algorithm's slot holds yet
/// ([`AlgorithmValueType::algorithm_view`]: a union inside a list or an
/// optional value among them) is not held here either, and is refused by name
/// where it is met.
fn holds(ty: &AlgorithmValueType) -> bool {
    if ty.algorithm_view().is_err() {
        return false;
    }
    match ty {
        AlgorithmValueType::Scalar(_)
        | AlgorithmValueType::Text { .. }
        | AlgorithmValueType::Regexp { .. } => ty.scalar().is_some_and(has_a_value_form),
        // A byte string is the array of numbers an algorithm holds it as.
        AlgorithmValueType::Bytes { .. } => true,
        AlgorithmValueType::List { elem, .. } => match &**elem {
            AlgorithmValueType::Scalar(elem) => has_a_value_form(elem),
            // A list of unions is an array of the plain objects of their wire
            // form (docs/adr/0099, "Still open" item 2), as a list of records is
            // an array of theirs.
            AlgorithmValueType::Record { .. } | AlgorithmValueType::Union { .. } => true,
            AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::Param { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => false,
        },
        AlgorithmValueType::Record { .. } => true,
        // A union is the plain object of its wire form (docs/adr/0092, section
        // 7, the Interpreter row), held whole.
        AlgorithmValueType::Union { .. } => true,
        // A map or a set (docs/adr/0108, D5 and D10) is the array of its
        // entries, `[key, value]` of a map and the key of a set, a parameter
        // written in place lent in a holder of it ([`lower`]). A key or a value
        // this lowering does not spell is refused by name where a statement
        // writes one.
        AlgorithmValueType::Map { .. } | AlgorithmValueType::Set { .. } => true,
        // The Interpreter serves no decimal (docs/adr/0162, D12).
        AlgorithmValueType::Decimal(_) => false,
        // No slot of an algorithm holds a JSON object of no schema (docs/adr/0163,
        // "Amendment (2026-12-25)", A1), refused by the view above.
        AlgorithmValueType::JsonObject(_) => false,
        // A value of a member of an inductive document is no slot's yet
        // (docs/adr/0164, D13), refused by the view above.
        AlgorithmValueType::Inductive { .. } => false,
        // A value that may be absent is `null` or its present value
        // (docs/adr/0055): a number, a `bool`, a text, a value of an enum (its
        // declared name) or a record (a plain object). A byte string is the array
        // of numbers an algorithm holds it as, which a variable of a statechart
        // is not, and has no form here.
        AlgorithmValueType::Optional { elem } => holds_optional(elem),
        AlgorithmValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// Whether `ty` is a parameter this lowering can hold: what [`holds`] holds,
/// and a list of texts, which a parameter alone holds
/// ([`AlgorithmValueType::parameter_view`], docs/adr/0223, D6): the array of
/// the strings it is handed, each read as a `string` parameter is.
fn holds_parameter(ty: &AlgorithmValueType) -> bool {
    ty.is_list_of_texts() || holds(ty)
}

/// Whether this lowering holds an optional value of `elem`
/// ([`holds`]).
fn holds_optional(elem: &AlgorithmValueType) -> bool {
    match elem {
        AlgorithmValueType::Scalar(_)
        | AlgorithmValueType::Text { .. }
        | AlgorithmValueType::Regexp { .. }
        | AlgorithmValueType::Bytes { .. } => elem.scalar().is_some_and(has_a_value_form),
        AlgorithmValueType::Record { .. } => true,
        AlgorithmValueType::List { .. }
        | AlgorithmValueType::Map { .. }
        | AlgorithmValueType::Set { .. }
        | AlgorithmValueType::JsonObject(_)
        | AlgorithmValueType::Inductive { .. }
        | AlgorithmValueType::Optional { .. }
        | AlgorithmValueType::Union { .. }
        | AlgorithmValueType::Decimal(_) => false,
        AlgorithmValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The judges of the body, run before [`lower`] reads it, as every backend's
/// route runs them before the backend renders the body
/// ([`crate::forge::algorithm_judgement::judge_algorithm_body`]; docs/adr/0092, "Decided while landing step
/// 5" item 1): a name nothing declares called or read
/// (`forge::algorithm_names`), a value that may be absent read where no
/// test proves it present, a field of a union read where no test proves its case, a write of a union, a
/// local built as no case, an end a path reaches without a return, an integer
/// operation the range analysis cannot prove safe in a body that does not
/// declare `may-fail`, a number where an enum value is declared, and an
/// optional record of another schema are each refused with the judge's own
/// diagnostic, in the document. The lowering reads the body as they admitted it.
pub fn judge(m: &AlgorithmModel, imports: &Imports) -> Result<(), ForgeError> {
    // A call of a codec is judged as every route judges it, and refused by name
    // here, since the ECMAScript lowering calls no codec yet (docs/adr/0205, D7).
    crate::forge::codec_call::reject_in_interpreter(m, &imports.contexts)?;
    // A call of an algorithm that returns a text or a byte string likewise: the
    // ECMAScript lowering appends no value a call answers yet (docs/adr/0210,
    // D7).
    crate::forge::buffer_call::reject_in_interpreter(m, &imports.contexts)?;
    crate::forge::algorithm_judgement::judge_algorithm_body(m, &imports.contexts)?;
    // docs/adr/0165, D7 and its amendment of 2026-12-22: a graph of the body,
    // or a statement over one, by its name, as a statechart's is here.
    crate::forge::graph::algorithm_unlowered(m, LOWERED_DATAMODEL)?;
    Ok(())
}

/// The refusal of a decimal this lowering meets (docs/adr/0162, D12): an
/// ECMAScript number is binary, so one is refused by name, as a statechart that
/// holds one is. The lowering's own and no judgement of the document, which the
/// formal model reads too and holds a decimal in (D13).
fn refuse_decimal(m: &AlgorithmModel) -> Result<(), ForgeError> {
    if let Some(site) = crate::forge::decimal_lanes::first_in_algorithm(m) {
        let why = crate::forge::value_type::decimal_unserved(
            &site.decimal.to_string(),
            &format!("the {LOWERED_DATAMODEL} lowering"),
        );
        return Err(GenerateError::unsupported(format!(
            "the algorithm `{}`: {}: {why}",
            m.name, site.place
        ))
        .into());
    }
    Ok(())
}

/// The ECMAScript function `m` lowers to, as an expression —
/// `function (a, b) { … }` — on one line, for the attribute that carries it.
///
/// A constant is a `var` of a function that closes over it, so the table is
/// built once, when the algorithm is installed, and not on every call.
///
/// Refused by name, never passed on half lowered: a parameter or a return of a
/// type with no form here, and every statement it does not spell. The body is
/// one [`judge`] has admitted: the lowering reads a union's fields where the
/// judge proved their cases, and closes its end where the judge proved it
/// unreached.
pub(crate) fn lower(m: &AlgorithmModel, imports: &Imports) -> Result<String, ForgeError> {
    refuse_decimal(m)?;
    let mut params = Vec::new();
    let mut iterable: HashSet<&str> = HashSet::new();
    let mut maps: HashMap<&str, MapHeld> = HashMap::new();
    // Each `inout` map or set parameter, by name, with the holder the caller
    // lends it in (docs/adr/0108, D6 item 2): `{map, capacity}`, the array of
    // its entries and the bound of the variable it is (`JsTarget::in_place_call`).
    let mut lent: Vec<(&str, String)> = Vec::new();
    for (index, param) in m.signature.params.iter().enumerate() {
        check_name(&m.name, &param.name)?;
        if !holds_parameter(&param.sce_type) {
            return Err(refusal(
                &m.name,
                format!(
                    "the parameter `{}` of type `{}`",
                    param.name,
                    param.sce_type.as_attr()
                ),
            ));
        }
        let is_bytes = matches!(param.sce_type, AlgorithmValueType::Bytes { .. });
        if param.sce_type.list_elem().is_some() || is_bytes {
            iterable.insert(&param.name);
        }
        // A map or a set is the array of its entries (docs/adr/0108, D10). One
        // lent to be read is that array, and one written in place arrives in
        // the holder its caller lends, read into a local of the parameter's
        // name and left there again when the function returns.
        if param.sce_type.map_key().is_some() {
            let set = matches!(param.sce_type, AlgorithmValueType::Set { .. });
            if param.written_in_place() {
                let holder = format!("$lent{index}");
                maps.insert(
                    param.name.as_str(),
                    MapHeld {
                        capacity: Some(format!("{holder}.capacity")),
                        set,
                    },
                );
                params.push(holder.clone());
                lent.push((param.name.as_str(), holder));
                continue;
            }
            maps.insert(
                param.name.as_str(),
                MapHeld {
                    capacity: None,
                    set,
                },
            );
        }
        params.push(param.name.clone());
    }
    // A map or a set local starts empty, and a put into it is held to the bound
    // its type states (docs/adr/0108, D5).
    for binding in m.body_bindings() {
        let AlgorithmBinding::Local { name, sce_type } = binding else {
            continue;
        };
        if sce_type.map_key().is_none() {
            continue;
        }
        let Some(capacity) = sce_type.stated_outer_bound().map(|bound| bound.max) else {
            return Err(refusal(
                &m.name,
                format!(
                    "the local `{name}` of type `{}`, which states no bound",
                    sce_type.as_attr()
                ),
            ));
        };
        check_name(&m.name, name)?;
        maps.insert(
            name,
            MapHeld {
                capacity: Some(capacity.to_string()),
                set: matches!(sce_type, AlgorithmValueType::Set { .. }),
            },
        );
    }
    let mut buffers = HashMap::new();
    collect_buffers(&m.body, &mut buffers);
    // A list buffer is walked as a list parameter is (SCE_FORGE.md §4.12, v2):
    // the parser has refused a loop that appends to the buffer it walks, so
    // the array the loop reads is not written while it reads it. A byte
    // buffer and a text buffer are walked by no backend.
    iterable.extend(
        buffers
            .iter()
            .filter(|(_, buffer)| {
                !matches!(buffer.element, BufferElement::Byte | BufferElement::Text)
            })
            .map(|(name, _)| *name),
    );

    let types = AlgorithmTypes::collect(m, &imports.contexts)?;
    types.refuse_optional(LOWERED_DATAMODEL, &holds_optional)?;
    let mut ctx = types.type_ctx(m, &imports.contexts);
    // An integer here is exact and may be a BigInt; one leaves the function as
    // the value it is, and a statechart that takes it from a call is the one
    // that checks it ([`TypeCtx::exact_integers`]).
    ctx.exact_integers = true;
    let renames = imports.renames();

    let return_ty = match &m.signature.return_type {
        None => InferredType::Unknown,
        // A `bytes` return is a buffer returned by name, like a list.
        Some(AlgorithmValueType::Bytes { .. }) => InferredType::Unknown,
        Some(ty) if !holds(ty) => {
            return Err(refusal(
                &m.name,
                format!("a return of type `{}`", ty.as_attr()),
            ))
        }
        Some(
            ty @ (AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }),
        ) => ty
            .scalar()
            .map_or(InferredType::Unknown, InferredType::from_sce_type),
        // A list and a union are returned by name, never judged as an operand
        // (SCE_FORGE.md §4.12; docs/adr/0092, "Decided while landing step 5"
        // item 4), and so is a map or a set, the array of a local's entries
        // (docs/adr/0108, D5). A decimal is held by no algorithm the
        // Interpreter lowers, and was refused above (`holds`).
        Some(
            AlgorithmValueType::List { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. },
        ) => InferredType::Unknown,
        // An optional return takes `null`, a value of its element or an optional
        // value (docs/adr/0055).
        Some(AlgorithmValueType::Optional { elem }) => {
            InferredType::Optional(OptionalElem::of_value(elem))
        }
        Some(AlgorithmValueType::Record { alias }) => {
            let Some(record) = imports.record(alias) else {
                return Err(refusal(
                    &m.name,
                    format!("a return of the record `{alias}`, which no event-schema import names"),
                ));
            };
            InferredType::Record(record.id)
        }
        Some(AlgorithmValueType::Param { .. }) => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    };
    let records: HashMap<&str, &str> = types
        .records
        .iter()
        .map(|(name, alias, _)| (*name, *alias))
        .collect();
    let optional_records: HashMap<&str, &str> = types
        .optional_records
        .iter()
        .map(|&(name, alias, _)| (name, alias))
        .collect();

    let returned_bound = m
        .signature
        .returns_text()
        .then(|| returned_text_bound(m))
        .transpose()?;
    let body = Body {
        algorithm: &m.name,
        ctx: &ctx,
        renames: &renames,
        return_ty,
        returned_bound,
        imports,
        records,
        optional_records,
        buffers,
        iterable,
        returns: m.signature.return_type.as_ref(),
        output: m.output_buffer(),
        unions: types.union_rules(),
        maps,
        may_fail: m.signature.may_fail,
    };
    let mut statements = body.statements(&m.body, 0, &Facts::none())?;
    // docs/adr/0092, section 6.1 item 4: a body that ends where the tests of a
    // union's tag have returned on every case ends at a point the judge proved
    // no path passes. A function that runs past its last statement answers
    // `undefined`, which a caller would take as the value; the point is closed
    // by a throw that says it is not reached, as every backend closes it.
    if ends_unreached(m) {
        statements.push(format!(
            "throw new {HELD_ERROR}({});",
            quoted(&unreached_end_reason(&m.name))
        ));
    }
    // docs/adr/0108, D6 item 2: each map written in place is read out of the
    // holder it was lent in and left in it again however the body ends, so the
    // caller, which writes its variable from the holder only once the call has
    // returned, sees every write of the call at once. The body cannot fail
    // (`algorithm/inout-on-may-fail`), and a holder the call threw out of is
    // read by no one.
    let body_text = if lent.is_empty() {
        statements.join(" ")
    } else {
        let taken: Vec<String> = lent
            .iter()
            .map(|(name, holder)| format!("var {name} = {holder}.map;"))
            .collect();
        let left: Vec<String> = lent
            .iter()
            .map(|(name, holder)| format!("{holder}.map = {name};"))
            .collect();
        format!(
            "{} try {{ {} }} finally {{ {} }}",
            taken.join(" "),
            statements.join(" "),
            left.join(" ")
        )
    };
    let function = format!("function ({}) {{ {body_text} }}", params.join(", "));
    if m.consts.is_empty() {
        return Ok(function);
    }
    Ok(format!(
        "(function () {{ {}return {function}; }})()",
        consts(m)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ForgeDocument;

    /// An algorithm that imports nothing.
    fn no_imports() -> Imports {
        Imports {
            contexts: Vec::new(),
        }
    }

    /// An algorithm document whose `<sce:body>` is `body`, taking `params` and
    /// returning a `uint8`.
    fn document(may_fail: bool, params: &str, body: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    {params}
    <sce:return type="uint8"{fail}/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>"#,
            fail = if may_fail { r#" may-fail="true""# } else { "" }
        )
    }

    fn lowered(may_fail: bool, params: &str, body: &str) -> Result<String, String> {
        let text = document(may_fail, params, body);
        let parsed = crate::forge::parser::parse_forge(
            &text,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|e| panic!("the probe does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = parsed else {
            panic!("the probe is not an algorithm");
        };
        lower(&algorithm, &no_imports()).map_err(|e| e.to_string())
    }

    const KIND: &str = r#"<sce:param name="kind" type="uint8"/>"#;

    /// The scalar core, as one function on one line: a local, a conditional
    /// assignment, a return — the shape of `days_in_month` and every `sync_*`
    /// algorithm.
    #[test]
    fn the_scalar_core_becomes_a_function() {
        let function = lowered(
            false,
            KIND,
            r#"<sce:var name="days" type="uint8" init="31"/>
    <sce:if cond="kind === 2"><sce:assign target="days" expr="28"/></sce:if>
    <sce:return expr="days"/>"#,
        )
        .expect("lowers");
        assert_eq!(
            function,
            "function (kind) { var days = 31; if (kind === 2) { days = 28; } return days; }"
        );
        assert!(!function.contains('\n'));
    }

    /// docs/adr/0213, D11: a local may take the name the library had, which the
    /// lowering refused before the library was given a `$`, and the name of an
    /// object of the language, which the function reads as the library holds
    /// it and never by its own name. Turns red where the lowering keeps either
    /// name from a local.
    #[test]
    fn a_local_may_be_named_as_the_library_was_and_as_an_object_of_the_language() {
        let named = |name: &str| {
            lowered(
                false,
                KIND,
                &format!(
                    r#"<sce:var name="{name}" type="uint8" init="31"/>
    <sce:if cond="kind === 2"><sce:assign target="{name}" expr="28"/></sce:if>
    <sce:return expr="{name}"/>"#
                ),
            )
        };
        assert_eq!(
            named("SceStatic").expect("lowers"),
            "function (kind) { var SceStatic = 31; if (kind === 2) { SceStatic = 28; } return \
             SceStatic; }"
        );
        assert_eq!(
            named("Math").expect("lowers"),
            "function (kind) { var Math = 31; if (kind === 2) { Math = 28; } return Math; }"
        );
    }

    /// A `may-fail` algorithm checks every integer operation, and a
    /// `<sce:require>` throws where its condition does not hold — the function
    /// fails, which the statechart that called it answers as it does an
    /// overflow of its own.
    #[test]
    fn a_may_fail_algorithm_checks_its_operations_and_its_preconditions() {
        let function = lowered(
            true,
            KIND,
            r#"<sce:require cond="kind &gt;= 1 &amp;&amp; kind &lt;= 9"/>
    <sce:return expr="kind + 1"/>"#,
        )
        .expect("lowers");
        assert!(
            function
                .contains("$SceStatic.require(kind >= 1 && kind <= 9, 'kind >= 1 && kind <= 9');"),
            "{function}"
        );
        assert!(
            function.contains("return $SceStatic.U8.add(kind, 1);"),
            "{function}"
        );
    }

    /// The algorithm document whose body is `body`, taking `params` and returning
    /// the `string[8]` the body builds in a text buffer.
    fn text_buffer_lowered(may_fail: bool, params: &str, body: &str) -> String {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    {params}
    <sce:return type="string[8]"{fail}/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>"#,
            fail = if may_fail { r#" may-fail="true""# } else { "" }
        );
        let parsed = crate::forge::parser::parse_forge(
            &text,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|e| panic!("the probe does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = parsed else {
            panic!("the probe is not an algorithm");
        };
        lower(&algorithm, &no_imports()).unwrap_or_else(|e| panic!("the probe is refused: {e}"))
    }

    /// A text buffer (docs/adr/0184, D3) is the string it holds: it starts
    /// empty, a text is appended whole and a code point as its character,
    /// each held to the bound in the UTF-8 bytes `len` reads, and it is
    /// returned by name. Every `len` of it, on either side of a comparison,
    /// reads those bytes, never the string's `length` in UTF-16 units, which
    /// counts `\u{e9}` as one where the bound counts two.
    #[test]
    fn a_text_buffer_is_the_string_it_holds() {
        let function = text_buffer_lowered(
            false,
            r#"<sce:param name="b" type="uint8"/>"#,
            r#"<sce:var name="out" type="string[8]"/>
    <sce:append target="out" expr="'K-'"/>
    <sce:append target="out" expr="65 + (b % 26)"/>
    <sce:if cond="2 &lt; len(out) &amp;&amp; len(out) &lt; 6">
      <sce:append target="out" expr="233"/>
    </sce:if>
    <sce:return expr="out"/>"#,
        );
        for held in [
            "var out = '';",
            "out = $SceStatic.appendText(out, 8, 'K-');",
            "out = $SceStatic.appendCodePoint(out, 8, ",
            "$SceStatic.utf8Length(out) < 6",
            "out = $SceStatic.appendCodePoint(out, 8, 233);",
            "return out;",
        ] {
            assert!(function.contains(held), "no `{held}` in {function}");
        }
        assert_eq!(
            function.matches("$SceStatic.utf8Length(out)").count(),
            2,
            "each `len(out)` reads the bytes appended: {function}"
        );
        assert!(
            !function.contains("out.length"),
            "a text buffer's length is no count of UTF-16 units: {function}"
        );
        assert!(
            !function.contains("appendScalar"),
            "a body that is not may-fail checks no code point: {function}"
        );
    }

    /// A text local that states an `init` is a value and no buffer, on this lane
    /// as on every other: it starts at its `init`, is written by an assignment
    /// and is returned as any text is. Read as a buffer, it started empty
    /// whatever the `init` said. A local of `regexp[N]`, which is never a buffer,
    /// is the same.
    #[test]
    fn a_text_local_starts_at_its_initial_value() {
        let function = text_buffer_lowered(
            false,
            r#"<sce:param name="tag" type="string[8]"/><sce:param name="flag" type="bool"/>"#,
            r#"<sce:var name="held" type="string[8]" init="'none'"/>
    <sce:if cond="flag"><sce:assign target="held" expr="tag"/></sce:if>
    <sce:return expr="held"/>"#,
        );
        assert_eq!(
            function,
            "function (tag, flag) { var held = 'none'; if (flag) { held = tag; } \
             return $SceStatic.bounded(held, 8); }"
        );
        let function = lowered(
            false,
            r#"<sce:param name="rule" type="regexp[16]"/>"#,
            r#"<sce:var name="held" type="regexp[16]" init="rule"/>
    <sce:return expr="len(held)"/>"#,
        )
        .expect("lowers");
        assert_eq!(
            function,
            "function (rule) { var held = rule; return $SceStatic.utf8Length(held); }"
        );
    }

    /// A text returned whole is held to the bound the return states, whether or
    /// not the algorithm declares `may-fail`, as every generated algorithm holds
    /// one (docs/adr/0184, D1): the longer one throws `capacity-exceeded`. Red
    /// where a return hands back the text as it is.
    #[test]
    fn a_text_returned_whole_is_held_to_the_returns_bound() {
        for may_fail in [false, true] {
            let function = text_buffer_lowered(
                may_fail,
                r#"<sce:param name="name" type="string[16]"/>"#,
                r#"<sce:return expr="name"/>"#,
            );
            assert_eq!(
                function,
                "function (name) { return $SceStatic.bounded(name, 8); }"
            );
        }
    }

    /// A `may-fail` body checks the code point it appends, which fails
    /// `out-of-range` where it is no Unicode scalar value.
    #[test]
    fn a_may_fail_text_buffer_checks_the_code_point_it_appends() {
        let function = text_buffer_lowered(
            true,
            r#"<sce:param name="cp" type="uint32"/>"#,
            r#"<sce:var name="out" type="string[8]"/>
    <sce:append target="out" expr="cp"/>
    <sce:return expr="out"/>"#,
        );
        assert!(
            function.contains("out = $SceStatic.appendScalar(out, 8, cp);"),
            "{function}"
        );
    }

    /// A list parameter is an array read by `foreach`, `len` and an index, and
    /// the item of a `foreach` is a local of the function. The counter is named
    /// by the depth, so a loop inside a loop has its own.
    #[test]
    fn a_list_parameter_is_read_by_foreach_len_and_an_index() {
        let function = lowered(
            true,
            r#"<sce:param name="xs" type="list&lt;int32&gt;[64]"/>"#,
            r#"<sce:var name="total" type="uint8" init="0"/>
    <sce:foreach item="x" in="xs">
      <sce:foreach item="y" in="xs">
        <sce:assign target="total" expr="total + 1"/>
      </sce:foreach>
    </sce:foreach>
    <sce:return expr="total"/>"#,
        )
        .expect("lowers");
        assert!(
            function.contains(
                "for (var $i0 = 0; $i0 < xs.length; $i0++) { var x = xs[$i0]; \
                 for (var $i1 = 0; $i1 < xs.length; $i1++) { var y = xs[$i1];"
            ),
            "{function}"
        );
    }

    /// A buffer is an array that starts empty and is written again with each
    /// element appended, held to the capacity it declared, and is returned by
    /// name.
    #[test]
    fn a_buffer_is_appended_to_within_its_capacity_and_returned_by_name() {
        let text = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="list&lt;uint8&gt;" returns-max-size="4"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint8&gt;" capacity="4"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>"#;
        let parsed = crate::forge::parser::parse_forge(
            text,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|e| panic!("the probe does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = parsed else {
            panic!("the probe is not an algorithm");
        };
        let function = lower(&algorithm, &no_imports()).expect("lowers");
        assert_eq!(
            function,
            "function (n) { var out = []; out = $SceStatic.append(out, 4, n); return out; }"
        );
    }

    /// The function `document`, an algorithm document that imports nothing,
    /// lowers to.
    fn lowered_document(document: &str) -> Result<String, String> {
        let parsed = crate::forge::parser::parse_forge(
            document,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|e| panic!("the probe does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = parsed else {
            panic!("the probe is not an algorithm");
        };
        lower(&algorithm, &no_imports()).map_err(|e| e.to_string())
    }

    /// docs/adr/0108, D5, D6 and D10: a map or a set is the array of its
    /// entries. A parameter lent to be read is the caller's array, read through
    /// the library. One declared `inout` arrives in a holder: it is read out
    /// of it into a local of its name, written again by each statement, and
    /// left in the holder however the function returns. A local starts empty,
    /// and a walk reads the array the map held when the loop began, its value
    /// and its key from each entry, under names of the loop's own.
    #[test]
    fn a_map_is_an_array_lent_whole_and_written_back_through_its_holder() {
        let read = lowered_document(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="m" type="map&lt;uint32, uint32&gt;[64]"/>
    <sce:param name="k" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="has(m, k)"/>
  </sce:body>
</scxml>"#,
        )
        .expect("lowers");
        assert_eq!(
            read,
            "function (m, k) { return $SceStatic.mapHas(m, {key: 'integer'}, k); }"
        );

        let written = lowered_document(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="m" type="map&lt;uint32, uint32&gt;[64]" inout="true"/>
    <sce:param name="k" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="set&lt;uint32&gt;[4]"/>
    <sce:var name="last" type="uint32" init="0"/>
    <sce:remove target="m" key="k"/>
    <sce:foreach in="m" item="v" key="at">
      <sce:assign target="last" expr="at"/>
    </sce:foreach>
    <sce:clear target="seen"/>
    <sce:return expr="last"/>
  </sce:body>
</scxml>"#,
        )
        .expect("lowers");
        for part in [
            "function ($lent0, k) { var m = $lent0.map; try { ",
            "var seen = [];",
            "m = $SceStatic.mapRemove(m, {key: 'integer'}, k).map;",
            "var $w0 = m; for (var $i0 = 0; $i0 < $w0.length; $i0++) { var v = \
             $w0[$i0][1]; var at = $w0[$i0][0];",
            "seen = [];",
            " } finally { $lent0.map = m; } }",
        ] {
            assert!(written.contains(part), "`{part}` in {written}");
        }
    }

    /// docs/adr/0108, D1 and D3: a map keyed by a record is read and written
    /// at the record named whole, `has(m, r)`, `m[r]` and `<sce:put key="r">`,
    /// each handed to the library with the key's type, the record's fields in
    /// its schema's order, which writes the key's canonical text as a
    /// statechart's map does (`keyText`). The algorithm that keeps each peer's
    /// latest generation, keyed by a record of two `uint64` halves, is judged
    /// and lowered from beside the documents it imports.
    #[test]
    fn a_map_keyed_by_a_record_is_read_and_written_at_the_record_named_whole() {
        let dir = std::path::Path::new(crate::PACKAGE_DIR).join("tests/fixtures/static_datamodel");
        let text = std::fs::read_to_string(dir.join("algorithm_take_generation.scxml"))
            .expect("read the algorithm");
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &text,
            crate::document_source::DocumentLabel::symmetric("algorithm_take_generation"),
        )
        .unwrap_or_else(|e| panic!("the algorithm does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = &parsed.document else {
            panic!("the document is not an algorithm");
        };
        let imports = Imports::resolve(&algorithm.name, &parsed.imports, &dir, "probe")
            .unwrap_or_else(|e| panic!("the imports resolve: {}", e.error));
        judge(algorithm, &imports).unwrap_or_else(|e| panic!("the body is judged: {e}"));
        let function = lower(algorithm, &imports).unwrap_or_else(|e| panic!("lowers: {e}"));
        let key = "{key: {record: [['low', 'integer'], ['high', 'integer']]}}";
        for part in [
            format!("$SceStatic.mapHas(resets, {key}, peer)"),
            format!("$SceStatic.mapGet(resets, {key}, peer)"),
            format!(
                "{{ var $wrote = $SceStatic.mapPut(resets, {key}, $lent0.capacity, peer, \
                 generation); resets = $wrote.map; stored = $wrote.outcome; }}"
            ),
        ] {
            assert!(function.contains(&part), "`{part}` in {function}");
        }
    }

    /// The function the fixture algorithm `file` lowers to, judged and lowered
    /// from beside the documents it imports.
    fn lowered_fixture(file: &str) -> String {
        let dir = std::path::Path::new(crate::PACKAGE_DIR).join("tests/fixtures/static_datamodel");
        let text = std::fs::read_to_string(dir.join(file)).expect("read the algorithm");
        let stem = file.trim_end_matches(".scxml");
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &text,
            crate::document_source::DocumentLabel::symmetric(stem),
        )
        .unwrap_or_else(|e| panic!("{file} does not parse: {e:?}"))
        .expect("an algorithm document");
        let ForgeDocument::Algorithm(algorithm) = &parsed.document else {
            panic!("{file} is not an algorithm");
        };
        let imports = Imports::resolve(&algorithm.name, &parsed.imports, &dir, stem)
            .unwrap_or_else(|e| panic!("the imports of {file} resolve: {}", e.error));
        judge(algorithm, &imports).unwrap_or_else(|e| panic!("the body of {file} is judged: {e}"));
        lower(algorithm, &imports).unwrap_or_else(|e| panic!("{file} lowers: {e}"))
    }

    /// docs/adr/0207, D4, D5 and D6: a put into a map or a set whose type
    /// names its order is handed the function the comparison is installed as,
    /// found by the algorithm's own import of it, after the key in the
    /// descriptor the library reads the map by: a map lent to be written in
    /// place, a map the algorithm returns and a set it builds for itself. A
    /// put into a map of the put order names none, and neither does a read.
    #[test]
    fn a_put_into_an_ordered_map_is_handed_the_function_its_import_names() {
        let lent = lowered_fixture("algorithm_rank_entry.scxml");
        let put = "{ var $wrote = $SceStatic.mapPut(ranked, {key: 'integer', order: \
                   $SceStatic.algorithms.id_after}, $lent0.capacity, id, amount); ranked = \
                   $wrote.map; stored = $wrote.outcome; }";
        assert!(lent.contains(put), "`{put}` in {lent}");

        let returned = lowered_fixture("algorithm_ranked_above.scxml");
        let put = "kept = $SceStatic.mapPutOrFail(kept, {key: 'integer', order: \
                   $SceStatic.algorithms.id_before}, 2, id, amount);";
        assert!(returned.contains(put), "`{put}` in {returned}");
        assert!(
            !returned.contains("$SceStatic.algorithms.id_after"),
            "a map that is only walked is handed no comparison: {returned}"
        );

        let built = lowered_fixture("algorithm_highest_id.scxml");
        let put = "ids = $SceStatic.mapPutOrFail(ids, {key: 'integer', set: true, order: \
                   $SceStatic.algorithms.id_after}, 5, id);";
        assert!(built.contains(put), "`{put}` in {built}");

        let unordered = lowered_fixture("algorithm_amounts_above.scxml");
        assert!(
            unordered.contains("$SceStatic.mapPutOrFail(kept, {key: 'integer'}, 2, id, amount);"),
            "a map of the put order names no comparison: {unordered}"
        );
    }

    /// A construct with no lowering yet is named, and the algorithm is not
    /// passed on half lowered.
    #[test]
    fn what_it_cannot_spell_yet_is_refused_by_name() {
        let bytes = lowered(
            false,
            r#"<sce:param name="data" type="bytes[256]"/>"#,
            r#"<sce:if cond="data === 'abc'"><sce:return expr="1"/></sce:if>
    <sce:return expr="0"/>"#,
        )
        .expect_err("a bytes literal has no form here");
        assert!(
            bytes.contains("probe") && bytes.contains("`bytes` value"),
            "{bytes}"
        );

        // A word ECMAScript reserves, as the item of a loop: it is refused where
        // the document is read, as a parameter, a local and a constant of that
        // name are, for every backend, and never reaches the lowering.
        let text = document(
            true,
            r#"<sce:param name="xs" type="list&lt;int32&gt;[64]"/>"#,
            r#"<sce:var name="total" type="uint8" init="0"/>
    <sce:foreach item="debugger" in="xs">
      <sce:assign target="total" expr="total + 1"/>
    </sce:foreach>
    <sce:return expr="total"/>"#,
        );
        let keyword = crate::forge::parser::parse_forge(
            &text,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .expect_err("a keyword cannot be the item of a loop")
        .error
        .to_string();
        assert!(
            keyword.contains("'debugger' is a reserved word in ecmascript"),
            "{keyword}"
        );
        for kept in ["debugger", "function", "undefined"] {
            assert!(check_name("probe", kept).is_err(), "{kept}");
        }
        for free in ["total", "Math", "String"] {
            assert!(check_name("probe", free).is_ok(), "{free}");
        }
    }

    #[test]
    fn a_symbol_holds_only_what_an_identifier_can() {
        assert_eq!(symbol("days_in_month"), "days_in_month");
        assert_eq!(symbol("sync-failure.v2"), "sync_failure_v2");
        assert_eq!(quoted("it's a\\b"), r"'it\'s a\\b'");
        // The one quoter writes a line separator (U+2028) and a control
        // character (U+0001) as `\u` escapes, which this module's own quoter
        // had left raw. The expected text is assembled so that no escape of
        // this file's own source stands for either character.
        let line_separator = char::from_u32(0x2028).expect("a character");
        let expected = ["'a", "\\", "u2028b", "\\", "u0001'"].concat();
        assert_eq!(quoted(&format!("a{line_separator}b\u{1}")), expected);
    }
}
