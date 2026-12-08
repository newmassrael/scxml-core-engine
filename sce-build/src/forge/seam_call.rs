// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A statechart's call of a seam (docs/adr/0170, the amendment of order step 6).
//!
//! A `sce-static` statechart imports a seam as it imports any document, and calls
//! an operation of it that answers a value by a host-run invocation of the type
//! SCE serves, `sce:seam`, that names the operation:
//!
//! ```xml
//! <sce:import kind="seam" src="stock.scxml" as="stock"/>
//! ...
//! <invoke type="sce:seam" id="reserve" sce:operation="stock.reserve">
//!   <param name="wanted" expr="3"/>
//! </invoke>
//! ```
//!
//! The build does six things with it:
//!
//! - **It refuses what a call cannot be** (item 3): its shape where the
//!   `<invoke>` is written ([`read`]), and what it names where the imports
//!   resolve ([`resolve`]): an alias no seam import names, an operation the seam
//!   does not declare, one with no result, a `<param>` of no parameter, given
//!   twice or missing, and a type a call does not carry (a handle and a fixed
//!   array; a byte string and a text it carries, the amendment for a call that
//!   carries a byte string and a text). Each is
//!   `validation/seam-call`; an import of a seam under any data model but
//!   `sce-static` is `scxml/static-datamodel-rule` (item 1). An enumeration
//!   is carried as the enumeration the statechart imports from the document
//!   the seam imports it from, judged by the resolved source (the amendment
//!   for the first seam written above another, item 1).
//! - **It derives the call's records** (item 4): the request, one field per
//!   parameter, and the completion, the one field `result`
//!   ([`SeamCallInvoke::request`], [`SeamCallInvoke::result`]), which the
//!   invocation's request and completion are, as a typed request's and result's
//!   are (`crate::model::UnsupportedInvokeInfo::request_record`): so the start
//!   site holds each argument to its parameter, and `done.invoke.<id>` carries
//!   `_event.data.result`, typed by the result.
//! - **It serves the type** where the build decides which invocations a host
//!   serves (`crate::host_processor_analyzer::declare_host_surfaces`, item 2), with
//!   the two events a breach of the operation's contract raises, [`CONTRACT_EVENT`]
//!   and [`TIMEOUT_EVENT`] (items 5 and 6).
//! - **It writes the Rust call** (items 6 and 9): the machine's host answers the
//!   checked caller of each seam it imports (`rust_seams_trait`), and the start
//!   site calls the operation through it and delivers its result or its breach
//!   as the start's completion (`rust_call_sites`).
//! - **It writes the C11 call** (the amendment for a C11 machine that calls a
//!   seam): the machine's host table answers the checked caller of each seam it
//!   imports ([`c11_host_members`]), and the start site holds each argument in
//!   the type the seam's header takes it in, calls the operation through that
//!   caller and delivers its result or its breach as the start's completion
//!   ([`c11_call_sites`]). An action's call is written by the same rule
//!   ([`C11SeamAct`]).
//! - **It refuses a lane that calls no seam** ([`refuse_unserved`], item 11):
//!   Rust and C11 call one; every other backend, and the Interpreter, refuses
//!   the machine by name at the import, as does a machine whose seam the build
//!   did not read, which a document parsed without its imports is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::forge::error::{ForgeError, GenerateError, Located, SourceLocation, ValidationError};
use crate::forge::model::{
    EnumModel, EventSchemaModel, ForgeDocument, ForgeImport, ForgeKind, ParsedForge, SceType,
    SeamModel, SeamOperation, SeamType, SCE_NAMESPACE,
};
use crate::forge::sensitivity::FieldMarks;
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::{ScopedRecord, TypeScope, ValueType};
use crate::generator::Language;
use crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM;
use crate::model::{Datamodel, Invoke, SCXMLModel, UnsupportedInvokeInfo};
use crate::scxml_semantic::ScxmlSemanticError;

/// The `type` of a host-run invocation that calls an operation of a seam
/// (docs/adr/0170, the amendment of order step 6, item 2). The `sce:` prefix is
/// SCE's, so no host declares or registers it.
pub const SEAM_INVOKE_TYPE: &str = "sce:seam";

/// The `sce:` attribute of the `<invoke>` that names the operation it calls,
/// `<alias>.<operation>`.
pub const OPERATION_ATTRIBUTE: &str = "operation";

/// The event a breach of a clause the call checks raises (item 5).
pub const CONTRACT_EVENT: &str = "error.seam.contract";

/// The event a result later than the operation's `<sce:returns within>`
/// raises (item 5).
pub const TIMEOUT_EVENT: &str = "error.seam.timeout";

/// The one field of a call's completion record (item 4).
pub const RESULT_FIELD: &str = "result";

/// The lanes whose machine calls a seam (item 11): Rust's, whose bodies Kani
/// proves, and C11's, whose bodies CBMC proves (docs/adr/0170, the amendment of
/// order step 4, and the amendment for a C11 machine that calls a seam). C++
/// joins over a C11 body once its machine has what these two have: the site
/// that starts a call through the seam's checked caller, and the delivery of
/// its completion.
pub const SEAM_CALL_LANES: &[HostLane] = &[
    HostLane::Generated(Language::Rust),
    HostLane::Generated(Language::C11),
];

/// A seam a statechart imports, by its alias, as the build read it.
#[derive(Debug, Clone)]
pub struct ImportedSeam {
    /// The alias the import names it by.
    pub alias: String,
    /// The seam document, checked as its own check checks it.
    pub seam: SeamModel,
    /// The line of the `<sce:import>`.
    pub line: Option<u32>,
    /// The enumerations the seam imports, by the alias the seam imports each
    /// under, each with the document it is and the statechart's import of that
    /// document ([`CallEnum`]).
    pub enums: BTreeMap<String, CallEnum>,
    /// The records the operations of the seam answer, by the alias of their
    /// import (docs/adr/0170, the amendment in order step 5): what a call of
    /// one carries field by field (the amendment of 2026-12-07).
    pub(crate) records: BTreeMap<String, crate::forge::seam::ResultRecord>,
}

/// An enumeration a seam imports, as a call of the seam carries a value of it
/// (docs/adr/0170, the amendment for the first seam written above another,
/// item 1): the statechart imports the enumeration from the document the seam
/// imports it from, judged by the resolved source, and holds a value of it by
/// the alias of its own import.
#[derive(Debug, Clone)]
pub struct CallEnum {
    /// The document the seam imports, as every import of it spells it
    /// (`crate::forge::stdlib::identity`).
    pub source: String,
    /// The enumeration.
    pub model: EnumModel,
    /// The alias the statechart imports the same document under; `None` when
    /// it imports none.
    pub caller_alias: Option<String>,
    /// The alias and the source of an enumeration the statechart imports from
    /// another document of the enumeration's name, when it imports none from
    /// the seam's own: what a refusal names beside the seam's source.
    pub namesake: Option<(String, String)>,
}

impl ImportedSeam {
    /// The type a call carries a value of the seam's enumeration `alias` in:
    /// the enumeration the statechart imports from the same document, by the
    /// alias of the statechart's import. Why a call carries none, as a refusal
    /// ends, when the statechart imports no such document, imports another of
    /// the same name, or the enumeration is open.
    fn call_enum(&self, alias: &str) -> Result<SceType, String> {
        let Some(held) = self.enums.get(alias) else {
            return Err(format!(
                "the seam '{}' reads no enumeration '{alias}'",
                self.seam.name
            ));
        };
        let source = &held.source;
        let Some(caller_alias) = &held.caller_alias else {
            return Err(match &held.namesake {
                Some((other_alias, other_source)) => format!(
                    "a call carries an enumeration this document imports from the document the \
                     seam imports it from, `{source}`, and this document imports '{other_alias}' \
                     from `{other_source}`, another document of the name '{}': import \
                     <sce:import kind=\"enum\" src=\"{source}\" as=\"...\"/> in its place",
                    held.model.name
                ),
                None => format!(
                    "a call carries an enumeration this document imports from the document the \
                     seam imports it from, `{source}`, which this document does not import: \
                     declare <sce:import kind=\"enum\" src=\"{source}\" as=\"...\"/>"
                ),
            });
        };
        if !held.model.strict_variants {
            return Err(format!(
                "the enumeration of `{source}` is open (sce:strict-variants=\"false\"), and a \
                 machine holds a declared variant and nothing else"
            ));
        }
        Ok(SceType::Enum(crate::forge::model::EnumRef {
            alias: caller_alias.clone(),
        }))
    }

    /// The enumeration the statechart holds as `caller_alias`, when the seam
    /// imports it.
    fn held_enum(&self, caller_alias: &str) -> Option<&CallEnum> {
        self.enums
            .values()
            .find(|held| held.caller_alias.as_deref() == Some(caller_alias))
    }
}

/// What `<invoke type="sce:seam" sce:operation="<alias>.<operation>">` names,
/// read where the invocation is written ([`read`]) and completed where the
/// imports resolve ([`resolve`]). Kept boxed on the invoke
/// (`crate::model::UnsupportedInvokeInfo::seam_call`).
#[derive(Debug, Clone, Default)]
pub struct SeamCallInvoke {
    /// The alias of the seam's import.
    pub alias: String,
    /// The operation's name.
    pub operation: String,
    /// Where `sce:operation`'s value is spelled.
    pub at: Option<SourceLocation>,
    /// The name of the seam's document; empty until resolved.
    pub seam: String,
    /// The operation's parameters, each with the type a call carries it in, in
    /// the order the seam declares them; empty until resolved.
    pub params: Vec<(String, ValueType)>,
    /// The operation's result, in the type a call carries it in; `None` until
    /// resolved, and for an operation that answers a record, which a call
    /// carries field by field ([`Self::result_fields`]).
    pub result_type: Option<ValueType>,
    /// The fields of the call's completion, each in the type a call carries it
    /// in: `result` alone for an operation that answers a value, and each field
    /// of the record for one that answers a record, in the order its event
    /// schema declares them (the amendment of 2026-12-07); empty until
    /// resolved.
    pub result_fields: Vec<(String, ValueType)>,
    /// The operation's `<sce:returns within>`, in microseconds.
    pub within_us: Option<u64>,
    /// The alias of the request record the build derives; empty for an
    /// operation of no parameter, whose request is no record, and until resolved.
    pub request: String,
    /// The alias of the completion record the build derives; empty until
    /// resolved.
    pub result: String,
}

/// How a refusal names the call written on `node`.
fn construct(node: &roxmltree::Node, invoke_type: &str) -> String {
    match node.attribute("id") {
        Some(id) => format!("<invoke type=\"{invoke_type}\" id=\"{id}\">"),
        None => format!("<invoke type=\"{invoke_type}\">"),
    }
}

