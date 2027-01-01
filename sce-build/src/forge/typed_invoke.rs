// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host-run `<invoke>`'s typed interface — `sce:request` / `sce:result`
//! (SCE Accepted Subset §2.12) — held to the event schemas it names.
//!
//! The parser refuses the attributes where they cannot mean anything (an
//! invoke SCE runs itself, one without an `id`, an empty alias). What it
//! cannot judge is whether an alias names a schema, because imports are
//! resolved afterwards; this runs at the seam that resolves them, beside the
//! other typed-path validators, against the same map.
//!
//! A typed request is a record: the invoke's `<param>`s are that record's
//! fields, one each, so the host receives exactly one value per field and no
//! other parameter. Anything that would make the request something else — a
//! `<param>` the schema lacks, a field no `<param>` supplies, one name given
//! twice, or a `namelist` / `<content>` beside it — is refused here, on the
//! row that shows it, rather than reaching a host as a record missing a field.
//! The reserved deadline param is the engine's and is not part of the record.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::blob_ref::reference_fields;
use crate::forge::error::{ForgeError, GenerateError, Located, SourceLocation, ValidationError};
use crate::forge::model::{EntrySchema, EventSchemaModel, SceType};
use crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM;
use crate::model::{Datamodel, Invoke, SCXMLModel, UnsupportedInvokeInfo};

