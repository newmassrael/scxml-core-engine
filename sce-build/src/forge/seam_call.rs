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
//!   carries a byte string and a text, and a value that may be absent where
//!   [`carried`] says, the amendment for a value that may be absent). Each is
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
//!   the type the seam's header takes it in, where the machine's scratch holds
//!   the call's arguments and answer ([`C11_SEAM_CALLS`]), calls the operation through that
//!   caller and delivers its result or its breach as the start's completion
//!   ([`c11_call_sites`]). An action's call is written by the same rule
//!   ([`C11SeamAct`]).
//! - **It writes the C++ call** (the amendment for a C++ machine that calls a
//!   seam): the machine's host answers the checked caller of each seam it
//!   imports as a pointer it never reads through ([`cpp_host_members`]), and
//!   the start site calls the entry the seam's C11 header declares over the
//!   operation's checked call, every value in a type C and C++ spell alike,
//!   and delivers its result or its breach as the start's completion
//!   ([`cpp_call_sites`]). The machine declares the entries itself
//!   ([`cpp_entry_decls`]) and includes no header of the C11 lane. An action's
//!   call is written by the same rule ([`CppSeamAct`]).
//! - **It refuses a lane that calls no seam** ([`refuse_unserved`], item 11):
//!   Rust, C11 and C++ call one; every other backend, and the Interpreter,
//!   refuses the machine by name at the import, as does a machine whose seam
//!   the build did not read, which a document parsed without its imports is.

use crate::rows::Placed as _;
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
use crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM;
use crate::language::Language;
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
/// proves, C11's, whose bodies CBMC proves (docs/adr/0170, the amendment of
/// order step 4, and the amendment for a C11 machine that calls a seam), and
/// C++'s, whose machine calls a C11 body through the entries of the seam's
/// C11 header (the amendment for a C++ machine that calls a seam): no seam is
/// generated for C++, so the interface a C++ machine calls is the C11 one.
pub const SEAM_CALL_LANES: &[HostLane] = &[
    HostLane::Generated(Language::Rust),
    HostLane::Generated(Language::C11),
    HostLane::Generated(Language::Cpp),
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
    pub records: BTreeMap<String, crate::forge::seam::ResultRecord>,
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
    /// The operation waits (docs/adr/0243, D1): the call is handed to the
    /// runner of the host where it starts, held in the saved state while it
    /// runs and started again by a restore, and `within_us` is its deadline
    /// on the engine's clock; `false` until resolved.
    pub waits: bool,
    /// The alias of the request record the build derives, one field for each
    /// parameter the request carries; empty for an operation none of whose
    /// parameters a request carries ([`handed`]), whose request is no record,
    /// and until resolved.
    pub request: String,
    /// The alias of the completion record the build derives; empty until
    /// resolved.
    pub result: String,
    /// `sce:observes="<stream>"`: the observed stream a call of an operation
    /// that pulls appends its page to, whose cursor the session keeps and the
    /// call reads (docs/adr/0243, D2); `None` for a call that names none.
    pub observes: Option<String>,
    /// `sce:for="<journal>"`: the journal whose entry the call is made for, the
    /// one the session took last, by which every start of the call for it is
    /// one operation (docs/adr/0243, D6); `None` for a call named by its
    /// invocation. Held to the deployment where the machine is generated with
    /// one (`crate::mesh::topology::check_carried`).
    pub made_for: Option<String>,
    /// Each record a change of the page of an operation that pulls may be, as
    /// the build derives it for the call, in the order the operation names
    /// them; empty for a call of an operation that does not pull, and until
    /// resolved.
    pub page: Vec<PageRecord>,
}

/// A record a change of the page of a call of an operation that pulls may be
/// (docs/adr/0243, D2), as the build derives it for the call: what the body of
/// the call appends a change of it to the observed stream as.
#[derive(Debug, Clone)]
pub struct PageRecord {
    /// The alias the seam imports the record under, which names the variant of
    /// the page's change that holds it.
    pub alias: String,
    /// The alias of the record the build derives of it for the call, one field
    /// for each of its fields.
    pub record: String,
    /// Its fields, each in the type a call carries it in, in the order its
    /// event schema declares them.
    pub fields: Vec<(String, ValueType)>,
    /// The id an entry of it names its schema by: the event its schema
    /// declares (docs/adr/0114, D1).
    pub schema: String,
    /// Its schema's revision.
    pub revision: u32,
    /// The field its schema marks its valid time, which an entry of it holds
    /// from (docs/adr/0243, D4); `None` for a schema that marks none.
    pub valid_time: Option<String>,
    /// The description the record codec writes an entry of it by
    /// (`crate::forge::payload_record::describe`); empty until resolved.
    pub description: String,
}

