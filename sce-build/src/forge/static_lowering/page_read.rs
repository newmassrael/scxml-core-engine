// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a machine answers a request for a page of a view it holds
//! (docs/adr/0194, D7): what the deployment lists `readable:`, resolved against
//! the document ([`crate::forge::view::readable`]), on a target whose host
//! answers one ([`StaticTarget::page_read`](super::StaticTarget::page_read)).
//!
//! The request's data is read by the reader every payload is read by and the
//! page is written by the writer every reply is written by
//! ([`crate::forge::composed_lowering`]). The view takes its parameters and gives
//! its page in the types the units of the documents declare, so the values cross
//! into them and the page out of them as a value a machine hands a unit does.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    declare_composed, enum_documents, json_object, ComposedHolder, ComposedNames, StaticView,
    TypeDeclarations,
};
use crate::forge::composed_lowering::{self as composed, Held, RecordEnv};
use crate::forge::error::GenerateError;
use crate::forge::model::{EnumModel, SceType};
use crate::forge::value_type::{JsonObjectPlace, ValueType};
use crate::forge::view::readable::{ReadableView, AFTER, LIMIT};
use crate::model::SCXMLModel;

/// The name the request read is bound to.
pub(super) const REQUEST: &str = "sce_request";

/// The name the page is bound to, as the view gives it and as the machine writes
/// it.
pub(super) const PAGE: &str = "sce_page";

/// A request for a page as a target answers it, each part an expression of the
/// target's language.
#[derive(Debug, Clone, serde::Serialize)]
pub struct StaticPageRead {
    /// The request's event.
    pub event: String,
    /// The observer's method that reads the page.
    pub view: String,
    /// The request read out of the text `data`, or its refusal.
    pub request: String,
    /// The values of the view's parameters, made of [`REQUEST`]; `None` for a
    /// view that declares none.
    pub params: Option<String>,
    /// The seek key the page is read after, made of [`REQUEST`].
    pub after: String,
    /// The most rows the page shows, made of [`REQUEST`].
    pub limit: String,
    /// The page as the machine holds its record, made of [`PAGE`].
    pub page: String,
    /// The JSON text of that record, held as [`PAGE`].
    pub json: String,
    /// Whose page it is, for a view with a viewer.
    pub viewer: Option<StaticPageViewer>,
}

/// The viewer a request for a page is read as (docs/adr/0194, D7).
#[derive(Debug, Clone, serde::Serialize)]
pub struct StaticPageViewer {
    /// What of the one that asks is the viewer's identity, as `<sce:viewer of>`
    /// names it.
    pub of: &'static str,
    /// The view's circuit: its type and its field.
    pub circuit_type: String,
    pub circuit_field: String,
    /// The field that holds the viewers kept.
    pub viewers: String,
    /// The field that holds the holds of those that read.
    pub readers: String,
}

/// What a request for a page is answered by, as the walks over its types give it
/// to a target ([`StaticTarget::page_read`](super::StaticTarget::page_read)).
pub struct PageRead<'a> {
    /// The alias of the request's record.
    pub alias: &'a str,
    /// The reader of a value of it, at the target's read binding.
    pub reader: &'a str,
    /// The levels of containers it opens, and the places of it that hold a JSON
    /// object of no schema.
    pub depth: u32,
    pub json_places: &'a [JsonObjectPlace],
    /// The longest pointer to a place of it.
    pub path_bound: u32,
    /// The name of the view's document, which names its unit.
    pub view: &'a str,
    /// Each parameter with its value in the types of the view's unit, in the
    /// order the view declares them.
    pub params: &'a [(String, String)],
    /// The type of `limit`, and where the request holds it.
    pub limit: (&'a SceType, &'a str),
}

/// What [`StaticTarget::page_read`](super::StaticTarget::page_read) spells of a [`PageRead`].
pub struct SpelledRead {
    pub request: String,
    pub params: Option<String>,
    pub limit: String,
}

/// Every request `model` is generated to answer with a page, and the lines that
/// import the units their answers name.
pub(super) fn reads(
    model: &SCXMLModel,
    views: &[StaticView],
    enums: &BTreeMap<String, EnumModel>,
    declarations: &mut TypeDeclarations<'_>,
) -> Result<(Vec<StaticPageRead>, BTreeSet<String>), GenerateError> {
    let mut imports = BTreeSet::new();
    let mut reads = Vec::with_capacity(model.readable.len());
    if model.readable.is_empty() {
        return Ok((reads, imports));
    }
    let names = ComposedNames::of(model, declarations.target, declarations.machine, enums);
    for readable in &model.readable {
        let refused = |why: String| {
            GenerateError::unsupported(format!(
                "the request '{}' for a page of '{}': {why} (docs/adr/0194, D7)",
                readable.event, readable.value
            ))
        };
        let names = names.as_ref().ok_or_else(|| {
            refused(format!(
                "{} has no lowering of a composed value yet",
                declarations.target.name()
            ))
        })?;
        for alias in [&readable.request, &readable.page] {
            declare_composed(
                declarations,
                model,
                &record(alias),
                ComposedHolder::Deployment,
                &refused,
            )?;
        }
        let made = read(
            model,
            readable,
            views,
            enums,
            names,
            declarations,
            &mut imports,
        )
        .map_err(refused)?;
        reads.push(made);
    }
    Ok((reads, imports))
}

