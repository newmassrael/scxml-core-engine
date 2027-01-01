// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a JSON object of no schema, `json_object[B, depth D, members K]`, may
//! stand (docs/adr/0163, "Amendment (2026-12-25)", A1): the rule of it that needs
//! the documents a document imports.
//!
//! A field of an event schema and a variable of a statechart hold one, and an
//! optional of either. A record that holds such a field may itself be a field, a
//! variable, an optional, an element of a list, the value of a map, or the record of
//! a case of a union, which stands where the union does. A row of a table of a view
//! and a row of its result may be one too: a table is a map a statechart holds, or
//! the rows a store does. A parameter of a view is one whose members a read asks for
//! (docs/adr/0194, the amendment of 2026-12-31, B1). Every other place refuses the
//! type by name (`generate/unsupported-feature`,
//! [`crate::forge::value_type::json_object_unlowered`]), and refuses every record
//! that holds one, whatever lane reads the document: a list's own element, the key
//! of a map or a set, a map's own value, a member of an inductive document, with the
//! record of each case of one that is a union, the entry of a CBOR codec, a rule
//! of a text codec, a test profile's type and parameters, a seam's types, and an
//! algorithm's parameters, locals and return. A record a
//! change of the page of an operation of a seam that pulls may be is written into
//! the page and read by no type of the seam, so it stands where a case of a union
//! does (docs/adr/0243, D2).
//!
//! The rule is read off a type and where it stands
//! ([`crate::forge::value_type::misplaced_json_object`]); this module says where
//! each type a document writes stands. A forge document is judged where it is
//! generated and where another imports it ([`check`]), and a statechart where its
//! imports are read ([`check_statechart`]).

use std::path::Path;

use crate::forge::algorithm_types::record_locals;
use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::inductive::typed_positions;
use crate::forge::model::{
    ForgeDocument, ForgeImport, ForgeKind, MemberBody, ParsedForge, SeamModel,
};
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

/// Whether `ty` is a record a change of the page of an operation of `seam` that
/// pulls may be (docs/adr/0243, D2).
fn in_a_page(seam: &SeamModel, ty: &WrittenType) -> bool {
    let WrittenType::Record { alias } = ty else {
        return false;
    };
    seam.operations
        .iter()
        .filter_map(|operation| operation.pull.as_ref())
        .any(|pull| pull.page.contains(alias))
}

/// Whether `ty` is a record named by its alias, or a list of one: the types
/// of an algorithm's parameter that hold a record without writing its fields.
fn holds_by_record_name(ty: &WrittenType) -> bool {
    match ty {
        WrittenType::Record { .. } => true,
        WrittenType::List { elem, .. } => matches!(**elem, WrittenType::Record { .. }),
        WrittenType::Scalar(_)
        | WrittenType::Text { .. }
        | WrittenType::Regexp { .. }
        | WrittenType::Bytes { .. }
        | WrittenType::Optional { .. }
        | WrittenType::Union { .. }
        | WrittenType::Map { .. }
        | WrittenType::Set { .. }
        | WrittenType::Decimal(_)
        | WrittenType::Param { .. }
        | WrittenType::JsonObject(_)
        | WrittenType::Inductive { .. } => false,
    }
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
        ForgeDocument::TestTemplate(_) => typed(JsonObjectStands::Nowhere).collect(),
        // A member of an inductive document is a value of a recursive type, a
        // union among them, and no place of one holds the object. A case names a
        // member, whose fields are positions of their own, or a record the
        // document imports.
        ForgeDocument::Inductive(inductive) => typed(JsonObjectStands::Nowhere)
            .chain(inductive.members.iter().flat_map(|member| {
                match &member.body {
                    MemberBody::Record { .. } => &[][..],
                    MemberBody::Union(union) => &union.cases[..],
                }
                .iter()
                .filter_map(move |case| {
                    Some(Position::of_record(
                        format!(
                            "<sce:case variant=\"{}\"> of the member '{}'",
                            case.variant, member.name
                        ),
                        case.record.as_deref()?,
                        case.source_line,
                    ))
                })
            }))
            .collect(),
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
            .chain(port.map_parameters.iter().map(|parameter| {
                Position::nowhere(
                    format!("map parameter '{}'", parameter.id),
                    parameter.parameter_type.written(),
                    parameter.source_line,
                )
            }))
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
        // An algorithm holds a record that holds one where it reads it and
        // builds none: as a parameter, of the record or of a list of it (the
        // amendment of 2027-01-01). Its locals, its return and every map hold
        // none, and no parameter is the object itself, which no expression of
        // an algorithm reads. An import names a record by itself, which holds
        // nothing until a type writes it; a union's case is a union's own.
        ForgeDocument::Algorithm(algorithm) => {
            let params = algorithm.signature.params.len();
            // A record local is a local too, which the types declared do not
            // name by a type of their own.
            let record_locals =
                record_locals(&algorithm.body)
                    .into_iter()
                    .map(|(name, alias, _)| {
                        Position::of_record(format!("<sce:var name=\"{name}\">"), alias, None)
                    });
            algorithm
                .declared_types()
                .into_iter()
                .enumerate()
                .map(|(at, (element, ty))| {
                    let stands = if at < params && holds_by_record_name(ty) {
                        JsonObjectStands::Held
                    } else {
                        JsonObjectStands::Nowhere
                    };
                    Position {
                        element,
                        ty: ty.clone(),
                        stands,
                        line: None,
                    }
                })
                .chain(record_locals)
                .chain(imported(&parsed.imports).map(|mut position| {
                    if matches!(position.ty, WrittenType::Record { .. }) {
                        position.stands = JsonObjectStands::Held;
                    }
                    position
                }))
                .collect()
        }
        ForgeDocument::Seam(seam) => seam
            .value_types()
            .into_iter()
            .map(|ty| Position::nowhere(format!("seam '{}'", seam.name), ty.written(), None))
            .chain(imported(&parsed.imports).map(|mut position| {
                // A record an operation answers as well is held to that place
                // by the operation's result, above.
                if in_a_page(seam, &position.ty) {
                    position.stands = JsonObjectStands::Held;
                }
                position
            }))
            .collect(),
        ForgeDocument::View(view) => view
            .params
            .iter()
            // What a read asks a column by it is judged where the plan is built
            // (`crate::forge::view`), as what a query does with a column is.
            .map(|param| Position {
                element: format!("<sce:param name=\"{}\">", param.name),
                ty: param.ty.written(),
                stands: JsonObjectStands::Held,
                line: param.line,
            })
            .chain(view.tables.iter().filter_map(|table| match &table.source {
                crate::forge::model::ViewTableSource::Type(ty) => Some(Position {
                    element: format!("<sce:table name=\"{}\">", table.name),
                    ty: ty.written(),
                    stands: JsonObjectStands::Held,
                    line: table.line,
                }),
                crate::forge::model::ViewTableSource::View(_) => None,
            }))
            // What a query does with a column of the type is judged where the
            // plan is built (`crate::forge::view`): it carries one whole, and
            // orders by none.
            .chain(imported(&parsed.imports).map(|position| Position {
                stands: JsonObjectStands::Held,
                ..position
            }))
            .collect(),
        // The record of a union's case stands where the union does, which is
        // judged at each place a document writes the union's type.
        ForgeDocument::Union(_) => Vec::new(),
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
        | ForgeDocument::TensorGraph(_)
        | ForgeDocument::MessageCatalog(_) => Vec::new(),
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
    if !composed && !written && model.imported_type_scope.unions.is_empty() {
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