impl SeamCallInvoke {
    /// The type of the parameter `name` where the site of the call hands the
    /// operation its argument in that type ([`handed`]): what the `<param>`
    /// that gives it is judged and lowered into, a field of no request.
    /// `None` for a parameter the request carries, and for a name of none.
    pub(crate) fn handed(&self, name: &str) -> Option<&ValueType> {
        self.params
            .iter()
            .find(|(param, ty)| param == name && handed(ty))
            .map(|(_, ty)| ty)
    }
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

/// The `sce:` attribute of a call of an operation that pulls that names the
/// observed stream its page is appended to (docs/adr/0243, D2).
pub const OBSERVES_ATTRIBUTE: &str = "observes";

/// The `sce:` attribute of a call that names the journal whose entry the call
/// is made for (docs/adr/0243, D6).
pub const FOR_ATTRIBUTE: &str = "for";

/// Read `sce:operation` from the `<invoke>` `node` of type `invoke_type`, and
/// refuse the shapes a call of a seam cannot have where they are written
/// (docs/adr/0170, the amendment of order step 6, items 2 and 3): `sce:operation`
/// on an invocation of another type; a call of none, of no `id`, of a value
/// that is no `<alias>.<operation>`; one that writes a `src`, a `srcexpr`, a
/// `typeexpr`, an `idlocation`, a `namelist`, an `autoforward`, a
/// `sce:request` or a `sce:result`, a `<content>` or a `<finalize>`, or the
/// deadline parameter; and `sce:observes` or `sce:for` on an invocation of
/// another type, or naming nothing. `None` for an invocation of another type
/// that names no operation. What it names is judged where the imports resolve ([`resolve`]).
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
        let typed_as = if invoke_type.is_empty() {
            "names no type".to_string()
        } else {
            format!("is of type \"{invoke_type}\"")
        };
        let Some(attribute) = operation else {
            for name in [OBSERVES_ATTRIBUTE, FOR_ATTRIBUTE] {
                if let Some(clause) = crate::sce_attr::attribute(node, name) {
                    return Err(refuse_on(
                        node,
                        clause.value(),
                        format!(
                            "sce:{name} is a clause of a call of a seam, an <invoke> of type \
                             \"{SEAM_INVOKE_TYPE}\", and this one {typed_as} and calls none"
                        ),
                    ));
                }
            }
            return Ok(None);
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
    let observes = match crate::sce_attr::attribute(node, OBSERVES_ATTRIBUTE) {
        Some(stream) if stream.value().trim().is_empty() => {
            return Err(refuse_on(
                node,
                &format!("sce:{OBSERVES_ATTRIBUTE}"),
                "sce:observes names the observed stream the call's page is appended to, and \
                 this one names none"
                    .to_string(),
            ));
        }
        Some(stream) => Some(stream.value().trim().to_string()),
        None => None,
    };
    let made_for = match crate::sce_attr::attribute(node, FOR_ATTRIBUTE) {
        Some(journal) if journal.value().trim().is_empty() => {
            return Err(refuse_on(
                node,
                &format!("sce:{FOR_ATTRIBUTE}"),
                "sce:for names the journal whose entry the call is made for, and this one names \
                 none"
                    .to_string(),
            ));
        }
        Some(journal) => Some(journal.value().trim().to_string()),
        None => None,
    };
    let pos = node.document().place_at(attribute.range_value().start);
    Ok(Some(SeamCallInvoke {
        alias: alias.to_string(),
        operation: operation.to_string(),
        at: Some(SourceLocation {
            file: crate::parser::artifact_label(diag_label),
            line: Some(pos.row),
            col: Some(pos.col),
        }),
        observes,
        made_for,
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
        // The description an entry of each record of the page is written by,
        // read once the records are in the scope (docs/adr/0243, D2).
        let mut call = one.call;
        for page in &mut call.page {
            page.description = crate::forge::payload_record::describe(
                &ValueType::Record {
                    alias: page.record.clone(),
                },
                &model.imported_type_scope,
            )
            .map_err(|why| {
                let at = call.at.as_ref();
                Located::new(
                    ForgeError::from(ValidationError::SeamCall {
                        construct: format!(
                            "<invoke type=\"{SEAM_INVOKE_TYPE}\" id=\"{}\">",
                            one.invoke_id
                        ),
                        observed: page.alias.clone(),
                        detail: format!(
                            "the record '{}' a change of the page may be has no deterministic \
                             CBOR an entry of the observed stream could hold (docs/adr/0101, \
                             section 2): {why}",
                            page.alias
                        ),
                    }),
                    diag_label,
                    at.and_then(|l| l.line),
                    at.and_then(|l| l.col),
                )
            })?;
        }
        for state in model.states.values_mut() {
            for invoke in &mut state.invokes {
                let Invoke::Unsupported(info) = invoke else {
                    continue;
                };
                if info.base.invoke_id != one.invoke_id {
                    continue;
                }
                if let Some(held) = info.seam_call.as_deref_mut() {
                    *held = call.clone();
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
        seams.insert(
            import.alias.clone(),
            imported_seam(import, base_dir, diag_label, &callers)?,
        );
    }
    Ok(seams)
}

/// The seam `import` names, read from `base_dir`, with the enumerations it
/// imports held to `callers`, the statechart's imports of enumerations
/// ([`seam_enums`]). The one reading of an imported seam, a seam's above it
/// as well: a defect of the seam is reported at the seam, in its own words, as
/// its own check reports it.
fn imported_seam(
    import: &ForgeImport,
    base_dir: &Path,
    diag_label: &str,
    callers: &[CallerEnum],
) -> Result<ImportedSeam, Located<ForgeError>> {
    let read = crate::forge::seam::read_import(import, base_dir, diag_label)?;
    let enums = seam_enums(&read.parsed, &read.base_dir, callers);
    let records = crate::forge::seam::result_records(&read.parsed, &read.base_dir);
    let ForgeDocument::Seam(seam) = read.parsed.document else {
        unreachable!("read_import reads a seam alone");
    };
    Ok(ImportedSeam {
        alias: import.alias.clone(),
        seam,
        line: import.line,
        enums,
        records,
    })
}

/// The standard seam `src` (`sce:std/...`), read as a statechart's import of
/// it under `alias` is, with no enumeration of the statechart's held to the
/// seam's: the seam a host feature's invocation is the call of where a model
/// reads it (docs/adr/0170, the amendment of 2026-12-09;
/// [`crate::forge::standard_host::StandardSeam`]), which no document imports.
/// `diag_label` names the document whose invocation asks for it.
pub fn read_standard(
    src: &str,
    alias: &str,
    diag_label: &str,
) -> Result<ImportedSeam, Located<ForgeError>> {
    imported_seam(
        &ForgeImport::written(ForgeKind::Seam, src, alias),
        Path::new(""),
        diag_label,
        &[],
    )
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

/// Where a call carries a value: into the operation, as a parameter the
/// statechart gives, or back from it, as its result or a field of the record
/// it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carriage {
    /// A parameter of the operation.
    Taken,
    /// The operation's result, or a field of the record it answers.
    Answered,
    /// A field of a record a change of the page of an operation that pulls may
    /// be (docs/adr/0243, D2), which the body of the call reads for the entry
    /// it makes of the change and the statechart never does.
    Changed,
}

/// Whether `scalar` is a `bool` or a fixed-width integer, which a call carries
/// as it is and an entry of a seam's C11 header takes as it is
/// ([`crate::forge::seam_names::EntryCrossing::plain`]).
fn plain(scalar: &SceType) -> bool {
    crate::forge::seam_names::EntryCrossing::plain(scalar)
}

/// The type a call of the seam `imported` carries a value of `ty` in, where it
/// crosses as `carriage` says: `bool` and the fixed-width integers as they are
/// (item 3); an enumeration as the enumeration the statechart imports from the
/// document the seam imports it from, by the alias of the statechart's import
/// (the amendment for the first seam written above another, item 1); a byte
/// string and a text as they are, at the seam's bound (the amendment for a call
/// that carries a byte string and a text); of the values that may be absent, a
/// `bool`, an integer and a byte string either way (docs/adr/0212, the order
/// of work, step 6) and a text an operation answers; and, of the lists of a
/// count, one of integers and one of texts an operation takes (the amendment
/// for a value that may be absent); and, in a change of a page alone, a JSON
/// object of no schema, or one that may be absent (docs/adr/0163, "Amendment
/// (2026-12-25)", A1). Why a call carries no value of `ty`, as a refusal of one
/// ends, for every other type.
pub(crate) fn carried(
    ty: &SeamType,
    imported: &ImportedSeam,
    carriage: Carriage,
) -> Result<ValueType, String> {
    match ty.value() {
        Some(ValueType::Scalar(SceType::Enum(reference))) => {
            imported.call_enum(&reference.alias).map(ValueType::Scalar)
        }
        Some(ValueType::Scalar(scalar)) if plain(scalar) => Ok(ValueType::Scalar(scalar.clone())),
        Some(
            sequence
            @ (ValueType::Bytes { .. } | ValueType::Text { .. } | ValueType::Regexp { .. }),
        ) => Ok(sequence.clone()),
        Some(absent @ ValueType::Optional { elem }) => match (&**elem, carriage) {
            (ValueType::Scalar(scalar), _) if plain(scalar) => Ok(absent.clone()),
            (ValueType::Bytes { .. }, _) => Ok(absent.clone()),
            (
                ValueType::Text { .. } | ValueType::Regexp { .. },
                Carriage::Answered | Carriage::Changed,
            ) => Ok(absent.clone()),
            (ValueType::JsonObject(_), Carriage::Changed) => Ok(absent.clone()),
            _ => Err(ABSENT.to_string()),
        },
        Some(object @ ValueType::JsonObject(_)) if carriage == Carriage::Changed => {
            Ok(object.clone())
        }
        Some(list @ ValueType::List { elem, max }) if !crate::forge::seam::fixed(max) => {
            if carriage == Carriage::Taken && listed(elem) {
                Ok(list.clone())
            } else {
                Err(LISTED.to_string())
            }
        }
        _ => Err(CARRIED.to_string()),
    }
}

/// Whether a call carries a list of a count of `elem` into an operation: a
/// fixed-width integer or a text, the elements every lane hands over
/// ([`crate::forge::seam_names::EntryCrossing::integer`]).
fn listed(elem: &ValueType) -> bool {
    match elem {
        ValueType::Scalar(scalar) => crate::forge::seam_names::EntryCrossing::integer(scalar),
        ValueType::Text { .. } | ValueType::Regexp { .. } => true,
        _ => false,
    }
}

/// Whether the site of a call hands the operation a parameter of `ty`, a type
/// a call carries ([`carried`]), in its own type, with no field of the
/// request the build derives for it: a value that may be absent, which the
/// text a request crosses as has no spelling for (docs/adr/0055, section 2),
/// and a list of a count, which no expression reads as a value and a request
/// holds no field of.
pub(crate) fn handed(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Optional { .. } | ValueType::List { .. })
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
                       string and a text, a bool, an integer or a byte string that may be \
                       absent, a list of a count of integers or of texts an operation takes, \
                       and a record of the values an operation answers, field by field: a \
                       handle is the world's alone, and a fixed array joins with the first \
                       seam that needs one";

/// Why a call does not carry a value that may be absent of an element it does
/// not, as each refusal of one ends: a text is lifted into a value that may be
/// absent inside no expression of C11, so none is given as a parameter, and an
/// enumeration's crosses no entry of a seam's C11 header.
const ABSENT: &str = "of the values that may be absent a call carries a bool, an integer and a \
                      byte string, and a text where an operation answers one: any other joins \
                      with the first seam that needs one";

/// Why a call does not carry a list of a count of an element it does not, or
/// one an operation answers, as each refusal of one ends: a list variable is
/// filled by appends and taken whole from an algorithm alone, so no completion
/// hands one back; and a list of `bool` is held by a C++ machine in a vector
/// that lends no array of them.
const LISTED: &str = "of the lists of a count a call carries one of fixed-width integers and \
                      one of texts, where an operation takes one: any other joins with the \
                      first seam that needs one";

/// Whether a parameter of `ty`, a type a call carries ([`carried`]), is given
/// by the name of the variable that holds its value whole ([`named_argument`]):
/// a list of a count, which no expression reads as a value, and a byte string
/// that may be absent, which no expression of C11 makes, absent or lifted
/// (docs/adr/0055, section 5), so that every lane hands the operation the
/// value a variable holds (docs/adr/0212, the order of work, step 6).
pub(crate) fn given_by_name(ty: &ValueType) -> bool {
    match ty {
        ValueType::List { .. } => true,
        ValueType::Optional { elem } => matches!(**elem, ValueType::Bytes { .. }),
        _ => false,
    }
}

/// The variable of `scope` the argument `written` names for the parameter
/// `param` of a call of a seam, whose type `ty` a call carries and gives by
/// name ([`given_by_name`]): a list of a count is no value an expression reads
/// ([`crate::forge::type_ctx::StaticScope::list_read_as_value`]), and a byte
/// string that may be absent no value an expression of C11 makes, so the
/// argument is the name of the variable of that kind that holds it whole, and
/// the variable's type fits the parameter's (docs/adr/0086, section 5.1), so
/// the copy the site makes of it refuses nothing. Why the argument gives the
/// parameter no such value otherwise, as the detail of a `validation/seam-call`.
pub(crate) fn named_argument<'s>(
    scope: &'s crate::forge::type_ctx::StaticScope,
    written: &str,
    param: &str,
    ty: &ValueType,
) -> Result<&'s crate::model::Variable, String> {
    let name = written.trim();
    let (what, holder) = match ty {
        ValueType::List { .. } => ("a list", "the list variable"),
        _ => ("a byte string that may be absent", "the variable"),
    };
    let held = scope.variables.iter().find_map(|var| {
        let place = crate::forge::value_path::variable_place(var)?;
        let alike = matches!(
            (&place.ty, ty),
            (ValueType::List { .. }, ValueType::List { .. })
                | (ValueType::Optional { .. }, ValueType::Optional { .. })
        );
        (var.id == name && alike).then_some((var, place))
    });
    let Some((var, place)) = held else {
        return Err(format!(
            "the parameter '{param}' is `{ty}`, and a call of a seam is given {what} by the \
             name of {holder} that holds it whole: '{name}' names none"
        ));
    };
    // The elements a call's list holds, and the bytes of a value that may be
    // absent, name no document, so no alias is read.
    let names = crate::forge::static_datamodel::ScopedNames {
        from: None,
        to: None,
    };
    crate::forge::value_type::fits(&place.ty, ty, &names).map_err(|misfit| {
        format!(
            "the parameter '{param}' is `{ty}`, and {}: declare the variable within the \
             parameter's bounds",
            misfit.sentence(name)
        )
    })?;
    Ok(var)
}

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
    // A call of an operation that pulls appends its page to the observed
    // stream it names, which the session keeps the cursor of, and a call of
    // one that does not pull names none (docs/adr/0243, D2).
    match (&operation.pull, &call.observes) {
        (Some(_), None) => {
            return Err(refuse(
                at_operation,
                &written,
                format!(
                    "the operation '{}' pulls, and its call names the observed stream its page \
                     is appended to and its cursor kept for: write sce:observes=\"<stream>\" on \
                     the invocation (docs/adr/0243, D2)",
                    operation.name
                ),
            ));
        }
        (None, Some(stream)) => {
            return Err(refuse(
                at_operation,
                stream,
                format!(
                    "sce:observes names the observed stream a call of an operation that pulls \
                     appends its page to, and the operation '{}' does not pull (docs/adr/0243, \
                     D2)",
                    operation.name
                ),
            ));
        }
        _ => {}
    }
    // A call made for the entry of a journal is one operation however often it
    // starts, which only a call the platform starts again can be; a pull reads
    // the source on from its session's cursor, so two pulls are two whatever
    // entry the session took (docs/adr/0243, D6).
    if let Some(journal) = &call.made_for {
        let why = if operation.pull.is_some() {
            Some(format!(
                "sce:for makes every start of a call for one entry one operation, and the \
                 operation '{}' pulls: each call of it reads the changes past the cursor the \
                 session keeps for the stream it observes",
                operation.name
            ))
        } else if !operation.waits {
            Some(format!(
                "sce:for names the journal whose entry a call that waits is made for, and the \
                 operation '{}' does not wait (waits=\"true\"): its call ends where it starts and \
                 is never started again",
                operation.name
            ))
        } else {
            None
        };
        if let Some(why) = why {
            return Err(refuse(
                at_operation,
                journal,
                format!("{why} (docs/adr/0243, D6)"),
            ));
        }
    }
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
                    carried(
                        &SeamType::Value(ty.clone()),
                        found.imported,
                        Carriage::Answered,
                    )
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
            let held = carried(result, found.imported, Carriage::Answered).map_err(|why| {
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
    // The cursor of a pull, its first parameter, is the one the session keeps
    // for the stream the call observes, which the call reads where it starts
    // (docs/adr/0243, D2): no `<param>` gives it.
    let given: &[(String, ValueType)] = if operation.pull.is_some() {
        if let Some(param) = info
            .base
            .params
            .iter()
            .find(|param| param.name == crate::forge::seam::PULL_CURSOR)
        {
            return Err(refuse(
                param.source_location.as_ref().or(at_operation),
                crate::forge::seam::PULL_CURSOR,
                format!(
                    "the cursor of '{}' is the one the session keeps for the stream sce:observes \
                     names, which the call reads where it starts: no <param> gives it \
                     (docs/adr/0243, D2)",
                    operation.name
                ),
            ));
        }
        params.get(1..).unwrap_or_default()
    } else {
        &params
    };
    hold_arguments(
        given,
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
    // A call that waits is started again by a restore from the request a saved
    // state holds (docs/adr/0243, D1), so each argument is a field of it, and
    // an argument the site hands the operation in its own type is none.
    if operation.waits {
        if let Some((name, ty)) = params.iter().find(|(_, ty)| handed(ty)) {
            let at = info
                .base
                .params
                .iter()
                .find(|param| param.name == *name)
                .and_then(|param| param.source_location.as_ref())
                .or(at_operation);
            return Err(refuse(
                at,
                name,
                format!(
                    "the operation '{}' waits, and a restore starts its call again from the \
                     request the saved state holds, which carries no `{ty}`: the parameter \
                     '{name}' of an operation that waits is a value a request carries \
                     (docs/adr/0243, D1)",
                    operation.name
                ),
            ));
        }
    }
    let suffix = crate::letter_case::to_pascal_case(info.base.field_suffix.clone());
    let snake = crate::letter_case::to_snake_case(info.base.field_suffix.clone());
    // A parameter the site hands the operation in its own type is no field of
    // the request ([`handed`]).
    let requested: Vec<(String, ValueType)> = params
        .iter()
        .filter(|(_, ty)| !handed(ty))
        .cloned()
        .collect();
    let request = if requested.is_empty() {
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
            requested.clone(),
            // A parameter of an operation declares a type and no mark.
            &FieldMarks::new(),
            record_scope(found.imported, requested.iter().map(|(_, ty)| ty)),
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
    // Each record a change of the page of a pull may be is derived for the
    // call as its completion is, field by field, each field in the type a call
    // carries it in under the mark its document declares on it: what the body
    // appends a change of it to the observed stream as (docs/adr/0243, D2).
    let mut page = Vec::new();
    for alias in operation.pull.iter().flat_map(|pull| &pull.page) {
        let Some(changed) = found.imported.records.get(alias) else {
            return Err(refuse(
                at_operation,
                &written,
                format!(
                    "the record '{alias}' a change of the page of '{}' may be could not be read",
                    operation.name
                ),
            ));
        };
        let fields = changed
            .fields
            .iter()
            .map(|(field, ty)| {
                carried(
                    &SeamType::Value(ty.clone()),
                    found.imported,
                    Carriage::Changed,
                )
                .map(|held| (field.clone(), held))
                .map_err(|why| {
                    refuse(
                        at_operation,
                        &written,
                        format!(
                            "the field '{field}' of the record '{alias}' a change of the page of \
                             '{}' may be is `{ty}`, and {why}",
                            operation.name
                        ),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let derived = format!(
            "SeamPageOf{suffix}{}",
            crate::letter_case::to_pascal_case(alias.clone())
        );
        if model.imported_records.contains_key(derived.as_str()) {
            return Err(refuse(
                at_operation,
                &written,
                format!(
                    "the build names the record of a change of the page `{derived}`, and the \
                     document imports another record as `{derived}`: rename the import"
                ),
            ));
        }
        records.push(record(
            &derived,
            format!(
                "seam_page_{snake}_{}",
                crate::letter_case::to_snake_case(alias.clone())
            ),
            format!("sce.seam.page.{invoke_id}.{alias}"),
            format!("sce:seam-page#{invoke_id}.{alias}"),
            fields.clone(),
            &changed.marks,
            record_scope(found.imported, fields.iter().map(|(_, ty)| ty)),
        ));
        page.push(PageRecord {
            alias: alias.clone(),
            record: derived,
            fields,
            schema: changed.event_name.clone(),
            revision: changed.revision,
            valid_time: changed.valid_time.clone(),
            description: String::new(),
        });
    }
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
            waits: operation.waits,
            request,
            result: completion,
            observes: call.observes.clone(),
            made_for: call.made_for.clone(),
            page,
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
            carried(&param.sce_type, imported, Carriage::Taken)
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
                crate::forge::import_source::scoped_enum_of(&held.model, held.source.clone()),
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
        blobs: Default::default(),
    };
    (alias.to_string(), schema, scoped)
}

/// The Rust unit of `seam`, as a machine that imports it names it: the
/// machine's sibling, `super::<snake>` (item 1).
fn rust_unit(seam: &SeamModel) -> String {
    format!(
        "super::{}",
        crate::letter_case::to_snake_case(seam.name.clone())
    )
}

/// The accessor of a machine's host that answers the checked caller of the seam
/// imported as `alias` (item 9): the alias, as a method of the Rust
/// `<Machine>Seams` and a member of a C11 machine's host table are spelled.
fn accessor(alias: &str) -> String {
    crate::letter_case::to_snake_case(alias.to_string())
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
    // docs/adr/0243, D1: the bodies of the calls that wait run over the host on
    // the threads of the host's runner, so such a machine's host crosses them.
    let (bound, crossing) = if makes_waiting_calls(model) {
        (
            ": Send",
            "/// The bodies of its calls that wait run over the host on the threads of\n\
             /// the host's runner (docs/adr/0243, D1).\n",
        )
    } else {
        ("", "")
    };
    let accessors: String = model
        .imported_seams
        .values()
        .map(|imported| {
            let (calls, _) = crate::forge::seam_names::seam_caller_names(&imported.seam.name);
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
         {crossing}pub trait {trait_name}{bound} {{\n{accessors}}}\n\n"
    )
}

/// A seam a Rust machine imports, by the names its host answers it with
/// ([`rust_seams_trait`]): what a program that builds the host of its own
/// names (docs/adr/0238, D1).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HostSeam {
    /// The name of the seam's document.
    pub name: String,
    /// The method of the host that answers it.
    pub accessor: String,
    /// The generated module of the seam, a sibling of the machine's.
    pub unit: String,
    /// The trait of its operations as the machine calls them.
    pub calls: String,
    /// Its checked caller, which a body and a world make.
    pub caller: String,
    /// Whether the machine calls an operation of it that waits: such a call alone
    /// has an identity its world makes an exchange under (docs/adr/0243, D1).
    pub waits: bool,
}

/// The seams `model` imports, each once per import, in the order of their
/// aliases.
pub fn rust_host_seams(model: &SCXMLModel) -> Vec<HostSeam> {
    model
        .imported_seams
        .values()
        .map(|imported| {
            let (calls, _) = crate::forge::seam_names::seam_caller_names(&imported.seam.name);
            HostSeam {
                name: imported.seam.name.clone(),
                accessor: accessor(&imported.alias),
                unit: crate::letter_case::to_snake_case(imported.seam.name.clone()),
                calls,
                caller: crate::forge::seam_names::seam_caller_type(&imported.seam.name),
                waits: waiting_calls(model).any(|call| call.alias == imported.alias),
            }
        })
        .collect()
}

/// Whether a call of an operation that waits is made by an `<invoke>` of
/// `model` (docs/adr/0243, D1).
pub fn makes_waiting_calls(model: &SCXMLModel) -> bool {
    waiting_calls(model).next().is_some()
}

/// The calls the `<invoke>`s of `model` make of an operation that waits.
fn waiting_calls(model: &SCXMLModel) -> impl Iterator<Item = &SeamCallInvoke> {
    crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| info.seam_call.as_deref())
        .filter(|call| call.waits)
}

/// The Rust expression that makes `fault`, the `<Seam>Fault` the checked
/// caller of `seam` answered, the runtime's `SeamBreach`, which names the seam
/// by its document's name (item 5).
pub(crate) fn rust_breach(seam: &SeamModel, fault: &str) -> String {
    let (_, fault_type) = crate::forge::seam_names::seam_caller_names(&seam.name);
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
        for (_, ty) in call.page.iter().flat_map(|record| &record.fields) {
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
    crate::forge::seam_names::seam_sequence_type(&seam.name, &rust_unit(seam), ty)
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
        ValueType::Bytes { max } | ValueType::Text { max } | ValueType::Regexp { max } => Some((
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

/// The argument the `<param>` of the invocation `info` gives the parameter
/// `name`, of the type `ty` a call carries it in, lowered for `lang` by the
/// rule an action's argument is
/// ([`crate::forge::static_lowering::lower_static_argument_as`]): the typed
/// value the machine holds, never the text a host-run request carries it as.
/// A `location` names a variable, and reading one is reading it as an
/// expression (`crate::forge::static_datamodel::WireParam`). `None` when no
/// `<param>` gives the parameter, and when the argument has no lowering for
/// `lang` as that type.
fn lowered_param(
    scope: &crate::forge::type_ctx::StaticScope,
    info: &UnsupportedInvokeInfo,
    name: &str,
    ty: &ValueType,
    lang: Language,
    proven: &crate::forge::narrowing::Facts,
    held_enums: &BTreeMap<String, EnumModel>,
) -> Option<SeamArgument> {
    let param = info.base.params.iter().find(|param| param.name == name)?;
    let mut written = param.clone();
    if written.expr.trim().is_empty() {
        written.expr = written.location.clone();
    }
    lower_argument(scope, None, &written, lang, proven, held_enums, ty)
}

/// An argument of a call of a seam, lowered for one lane ([`lower_argument`]).
#[derive(Debug, Clone)]
pub(crate) struct SeamArgument {
    /// The argument as the lane's code: the value an expression computes, or,
    /// for a value given by name ([`given_by_name`]), the variable as the
    /// machine reads it.
    pub text: String,
    /// Whether it reads the typed payload of the event the call's transition
    /// takes, so the call sits under the payload's guard.
    pub reads_payload: bool,
    /// Whether computing it can fail.
    pub can_fail: bool,
    /// For a byte string or a text lent to the parameter, the bound the build
    /// proves of it ([`sequence_argument_bound`]); `None` for any other.
    pub bound: Option<u64>,
}

/// The argument `arg` gives a parameter of the type `ty`, a type a call
/// carries ([`carried`]), lowered for `lang`: the one rule an argument of a
/// call of a seam is lowered by, whichever form writes the call and whichever
/// lane makes it. A value given by name ([`given_by_name`]) is the variable
/// the argument names, as the machine reads it ([`named_argument`];
/// [`crate::forge::static_lowering::held_variable`]), which reads no payload
/// and cannot fail; every other value is lowered into the parameter's type
/// as an action's argument is
/// ([`crate::forge::static_lowering::lower_static_argument_as`]). `event` is
/// the event of the transition the call stands on, as that lowering takes it.
/// `None` for an argument validation refused, which never reaches here, and
/// for a lane that does not lower the model.
pub(crate) fn lower_argument(
    scope: &crate::forge::type_ctx::StaticScope,
    event: Option<(&str, Option<&crate::forge::model::EntrySchema>)>,
    arg: &crate::model::Param,
    lang: Language,
    proven: &crate::forge::narrowing::Facts,
    held_enums: &BTreeMap<String, EnumModel>,
    ty: &ValueType,
) -> Option<SeamArgument> {
    if given_by_name(ty) {
        let text = crate::forge::static_lowering::held_variable(scope, arg.expr.trim(), lang)?;
        return Some(SeamArgument {
            text,
            reads_payload: false,
            can_fail: false,
            bound: None,
        });
    }
    let lowered = crate::forge::static_lowering::lower_static_argument_as(
        scope, event, arg, lang, proven, held_enums, ty,
    )?;
    Some(SeamArgument {
        text: lowered.text,
        reads_payload: lowered.reads_payload,
        can_fail: lowered.can_fail,
        bound: lowered.bound,
    })
}

/// How a Rust machine makes the list of a count a parameter of a seam takes
/// from the list variable an argument names (the amendment for a value that
/// may be absent): the copy of a list into a place of a larger bound
/// (docs/adr/0086, section 5.1), which the build proved the variable fits
/// ([`named_argument`]), so it refuses nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustList {
    /// The type the seam's unit takes the list in: the runtime's bounded
    /// list held in place, of the parameter's element and bound.
    ty: String,
    /// For a list of texts, the function that copies one element into the
    /// seam's own type of it; `None` for a list of integers, each cloned.
    each: Option<String>,
}

impl RustList {
    /// How a list of `ty` is made for the seam `seam`; `None` for a type
    /// that is no list of a count a call carries ([`carried`]).
    fn of(seam: &SeamModel, ty: &ValueType) -> Option<Self> {
        let ValueType::List { elem, max } = ty else {
            return None;
        };
        if crate::forge::seam::fixed(max) {
            return None;
        }
        let (held, each) = match &**elem {
            ValueType::Scalar(scalar)
                if crate::forge::seam_names::EntryCrossing::integer(scalar) =>
            {
                (
                    crate::forge::type_spelling::rust_type(scalar).to_string(),
                    None,
                )
            }
            text @ ValueType::Text { .. } => {
                let alias = rust_sequence_type(seam, text)?;
                let each = format!("{alias}::widened");
                (alias, Some(each))
            }
            _ => return None,
        };
        Some(Self {
            ty: format!(
                "{RUST_LIST_HOME}::BoundedList<{held}, {}, {RUST_LIST_HOME}::Inline>",
                max.max
            ),
            each,
        })
    }

    /// The statement that holds in `local` the list made from `from`, the
    /// list variable as the machine reads it; the call lends it by reference.
    pub(crate) fn held(&self, local: &str, from: &str) -> String {
        let ty = &self.ty;
        match &self.each {
            Some(each) => format!(
                "let {local}: {ty} = {RUST_LIST_HOME}::BoundedList::widened_map(&{from}, {each});"
            ),
            None => format!("let {local}: {ty} = {RUST_LIST_HOME}::BoundedList::widened(&{from});"),
        }
    }
}

/// How a Rust machine makes the byte string that may be absent a parameter of
/// a seam takes from the variable an argument names ([`named_argument`]): the
/// `Option` of the seam's own type of the byte string, made from the bytes of
/// the present value the variable holds, which the build proved fit the
/// parameter's bound, so the copy refuses nothing (docs/adr/0133), and lent
/// (docs/adr/0212, the order of work, step 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustAbsentBytes {
    /// The seam's own type of the byte string ([`rust_sequence_type`]).
    ty: String,
    /// The most bytes the parameter's byte string holds.
    bound: u32,
}

impl RustAbsentBytes {
    /// How a byte string that may be absent of `ty` is made for the seam
    /// `seam`; `None` for a type of any other value.
    fn of(seam: &SeamModel, ty: &ValueType) -> Option<Self> {
        let ValueType::Optional { elem } = ty else {
            return None;
        };
        let ValueType::Bytes { max } = &**elem else {
            return None;
        };
        Some(Self {
            ty: rust_sequence_type(seam, elem)?,
            bound: max.max,
        })
    }

    /// The statement that holds in `local` the value made from `from`, the
    /// variable as the machine reads it, whatever type the machine holds the
    /// bytes in: each derefs to the slice of them. The call lends it by
    /// reference.
    pub(crate) fn held(&self, local: &str, from: &str) -> String {
        let Self { ty, bound } = self;
        let present = crate::forge::rust_optional::PRESENT;
        // The type an event schema's unit holds a field of the same type in
        // too, over its own bytes of the bound (docs/adr/0212, the order of
        // work, step 6).
        let held = crate::forge::type_spelling::optional_of(Language::Rust, ty)
            .expect("Rust wraps the type of the present value");
        format!(
            "let {local}: {held} = {from}.as_ref().map(|{present}| {{ \
             let {present}: &[u8] = {present}; {ty}::within::<{bound}>({present}) }});"
        )
    }
}

/// The module of the runtime a Rust machine names the bounded list by, the
/// one crate a seam's unit names it from too.
const RUST_LIST_HOME: &str = crate::forge::composed_lowering::RUST_PORTABLE;

/// The prefix of the name of the function a Rust machine runs the body of a
/// call that waits by, which the machine's table of them answers for its
/// `<invoke>` (docs/adr/0243, D1; `sce_rust_runtime::SeamCallBodies`).
const WAITING_BODY_PREFIX: &str = "waiting_seam_call";

/// The parameter of that function that holds the call's identity, handed to
/// the checked caller first.
const WAITING_IDENTITY: &str = "identity";

/// The local of the body of a call of an operation that pulls that holds the
/// page it lends the checked caller after the call's identity (docs/adr/0243,
/// D2).
const WAITING_PAGE: &str = "sce_page";

/// The local of that body that holds the value of one change of the page.
const WAITING_CHANGE: &str = "sce_change";

/// The clause a call of an operation that pulls breaks when a change of the
/// page it answered has no entry of the observed stream: a value the record
/// codec refuses (docs/adr/0243, D2).
const PAGE_ENTRY_CLAUSE: &str =
    "ensures each change of the page is a record an entry of the observed stream holds";

/// The role a record a change of the page of a pull may be, imported by the
/// seam as `alias`, takes in the name of the type the machine derives of it:
/// `Page<Alias>`, after the machine and the invocation
/// ([`crate::forge::host_invoker_interface::rust_record_type`]).
pub(crate) fn page_record_role(alias: &str) -> String {
    format!(
        "Page{}",
        crate::letter_case::to_pascal_case(alias.to_string())
    )
}

/// What the body of a call of an operation that pulls writes beside the call
/// (docs/adr/0243, D2), for `call`, which the invocation `info` of the machine
/// `machine_name` makes, the seam's unit read as `unit`: `stream`, the observed
/// stream; `page`, the page's type, which the body makes empty and lends;
/// `outcome` and `next`, the fields of the answered record the cursor is read
/// from, with `pulled` and `expired`, the outcomes that move it; `changes`,
/// for each record a change may be, the variant of the page's change that
/// holds it, the record the machine builds of it, its fields as built of
/// `bound`, the local the variant's value is bound to, and the schema, the
/// revision, the description and the valid time its entry is written by; and
/// `seam`, `operation` and `clause`, the breach of a change that has no
/// entry. `None` for a call of an operation that does not pull.
fn rust_pull(
    machine_name: &str,
    info: &UnsupportedInvokeInfo,
    call: &SeamCallInvoke,
    unit: &str,
) -> Option<serde_json::Value> {
    let stream = call.observes.as_ref()?;
    if call.page.is_empty() {
        return None;
    }
    let (change, page) = crate::forge::seam_names::seam_pull_types(&call.seam, &call.operation);
    let field =
        |name: &str| crate::forge::local_spelling::event_schema_field_ident(name, Language::Rust);
    let changes: Vec<serde_json::Value> = call
        .page
        .iter()
        .map(|record| {
            serde_json::json!({
                "variant": format!(
                    "{unit}::{change}::{}",
                    crate::letter_case::to_pascal_case(record.alias.clone())
                ),
                "record": crate::forge::host_invoker_interface::rust_record_type(
                    machine_name,
                    &info.base.field_suffix,
                    &page_record_role(&record.alias),
                ),
                "fields": record
                    .fields
                    .iter()
                    .map(|(name, ty)| {
                        rust_record_field(
                            machine_name,
                            name,
                            ty,
                            format!("{WAITING_CHANGE}.{}", field(name)),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                "schema": record.schema,
                "revision": record.revision,
                "description": record.description,
                "valid_time": record.valid_time,
            })
        })
        .collect();
    Some(serde_json::json!({
        "stream": stream,
        "page": format!("{unit}::{page}"),
        "local": WAITING_PAGE,
        "bound": WAITING_CHANGE,
        "outcome": field(crate::forge::seam::PULLED_OUTCOME),
        "next": field(crate::forge::seam::PULLED_NEXT),
        "cursor": crate::forge::seam::PULL_CURSOR,
        "pulled": crate::forge::seam::PULL_OUTCOME_PULLED,
        "expired": crate::forge::seam::PULL_OUTCOME_EXPIRED,
        "changes": changes,
        "seam": call.seam,
        "operation": call.operation,
        "clause": PAGE_ENTRY_CLAUSE,
    }))
}

/// What the Rust start site of each call of a seam `model` makes writes
/// (items 4 to 6), by the invocation's id: `written`, the operation as
/// `sce:operation` names it; `accessor` and `method`, the accessor of
/// `<Machine>Seams` and the method of `<Seam>Calls` the call goes through;
/// `requested`, the names of the parameters the request carries, which the
/// start site holds to the derived request record; `bindings`, a statement
/// for each parameter that is a byte string or a text, which reads it back
/// from the request into the seam's own type of it, and for each parameter
/// the site hands the operation in its own type ([`handed`]), which holds the
/// typed value the machine computes for it ([`lowered_param`]);
/// `args`, each parameter in the operation's order: one the request carries
/// read back from it, a value of an enumeration crossed into the seam's type
/// and a byte string or a text lent from its binding, and one handed over
/// passed from its binding; `result_type`, the completion record, whose
/// `wire` the result is delivered as, and `result_fields`, its fields as the
/// record is built of `result`, the answer the start site binds: `result`
/// itself for an operation that answers a value, and each field of the record
/// it answers for one that answers a record (the amendment of 2026-12-07),
/// each crossed back into the machine's type, a byte string or a text copied
/// into the record's own, and a text that may be absent copied where it is
/// present; and `breach`, the breach a fault named `fault` raises
/// ([`rust_breach`]).
pub fn rust_call_sites(
    model: &SCXMLModel,
    machine_name: &str,
) -> BTreeMap<String, serde_json::Value> {
    let scope = crate::forge::type_ctx::StaticScope::of(model);
    let held_enums = model.held_enums();
    let proven = crate::forge::narrowing::Facts::none();
    crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| {
            let call = info.seam_call.as_deref()?;
            let imported = model.imported_seams.get(&call.alias)?;
            let mut requested = Vec::new();
            let mut bindings = Vec::new();
            let mut args = Vec::with_capacity(call.params.len());
            // A call that waits reads its arguments from the request it was
            // started with where its body runs, which lends the request
            // (docs/adr/0243, D1); it hands no argument over in its own type.
            let mut body_bindings = Vec::new();
            let mut body_args = Vec::with_capacity(call.params.len());
            for (name, ty) in &call.params {
                let local = format!("seam_arg_{}", crate::letter_case::to_snake_case(name.clone()));
                if handed(ty) {
                    let lowered = scope
                        .as_ref()
                        .and_then(|scope| {
                            lowered_param(
                                scope,
                                info,
                                name,
                                ty,
                                Language::Rust,
                                &proven,
                                &held_enums,
                            )
                        })
                        .expect(
                            "validated: an argument a call hands over is held to its \
                             parameter's type",
                        );
                    // A list of a count and a byte string that may be absent
                    // are copied into the seam's own type of each and lent;
                    // any other value that may be absent is held as the
                    // value it is.
                    if let Some(list) = RustList::of(&imported.seam, ty) {
                        bindings.push(list.held(&local, &lowered.text));
                        args.push(format!("&{local}"));
                    } else if let Some(absent) = RustAbsentBytes::of(&imported.seam, ty) {
                        bindings.push(absent.held(&local, &lowered.text));
                        args.push(format!("&{local}"));
                    } else {
                        bindings.push(format!("let {local} = {};", lowered.text));
                        args.push(local);
                    }
                    continue;
                }
                requested.push(name.clone());
                // The argument read from `request`, the request as the site
                // writes it lent: the binding that holds it, if any, and the
                // argument passed.
                let read_from = |request: &str| -> (Option<String>, String) {
                    if let Some(held) = rust_sequence_type(&imported.seam, ty) {
                        let read = match ty {
                            ValueType::Text { .. } | ValueType::Regexp { .. } => {
                                "request_text_field"
                            }
                            _ => "request_bytes_field",
                        };
                        return (
                            Some(format!(
                                "let {local}: {held} = ::sce_rust_runtime::{read}({request}, {name:?});"
                            )),
                            format!("&{local}"),
                        );
                    }
                    let read = format!("::sce_rust_runtime::request_field({request}, {name:?})");
                    let arg = match rust_enum_crossing(machine_name, ty) {
                        Some((into_seam, _)) => format!("{into_seam}({read})"),
                        None => read,
                    };
                    (None, arg)
                };
                let (binding, arg) = read_from("&request");
                bindings.extend(binding);
                args.push(arg);
                let (binding, arg) = read_from("request");
                body_bindings.extend(binding);
                body_args.push(arg);
            }
            // An answered value is `result`; a field of an answered record is
            // `result.<field>`, as the record's unit names it.
            let answered = |name: &str| {
                if call.result_type.is_some() {
                    RESULT_FIELD.to_string()
                } else {
                    format!(
                        "{RESULT_FIELD}.{}",
                        crate::forge::local_spelling::event_schema_field_ident(name, Language::Rust)
                    )
                }
            };
            let result_fields: Vec<String> = call
                .result_fields
                .iter()
                .map(|(name, ty)| rust_record_field(machine_name, name, ty, answered(name)))
                .collect();
            let args = args.join(", ");
            // A call that waits: its precondition clauses, checked where it
            // starts, and its body, which hands the checked caller the call's
            // identity before its arguments (docs/adr/0243, D1).
            let waiting = call.waits.then(|| {
                let unit = rust_unit(&imported.seam);
                let pull = rust_pull(machine_name, info, call, &unit);
                // The body of a pull lends the caller the page after the
                // call's identity (docs/adr/0243, D2).
                let lent = pull.as_ref().map(|_| format!("&mut {WAITING_PAGE}"));
                serde_json::json!({
                    "admit": format!(
                        "{unit}::{}",
                        crate::forge::seam_names::seam_admit_ident(&call.operation)
                    ),
                    "body": format!(
                        "{WAITING_BODY_PREFIX}_{}",
                        crate::letter_case::to_snake_case(info.base.field_suffix.clone())
                    ),
                    "bindings": body_bindings,
                    "args": std::iter::once(WAITING_IDENTITY.to_string())
                        .chain(lent)
                        .chain(body_args.iter().cloned())
                        .collect::<Vec<_>>()
                        .join(", "),
                    "seam": imported.seam.name,
                    "operation": call.operation,
                    "within_us": call.within_us,
                    "made_for": call.made_for,
                    "pull": pull,
                })
            });
            Some((
                info.base.invoke_id.clone(),
                serde_json::json!({
                    "written": format!("{}.{}", call.alias, call.operation),
                    "accessor": accessor(&call.alias),
                    "method": crate::letter_case::to_snake_case(call.operation.clone()),
                    "requested": requested,
                    "bindings": bindings,
                    "args": args,
                    "waiting": waiting,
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

/// The field `name` of type `ty` of a record the machine builds of `value`, a
/// value of the seam's own type for it: crossed back into the machine's type, a
/// byte string or a text copied into the record's own, and a text that may be
/// absent copied where it is present. The machine's record names a field by
/// its id, as written (`crate::forge::host_invoker_interface`).
fn rust_record_field(machine_name: &str, name: &str, ty: &ValueType, value: String) -> String {
    match ty {
        // The record holds a byte string in the storage the
        // machine's records choose, at the same bound, and a
        // text as the engine's event text.
        ValueType::Bytes { .. } => format!("{name}: {value}.into_storage()"),
        // A JSON object of no schema is the value the body of the seam made
        // by the reader of its type, moved into that storage as it is.
        ValueType::JsonObject(_) => format!("{name}: {value}.into_storage()"),
        ValueType::Text { .. } | ValueType::Regexp { .. } => {
            format!("{name}: ::sce_rust_runtime::SceString::from({value}.as_str())")
        }
        // A text that may be absent is the engine's event text
        // where it is present.
        ValueType::Optional { elem }
            if matches!(**elem, ValueType::Text { .. } | ValueType::Regexp { .. }) =>
        {
            format!(
                "{name}: {value}.as_ref().map(|present| \
                 ::sce_rust_runtime::SceString::from(present.as_str()))"
            )
        }
        // A byte string that may be absent is held where it is
        // present in the storage the machine's records choose,
        // as one that is always present is, and so is an object of no schema.
        ValueType::Optional { elem }
            if matches!(**elem, ValueType::Bytes { .. } | ValueType::JsonObject(_)) =>
        {
            format!("{name}: {value}.map(|present| present.into_storage())")
        }
        _ => match rust_enum_crossing(machine_name, ty) {
            Some((_, from_seam)) => format!("{name}: {from_seam}({value})"),
            None if name == value => value,
            None => format!("{name}: {value}"),
        },
    }
}

/// What the Rust call site of an `<sce:action>` that calls an operation of a
/// seam writes (item 8), for an operation of no result.
#[derive(Debug, Clone)]
pub(crate) struct RustSeamAct {
    /// The method the call goes through, on the host:
    /// `self.actions.<accessor>().<method>`, or `self.actions.held()…` for a
    /// machine that holds its host shared
    /// ([`crate::forge::native_action::rust_host_receiver`]).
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
    /// For each parameter, in the order of [`Self::params`], how the list of
    /// a count it takes is made from the list variable the argument names and
    /// lent ([`RustList`]); `None` for a value of any other type.
    pub listed: Vec<Option<RustList>>,
    /// For each parameter, in the order of [`Self::params`], how the byte
    /// string that may be absent it takes is made from the variable the
    /// argument names and lent ([`RustAbsentBytes`]); `None` for a value of
    /// any other type.
    pub absent_bytes: Vec<Option<RustAbsentBytes>>,
    /// The breach a fault named `fault` raises ([`rust_breach`]).
    pub breach: String,
}

/// The Rust call site of every operation an `<sce:action>` of `model` may
/// call ([`acts`]), in the machine `machine_name`, by the name the action
/// calls it by (item 8).
fn rust_act_sites(model: &SCXMLModel, machine_name: &str) -> BTreeMap<String, RustSeamAct> {
    let host = crate::forge::native_action::rust_host_receiver(model);
    acts(model)
        .map(|(name, found)| {
            let imported = found.imported;
            let act = RustSeamAct {
                call: format!(
                    "{host}{}().{}",
                    accessor(&imported.alias),
                    crate::letter_case::to_snake_case(found.operation.name.clone())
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
                listed: found
                    .params
                    .iter()
                    .map(|(_, ty)| RustList::of(&imported.seam, ty))
                    .collect(),
                absent_bytes: found
                    .params
                    .iter()
                    .map(|(_, ty)| RustAbsentBytes::of(&imported.seam, ty))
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
    /// A C++ machine's.
    Cpp(CppSeamAct),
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
        Language::Cpp => cpp_act_sites(model, machine_name)
            .into_iter()
            .map(|(name, act)| (name, SeamAct::Cpp(act)))
            .collect(),
        Language::Kotlin | Language::Go | Language::Python | Language::Swift => BTreeMap::new(),
    }
}

/// The value a C11 call site starts the fault of a call at (`sce/seam_call.h`):
/// no breach, every member spelled, as the entries of the seam's header start
/// theirs.
const C11_NO_FAULT: &str = crate::forge::seam_names::SEAM_C_NO_FAULT;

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
                crate::forge::seam_names::seam_c_caller_type(&imported.seam)
            );
            (name, member)
        })
        .collect()
}

/// The lines a C11 machine's header includes for the seams `model` imports:
/// each seam's own header, which declares the checked caller the machine's
/// host table names and the functions the machine calls it through, once each
/// however many aliases import the document.
pub fn c11_includes(model: &SCXMLModel) -> Vec<String> {
    let lines: BTreeSet<String> = model
        .imported_seams
        .values()
        .map(|imported| {
            crate::forge::import_identity::forge_import_identity(
                &imported.seam.name,
                &Language::C11,
                false,
                &crate::compile_options::ForgeCompileOptions::default(),
            )
            .include_stmt
        })
        .collect();
    lines.into_iter().collect()
}

/// The most bytes of the data a breach of a call `model` makes is delivered
/// with, over the seams it imports
/// ([`crate::forge::seam_names::seam_breach_max_len`]): an input of a C11
/// machine's slot of `_event.data`, which holds the data of
/// `error.seam.contract` and `error.seam.timeout` (docs/adr/0086, section 8.6
/// (c)). Zero for a machine that imports no seam.
pub fn c11_breach_max_len(model: &SCXMLModel) -> u64 {
    model
        .imported_seams
        .values()
        .map(|imported| crate::forge::seam_names::seam_breach_max_len(&imported.seam))
        .max()
        .unwrap_or(0)
}

/// How a C11 machine holds a value a call of a seam carries, in the type the
/// seam's header takes it in (docs/adr/0170, the amendment for a C11 machine
/// that calls a seam), written where the machine holds what the call is handed
/// ([`C11_SEAM_CALLS`]), never in a local of the call (docs/adr/0175, D11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum C11Held {
    /// A `bool`, an integer or a value of an enumeration, passed as it is, in
    /// the C type named: for an enumeration the type its document declares,
    /// which the seam's header names and the machine's own type of the
    /// enumeration is an alias of, so a value crosses as the value it is. A
    /// value that may be absent is one too, in the struct
    /// `sce/c/forge/optional.h` gives every such value, which the seam's header
    /// and the machine both name ([`c11_absent_type`]).
    Value(String),
    /// A byte string or a text, held in the seam's own type of it, `ty`,
    /// filled where it stands from the view or the characters the machine
    /// reads ([`C11Fill`]), and passed by its address.
    Lent { ty: String, fill: C11Fill },
    /// A list of a count, held in the seam's own struct of it
    /// ([`crate::forge::seam_names::SeamCList`]), filled element by element
    /// from the list variable the argument names, and passed by its address.
    Listed(crate::forge::seam_names::SeamCList),
    /// A byte string of at most `capacity` bytes that may be absent, held in
    /// the struct `sce/c/forge/optional.h` gives it, `ty`, which the seam's
    /// header names too: whether it is present, and where it is, its bytes
    /// filled where they stand from the view of the variable the argument
    /// names ([`given_by_name`]), as a byte string's are ([`C11Fill::Bytes`]);
    /// passed by its address (docs/adr/0212, the order of work, step 6).
    AbsentLent { ty: String, capacity: u32 },
}

/// How a C11 machine fills the buffer of a byte string or a text a call of a
/// seam lends, where the buffer stands: as the function the seam's header
/// declares for its type fills one ([`crate::forge::seam_names::seam_c_sequence`]),
/// with no value of the buffer's bound made in a frame and copied
/// (docs/adr/0175, D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum C11Fill {
    /// A text of at most this many bytes, from its characters.
    Text(u32),
    /// A byte string of at most this many bytes, from the view of it.
    Bytes(u32),
}

impl C11Fill {
    /// The statements that fill the buffer at `dest` from `from`.
    fn statement(self, dest: &str, from: &str) -> String {
        match self {
            Self::Text(capacity) => {
                crate::forge::static_lowering::c11_fill_text(dest, capacity, from)
            }
            Self::Bytes(capacity) => {
                crate::forge::static_lowering::c11_fill_bytes(dest, capacity, from)
            }
        }
    }
}

impl C11Held {
    /// How a value of `ty`, a type a call of the seam `imported` carries
    /// ([`carried`]), is held; `None` for a type a call does not carry.
    fn of(imported: &ImportedSeam, ty: &ValueType) -> Option<Self> {
        if let Some((held, _)) = crate::forge::seam_names::seam_c_sequence(&imported.seam, ty) {
            let fill = match ty {
                ValueType::Text { max } | ValueType::Regexp { max } => C11Fill::Text(max.max),
                ValueType::Bytes { max } => C11Fill::Bytes(max.max),
                _ => return None,
            };
            return Some(Self::Lent { ty: held, fill });
        }
        match ty {
            ValueType::Scalar(SceType::Enum(reference)) => {
                imported.held_enum(&reference.alias).map(|held| {
                    Self::Value(crate::forge::unit_names::enum_qualified_type(
                        &held.model.name,
                        Language::C11,
                    ))
                })
            }
            ValueType::Scalar(scalar) => Some(Self::Value(
                crate::forge::type_spelling::c_type(scalar).to_string(),
            )),
            ValueType::Optional { elem } => match &**elem {
                ValueType::Bytes { max } => crate::forge::static_lowering::c11_optional_type(
                    &crate::forge::static_lowering::c_bytes_storage_type(max.max),
                )
                .map(|ty| Self::AbsentLent {
                    ty,
                    capacity: max.max,
                }),
                other => c11_absent_type(other).map(Self::Value),
            },
            ValueType::List { elem, .. } if listed(elem) => {
                crate::forge::seam_names::seam_c_list(&imported.seam, ty).map(Self::Listed)
            }
            _ => None,
        }
    }

    /// The C type the value is held in.
    fn ty(&self) -> &str {
        match self {
            Self::Value(ty) | Self::Lent { ty, .. } | Self::AbsentLent { ty, .. } => ty,
            Self::Listed(list) => &list.ty,
        }
    }

    /// The statement that writes `text`, the argument at `position` as the
    /// static lowering wrote it for a C11 machine (a text as its characters, a
    /// byte string as the view of it), into `at`, the place the machine holds
    /// it in ([`c11_seam_place`]), and the argument as the call passes it.
    fn hold(&self, position: usize, at: &str, text: &str) -> (String, String) {
        match self {
            Self::Value(_) => (format!("{at} = {text};"), at.to_string()),
            Self::Lent { fill, .. } => (fill.statement(at, text), format!("&{at}")),
            // Cleared first, so an absent value holds no byte, as
            // `sce/c/forge/optional.h` says one is; a present one's bytes are
            // read as an expression reads them.
            Self::AbsentLent { capacity, .. } => {
                let view = crate::forge::expr::c_present_read(
                    text,
                    crate::forge::types::InferredType::Optional(
                        crate::forge::types::OptionalElem::Bytes,
                    ),
                );
                let fill = C11Fill::Bytes(*capacity).statement(&format!("({at}).value"), &view);
                (
                    format!(
                        "memset(&({at}), 0, sizeof({at})); ({at}).present = ({text}).present; \
                         if (({at}).present) {{ {fill} }}"
                    ),
                    format!("&{at}"),
                )
            }
            // The list variable holds `len` elements at `data`, a text in the
            // buffer its bound gives it; the count the seam's struct holds is
            // the count copied, which is the variable's, since its type fits
            // the parameter's ([`named_argument`]). Each text is filled where
            // its element stands.
            Self::Listed(list) => {
                let item = format!("sce_item_{position}");
                let element = match list.text {
                    Some(capacity) => crate::forge::static_lowering::c11_fill_text(
                        &format!("({at}).items[{item}]"),
                        capacity,
                        &format!("{text}.data[{item}].data"),
                    ),
                    None => format!("({at}).items[{item}] = {text}.data[{item}];"),
                };
                (
                    format!(
                        "memset(&({at}), 0, sizeof({at})); \
                         for (size_t {item} = 0u; {item} < {text}.len && {item} < {}u; ++{item}) \
                         {{ {element} ({at}).len = {item} + 1u; }}",
                        list.bound
                    ),
                    format!("&{at}"),
                )
            }
        }
    }
}

/// The C11 type a value of `elem` that may be absent is held in, of the
/// elements a call carries one of ([`carried`]): the struct
/// `sce/c/forge/optional.h` declares over the C type of a `bool` or an integer,
/// and over the buffer of a text's bound, named by the number the bound
/// resolved to, as a seam's header and a machine's record both name it.
/// `None` for any other element.
fn c11_absent_type(elem: &ValueType) -> Option<String> {
    let present = match elem {
        ValueType::Scalar(scalar) if plain(scalar) => {
            crate::forge::type_spelling::c_type(scalar).to_string()
        }
        ValueType::Text { max } | ValueType::Regexp { max } => {
            crate::forge::static_lowering::c_string_storage_type(max.max)
        }
        _ => return None,
    };
    crate::forge::static_lowering::c11_optional_type(&present)
}

/// The union of a C11 machine's scratch that holds, for each call of a seam
/// it makes, what the call is handed and, for a start, what it answers
/// (docs/adr/0175, D11): a member of each site, a struct of its arguments
/// `a<position>` and its `result`, since a value of a bound is held in the
/// machine and never in a local of the call. One union, since no two calls of
/// a seam run at once, and apart from the calls of algorithms, which an
/// argument computes while the call's earlier arguments are held. Not the
/// name of a role of the slot (`crate::forge::c11_scratch::ROLES`).
pub(crate) const C11_SEAM_CALLS: &str = "seam_calls";

/// Where a C11 machine holds `part` of the call of a seam whose member of
/// [`C11_SEAM_CALLS`] is `member`, which the machine's code reaches through
/// `sm`.
fn c11_seam_place(member: &str, part: &str) -> String {
    format!("sm->scratch.{C11_SEAM_CALLS}.{member}.{part}")
}

/// The declaration of the member `member` of [`C11_SEAM_CALLS`] for a call
/// whose arguments are held as `held` says, in their order, and whose answer,
/// where it has one, is of the type `result`; `None` for a call that holds
/// neither, which no member is declared for.
fn c11_seam_member(member: &str, held: &[C11Held], result: Option<&str>) -> Option<String> {
    let parts: Vec<String> = held
        .iter()
        .enumerate()
        .map(|(position, kind)| format!("{} a{position};", kind.ty()))
        .chain(result.map(|ty| format!("{ty} result;")))
        .collect();
    (!parts.is_empty()).then(|| format!("struct {{ {} }} {member};", parts.join(" ")))
}

/// Hold `texts`, the arguments of a call in the order of its parameters, each
/// as `held` says ([`C11Held::hold`]), in the member `member` of
/// [`C11_SEAM_CALLS`]: the statements that hold them, and the arguments as
/// the call passes them after the caller, each behind a comma.
fn c11_hold(held: &[C11Held], texts: &[String], member: &str) -> (Vec<String>, String) {
    let mut statements = Vec::with_capacity(held.len());
    let mut passed = String::new();
    for (position, (kind, text)) in held.iter().zip(texts).enumerate() {
        let at = c11_seam_place(member, &format!("a{position}"));
        let (statement, argument) = kind.hold(position, &at, text);
        statements.push(statement);
        passed.push_str(", ");
        passed.push_str(&argument);
    }
    (statements, passed)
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
    /// The member of [`C11_SEAM_CALLS`] the call's arguments are held in,
    /// `act_<call>`: one for each operation, whichever action calls it.
    member: String,
    /// The operation's parameters, each in the type a call carries it in, in
    /// the order the seam declares them, which is the order they are passed in.
    pub params: Vec<(String, ValueType)>,
    /// How each parameter is held, in the order of [`Self::params`].
    held: Vec<C11Held>,
}

impl C11SeamAct {
    /// The statement that makes the call with `arguments`, each parameter's as
    /// the static lowering wrote it, in the order of [`Self::params`]: each is
    /// held where the machine holds the call's arguments, in that order,
    /// before the caller is asked for; a call
    /// that broke the operation's contract raises the breach on the internal
    /// queue, as `error.seam.contract` or `error.seam.timeout`, and ends the
    /// block the action stands in, as an error does: the `return` leaves the
    /// function a C11 machine's block is. `failed` is given when computing an
    /// argument can fail: what the machine runs where one did
    /// ([`crate::forge::static_lowering::argument_failure`]), before it leaves
    /// the block with the call not made, as a host's act is left
    /// (docs/adr/0167, D4).
    pub fn statement(&self, arguments: &[String], failed: Option<&str>) -> String {
        let (statements, passed) = c11_hold(&self.held, arguments, &self.member);
        let held: String = statements
            .iter()
            .map(|statement| format!("{statement} "))
            .collect();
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
            let call = crate::forge::seam_names::seam_c_call(&imported.seam, &found.operation.name);
            let act = C11SeamAct {
                member: format!("act_{call}"),
                call,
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
/// record is written, never cut. A value that may be absent is the one struct
/// on both sides and is taken whole, a text's buffer ended at its bound first,
/// as a text's is; a byte string that may be absent keeps the length the body
/// gave, and the record's writer refuses one past its buffer whole
/// ([`crate::forge::payload_fields::c11_record_wire_of`]).
fn c11_fill(field: &str, ty: &ValueType, answered: &str) -> String {
    match ty {
        ValueType::Optional { elem } if matches!(**elem, ValueType::Text { .. } | ValueType::Regexp { .. }) => format!(
            "{answered}.value.data[sizeof({answered}.value.data) - 1u] = '\\0'; \
             sce_record.{field} = {answered};"
        ),
        ValueType::Text { .. } | ValueType::Regexp { .. } => format!(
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
pub fn c11_call_sites(
    model: &SCXMLModel,
    machine: &str,
    raises_error: bool,
) -> Result<C11CallSites, GenerateError> {
    let mut sites = BTreeMap::new();
    let Some(scope) = crate::forge::type_ctx::StaticScope::of(model) else {
        return Ok(C11CallSites {
            sites,
            joined: 0,
            members: BTreeMap::new(),
        });
    };
    let mut members = BTreeMap::new();
    let held_enums = model.held_enums();
    let proven = crate::forge::narrowing::Facts::none();
    for info in crate::forge::standard_host::host_invokes(model) {
        let Some(call) = info.seam_call.as_deref() else {
            continue;
        };
        // A site is a statement of its own: its arguments read their joins
        // before any other statement runs (docs/adr/0175, D11).
        scope.joins.open_statement();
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
            let lowered =
                lowered_param(&scope, info, name, ty, Language::C11, &proven, &held_enums);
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
        let member = format!(
            "start_{}",
            crate::letter_case::to_snake_case(info.base.field_suffix.clone())
        );
        let (locals, args) = c11_hold(&held, &texts, &member);
        // An answered value is held where the machine holds the call's
        // arguments (docs/adr/0175, D11); a field of an answered record is
        // `<result>.<field>`, as the record's unit names it.
        let result = c11_seam_place(&member, "result");
        let answered_record = found
            .operation
            .result
            .as_ref()
            .and_then(|result| result.record_alias())
            .and_then(|alias| imported.records.get(alias));
        let result_type = match (&call.result_type, answered_record) {
            (Some(ty), _) => C11Held::of(imported, ty).map(|kind| kind.ty().to_string()),
            (None, Some(record)) => Some(crate::forge::payload_names::event_schema_payload_type(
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
        if let Some(declared) = c11_seam_member(&member, &held, Some(result_type.as_str())) {
            members.insert(member, declared);
        }
        let fills: Vec<String> = call
            .result_fields
            .iter()
            .map(|(name, ty)| {
                let answered = if call.result_type.is_some() {
                    result.clone()
                } else {
                    format!(
                        "{result}.{}",
                        crate::forge::local_spelling::event_schema_field_ident(name, Language::C11)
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
                    crate::letter_case::to_snake_case(info.base.field_suffix.clone())
                ),
                "written": format!("{}.{}", call.alias, call.operation),
                "locals": locals,
                "can_fail": can_fail,
                "failed": failed,
                "call": crate::forge::seam_names::seam_c_call(&imported.seam, &call.operation),
                "caller": c11_caller(imported),
                "args": args,
                "no_fault": C11_NO_FAULT,
                "result": result,
                "record_type": record_type,
                "wire": wire,
                "fills": fills,
            }),
        );
    }
    Ok(C11CallSites {
        sites,
        joined: scope.joins.held(),
        members,
    })
}

/// The sites that start the calls of seams a C11 machine makes as invocations
/// ([`c11_call_sites`]), with the buffer for joins their arguments take.
pub struct C11CallSites {
    /// Each site, by its invocation's id.
    pub sites: BTreeMap<String, serde_json::Value>,
    /// The bytes of the buffer the sites' arguments write their joins of
    /// strings into, the most any one site takes (docs/adr/0175, D11): a C11
    /// machine holds it in its one buffer for joins
    /// ([`crate::forge::static_lowering::StaticLowering::joined`]).
    pub joined: usize,
    /// The declaration of each site's member of [`C11_SEAM_CALLS`], by its
    /// name ([`c11_seam_member`]).
    members: BTreeMap<String, String>,
}

/// The member of a C11 machine's scratch that holds what each call of a seam
/// it makes is handed and answers ([`C11_SEAM_CALLS`]): the members of the
/// starts `sites` holds and of every operation an action of `model` may call
/// ([`c11_act_sites`]), one union, as the machine's header declares it in its
/// scratch; `None` for a machine that makes no such call.
pub fn c11_seam_calls_member(model: &SCXMLModel, sites: &C11CallSites) -> Option<String> {
    let mut members = sites.members.clone();
    for act in c11_act_sites(model).into_values() {
        if let Some(declared) = c11_seam_member(&act.member, &act.held, None) {
            members.insert(act.member, declared);
        }
    }
    (!members.is_empty()).then(|| {
        format!(
            "    union {{\n{}\n    }} {C11_SEAM_CALLS};",
            members
                .values()
                .map(|declared| format!("        {declared}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
}

/// The accessor of a C++ machine's host that answers the checked caller of
/// the seam imported as `alias` (docs/adr/0170, the amendment for a C++
/// machine that calls a seam): the alias, as a method of the machine's host
/// interface is spelled.
fn cpp_accessor(alias: &str) -> String {
    crate::letter_case::to_camel_case(alias.to_string())
}

/// The checked caller of the seam `imported`, as a C++ machine asks its host
/// for it at each call ([`cpp_host_members`]). The machine keeps no pointer to
/// the caller past the call.
fn cpp_caller(imported: &ImportedSeam) -> String {
    format!("actions_->{}()", cpp_accessor(&imported.alias))
}

/// The type a C++ machine names the checked caller of the seam `imported` by:
/// the struct the seam's C11 header completes, at the global scope the
/// machine declares it in ([`cpp_entry_decls`]).
fn cpp_caller_type(imported: &ImportedSeam) -> String {
    format!(
        "::{}",
        crate::forge::seam_names::seam_c_caller_tag(&imported.seam)
    )
}

/// The members of a C++ machine's host interface that answer the seams
/// `model` imports (docs/adr/0170, the amendment for a C++ machine that calls
/// a seam): one per import, by its alias ([`cpp_accessor`]), a method that
/// answers a pointer to the seam's checked caller, as a C11 machine's host
/// table holds one member per import ([`c11_host_members`]). The caller is a
/// struct only C11 completes: the C++ host is handed the pointer by the C11
/// source that holds the seam's body, its world and its clock, and hands it
/// on unread, so an invocation and an action of one seam reach one body. Each
/// method's name with its declaration, in the order of the aliases; empty
/// when `model` imports no seam.
pub(crate) fn cpp_host_members(model: &SCXMLModel) -> Vec<(String, String)> {
    model
        .imported_seams
        .values()
        .map(|imported| {
            let name = cpp_accessor(&imported.alias);
            let member = format!(
                "    // The checked caller of the seam `{}`, imported as `{}` (docs/adr/0170): the\n    \
                 // one the C11 source that holds the seam's body made, never null, asked at\n    \
                 // each call the machine makes.\n    \
                 virtual {} *{name}() = 0;\n",
                imported.seam.name,
                imported.alias,
                cpp_caller_type(imported)
            );
            (name, member)
        })
        .collect()
}

/// The methods by which a host that stands in for the host of a C++ machine,
/// which it holds as `host`, answers the seams `model` imports: each hands on
/// what the host it stands for answers ([`cpp_host_members`]). What the host
/// a traced machine calls in place of its own is written with
/// (docs/adr/0156, D17), since a call of a seam is no act of the host and is
/// told by no step.
pub(crate) fn cpp_host_forwards(model: &SCXMLModel, host: &str) -> String {
    model
        .imported_seams
        .values()
        .map(|imported| {
            let name = cpp_accessor(&imported.alias);
            format!(
                "\n    {} *{name}() override {{\n        return {host}.{name}();\n    }}\n",
                cpp_caller_type(imported)
            )
        })
        .collect()
}

/// What a C++ machine declares, before its namespace, of the seams `model`
/// imports (docs/adr/0170, the amendment for a C++ machine that calls a
/// seam): the struct each seam's checked caller is, never completed, and the
/// entry of each operation a statechart may call, in the text the seam's C11
/// header declares it by ([`crate::forge::seam_names::seam_c_entry`]), under C
/// linkage. The machine includes no header of the C11 lane: a seam's header
/// names the C11 forge runtime, whose headers share their names with the C++
/// forge runtime's, and one translation unit holds one of the two. Each
/// seam's document once, however many aliases import it; empty when `model`
/// imports no seam.
pub fn cpp_entry_decls(model: &SCXMLModel) -> String {
    let seams: BTreeMap<&str, &ImportedSeam> = model
        .imported_seams
        .values()
        .map(|imported| (imported.seam.name.as_str(), imported))
        .collect();
    if seams.is_empty() {
        return String::new();
    }
    let mut declared = String::new();
    for imported in seams.values() {
        declared.push_str(&format!(
            "struct {};\n",
            crate::forge::seam_names::seam_c_caller_tag(&imported.seam)
        ));
        for operation in &imported.seam.operations {
            if let Some(entry) = crate::forge::seam_names::seam_c_entry(
                &imported.seam,
                &imported.records,
                &operation.name,
            ) {
                declared.push_str(&entry.prototype);
                declared.push_str(";\n");
            }
        }
    }
    format!(
        "// docs/adr/0170 (the amendment for a C++ machine that calls a seam): the entries\n\
         // of the seams this machine imports, as each seam's C11 header declares them.\n\
         // The one C source of the program that defines a seam's `<SEAM>_SEAM_ENTRIES`\n\
         // before it includes that header defines them, over the seam's checked caller.\n\
         #include <stddef.h>\n#include <stdint.h>\n\n\
         extern \"C\" {{\n{declared}}}\n"
    )
}

/// How a C++ machine hands a value to an entry of a seam's C11 header, and
/// takes one back (docs/adr/0170, the amendment for a C++ machine that calls
/// a seam): by the form the value crosses the entry in
/// ([`crate::forge::seam_names::EntryCrossing`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CppHeld {
    /// A `bool` or an integer, in the type named, which C and C++ spell
    /// alike, as it is.
    Value(&'static str),
    /// A value of an enumeration, which the machine holds in a type of its
    /// own and the entry carries as the number the enumeration's document
    /// declares for it.
    Number(crate::forge::static_lowering::CppEnumNumber),
    /// A text of at most `max` bytes: handed as its characters, ended by a
    /// NUL, and taken back in a buffer of that many and a terminator's.
    Text { max: u32 },
    /// A byte string of at most `max` bytes: handed as its bytes and their
    /// count, and taken back in a buffer of that many with the count the body
    /// gave.
    Bytes { max: u32 },
    /// A `bool` or an integer that may be absent, in the type named: handed
    /// as whether it is present and its value, and taken back so.
    Absent(&'static str),
    /// A text of at most `max` bytes that may be absent, which an entry
    /// answers and never takes: taken back as whether it is present and a
    /// buffer of that many bytes and a terminator's.
    AbsentText { max: u32 },
    /// A byte string of at most `max` bytes that may be absent: handed as
    /// whether it is present, its bytes and their count, and taken back as
    /// whether it is present, a buffer of that many bytes and the count the
    /// body gave (docs/adr/0212, the order of work, step 6).
    AbsentBytes { max: u32 },
    /// A list of a count of integers, each in the type named, which an
    /// entry takes and never answers: handed as its elements and their
    /// count. A list of texts, which an entry takes too, is held by no C++
    /// machine (docs/adr/0086, section 7.3), so no C++ site hands one over.
    Listed(&'static str),
}

impl CppHeld {
    /// How a value of `ty`, a type a call of the seam `imported` carries
    /// ([`carried`]), is held by the machine `machine`; `None` for a type no
    /// entry carries.
    fn of(machine: &str, imported: &ImportedSeam, ty: &ValueType) -> Option<Self> {
        use crate::forge::seam_names::EntryCrossing;
        Some(match (EntryCrossing::of(ty)?, ty) {
            (EntryCrossing::Plain(spelled), _) => Self::Value(spelled),
            (EntryCrossing::Number, ValueType::Scalar(SceType::Enum(reference))) => {
                let held = imported.held_enum(&reference.alias)?;
                Self::Number(crate::forge::static_lowering::cpp_enum_number(
                    machine,
                    &reference.alias,
                    &held.model,
                ))
            }
            (EntryCrossing::Text, ValueType::Text { max } | ValueType::Regexp { max }) => {
                Self::Text { max: max.max }
            }
            (EntryCrossing::Bytes, ValueType::Bytes { max }) => Self::Bytes { max: max.max },
            (EntryCrossing::Absent(spelled), _) => Self::Absent(spelled),
            (EntryCrossing::Listed(spelled), _) => Self::Listed(spelled),
            // A C++ machine holds no list of texts: the lowering refuses the
            // variable by name (`ComposedLowering::text_lists`), so no call of
            // a C++ machine names one.
            (EntryCrossing::ListedTexts, _) => return None,
            (EntryCrossing::AbsentText, ValueType::Optional { elem }) => match &**elem {
                ValueType::Text { max } | ValueType::Regexp { max } => {
                    Self::AbsentText { max: max.max }
                }
                _ => return None,
            },
            (EntryCrossing::AbsentBytes, ValueType::Optional { elem }) => match &**elem {
                ValueType::Bytes { max } => Self::AbsentBytes { max: max.max },
                _ => return None,
            },
            (
                EntryCrossing::Number
                | EntryCrossing::Text
                | EntryCrossing::Bytes
                | EntryCrossing::AbsentText
                | EntryCrossing::AbsentBytes,
                _,
            ) => return None,
        })
    }

    /// The statement that holds `text`, the argument at `position` as the
    /// static lowering wrote it for a C++ machine, in a local of its own, and
    /// the argument as the entry takes it, each parameter behind a comma. A
    /// text is copied, since the entry takes one ended by a NUL, which the
    /// machine holds none of. A byte string and a list are bound where they
    /// stand, whichever of the machine's types the argument is read from, and
    /// one made where it is written lives as long as the local that names it, so
    /// the bytes and the elements handed over outlive the call.
    fn hold(&self, position: usize, text: &str) -> (String, String) {
        let local = format!("sce_arg_{position}");
        match self {
            Self::Value(spelled) => (
                format!("const {spelled} {local} = {text};"),
                format!(", {local}"),
            ),
            Self::Number(number) => (
                format!("const {} {local} = {text};", number.ty),
                format!(", static_cast<uint64_t>({}({local}))", number.to_number),
            ),
            Self::Text { .. } => (
                format!("const auto {local} = std::string({text});"),
                format!(", {local}.c_str()"),
            ),
            Self::Bytes { .. } => (
                format!("const auto &{local} = {text};"),
                format!(", {local}.data(), {local}.size()"),
            ),
            // The value handed over of one that is absent is zero, which the
            // entry does not read.
            Self::Absent(spelled) => (
                format!("const std::optional<{spelled}> {local} = {text};"),
                format!(", {local}.has_value(), {local}.value_or({spelled}{{}})"),
            ),
            Self::AbsentText { .. } => {
                unreachable!("a call carries no text that may be absent as a parameter (carried)")
            }
            // The bytes of one that is absent are none, at no address.
            Self::AbsentBytes { .. } => (
                format!("const auto {local} = SCE::Forge::optionalBytes({text});"),
                format!(
                    ", {local}.has_value(), {local}.has_value() ? {local}->data() : nullptr, \
                     {local}.has_value() ? {local}->size() : size_t{{0}}"
                ),
            ),
            Self::Listed(_) => (
                format!("const auto &{local} = {text};"),
                format!(", {local}.data(), {local}.size()"),
            ),
        }
    }

    /// How the machine takes back the field `field` of the completion of a
    /// call, which `written` names in a refusal: the place the entry answers
    /// it in, the entry's arguments that name the place, the check that what
    /// was answered is a value the machine's type holds, and the statement
    /// that fills the field of the completion record, `sce_record`.
    fn take(&self, field: &str, written: &str) -> CppTaken {
        let out = format!("sce_out_{field}");
        let filled = format!("sce_record.{field}");
        match self {
            Self::Value(spelled) => CppTaken {
                place: format!("{spelled} {out}{{}};"),
                passed: format!(", &{out}"),
                check: None,
                fill: format!("{filled} = {out};"),
            },
            Self::Number(number) => {
                let variant = format!("sce_variant_{field}");
                let narrowed = format!("static_cast<{}>({out})", number.carrier);
                // A number the carrier does not hold is no variant's, though
                // the number it narrows to may be one.
                let outside = if number.wide {
                    String::new()
                } else {
                    format!(" || static_cast<uint64_t>({narrowed}) != {out}")
                };
                CppTaken {
                    place: format!("uint64_t {out} = 0;"),
                    passed: format!(", &{out}"),
                    check: Some(CppAnswerCheck {
                        hold: format!("const auto {variant} = {}({narrowed});", number.from_number),
                        unheld: format!("!{variant}{outside}"),
                        why: format!(
                            "{written} answered a number no variant of the enumeration of \
                             '{field}' declares"
                        ),
                    }),
                    fill: format!("{filled} = *{variant};"),
                }
            }
            Self::Text { max } => CppTaken {
                place: format!("char {out}[{}] = {{}};", u64::from(*max) + 1),
                passed: format!(", {out}, sizeof({out})"),
                check: None,
                fill: format!("{filled} = {out};"),
            },
            Self::Bytes { max } => {
                let len = format!("sce_outlen_{field}");
                CppTaken {
                    // An array of no element is no C++ array.
                    place: format!("uint8_t {out}[{}] = {{}}; size_t {len} = 0;", (*max).max(1)),
                    passed: format!(", {out}, {max}, &{len}"),
                    check: Some(CppAnswerCheck {
                        hold: String::new(),
                        unheld: format!("{len} > {max}"),
                        why: format!(
                            "{written} answered more bytes than the {max} the type of \
                             '{field}' holds"
                        ),
                    }),
                    fill: format!("{filled}.assign({out}, {out} + {len});"),
                }
            }
            // The record's field starts absent, and is filled where the entry
            // answered a value that is present.
            Self::Absent(spelled) => {
                let has = format!("sce_outhas_{field}");
                CppTaken {
                    place: format!("bool {has} = false; {spelled} {out}{{}};"),
                    passed: format!(", &{has}, &{out}"),
                    check: None,
                    fill: format!("if ({has}) {{ {filled} = {out}; }}"),
                }
            }
            Self::AbsentText { max } => {
                let has = format!("sce_outhas_{field}");
                CppTaken {
                    place: format!(
                        "bool {has} = false; char {out}[{}] = {{}};",
                        u64::from(*max) + 1
                    ),
                    passed: format!(", &{has}, {out}, sizeof({out})"),
                    check: None,
                    fill: format!("if ({has}) {{ {filled} = std::string({out}); }}"),
                }
            }
            // The record's field starts absent, and is filled where the entry
            // answered a value that is present, of no more bytes than its type
            // holds, as a byte string is.
            Self::AbsentBytes { max } => {
                let has = format!("sce_outhas_{field}");
                let len = format!("sce_outlen_{field}");
                CppTaken {
                    // An array of no element is no C++ array.
                    place: format!(
                        "bool {has} = false; uint8_t {out}[{}] = {{}}; size_t {len} = 0;",
                        (*max).max(1)
                    ),
                    passed: format!(", &{has}, {out}, {max}, &{len}"),
                    check: Some(CppAnswerCheck {
                        hold: String::new(),
                        unheld: format!("{has} && {len} > {max}"),
                        why: format!(
                            "{written} answered more bytes than the {max} the type of \
                             '{field}' holds"
                        ),
                    }),
                    fill: format!("if ({has}) {{ {filled}.emplace({out}, {out} + {len}); }}"),
                }
            }
            Self::Listed(_) => {
                unreachable!("a call carries no list of a count back from an operation (carried)")
            }
        }
    }
}

/// How a C++ start site takes back one field of the completion of a call
/// ([`CppHeld::take`]).
struct CppTaken {
    /// The declaration of the place the entry answers the field in.
    place: String,
    /// The entry's arguments that name the place, each behind a comma.
    passed: String,
    /// The check that the answer is a value the machine's type holds; `None`
    /// for a type that holds every answer its place does.
    check: Option<CppAnswerCheck>,
    /// The statement that fills the field of the completion record.
    fill: String,
}

/// The check a C++ start site makes of one field an entry answered, before
/// it builds the completion record: a body written in C may answer a number
/// no variant declares, or a byte string longer than its type holds, and the
/// machine holds neither, so the completion is refused whole and nothing of
/// it is cut.
struct CppAnswerCheck {
    /// The statement the check reads its subject from, empty for a check
    /// that reads a place of the site.
    hold: String,
    /// The condition under which the answer is no value of the type.
    unheld: String,
    /// What the refusal says.
    why: String,
}

/// Hold `texts`, the arguments of a call in the order of its parameters, each
/// as `held` says ([`CppHeld::hold`]): the statements that hold them, and the
/// arguments as the entry takes them after the caller, each behind a comma.
fn cpp_hold(held: &[CppHeld], texts: &[String]) -> (Vec<String>, String) {
    let mut locals = Vec::with_capacity(held.len());
    let mut passed = String::new();
    for (position, (kind, text)) in held.iter().zip(texts).enumerate() {
        let (local, argument) = kind.hold(position, text);
        locals.push(local);
        passed.push_str(&argument);
    }
    (locals, passed)
}

/// The places a C++ call site hands an entry for the breach of the call: the
/// clause it broke and the two times of a late return, as the entry declares
/// them last.
const CPP_BREACH_PLACES: &str =
    "const char *sce_clause = nullptr; uint64_t sce_within_us = 0; uint64_t sce_took_us = 0;";

/// The arguments that name [`CPP_BREACH_PLACES`], each behind a comma.
const CPP_BREACH_PASSED: &str = ", &sce_clause, &sce_within_us, &sce_took_us";

/// The breach of the call a C++ site made of `operation` of the seam whose
/// document is named `seam`, read from what its entry answered as `sce_kind`
/// and through [`CPP_BREACH_PLACES`] (`SCE::SeamBreach::answered`,
/// `core/HostProcessor.h`): an optional that holds one when the call broke
/// the operation's contract.
fn cpp_breach(seam: &str, operation: &str) -> String {
    format!(
        "::SCE::SeamBreach::answered(sce_kind, \"{}\", \"{}\", sce_clause, sce_within_us, \
         sce_took_us)",
        crate::literal_escape::escape_cpp(seam.to_string()),
        crate::literal_escape::escape_cpp(operation.to_string())
    )
}

/// What the C++ call site of an `<sce:action>` that calls an operation of a
/// seam writes (item 8; the amendment for a C++ machine that calls a seam),
/// for an operation of no result.
#[derive(Debug, Clone)]
pub(crate) struct CppSeamAct {
    /// The entry the call goes through, `<seam>_enter_<operation>`.
    entry: String,
    /// The checked caller the machine's host answers ([`cpp_caller`]).
    caller: String,
    /// The breach of the call, as the site reads it ([`cpp_breach`]).
    breach: String,
    /// The operation's parameters, each in the type a call carries it in, in
    /// the order the seam declares them, which is the order they are passed in.
    pub params: Vec<(String, ValueType)>,
    /// How each parameter is held, in the order of [`Self::params`].
    held: Vec<CppHeld>,
}

impl CppSeamAct {
    /// The expression that makes the call with `arguments`, each parameter's
    /// as the static lowering wrote it, in the order of [`Self::params`], and
    /// is `true` when the call was not made or broke the operation's
    /// contract: a lambda called where it stands, so two calls of one block
    /// declare no local twice. Each argument is held in a local, in that
    /// order, before the caller is asked for; a call that broke the contract
    /// raises the breach on the internal queue, as `error.seam.contract` or
    /// `error.seam.timeout`, and the dispatcher ends the block the action
    /// stands in, as it does for an error. `failed` is given when computing
    /// an argument can fail: what the machine runs where one did
    /// ([`crate::forge::static_lowering::argument_failure`]), with the call not
    /// made, as a host's act is left (docs/adr/0167, D4).
    pub(crate) fn expression(&self, arguments: &[String], failed: Option<&str>) -> String {
        let (locals, passed) = cpp_hold(&self.held, arguments);
        let held: String = locals.iter().map(|local| format!("{local} ")).collect();
        let (failure, received) = match failed {
            Some(failed) => (
                "SCE::Forge::AlgorithmFailure sce_failure_; ",
                format!("if (sce_failure_.failed()) {{ {failed} return true; }} "),
            ),
            None => ("", String::new()),
        };
        format!(
            "([&]() -> bool {{ {failure}{held}{received}{CPP_BREACH_PLACES} \
             const int sce_kind = ::{}({}{passed}{CPP_BREACH_PASSED}); \
             if (const auto sce_breach = {}) {{ engine.raiseSeamBreach(*sce_breach); return true; }} \
             return false; }})()",
            self.entry, self.caller, self.breach
        )
    }
}

/// The C++ call site of every operation an `<sce:action>` of `model` may call
/// ([`acts`]), in the machine `machine_name`, by the name the action calls it
/// by.
fn cpp_act_sites(model: &SCXMLModel, machine_name: &str) -> BTreeMap<String, CppSeamAct> {
    acts(model)
        .filter_map(|(name, found)| {
            let imported = found.imported;
            let held = found
                .params
                .iter()
                .map(|(_, ty)| CppHeld::of(machine_name, imported, ty))
                .collect::<Option<Vec<_>>>()?;
            let entry = crate::forge::seam_names::seam_c_entry(
                &imported.seam,
                &imported.records,
                &found.operation.name,
            )?;
            let act = CppSeamAct {
                entry: entry.function,
                caller: cpp_caller(imported),
                breach: cpp_breach(&imported.seam.name, &found.operation.name),
                params: found.params,
                held,
            };
            Some((name, act))
        })
        .collect()
}

/// What the C++ start site of each call of a seam `model` makes writes
/// (docs/adr/0170, the amendment for a C++ machine that calls a seam), by the
/// invocation's id, for the template that writes the site where the
/// invocation starts (`invoke_methods.jinja2`): `written`, the operation as
/// `sce:operation` names it; `locals`, a statement for each parameter, in the
/// operation's order, that holds its argument ([`CppHeld::hold`]), and
/// `can_fail`, whether computing one can fail, with `failed`, what the machine
/// runs where one did ([`crate::forge::static_lowering::argument_failure`]);
/// `places`, the declaration of the place each field of the completion is
/// answered in, with those of the breach last; `entry`, the entry the call
/// goes through, `caller`, the checked caller the host answers, and `args`,
/// the arguments after it; `breach`, the breach of the call as the site reads
/// it ([`cpp_breach`]); `checks`, for each field whose place holds an answer
/// its type does not, `hold`, a statement the check reads from, `unheld`, the
/// condition, and `refused`, what the machine runs where it holds
/// ([`crate::forge::static_lowering::answer_refusal`]); `record_type`, the
/// completion record
/// ([`crate::forge::host_invoker_interface::cpp_seam_result_type`]); and
/// `fills`, the statements that fill the record from the answer.
///
/// Each argument is the typed value the machine holds, lowered by the rule an
/// action's argument is ([`crate::forge::static_lowering::lower_static_argument_as`]),
/// never the text a host-run request carries it as. `machine` is the machine's
/// name as its types are named from it.
///
/// Refused, as `generate/unsupported-feature`, when an argument has no C++
/// lowering as its parameter's type, which names the `<param>`, and when the
/// operation has no entry or answers a type no entry carries.
pub fn cpp_call_sites(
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
        let written = format!("{}.{}", call.alias, call.operation);
        let refused = |what: String| {
            GenerateError::unsupported_at(
                format!("{construct}: {what}"),
                info.base.source_location.clone(),
            )
        };
        let found = called(&model.imported_seams, &call.alias, &call.operation)
            .map_err(|why| refused(why.detail))?;
        let imported = found.imported;
        let Some(entry) = crate::forge::seam_names::seam_c_entry(
            &imported.seam,
            &imported.records,
            &call.operation,
        ) else {
            return Err(refused(format!(
                "{written} has no entry in the C11 header of the seam '{}', which a C++ machine \
                 calls an operation through",
                imported.seam.name
            )));
        };
        let mut held = Vec::with_capacity(call.params.len());
        let mut texts = Vec::with_capacity(call.params.len());
        let mut can_fail = false;
        for (name, ty) in &call.params {
            let lowered =
                lowered_param(&scope, info, name, ty, Language::Cpp, &proven, &held_enums);
            let (Some(lowered), Some(kind)) = (lowered, CppHeld::of(machine, imported, ty)) else {
                return Err(refused(format!(
                    "<param name=\"{name}\"> has no C++ lowering as the `{ty}` the parameter \
                     '{name}' of {written} takes"
                )));
            };
            can_fail |= lowered.can_fail;
            held.push(kind);
            texts.push(lowered.text);
        }
        let (locals, mut args) = cpp_hold(&held, &texts);
        let mut places = Vec::with_capacity(call.result_fields.len() + 1);
        let mut checks = Vec::new();
        let mut fills = Vec::with_capacity(call.result_fields.len());
        for (field, ty) in &call.result_fields {
            let Some(kind) = CppHeld::of(machine, imported, ty) else {
                return Err(refused(format!(
                    "the `{ty}` {written} answers as '{field}' crosses no entry of the seam's \
                     C11 header"
                )));
            };
            let taken = kind.take(field, &written);
            places.push(taken.place);
            args.push_str(&taken.passed);
            if let Some(check) = taken.check {
                let refusal = crate::forge::static_lowering::answer_refusal(
                    Language::Cpp,
                    machine,
                    raises_error,
                    &construct,
                    &check.why,
                )
                .unwrap_or_default();
                checks.push(serde_json::json!({
                    "hold": check.hold,
                    "unheld": check.unheld,
                    "refused": refusal,
                }));
            }
            fills.push(taken.fill);
        }
        places.push(CPP_BREACH_PLACES.to_string());
        args.push_str(CPP_BREACH_PASSED);
        let failed = crate::forge::static_lowering::argument_failure(
            Language::Cpp,
            machine,
            raises_error && can_fail,
            &construct,
        )
        .unwrap_or_default();
        sites.insert(
            id.clone(),
            serde_json::json!({
                "written": written,
                "locals": locals,
                "can_fail": can_fail,
                "failed": failed,
                "places": places,
                "entry": entry.function,
                "caller": cpp_caller(imported),
                "args": args,
                "breach": cpp_breach(&imported.seam.name, &call.operation),
                "checks": checks,
                "record_type": crate::forge::host_invoker_interface::cpp_seam_result_type(
                    &info.base.field_suffix,
                ),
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
    // A call of an operation that waits is Rust's alone (docs/adr/0243, D10):
    // C11 and C++ call a seam on the machine's thread and keep no running call
    // in a saved state, so each refuses one by name.
    if matches!(lane, HostLane::Generated(Language::C11 | Language::Cpp)) {
        if let Some((info, call)) = crate::forge::standard_host::host_invokes(model)
            .filter_map(|info| Some((info, info.seam_call.as_deref()?)))
            .find(|(_, call)| call.waits)
        {
            return Err(GenerateError::unsupported_at(
                format!(
                    "<invoke type=\"{SEAM_INVOKE_TYPE}\" id=\"{}\" sce:operation=\"{}.{}\">: \
                     the operation waits (waits=\"true\"), and the {} lane does not call an \
                     operation that waits; a statechart that does is generated for Rust \
                     (docs/adr/0243, D10)",
                    info.base.invoke_id,
                    call.alias,
                    call.operation,
                    lane.wire_name()
                ),
                info.base.source_location.clone(),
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
        HostLane::Generated(Language::Rust | Language::C11 | Language::Cpp) => "",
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
        let answered = carried(
            &tx_result(),
            &seam_importing(Some("tx"), None, true),
            Carriage::Taken,
        );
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
            Carriage::Taken,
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
        let why = carried(
            &tx_result(),
            &seam_importing(None, None, true),
            Carriage::Answered,
        )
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
        let why = carried(
            &tx_result(),
            &seam_importing(Some("tx"), None, false),
            Carriage::Taken,
        )
        .expect_err("an open enumeration was carried");
        assert!(why.contains("is open"), "{why}");
    }

    /// A truth value, a fixed-width integer, a byte string and a text are
    /// carried as they are, a sequence at its own bound, either way, and a
    /// fixed array is not. Red if a type joins or leaves the set item 3 and the
    /// amendment for a call that carries a byte string and a text name.
    #[test]
    fn a_truth_value_an_integer_a_byte_string_and_a_text_are_carried_and_an_array_is_not() {
        let seam = seam_importing(None, None, true);
        for carriage in [Carriage::Taken, Carriage::Answered] {
            for scalar in [SceType::Bool, SceType::Uint16, SceType::Int64] {
                let ty = ValueType::Scalar(scalar);
                assert_eq!(
                    carried(&SeamType::Value(ty.clone()), &seam, carriage),
                    Ok(ty)
                );
            }
            for sequence in [
                ValueType::Bytes { max: Bound::of(8) },
                ValueType::Text { max: Bound::of(16) },
            ] {
                assert_eq!(
                    carried(&SeamType::Value(sequence.clone()), &seam, carriage),
                    Ok(sequence)
                );
            }
            let array = SeamType::Value(ValueType::List {
                elem: Box::new(ValueType::Scalar(SceType::Uint8)),
                max: Bound::of(2).at_least(2),
            });
            assert_eq!(carried(&array, &seam, carriage), Err(CARRIED.to_string()));
        }
    }

    /// The type of a value of `elem` that may be absent.
    fn absent(elem: ValueType) -> ValueType {
        ValueType::Optional {
            elem: Box::new(elem),
        }
    }

    /// Of the values that may be absent a call carries a `bool`, an integer
    /// and a byte string either way, each handed over in its own type and a
    /// field of no request, the byte string by the name of the variable that
    /// holds it, and a text where an operation answers one; a text given as a
    /// parameter and a value of an enumeration are refused in words of their
    /// own. Red if `carried` admits one a lane holds no value of, or refuses
    /// the byte string (the `ValueType::Bytes` arm of its value that may be
    /// absent), takes the direction for nothing, `handed` leaves one in the
    /// request, or `given_by_name` reads a value an expression makes by name.
    #[test]
    fn a_value_that_may_be_absent_is_carried_where_every_lane_holds_one() {
        let seam = seam_importing(Some("tx"), None, true);
        for scalar in [SceType::Bool, SceType::Uint32, SceType::Int64] {
            let ty = absent(ValueType::Scalar(scalar));
            for carriage in [Carriage::Taken, Carriage::Answered] {
                assert_eq!(
                    carried(&SeamType::Value(ty.clone()), &seam, carriage),
                    Ok(ty.clone())
                );
            }
            assert!(handed(&ty), "{ty}");
        }
        let text = absent(ValueType::Text { max: Bound::of(16) });
        assert_eq!(
            carried(&SeamType::Value(text.clone()), &seam, Carriage::Answered),
            Ok(text.clone())
        );
        assert_eq!(
            carried(&SeamType::Value(text), &seam, Carriage::Taken),
            Err(ABSENT.to_string())
        );
        let tag = absent(ValueType::Bytes { max: Bound::of(8) });
        for carriage in [Carriage::Taken, Carriage::Answered] {
            assert_eq!(
                carried(&SeamType::Value(tag.clone()), &seam, carriage),
                Ok(tag.clone())
            );
        }
        assert!(handed(&tag) && given_by_name(&tag), "{tag}");
        let variant = ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "tx_result".to_string(),
        }));
        for carriage in [Carriage::Taken, Carriage::Answered] {
            assert_eq!(
                carried(&SeamType::Value(absent(variant.clone())), &seam, carriage),
                Err(ABSENT.to_string())
            );
        }
        // An expression makes every other value a call hands over.
        for made in [
            absent(ValueType::Scalar(SceType::Uint32)),
            absent(ValueType::Text { max: Bound::of(16) }),
            ValueType::Bytes { max: Bound::of(8) },
        ] {
            assert!(!given_by_name(&made), "{made}");
        }
        // A value every call carries present is a field of the request.
        assert!(!handed(&ValueType::Scalar(SceType::Uint32)));
        assert!(!handed(&ValueType::Text { max: Bound::of(16) }));
    }

    /// A C11 machine and a C++ machine each hold every value that may be
    /// absent a call carries: C11 in the struct `sce/c/forge/optional.h` names
    /// for its element, the one type the seam's header and the machine's
    /// record share, and C++ in the pair an entry carries it as. One a call
    /// does not carry is held in none. Red if a lane loses a form `carried`
    /// admits, which would leave a call the judge passed with no site.
    #[test]
    fn each_lane_holds_a_value_that_may_be_absent_a_call_carries() {
        let seam = seam_importing(None, None, true);
        let count = absent(ValueType::Scalar(SceType::Uint32));
        let label = absent(ValueType::Text { max: Bound::of(16) });
        assert_eq!(
            C11Held::of(&seam, &count),
            Some(C11Held::Value("sce_optional_uint32_t".to_string()))
        );
        assert_eq!(
            C11Held::of(&seam, &label),
            Some(C11Held::Value("sce_optional_string_16_t".to_string()))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &count),
            Some(CppHeld::Absent("uint32_t"))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &label),
            Some(CppHeld::AbsentText { max: 16 })
        );
        let tag = absent(ValueType::Bytes { max: Bound::of(8) });
        assert_eq!(
            C11Held::of(&seam, &tag),
            Some(C11Held::AbsentLent {
                ty: "sce_optional_bytes_8_t".to_string(),
                capacity: 8
            })
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &tag),
            Some(CppHeld::AbsentBytes { max: 8 })
        );
        let variant = absent(ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "tx_result".to_string(),
        })));
        assert_eq!(C11Held::of(&seam, &variant), None);
        assert_eq!(CppHeld::of("Shop", &seam, &variant), None);
    }

    /// A byte string that may be absent crosses every lane as whether it is
    /// present and its bytes: a C11 machine clears the struct the seam takes,
    /// copies the flag and fills the bytes where it is present, and passes its
    /// address; a C++ machine hands an entry the flag, the bytes and their
    /// count, none where it is absent, and takes back the flag, the bytes and
    /// the count, refusing a count past the bound; a Rust machine makes the
    /// `Option` of the seam's type from the bytes the variable holds. Red if
    /// `C11Held::hold` passes the struct by value or fills an absent one,
    /// `CppHeld::hold` reads the bytes of an absent value, `CppHeld::take`
    /// fills a field the entry answered absent or takes a count past the
    /// bound, or `RustAbsentBytes::held` lends the machine's own type.
    #[test]
    fn a_byte_string_that_may_be_absent_crosses_every_lane_as_a_flag_and_its_bytes() {
        let at = "sm->scratch.seam_calls.start_seal.a0";
        let held = C11Held::AbsentLent {
            ty: "sce_optional_bytes_8_t".to_string(),
            capacity: 8,
        };
        let (statement, passed) = held.hold(0, at, "sm->policy.v_seal");
        assert_eq!(passed, format!("&{at}"));
        assert!(
            statement.starts_with(&format!(
                "memset(&({at}), 0, sizeof({at})); ({at}).present = (sm->policy.v_seal).present; \
                 if (({at}).present) {{ "
            )),
            "{statement}"
        );
        let filled = format!("(({at}).value).len = sce_held_;");
        for needle in [
            "sm->policy.v_seal.value.data, sm->policy.v_seal.value.len",
            filled.as_str(),
            "sce_bytes_.len < 8u ? sce_bytes_.len : 8u",
        ] {
            assert!(statement.contains(needle), "{needle} in {statement}");
        }

        assert_eq!(
            CppHeld::AbsentBytes { max: 8 }.hold(1, "policy_.seal"),
            (
                "const auto sce_arg_1 = SCE::Forge::optionalBytes(policy_.seal);".to_string(),
                ", sce_arg_1.has_value(), sce_arg_1.has_value() ? sce_arg_1->data() : nullptr, \
                 sce_arg_1.has_value() ? sce_arg_1->size() : size_t{0}"
                    .to_string()
            )
        );
        let tag = CppHeld::AbsentBytes { max: 4 }.take("tag", "meter.tagged");
        assert_eq!(
            tag.place,
            "bool sce_outhas_tag = false; uint8_t sce_out_tag[4] = {}; size_t sce_outlen_tag = 0;"
        );
        assert_eq!(
            tag.passed,
            ", &sce_outhas_tag, sce_out_tag, 4, &sce_outlen_tag"
        );
        let check = tag.check.expect("a count past the bound is refused");
        assert_eq!(check.unheld, "sce_outhas_tag && sce_outlen_tag > 4");
        assert_eq!(
            tag.fill,
            "if (sce_outhas_tag) { sce_record.tag.emplace(sce_out_tag, sce_out_tag + sce_outlen_tag); }"
        );

        let rust = RustAbsentBytes {
            ty: "MeterBytes4".to_string(),
            bound: 4,
        };
        assert_eq!(
            rust.held("seam_arg_seal", "self.policy.seal"),
            "let seam_arg_seal: Option<MeterBytes4> = self.policy.seal.as_ref().map(|sce_present| { \
             let sce_present: &[u8] = sce_present; MeterBytes4::within::<4>(sce_present) });"
        );
    }

    /// A value that may be absent is handed to a C11 seam as the struct it is
    /// and taken back whole, a text's buffer ended at its bound first; a C++
    /// machine hands an entry whether it is present and its value, and fills
    /// the field of its record where the entry answered one that is present.
    /// Red if `c11_fill` takes a text it did not end, `CppHeld::hold` reads
    /// the value of one that is absent, or `CppHeld::take` fills a field the
    /// entry answered absent.
    #[test]
    fn a_value_that_may_be_absent_crosses_a_c11_call_whole_and_a_cpp_entry_as_a_pair() {
        let at = "sm->scratch.seam_calls.start_read.a0";
        assert_eq!(
            C11Held::Value("sce_optional_uint32_t".to_string()).hold(0, at, "sm->limit"),
            (format!("{at} = sm->limit;"), at.to_string())
        );
        assert_eq!(
            c11_fill(
                "at",
                &absent(ValueType::Scalar(SceType::Int64)),
                "sce_result.at"
            ),
            "sce_record.at = sce_result.at;"
        );
        assert_eq!(
            c11_fill(
                "label",
                &absent(ValueType::Text { max: Bound::of(16) }),
                "sce_result.label"
            ),
            "sce_result.label.value.data[sizeof(sce_result.label.value.data) - 1u] = '\\0'; \
             sce_record.label = sce_result.label;"
        );

        assert_eq!(
            CppHeld::Absent("uint32_t").hold(0, "limit_"),
            (
                "const std::optional<uint32_t> sce_arg_0 = limit_;".to_string(),
                ", sce_arg_0.has_value(), sce_arg_0.value_or(uint32_t{})".to_string()
            )
        );
        let number = CppHeld::Absent("int64_t").take("at", "clock.read");
        assert_eq!(
            number.place,
            "bool sce_outhas_at = false; int64_t sce_out_at{};"
        );
        assert_eq!(number.passed, ", &sce_outhas_at, &sce_out_at");
        assert!(number.check.is_none());
        assert_eq!(
            number.fill,
            "if (sce_outhas_at) { sce_record.at = sce_out_at; }"
        );
        let text = CppHeld::AbsentText { max: 16 }.take("label", "clock.read");
        assert_eq!(
            text.place,
            "bool sce_outhas_label = false; char sce_out_label[17] = {};"
        );
        assert_eq!(
            text.passed,
            ", &sce_outhas_label, sce_out_label, sizeof(sce_out_label)"
        );
        assert!(text.check.is_none());
        assert_eq!(
            text.fill,
            "if (sce_outhas_label) { sce_record.label = std::string(sce_out_label); }"
        );
    }

    /// The type of a list of a count of at most `most` values of `elem`.
    fn list_of(elem: ValueType, most: u32) -> ValueType {
        ValueType::List {
            elem: Box::new(elem),
            max: Bound::of(most),
        }
    }

    /// Of the lists of a count a call carries one of integers and one of
    /// texts into an operation, each handed over in its own type and a field
    /// of no request; one an operation answers, and one of `bool`, of byte
    /// strings or of an enumeration, are refused in words of their own. Red
    /// if `carried` admits a list a lane hands over no value of, or `handed`
    /// leaves one in the request.
    #[test]
    fn a_list_of_a_count_is_carried_into_an_operation_where_every_lane_hands_one() {
        let seam = seam_importing(Some("tx"), None, true);
        for elem in [
            ValueType::Scalar(SceType::Uint32),
            ValueType::Scalar(SceType::Int64),
            ValueType::Text { max: Bound::of(16) },
        ] {
            let ty = list_of(elem, 8);
            assert_eq!(
                carried(&SeamType::Value(ty.clone()), &seam, Carriage::Taken),
                Ok(ty.clone())
            );
            assert_eq!(
                carried(&SeamType::Value(ty.clone()), &seam, Carriage::Answered),
                Err(LISTED.to_string())
            );
            assert!(handed(&ty), "{ty}");
        }
        let variant = ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "tx_result".to_string(),
        }));
        for elem in [
            ValueType::Scalar(SceType::Bool),
            ValueType::Bytes { max: Bound::of(8) },
            variant,
        ] {
            assert_eq!(
                carried(&SeamType::Value(list_of(elem, 8)), &seam, Carriage::Taken),
                Err(LISTED.to_string())
            );
        }
    }

    /// Each lane holds every list of a count a call carries in the form the
    /// seam takes it in: Rust in the runtime's bounded list held in place, of
    /// the seam's own type of a text; C11 in the struct the seam's header
    /// names, a text filled through the function of its buffer; and C++ in
    /// the form an entry takes, a list of integers alone, since a C++ machine
    /// holds no list of texts. A list a call does not carry is held in none.
    /// Red if a lane loses a form `carried` admits, which would leave a call
    /// the judge passed with no site, or if C++ claims a list of texts it has
    /// no variable of.
    #[test]
    fn each_lane_holds_a_list_of_a_count_a_call_carries() {
        let seam = seam_importing(None, None, true);
        let numbers = list_of(ValueType::Scalar(SceType::Uint32), 8);
        let names = list_of(ValueType::Text { max: Bound::of(16) }, 4);
        assert_eq!(
            RustList::of(&seam.seam, &numbers),
            Some(RustList {
                ty: "::sce_rust_runtime::portable::BoundedList<u32, 8, \
                     ::sce_rust_runtime::portable::Inline>"
                    .to_string(),
                each: None,
            })
        );
        assert_eq!(
            RustList::of(&seam.seam, &names),
            Some(RustList {
                ty: "::sce_rust_runtime::portable::BoundedList<super::link_tx::LinkTxText16, 4, \
                     ::sce_rust_runtime::portable::Inline>"
                    .to_string(),
                each: Some("super::link_tx::LinkTxText16::widened".to_string()),
            })
        );
        assert_eq!(
            C11Held::of(&seam, &numbers),
            Some(C11Held::Listed(crate::forge::seam_names::SeamCList {
                ty: "link_tx_uint32_list_8_t".to_string(),
                bound: 8,
                text: None,
            }))
        );
        assert_eq!(
            C11Held::of(&seam, &names),
            Some(C11Held::Listed(crate::forge::seam_names::SeamCList {
                ty: "link_tx_string_16_list_4_t".to_string(),
                bound: 4,
                text: Some(16),
            }))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &numbers),
            Some(CppHeld::Listed("uint32_t"))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &names),
            None,
            "a C++ machine holds no list of texts to hand over"
        );
        let flags = list_of(ValueType::Scalar(SceType::Bool), 8);
        assert_eq!(RustList::of(&seam.seam, &flags), None);
        assert_eq!(C11Held::of(&seam, &flags), None);
        assert_eq!(CppHeld::of("Shop", &seam, &flags), None);
    }

    /// A list of a count is copied from the list variable the argument names
    /// into the form the seam takes it in, and lent: a Rust machine widens it
    /// into the seam's type, a text through the seam's own type of one; a C11
    /// machine fills the seam's struct element by element and counts what it
    /// copied; and a C++ machine hands an entry the elements of a list of
    /// integers and their count. Red if a site reads past the count the
    /// variable holds, passes a list by value, or copies a text as the struct
    /// the machine holds it in.
    #[test]
    fn a_list_of_a_count_is_copied_from_its_variable_and_lent_on_each_lane() {
        let seam = seam_importing(None, None, true);
        let numbers = list_of(ValueType::Scalar(SceType::Uint32), 8);
        let names = list_of(ValueType::Text { max: Bound::of(16) }, 4);
        let home = "::sce_rust_runtime::portable";
        assert_eq!(
            RustList::of(&seam.seam, &numbers)
                .expect("a list of integers is carried")
                .held("sce_arg_0", "self.wanted"),
            format!(
                "let sce_arg_0: {home}::BoundedList<u32, 8, {home}::Inline> = \
                 {home}::BoundedList::widened(&self.wanted);"
            )
        );
        assert_eq!(
            RustList::of(&seam.seam, &names)
                .expect("a list of texts is carried")
                .held("seam_arg_names", "self.known"),
            format!(
                "let seam_arg_names: {home}::BoundedList<super::link_tx::LinkTxText16, 4, \
                 {home}::Inline> = {home}::BoundedList::widened_map(&self.known, \
                 super::link_tx::LinkTxText16::widened);"
            )
        );

        // A C11 machine fills the list where it holds the call's arguments
        // (docs/adr/0175, D11), each text where its element stands.
        let held = |list: &ValueType| C11Held::of(&seam, list).expect("the list is carried");
        let at = "sm->scratch.seam_calls.start_send.a0";
        assert_eq!(
            held(&numbers).hold(0, at, "sm->policy.wanted"),
            (
                format!(
                    "memset(&({at}), 0, sizeof({at})); \
                     for (size_t sce_item_0 = 0u; sce_item_0 < sm->policy.wanted.len && \
                     sce_item_0 < 8u; ++sce_item_0) {{ ({at}).items[sce_item_0] = \
                     sm->policy.wanted.data[sce_item_0]; ({at}).len = sce_item_0 + 1u; }}"
                ),
                format!("&{at}")
            )
        );
        let at = "sm->scratch.seam_calls.start_send.a1";
        let (statement, passed) = held(&names).hold(1, at, "sm->policy.known");
        assert_eq!(passed, format!("&{at}"));
        for part in [
            format!("memset(&({at}), 0, sizeof({at}));"),
            "const char *const sce_text_ = sm->policy.known.data[sce_item_1].data;".to_string(),
            format!("(({at}).items[sce_item_1]).data[sce_at_] = sce_text_[sce_at_];"),
            "sce_at_ < 16u".to_string(),
            format!("({at}).len = sce_item_1 + 1u; }}"),
        ] {
            assert!(statement.contains(&part), "`{part}` in:\n{statement}");
        }
        assert!(
            !statement.contains("_of("),
            "no text is made in a frame and copied:\n{statement}"
        );

        assert_eq!(
            CppHeld::Listed("uint32_t").hold(0, "wanted_"),
            (
                "const auto &sce_arg_0 = wanted_;".to_string(),
                ", sce_arg_0.data(), sce_arg_0.size()".to_string()
            )
        );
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
                fill: C11Fill::Bytes(8),
            })
        );
        assert_eq!(
            C11Held::of(&seam, &ValueType::Text { max: Bound::of(16) }),
            Some(C11Held::Lent {
                ty: "sce_static_string_16_t".to_string(),
                fill: C11Fill::Text(16),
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

    /// A value is written where the machine holds the call's arguments and
    /// passed as it is; a byte string or a text is held there in the seam's
    /// type of it, filled where it stands from what the machine reads, and
    /// passed by its address (docs/adr/0175, D11). Red if `C11Held::hold`
    /// passes a sequence by value, which the seam's function does not take,
    /// or makes one in a frame and copies it.
    #[test]
    fn a_c11_call_passes_a_value_as_it_is_and_lends_a_sequence_by_its_address() {
        let at = "sm->scratch.seam_calls.act_stamp_call_note.a0";
        assert_eq!(
            C11Held::Value("uint16_t".to_string()).hold(0, at, "sm->want"),
            (format!("{at} = sm->want;"), at.to_string())
        );
        let at = "sm->scratch.seam_calls.act_stamp_call_note.a1";
        let lent = C11Held::Lent {
            ty: "stamp_text_8_t".to_string(),
            fill: C11Fill::Text(8),
        };
        assert_eq!(
            lent.hold(1, at, "sm->who.data"),
            (
                crate::forge::static_lowering::c11_fill_text(at, 8, "sm->who.data"),
                format!("&{at}")
            )
        );
        let (statement, _) = lent.hold(1, at, "sm->who.data");
        assert!(
            statement.contains("const char *const sce_text_ = sm->who.data;")
                && statement.contains(&format!("({at}).data[sce_at_] = sce_text_[sce_at_];")),
            "the text is filled where it stands:\n{statement}"
        );
        let bytes = C11Held::Lent {
            ty: "stamp_bytes_4_t".to_string(),
            fill: C11Fill::Bytes(4),
        };
        let (statement, passed) = bytes.hold(1, at, "sce_view");
        assert_eq!(passed, format!("&{at}"));
        assert!(
            statement.contains("const sce_forge_bytes_view_t sce_bytes_ = sce_view;")
                && statement.contains(&format!("({at}).len = sce_held_;")),
            "the bytes are filled where they stand:\n{statement}"
        );
    }

    /// What each call of a seam is handed and answers is a struct of the
    /// scratch's union for seams, its arguments `a<position>` and its
    /// `result`, declared for a call that holds either and for none other;
    /// the union is no role of the slot. Red if `c11_seam_member` declares an
    /// empty struct, which C does not admit, or drops the answer.
    #[test]
    fn a_c11_call_of_a_seam_holds_its_arguments_and_answer_in_a_member_of_its_own() {
        assert_eq!(
            c11_seam_member(
                "start_reserve",
                &[C11Held::Value("uint16_t".to_string())],
                Some("uint16_t")
            ),
            Some("struct { uint16_t a0; uint16_t result; } start_reserve;".to_string())
        );
        assert_eq!(
            c11_seam_member(
                "act_stamp_call_note",
                &[
                    C11Held::Lent {
                        ty: "stamp_text_8_t".to_string(),
                        fill: C11Fill::Text(8),
                    },
                    C11Held::Value("uint16_t".to_string()),
                ],
                None
            ),
            Some("struct { stamp_text_8_t a0; uint16_t a1; } act_stamp_call_note;".to_string())
        );
        assert_eq!(c11_seam_member("act_stock_call_ping", &[], None), None);
        assert_eq!(
            c11_seam_place("start_reserve", "result"),
            "sm->scratch.seam_calls.start_reserve.result"
        );
        assert!(
            crate::forge::c11_scratch::ROLES
                .iter()
                .all(|role| role.name != C11_SEAM_CALLS),
            "`{C11_SEAM_CALLS}` is the name of a role of the slot"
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
            member: "act_stock_call_release".to_string(),
            params: vec![("count".to_string(), ValueType::Scalar(SceType::Uint16))],
            held: vec![C11Held::Value("uint16_t".to_string())],
        };
        let at = "sm->scratch.seam_calls.act_stock_call_release.a0";
        let made = format!(
            "sce_seam_fault_t sce_fault = {{ SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u }}; \
             if (!stock_call_release(sm->actions.stock(sm->actions.user_data), {at}, \
             &sce_fault)) {{ raise_seam_breach(sm, &sce_fault); return; }} }}"
        );
        assert_eq!(
            act.statement(&["sm->want".to_string()], None),
            format!("{{ {at} = sm->want; {made}")
        );
        assert_eq!(
            act.statement(&["sm->want".to_string()], Some("raise();")),
            format!(
                "{{ sce_forge_algorithm_failure_t sce_failure_ = {{0}}; \
                 {at} = sm->want; \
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

    /// A C++ machine holds each value a call carries in the form the entry of
    /// the seam's C11 header takes it in: an integer in the type C and C++
    /// spell alike, an enumeration as the machine's own type of it with the
    /// two functions its number crosses by, found by the statechart's alias,
    /// and a byte string and a text at their bound. An enumeration the seam
    /// does not import and a fixed array are held in none. Red if
    /// `CppHeld::of` hands an enumeration over in the machine's type, which no
    /// C header names, or drops a sequence's bound.
    #[test]
    fn a_cpp_machine_holds_a_carried_value_in_the_form_an_entry_takes_it() {
        let seam = seam_importing(Some("tx"), None, true);
        assert_eq!(
            CppHeld::of("Shop", &seam, &ValueType::Scalar(SceType::Uint16)),
            Some(CppHeld::Value("uint16_t"))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &tx()),
            Some(CppHeld::Number(
                crate::forge::static_lowering::CppEnumNumber {
                    ty: "ShopTxEnum".to_string(),
                    carrier: "uint8_t",
                    wide: false,
                    to_number: "ShopTxEnumToUnderlying".to_string(),
                    from_number: "ShopTxEnumFromUnderlying".to_string(),
                }
            ))
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &ValueType::Bytes { max: Bound::of(8) }),
            Some(CppHeld::Bytes { max: 8 })
        );
        assert_eq!(
            CppHeld::of("Shop", &seam, &ValueType::Text { max: Bound::of(16) }),
            Some(CppHeld::Text { max: 16 })
        );
        let other = ValueType::Scalar(SceType::Enum(EnumRef {
            alias: "other".to_string(),
        }));
        assert_eq!(CppHeld::of("Shop", &seam, &other), None);
        let array = ValueType::List {
            elem: Box::new(ValueType::Scalar(SceType::Uint8)),
            max: Bound::of(2).at_least(2),
        };
        assert_eq!(CppHeld::of("Shop", &seam, &array), None);
    }

    /// The machine's own type of the enumeration `tx` and its number's two
    /// functions, as [`a_cpp_machine_holds_a_carried_value_in_the_form_an_entry_takes_it`]
    /// finds them, over a carrier of `carrier`.
    fn tx_number(carrier: &'static str, wide: bool) -> CppHeld {
        CppHeld::Number(crate::forge::static_lowering::CppEnumNumber {
            ty: "ShopTxEnum".to_string(),
            carrier,
            wide,
            to_number: "ShopTxEnumToUnderlying".to_string(),
            from_number: "ShopTxEnumFromUnderlying".to_string(),
        })
    }

    /// An argument is held in a local of its type before the entry is
    /// called: a value passed as it is, an enumeration as its number widened
    /// to 64 bits, a text as its characters and a byte string as its bytes
    /// and their count, each of the last two held as the list it is. Red if
    /// `CppHeld::hold` passes an enumeration unnumbered, a text as the
    /// `std::string`, or a byte string without its count.
    #[test]
    fn a_cpp_call_hands_each_argument_in_the_form_the_entry_takes_it() {
        assert_eq!(
            CppHeld::Value("uint16_t").hold(0, "want_"),
            (
                "const uint16_t sce_arg_0 = want_;".to_string(),
                ", sce_arg_0".to_string()
            )
        );
        assert_eq!(
            tx_number("uint8_t", false).hold(1, "last_"),
            (
                "const ShopTxEnum sce_arg_1 = last_;".to_string(),
                ", static_cast<uint64_t>(ShopTxEnumToUnderlying(sce_arg_1))".to_string()
            )
        );
        assert_eq!(
            CppHeld::Text { max: 8 }.hold(2, "who_"),
            (
                "const auto sce_arg_2 = std::string(who_);".to_string(),
                ", sce_arg_2.c_str()".to_string()
            )
        );
        assert_eq!(
            CppHeld::Bytes { max: 4 }.hold(3, "code_"),
            (
                "const auto &sce_arg_3 = code_;".to_string(),
                ", sce_arg_3.data(), sce_arg_3.size()".to_string()
            )
        );
        let (locals, passed) = cpp_hold(
            &[CppHeld::Value("uint16_t"), CppHeld::Text { max: 8 }],
            &["want_".to_string(), "who_".to_string()],
        );
        assert_eq!(
            locals,
            [
                "const uint16_t sce_arg_0 = want_;",
                "const auto sce_arg_1 = std::string(who_);"
            ]
        );
        assert_eq!(passed, ", sce_arg_0, sce_arg_1.c_str()");
    }

    /// A field of a completion is taken back through a place of its own: a
    /// value as it is; an enumeration as a number, refused unless a variant
    /// declares it and, for a carrier narrower than the place, unless the
    /// carrier holds it; a text in a buffer of its bound and a terminator's;
    /// and a byte string in a buffer of its bound with the count the body
    /// gave, refused when the count is past the bound. Red if `CppHeld::take`
    /// drops a check, narrows a number before it compares it, or sizes a
    /// text's buffer without its terminator.
    #[test]
    fn a_cpp_completion_is_taken_back_field_by_field_and_checked() {
        let value = CppHeld::Value("uint16_t").take("result", "stock.reserve");
        assert_eq!(value.place, "uint16_t sce_out_result{};");
        assert_eq!(value.passed, ", &sce_out_result");
        assert!(value.check.is_none());
        assert_eq!(value.fill, "sce_record.result = sce_out_result;");

        let narrow = tx_number("uint8_t", false).take("state", "link.send");
        assert_eq!(narrow.place, "uint64_t sce_out_state = 0;");
        assert_eq!(narrow.passed, ", &sce_out_state");
        let check = narrow.check.expect("a number is checked");
        assert_eq!(
            check.hold,
            "const auto sce_variant_state = \
             ShopTxEnumFromUnderlying(static_cast<uint8_t>(sce_out_state));"
        );
        assert_eq!(
            check.unheld,
            "!sce_variant_state || \
             static_cast<uint64_t>(static_cast<uint8_t>(sce_out_state)) != sce_out_state"
        );
        assert!(check.why.contains("link.send") && check.why.contains("'state'"));
        assert_eq!(narrow.fill, "sce_record.state = *sce_variant_state;");
        // A carrier of 64 bits holds every number the place does.
        let wide = tx_number("uint64_t", true).take("state", "link.send");
        assert_eq!(
            wide.check.expect("a number is checked").unheld,
            "!sce_variant_state"
        );

        let text = CppHeld::Text { max: 16 }.take("result", "label.title");
        assert_eq!(text.place, "char sce_out_result[17] = {};");
        assert_eq!(text.passed, ", sce_out_result, sizeof(sce_out_result)");
        assert!(text.check.is_none());
        assert_eq!(text.fill, "sce_record.result = sce_out_result;");

        let bytes = CppHeld::Bytes { max: 4 }.take("result", "label.scan");
        assert_eq!(
            bytes.place,
            "uint8_t sce_out_result[4] = {}; size_t sce_outlen_result = 0;"
        );
        assert_eq!(bytes.passed, ", sce_out_result, 4, &sce_outlen_result");
        let check = bytes.check.expect("a byte string is checked");
        assert_eq!(check.hold, "");
        assert_eq!(check.unheld, "sce_outlen_result > 4");
        assert!(check.why.contains("label.scan") && check.why.contains("the 4 the type"));
        assert_eq!(
            bytes.fill,
            "sce_record.result.assign(sce_out_result, sce_out_result + sce_outlen_result);"
        );
        // A byte string of no byte still has a place the entry is handed.
        assert!(CppHeld::Bytes { max: 0 }
            .take("result", "label.scan")
            .place
            .starts_with("uint8_t sce_out_result[1] = {};"));
    }

    /// The call site of an action of a C++ machine: the argument held, the
    /// entry called with the host's caller and the places of a breach, and a
    /// breach raised before the site answers that the block ends; where an
    /// argument can fail, the failure is received after the arguments are
    /// held and before the caller is asked for, and the call is not made. Red
    /// if `CppSeamAct::expression` makes the call before it reads the failure,
    /// or answers `true` without raising the breach.
    #[test]
    fn a_cpp_action_holds_its_arguments_then_enters_and_raises_a_breach() {
        let act = CppSeamAct {
            entry: "stock_enter_restock".to_string(),
            caller: "actions_->stock()".to_string(),
            breach: cpp_breach("stock", "restock"),
            params: vec![("count".to_string(), ValueType::Scalar(SceType::Uint16))],
            held: vec![CppHeld::Value("uint16_t")],
        };
        let made = "const char *sce_clause = nullptr; uint64_t sce_within_us = 0; \
                    uint64_t sce_took_us = 0; \
                    const int sce_kind = ::stock_enter_restock(actions_->stock(), sce_arg_0, \
                    &sce_clause, &sce_within_us, &sce_took_us); \
                    if (const auto sce_breach = ::SCE::SeamBreach::answered(sce_kind, \"stock\", \
                    \"restock\", sce_clause, sce_within_us, sce_took_us)) \
                    { engine.raiseSeamBreach(*sce_breach); return true; } return false; })()";
        assert_eq!(
            act.expression(&["want_".to_string()], None),
            format!("([&]() -> bool {{ const uint16_t sce_arg_0 = want_; {made}")
        );
        assert_eq!(
            act.expression(&["want_".to_string()], Some("raise();")),
            format!(
                "([&]() -> bool {{ SCE::Forge::AlgorithmFailure sce_failure_; \
                 const uint16_t sce_arg_0 = want_; \
                 if (sce_failure_.failed()) {{ raise(); return true; }} {made}"
            )
        );
    }

    /// The host of a C++ machine answers the checked caller of each seam the
    /// machine imports, by the import's alias, as a pointer to the struct the
    /// seam's C11 header completes; the host a traced machine calls hands the
    /// same on; and the machine declares that struct once for each seam's
    /// document, under C linkage, however many aliases import it. A machine
    /// that imports none declares nothing. Red if the accessor is named by
    /// the seam, which two imports of one seam would share, or the struct is
    /// declared inside the machine's namespace, where it is another type.
    #[test]
    fn a_cpp_host_answers_the_caller_of_each_seam_by_its_alias() {
        let model = SCXMLModel {
            imported_seams: BTreeMap::from([
                ("link".to_string(), seam_importing(None, None, true)),
                (
                    "spare_link".to_string(),
                    ImportedSeam {
                        alias: "spare_link".to_string(),
                        ..seam_importing(None, None, true)
                    },
                ),
            ]),
            ..SCXMLModel::default()
        };
        let members = cpp_host_members(&model);
        assert_eq!(members.len(), 2, "{members:?}");
        assert_eq!(members[0].0, "link");
        assert!(
            members[0]
                .1
                .ends_with("    virtual ::link_tx_caller *link() = 0;\n"),
            "{}",
            members[0].1
        );
        assert_eq!(members[1].0, "spareLink");
        assert!(
            members[1]
                .1
                .ends_with("    virtual ::link_tx_caller *spareLink() = 0;\n"),
            "{}",
            members[1].1
        );
        assert_eq!(
            cpp_caller(&model.imported_seams["spare_link"]),
            "actions_->spareLink()"
        );
        let forwards = cpp_host_forwards(&model, "host_");
        assert!(
            forwards.contains(
                "    ::link_tx_caller *spareLink() override {\n        return host_.spareLink();\n    }\n"
            ),
            "{forwards}"
        );
        let declared = cpp_entry_decls(&model);
        assert!(
            declared.ends_with(
                "#include <stddef.h>\n#include <stdint.h>\n\nextern \"C\" {\nstruct link_tx_caller;\n}\n"
            ),
            "{declared}"
        );
        let none = SCXMLModel::default();
        assert!(cpp_host_members(&none).is_empty());
        assert!(cpp_host_forwards(&none, "host_").is_empty());
        assert!(cpp_entry_decls(&none).is_empty());
    }

    /// Rust, C11 and C++ call a seam, and every refusal says why its lane
    /// calls none: the lanes that generate no seam by that, and the
    /// Interpreter by its having no compiled body. Red if a lane joins
    /// `SEAM_CALL_LANES` with no site, or a refusal gives no reason.
    #[test]
    fn the_lanes_that_call_a_seam_are_rust_c11_and_cpp_and_every_other_says_why() {
        assert_eq!(
            SEAM_CALL_LANES,
            [
                HostLane::Generated(Language::Rust),
                HostLane::Generated(Language::C11),
                HostLane::Generated(Language::Cpp)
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
        assert!(why_not(HostLane::Generated(Language::Kotlin)).contains("generates no seam"));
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