fn record(alias: &str) -> ValueType {
    ValueType::Record {
        alias: alias.to_string(),
    }
}

/// How the request `readable` names is answered; `Err` says why it has no answer
/// on the target.
fn read(
    model: &SCXMLModel,
    readable: &ReadableView,
    views: &[StaticView],
    enums: &BTreeMap<String, EnumModel>,
    names: &ComposedNames,
    declarations: &TypeDeclarations<'_>,
    imports: &mut BTreeSet<String>,
) -> Result<StaticPageRead, String> {
    let target = declarations.target;
    let unlowered = || format!("it has no {} lowering yet", target.name());
    let spelling = target
        .composed_spelling(declarations.machine)
        .ok_or_else(unlowered)?;
    let documents = enum_documents(enums);
    let held = model
        .views
        .iter()
        .find(|held| held.id == readable.value)
        .and_then(|held| held.resolved.as_ref())
        .ok_or_else(|| "the machine holds no such view".to_string())?;
    let page = held
        .page
        .as_ref()
        .ok_or_else(|| "the view declares no page".to_string())?;
    let view = views
        .iter()
        .find(|view| view.id == readable.value)
        .ok_or_else(unlowered)?;
    let method = view
        .page
        .as_ref()
        .map(|page| page.view.clone())
        .ok_or_else(unlowered)?;
    let viewer = readable
        .viewer
        .as_ref()
        .map(|read| {
            let kept = view.viewer.as_ref()?;
            Some(StaticPageViewer {
                of: read.of.as_attr(),
                circuit_type: view.circuit_type.clone(),
                circuit_field: view.circuit_field.clone(),
                viewers: kept.field.clone(),
                readers: kept.readers.as_ref()?.field.clone(),
            })
        })
        .map(|viewer| viewer.ok_or_else(unlowered))
        .transpose()?;

    // The request, read as a payload is.
    let asked = record(&readable.request);
    let reader = composed::reader(
        &asked,
        None,
        &names.records,
        &names.enums,
        &*spelling,
        spelling.read_binding(),
    )?;
    let scope = crate::forge::value_path::statechart_scope(model);
    let (depth, json_places) = json_object::lifted_depths(&readable.request, &scope)
        .map_err(|e| format!("the request has no depth: {e}"))?;
    let (_, pointer) = crate::forge::value_type::longest_pointer(&asked, &scope)
        .map_err(|e| format!("the request has no longest pointer: {e}"))?;
    let path_bound = u32::try_from(pointer)
        .map_err(|_| "the longest pointer into the request is past what is held".to_string())?;

    // What it holds, in the types the view's unit takes.
    let request = names.records.record(None, &readable.request)?;
    let field = |name: &str| {
        request
            .schema
            .fields
            .iter()
            .find(|field| field.id == name)
            .map(|field| &field.sce_type)
            .ok_or_else(|| format!("the request declares no field '{name}'"))
    };
    let place = |name: &str| spelling.write_field(&Held::place(REQUEST), name);
    let crossed = |name: &str| {
        composed::into_unit(
            field(name)?,
            Some(request.alias),
            &names.records,
            &names.enums,
            &documents,
            &*spelling,
            &Held::place(place(name)),
        )
    };
    let params = page
        .parameters
        .iter()
        .map(|(name, _)| Ok((name.clone(), crossed(name)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let after = crossed(AFTER)?;
    let limit = field(LIMIT)?
        .scalar()
        .cloned()
        .ok_or_else(|| "its limit is no number".to_string())?;
    let limit_at = place(LIMIT);

    // The page, in the machine's types and then as its JSON.
    let answer = record(&readable.page);
    let made = composed::from_unit(
        &answer,
        None,
        &names.records,
        &names.enums,
        &documents,
        &*spelling,
        &Held::place(PAGE),
    )?;
    let json = composed::writer(
        &answer,
        None,
        &names.records,
        &*spelling,
        &Held::place(PAGE),
    )?;

    let spelled = target
        .page_read(&PageRead {
            alias: &readable.request,
            reader: &reader,
            depth,
            json_places: &json_places,
            path_bound,
            view: &held.document,
            params: &params,
            limit: (&limit, &limit_at),
        })
        .ok_or_else(unlowered)?;

    // The units the crossings name: of every enum either holds, and of the
    // records of the seek key, which is the one value made in a unit's record.
    let mut reached = composed::Reached::default();
    composed::held_records(&answer, None, &names.records, &mut reached)?;
    composed::held_records(&asked, None, &names.records, &mut reached)?;
    imports.extend(
        reached
            .enums
            .iter()
            .filter_map(|alias| target.enum_import(&enums.get(alias)?.name)),
    );
    let mut sought = composed::Reached::default();
    composed::held_records(
        field(AFTER)?,
        Some(request.alias),
        &names.records,
        &mut sought,
    )?;
    for alias in &sought.records {
        let schema = names.records.record(None, alias)?.schema;
        imports.extend(target.schema_import(&schema.name));
    }

    Ok(StaticPageRead {
        event: readable.event.clone(),
        view: method,
        request: spelled.request,
        params: spelled.params,
        after,
        limit: spelled.limit,
        page: made,
        json,
        viewer,
    })
}