/// The attributes of the W3C `<invoke>` a call of a seam does not write: the
/// operation it calls and the arguments its `<param>`s give are the whole
/// call (item 3).
const UNWRITTEN_ATTRIBUTES: &[&str] = &[
    "src",
    "srcexpr",
    "typeexpr",
    "idlocation",
    "namelist",
    "autoforward",
];

/// The `sce:` attributes of a typed host-run invocation a call of a seam does
/// not write: the build derives its request and its completion (item 4).
const DERIVED_ATTRIBUTES: &[&str] = &["request", "result"];

/// Read `sce:operation` from the `<invoke>` `node` of type `invoke_type`, and
/// refuse the shapes a call of a seam cannot have where they are written
/// (docs/adr/0170, the amendment of order step 6, items 2 and 3): `sce:operation`
/// on an invocation of another type; a call of none, of no `id`, of a value
/// that is no `<alias>.<operation>`; one that writes a `src`, a `srcexpr`, a
/// `typeexpr`, an `idlocation`, a `namelist`, an `autoforward`, a
/// `sce:request` or a `sce:result`, a `<content>` or a `<finalize>`, or the
/// deadline parameter. `None` for an invocation of another type that names no
/// operation. What it names is judged where the imports resolve ([`resolve`]).
pub fn read(
    node: &roxmltree::Node,
    invoke_type: &str,
    diag_label: &str,
) -> Result<Option<SeamCallInvoke>, Located<ForgeError>> {
    let operation = crate::sce_attr::attribute(node, OPERATION_ATTRIBUTE);
    let refuse_on = |at: &roxmltree::Node, observed: &str, detail: String| {
        crate::forge::parser::located(
            at,
            diag_label,
            ValidationError::SeamCall {
                construct: construct(node, invoke_type),
                observed: observed.to_string(),
                detail,
            },
        )
    };
    if invoke_type != SEAM_INVOKE_TYPE {
        let Some(attribute) = operation else {
            return Ok(None);
        };
        let typed_as = if invoke_type.is_empty() {
            "names no type".to_string()
        } else {
            format!("is of type \"{invoke_type}\"")
        };
        return Err(refuse_on(
            node,
            attribute.value(),
            format!(
                "sce:operation names the operation of a seam a call of type \"{SEAM_INVOKE_TYPE}\" \
                 makes, and this <invoke> {typed_as}: write type=\"{SEAM_INVOKE_TYPE}\""
            ),
        ));
    }
    let Some(attribute) = operation else {
        return Err(refuse_on(
            node,
            SEAM_INVOKE_TYPE,
            "a call of a seam names the operation it calls by \
             sce:operation=\"<alias>.<operation>\", and this one names none"
                .to_string(),
        ));
    };
    let written = attribute.value();
    if node.attribute("id").is_none() {
        return Err(refuse_on(
            node,
            written,
            "a call of a seam has an id of its own: its completion is done.invoke.<id>, and \
             the records the build derives for it are named after it"
                .to_string(),
        ));
    }
    for &name in UNWRITTEN_ATTRIBUTES {
        if node.attribute(name).is_some() {
            return Err(refuse_on(
                node,
                name,
                format!(
                    "`{name}` is written, and a call of a seam is the operation sce:operation \
                     names, with the arguments its <param>s give, and nothing else"
                ),
            ));
        }
    }
    for &name in DERIVED_ATTRIBUTES {
        if node.attribute((SCE_NAMESPACE, name)).is_some() {
            return Err(refuse_on(
                node,
                &format!("sce:{name}"),
                format!(
                    "sce:{name} is written, and the build derives a call's request and its \
                     completion from the operation's parameters and its result"
                ),
            ));
        }
    }
    for child in node.children().filter(|child| {
        child.is_element() && child.tag_name().namespace() == Some(crate::model::SCXML_NAMESPACE)
    }) {
        let tag = child.tag_name().name();
        if matches!(tag, "content" | "finalize") {
            return Err(refuse_on(
                &child,
                tag,
                format!(
                    "a call of a seam has no <{tag}>: its arguments are its <param>s, and its \
                     completion is the operation's result"
                ),
            ));
        }
        if tag == "param" && child.attribute("name") == Some(HOST_INVOKE_DEADLINE_PARAM) {
            return Err(refuse_on(
                &child,
                HOST_INVOKE_DEADLINE_PARAM,
                "a call of a seam is bounded by the operation's <sce:returns within>, which the \
                 deployment's clock measures, and names no deadline of its own"
                    .to_string(),
            ));
        }
    }
    let Some((alias, operation)) = split_operation(written) else {
        return Err(refuse_on(
            node,
            written,
            "sce:operation names an operation as <alias>.<operation>: the alias of a seam the \
             document imports, then an operation the seam declares"
                .to_string(),
        ));
    };
    let pos = node.document().text_pos_at(attribute.range_value().start);
    Ok(Some(SeamCallInvoke {
        alias: alias.to_string(),
        operation: operation.to_string(),
        at: Some(SourceLocation {
            file: crate::parser::artifact_label(diag_label),
            line: Some(pos.row),
            col: Some(pos.col),
        }),
        ..SeamCallInvoke::default()
    }))
}

/// The alias and the operation an operation's name `written` gives, as
/// `<alias>.<operation>` with neither part empty and no further dot; `None`
/// for any other spelling.
pub(crate) fn split_operation(written: &str) -> Option<(&str, &str)> {
    written.split_once('.').filter(|(alias, operation)| {
        !alias.is_empty() && !operation.is_empty() && !operation.contains('.')
    })
}

/// Read the seams `model` imports, from the files beside it in `base_dir`, and
/// judge each call of a seam it makes against the operation it names
/// (docs/adr/0170, the amendment of order step 6, items 1, 3 and 4): an import
/// under any data model but `sce-static`, a file that is no seam, and a seam
/// its own check refuses are refused at the import; an alias no seam import
/// names, an operation the seam does not declare, one with no result, a type a
/// call does not carry, and a `<param>` of no parameter, given twice or
/// missing, at the call. Each call's request and completion records are derived
/// into `model.imported_records` and its type scope, and written onto the call.
/// Run where the imports resolve, before a typed host-run invocation is judged.
pub fn resolve(
    model: &mut SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let seams = read_imports(model, base_dir, diag_label)?;
    let mut derived: Vec<Derived> = Vec::new();
    for info in crate::forge::standard_host::host_invokes(model) {
        if let Some(call) = info.seam_call.as_deref() {
            derived.push(judge(model, &seams, info, call, diag_label)?);
        }
    }
    for one in derived {
        for (alias, schema, scoped) in one.records {
            // docs/adr/0109, D14: the marks a derived record took from the
            // record the operation answers are held under its identity, as the
            // marks of an imported schema are (`import_source::imported_types`),
            // so a read of `_event.data.<field>` of the completion is a read of
            // a marked field wherever a mark is judged.
            model.imported_marks.note(scoped.identity.clone(), &schema);
            model.imported_records.insert(alias.clone(), schema);
            model.imported_type_scope.records.insert(alias, scoped);
        }
        for state in model.states.values_mut() {
            for invoke in &mut state.invokes {
                let Invoke::Unsupported(info) = invoke else {
                    continue;
                };
                if info.base.invoke_id != one.invoke_id {
                    continue;
                }
                if let Some(call) = info.seam_call.as_deref_mut() {
                    *call = one.call.clone();
                }
            }
        }
    }
    model.imported_seams = seams;
    Ok(())
}

/// What [`resolve`] derives of one call: the call completed, and the records
/// it names, each with its alias and its scoped description.
struct Derived {
    invoke_id: String,
    call: SeamCallInvoke,
    records: Vec<(String, EventSchemaModel, ScopedRecord)>,
}

/// The seams `model` imports, by alias, each read and checked, with the
/// enumerations each imports held to the statechart's own imports of them.
fn read_imports(
    model: &SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<BTreeMap<String, ImportedSeam>, Located<ForgeError>> {
    let mut seams = BTreeMap::new();
    let callers = caller_enums(model, base_dir);
    for import in model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Seam)
    {
        let at_the_import = |error: ForgeError| Located::new(error, diag_label, import.line, None);
        if model.datamodel != Datamodel::SceStatic {
            return Err(at_the_import(
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: format!("<sce:import kind=\"seam\" as=\"{}\">", import.alias),
                    datamodel: model.datamodel.as_str().to_string(),
                    rule: "a statechart calls a seam only under datamodel=\"sce-static\": a call \
                           is judged against the operation's signature where it is written, \
                           which needs every argument typed (docs/adr/0170, the amendment of \
                           order step 6, item 1)"
                        .to_string(),
                    state: String::new(),
                    observed: Some(import.alias.clone()),
                }
                .into(),
            ));
        }
        // The one reading of an imported seam, a seam's above it as well: a
        // defect of the seam is reported at the seam, in its own words, as its
        // own check reports it.
        let read = crate::forge::seam::read_import(import, base_dir, diag_label)?;
        let enums = seam_enums(&read.parsed, &read.base_dir, &callers);
        let records = crate::forge::seam::result_records(&read.parsed, &read.base_dir);
        let ForgeDocument::Seam(seam) = read.parsed.document else {
            unreachable!("read_import reads a seam alone");
        };
        seams.insert(
            import.alias.clone(),
            ImportedSeam {
                alias: import.alias.clone(),
                seam,
                line: import.line,
                enums,
                records,
            },
        );
    }
    Ok(seams)
}

/// An enumeration a statechart imports, as the enumeration of a call is judged
/// against it: the alias it is imported under, the document it resolves to
/// ([`source_of`]), and the name that document gives itself, `None` for an
/// import that names no readable enumeration (the import's own reading refuses
/// it).
struct CallerEnum {
    alias: String,
    source: String,
    name: Option<String>,
}

/// The enumerations `model` imports, written relative to `base_dir`.
fn caller_enums(model: &SCXMLModel, base_dir: &Path) -> Vec<CallerEnum> {
    model
        .forge_imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Enum)
        .map(|import| CallerEnum {
            alias: import.alias.clone(),
            source: source_of(base_dir, &import.src),
            name: match crate::forge::import_source::parse_quietly(base_dir, import)
                .map(|parsed| parsed.document)
            {
                Some(ForgeDocument::Enum(enumeration)) => Some(enumeration.name),
                _ => None,
            },
        })
        .collect()
}

/// The document `src`, written in a document of the directory `dir`, resolves
/// to, spelled once however an import names it
/// (`crate::forge::stdlib::identity`): what two imports of one enumeration are
/// judged the same by.
fn source_of(dir: &Path, src: &str) -> String {
    crate::forge::stdlib::identity(&crate::forge::stdlib::resolve(dir, src))
}

