// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a JSON object of no schema, `json_object[B, depth D, members K]`, may
//! stand (docs/adr/0163, "Amendment (2026-12-25)", A1): the rule of it that needs
//! the documents a document imports.
//!
//! A field of an event schema and a variable of a statechart hold one, and an
//! optional of either. A record that holds such a field may itself be a field, a
//! variable, an optional or an element of a list. Every other place refuses the
//! type by name (`generate/unsupported-feature`,
//! [`crate::forge::value_type::json_object_unlowered`]), and refuses every record
//! that holds one, whatever lane reads the document: a list's own element, the key
//! and the value of a map or a set, the record of a union's case, a member of an
//! inductive document, the entry of a CBOR codec, a rule of a text codec, a test
//! profile's type and parameters, a seam's types, a view's tables and result, and
//! an algorithm's parameters, locals and return.
//!
//! The rule is read off a type and where it stands
//! ([`crate::forge::value_type::misplaced_json_object`]); this module says where
//! each type a document writes stands. A forge document is judged where it is
//! generated and where another imports it ([`check`]), and a statechart where its
//! imports are read ([`check_statechart`]).

use std::path::Path;

use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::inductive::typed_positions;
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use crate::forge::value_type::{
    json_object_unlowered, misplaced_json_object, HeldJsonObject, JsonObjectStands, TypeScope,
    WrittenType,
};
use crate::model::SCXMLModel;

/// A type a document writes: what a refusal names its place by, the type, where
/// its value stands and the row it is written on.
struct Position {
    element: String,
    ty: WrittenType,
    stands: JsonObjectStands,
    line: Option<u32>,
}

impl Position {
    /// A place that holds no JSON object of no schema and nothing that holds one.
    fn nowhere(element: String, ty: WrittenType, line: Option<u32>) -> Self {
        Self {
            element,
            ty,
            stands: JsonObjectStands::Nowhere,
            line,
        }
    }

    /// The value of the record `alias`, in a place that holds none.
    fn of_record(element: String, alias: &str, line: Option<u32>) -> Self {
        let ty = WrittenType::Record {
            alias: alias.to_string(),
        };
        Self::nowhere(element, ty, line)
    }
}

/// Each record and union `imports` names, as a place that holds none: what a
/// document of a kind whose every use of an imported record is such a place asks,
/// beside the types it writes itself.
fn imported(imports: &[ForgeImport]) -> impl Iterator<Item = Position> + '_ {
    imports.iter().filter_map(|import| {
        let alias = import.alias.clone();
        let ty = match import.kind {
            ForgeKind::EventSchema => WrittenType::Record { alias },
            ForgeKind::Union => WrittenType::Union { alias },
            _ => return None,
        };
        Some(Position::nowhere(
            format!("<sce:import as=\"{}\">", import.alias),
            ty,
            import.line,
        ))
    })
}

/// Every position of `parsed` that holds a value of the one type grammar, in
/// document order. A statechart's are [`check_statechart`]'s.
fn positions(parsed: &ParsedForge) -> Vec<Position> {
    let typed = |stands: JsonObjectStands| {
        typed_positions(&parsed.document)
            .into_iter()
            .map(move |(element, ty, line)| Position {
                element,
                ty: ty.written(),
                stands,
                line,
            })
    };
    match &parsed.document {
        ForgeDocument::EventSchema(_) => typed(JsonObjectStands::Held).collect(),
        ForgeDocument::Inductive(_) | ForgeDocument::TestTemplate(_) => {
            typed(JsonObjectStands::Nowhere).collect()
        }
        ForgeDocument::Codec(codec) => typed(JsonObjectStands::Nowhere)
            .chain(
                codec
                    .grammar
                    .iter()
                    .flat_map(|grammar| &grammar.rules)
                    .map(|rule| {
                        Position::nowhere(
                            format!("rule '{}'", rule.name),
                            rule.sce_type.written(),
                            rule.line,
                        )
                    }),
            )
            .collect(),
        ForgeDocument::Union(union) => union
            .cases
            .iter()
            .filter_map(|case| {
                Some(Position::of_record(
                    format!("<sce:case variant=\"{}\">", case.variant),
                    case.record.as_deref()?,
                    case.source_line,
                ))
            })
            .collect(),
        ForgeDocument::TestPortType(port) => port
            .messages
            .iter()
            .filter(|message| message.octets().is_none())
            .map(|message| {
                Position::of_record(
                    format!("<sce:message type=\"{}\">", message.schema),
                    &message.schema,
                    message.source_line,
                )
            })
            .collect(),
        ForgeDocument::TestSuite(suite) => suite
            .module_parameters
            .iter()
            .map(|parameter| {
                Position::nowhere(
                    format!("module parameter '{}'", parameter.id),
                    parameter.parameter_type.written(),
                    parameter.source_line,
                )
            })
            .collect(),
        ForgeDocument::Algorithm(algorithm) => algorithm
            .declared_types()
            .into_iter()
            .map(|(element, ty)| Position::nowhere(element, ty.clone(), None))
            .chain(imported(&parsed.imports))
            .collect(),
        ForgeDocument::Seam(seam) => seam
            .value_types()
            .into_iter()
            .map(|ty| Position::nowhere(format!("seam '{}'", seam.name), ty.written(), None))
            .chain(imported(&parsed.imports))
            .collect(),
        ForgeDocument::View(view) => view
            .params
            .iter()
            .map(|param| {
                Position::nowhere(
                    format!("<sce:param name=\"{}\">", param.name),
                    param.ty.written(),
                    param.line,
                )
            })
            .chain(view.tables.iter().filter_map(|table| match &table.source {
                crate::forge::model::ViewTableSource::Type(ty) => Some(Position::nowhere(
                    format!("<sce:table name=\"{}\">", table.name),
                    ty.written(),
                    table.line,
                )),
                crate::forge::model::ViewTableSource::View(_) => None,
            }))
            .chain(imported(&parsed.imports))
            .collect(),
        // Each holds its values in the scalar types of its own fields, or none.
        ForgeDocument::Statechart(_)
        | ForgeDocument::Transform(_)
        | ForgeDocument::Lookup(_)
        | ForgeDocument::Condition(_)
        | ForgeDocument::Validator(_)
        | ForgeDocument::Procedure(_)
        | ForgeDocument::Filter(_)
        | ForgeDocument::Interpolation(_)
        | ForgeDocument::Timer(_)
        | ForgeDocument::Observer(_)
        | ForgeDocument::Link(_)
        | ForgeDocument::BufferPool(_)
        | ForgeDocument::Worker(_)
        | ForgeDocument::BoundedCollection(_)
        | ForgeDocument::Enum(_)
        | ForgeDocument::Queue(_)
        | ForgeDocument::FeatureModel(_)
        | ForgeDocument::BroadcastLog(_)
        | ForgeDocument::TextTemplate(_)
        | ForgeDocument::TestConfiguration(_)
        | ForgeDocument::TestCase(_)
        | ForgeDocument::Properties(_)
        | ForgeDocument::Exploration(_)
        | ForgeDocument::TensorGraph(_) => Vec::new(),
    }
}