/// Validate every typed host-run `<invoke>` in `model` against
/// `imported_records`, the alias → schema map its imports resolved to.
///
/// A host-run record crosses as one entry per field, so a schema whose field is
/// a list, a record or an optional over either is refused by name where the
/// invoke names it (docs/adr/0086, section 7.3). A field of either record may be
/// a reference to a blob, `record:BlobRef`, which crosses as its JSON and names
/// its blob in transit (docs/adr/0153, D3). A result may hold a decimal too,
/// which crosses as one text (docs/adr/0162, D9); a request holds none.
pub fn validate(
    model: &SCXMLModel,
    imported_records: &BTreeMap<String, EventSchemaModel>,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    // The per-state lists, in document order: they are authoritative, and
    // the model-wide `invokes` view is only rebuilt from them after the
    // parse — this runs before that, at the import seam, where it is empty.
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    for invoke in states.iter().flat_map(|s| s.invokes.iter()) {
        let Invoke::Unsupported(info) = invoke else {
            continue;
        };
        for (attr, alias, at) in [
            ("request", &info.request_schema, &info.request_schema_at),
            ("result", &info.result_schema, &info.result_schema_at),
        ] {
            if alias.is_empty() {
                continue;
            }
            let refuse = |detail: String| {
                located(
                    at,
                    diag_label,
                    ValidationError::TypedInvokeSchema {
                        invoke_id: info.base.invoke_id.clone(),
                        attr: attr.to_string(),
                        alias: alias.clone(),
                        detail,
                    },
                )
            };
            let Some(whole) = imported_records.get(alias) else {
                return Err(refuse(format!(
                    "names no event schema this document imports — declare \
                     <sce:import kind=\"event-schema\" as=\"{alias}\" src=\"…\"/>"
                )));
            };
            let references = reference_fields(&model.imported_type_scope, alias);
            if let Some(composed) = whole
                .fields
                .iter()
                .filter(|field| field.sce_type.present_decimal().is_none())
                .filter(|field| !references.contains(&field.id.as_str()))
                .find_map(|field| field.entry_field().err())
            {
                return Err(Located::new(
                    GenerateError::unsupported(
                        composed.sentence(&whole.name, &format!("a host-run invocation's {attr}")),
                    )
                    .into(),
                    diag_label,
                    at.as_ref().and_then(|l| l.line),
                    at.as_ref().and_then(|l| l.col),
                ));
            }
            // A decimal of a result crosses in the record's JSON as its
            // canonical text, which the payload lift that reads a completion
            // reads as any payload's (docs/adr/0162, D9). A request reaches its
            // host as the text of each `<param>`, read back by the type its
            // field has in the request record, and no such reader reads a
            // decimal. A decimal is a value of `datamodel="sce-static"` alone, so
            // under any other data model nothing reads a completion's.
            if let Some(field) = whole
                .fields
                .iter()
                .find(|field| field.sce_type.present_decimal().is_some())
            {
                if attr == "request" {
                    return Err(refuse(format!(
                        "field '{}' is a decimal ({}), and a host-run request holds none: the \
                         host reads each field of a request from the text of its <param>, and no \
                         reader of one reads a decimal (docs/adr/0162, \"Decided while building \
                         step 5\")",
                        field.id, field.sce_type
                    )));
                }
                if model.datamodel != Datamodel::SceStatic {
                    return Err(refuse(format!(
                        "field '{}' is a decimal ({}), and only datamodel=\"sce-static\" holds a \
                         value of one: write the machine under sce-static (docs/adr/0162)",
                        field.id, field.sce_type
                    )));
                }
            }
            // The fields of one entry: every field but the decimals judged above
            // and the references.
            let schema = whole.given_fields();
            // A schema with no field names an event that carries no data,
            // and no backend emits a payload struct for it: a request or a
            // result has to be made of fields.
            if !whole.carries_payload() {
                return Err(refuse(
                    "names an event schema that declares no field, so it carries no payload \
                     and there is no record for a host-run request or result to be"
                        .to_string(),
                ));
            }
            // A request crosses to the host as text: each `<param>` is the
            // text of its value, and an untyped `<param>` that could not be
            // evaluated is reported and left out, so a key that is not there
            // already means that. The carrier has no spelling of absence left
            // (docs/adr/0055, section 2), so a field that may be absent is
            // refused by name, with the one repair the language has: a field
            // of the present type, whose `<param>` writes `x ?? d`. A result
            // is not that carrier: the host completes it with the record's
            // JSON, which spells an absent value `null` (section 4), so an
            // optional field is the record's own.
            if attr == "request" {
                if let Some(field) = schema.first_optional_field() {
                    return Err(refuse(format!(
                        "field '{}' is optional ({}), and a host-run request is text, which \
                         has no spelling for an absent value (a <param> left out already means \
                         its value could not be evaluated) — declare the field as {} and write \
                         `x ?? d` at its <param> (docs/adr/0055)",
                        field.id,
                        field.sce_type.as_attr(),
                        field.sce_type.present_type().as_attr()
                    )));
                }
            }
            // An enum field of a request crosses as the name its enum declares
            // for the value, and the Rust and C++ adapters read it back into the
            // machine's own enum by that name (docs/adr/0109, step 4 of its order
            // of work); every other lane refuses it where its machine is written
            // (`standard_host::refuse_enum_request_fields`). The machine's own
            // enum is a type of `datamodel="sce-static"` alone, so under any
            // other data model there is no value of it to send. A result is
            // completed with the record's JSON, which the payload lift that
            // reads a completion does not read an enum from, so a result holds
            // none. An optional enumeration is the same enumeration.
            if let Some(field) = schema
                .fields
                .iter()
                .find(|f| matches!(f.sce_type.present_type(), SceType::Enum(_)))
            {
                if attr == "result" {
                    return Err(refuse(format!(
                        "field '{}' is enum-typed ({}), and a host-run result carries no enum \
                         field: the completion's record is read by a payload lift that reads \
                         none — declare it as its underlying integer type",
                        field.id,
                        field.sce_type.as_attr()
                    )));
                }
                if model.datamodel != crate::model::Datamodel::SceStatic {
                    return Err(refuse(format!(
                        "field '{}' is enum-typed ({}), and an enum field of a host-run request \
                         takes a value of the machine's own enum, which only \
                         datamodel=\"sce-static\" holds — declare it as its underlying integer \
                         type, or write the machine under sce-static",
                        field.id,
                        field.sce_type.as_attr()
                    )));
                }
            }
        }
        // A request's schema was taken above, one entry per field but the
        // references. The request of a call of a seam is the record the build
        // derives, whose `<param>`s are judged where it is derived.
        let named = request_entries(imported_records, info).filter(|_| info.seam_call.is_none());
        if let Some(schema) = named {
            let references = reference_fields(&model.imported_type_scope, &info.request_schema);
            check_request(info, &schema, &references, model.datamodel, diag_label)?;
        }
    }
    Ok(())
}