/// The enumerations the seam `parsed`, read from `seam_dir`, imports, by the
/// alias it imports each under, each held to `callers`, the statechart's imports
/// of enumerations: the import of the same document, and otherwise one of
/// another document of the same name. An import that names no readable
/// enumeration is left out, the seam's own check's to refuse.
fn seam_enums(
    parsed: &ParsedForge,
    seam_dir: &Path,
    callers: &[CallerEnum],
) -> BTreeMap<String, CallEnum> {
    parsed
        .imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Enum)
        .filter_map(|import| {
            let parsed_enum = crate::forge::import_source::parse_quietly(seam_dir, import)?;
            let ForgeDocument::Enum(model) = parsed_enum.document else {
                return None;
            };
            let source = source_of(seam_dir, &import.src);
            let caller_alias = callers
                .iter()
                .find(|caller| caller.source == source)
                .map(|caller| caller.alias.clone());
            let namesake = callers
                .iter()
                .find(|caller| caller.name.as_deref() == Some(model.name.as_str()))
                .filter(|_| caller_alias.is_none())
                .map(|caller| (caller.alias.clone(), caller.source.clone()));
            Some((
                import.alias.clone(),
                CallEnum {
                    source,
                    model,
                    caller_alias,
                    namesake,
                },
            ))
        })
        .collect()
}

/// The type a call of the seam `imported` carries a value of `ty` in: `bool`
/// and the fixed-width integers as they are (item 3); an enumeration as the
/// enumeration the statechart imports from the document the seam imports it
/// from, by the alias of the statechart's import (the amendment for the first
/// seam written above another, item 1); and a byte string and a text as they
/// are, at the seam's bound (the amendment for a call that carries a byte
/// string and a text). Why a call carries no value of `ty`, as a refusal of one
/// ends, for every other type.
pub(crate) fn carried(ty: &SeamType, imported: &ImportedSeam) -> Result<ValueType, String> {
    match ty.value() {
        Some(ValueType::Scalar(SceType::Enum(reference))) => {
            imported.call_enum(&reference.alias).map(ValueType::Scalar)
        }
        Some(ValueType::Scalar(scalar))
            if matches!(scalar, SceType::Bool) || scalar.int_value_range().is_some() =>
        {
            Ok(ValueType::Scalar(scalar.clone()))
        }
        Some(sequence @ (ValueType::Bytes { .. } | ValueType::Text { .. })) => Ok(sequence.clone()),
        _ => Err(CARRIED.to_string()),
    }
}

/// `ty` as a seam document writes it.
fn written_type(ty: &SeamType) -> String {
    match ty {
        SeamType::Value(value) => value.to_string(),
        SeamType::Handle { handle } => format!("{}{handle}", SeamType::HANDLE_PREFIX),
        SeamType::OptionalHandle { optional_handle } => {
            format!("optional<{}{optional_handle}>", SeamType::HANDLE_PREFIX)
        }
    }
}

/// Why a call does not carry a value of a type it does not, as each refusal of
/// one ends.
const CARRIED: &str = "a call carries bool, the fixed-width integers, an enumeration, a byte \
                       string and a text, and a record of them an operation answers, field by \
                       field: a handle is the world's alone, and a fixed array joins with the \
                       first seam that needs one";

/// An operation of a seam a statechart imports, as a call of it names it
/// (`<alias>.<operation>`), found: the import, the operation, and its
/// parameters, each in the type a call carries it in, in the order the seam
/// declares them. What a call answers is the form's to judge: an invocation
/// completes with a result, and an action answers nothing (items 2 and 8).
pub(crate) struct Called<'m> {
    /// The import of the seam.
    pub imported: &'m ImportedSeam,
    /// The operation.
    pub operation: &'m SeamOperation,
    /// Its parameters.
    pub params: Vec<(String, ValueType)>,
}

/// Why a call cannot be what it is written as: the text it is refused on, and
/// what the refusal says.
pub(crate) struct Unfit {
    /// The text the refusal is observed on.
    pub observed: String,
    /// What the refusal says.
    pub detail: String,
}

/// The operation `operation` of the seam `seams` imports as `alias`: refused
/// when no import is named `alias`, the seam declares no such operation, or
/// one of its parameters is of a type a call does not carry (item 3).
pub(crate) fn called<'m>(
    seams: &'m BTreeMap<String, ImportedSeam>,
    alias: &str,
    operation: &str,
) -> Result<Called<'m>, Unfit> {
    let written = format!("{alias}.{operation}");
    let Some(imported) = seams.get(alias) else {
        return Err(Unfit {
            observed: written,
            detail: format!(
                "'{alias}' names no seam this document imports: declare <sce:import kind=\"seam\" \
                 as=\"{alias}\" src=\"...\"/>"
            ),
        });
    };
    let seam = &imported.seam;
    let Some(found) = seam.operations.iter().find(|op| op.name == operation) else {
        let declared: Vec<&str> = seam.operations.iter().map(|op| op.name.as_str()).collect();
        return Err(Unfit {
            observed: written,
            detail: format!(
                "the seam '{}' declares no operation '{operation}' (operations: {})",
                seam.name,
                declared.join(", ")
            ),
        });
    };
    let params = signature(found, imported).map_err(|(name, ty, why)| Unfit {
        observed: written.clone(),
        detail: format!(
            "the parameter '{name}' of '{}' is `{ty}`, and {why}",
            found.name
        ),
    })?;
    Ok(Called {
        imported,
        operation: found,
        params,
    })
}

/// Hold the arguments a call of `written` gives, by the names `given` in the
/// order they are written, to `params`, the operation's (item 3): each names a
/// parameter, none is given twice, and every parameter is given. `element` is
/// the element that gives one, `param` or `sce:arg`. A refusal carries the
/// position in `given` of the argument it is on, or `None` for a parameter no
/// argument gives.
pub(crate) fn hold_arguments<'a>(
    params: &[(String, ValueType)],
    given: impl IntoIterator<Item = &'a str>,
    written: &str,
    element: &str,
) -> Result<(), (Option<usize>, Unfit)> {
    let mut supplied: BTreeSet<&str> = BTreeSet::new();
    for (position, name) in given.into_iter().enumerate() {
        if !params.iter().any(|(param, _)| param == name) {
            let names: Vec<&str> = params.iter().map(|(param, _)| param.as_str()).collect();
            return Err((
                Some(position),
                Unfit {
                    observed: name.to_string(),
                    detail: format!(
                        "<{element} name=\"{name}\"> is no parameter of {written} (parameters: {})",
                        if names.is_empty() {
                            "none".to_string()
                        } else {
                            names.join(", ")
                        }
                    ),
                },
            ));
        }
        if !supplied.insert(name) {
            return Err((
                Some(position),
                Unfit {
                    observed: name.to_string(),
                    detail: format!(
                        "<{element} name=\"{name}\"> is given twice; a parameter has one value"
                    ),
                },
            ));
        }
    }
    let missing: Vec<&str> = params
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !supplied.contains(name))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err((
        None,
        Unfit {
            observed: written.to_string(),
            detail: format!("no <{element}> gives {} of {written}", missing.join(", ")),
        },
    ))
}

