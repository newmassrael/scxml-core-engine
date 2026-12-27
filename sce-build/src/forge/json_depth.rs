// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How deep the values of the types a document declares nest where a machine
//! reads them back as JSON, held to the depth every runtime reads a JSON text
//! to (docs/adr/0087, "Amendment (2026-12-25)").
//!
//! A runtime refuses a text that opens a container past [`MAX_DEPTH`] others,
//! whatever it is a text of. A type whose value nests past it would make a
//! machine that compiles and can never be delivered to, or one whose saved state
//! no restore reads, so such a type is refused when the document is read
//! (`validation/attribute-rule-violated`), by what it is and by how deep:
//!
//! - the record of an event schema ([`check`]), and each one a statechart
//!   imports or the build derives for it ([`check_statechart`]): a delivery
//!   carries it as the whole text;
//! - a variable of a statechart ([`check_statechart`]): a saved state holds it
//!   [`SAVED_WITHIN`] containers below its root;
//! - a record's description, which the runtime reads the record's CBOR by
//!   ([`crate::forge::payload_record::describe`], [`DESCRIBED_WITHIN`]).
//!
//! What no type decides is refused where a machine runs, before it is lost: a
//! tree of sessions running one inside another nests each child's state in its
//! parent's, to a depth only the run knows, and a save refuses the state that
//! would be read back by none (`sce_rust_runtime::saved_state::save`).

use std::path::Path;

use crate::forge::error::{ForgeError, Located, ValidationError};
use crate::forge::inductive::typed_positions;
use crate::forge::model::{ForgeDocument, ForgeKind, ParsedForge};
use crate::forge::value_type::{container_depth, saved_depth, TypeScope, ValueType};
use crate::model::SCXMLModel;

/// The most containers a JSON text nests that a runtime reads: the number the
/// Rust runtime's reader refuses by, written once beside the text it bounds
/// ([`sce_json_text::MAX_DEPTH`]).
pub const MAX_DEPTH: u32 = sce_json_text::MAX_DEPTH as u32;

/// The containers a variable stands in below the root of a saved state: the
/// session's object and its `variables`.
pub const SAVED_WITHIN: u32 = 2;

/// The most containers a record's description stands in where a runtime reads
/// it: the list of the cases of a journal read, and the case (docs/adr/0114,
/// D5).
pub const DESCRIBED_WITHIN: u32 = 2;

/// Where a type is written, as a refusal names it.
struct Written<'a> {
    element: String,
    attr: &'a str,
    value: String,
    at: (Option<u32>, Option<u32>),
}

/// Refuse the type `written` whose value nests `nests` containers where at most
/// `most` are read back, `read` saying from what.
fn held(
    written: Written<'_>,
    nests: u32,
    most: u32,
    read: &str,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    if nests <= most {
        return Ok(());
    }
    Err(Located::new(
        ValidationError::AttributeRuleViolated {
            element: written.element,
            attr: written.attr.to_string(),
            value: written.value,
            rule: format!(
                "a type whose value nests at most {most} containers; one of this type nests \
                 {nests}, and {read} is read to {MAX_DEPTH} levels of nesting on every runtime, so \
                 the value could not be read back"
            ),
        }
        .into(),
        document,
        written.at.0,
        written.at.1,
    ))
}

/// Refuse a field of the event schema `parsed` whose value nests so deep that no
/// runtime reads the event's data, whose object is one container around it. The
/// records and unions the fields name are read relative to `base_dir`. Asks
/// nothing of any other document: a union is as deep as the record of its
/// deepest case, which is an event schema of its own.
///
/// A type with no JSON form, and an import that cannot be read, are refused by
/// the rules that own them.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    if !matches!(parsed.document, ForgeDocument::EventSchema(_)) {
        return Ok(());
    }
    let fields = typed_positions(&parsed.document);
    let names = |ty: &ValueType| !ty.record_aliases().is_empty() || !ty.union_aliases().is_empty();
    let scope = if fields.iter().any(|(_, ty, _)| names(ty)) {
        crate::forge::import_source::type_scope(&parsed.imports, base_dir)
    } else {
        TypeScope::default()
    };
    for (element, ty, line) in fields {
        let Ok(nests) = container_depth(ty, &scope) else {
            continue;
        };
        let written = Written {
            element,
            attr: "sce:type",
            value: ty.to_string(),
            at: (line, None),
        };
        held(written, nests, MAX_DEPTH - 1, "an event's data", document)?;
    }
    Ok(())
}