/// The fields of one entry of the record `sce:request` of `info` names, in
/// `imported_records`: all of them but its references to a blob
/// ([`reference_fields`]), the one composed value [`validate`] admits in a
/// request. `None` for an invoke that names none.
pub fn request_entries(
    imported_records: &BTreeMap<String, EventSchemaModel>,
    info: &UnsupportedInvokeInfo,
) -> Option<EntrySchema> {
    Some(imported_records.get(info.request_record())?.given_fields())
}

/// The fields of one entry of each record of a host-run `<invoke>` of `model` that
/// holds a composed value too, which [`SCXMLModel::entry_records`] leaves out: a
/// request or a result whose field is a reference to a blob, a result whose field
/// is a decimal.
pub fn composed_records_entries(model: &SCXMLModel) -> Vec<EntrySchema> {
    let named: BTreeSet<&str> = crate::forge::standard_host::host_invokes(model)
        .filter(|info| info.seam_call.is_none())
        .flat_map(|info| [&info.request_schema, &info.result_schema])
        .map(String::as_str)
        .collect();
    named
        .into_iter()
        .filter_map(|alias| model.imported_records.get(alias))
        .filter(|schema| schema.entry_schema().is_err())
        .map(EventSchemaModel::given_fields)
        .collect()
}

/// The alias of the record `info` completes with, where `sce:result` names it
/// and it holds a composed value [`validate`] admits in a result: a decimal, or a
/// reference to a blob. `None` for a call of a seam, whose completion the build
/// derives.
pub fn composed_result<'m>(model: &SCXMLModel, info: &'m UnsupportedInvokeInfo) -> Option<&'m str> {
    if info.seam_call.is_some() {
        return None;
    }
    let schema = model.imported_records.get(&info.result_schema)?;
    (schema
        .fields
        .iter()
        .any(|field| field.sce_type.present_decimal().is_some())
        || !reference_fields(&model.imported_type_scope, &info.result_schema).is_empty())
    .then_some(info.result_schema.as_str())
}

/// The first field of the result of `info` that holds a decimal, with its type.
pub fn first_decimal_of_result(
    model: &SCXMLModel,
    info: &UnsupportedInvokeInfo,
) -> Option<(String, crate::forge::value_type::DecimalType)> {
    let schema = model.imported_records.get(composed_result(model, info)?)?;
    schema
        .fields
        .iter()
        .find_map(|field| Some((field.id.clone(), field.sce_type.present_decimal()?)))
}

/// What every host-run completion's name begins with (§scxml-6.3.1).
const DONE_INVOKE_PREFIX: &str = "done.invoke.";

/// The event the host's completion of the invocation `invoke_id` raises.
pub(crate) fn completion_of(invoke_id: &str) -> String {
    format!("{DONE_INVOKE_PREFIX}{invoke_id}")
}

/// Bind each typed invoke's completion, `done.invoke.<id>`, to the schema
/// its `sce:result` names, in `model.imported_event_schemas` — the map every
/// typed-payload consumer reads, so a guard on the completion is checked
/// against the record and lowered natively like any schema'd event.
///
/// Bound by the invoke, not by an event name: an event schema may not name a
/// built-in event (`validation/event-schema-on-builtin-event`), which is why a
/// `done.invoke.*` key can only have come from here. The generic `done.invoke`
/// stays untyped — several invokes share it. Run after [`validate`], so every
/// alias it reads is known to resolve.
pub fn bind_results(model: &mut SCXMLModel) {
    let mut bindings = Vec::new();
    for state in model.states.values() {
        for invoke in &state.invokes {
            let Invoke::Unsupported(info) = invoke else {
                continue;
            };
            // A verification or an opening that names a record completes with
            // the record the build derived for it (docs/adr/0109, D9), and a
            // page of the event journal with the one whose entries hold the
            // union its `sce:entries` names (docs/adr/0114, D5).
            let bound_to = if !info.payload_result.is_empty() {
                info.payload_result.as_str()
            } else if let Some(read) = info
                .journal
                .as_deref()
                .filter(|read| !read.result.is_empty())
            {
                read.result.as_str()
            } else {
                info.result_record()
            };
            if let Some(schema) = model.imported_records.get(bound_to) {
                let event = completion_of(&info.base.invoke_id);
                let mut bound = schema.clone();
                bound.event_name = event.clone();
                bindings.push((event, bound));
            }
        }
    }
    model.imported_event_schemas.extend(bindings);
}