/// Judge the call `call` of `info` against the seam it names, and derive its
/// records.
fn judge(
    model: &SCXMLModel,
    seams: &BTreeMap<String, ImportedSeam>,
    info: &UnsupportedInvokeInfo,
    call: &SeamCallInvoke,
    diag_label: &str,
) -> Result<Derived, Located<ForgeError>> {
    let invoke_id = &info.base.invoke_id;
    let construct = format!("<invoke type=\"{SEAM_INVOKE_TYPE}\" id=\"{invoke_id}\">");
    let written = format!("{}.{}", call.alias, call.operation);
    let refuse = |at: Option<&SourceLocation>, observed: &str, detail: String| {
        Located::new(
            ForgeError::from(ValidationError::SeamCall {
                construct: construct.clone(),
                observed: observed.to_string(),
                detail,
            }),
            diag_label,
            at.and_then(|l| l.line),
            at.and_then(|l| l.col),
        )
    };
    let at_operation = call.at.as_ref().or(info.base.source_location.as_ref());
    let unfit = |at: Option<&SourceLocation>, why: Unfit| refuse(at, &why.observed, why.detail);
    let found =
        called(seams, &call.alias, &call.operation).map_err(|why| unfit(at_operation, why))?;
    let operation = found.operation;
    let Some(result) = &operation.result else {
        return Err(refuse(
            at_operation,
            &written,
            format!(
                "the operation '{}' answers nothing, and an invocation completes with a result: \
                 call an effect by <sce:action name=\"{written}\">",
                operation.name
            ),
        ));
    };
    // A record the operation answers is carried field by field, each field a
    // field of the completion (the amendment of 2026-12-07), under the mark the
    // record's document declares on it; a value is carried as the completion's
    // one field, `result`, which no document marks.
    let (result_type, result_fields, result_marks) = match result.record_alias() {
        Some(alias) => {
            let Some(answered) = found.imported.records.get(alias) else {
                return Err(refuse(
                    at_operation,
                    &written,
                    format!(
                        "the record '{alias}' the operation '{}' answers could not be read",
                        operation.name
                    ),
                ));
            };
            let fields = answered
                .fields
                .iter()
                .map(|(field, ty)| {
                    carried(&SeamType::Value(ty.clone()), found.imported)
                        .map(|held| (field.clone(), held))
                        .map_err(|why| {
                            refuse(
                                at_operation,
                                &written,
                                format!(
                                    "the field '{field}' of the record '{alias}' '{}' answers \
                                     is `{ty}`, and {why}",
                                    operation.name
                                ),
                            )
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            (None, fields, answered.marks.clone())
        }
        None => {
            let held = carried(result, found.imported).map_err(|why| {
                refuse(
                    at_operation,
                    &written,
                    format!(
                        "the result of '{}' is `{}`, and {why}",
                        operation.name,
                        written_type(result)
                    ),
                )
            })?;
            (
                Some(held.clone()),
                vec![(RESULT_FIELD.to_string(), held)],
                FieldMarks::new(),
            )
        }
    };
    let params = found.params;
    hold_arguments(
        &params,
        info.base.params.iter().map(|param| param.name.as_str()),
        &written,
        "param",
    )
    .map_err(|(given, why)| {
        let at = given
            .and_then(|i| info.base.params[i].source_location.as_ref())
            .or(at_operation);
        unfit(at, why)
    })?;
    let suffix = crate::filters::to_pascal_case(info.base.field_suffix.clone());
    let snake = crate::filters::to_snake_case(info.base.field_suffix.clone());
    let request = if params.is_empty() {
        String::new()
    } else {
        format!("SeamRequestOf{suffix}")
    };
    let completion = format!("SeamResultOf{suffix}");
    for alias in [&request, &completion] {
        if !alias.is_empty() && model.imported_records.contains_key(alias.as_str()) {
            return Err(refuse(
                at_operation,
                &written,
                format!(
                    "the build names the call's records `SeamRequestOf{suffix}` and \
                     `{completion}`, and the document imports another record as `{alias}`: \
                     rename the import"
                ),
            ));
        }
    }
    let mut records = Vec::new();
    if !request.is_empty() {
        records.push(record(
            &request,
            format!("seam_request_{snake}"),
            format!("sce.seam.request.{invoke_id}"),
            format!("sce:seam-request#{invoke_id}"),
            params.clone(),
            // A parameter of an operation declares a type and no mark.
            &FieldMarks::new(),
            record_scope(found.imported, params.iter().map(|(_, ty)| ty)),
        ));
    }
    records.push(record(
        &completion,
        format!("seam_result_{snake}"),
        format!("done.invoke.{invoke_id}"),
        format!("sce:seam-result#{invoke_id}"),
        result_fields.clone(),
        &result_marks,
        record_scope(found.imported, result_fields.iter().map(|(_, ty)| ty)),
    ));
    Ok(Derived {
        invoke_id: invoke_id.clone(),
        call: SeamCallInvoke {
            alias: call.alias.clone(),
            operation: call.operation.clone(),
            at: call.at.clone(),
            seam: found.imported.seam.name.clone(),
            params,
            result_type,
            result_fields,
            within_us: operation.returns_within_us,
            request,
            result: completion,
        },
        records,
    })
}

/// The parameters of `operation`, an operation of the seam `imported`, each in
/// the type a call carries it in ([`carried`]); the first that a call does not
/// carry otherwise, with its type as written and why.
fn signature(
    operation: &SeamOperation,
    imported: &ImportedSeam,
) -> Result<Vec<(String, ValueType)>, (String, String, String)> {
    operation
        .params
        .iter()
        .map(|param| {
            carried(&param.sce_type, imported)
                .map(|ty| (param.name.clone(), ty))
                .map_err(|why| (param.name.clone(), written_type(&param.sce_type), why))
        })
        .collect()
}

/// The scope a record the build derives for a call of the seam `imported`
/// names the types of its fields, `types`, in: each enumeration a field holds,
/// by the alias the statechart imports it under, which is the alias the field
/// is typed by ([`carried`]).
fn record_scope<'t>(
    imported: &ImportedSeam,
    types: impl IntoIterator<Item = &'t ValueType>,
) -> TypeScope {
    let mut scope = TypeScope::default();
    for ty in types {
        let ValueType::Scalar(SceType::Enum(reference)) = ty else {
            continue;
        };
        if let Some(held) = imported.held_enum(&reference.alias) {
            scope.enums.insert(
                reference.alias.clone(),
                crate::forge::import_source::scoped_enum(&held.model),
            );
        }
    }
    scope
}

/// A record the build derives, for a call of a seam or for the value of a view
/// a machine holds (docs/adr/0151, D9), `fields` its fields and `scope` the
/// scope it names their types in: the schema the typed paths read it by and its
/// scoped description, under `alias`. `marks` are the marks
/// (`sce:sensitivity`, docs/adr/0109, D14) of the fields the record takes from
/// a document that declares them, by field id: a derived field is the declared
/// field carried on, so it keeps the mark; empty for a record whose fields no
/// document declares.
pub(crate) fn record(
    alias: &str,
    name: String,
    event_name: String,
    identity: String,
    fields: Vec<(String, ValueType)>,
    marks: &FieldMarks,
    scope: TypeScope,
) -> (String, EventSchemaModel, ScopedRecord) {
    let schema = EventSchemaModel {
        name: name.clone(),
        event_name,
        fields: fields
            .iter()
            .map(|(id, ty)| crate::forge::model::SchemaField {
                sensitivity: marks.get(id).copied(),
                ..crate::forge::journal::derived_field(id, ty.clone())
            })
            .collect(),
        payload_none: false,
        datamodel_markers: Vec::new(),
        revision: None,
        source_location: None,
    };
    let scoped = ScopedRecord {
        identity,
        name,
        fields,
        scope,
        added: Default::default(),
        lineage: Default::default(),
    };
    (alias.to_string(), schema, scoped)
}

/// The Rust unit of `seam`, as a machine that imports it names it: the
/// machine's sibling, `super::<snake>` (item 1).
fn rust_unit(seam: &SeamModel) -> String {
    format!(
        "super::{}",
        crate::filters::to_snake_case(seam.name.clone())
    )
}

/// The accessor of a machine's host that answers the checked caller of the seam
/// imported as `alias` (item 9): the alias, as a method of the Rust
/// `<Machine>Seams` and a member of a C11 machine's host table are spelled.
fn accessor(alias: &str) -> String {
    crate::filters::to_snake_case(alias.to_string())
}

/// The name of the trait of the seams the machine `machine_name` imports,
/// `<Machine>Seams` (item 9), which its `<Machine>Actions` extends.
pub(crate) fn rust_seams_trait_name(machine_name: &str) -> String {
    format!("{machine_name}Seams")
}

/// The trait `trait_name` ([`rust_seams_trait_name`]) of the seams `model`
/// imports (item 9): one accessor per import, by its alias, answering the
/// seam's checked caller, `&mut dyn <Seam>Calls`. The accessor answers the
/// caller and not the operations' trait, which is generic over the world and
/// implemented by bodies: the machine needs one checked caller of each seam,
/// and the host holds it, so an invocation and an action of one seam reach one
/// body. Empty when `model` imports no seam.
pub(crate) fn rust_seams_trait(model: &SCXMLModel, trait_name: &str) -> String {
    if model.imported_seams.is_empty() {
        return String::new();
    }
    let accessors: String = model
        .imported_seams
        .values()
        .map(|imported| {
            let (calls, _) = crate::forge::generator::seam_caller_names(&imported.seam.name);
            format!(
                "    /// The checked caller of the seam `{}`, imported as `{}`.\n    \
                 fn {}(&mut self) -> &mut dyn {}::{calls};\n",
                imported.seam.name,
                imported.alias,
                accessor(&imported.alias),
                rust_unit(&imported.seam)
            )
        })
        .collect();
    format!(
        "/// The seams this machine imports, each by the checked caller the machine\n\
         /// calls it through (docs/adr/0170, the amendment of order step 6, item 9).\n\
         pub trait {trait_name} {{\n{accessors}}}\n\n"
    )
}

/// The Rust expression that makes `fault`, the `<Seam>Fault` the checked
/// caller of `seam` answered, the runtime's `SeamBreach`, which names the seam
/// by its document's name (item 5).
pub(crate) fn rust_breach(seam: &SeamModel, fault: &str) -> String {
    let (_, fault_type) = crate::forge::generator::seam_caller_names(&seam.name);
    let fault_type = format!("{}::{fault_type}", rust_unit(seam));
    let name = format!("{:?}", seam.name);
    format!(
        "match {fault} {{ \
         {fault_type}::Contract {{ operation, clause }} => \
         ::sce_rust_runtime::SeamBreach::Contract {{ seam: {name}, operation, clause }}, \
         {fault_type}::Timeout {{ operation, within_us, took_us }} => \
         ::sce_rust_runtime::SeamBreach::Timeout {{ seam: {name}, operation, within_us, took_us }} }}"
    )
}

/// The two functions a value of `ty`, as the Rust machine `machine` holds it,
/// crosses through into the type the seam's unit takes it in and back, for an
/// enumeration (the amendment for the first seam written above another, item
/// 1): the machine holds a value of an enumeration in a type of its own, and the
/// seam's unit in the one the enumeration's document declares, and the static
/// lowering declares the two functions for every enumeration a call of a seam
/// carries ([`carried_enums`]). `None` for a type both hold alike.
fn rust_enum_crossing(machine: &str, ty: &ValueType) -> Option<(String, String)> {
    match ty {
        ValueType::Scalar(SceType::Enum(reference)) => Some(
            crate::forge::static_lowering::rust_enum_crossing(machine, &reference.alias),
        ),
        _ => None,
    }
}

/// The aliases of the enumerations a call of a seam `model` makes carries, as
/// the statechart imports each: a parameter or the result of each invocation
/// that calls one, and a parameter of each operation of no result an action may
/// call. The machine declares its own type for each and the two functions a
/// value crosses into the seam's type and back by ([`rust_enum_crossing`]).
pub(crate) fn carried_enums(model: &SCXMLModel) -> BTreeSet<String> {
    fn note(carried: &mut BTreeSet<String>, ty: &ValueType) {
        if let ValueType::Scalar(SceType::Enum(reference)) = ty {
            carried.insert(reference.alias.clone());
        }
    }
    let mut carried = BTreeSet::new();
    for call in crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| info.seam_call.as_deref())
    {
        for (_, ty) in &call.params {
            note(&mut carried, ty);
        }
        for (_, ty) in &call.result_fields {
            note(&mut carried, ty);
        }
    }
    for (_, found) in acts(model) {
        for (_, ty) in &found.params {
            note(&mut carried, ty);
        }
    }
    carried
}

/// Every operation of no result of each seam `model` imports, by the name an
/// `<sce:action>` calls it by, `<alias>.<operation>` (item 8), found. An
/// operation a call cannot carry is left out: an action that names it was
/// refused where it is judged ([`called`]).
fn acts<'m>(model: &'m SCXMLModel) -> impl Iterator<Item = (String, Called<'m>)> + 'm {
    model.imported_seams.values().flat_map(move |imported| {
        imported
            .seam
            .operations
            .iter()
            .filter(|operation| operation.result.is_none())
            .filter_map(move |operation| {
                let found = called(&model.imported_seams, &imported.alias, &operation.name).ok()?;
                Some((format!("{}.{}", imported.alias, operation.name), found))
            })
    })
}

/// The type the Rust machine holds a byte string or a text of `ty` in to
/// pass it to the seam `seam` by reference, the seam's own alias of it
/// (the amendment for a call that carries a byte string and a text); `None`
/// for a value the call passes as it is.
fn rust_sequence_type(seam: &SeamModel, ty: &ValueType) -> Option<String> {
    crate::forge::generator::seam_sequence_type(&seam.name, &rust_unit(seam), ty)
}

/// The bound the build proves of the argument `written`, read in `ctx`, that an
/// `<sce:action>` gives a parameter of the type `ty` of a call of a seam, for a
/// parameter that is a byte string or a text (the amendment for a call that
/// carries a byte string and a text): the argument is lent to the seam in the
/// type the parameter declares, made under that proof with no `Result`
/// (docs/adr/0133), since a call is made whole or not at all. A quoted literal is
/// bounded by its bytes, as the one constant a text and a byte string are both
/// written with ([`is_quoted_literal`]); any other value by the type it is read
/// as ([`crate::forge::text_bound`]). Given with the parameter's own bound, in
/// bytes; `None` for a parameter of any other type.
pub(crate) fn sequence_argument_bound(
    written: &str,
    ty: &ValueType,
    ctx: &crate::forge::types::TypeCtx<'_>,
) -> Option<(u32, ArgumentBound)> {
    match ty {
        ValueType::Bytes { max } if !is_quoted_literal(written) => Some((
            max.max,
            crate::forge::text_bound::byte_string_bound_of(written, ctx),
        )),
        ValueType::Bytes { max } | ValueType::Text { max } => Some((
            max.max,
            crate::forge::text_bound::text_bound_of(written, ctx),
        )),
        _ => None,
    }
}

/// The bound the build proves of an argument ([`sequence_argument_bound`]), or
/// the refusal of the expression it is read from.
pub(crate) type ArgumentBound =
    Result<crate::forge::text_bound::TextBound, crate::forge::expr::Refusal>;

/// Whether `written` is a quoted literal: the one constant that stands for a
/// byte string as well as a text, as its UTF-8 bytes (SCE_FORGE.md §3.4), where a
/// call of a seam converts no text the machine computes into a byte string.
pub(crate) fn is_quoted_literal(written: &str) -> bool {
    crate::forge::expr::parse_to_ast(written)
        .is_ok_and(|ast| matches!(ast.kind, crate::forge::expr::ExprKind::StringLit { .. }))
}

/// What the Rust start site of each call of a seam `model` makes writes
/// (items 4 to 6), by the invocation's id: `written`, the operation as
/// `sce:operation` names it; `accessor` and `method`, the accessor of
/// `<Machine>Seams` and the method of `<Seam>Calls` the call goes through;
/// `bindings`, a statement for each parameter that is a byte string or a text,
/// which reads it back from the request into the seam's own type of it;
/// `args`, each parameter in the operation's order, read back from the request
/// the start site held to the derived request record, a value of an
/// enumeration crossed into the seam's type and a byte string or a text lent
/// from its binding; `result_type`, the completion record, whose `wire` the
/// result is delivered as, and `result_fields`, its fields as the record is
/// built of `result`, the answer the start site binds: `result` itself for
/// an operation that answers a value, and each field of the record it answers
/// for one that answers a record (the amendment of 2026-12-07), each crossed
/// back into the machine's type, and a byte string or a text copied into the
/// record's own; and `breach`, the breach a fault named `fault` raises
/// ([`rust_breach`]).
pub(crate) fn rust_call_sites(
    model: &SCXMLModel,
    machine_name: &str,
) -> BTreeMap<String, serde_json::Value> {
    crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| {
            let call = info.seam_call.as_deref()?;
            let imported = model.imported_seams.get(&call.alias)?;
            let mut bindings = Vec::new();
            let mut args = Vec::with_capacity(call.params.len());
            for (name, ty) in &call.params {
                if let Some(held) = rust_sequence_type(&imported.seam, ty) {
                    let read = match ty {
                        ValueType::Text { .. } => "request_text_field",
                        _ => "request_bytes_field",
                    };
                    let local = format!("seam_arg_{}", crate::filters::to_snake_case(name.clone()));
                    bindings.push(format!(
                        "let {local}: {held} = ::sce_rust_runtime::{read}(&request, {name:?});"
                    ));
                    args.push(format!("&{local}"));
                    continue;
                }
                let read = format!("::sce_rust_runtime::request_field(&request, {name:?})");
                args.push(match rust_enum_crossing(machine_name, ty) {
                    Some((into_seam, _)) => format!("{into_seam}({read})"),
                    None => read,
                });
            }
            // An answered value is `result`; a field of an answered record is
            // `result.<field>`, as the record's unit names it.
            let answered = |name: &str| {
                if call.result_type.is_some() {
                    RESULT_FIELD.to_string()
                } else {
                    format!(
                        "{RESULT_FIELD}.{}",
                        crate::forge::generator::event_schema_field_ident(name, Language::Rust)
                    )
                }
            };
            let result_fields: Vec<String> = call
                .result_fields
                .iter()
                .map(|(name, ty)| {
                    let value = answered(name);
                    // The machine's record names a field by its id, as written
                    // (`crate::forge::host_invoker_interface`).
                    match ty {
                        // The record holds a byte string in the storage the
                        // machine's records choose, at the same bound, and a
                        // text as the engine's event text.
                        ValueType::Bytes { .. } => format!("{name}: {value}.into_storage()"),
                        ValueType::Text { .. } => {
                            format!("{name}: ::sce_rust_runtime::SceString::from({value}.as_str())")
                        }
                        _ => match rust_enum_crossing(machine_name, ty) {
                            Some((_, from_seam)) => format!("{name}: {from_seam}({value})"),
                            None if *name == value => value,
                            None => format!("{name}: {value}"),
                        },
                    }
                })
                .collect();
            let args = args.join(", ");
            Some((
                info.base.invoke_id.clone(),
                serde_json::json!({
                    "written": format!("{}.{}", call.alias, call.operation),
                    "accessor": accessor(&call.alias),
                    "method": crate::filters::to_snake_case(call.operation.clone()),
                    "bindings": bindings,
                    "args": args,
                    "result_type": crate::forge::host_invoker_interface::rust_record_type(
                        machine_name,
                        &info.base.field_suffix,
                        "Result",
                    ),
                    "result_fields": result_fields.join(", "),
                    "breach": rust_breach(&imported.seam, "fault"),
                }),
            ))
        })
        .collect()
}

/// What the Rust call site of an `<sce:action>` that calls an operation of a
/// seam writes (item 8), for an operation of no result.
#[derive(Debug, Clone)]
pub(crate) struct RustSeamAct {
    /// The method the call goes through, on the host:
    /// `self.actions.<accessor>().<method>`.
    pub call: String,
    /// The operation's parameters, each in the type a call carries it in, in
    /// the order the seam declares them, which is the order they are passed in.
    pub params: Vec<(String, ValueType)>,
    /// For each parameter, in the order of [`Self::params`], the function a
    /// value the machine holds crosses through into the type the seam takes
    /// it in ([`rust_enum_crossing`]); `None` for one the two hold alike.
    pub into_seam: Vec<Option<String>>,
    /// For each parameter, in the order of [`Self::params`], the seam's own
    /// type a byte string or a text is held in and lent from
    /// ([`rust_sequence_type`]); `None` for a value passed as it is.
    pub held_in: Vec<Option<String>>,
    /// The breach a fault named `fault` raises ([`rust_breach`]).
    pub breach: String,
}

/// The Rust call site of every operation an `<sce:action>` of `model` may
/// call ([`acts`]), in the machine `machine_name`, by the name the action
/// calls it by (item 8).
fn rust_act_sites(model: &SCXMLModel, machine_name: &str) -> BTreeMap<String, RustSeamAct> {
    acts(model)
        .map(|(name, found)| {
            let imported = found.imported;
            let act = RustSeamAct {
                call: format!(
                    "self.actions.{}().{}",
                    accessor(&imported.alias),
                    crate::filters::to_snake_case(found.operation.name.clone())
                ),
                into_seam: found
                    .params
                    .iter()
                    .map(|(_, ty)| {
                        rust_enum_crossing(machine_name, ty).map(|(into_seam, _)| into_seam)
                    })
                    .collect(),
                held_in: found
                    .params
                    .iter()
                    .map(|(_, ty)| rust_sequence_type(&imported.seam, ty))
                    .collect(),
                params: found.params,
                breach: rust_breach(&imported.seam, "fault"),
            };
            (name, act)
        })
        .collect()
}

/// The call site of an `<sce:action>` that calls an operation of a seam, as
/// the lane that writes it spells it (item 8).
#[derive(Debug, Clone)]
pub(crate) enum SeamAct {
    /// A Rust machine's.
    Rust(RustSeamAct),
    /// A C11 machine's.
    C11(C11SeamAct),
}

/// The call site of every operation an `<sce:action>` of `model` may call
/// ([`acts`]), in the machine `machine_name` written for `lang`, by the name
/// the action calls it by; empty for a lane that calls no seam
/// ([`SEAM_CALL_LANES`]), whose machine was refused before it is written.
pub(crate) fn act_sites(
    model: &SCXMLModel,
    machine_name: &str,
    lang: Language,
) -> BTreeMap<String, SeamAct> {
    match lang {
        Language::Rust => rust_act_sites(model, machine_name)
            .into_iter()
            .map(|(name, act)| (name, SeamAct::Rust(act)))
            .collect(),
        Language::C11 => c11_act_sites(model)
            .into_iter()
            .map(|(name, act)| (name, SeamAct::C11(act)))
            .collect(),
        Language::Cpp | Language::Kotlin | Language::Go | Language::Python | Language::Swift => {
            BTreeMap::new()
        }
    }
}

/// The value a C11 call site starts the fault of a call at (`sce/seam_call.h`):
/// no breach, every member spelled, as the entries of the seam's header start
/// theirs.
const C11_NO_FAULT: &str = crate::forge::generator::SEAM_C_NO_FAULT;

/// The function of a C11 machine that raises the breach of an action's call
/// (`c/state_machine.c.jinja2`), handed the machine and the fault.
const C11_RAISE_BREACH: &str = "raise_seam_breach";

/// The checked caller of the seam `imported`, as a C11 machine asks its host
/// for it at each call: the member of the host table that answers it
/// ([`c11_host_members`]), handed the host's own state. The machine keeps no
/// pointer to the caller past the call.
fn c11_caller(imported: &ImportedSeam) -> String {
    format!(
        "sm->actions.{}(sm->actions.user_data)",
        accessor(&imported.alias)
    )
}

/// The members of a C11 machine's host table that answer the seams `model`
/// imports (docs/adr/0170, the amendment for a C11 machine that calls a seam):
/// one per import, by its alias ([`accessor`]), a function that answers the
/// seam's checked caller, as the trait of a Rust machine's seams declares one
/// method per import ([`rust_seams_trait`]). The caller is the host's own, which
/// holds the body, its world and the clock a call is timed by, so an invocation
/// and an action of one seam reach one body. Each member's name with its
/// declaration, in the order of the aliases; empty when `model` imports no
/// seam.
pub(crate) fn c11_host_members(model: &SCXMLModel) -> Vec<(String, String)> {
    model
        .imported_seams
        .values()
        .map(|imported| {
            let name = accessor(&imported.alias);
            let member = format!(
                "    /* The checked caller of the seam `{}`, imported as `{}` (docs/adr/0170):\n       \
                 the host's own, never NULL, asked at each call the machine makes. */\n    \
                 {} *(*{name})(void *user_data);\n",
                imported.seam.name,
                imported.alias,
                crate::forge::generator::seam_c_caller_type(&imported.seam)
            );
            (name, member)
        })
        .collect()
}

/// The lines a C11 machine's header includes for the seams `model` imports:
/// each seam's own header, which declares the checked caller the machine's
/// host table names and the functions the machine calls it through, once each
/// however many aliases import the document.
pub(crate) fn c11_includes(model: &SCXMLModel) -> Vec<String> {
    let lines: BTreeSet<String> = model
        .imported_seams
        .values()
        .map(|imported| {
            crate::forge::generator::forge_import_identity(
                &imported.seam.name,
                &Language::C11,
                false,
                &crate::ForgeCompileOptions::default(),
            )
            .include_stmt
        })
        .collect();
    lines.into_iter().collect()
}

/// The most bytes of the data a breach of a call `model` makes is delivered
/// with, over the seams it imports
/// ([`crate::forge::generator::seam_breach_max_len`]): an input of a C11
/// machine's slot of `_event.data`, which holds the data of
/// `error.seam.contract` and `error.seam.timeout` (docs/adr/0086, section 8.6
/// (c)). Zero for a machine that imports no seam.
pub(crate) fn c11_breach_max_len(model: &SCXMLModel) -> u64 {
    model
        .imported_seams
        .values()
        .map(|imported| crate::forge::generator::seam_breach_max_len(&imported.seam))
        .max()
        .unwrap_or(0)
}

/// How a C11 machine holds a value a call of a seam carries, in the type the
/// seam's header takes it in (docs/adr/0170, the amendment for a C11 machine
/// that calls a seam).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum C11Held {
    /// A `bool`, an integer or a value of an enumeration, passed as it is, in
    /// the C type named: for an enumeration the type its document declares,
    /// which the seam's header names and the machine's own type of the
    /// enumeration is an alias of, so a value crosses as the value it is.
    Value(String),
    /// A byte string or a text, held in the seam's own type of it, `ty`,
    /// filled by `of` from the view or the characters the machine reads, and
    /// passed by its address.
    Lent { ty: String, of: String },
}