/// Refuse a statechart that imports or derives a record no delivery of could be
/// read, or declares a variable no saved state of could be ([`MAX_DEPTH`]).
/// `document` labels the refusals.
pub fn check_statechart(model: &SCXMLModel, document: &str) -> Result<(), Located<ForgeError>> {
    let scope = crate::forge::value_path::statechart_scope(model);
    let imports = model
        .forge_imports
        .iter()
        .filter(|import| matches!(import.kind, ForgeKind::EventSchema | ForgeKind::Union));
    for import in imports.clone() {
        let Ok(nests) = crate::forge::lift::depth(&import.alias, &scope) else {
            continue;
        };
        let written = Written {
            element: format!("<sce:import as=\"{}\">", import.alias),
            attr: "src",
            value: import.src.clone(),
            at: (import.line, None),
        };
        held(written, nests, MAX_DEPTH, "an event's data", document)?;
    }
    // A record the build derived, for a completion or a page, of the ones the
    // document imports: it is written nowhere, so it is named by its alias.
    for alias in model.imported_records.keys() {
        if imports.clone().any(|import| import.alias == *alias) {
            continue;
        }
        let Ok(nests) = crate::forge::lift::depth(alias, &scope) else {
            continue;
        };
        let written = Written {
            element: format!("record:{alias}"),
            attr: "sce:type",
            value: String::new(),
            at: (None, None),
        };
        held(written, nests, MAX_DEPTH, "an event's data", document)?;
    }
    let variables = model.variables.iter().chain(
        model
            .states
            .values()
            .flat_map(|state| state.datamodel.iter()),
    );
    for var in variables {
        // A type that leaves a bound out is refused where its bound is asked.
        let Some(ty) = var.value_type.clone().and_then(|ty| ty.bounded().ok()) else {
            continue;
        };
        let Ok(nests) = saved_depth(&ty, &scope) else {
            continue;
        };
        let spelling = var.value_type_spelling.as_ref();
        let written = Written {
            element: format!("<data id=\"{}\">", var.id),
            attr: "sce:type",
            value: ty.to_string(),
            at: (spelling.map(|s| s.row()), spelling.map(|s| s.col())),
        };
        held(
            written,
            nests,
            MAX_DEPTH - SAVED_WITHIN,
            "a saved state",
            document,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;

    /// A type of `lists` lists, one inside another, as an attribute spells it.
    fn lists(lists: usize) -> String {
        format!(
            "{}uint8{}",
            "list&lt;".repeat(lists),
            "&gt;[1]".repeat(lists)
        )
    }

    /// An event schema named `name` that names `imports` and holds one field,
    /// `held`, of the type `ty`.
    fn schema(name: &str, imports: &str, ty: &str) -> String {
        format!(
            "{HEAD} sce:kind=\"event-schema\" name=\"{name}\" sce:event-name=\"{name}.sent\">\
             {imports}\n  <datamodel>\n    \
             <data id=\"held\" sce:type=\"{ty}\" sce:direction=\"in\"/>\n  </datamodel>\n\
             </scxml>\n"
        )
    }

    fn import(alias: &str) -> String {
        format!(
            "\n  <sce:import kind=\"event-schema\" src=\"{}.scxml\" as=\"{alias}\"/>",
            alias.to_lowercase()
        )
    }

    /// What [`check`] says of `document`, its imports read in `dir`.
    fn judged(document: &str, dir: &Path) -> Result<(), Located<ForgeError>> {
        let parsed = crate::forge::parser::parse_forge_with_imports(
            document,
            crate::document_source::DocumentLabel::symmetric("probe"),
        )
        .unwrap_or_else(|refused| panic!("the probe parses: {refused}\n{document}"))
        .expect("a forge document");
        check(&parsed, dir, "probe")
    }

    /// What a refusal names: the element, the attribute and how deep it nests.
    fn named(refused: &Located<ForgeError>) -> (&str, &str, &str) {
        let ForgeError::Validation(why) = &refused.error else {
            panic!("a validation error, got {:?}", refused.error);
        };
        let ValidationError::AttributeRuleViolated {
            element,
            attr,
            rule,
            ..
        } = &**why
        else {
            panic!("a rule of an attribute, got {why:?}");
        };
        (element.as_str(), attr.as_str(), rule.as_str())
    }

    /// The record of an event schema nests one container and its deepest
    /// field: at the bound it is admitted, and one container past it refused
    /// by the field, through a record of another document as well. Red if
    /// `check` counts the record's own object out, or reads no import.
    #[test]
    fn an_event_whose_data_no_runtime_would_read_is_refused_by_its_field() {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let deepest = MAX_DEPTH as usize - 1;
        judged(&schema("probe", "", &lists(deepest)), dir.path())
            .unwrap_or_else(|refused| panic!("a record at the bound: {refused}"));
        let past = schema("probe", "", &lists(deepest + 1));
        let refused = judged(&past, dir.path()).expect_err("one container past it");
        let (element, attr, rule) = named(&refused);
        assert_eq!((element, attr), ("field 'held'", "sce:type"));
        assert!(
            rule.contains("nests at most 63 containers; one of this type nests 64"),
            "{rule}"
        );
        assert!(refused.location.line.is_some(), "the row of the field");

        for (inner, admitted) in [(deepest - 1, true), (deepest, false)] {
            std::fs::write(
                dir.path().join("inner.scxml"),
                schema("inner", "", &lists(inner)),
            )
            .expect("write the record");
            let holding = schema("probe", &import("Inner"), "record:Inner");
            let judged = judged(&holding, dir.path());
            assert_eq!(judged.is_ok(), admitted, "{inner} lists: {judged:?}");
        }
    }

    /// A statechart is refused for an imported schema by its import, and for a
    /// variable by its declaration, which stands two containers inside a saved
    /// state and is held to as much less. Red if `check_statechart` skips
    /// either, or leaves out `SAVED_WITHIN`.
    #[test]
    fn a_statechart_reads_no_event_and_holds_no_variable_past_the_reader() {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let statechart = |imports: &str, data: &str| {
            let path = dir.path().join("probe.scxml");
            std::fs::write(
                &path,
                format!(
                    "{HEAD} initial=\"s\" datamodel=\"sce-static\" name=\"probe\">{imports}\n  \
                     <datamodel>\n    <data id=\"n\" sce:type=\"uint32\" expr=\"0\"/>{data}\n  \
                     </datamodel>\n  <state id=\"s\"/>\n</scxml>\n"
                ),
            )
            .expect("write the statechart");
            crate::parser::SCXMLParser::new().parse_file(path.to_str().expect("a utf-8 path"))
        };
        let held = |depth: u32| {
            let ty = lists(depth as usize);
            statechart("", &format!("\n    <data id=\"held\" sce:type=\"{ty}\"/>"))
        };
        let deepest = MAX_DEPTH - SAVED_WITHIN;
        held(deepest).unwrap_or_else(|refused| panic!("a variable at the bound: {refused}"));
        let refused = held(deepest + 1).expect_err("one container past it");
        let (element, attr, rule) = named(&refused);
        assert_eq!((element, attr), ("<data id=\"held\">", "sce:type"));
        assert!(
            rule.contains("nests at most 62 containers; one of this type nests 63")
                && rule.contains("a saved state"),
            "{rule}"
        );

        for (lists_held, admitted) in [(MAX_DEPTH - 1, true), (MAX_DEPTH, false)] {
            std::fs::write(
                dir.path().join("deep.scxml"),
                schema("deep", "", &lists(lists_held as usize)),
            )
            .expect("write the record");
            match statechart(&import("Deep"), "") {
                Ok(_) => assert!(admitted, "{lists_held} lists"),
                Err(refused) => {
                    assert!(!admitted, "{lists_held} lists: {refused}");
                    let (element, attr, rule) = named(&refused);
                    assert_eq!((element, attr), ("<sce:import as=\"Deep\">", "src"));
                    assert!(rule.contains("one of this type nests 65"), "{rule}");
                }
            }
        }
    }
}