/// Whether `event` is a host-run invocation's completion bound to its result
/// schema by [`bind_results`].
///
/// Such an event has a typed payload but no typed inject seam: the engine
/// accepts a host-run completion only through `complete_host_invoke`, which
/// checks that the start is still running, so a seam that raised one directly
/// would raise an event the engine refuses.
pub fn is_completion_binding(event: &str) -> bool {
    event.starts_with(DONE_INVOKE_PREFIX)
}

/// The invoke's `<param>`s against the fields of its request, one each, under the
/// data model `datamodel` the document declares: `schema`, those of one entry, and
/// `references`, those that are a reference to a blob. One of `references` no
/// `<param>` supplies names nothing, which the record spells as an empty handle.
fn check_request(
    info: &UnsupportedInvokeInfo,
    schema: &EntrySchema,
    references: &[&str],
    datamodel: Datamodel,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    let refuse = |at: &Option<SourceLocation>, detail: String, observed: &str| {
        located(
            at,
            diag_label,
            ValidationError::TypedInvokeRequest {
                invoke_id: info.base.invoke_id.clone(),
                alias: info.request_schema.clone(),
                detail,
                observed: observed.to_string(),
            },
        )
    };
    // A typed request is one record; a second source of request data would
    // be a request the record does not describe.
    for (present, what) in [
        (!info.namelist.is_empty(), "namelist"),
        (
            !info.content.is_empty() || !info.contentexpr.is_empty(),
            "<content>",
        ),
    ] {
        if present {
            return Err(refuse(
                &info.request_schema_at,
                format!(
                    "a typed request is the record its schema declares, so {what} cannot \
                     be given beside it"
                ),
                &info.request_schema,
            ));
        }
    }
    let fields: BTreeSet<&str> = schema
        .fields
        .iter()
        .map(|f| f.id.as_str())
        .chain(references.iter().copied())
        .collect();
    // A field the build writes (the answer schema of a model's generation,
    // docs/adr/0087, section 4.1) is supplied by the build, never by a
    // `<param>`: the schema the model is asked for is then the one the machine
    // names, by construction.
    let by_build = crate::forge::standard_host::written_by_build(&info.invoke_type);
    let mut supplied: BTreeSet<&str> = by_build.iter().copied().collect();
    // An exchange that names no form sends none, which the build writes.
    let unnamed_form = (info.invoke_type == crate::forge::standard_host::HTTP_EXCHANGE
        && info.form_schema.is_empty())
    .then_some(crate::forge::http_form::FORM_FIELD);
    for param in &info.base.params {
        if param.name == HOST_INVOKE_DEADLINE_PARAM {
            continue;
        }
        if by_build.contains(&param.name.as_str()) {
            let from = if info.invoke_type == crate::forge::audit_entry::AUDIT_APPEND {
                "sce:entry"
            } else if info.invoke_type == crate::forge::standard_host::HTTP_EXCHANGE {
                "sce:form"
            } else if info.invoke_type == crate::forge::journal::JOURNAL_READ {
                "sce:journal or sce:stream"
            } else {
                "sce:answer"
            };
            return Err(refuse(
                &param.source_location,
                format!(
                    "<param name=\"{}\"> is written by the build from {from}, so the \
                     document does not give it",
                    param.name
                ),
                &param.name,
            ));
        }
        if unnamed_form == Some(param.name.as_str()) {
            return Err(refuse(
                &param.source_location,
                format!(
                    "<param name=\"{}\"> is a record whose fields are the parts of a form, and \
                     the invoke names no schema of one: write sce:form=\"alias\"",
                    param.name
                ),
                &param.name,
            ));
        }
        if !fields.contains(param.name.as_str()) {
            return Err(refuse(
                &param.source_location,
                format!(
                    "<param name=\"{}\"> is not a field of {} (fields: {})",
                    param.name,
                    info.request_schema,
                    fields.iter().copied().collect::<Vec<_>>().join(", ")
                ),
                &param.name,
            ));
        }
        if !supplied.insert(param.name.as_str()) {
            return Err(refuse(
                &param.source_location,
                format!(
                    "<param name=\"{}\"> is given twice; a record field has one value",
                    param.name
                ),
                &param.name,
            ));
        }
        // A string literal is the one value known here, so it is held to
        // its field now rather than where the invocation starts — the start
        // site checks evaluated values and passes a literal through as
        // written, which is only sound for a field that holds text.
        if param.is_static_literal {
            let entry = schema.fields.iter().find(|f| f.id == param.name);
            let misfit = match entry {
                Some(field) => literal_misfit(&param.static_value, field, datamodel),
                None => Some(format!(
                    "is a text literal, and '{}' is a reference to a blob: a place of the machine \
                     that holds one (docs/adr/0153, D1)",
                    param.name
                )),
            };
            if let Some(detail) = misfit {
                return Err(refuse(
                    &param.source_location,
                    format!("<param name=\"{}\"> {detail}", param.name),
                    &param.static_value,
                ));
            }
        }
    }
    supplied.extend(references);
    supplied.extend(unnamed_form);
    let missing: Vec<&str> = fields.difference(&supplied).copied().collect();
    if !missing.is_empty() {
        return Err(refuse(
            &info.request_schema_at,
            format!(
                "no <param> supplies {} of {}",
                missing.join(", "),
                info.request_schema
            ),
            &info.request_schema,
        ));
    }
    Ok(())
}