impl C11Held {
    /// How a value of `ty`, a type a call of the seam `imported` carries
    /// ([`carried`]), is held; `None` for a type a call does not carry.
    fn of(imported: &ImportedSeam, ty: &ValueType) -> Option<Self> {
        if let Some((ty, of)) = crate::forge::generator::seam_c_sequence(&imported.seam, ty) {
            return Some(Self::Lent { ty, of });
        }
        match ty {
            ValueType::Scalar(SceType::Enum(reference)) => {
                imported.held_enum(&reference.alias).map(|held| {
                    Self::Value(crate::forge::generator::enum_qualified_type(
                        &held.model.name,
                        Language::C11,
                    ))
                })
            }
            ValueType::Scalar(scalar) => Some(Self::Value(
                crate::forge::generator::c_type(scalar).to_string(),
            )),
            _ => None,
        }
    }

    /// The C type the value is held in.
    fn ty(&self) -> &str {
        match self {
            Self::Value(ty) | Self::Lent { ty, .. } => ty,
        }
    }

    /// The statement that holds `text`, the argument at `position` as the
    /// static lowering wrote it for a C11 machine (a text as its characters, a
    /// byte string as the view of it), in a local of its own, and the argument
    /// as the call passes it.
    fn hold(&self, position: usize, text: &str) -> (String, String) {
        let local = format!("sce_arg_{position}");
        match self {
            Self::Value(ty) => (format!("const {ty} {local} = {text};"), local),
            Self::Lent { ty, of } => (
                format!("const {ty} {local} = {of}({text});"),
                format!("&{local}"),
            ),
        }
    }
}

