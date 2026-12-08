// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which lanes open a machine with an open value, `<data sce:from="open">`
//! (docs/adr/0206, D7), asked of a document before a lane renders anything of
//! it.
//!
//! An open value and every bound that names it are read and judged alike for
//! every lane, by the statechart's one parser and judge, so every lane agrees
//! on what is proved, checked, answered and refused (D5). The lanes that open
//! such a machine are one table,
//! [`crate::forge::codegen_matrix::OPEN_VALUE_BACKENDS`]; every other backend
//! refuses a statechart that declares an open value by name
//! (`generate/unsupported-feature`), naming the value and the lanes that serve
//! one, before it reads the document's imports or renders a line of it. The
//! lowering every target shares, the Interpreter's ecmascript among them,
//! refuses it the same way before it reads a variable
//! (`crate::forge::static_lowering::lower`).

use crate::forge::codegen_matrix::{language_wire_name, OPEN_VALUE_BACKENDS};
use crate::forge::error::GenerateError;
use crate::forge::model::ForgeDocument;
use crate::generator::Language;

/// The record that says which lanes open a machine with an open value
/// (docs/adr/0206, D7).
pub const OPEN_VALUE_LANES: &str = "docs/adr/0206, D7";

/// The first open value `model` declares, in document order. An open value
/// stands in the document's own datamodel alone (D1), so no state's is asked.
pub fn first_in_statechart(model: &crate::model::SCXMLModel) -> Option<&crate::model::Variable> {
    model.variables.iter().find(|variable| variable.from_open)
}

/// The refusal of `doc` by `lang`, a backend that opens no machine with an
/// open value, naming the first one the statechart declares and the lanes that
/// open one. `None` for a document that declares none, and on a backend that
/// opens one.
pub fn refusal(doc: &ForgeDocument, lang: Language) -> Option<GenerateError> {
    let ForgeDocument::Statechart(model) = doc else {
        return None;
    };
    refusal_in_statechart(model, lang)
}

/// [`refusal`] of a statechart read as its model, placed on the declaration
/// of the open value: what the gate a backend asks before it reads anything
/// of the model returns first
/// (`crate::generator::reject_static_datamodel_in_unsupported_lang`), so a
/// backend names the value it cannot be handed before a type the value
/// bounds.
pub fn refusal_in_statechart(
    model: &crate::model::SCXMLModel,
    lang: Language,
) -> Option<GenerateError> {
    if OPEN_VALUE_BACKENDS.contains(&lang) {
        return None;
    }
    let value = first_in_statechart(model)?;
    Some(GenerateError::unsupported_at(
        format!(
            "{} '{}': <data id=\"{}\" sce:from=\"open\">: {}",
            crate::forge::model::ForgeKind::Statechart,
            model.name,
            value.id,
            unserved(&format!("the {} backend", language_wire_name(lang)))
        ),
        value.source_location.clone(),
    ))
}

/// The sentence of the refusal of an open value by `lane` (`the kotlin
/// backend`): the lanes that open a machine with one are the ones
/// [`OPEN_VALUE_BACKENDS`] lists, named here from that one table.
pub fn unserved(lane: &str) -> String {
    let served: Vec<&str> = OPEN_VALUE_BACKENDS
        .iter()
        .map(|lang| language_wire_name(*lang))
        .collect();
    let served = if served.is_empty() {
        "none yet".to_string()
    } else {
        served.join(", ")
    };
    format!(
        "an open value is given by whoever opens the machine, with the storage the bounds \
         that name it hold, and {lane} generates no constructor that takes one; the lanes \
         that do are {served} ({OPEN_VALUE_LANES})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statechart(open: bool) -> ForgeDocument {
        let mut model = crate::model::SCXMLModel {
            name: "Opened".to_string(),
            ..Default::default()
        };
        model.variables.push(crate::model::Variable {
            id: "room".to_string(),
            from_open: open,
            ..Default::default()
        });
        ForgeDocument::Statechart(Box::new(model))
    }

    /// Every backend not in the table refuses a statechart that declares an
    /// open value, by its id and with the record that lists the lanes; one
    /// that declares none is refused by none.
    #[test]
    fn every_lane_outside_the_table_refuses_an_open_value_by_name() {
        let opened = statechart(true);
        let plain = statechart(false);
        for lang in Language::ALL {
            assert!(refusal(&plain, *lang).is_none(), "{lang:?}");
            let refused = refusal(&opened, *lang);
            if OPEN_VALUE_BACKENDS.contains(lang) {
                assert!(refused.is_none(), "{lang:?}");
                continue;
            }
            let message = refused
                .expect("a lane outside the table refuses")
                .to_string();
            assert!(
                message.contains("<data id=\"room\" sce:from=\"open\">")
                    && message.contains(OPEN_VALUE_LANES)
                    && message.contains(language_wire_name(*lang)),
                "{message}"
            );
        }
    }
}