/// Why the text literal `value` cannot be `field`'s value under `datamodel`,
/// if it cannot — the judgement the runtimes' start sites make on an evaluated
/// text, made here on the one text known before run time.
fn literal_misfit(
    value: &str,
    field: &crate::forge::model::EntryField,
    datamodel: Datamodel,
) -> Option<String> {
    // A text is a present value of the field (docs/adr/0055), so it is judged
    // against what a present value is.
    match field.sce_type.present_type() {
        SceType::String => None,
        // Under `datamodel="sce-static"` a text and a byte string are two types,
        // and a text stands where bytes are declared as its UTF-8 bytes
        // (SCE_FORGE.md §3.4, "Typing convention"), whatever characters it
        // holds; the field's bound counts those bytes, as a text's own bound
        // does (docs/adr/0086, section 2).
        SceType::Bytes if datamodel == Datamodel::SceStatic => {
            let cap = crate::forge::limits::resolve_bytes_max(field.max_size) as usize;
            (value.len() > cap).then(|| {
                format!(
                    "is {} UTF-8 bytes, past the {cap} bytes '{}' declares",
                    value.len(),
                    field.id
                )
            })
        }
        // A script's data model holds a byte string as the text of its bytes,
        // one character to a byte (docs/adr/0005, decision 2), so a literal is
        // read as that text.
        SceType::Bytes => {
            let cap = crate::forge::limits::resolve_bytes_max(field.max_size) as usize;
            if value.chars().any(|c| (c as u32) > 0xFF) {
                Some(format!(
                    "carries a character above U+00FF, which no single byte of '{}' spells",
                    field.id
                ))
            } else if value.chars().count() > cap {
                Some(format!(
                    "is {} bytes, past the {cap} '{}' declares",
                    value.chars().count(),
                    field.id
                ))
            } else {
                None
            }
        }
        // The name of a variant is the text the value crosses as, not the value:
        // the field is held to a value of its own enum where it is written
        // (`static_datamodel`), which a text never is.
        enumerated @ SceType::Enum(_) => Some(format!(
            "is a text literal, and '{}' is {}: a value of an enum is written as one of its \
             variants (`<alias>.<variant>`, through the document's own import of the enum) or \
             as a variable of that enum",
            field.id,
            enumerated.as_attr()
        )),
        other => Some(format!(
            "is a text literal, and '{}' is {}",
            field.id,
            other.as_attr()
        )),
    }
}

fn located(
    at: &Option<SourceLocation>,
    diag_label: &str,
    error: ValidationError,
) -> Located<ForgeError> {
    Located::new(
        error.into(),
        diag_label,
        at.as_ref().and_then(|l| l.line),
        at.as_ref().and_then(|l| l.col),
    )
}
