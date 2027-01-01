// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which lanes serve a JSON object of no schema, `json_object[B, depth D,
//! members K]` (docs/adr/0163, "Amendment (2026-12-25)", A5), asked of a
//! document before a lane renders anything of it.
//!
//! The type is one of the one grammar, read and judged alike on every lane
//! ([`crate::forge::value_type::JsonObjectType`]). The lanes that serve it are
//! one table, [`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`]; every other
//! backend refuses a document that holds one by name
//! (`generate/unsupported-feature`), naming the place, the type and the lanes
//! that serve it ([`crate::forge::value_type::json_object_unserved`]), before it
//! renders a line of it. The lowering every target shares, the Interpreter's
//! among them, refuses a statechart the same way before it reads a variable
//! (`crate::forge::static_lowering::lower`).
//!
//! A statechart holds one where a variable's type, a record it imports or the
//! record of a case of a union it imports does, and serves it under the data
//! model `sce-static` alone: every other keeps its values in a script engine,
//! whose numbers are doubles, so a value would be another once the machine had
//! read it.

use crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS;
use crate::forge::error::{GenerateError, SourceLocation};
use crate::forge::model::ForgeDocument;
use crate::forge::value_type::{
    json_object_unserved, json_object_unserved_on, record_held_json_object, JsonObjectType,
    ScopedUnion, ValueType,
};
use crate::language::Language;
use crate::model::{Datamodel, SCXMLModel};

/// A JSON object of no schema a document holds.
#[derive(Debug, Clone)]
pub struct JsonObjectSite {
    /// The place that holds it, as a refusal names it (`the field 'extra'`).
    pub place: String,
    /// Its type.
    pub ty: JsonObjectType,
    /// Where the place is written, where the model keeps it.
    pub at: Option<SourceLocation>,
}

/// The first JSON object of no schema `doc` writes a type of, at any depth of
/// that type, in document order; `None` for a document that writes none. A
/// record or a union a type names is judged in its own document, and in a
/// statechart, which holds one by importing it.
pub fn first_in(doc: &ForgeDocument) -> Option<JsonObjectSite> {
    let site = |place: String, ty: &ValueType| {
        ty.json_object_inside().map(|object| JsonObjectSite {
            place,
            ty: object.clone(),
            at: None,
        })
    };
    match doc {
        ForgeDocument::EventSchema(schema) => schema
            .fields
            .iter()
            .find_map(|field| site(format!("the field '{}'", field.id), &field.sce_type)),
        ForgeDocument::Statechart(model) => first_in_statechart(model),
        // A place of every other kind holds none on any lane
        // ([`crate::forge::json_object_positions`]).
        ForgeDocument::Transform(_)
        | ForgeDocument::Lookup(_)
        | ForgeDocument::Condition(_)
        | ForgeDocument::Codec(_)
        | ForgeDocument::Validator(_)
        | ForgeDocument::Procedure(_)
        | ForgeDocument::Filter(_)
        | ForgeDocument::Interpolation(_)
        | ForgeDocument::Timer(_)
        | ForgeDocument::Observer(_)
        | ForgeDocument::Algorithm(_)
        | ForgeDocument::Link(_)
        | ForgeDocument::BufferPool(_)
        | ForgeDocument::Worker(_)
        | ForgeDocument::BoundedCollection(_)
        | ForgeDocument::Enum(_)
        | ForgeDocument::Queue(_)
        | ForgeDocument::FeatureModel(_)
        | ForgeDocument::BroadcastLog(_)
        | ForgeDocument::TextTemplate(_)
        | ForgeDocument::Union(_)
        | ForgeDocument::TestTemplate(_)
        | ForgeDocument::TestPortType(_)
        | ForgeDocument::TestConfiguration(_)
        | ForgeDocument::TestCase(_)
        | ForgeDocument::TestSuite(_)
        | ForgeDocument::Properties(_)
        | ForgeDocument::Exploration(_)
        | ForgeDocument::View(_)
        | ForgeDocument::Inductive(_)
        | ForgeDocument::Seam(_)
        | ForgeDocument::TensorGraph(_)
        | ForgeDocument::MessageCatalog(_) => None,
    }
}