/// Hold `texts`, the arguments of a call in the order of its parameters, each
/// as `held` says ([`C11Held::hold`]): the statements that hold them, and the
/// arguments as the call passes them after the caller, each behind a comma.
fn c11_hold(held: &[C11Held], texts: &[String]) -> (Vec<String>, String) {
    let mut locals = Vec::with_capacity(held.len());
    let mut passed = String::new();
    for (position, (kind, text)) in held.iter().zip(texts).enumerate() {
        let (local, argument) = kind.hold(position, text);
        locals.push(local);
        passed.push_str(", ");
        passed.push_str(&argument);
    }
    (locals, passed)
}

/// What the C11 call site of an `<sce:action>` that calls an operation of a
/// seam writes (item 8; the amendment for a C11 machine that calls a seam),
/// for an operation of no result.
#[derive(Debug, Clone)]
pub(crate) struct C11SeamAct {
    /// The function the call goes through, `<seam>_call_<operation>`.
    call: String,
    /// The checked caller the machine's host answers ([`c11_caller`]).
    caller: String,
    /// The operation's parameters, each in the type a call carries it in, in
    /// the order the seam declares them, which is the order they are passed in.
    pub params: Vec<(String, ValueType)>,
    /// How each parameter is held, in the order of [`Self::params`].
    held: Vec<C11Held>,
}

impl C11SeamAct {
    /// The statement that makes the call with `arguments`, each parameter's as
    /// the static lowering wrote it, in the order of [`Self::params`]: each is
    /// held in a local, in that order, before the caller is asked for; a call
    /// that broke the operation's contract raises the breach on the internal
    /// queue, as `error.seam.contract` or `error.seam.timeout`, and ends the
    /// block the action stands in, as an error does: the `return` leaves the
    /// function a C11 machine's block is. `failed` is given when computing an
    /// argument can fail: what the machine runs where one did
    /// ([`crate::forge::static_lowering::argument_failure`]), before it leaves
    /// the block with the call not made, as a host's act is left
    /// (docs/adr/0167, D4).
    pub(crate) fn statement(&self, arguments: &[String], failed: Option<&str>) -> String {
        let (locals, passed) = c11_hold(&self.held, arguments);
        let held: String = locals.iter().map(|local| format!("{local} ")).collect();
        let (failure, received) = match failed {
            Some(failed) => (
                "sce_forge_algorithm_failure_t sce_failure_ = {0}; ",
                format!("if (sce_failure_.failed) {{ {failed} return; }} "),
            ),
            None => ("", String::new()),
        };
        format!(
            "{{ {failure}{held}{received}sce_seam_fault_t sce_fault = {C11_NO_FAULT}; \
             if (!{}({}{passed}, &sce_fault)) {{ {C11_RAISE_BREACH}(sm, &sce_fault); return; }} }}",
            self.call, self.caller
        )
    }
}

/// The C11 call site of every operation an `<sce:action>` of `model` may call
/// ([`acts`]), by the name the action calls it by.
fn c11_act_sites(model: &SCXMLModel) -> BTreeMap<String, C11SeamAct> {
    acts(model)
        .filter_map(|(name, found)| {
            let imported = found.imported;
            let held = found
                .params
                .iter()
                .map(|(_, ty)| C11Held::of(imported, ty))
                .collect::<Option<Vec<_>>>()?;
            let act = C11SeamAct {
                call: crate::forge::generator::seam_c_call(&imported.seam, &found.operation.name),
                caller: c11_caller(imported),
                params: found.params,
                held,
            };
            Some((name, act))
        })
        .collect()
}

/// The statements that fill the field `field` of the completion record a C11
/// start site builds, `sce_record`, from `answered`, the place the operation
/// answered a value of `ty` in. A text is borrowed from the answer, which
/// outlives the record's delivery, and ended at its bound first, since a body
/// written in C may have filled the buffer to its last byte; a byte string is
/// copied at most to the field's bound and keeps the length the body gave, so
/// one a body made longer than its type holds is refused whole where the
/// record is written, never cut.
fn c11_fill(field: &str, ty: &ValueType, answered: &str) -> String {
    match ty {
        ValueType::Text { .. } => format!(
            "{answered}.data[sizeof({answered}.data) - 1u] = '\\0'; \
             sce_record.{field} = {answered}.data;"
        ),
        ValueType::Bytes { .. } => format!(
            "sce_record.{field}_len = {answered}.len; \
             memcpy(sce_record.{field}, {answered}.data, {answered}.len < sizeof(sce_record.{field}) \
             ? {answered}.len : sizeof(sce_record.{field}));"
        ),
        _ => format!("sce_record.{field} = {answered};"),
    }
}

