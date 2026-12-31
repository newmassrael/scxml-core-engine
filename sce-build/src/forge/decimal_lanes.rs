// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which lanes serve a decimal, `decimal(P, S)` (docs/adr/0162, D12), asked of
//! a document before a lane renders anything of it.
//!
//! A decimal is a type of the one grammar, read and judged alike on every lane
//! ([`crate::forge::value_type::DecimalType`]). The lanes that serve it are one
//! table, [`crate::forge::codegen_matrix::DECIMAL_BACKENDS`]; every other
//! backend refuses a document that declares one by name
//! (`generate/unsupported-feature`), naming the place, the type and the lanes
//! that serve it ([`crate::forge::value_type::decimal_unserved_on`]), before
//! it reads the document's imports or renders a line of it. A lane that serves
//! a decimal lowers it place by place, as that record's order of work lands
//! each, and refuses by name, naming that order of work
//! ([`crate::forge::value_type::decimal_unlowered`]), a document that holds
//! one in a place it does not lower yet.

use crate::forge::codegen_matrix::DECIMAL_BACKENDS;
use crate::forge::error::GenerateError;
use crate::forge::model::ForgeDocument;
use crate::forge::value_type::{decimal_unlowered, decimal_unserved_on, DecimalType};
use crate::language::Language;

/// A decimal a document declares: the place that declares it, as a refusal
/// names it (`the field 'amount'`), and its type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecimalSite {
    pub place: String,
    pub decimal: DecimalType,
}

/// The first decimal `doc` declares, at any depth of a type it writes, in
/// document order: a field of an event schema, an entry of a CBOR codec, a
/// parameter, a local, the return or a constant of an algorithm, the type or a
/// parameter of a test template, a module parameter of a test suite, or a variable of a
/// statechart. `None` for a document that declares none. A record or a union a
/// type names declares its own decimals in its own document, which is judged
/// where it is generated.
pub fn first_in(doc: &ForgeDocument) -> Option<DecimalSite> {
    let site = |place: String, decimal: Option<DecimalType>| {
        decimal.map(|decimal| DecimalSite { place, decimal })
    };
    match doc {
        ForgeDocument::EventSchema(schema) => schema.fields.iter().find_map(|field| {
            site(
                format!("the field '{}'", field.id),
                field.sce_type.decimal_inside(),
            )
        }),
        ForgeDocument::Codec(codec) => codec.cbor_entries.iter().find_map(|entry| {
            site(
                format!("the entry '{}'", entry.id),
                entry.sce_type.decimal_inside(),
            )
        }),
        ForgeDocument::Algorithm(algorithm) => first_in_algorithm(algorithm),
        ForgeDocument::TestTemplate(template) => site(
            "the template's type".to_string(),
            template.template_type.decimal_inside(),
        )
        .or_else(|| {
            template.parameters.iter().find_map(|parameter| {
                site(
                    format!("the parameter '{}'", parameter.id),
                    parameter.parameter_type.decimal_inside(),
                )
            })
        }),
        ForgeDocument::TestSuite(suite) => suite.module_parameters.iter().find_map(|parameter| {
            site(
                format!("the module parameter '{}'", parameter.id),
                parameter.parameter_type.decimal_inside(),
            )
        }),
        ForgeDocument::Statechart(model) => first_in_statechart(model),
        // Every other kind writes its values in the scalar types of its own
        // fields, none of which is a decimal.
        _ => None,
    }
}

/// The first decimal `algorithm` declares: a parameter's, a local's, its return's
/// or a constant's, in that order.
pub fn first_in_algorithm(algorithm: &crate::forge::model::AlgorithmModel) -> Option<DecimalSite> {
    use crate::forge::model::AlgorithmConstType;
    let Some((name, ty)) = algorithm.first_decimal() else {
        return algorithm.consts.iter().find_map(|c| match c.sce_type {
            AlgorithmConstType::Decimal { decimal } => Some(DecimalSite {
                place: format!("the constant '{}'", c.name),
                decimal,
            }),
            AlgorithmConstType::Scalar(_) | AlgorithmConstType::Array { .. } => None,
        });
    };
    Some(DecimalSite {
        place: if name == "return" {
            "the return".to_string()
        } else {
            format!("'{name}'")
        },
        decimal: ty.decimal_inside()?,
    })
}

/// The first decimal a statechart's variables declare, the document's and then
/// each state's, as `<data id="…">`.
pub fn first_in_statechart(model: &crate::model::SCXMLModel) -> Option<DecimalSite> {
    model
        .variables
        .iter()
        .chain(
            model
                .states
                .values()
                .flat_map(|state| state.datamodel.iter()),
        )
        .find_map(|variable| {
            let decimal = variable.value_type.as_ref()?.decimal_inside()?;
            Some(DecimalSite {
                place: format!("<data id=\"{}\">", variable.id),
                decimal,
            })
        })
}

/// Whether a lane that serves a decimal lowers one in the places of `doc`: a
/// parameter, a local and the return of an algorithm, and a variable of a
/// statechart, each a decimal or an optional one, a constant of an algorithm,
/// and a field of an event schema and an entry of a CBOR codec, at any depth of
/// its type. A place of an
/// algorithm or of a statechart that holds a decimal inside another type is
/// refused by name where its type is read as a slot's
/// ([`crate::forge::value_type::Composition`]). A document of another kind
/// waits for its step of the order of work.
fn is_lowered(doc: &ForgeDocument) -> bool {
    matches!(
        doc,
        ForgeDocument::Algorithm(_)
            | ForgeDocument::Statechart(_)
            | ForgeDocument::EventSchema(_)
            | ForgeDocument::Codec(_)
    )
}

/// The refusal of `doc` by `lang`, naming the first decimal the document
/// declares: on a backend that serves no decimal, with the lanes that serve
/// one; on a backend that serves one, with the order of work that lowers it
/// place by place, where the document's places are not lowered yet
/// ([`is_lowered`]). `None` for a document that declares no decimal, and for one
/// whose places `lang` lowers.
pub fn refusal(doc: &ForgeDocument, lang: Language) -> Option<GenerateError> {
    let site = first_in(doc)?;
    let ty = site.decimal.to_string();
    let serves = DECIMAL_BACKENDS.contains(&lang);
    if serves && is_lowered(doc) {
        return None;
    }
    let why = if serves {
        decimal_unlowered(&ty)
    } else {
        decimal_unserved_on(&ty, lang)
    };
    Some(GenerateError::unsupported(format!(
        "{} '{}': {}: {why}",
        doc.kind(),
        doc.name(),
        site.place
    )))
}
