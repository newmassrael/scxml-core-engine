// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The analysis of a statechart, handed what its generator adds beside the
//! templates.
//!
//! [`crate::analyzer`] says what a machine is made of, and one of its questions
//! is which variables have a reader: a reader may take no name the generated
//! type already has ([`crate::reader_names`]). Some of those names no template
//! shows, because a printer spells them for a member it builds from the document
//! (a native action's interface, the typed payload channel, a typed host-run
//! invoke's interface). The analysis names no printer and is handed the answer;
//! here it is handed the generator's own, which is what every route that
//! generates or judges a document runs.

use std::collections::BTreeSet;

use crate::analyzer;
use crate::forge::error::{ForgeError, Located};
use crate::language::Language;
use crate::model::SCXMLModel;
use crate::reader_names::rendered_members;

/// Run the full analysis pipeline on a parsed model
/// ([`analyzer::analyze_with`]).
pub fn analyze(model: &mut SCXMLModel, scxml_path: &str) {
    analyzer::analyze_with(model, scxml_path, &emitted_members);
}

/// Check if model can be statically code-generated
/// ([`analyzer::can_generate_static_with`]).
pub fn can_generate_static(
    model: &SCXMLModel,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    analyzer::can_generate_static_with(model, diag_label, &emitted_members)
}

/// Whether the generator can generate every child `model` carries
/// ([`analyzer::can_generate_carried_children_with`]).
pub fn can_generate_carried_children(model: &SCXMLModel) -> Result<(), Located<ForgeError>> {
    analyzer::can_generate_carried_children_with(model, &emitted_members)
}

/// The members `language`'s generator defines for `model` beside its
/// templates ([`crate::generator::emitted_beside_templates`]), read the way
/// [`rendered_members`] reads a generated file.
///
/// [`crate::reader_names::reserved`] reads the templates, and cannot see a
/// member spelled in Rust — the typed payload channel's, a native action
/// interface's, a typed host-run invoke's. Those are built from the document, so
/// they are reserved for the document rather than for every machine.
pub fn emitted_members(language: Language, model: &SCXMLModel) -> BTreeSet<String> {
    let code = crate::generator::emitted_beside_templates(model, language);
    rendered_members(language, &code, &format!("{}_", model.name))
}