/// What the C11 start site of each call of a seam `model` makes writes
/// (docs/adr/0170, the amendment for a C11 machine that calls a seam), by the
/// invocation's id, for the template that writes the site's function
/// (`c/state_machine.c.jinja2`): `function`, the function's name, which the
/// start of the invocation calls; `written`, the operation as `sce:operation`
/// names it; `locals`, a statement for each parameter, in the operation's
/// order, that holds its argument in the type the seam's header takes it in
/// ([`C11Held`]), and `can_fail`, whether computing one can fail, with
/// `failed`, what the machine runs where one did
/// ([`crate::forge::static_lowering::argument_failure`]); `call`, the function
/// the call goes through, `caller`, the checked caller the host answers, and
/// `args`, the arguments after it; `no_fault`, what the call's fault starts
/// at; `result_type`, the type the operation answers in; `record_type` and
/// `wire`, the completion record and the function that writes it as the JSON
/// `done.invoke.<id>` carries
/// ([`crate::forge::host_invoker_interface::c11_seam_result_names`]); and
/// `fills`, the statements that fill the record from the answer
/// ([`c11_fill`]).
///
/// Each argument is the typed value the machine holds, lowered by the rule an
/// action's argument is ([`crate::forge::static_lowering::lower_static_argument_as`]),
/// never the text a host-run request carries it as: a byte string holds any
/// byte, and a C text ends at its first zero. `machine` is the machine's
/// symbol, its suite prefix included.
///
/// Refused, as `generate/unsupported-feature`, when an argument has no C11
/// lowering as its parameter's type, which names the `<param>`.
pub(crate) fn c11_call_sites(
    model: &SCXMLModel,
    machine: &str,
    raises_error: bool,
) -> Result<BTreeMap<String, serde_json::Value>, GenerateError> {
    let mut sites = BTreeMap::new();
    let Some(scope) = crate::forge::type_ctx::StaticScope::of(model) else {
        return Ok(sites);
    };
    let held_enums = model.held_enums();
    let proven = crate::forge::narrowing::Facts::none();
    for info in crate::forge::standard_host::host_invokes(model) {
        let Some(call) = info.seam_call.as_deref() else {
            continue;
        };
        let id = &info.base.invoke_id;
        let construct = format!("<invoke type=\"{SEAM_INVOKE_TYPE}\" id=\"{id}\">");
        let refused = |what: String| {
            GenerateError::unsupported_at(
                format!("{construct}: {what}"),
                info.base.source_location.clone(),
            )
        };
        let found = called(&model.imported_seams, &call.alias, &call.operation)
            .map_err(|why| refused(why.detail))?;
        let imported = found.imported;
        let mut held = Vec::with_capacity(call.params.len());
        let mut texts = Vec::with_capacity(call.params.len());
        let mut can_fail = false;
        for (name, ty) in &call.params {
            // A `location` names a variable, and reading one is reading it as
            // an expression (`crate::forge::static_datamodel::WireParam`).
            let lowered = info
                .base
                .params
                .iter()
                .find(|param| param.name == *name)
                .and_then(|param| {
                    let mut written = param.clone();
                    if written.expr.trim().is_empty() {
                        written.expr = written.location.clone();
                    }
                    crate::forge::static_lowering::lower_static_argument_as(
                        &scope,
                        None,
                        &written,
                        Language::C11,
                        &proven,
                        &held_enums,
                        ty,
                    )
                });
            let (Some(lowered), Some(kind)) = (lowered, C11Held::of(imported, ty)) else {
                return Err(refused(format!(
                    "<param name=\"{name}\"> has no C11 lowering as the `{ty}` the parameter \
                     '{name}' of {}.{} takes",
                    call.alias, call.operation
                )));
            };
            can_fail |= lowered.can_fail;
            held.push(kind);
            texts.push(lowered.text);
        }
        let (locals, args) = c11_hold(&held, &texts);
        // An answered value is `sce_result`; a field of an answered record is
        // `sce_result.<field>`, as the record's unit names it.
        let answered_record = found
            .operation
            .result
            .as_ref()
            .and_then(|result| result.record_alias())
            .and_then(|alias| imported.records.get(alias));
        let result_type = match (&call.result_type, answered_record) {
            (Some(ty), _) => C11Held::of(imported, ty).map(|kind| kind.ty().to_string()),
            (None, Some(record)) => Some(crate::forge::generator::event_schema_payload_type(
                &record.document,
                Language::C11,
            )),
            (None, None) => None,
        };
        let Some(result_type) = result_type else {
            return Err(refused(format!(
                "what {}.{} answers has no C11 type a machine holds it in",
                call.alias, call.operation
            )));
        };
        let fills: Vec<String> = call
            .result_fields
            .iter()
            .map(|(name, ty)| {
                let answered = if call.result_type.is_some() {
                    "sce_result".to_string()
                } else {
                    format!(
                        "sce_result.{}",
                        crate::forge::generator::event_schema_field_ident(name, Language::C11)
                    )
                };
                c11_fill(name, ty, &answered)
            })
            .collect();
        let failed = crate::forge::static_lowering::argument_failure(
            Language::C11,
            machine,
            raises_error && can_fail,
            &construct,
        )
        .unwrap_or_default();
        let (record_type, wire) = crate::forge::host_invoker_interface::c11_seam_result_names(
            machine,
            &info.base.field_suffix,
        );
        sites.insert(
            id.clone(),
            serde_json::json!({
                "function": format!(
                    "{machine}_start_seam_call_{}",
                    crate::filters::to_snake_case(info.base.field_suffix.clone())
                ),
                "written": format!("{}.{}", call.alias, call.operation),
                "locals": locals,
                "can_fail": can_fail,
                "failed": failed,
                "call": crate::forge::generator::seam_c_call(&imported.seam, &call.operation),
                "caller": c11_caller(imported),
                "args": args,
                "no_fault": C11_NO_FAULT,
                "result_type": result_type,
                "record_type": record_type,
                "wire": wire,
                "fills": fills,
            }),
        );
    }
    Ok(sites)
}

/// Whether `model` makes a call of a seam: what the build serves
/// [`SEAM_INVOKE_TYPE`] for, with no declaration.
pub fn calls_a_seam(model: &SCXMLModel) -> bool {
    crate::forge::standard_host::host_invokes(model)
        .any(|info| info.invoke_type == SEAM_INVOKE_TYPE)
}

/// Refuse `model` for `lane` when it imports a seam and `lane` is no lane of
/// [`SEAM_CALL_LANES`], at the first such import, as
/// `generate/unsupported-feature` (docs/adr/0170, the amendment of order step
/// 6, item 11); and, on a lane that calls a seam, when a call's seam was not
/// read, which a document parsed without its imports is. Asked where a machine
/// is written for a lane: for a backend where its artifacts are emitted
/// (`crate::emit_model_artifacts`), for the Interpreter where each document of
/// a set is lowered (`crate::forge::static_js`).
pub fn refuse_unserved(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    let file = model
        .source_location
        .as_ref()
        .map(|at| at.file.clone())
        .unwrap_or_default();
    if let Some(import) = model
        .forge_imports
        .iter()
        .find(|import| import.kind == ForgeKind::Seam)
    {
        if !SEAM_CALL_LANES.contains(&lane) {
            return Err(GenerateError::unsupported_at(
                format!(
                    "<sce:import kind=\"seam\" as=\"{}\">: the {} lane does not call a seam, {}; \
                     a statechart that imports one is generated for {} (docs/adr/0170, the \
                     amendment of order step 6, item 11)",
                    import.alias,
                    lane.wire_name(),
                    why_not(lane),
                    lanes()
                ),
                Some(import_location(import, file)),
            ));
        }
    }
    for info in crate::forge::standard_host::host_invokes(model) {
        let unread = match info.seam_call.as_deref() {
            Some(call) => call.result.is_empty(),
            None => info.invoke_type == SEAM_INVOKE_TYPE,
        };
        if unread {
            return Err(GenerateError::unsupported_at(
                format!(
                    "<invoke type=\"{SEAM_INVOKE_TYPE}\" id=\"{}\">: the seam it calls was not \
                     read, so the build has no signature to call it by: read the document with \
                     its imports",
                    info.base.invoke_id
                ),
                info.base.source_location.clone(),
            ));
        }
    }
    Ok(())
}

/// Why `lane` calls no seam, as its refusal says it.
fn why_not(lane: HostLane) -> &'static str {
    match lane {
        HostLane::Generated(Language::Cpp) => {
            "as no site that starts a call or delivery of its completion is generated for a C++ \
             machine yet, which would call the seam's C11 header and its C11 body"
        }
        HostLane::Generated(Language::Rust | Language::C11) => "",
        HostLane::Generated(_) => "as it generates no seam",
        HostLane::Interpreter => "as it has no compiled body to call",
    }
}

