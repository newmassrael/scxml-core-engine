// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A unit a backend writes names only units that backend writes.
//!
//! `sce-codegen generate` writes the unit of the one document it is given, and that
//! unit names the units of the documents it imports: the record of an event schema, the
//! function of an algorithm, the configuration a test case runs. A backend that refuses
//! one of those writes no such unit, so a unit that names it is one no build can
//! compile, and the document is refused as well, for the same reason. The backends are
//! the generator's own list and the documents are every fixture and every standard
//! document, so a document or a backend that joins is held to the rule the day it joins.
//!
//! # What was wrong
//!
//! A backend that serves no JSON object of no schema refused the event schema that
//! holds one, and accepted a union a case of which holds that schema's record, so the
//! Swift package compiled an enum over a type no file declares. A backend that reads no
//! byte of a text refused the algorithm that reads one, and accepted each that calls it.
//!
//! # What is not asked, and why
//!
//! * A document no backend can write because it is wrong itself is no answer of a
//!   backend: what a backend declines leaves through the status 7
//!   (SCE_ERROR_CONTRACT.md §6), and the rest is told where the document is generated.
//! * A statechart that imports an event schema, a union or an enum declares the types
//!   it holds of them itself (docs/adr/0086), so its unit names none of theirs. The
//!   algorithms it calls are named, and asked.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sce_build::forge::import_source::{imported_src, Imported};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::type_param;
use sce_build::generator::Language;
use sce_build::import_closure::{walk, Role, Unit, UnitKind, WalkOptions};
use sce_build::{CompileError, ForgeCompileOptions};

/// The exit status of a document the backend declines (SCE_ERROR_CONTRACT.md §6).
const DECLINED: i32 = 7;

/// Why `language` writes no unit of the document at `path`, or `None` where it
/// writes one.
fn refusal(path: &Path, kind: UnitKind, language: Language) -> Option<CompileError> {
    let options = ForgeCompileOptions {
        // Go names every import by its module path.
        go_module_prefix: matches!(language, Language::Go)
            .then(|| "example.com/consumer/generated".to_string()),
        ..Default::default()
    };
    match kind {
        UnitKind::Forge => sce_build::compile_forge_file(path, language, &[], &options).err(),
        UnitKind::Statechart => {
            let templates = sce_build::locate_template_dir_for(language)
                .unwrap_or_else(|_| panic!("the templates of {}", language.canonical_name()));
            sce_build::compile_scxml_with_imports(
                &[path],
                &[],
                &templates,
                language,
                &options,
                None,
            )
            .err()
        }
    }
}

/// Why `language` declines the document of `unit`, the instance its arguments make
/// where an import passes any, or `None` where it does not.
fn declined(unit: &Unit, language: Language) -> Option<String> {
    let _arguments = unit
        .instance
        .as_ref()
        .map(|instance| type_param::scope(&instance.arguments));
    refusal(Path::new(&unit.document), unit.kind, language)
        .filter(|refused| refused.error.exit_code() == DECLINED)
        .map(|refused| refused.to_string())
}

/// Whether the unit of a document of `kind` names `unit`, which its imports reach.
fn is_named(kind: UnitKind, unit: &Unit) -> bool {
    if kind == UnitKind::Forge || unit.kind == UnitKind::Statechart {
        return true;
    }
    let arguments = unit
        .instance
        .as_ref()
        .map(|instance| instance.arguments.clone())
        .unwrap_or_default();
    let Ok(Imported {
        parsed: Some(parsed),
        ..
    }) = imported_src(Path::new("."), &unit.document, &arguments)
    else {
        panic!("{} is read again", unit.document)
    };
    !matches!(
        parsed.document.kind(),
        ForgeKind::EventSchema | ForgeKind::Union | ForgeKind::Enum
    )
}

/// Every document under `current`, at any depth, in path order.
fn scxml_under(current: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(current)
        .unwrap_or_else(|e| panic!("read {}: {e}", current.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            scxml_under(&path, out);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "scxml")
        {
            out.push(path);
        }
    }
}

/// Every fixture and every standard document that reads, with the units its imports
/// reach. One that does not read, or names one that does not, is refused by every
/// backend.
fn documents() -> Vec<(PathBuf, UnitKind, Vec<Unit>)> {
    let sce_build = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    scxml_under(&sce_build.join("tests/fixtures"), &mut paths);
    scxml_under(&sce_build.join("../stdlib"), &mut paths);
    paths
        .into_iter()
        .filter_map(|path| {
            let named = path.to_str().expect("a utf-8 path").to_string();
            let units = walk(&[named], WalkOptions::default()).ok()?;
            let kind = units.iter().find(|unit| unit.role == Role::Named)?.kind;
            let reached = units
                .into_iter()
                .filter(|unit| unit.role == Role::Imported && is_named(kind, unit))
                .collect();
            Some((path, kind, reached))
        })
        .collect()
}

/// Each document `language` writes a unit of though it writes none of a document that
/// unit names, with why it writes none, and the number of documents asked.
fn unwritten(
    language: Language,
    documents: &[(PathBuf, UnitKind, Vec<Unit>)],
) -> (Vec<String>, usize) {
    let mut refusals: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut asked = 0;
    let mut found = Vec::new();
    for (path, kind, units) in documents {
        let refused = units
            .iter()
            .filter(|unit| !unit.read_as_an_import_alone(language))
            .find_map(|unit| {
                refusals
                    .entry(unit.identity.clone())
                    .or_insert_with(|| declined(unit, language))
                    .clone()
                    .map(|why| (unit.name.clone(), why))
            });
        let Some((name, why)) = refused else { continue };
        asked += 1;
        if refusal(path, *kind, language).is_none() {
            found.push(format!(
                "{}: {} names the unit of '{name}', which is refused: {why}",
                language.canonical_name(),
                path.display()
            ));
        }
    }
    (found, asked)
}

#[test]
fn a_document_is_refused_where_a_unit_it_names_is() {
    let documents = documents();
    let answers: Vec<(Vec<String>, usize)> = std::thread::scope(|scope| {
        let threads: Vec<_> = Language::ALL
            .iter()
            .map(|&language| {
                let documents = &documents;
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, move || unwritten(language, documents))
                    .expect("a thread of each backend")
            })
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().expect("a backend answers"))
            .collect()
    });
    let asked: Vec<usize> = answers.iter().map(|(_, asked)| *asked).collect();
    let found: BTreeSet<String> = answers.into_iter().flat_map(|(found, _)| found).collect();
    assert!(
        found.is_empty(),
        "of {} documents, {asked:?} asked by backend, {} name a unit their backend does not write:\n{}",
        documents.len(),
        found.len(),
        found.into_iter().collect::<Vec<_>>().join("\n")
    );
}