/// Whether the rule can refuse a value of `ty`: the type writes an object of no
/// schema, or names a document that may.
fn asks(ty: &WrittenType) -> bool {
    ty.json_object_inside().is_some()
        || !ty.record_aliases().is_empty()
        || !ty.union_aliases().is_empty()
}

/// The refusal of the object `held` where a value of `ty` stands at `element`.
fn refused(element: &str, ty: &WrittenType, held: &HeldJsonObject) -> GenerateError {
    let why = json_object_unlowered(&held.ty.to_string());
    GenerateError::unsupported(match &held.field {
        None => format!("{element}: {why}"),
        Some(field) => format!("{element}: `{ty}` holds the field '{field}' of {why}"),
    })
}

/// Refuse the first JSON object of no schema `parsed` holds in a place that holds
/// none, the records and unions its types name read relative to `base_dir`. A
/// document that writes none and names no record and no union asks nothing here,
/// and reads no import; an import that cannot be read names no record here, since
/// the import pass reports it.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    let positions = positions(parsed);
    if !positions.iter().any(|position| asks(&position.ty)) {
        return Ok(());
    }
    let scope = crate::forge::import_source::type_scope(&parsed.imports, base_dir);
    for position in positions {
        if let Some(held) = misplaced_json_object(&position.ty, position.stands, &scope) {
            return Err(Located::new(
                refused(&position.element, &position.ty, &held).into(),
                document,
                position.line,
                None,
            ));
        }
    }
    Ok(())
}

/// Refuse the first JSON object of no schema a statechart holds in a place that
/// holds none: a variable's type, and each record and union the statechart
/// imports, read in its own document's scope. A value the deployment supplies is
/// no value from an event, a variable or a restored state (A7), so its variable
/// holds none. `document` labels the refusals.
pub fn check_statechart(model: &SCXMLModel, document: &str) -> Result<(), Located<ForgeError>> {
    let variables: Vec<_> = model
        .variables
        .iter()
        .chain(
            model
                .states
                .values()
                .flat_map(|state| state.datamodel.iter()),
        )
        .filter_map(|variable| Some((variable, variable.value_type.as_ref()?)))
        .collect();
    // Only a schema with a field that is no one entry holds one at any depth.
    let composed = model.imported_records.values().any(|schema| {
        schema
            .fields
            .iter()
            .any(|field| field.sce_type.entry().is_err())
    });
    let written = variables
        .iter()
        .any(|(_, ty)| ty.json_object_inside().is_some());
    if !composed && !written {
        return Ok(());
    }
    let scope: TypeScope = crate::forge::value_path::statechart_scope(model);
    for (variable, ty) in variables {
        let stands = if variable.from_deployment {
            JsonObjectStands::Nowhere
        } else {
            JsonObjectStands::Held
        };
        if let Some(held) = misplaced_json_object(ty, stands, &scope) {
            let at = variable.value_type_spelling.as_ref();
            return Err(Located::new(
                refused(&format!("<data id=\"{}\">", variable.id), ty, &held).into(),
                document,
                at.map(|at| at.row()),
                at.map(|at| at.col()),
            ));
        }
    }
    for import in &model.forge_imports {
        let alias = import.alias.clone();
        let ty = match import.kind {
            ForgeKind::EventSchema => WrittenType::Record { alias },
            ForgeKind::Union => WrittenType::Union { alias },
            _ => continue,
        };
        if let Some(held) = misplaced_json_object(&ty, JsonObjectStands::Held, &scope) {
            return Err(Located::new(
                refused(&format!("<sce:import as=\"{}\">", import.alias), &ty, &held).into(),
                document,
                import.line,
                None,
            ));
        }
    }
    Ok(())
}