/// The lanes that call a seam, as a refusal lists them.
fn lanes() -> String {
    SEAM_CALL_LANES
        .iter()
        .map(|lane| lane.wire_name())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where `import` is written, in the document named `file`.
fn import_location(import: &ForgeImport, file: String) -> SourceLocation {
    SourceLocation {
        file,
        line: import.line,
        col: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{EnumRef, SeamWorld};
    use crate::forge::value_type::Bound;

    /// Where the seam of [`seam_importing`] imports its enumeration from.
    const SEAM_SOURCE: &str = "sce:std/link/tx_result.scxml";

    /// A seam that imports the enumeration `tx_result` from [`SEAM_SOURCE`],
    /// closed as `strict` says, which the statechart imports as `caller_alias`
    /// or, from another document of its name, as `namesake` names.
    fn seam_importing(
        caller_alias: Option<&str>,
        namesake: Option<(&str, &str)>,
        strict: bool,
    ) -> ImportedSeam {
        ImportedSeam {
            alias: "link".to_string(),
            seam: SeamModel {
                name: "link_tx".to_string(),
                world: SeamWorld::default(),
                state: Vec::new(),
                init: None,
                operations: Vec::new(),
                below: Vec::new(),
                source_location: None,
            },
            line: None,
            enums: BTreeMap::from([(
                "tx_result".to_string(),
                CallEnum {
                    source: SEAM_SOURCE.to_string(),
                    model: EnumModel {
                        name: "tx_result".to_string(),
                        underlying_type: SceType::Uint8,
                        variants: Vec::new(),
                        strict_variants: strict,
                        revision: None,
                        source_location: None,
                    },
                    caller_alias: caller_alias.map(str::to_string),
                    namesake: namesake
                        .map(|(alias, source)| (alias.to_string(), source.to_string())),
                },
            )]),
            records: BTreeMap::new(),
        }
    }

    /// The seam's type `enum:tx_result`.
    fn tx_result() -> SeamType {
        SeamType::Value(ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "tx_result".to_string(),
        })))
    }

    /// An enumeration is carried as the statechart's import of the same
    /// document names it, not as the seam's. Red if `ImportedSeam::call_enum`
    /// answers the seam's alias.
    #[test]
    fn an_enumeration_is_carried_by_the_alias_the_statechart_imports_it_under() {
        let answered = carried(&tx_result(), &seam_importing(Some("tx"), None, true));
        assert!(
            matches!(
                &answered,
                Ok(ValueType::Scalar(SceType::Enum(reference))) if reference.alias == "tx"
            ),
            "{answered:?}"
        );
    }

    /// Another document of the enumeration's name is refused, naming both
    /// sources. Red if the refusal is dropped or names one source.
    #[test]
    fn another_document_of_the_same_name_is_refused_naming_both_sources() {
        let why = carried(
            &tx_result(),
            &seam_importing(None, Some(("tx", "/elsewhere/tx_result.scxml")), true),
        )
        .expect_err("another document of the same name was carried");
        assert!(
            why.contains(SEAM_SOURCE) && why.contains("/elsewhere/tx_result.scxml"),
            "{why}"
        );
    }

    /// An enumeration the statechart does not import is refused, saying which
    /// document to import. Red if it is carried under the seam's alias.
    #[test]
    fn an_enumeration_the_statechart_does_not_import_is_refused() {
        let why = carried(&tx_result(), &seam_importing(None, None, true))
            .expect_err("an enumeration the statechart does not import was carried");
        assert!(
            why.contains("which this document does not import") && why.contains(SEAM_SOURCE),
            "{why}"
        );
    }

    /// An open enumeration holds values no variant names, which a machine does
    /// not hold. Red if `call_enum` stops asking `strict_variants`.
    #[test]
    fn an_open_enumeration_is_refused() {
        let why = carried(&tx_result(), &seam_importing(Some("tx"), None, false))
            .expect_err("an open enumeration was carried");
        assert!(why.contains("is open"), "{why}");
    }

    /// A truth value, a fixed-width integer, a byte string and a text are
    /// carried as they are, a sequence at its own bound, and a fixed array is
    /// not. Red if a type joins or leaves the set item 3 and the amendment for a
    /// call that carries a byte string and a text name.
    #[test]
    fn a_truth_value_an_integer_a_byte_string_and_a_text_are_carried_and_an_array_is_not() {
        let seam = seam_importing(None, None, true);
        for scalar in [SceType::Bool, SceType::Uint16, SceType::Int64] {
            let ty = ValueType::Scalar(scalar);
            assert_eq!(carried(&SeamType::Value(ty.clone()), &seam), Ok(ty));
        }
        for sequence in [
            ValueType::Bytes { max: Bound::of(8) },
            ValueType::Text { max: Bound::of(16) },
        ] {
            assert_eq!(
                carried(&SeamType::Value(sequence.clone()), &seam),
                Ok(sequence)
            );
        }
        let array = SeamType::Value(ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(2).at_least(2),
        });
        assert_eq!(carried(&array, &seam), Err(CARRIED.to_string()));
    }

    /// The statechart's type `enum:tx`, as a call carries the seam's
    /// `tx_result`.
    fn tx() -> ValueType {
        ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "tx".to_string(),
        }))
    }

    /// A C11 machine holds each value a call carries in the type the seam's
    /// header takes it in: an integer in its C type, an enumeration in the
    /// type its document declares, found by the statechart's alias, and a
    /// byte string and a text in the buffer of their bound, with the function
    /// that fills it. An enumeration the seam does not import and a fixed
    /// array are held in none. Red if `C11Held::of` names the machine's alias
    /// of an enumeration's type, or passes a sequence as a value.
    #[test]
    fn a_c11_machine_holds_a_carried_value_in_the_type_the_seams_header_takes() {
        let seam = seam_importing(Some("tx"), None, true);
        assert_eq!(
            C11Held::of(&seam, &ValueType::Scalar(SceType::Uint16)),
            Some(C11Held::Value("uint16_t".to_string()))
        );
        assert_eq!(
            C11Held::of(&seam, &tx()),
            Some(C11Held::Value("TxResult_t".to_string()))
        );
        assert_eq!(
            C11Held::of(&seam, &ValueType::Bytes { max: Bound::of(8) }),
            Some(C11Held::Lent {
                ty: "sce_static_bytes_8_t".to_string(),
                of: "sce_static_bytes_8_of".to_string(),
            })
        );
        assert_eq!(
            C11Held::of(&seam, &ValueType::Text { max: Bound::of(16) }),
            Some(C11Held::Lent {
                ty: "sce_static_string_16_t".to_string(),
                of: "sce_static_string_16_of".to_string(),
            })
        );
        let other = ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "other".to_string(),
        }));
        assert_eq!(C11Held::of(&seam, &other), None);
        let array = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(2).at_least(2),
        };
        assert_eq!(C11Held::of(&seam, &array), None);
    }

    /// A value is held in a local of its type and passed as it is; a byte
    /// string or a text is held in the seam's type of it, filled from what the
    /// machine reads, and passed by its address. Red if `C11Held::hold` passes
    /// a sequence by value, which the seam's function does not take.
    #[test]
    fn a_c11_call_passes_a_value_as_it_is_and_lends_a_sequence_by_its_address() {
        assert_eq!(
            C11Held::Value("uint16_t".to_string()).hold(0, "sm->want"),
            (
                "const uint16_t sce_arg_0 = sm->want;".to_string(),
                "sce_arg_0".to_string()
            )
        );
        let lent = C11Held::Lent {
            ty: "stamp_text_8_t".to_string(),
            of: "stamp_text_8_of".to_string(),
        };
        assert_eq!(
            lent.hold(1, "sm->who.data"),
            (
                "const stamp_text_8_t sce_arg_1 = stamp_text_8_of(sm->who.data);".to_string(),
                "&sce_arg_1".to_string()
            )
        );
    }

    /// The call site of an action of a C11 machine: the argument held, the
    /// call made through the host's caller, and a breach raised before the
    /// block is left; where an argument can fail, the failure is received
    /// after the arguments are held and before the caller is asked for, and
    /// the call is not made. Red if `C11SeamAct::statement` makes the call
    /// before it reads the failure, or leaves the block without raising.
    #[test]
    fn a_c11_action_holds_its_arguments_then_calls_and_raises_a_breach() {
        let act = C11SeamAct {
            call: "stock_call_release".to_string(),
            caller: "sm->actions.stock(sm->actions.user_data)".to_string(),
            params: vec![("count".to_string(), ValueType::Scalar(SceType::Uint16))],
            held: vec![C11Held::Value("uint16_t".to_string())],
        };
        let made =
            "sce_seam_fault_t sce_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u }; \
                    if (!stock_call_release(sm->actions.stock(sm->actions.user_data), sce_arg_0, \
                    &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }";
        assert_eq!(
            act.statement(&["sm->want".to_string()], None),
            format!("{{ const uint16_t sce_arg_0 = sm->want; {made}")
        );
        assert_eq!(
            act.statement(&["sm->want".to_string()], Some("raise();")),
            format!(
                "{{ sce_forge_algorithm_failure_t sce_failure_ = {{0}}; \
                 const uint16_t sce_arg_0 = sm->want; \
                 if (sce_failure_.failed) {{ raise(); return; }} {made}"
            )
        );
    }

    /// The completion record of a C11 start site is filled from the answer: a
    /// value as it is, a text borrowed once it is ended at its bound, and a
    /// byte string copied at most to the record's bound under the length the
    /// body gave. Red if `c11_fill` borrows a text it did not end, or copies
    /// as many bytes as the body said it wrote.
    #[test]
    fn a_c11_completion_is_filled_from_the_answer_within_the_records_bounds() {
        assert_eq!(
            c11_fill("result", &ValueType::Scalar(SceType::Uint16), "sce_result"),
            "sce_record.result = sce_result;"
        );
        assert_eq!(
            c11_fill(
                "result",
                &ValueType::Text { max: Bound::of(16) },
                "sce_result"
            ),
            "sce_result.data[sizeof(sce_result.data) - 1u] = '\\0'; \
             sce_record.result = sce_result.data;"
        );
        assert_eq!(
            c11_fill(
                "tag",
                &ValueType::Bytes { max: Bound::of(32) },
                "sce_result.tag"
            ),
            "sce_record.tag_len = sce_result.tag.len; memcpy(sce_record.tag, \
             sce_result.tag.data, sce_result.tag.len < sizeof(sce_record.tag) ? \
             sce_result.tag.len : sizeof(sce_record.tag));"
        );
    }

    /// The host's table of a C11 machine answers the checked caller of each
    /// seam the machine imports, by the import's alias, and the machine asks
    /// it with the host's own state; a machine that imports none adds no
    /// member, and holds no breach. Red if the member is named by the seam,
    /// which two imports of one seam would share.
    #[test]
    fn a_c11_hosts_table_answers_the_caller_of_each_seam_by_its_alias() {
        let model = SCXMLModel {
            imported_seams: BTreeMap::from([(
                "link".to_string(),
                seam_importing(None, None, true),
            )]),
            ..SCXMLModel::default()
        };
        let members = c11_host_members(&model);
        assert_eq!(members.len(), 1, "{members:?}");
        assert_eq!(members[0].0, "link");
        assert!(
            members[0]
                .1
                .ends_with("    link_tx_caller_t *(*link)(void *user_data);\n"),
            "{}",
            members[0].1
        );
        assert_eq!(
            c11_caller(&model.imported_seams["link"]),
            "sm->actions.link(sm->actions.user_data)"
        );
        assert_eq!(c11_includes(&model), ["#include \"link_tx.h\""]);
        // The seam of this model declares no operation, so no call breaks one.
        assert_eq!(c11_breach_max_len(&model), 0);
        let none = SCXMLModel::default();
        assert!(c11_host_members(&none).is_empty());
        assert!(c11_includes(&none).is_empty());
        assert_eq!(c11_breach_max_len(&none), 0);
    }

    /// Rust and C11 call a seam, and every refusal says why its lane calls
    /// none: C++ by what its machine lacks, the lanes that generate no seam by
    /// that, and the Interpreter by its having no compiled body. Red if a lane
    /// joins `SEAM_CALL_LANES` with no site, or a refusal gives no reason.
    #[test]
    fn the_lanes_that_call_a_seam_are_rust_and_c11_and_every_other_says_why() {
        assert_eq!(
            SEAM_CALL_LANES,
            [
                HostLane::Generated(Language::Rust),
                HostLane::Generated(Language::C11)
            ]
        );
        for language in Language::ALL.iter() {
            let lane = HostLane::Generated(*language);
            assert_eq!(
                why_not(lane).is_empty(),
                SEAM_CALL_LANES.contains(&lane),
                "{language:?}"
            );
        }
        assert!(why_not(HostLane::Generated(Language::Cpp)).contains("C++ machine"));
        assert!(!why_not(HostLane::Interpreter).is_empty());
    }

    /// A record the build derives keeps the mark of each field it takes from a
    /// document that declares one (docs/adr/0109, D14), on the schema the typed
    /// paths read and under the record's identity where a mark is judged; a
    /// field no document marks has none. Red if `record` derives its fields
    /// with no mark, which is how the completion of a call of a seam lost the
    /// marks of the record its operation answers.
    #[test]
    fn a_derived_record_keeps_the_marks_of_the_fields_it_takes() {
        use crate::forge::model::Sensitivity;
        let marks = FieldMarks::from([
            ("subject".to_string(), Sensitivity::Personal),
            ("token".to_string(), Sensitivity::Secret),
        ]);
        let (alias, schema, scoped) = record(
            "SeamResultOfOpen",
            "seam_result_open".to_string(),
            "done.invoke.open".to_string(),
            "sce:seam-result#open".to_string(),
            vec![
                (
                    "subject".to_string(),
                    ValueType::Text { max: Bound::of(16) },
                ),
                ("token".to_string(), ValueType::Bytes { max: Bound::of(8) }),
                ("code".to_string(), ValueType::Scalar(SceType::Uint16)),
            ],
            &marks,
            TypeScope::default(),
        );
        assert_eq!(alias, "SeamResultOfOpen");
        let declared: Vec<(&str, Option<Sensitivity>)> = schema
            .fields
            .iter()
            .map(|field| (field.id.as_str(), field.sensitivity))
            .collect();
        assert_eq!(
            declared,
            [
                ("subject", Some(Sensitivity::Personal)),
                ("token", Some(Sensitivity::Secret)),
                ("code", None),
            ]
        );
        let mut held = crate::forge::sensitivity::Marks::default();
        held.note(scoped.identity.clone(), &schema);
        assert_eq!(
            held.field("sce:seam-result#open", "token"),
            Some(Sensitivity::Secret)
        );
        assert_eq!(
            held.field("sce:seam-result#open", "subject"),
            Some(Sensitivity::Personal)
        );
        assert_eq!(held.field("sce:seam-result#open", "code"), None);
        // A record whose fields no document declares marks none.
        let (_, unmarked, _) = record(
            "SeamRequestOfOpen",
            "seam_request_open".to_string(),
            "sce.seam.request.open".to_string(),
            "sce:seam-request#open".to_string(),
            vec![("key".to_string(), ValueType::Scalar(SceType::Uint16))],
            &FieldMarks::new(),
            TypeScope::default(),
        );
        assert!(unmarked.fields.iter().all(|f| f.sensitivity.is_none()));
    }
}