/// The first JSON object of no schema a statechart holds: one a variable of the
/// document's, or then of a state's, writes, then one a record it imports holds
/// at any depth, in the order of the records' aliases, and then one the record of
/// a case of a union it imports holds, in the order of the unions'.
pub fn first_in_statechart(model: &SCXMLModel) -> Option<JsonObjectSite> {
    let variables = model.variables.iter().chain(
        model
            .states
            .values()
            .flat_map(|state| state.datamodel.iter()),
    );
    for variable in variables {
        let held = variable
            .value_type
            .as_ref()
            .and_then(|ty| ty.json_object_inside());
        if let Some(object) = held {
            return Some(JsonObjectSite {
                place: format!("<data id=\"{}\">", variable.id),
                ty: object.clone(),
                at: variable.source_location.clone(),
            });
        }
    }
    // Only a schema with a field that is no one entry holds one at any depth.
    let composed = model.imported_records.values().any(|schema| {
        schema
            .fields
            .iter()
            .any(|field| field.sce_type.entry().is_err())
    });
    if !composed && model.imported_type_scope.unions.is_empty() {
        return None;
    }
    let scope = crate::forge::value_path::statechart_scope(model);
    let in_a_record = model.imported_records.keys().find_map(|alias| {
        let held = record_held_json_object(alias, &scope)?;
        Some(JsonObjectSite {
            place: format!(
                "the field '{}' of record:{alias}",
                held.field.unwrap_or_default()
            ),
            ty: held.ty,
            at: None,
        })
    });
    in_a_record.or_else(|| {
        scope
            .unions
            .iter()
            .find_map(|(alias, union)| first_in_a_case(alias, union))
    })
}

/// The first JSON object of no schema the record of a case of `union` holds,
/// which a statechart imports as `alias`: the field that holds it, so a refusal
/// is of the type where it is written and not of the union.
fn first_in_a_case(alias: &str, union: &ScopedUnion) -> Option<JsonObjectSite> {
    union.cases.iter().find_map(|case| {
        let record = case.record.as_deref()?;
        let held = record_held_json_object(record, &union.scope)?;
        Some(JsonObjectSite {
            place: format!(
                "the field '{}' of record:{record}, the case '{}' of union:{alias}",
                held.field.unwrap_or_default(),
                case.variant.name
            ),
            ty: held.ty,
            at: None,
        })
    })
}

/// The refusal of `doc` by `lang`, naming the first JSON object of no schema the
/// document holds, or `None`: for a document that holds none, and on a backend
/// that serves one.
pub fn refusal(doc: &ForgeDocument, lang: Language) -> Option<GenerateError> {
    if let ForgeDocument::Statechart(model) = doc {
        return refusal_in_statechart(model, lang);
    }
    if JSON_OBJECT_BACKENDS.contains(&lang) {
        return None;
    }
    let site = first_in(doc)?;
    Some(refused(
        &format!("{} '{}'", doc.kind(), doc.name()),
        &site,
        &json_object_unserved_on(&site.ty.to_string(), lang),
    ))
}

/// [`refusal`] of a statechart read as its model: by a backend that serves no
/// such value, and by every backend where the document's data model is not
/// `sce-static`.
pub fn refusal_in_statechart(model: &SCXMLModel, lang: Language) -> Option<GenerateError> {
    let serves = JSON_OBJECT_BACKENDS.contains(&lang);
    let typed = model.datamodel == Datamodel::SceStatic;
    if serves && typed {
        return None;
    }
    let site = first_in_statechart(model)?;
    let ty = site.ty.to_string();
    let why = if serves {
        json_object_unserved(
            &ty,
            &format!(
                "a statechart of the data model '{}', which holds no number but a double,",
                model.datamodel.as_str()
            ),
        )
    } else {
        json_object_unserved_on(&ty, lang)
    };
    let document = format!(
        "{} '{}'",
        crate::forge::model::ForgeKind::Statechart,
        model.name
    );
    Some(refused(&document, &site, &why))
}

/// The refusal of `document` for `site`, `why` its reason.
fn refused(document: &str, site: &JsonObjectSite, why: &str) -> GenerateError {
    GenerateError::unsupported_at(
        format!("{document}: {}: {why}", site.place),
        site.at.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::codegen_matrix::language_wire_name;
    use crate::forge::model::{AlgorithmValueType, EventSchemaModel};
    use crate::forge::value_type::{
        ScopedCase, ScopedRecord, ScopedVariant, WrittenType, JSON_OBJECT,
    };

    const OBJECT: &str = "json_object[16, depth 2, members 3]";

    fn written(text: &str) -> AlgorithmValueType {
        WrittenType::read(text).expect(text)
    }

    /// A statechart that imports the union `Fact`, whose one case holds a record
    /// with one field of `field`, and no record.
    fn of_a_union(field: &str) -> ForgeDocument {
        let mut model = SCXMLModel {
            name: "Reader".to_string(),
            datamodel: Datamodel::SceStatic,
            ..Default::default()
        };
        let mut union = ScopedUnion {
            identity: "fact".to_string(),
            name: "fact".to_string(),
            tag: "kind".to_string(),
            tag_enum: "Kind".to_string(),
            cases: vec![ScopedCase {
                variant: ScopedVariant {
                    name: "changed".to_string(),
                    value: 0,
                },
                record: Some("Item".to_string()),
            }],
            ..Default::default()
        };
        union.scope.records.insert(
            "Item".to_string(),
            ScopedRecord {
                identity: "item".to_string(),
                name: "item".to_string(),
                fields: vec![("extra".to_string(), written(field).bounded().expect(field))],
                ..Default::default()
            },
        );
        model
            .imported_type_scope
            .unions
            .insert("Fact".to_string(), union);
        ForgeDocument::Statechart(Box::new(model))
    }

    /// A statechart whose one variable is of `variable` and whose one imported
    /// record holds one field of `field`.
    fn statechart(variable: &str, field: &str, datamodel: Datamodel) -> ForgeDocument {
        let mut model = SCXMLModel {
            name: "Keeper".to_string(),
            datamodel,
            ..Default::default()
        };
        model.variables.push(crate::model::Variable {
            id: "kept".to_string(),
            value_type: Some(written(variable)),
            ..Default::default()
        });
        model.imported_records.insert(
            "Item".to_string(),
            EventSchemaModel {
                name: "item".to_string(),
                event_name: "item.changed".to_string(),
                fields: vec![crate::forge::journal::derived_field(
                    "extra",
                    written(field).bounded().expect(field),
                )],
                payload_none: false,
                datamodel_markers: Vec::new(),
                revision: None,
                source_location: None,
            },
        );
        ForgeDocument::Statechart(Box::new(model))
    }

    /// Every backend outside the table refuses a statechart that holds one in a
    /// variable, in a record it imports or in the record of a case of a union it
    /// imports, by the place, the type and the lanes that serve it, and one that
    /// holds none is refused by none.
    #[test]
    fn every_lane_outside_the_table_refuses_a_json_object_by_name() {
        let plain = statechart("uint8", "string[8]", Datamodel::SceStatic);
        let held = [
            (
                statechart(
                    &format!("optional<{OBJECT}>"),
                    "uint8",
                    Datamodel::SceStatic,
                ),
                "<data id=\"kept\">",
            ),
            (
                statechart("uint8", OBJECT, Datamodel::SceStatic),
                "the field 'extra' of record:Item",
            ),
            (
                of_a_union(&format!("optional<{OBJECT}>")),
                "the field 'extra' of record:Item, the case 'changed' of union:Fact",
            ),
        ];
        for lang in Language::ALL {
            assert!(refusal(&plain, *lang).is_none(), "{lang:?}");
            assert!(refusal(&of_a_union("uint8"), *lang).is_none(), "{lang:?}");
            for (document, place) in &held {
                let refused = refusal(document, *lang);
                if JSON_OBJECT_BACKENDS.contains(lang) {
                    assert!(refused.is_none(), "{lang:?}: {refused:?}");
                    continue;
                }
                let message = refused
                    .expect("a lane outside the table refuses")
                    .to_string();
                assert!(
                    message.contains(place)
                        && message.contains(OBJECT)
                        && message.contains(language_wire_name(*lang))
                        && message.contains(JSON_OBJECT),
                    "{message}"
                );
            }
        }
    }

    /// No backend serves one to a statechart whose values a script engine holds.
    #[test]
    fn a_script_engine_holds_no_json_object_on_any_lane() {
        for datamodel in [Datamodel::EcmaScript, Datamodel::Null] {
            let document = statechart("uint8", OBJECT, datamodel);
            for lang in Language::ALL {
                let message = refusal(&document, *lang)
                    .expect("a script engine holds a number as a double")
                    .to_string();
                assert!(message.contains(OBJECT), "{message}");
                if JSON_OBJECT_BACKENDS.contains(lang) {
                    assert!(message.contains(datamodel.as_str()), "{message}");
                }
            }
        }
    }
}
