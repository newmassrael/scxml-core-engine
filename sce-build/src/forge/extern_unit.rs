// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where an imported document's unit lives, when a build names it (docs/adr/0174).
//!
//! `generate --extern <document>=<path>` (repeatable), the `[extern]` table of a tree's
//! manifest and [`crate::compile_options::ForgeCompileOptions::externs`] each name, for a document some
//! generated document imports, the place its generated unit already lives in the language
//! being generated: a Rust module (`what_am_i=::codecs::what_am_i`), the header a C or C++
//! unit includes (`what_am_i=codecs/what_am_i.h`), a Go package's import path
//! (`what_am_i=example.com/generated/kinds`), a Python module, absolute or relative
//! (`what_am_i=kinds.what_am_i`), the Kotlin package the document's unit is generated in
//! (`what_am_i=com.sce.generated.what_am_i`, the one a Kotlin unit of it declares) or the
//! Swift module the unit is compiled into (`what_am_i=Kinds`). The unit's declarations keep
//! their generated names. The import identity
//! (`crate::forge::import_identity::forge_import_identity`) is the one reader: every import line of
//! that document names the path in place of the sibling the build would otherwise write, and
//! no copy of the unit is written.
//!
//! A path alone could name a unit generated from another revision of the document, so the
//! importer is held, where the compiler meets both units, to the digest of the document it
//! was generated against ([`guarded`], [`super::document_digest`]): a Rust, C or C++ static
//! assertion that the unit's `SCE_DOCUMENT_DIGEST` (a header's `SCE_DOCUMENT_DIGEST_<NAME>`)
//! is that digest, a Go array index that is out of range unless it is, a Python check that
//! raises `ImportError` as the importer is imported, and a Kotlin or Swift import of the name
//! the unit declares its digest by, which a unit of another revision does not declare.
//!
//! What may be named (D3): an enum, an event schema, an algorithm or a codec, which are
//! imported by their unit's path ([`importable`], `generate/extern-not-importable`), a codec
//! on the lanes of [`CODEC_LANES`] ([`refused_on`]); a document some document of the build
//! imports (`generate/extern-unused`); and a path the lane can spell
//! (`generate/extern-path-malformed`). Which importers name a unit by its path is a list per
//! lane, in the order the lanes came to it (the amendment of 2026-12-22): every forge importer
//! of an enum, an event schema or an algorithm on every lane; a statechart on the lanes of
//! [`STATECHART_LANES`]; a unit of the test profile on the lanes of [`TEST_PROFILE_LANES`];
//! and, of a codec, the importers [`names_codec_by_path`] says, on the lanes of
//! [`CODEC_LANES`]. Every other is refused by name, naming its lane.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, GenerateError, Located};
use crate::forge::model::{ForgeImport, ForgeKind};
use crate::import_closure::{Role, Unit, UnitKind};
use crate::language::Language;

/// The record every refusal of this module names.
pub const RECORD: &str = "docs/adr/0174";

/// One `--extern <document>=<path>`, split at its first `=`.
pub fn parse_flag(text: &str) -> Result<(String, String), String> {
    let Some((document, path)) = text.split_once('=') else {
        return Err(format!(
            "`{text}` names no path: write <document>=<path> ({RECORD})"
        ));
    };
    if document.is_empty() {
        return Err(format!("`{text}` names no document ({RECORD})"));
    }
    if path.is_empty() {
        return Err(format!("`{text}` names no path ({RECORD})"));
    }
    Ok((document.to_string(), path.to_string()))
}

/// Whether `a` and `b` name one document: a document is named by its name as its own
/// generation names its unit, in snake case, so `WhatAmI` and `what_am_i` are one.
fn same_document(a: &str, b: &str) -> bool {
    crate::letter_case::to_snake_case(a.to_string())
        == crate::letter_case::to_snake_case(b.to_string())
}

/// The path `externs` names for the document `document`, if it names one.
pub fn path_of<'a>(externs: &'a BTreeMap<String, String>, document: &str) -> Option<&'a str> {
    externs
        .iter()
        .find(|(name, _)| same_document(name, document))
        .map(|(_, path)| path.as_str())
}

/// Whether a document of `kind` is imported by its unit's path on some lane: an enum, an
/// event schema (its record), a stateless algorithm and a codec (its value, its view, its
/// parts, its walks and its wire, every item of its unit an importer names). A statechart is
/// never imported by type, and a kind an importer holds an instance of is generated with the
/// importer that holds it. Every unit of such a kind carries the digest of its document
/// (D2), whoever imports it.
pub fn importable(kind: ForgeKind) -> bool {
    matches!(
        kind,
        ForgeKind::Enum | ForgeKind::EventSchema | ForgeKind::Algorithm | ForgeKind::Codec
    )
}

/// The lanes whose statechart names an imported unit by its path ([`statechart_units`]), in
/// the order they came to it: C++ (docs/adr/0236, order of work step 5), then Rust (the
/// amendment of 2026-12-22), each lowering its import lines through the one resolution
/// ([`ExternUnits::options_for`]).
pub const STATECHART_LANES: [Language; 2] = [Language::Cpp, Language::Rust];

/// The lanes whose units of the test profile name an imported unit by its path (the
/// amendment of 2026-12-22): Rust, whose template and configuration name each type of
/// another document, and each codec a door crosses, through the module the import identity
/// resolves, and hold each unit at a path they reach to its digest
/// (`crate::ForgeCompileOptions::extern_units`).
pub const TEST_PROFILE_LANES: [Language; 1] = [Language::Rust];

/// The lanes whose importers name an imported codec's unit by its path (the amendment of
/// 2026-12-22): Rust, whose codec prints every item of a codec it imports through the
/// module of the import identity ([`crate::forge::import_context::ImportContext::module`]). On
/// every other lane a codec's printers name the sibling they generate beside it.
pub const CODEC_LANES: [Language; 1] = [Language::Rust];

/// The lanes of `lanes`, as a refusal names them.
fn lanes_named(lanes: &[Language]) -> String {
    let names: Vec<&str> = lanes
        .iter()
        .map(|lane| crate::forge::codegen_matrix::language_wire_name(*lane))
        .collect();
    match names.as_slice() {
        [] => "no lane".to_string(),
        [one] => format!("the {one} lane"),
        [init @ .., last] => format!("the {} and {last} lanes", init.join(", ")),
    }
}

/// The refusal of a mapping that names `document`, of `kind`, to an importer on `lang`, or
/// `None` where the lane imports a document of that kind by its unit's path: a kind no lane
/// imports so is not importable (`generate/extern-not-importable`), and a codec on a lane
/// past [`CODEC_LANES`] is refused by name, naming its lane ([`codec_refused`]).
pub fn refused_on(document: &str, kind: ForgeKind, lang: Language) -> Option<GenerateError> {
    if !importable(kind) {
        return Some(not_importable(document, &kind.to_string()));
    }
    if matches!(kind, ForgeKind::Codec) && !CODEC_LANES.contains(&lang) {
        return Some(codec_refused(document, lang));
    }
    None
}

/// The refusal of a mapping that names the codec `document` on `lang`, a lane whose
/// importers name a codec through the sibling they generate beside it.
pub fn codec_refused(document: &str, lang: Language) -> GenerateError {
    GenerateError::unsupported(format!(
        "--extern names where the unit of the codec '{document}' lives, and an importer names \
         a codec's unit by its path on {} alone, not yet on the {} lane ({RECORD})",
        lanes_named(&CODEC_LANES),
        crate::forge::codegen_matrix::language_wire_name(lang)
    ))
}

/// Whether a forge document of `kind` names a codec it imports by the import identity, the
/// one reader of the path the build names (D1): a codec, whose printers name every item of
/// the codec through its module, and the units of the test profile, of which a configuration
/// names each codec its door crosses so and a template, a port type, a test case and a suite
/// name no codec's unit. Every other importer of a codec (a queue, a log, a collection, a
/// link, a worker) names the codec's sibling.
pub fn names_codec_by_path(kind: ForgeKind) -> bool {
    matches!(kind, ForgeKind::Codec) || kind.is_test_profile()
}

/// The refusal of a mapping that names the codec `document`, which a document of `kind`
/// imports and names through its sibling ([`names_codec_by_path`]).
pub fn codec_importer_refused(kind: ForgeKind, document: &str) -> GenerateError {
    GenerateError::unsupported(format!(
        "--extern names where the unit of the codec '{document}' lives, and a {kind} names a \
         codec it imports through the sibling generated beside it, not by its path ({RECORD})"
    ))
}

/// The refusal of a mapping that names a document of `kind`, which is not imported by its
/// unit's path.
pub fn not_importable(document: &str, kind: &str) -> GenerateError {
    GenerateError::ExternNotImportable {
        document: document.to_string(),
        kind: kind.to_string(),
    }
}

/// The refusal of a mapping given to the generation of a statechart on `lang`: a
/// statechart's import lines are written by the static lowering, which names a unit by
/// its path on the lanes of [`STATECHART_LANES`] alone ([`statechart_units`]), so on any
/// other lane the mapping is refused by name rather than left to write a sibling the run
/// no longer generates.
pub fn statechart_refused(lang: Language) -> GenerateError {
    GenerateError::unsupported(format!(
        "--extern names where an imported document's unit lives, and a statechart's \
         imports name a unit by its path on {} alone, not yet on the {} lane ({RECORD})",
        lanes_named(&STATECHART_LANES),
        crate::forge::codegen_matrix::language_wire_name(lang)
    ))
}

/// The refusal of a mapping that names a document a unit of the test profile imports, on
/// `lang`, a lane past [`TEST_PROFILE_LANES`]: such a unit names what it imports through
/// the importer's sibling module there and not through the import identity, so the mapping
/// is refused by name rather than left to write a path to a sibling the build does not
/// write.
pub fn test_profile_refused(kind: ForgeKind, document: &str, lang: Language) -> GenerateError {
    GenerateError::unsupported(format!(
        "--extern names where the unit of '{document}' lives, and a {kind} of the test \
         profile names an imported unit by its path on {} alone, not yet on the {} lane \
         ({RECORD})",
        lanes_named(&TEST_PROFILE_LANES),
        crate::forge::codegen_matrix::language_wire_name(lang)
    ))
}

/// The mapping held to the lane it is given to, before any document is read: a path the
/// lane cannot spell is refused where it is given.
pub fn check(externs: &BTreeMap<String, String>, lang: Language) -> Result<(), GenerateError> {
    for (document, path) in externs {
        if let Some(why) = path_fault(lang, document, path) {
            return Err(GenerateError::ExternPathMalformed {
                document: document.clone(),
                path: path.clone(),
                language: crate::forge::codegen_matrix::language_wire_name(lang).to_string(),
                why,
            });
        }
    }
    Ok(())
}

/// The documents of a build's set held to the mapping: each document named is one an
/// `<sce:import>` of a document of the set imports, and none is a statechart. `units` is
/// the walk of the build's documents ([`crate::import_closure::walk`]), which reaches every
/// document they import, at any depth: a tree names its mapping once for all its generations,
/// and a document imported only below the one generated is still one the build imports.
///
/// The kind of a forge document is judged where its importer reads it
/// (`validate_and_enrich_imports`): this asks only what the walk knows.
pub fn check_set(externs: &BTreeMap<String, String>, units: &[Unit]) -> Result<(), GenerateError> {
    for document in externs.keys() {
        let imported: Vec<&Unit> = units
            .iter()
            .filter(|unit| unit.imported && same_document(&unit.name, document))
            .collect();
        if imported
            .iter()
            .any(|unit| matches!(unit.kind, UnitKind::Statechart))
        {
            return Err(not_importable(document, "statechart"));
        }
        if imported.is_empty() {
            let mut names: Vec<String> = units
                .iter()
                .filter(|unit| unit.imported)
                .map(|unit| unit.name.clone())
                .collect();
            names.sort();
            names.dedup();
            return Err(GenerateError::ExternUnused {
                document: document.clone(),
                imported: names,
            });
        }
    }
    Ok(())
}

/// Whether the build writes no unit of `unit`: a forge document an import of the set reaches,
/// whose unit the mapping names. A document the caller named is generated as asked.
pub fn written_elsewhere(externs: &BTreeMap<String, String>, unit: &Unit) -> bool {
    matches!(unit.role, Role::Imported)
        && matches!(unit.kind, UnitKind::Forge)
        && path_of(externs, &unit.name).is_some()
}

/// What an importer writes for an imported document whose unit lives at a path the build
/// names: the import line, and the check that holds the unit there to the document the
/// importer was generated against ([`guarded`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarded {
    /// The import line, followed by the check on a lane where the check may stand beside
    /// it: an item after a Rust `use`, a static assertion after a C or C++ `#include`, a
    /// statement after a Python import, a second import after a Kotlin one.
    pub include_stmt: String,
    /// The check alone, on a lane where a unit writes it apart from the import line: a Go
    /// declaration, written after `import ( ... )`, which holds nothing but imports; the
    /// Kotlin import of the digest's name, which a unit that names the imported declarations
    /// by their package and imports nothing else (a union) writes alone; the Swift import of
    /// the digest's name, which a unit writes once after the modules it imports, since two
    /// documents may live in one module. Empty on every other lane.
    pub extern_check: String,
}

/// The import line `statement` of the document `document`, whose unit is the one at `path`
/// and is named `qualifier` where the importer reads it, with the check that holds the unit
/// there to the document this one was generated against: its digest, `digest`, is the
/// constant the unit carries. A unit generated from another revision of the document does
/// not compile against this one. Where the compiler can say why, its message names the
/// document, the path and the digest expected; where it can only point at a line (Go), a
/// comment on that line says it.
pub fn guarded(
    statement: &str,
    qualifier: &str,
    lang: Language,
    document: &str,
    path: &str,
    digest: u64,
) -> Guarded {
    let expected = super::document_digest::literal(digest);
    let beside = |include_stmt: String| Guarded {
        include_stmt,
        extern_check: String::new(),
    };
    match lang {
        Language::Rust => beside(format!(
            "{statement}\n{}",
            rust_check(document, path, digest)
        )),
        Language::C11 | Language::Cpp => beside(format!(
            "{statement}\n{}",
            c_family_check(lang, document, path, digest)
        )),
        // Go has no assertion of a constant, but an index of an array is checked as it
        // compiles: the exclusive or of the two digests is zero, the one index `[1]struct{}`
        // has, only where they are one. A blank function is never called, so the check costs
        // the program nothing, as the generated-code checks of `stringer` do.
        Language::Go => Guarded {
            include_stmt: statement.to_string(),
            extern_check: format!(
                "// {path} is the unit of {document} this unit was generated against only while\n\
                 // its SceDocumentDigest is {expected}: the index below is out of range\n\
                 // otherwise, and the build stops here. Generate both from one revision of\n\
                 // {document} ({RECORD}).\n\
                 func _() {{\n\
                 \tvar x [1]struct{{}}\n\
                 \t_ = x[{qualifier}.SceDocumentDigest^{expected}]\n\
                 }}"
            ),
        },
        // Python checks nothing as it compiles a module, but runs a module's statements as
        // it is imported: the importer reads the constant at the path as it imports the unit,
        // and refuses to be imported itself where the two differ, naming both digests.
        Language::Python => {
            let held = format!(
                "_sce_document_digest_{}",
                crate::letter_case::to_snake_case(document.to_string())
            );
            beside(format!(
                "{statement}\n\
                 from {path} import SCE_DOCUMENT_DIGEST as {held}\n\
                 if {held} != {expected}:\n    \
                 raise ImportError(\n        \
                 \"{path} is not the unit of {document} this unit was generated against: \"\n        \
                 f\"its SCE_DOCUMENT_DIGEST is {{{held}:#018x}}, not {expected}; \"\n        \
                 \"generate both from one revision of {document} ({RECORD})\"\n    \
                 )\n\
                 del {held}"
            ))
        }
        // Kotlin compares no two constants as it compiles, but resolves every import: the
        // importer imports the name the unit declares its digest by
        // ([`super::document_digest::kotlin_marker`]), which a unit of another revision of the
        // document does not declare, and the build stops at an unresolved reference to it.
        Language::Kotlin => {
            let marker = super::document_digest::kotlin_marker(digest);
            let check = format!(
                "// {path} is the unit of {document} this unit was generated against only while\n\
                 // it declares {marker}: the import below is unresolved otherwise.\n\
                 // Generate both from one revision of {document} ({RECORD}).\n\
                 import {path}.{marker}"
            );
            Guarded {
                include_stmt: format!("{statement}\n{check}"),
                extern_check: check,
            }
        }
        // Swift compares no two constants as it compiles, but resolves every import of a
        // declaration: the importer imports the enum the unit declares its digest by
        // ([`super::document_digest::swift_marker`]), which a unit of another revision of the
        // document does not declare, and the build stops at the import (no such declaration).
        Language::Swift => Guarded {
            include_stmt: statement.to_string(),
            extern_check: format!(
                "// {path} holds the unit of {document} this unit was generated against only\n\
                 // while it declares {marker}: the import below fails otherwise.\n\
                 // Generate both from one revision of {document} ({RECORD}).\n\
                 import enum {path}.{marker}",
                marker = super::document_digest::swift_marker(document, digest)
            ),
        },
    }
}

/// The check a Rust importer holds the unit at `path` to, the unit of the document
/// `document` whose digest is `digest` (D2): a constant assertion that the unit's
/// `SCE_DOCUMENT_DIGEST` is the digest, whose message names the document, the path and the
/// digest expected. [`guarded`] writes it after the `use`; a Rust statechart and a unit of
/// the test profile write one for each unit they reach ([`ExternUnits::rust_checks`]), since
/// a path from the crate's root is reachable from any module, whether or not a line brings it
/// into scope.
pub fn rust_check(document: &str, path: &str, digest: u64) -> String {
    let expected = super::document_digest::literal(digest);
    format!(
        "const _: () = assert!(\n    {path}::SCE_DOCUMENT_DIGEST == {expected},\n    \
         \"{path} is not the unit of {document} this unit was generated against: its \
         SCE_DOCUMENT_DIGEST is not {expected}; generate both from one revision of \
         {document} ({RECORD})\"\n);"
    )
}

/// The check a C or C++ importer holds the unit at `path` to, the unit of the document
/// `document` whose digest is `digest` (D2): a static assertion that the unit's
/// `SCE_DOCUMENT_DIGEST_<NAME>` is the digest, whose message names the document, the path and
/// the digest expected. [`guarded`] writes it after the include; a C++ statechart writes each
/// after every include of its header ([`ExternUnits`]).
pub fn c_family_check(lang: Language, document: &str, path: &str, digest: u64) -> String {
    let expected = super::document_digest::literal(digest);
    let name = super::document_digest::c_macro(document);
    let assertion = if matches!(lang, Language::C11) {
        "_Static_assert"
    } else {
        "static_assert"
    };
    format!(
        "{assertion}({name} == {expected}ULL, \"{path} is not the unit of {document} this unit \
         was generated against: its {name} is not {expected}; generate both from one revision \
         of {document} ({RECORD})\");"
    )
}

/// The units a statechart's generation names by their path (D1), each with the digest of
/// the document the generation read (D2): what its static lowering writes the import line of
/// that document from in place of the sibling's, and what the machine's header holds the
/// unit there to. Keyed by the document's own name, the one its unit is generated under.
/// Empty for a generation the build names no unit for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternUnits {
    units: BTreeMap<String, ExternUnit>,
}

/// One unit of [`ExternUnits`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternUnit {
    /// Where the build names the unit, as the mapping gives it.
    pub path: String,
    /// The digest of the document the generation read ([`super::document_digest::of`]).
    pub digest: u64,
}

impl ExternUnits {
    /// The unit of `document` the build names, if it names one.
    pub fn of(&self, document: &str) -> Option<&ExternUnit> {
        self.units
            .iter()
            .find(|(name, _)| same_document(name, document))
            .map(|(_, unit)| unit)
    }

    /// Each unit, with the name of its document.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ExternUnit)> {
        self.units.iter().map(|(name, unit)| (name.as_str(), unit))
    }

    /// Whether the build names no unit.
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    /// The options the import identity of `document` is resolved with
    /// (`crate::forge::import_identity::forge_import_identity`): the path the build names for it,
    /// where it names one, and no other. The one resolution of a unit's path for every
    /// generation that is handed the units rather than the mapping: a statechart's lowering
    /// on each lane of [`STATECHART_LANES`].
    pub fn options_for(&self, document: &str) -> crate::compile_options::ForgeCompileOptions {
        let externs = self
            .of(document)
            .map(|unit| BTreeMap::from([(document.to_string(), unit.path.clone())]))
            .unwrap_or_default();
        crate::compile_options::ForgeCompileOptions {
            externs,
            ..Default::default()
        }
    }

    /// The Rust check of every unit ([`rust_check`]), in the order of the documents' names.
    pub fn rust_checks(&self) -> Vec<String> {
        self.units
            .iter()
            .map(|(document, unit)| rust_check(document, &unit.path, unit.digest))
            .collect()
    }
}

/// The units `externs` names of the documents the statechart `model`, read from
/// `source_name`, reaches through its `<sce:import>`s, at any depth: an import line the
/// machine writes may name a document it reaches only through another, the enum of a field
/// of a record it imports ([`units_reached`]).
pub fn statechart_units(
    model: &crate::model::SCXMLModel,
    source_name: &str,
    externs: &BTreeMap<String, String>,
    include_dirs: &[PathBuf],
    lang: Language,
) -> Result<ExternUnits, Located<ForgeError>> {
    let base = Path::new(source_name)
        .parent()
        .map_or_else(PathBuf::new, Path::to_path_buf);
    units_reached(
        &model.forge_imports,
        source_name,
        &base,
        externs,
        include_dirs,
        lang,
    )
}

/// The units `externs` names of the documents `imports`, written by `importer` and
/// resolved against `base`, reach, at any depth. Each document reached is read as its
/// importer reads it (`include_dirs`), for its name and kind; a document named that `lang`
/// does not import by its unit's path is refused at the import that reaches it
/// ([`refused_on`]), and the digest of each named one is taken of the document read.
/// Nothing is read when `externs` names nothing.
pub fn units_reached(
    imports: &[ForgeImport],
    importer: &str,
    base: &Path,
    externs: &BTreeMap<String, String>,
    include_dirs: &[PathBuf],
    lang: Language,
) -> Result<ExternUnits, Located<ForgeError>> {
    reached_units(
        imports,
        importer,
        base,
        externs,
        include_dirs,
        |name, kind| refused_on(name, kind, lang),
    )
}

/// The units `externs` names of the documents a unit of the test profile of `kind`, whose
/// imports are `imports`, reaches on `lang` ([`units_reached`]). On a lane of
/// [`TEST_PROFILE_LANES`] each is named by its path and held to its digest; on any other
/// the first document named is refused at the import that reaches it, at any depth
/// ([`test_profile_refused`]), since a unit there names what it reaches through its
/// sibling.
pub fn test_profile_units(
    imports: &[ForgeImport],
    importer: &str,
    base: &Path,
    externs: &BTreeMap<String, String>,
    include_dirs: &[PathBuf],
    kind: ForgeKind,
    lang: Language,
) -> Result<ExternUnits, Located<ForgeError>> {
    if TEST_PROFILE_LANES.contains(&lang) {
        return units_reached(imports, importer, base, externs, include_dirs, lang);
    }
    reached_units(imports, importer, base, externs, include_dirs, |name, _| {
        Some(test_profile_refused(kind, name, lang))
    })
}

/// The walk of [`units_reached`]: each document named is held to `refusal`, given its
/// name and the kind its import gives it, and refused at the import that reaches it where
/// `refusal` answers one.
fn reached_units(
    imports: &[ForgeImport],
    importer: &str,
    base: &Path,
    externs: &BTreeMap<String, String>,
    include_dirs: &[PathBuf],
    refusal: impl Fn(&str, ForgeKind) -> Option<GenerateError>,
) -> Result<ExternUnits, Located<ForgeError>> {
    let mut units = ExternUnits::default();
    if externs.is_empty() {
        return Ok(units);
    }
    // Each import still to read, with the document that writes it and the directory that
    // document resolves its imports against.
    let mut pending: Vec<(ForgeImport, String, PathBuf)> = imports
        .iter()
        .map(|import| (import.clone(), importer.to_string(), base.to_path_buf()))
        .collect();
    let mut read: BTreeSet<PathBuf> = BTreeSet::new();
    while let Some((import, importer, dir)) = pending.pop() {
        let path = super::stdlib::resolve(&dir, &import.src);
        if !read.insert(path.clone()) {
            continue;
        }
        let label = path.to_string_lossy().into_owned();
        let loaded = crate::document_source::load_forge_source(&path, include_dirs)?;
        let Some(parsed) = super::parser::parse_forge_with_imports(
            loaded.text(),
            crate::document_source::DocumentLabel::for_input_path(&label),
        )?
        else {
            continue;
        };
        let name = parsed.document.name().to_string();
        if let Some(named) = path_of(externs, &name) {
            if let Some(refused) = refusal(&name, import.kind) {
                return Err(Located::new(refused.into(), &importer, import.line, None));
            }
            let digest = super::document_digest::of(&path, include_dirs).map_err(|e| {
                Located::new(
                    super::document_digest::unreadable(&path, e),
                    &label,
                    None,
                    None,
                )
            })?;
            units.units.insert(
                name,
                ExternUnit {
                    path: named.to_string(),
                    digest,
                },
            );
        }
        let inner = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        pending.extend(
            parsed
                .imports
                .into_iter()
                .map(|nested| (nested, label.clone(), inner.clone())),
        );
    }
    Ok(units)
}

/// Why `path` is no path `lang` can name the unit of `document` by, or `None` when it
/// is one.
fn path_fault(lang: Language, document: &str, path: &str) -> Option<String> {
    let fault = match lang {
        Language::Rust => rust_path_fault(path),
        Language::C11 | Language::Cpp => header_fault(path),
        Language::Go => go_import_path_fault(path),
        Language::Python => python_module_fault(path),
        Language::Kotlin => return kotlin_package_fault(document, path),
        Language::Swift => swift_module_fault(path),
    };
    fault.map(str::to_string)
}

/// Why `path` is not the Kotlin package the unit of `document` lives in: a forge unit's
/// package is its document's (`super::generator::kotlin_forge_package`), whatever the build,
/// since an importer cannot know a package another build chose. The mapping names that
/// package, and says the unit there is not written again.
fn kotlin_package_fault(document: &str, path: &str) -> Option<String> {
    let package = crate::forge::unit_names::kotlin_forge_package(
        &crate::letter_case::to_snake_case(document.to_string()),
    );
    (path != package).then(|| {
        format!(
            "a Kotlin unit of {document} is generated in the package {package}, whatever the \
             build, so it is named by that package"
        )
    })
}

/// The words Rust reserves, which no segment of a path may be but the ones a path may start
/// with (`crate`, `self`, `super`), and `Self`, which names a type.
const RUST_KEYWORDS: &[&str] = &[
    "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "static", "struct", "trait", "true", "try", "type", "typeof", "unsafe", "unsized",
    "use", "virtual", "where", "while", "yield",
];

/// Why `path` is not a path to a Rust module: segments of identifiers between `::`, after an
/// optional leading `::` (a crate), with `crate` and `self` only first and `super` only
/// before every other segment.
fn rust_path_fault(path: &str) -> Option<&'static str> {
    let (rooted, body) = match path.strip_prefix("::") {
        Some(rest) => (true, rest),
        None => (false, path),
    };
    if body.is_empty() {
        return Some("it names no module");
    }
    let mut leading = true;
    for (index, segment) in body.split("::").enumerate() {
        if segment.is_empty() {
            return Some("a segment between `::` is empty");
        }
        if !ascii_identifier(segment) || segment == "_" {
            return Some("a segment is not a Rust identifier");
        }
        match segment {
            "crate" | "self" => {
                if index > 0 || rooted {
                    return Some("`crate` and `self` may only begin a path");
                }
                // `self::super::` climbs as `super::` does; `crate::super::` does not.
                leading = segment == "self";
            }
            "super" => {
                if !leading || rooted {
                    return Some("`super` may only come before every other segment");
                }
            }
            word if RUST_KEYWORDS.contains(&word) => {
                return Some("a segment is a word Rust reserves");
            }
            _ => leading = false,
        }
    }
    None
}

/// Why `path` is not a header an `#include "..."` names: a relative path of components
/// separated by `/`, none empty, holding no character the directive cannot hold.
fn header_fault(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("it names no header");
    }
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if path.starts_with('/') || drive {
        return Some("it is not a relative path: a header is named relative to the include path");
    }
    if path
        .chars()
        .any(|c| c == '"' || c == '\\' || c.is_control())
    {
        return Some("it holds a character an #include \"...\" cannot hold");
    }
    if path.split('/').any(str::is_empty) {
        return Some("a component between `/` is empty");
    }
    None
}

/// Whether `word` is an identifier of letters, digits and `_` that does not begin with a
/// digit: the identifiers every lane's path is made of.
fn ascii_identifier(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Why `path` is not a Python module path: identifiers between dots, after the dots a
/// relative path begins with, none a word Python reserves.
fn python_module_fault(path: &str) -> Option<&'static str> {
    let body = path.trim_start_matches('.');
    if body.is_empty() {
        return Some("it names no module");
    }
    for segment in body.split('.') {
        if segment.is_empty() {
            return Some("a segment between dots is empty");
        }
        if !ascii_identifier(segment) {
            return Some("a segment is not a Python identifier");
        }
        if crate::reader_names::is_reserved_word(Language::Python, segment) {
            return Some("a segment is a word Python reserves");
        }
    }
    None
}

/// Why `path` is not a Swift module an `import` names: one identifier, not a word Swift
/// reserves. A module is imported whole, so the unit's declarations keep their generated
/// names in it.
fn swift_module_fault(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("it names no module");
    }
    if !ascii_identifier(path) {
        return Some("it is not one Swift identifier: a module is named by one");
    }
    if crate::reader_names::is_reserved_word(Language::Swift, path) {
        return Some("it is a word Swift reserves");
    }
    None
}

/// Why `path` is not a Go import path: elements between `/`, none empty, none `.` or `..`,
/// none ending in a dot, each of letters, digits and `-._~+` (the import path rule of
/// `golang.org/x/mod/module`).
fn go_import_path_fault(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("it names no package");
    }
    for element in path.split('/') {
        if element.is_empty() {
            return Some("an element between `/` is empty");
        }
        if element == "." || element == ".." {
            return Some("an element is `.` or `..`, which no import path holds");
        }
        if element.ends_with('.') {
            return Some("an element ends in a dot");
        }
        if !element
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | '+'))
        {
            return Some("an element holds a character other than a letter, a digit or `-._~+`");
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn externs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(document, path)| (document.to_string(), path.to_string()))
            .collect()
    }

    #[test]
    fn a_flag_is_a_document_and_a_path() {
        assert_eq!(
            parse_flag("what_am_i=::codecs::what_am_i"),
            Ok(("what_am_i".to_string(), "::codecs::what_am_i".to_string()))
        );
        assert!(parse_flag("what_am_i").is_err());
        assert!(parse_flag("=::codecs").is_err());
        assert!(parse_flag("what_am_i=").is_err());
    }

    #[test]
    fn a_document_is_named_by_its_name_in_any_case() {
        let named = externs(&[("WhatAmI", "::codecs::what_am_i")]);
        assert_eq!(path_of(&named, "what_am_i"), Some("::codecs::what_am_i"));
        assert_eq!(path_of(&named, "who_am_i"), None);
    }

    #[test]
    fn only_an_enum_an_event_schema_an_algorithm_and_a_codec_are_imported_by_path() {
        assert!(importable(ForgeKind::Enum));
        assert!(importable(ForgeKind::EventSchema));
        assert!(importable(ForgeKind::Algorithm));
        assert!(importable(ForgeKind::Codec));
        assert!(!importable(ForgeKind::Statechart));
        assert!(!importable(ForgeKind::Union));
    }

    #[test]
    fn a_codec_is_imported_by_path_on_the_rust_lane_alone() {
        assert!(refused_on("frame", ForgeKind::Codec, Language::Rust).is_none());
        assert!(refused_on("mood", ForgeKind::Enum, Language::Cpp).is_none());
        let Some(GenerateError::UnsupportedFeature { detail, .. }) =
            refused_on("frame", ForgeKind::Codec, Language::Cpp)
        else {
            panic!("a C++ importer takes a codec by its path");
        };
        assert!(
            detail.contains("the codec 'frame'")
                && detail.contains("on the rust lane alone, not yet on the cpp lane")
                && detail.contains(RECORD),
            "{detail}"
        );
        let Some(GenerateError::ExternNotImportable { document, kind }) =
            refused_on("arm", ForgeKind::Union, Language::Rust)
        else {
            panic!("a union is taken as an extern unit");
        };
        assert_eq!((document.as_str(), kind.as_str()), ("arm", "union"));
    }

    #[test]
    fn a_codec_is_named_by_path_by_a_codec_and_the_test_profile_alone() {
        assert!(names_codec_by_path(ForgeKind::Codec));
        assert!(names_codec_by_path(ForgeKind::TestConfiguration));
        assert!(names_codec_by_path(ForgeKind::TestPortType));
        assert!(!names_codec_by_path(ForgeKind::Queue));
        let GenerateError::UnsupportedFeature { detail, .. } =
            codec_importer_refused(ForgeKind::Queue, "frame")
        else {
            panic!("a queue's refusal is no refusal of a feature");
        };
        assert!(
            detail.contains("the codec 'frame'") && detail.contains("a queue names"),
            "{detail}"
        );
    }

    #[test]
    fn the_lanes_are_named_as_a_refusal_lists_them() {
        assert_eq!(lanes_named(&[]), "no lane");
        assert_eq!(lanes_named(&[Language::Rust]), "the rust lane");
        assert_eq!(lanes_named(&STATECHART_LANES), "the cpp and rust lanes");
        assert_eq!(
            lanes_named(&[Language::Cpp, Language::Rust, Language::Go]),
            "the cpp, rust and go lanes"
        );
    }

    #[test]
    fn a_rust_path_is_identifiers_between_double_colons() {
        for good in [
            "::codecs::what_am_i",
            "crate::codecs::what_am_i",
            "super::super::what_am_i",
            "self::what_am_i",
            "codecs",
        ] {
            assert_eq!(rust_path_fault(good), None, "{good}");
        }
        for bad in [
            "",
            "::",
            "codecs::",
            "codecs:::what_am_i",
            "codecs::what-am-i",
            "codecs::1st",
            "codecs::crate",
            "::crate::x",
            "codecs::super::x",
            "codecs::type",
            "codecs/what_am_i",
        ] {
            assert!(rust_path_fault(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn a_header_is_a_relative_path() {
        for good in ["codecs/what_am_i.h", "what_am_i.h", "../shared/what_am_i.h"] {
            assert_eq!(header_fault(good), None, "{good}");
        }
        for bad in [
            "",
            "/usr/include/what_am_i.h",
            "C:/x.h",
            "a\"b.h",
            "a\\b.h",
            "a//b.h",
            "a/",
        ] {
            assert!(header_fault(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn every_lane_takes_a_path_it_spells() {
        let named = externs(&[("what_am_i", "::codecs::what_am_i")]);
        assert!(check(&named, Language::Rust).is_ok());
        for lang in Language::ALL {
            assert!(check(&BTreeMap::new(), *lang).is_ok(), "{lang:?}");
        }
        let module = externs(&[("what_am_i", "Kinds")]);
        assert!(check(&module, Language::Swift).is_ok());
        let package = externs(&[("what_am_i", "com.sce.generated.what_am_i")]);
        assert!(check(&package, Language::Kotlin).is_ok());
        let package = externs(&[("what_am_i", "example.com/kinds/what_am_i")]);
        assert!(check(&package, Language::Go).is_ok());
        let module = externs(&[("what_am_i", "kinds.what_am_i")]);
        assert!(check(&module, Language::Python).is_ok());
        let header = externs(&[("what_am_i", "codecs/what_am_i.h")]);
        assert!(check(&header, Language::C11).is_ok());
        assert!(check(&header, Language::Cpp).is_ok());
    }

    #[test]
    fn a_path_the_lane_cannot_spell_is_refused_where_it_is_given() {
        let named = externs(&[("what_am_i", "codecs/what_am_i")]);
        let Err(GenerateError::ExternPathMalformed {
            document, language, ..
        }) = check(&named, Language::Rust)
        else {
            panic!("a header path is taken as a Rust module");
        };
        assert_eq!(
            (document.as_str(), language.as_str()),
            ("what_am_i", "rust")
        );
        let absolute = externs(&[("what_am_i", "/usr/include/what_am_i.h")]);
        for lang in [Language::C11, Language::Cpp] {
            assert!(
                matches!(
                    check(&absolute, lang),
                    Err(GenerateError::ExternPathMalformed { .. })
                ),
                "an absolute header is taken by {lang:?}"
            );
        }
    }

    #[test]
    fn a_c_import_is_held_to_the_digest_of_its_document() {
        let c = guarded(
            "#include \"codecs/what_am_i.h\"",
            "what_am_i",
            Language::C11,
            "what_am_i",
            "codecs/what_am_i.h",
            0xab,
        );
        assert_eq!(c.extern_check, "");
        let c = c.include_stmt;
        assert!(
            c.starts_with(
                "#include \"codecs/what_am_i.h\"\n_Static_assert(SCE_DOCUMENT_DIGEST_WHAT_AM_I \
                 == 0x00000000000000abULL, "
            ),
            "{c}"
        );
        let cpp = guarded(
            "#include \"codecs/what_am_i.h\"",
            "SCE::Generated::WhatAmI",
            Language::Cpp,
            "what_am_i",
            "codecs/what_am_i.h",
            0xab,
        )
        .include_stmt;
        assert!(
            cpp.contains(
                "\nstatic_assert(SCE_DOCUMENT_DIGEST_WHAT_AM_I == 0x00000000000000abULL, "
            ),
            "{cpp}"
        );
    }

    #[test]
    fn a_go_path_is_elements_between_slashes() {
        for good in [
            "example.com/kinds/what_am_i",
            "what_am_i",
            "example.com/v2/what-am_i~x+y",
            "gopkg.in/kinds.v1",
        ] {
            assert_eq!(go_import_path_fault(good), None, "{good}");
        }
        for bad in [
            "",
            "/kinds/what_am_i",
            "kinds/",
            "kinds//what_am_i",
            "kinds/./what_am_i",
            "kinds/../what_am_i",
            "kinds./what_am_i",
            "kinds/what am i",
            "kinds/what\"am_i",
            "::kinds::what_am_i",
        ] {
            assert!(go_import_path_fault(bad).is_some(), "{bad}");
        }
        let malformed = externs(&[("what_am_i", "kinds//what_am_i")]);
        assert!(matches!(
            check(&malformed, Language::Go),
            Err(GenerateError::ExternPathMalformed { .. })
        ));
    }

    #[test]
    fn a_go_import_is_held_to_the_digest_of_its_document_after_its_block() {
        let guard = guarded(
            "\tsce_what_am_i \"example.com/kinds/what_am_i\"",
            "sce_what_am_i",
            Language::Go,
            "what_am_i",
            "example.com/kinds/what_am_i",
            0xab,
        );
        // The import spec alone stays in the block, which holds nothing else.
        assert_eq!(
            guard.include_stmt,
            "\tsce_what_am_i \"example.com/kinds/what_am_i\""
        );
        assert!(
            guard.extern_check.ends_with(
                "func _() {\n\tvar x [1]struct{}\n\t_ = x[sce_what_am_i.SceDocumentDigest^\
                 0x00000000000000ab]\n}"
            ),
            "{}",
            guard.extern_check
        );
        assert!(
            guard
                .extern_check
                .contains("Generate both from one revision of\n// what_am_i (docs/adr/0174)"),
            "{}",
            guard.extern_check
        );
    }

    #[test]
    fn a_python_path_is_identifiers_between_dots() {
        for good in [
            "kinds.what_am_i",
            "what_am_i",
            ".what_am_i",
            "..kinds.what_am_i",
            "_x.y1",
        ] {
            assert_eq!(python_module_fault(good), None, "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            "kinds.",
            "kinds..what_am_i",
            "kinds/what_am_i",
            "kinds.what-am-i",
            "kinds.1st",
            "kinds.class",
            "import",
            "::kinds::what_am_i",
        ] {
            assert!(python_module_fault(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn a_python_import_is_held_to_the_digest_of_its_document_as_it_is_imported() {
        let guard = guarded(
            "from kinds import what_am_i as sce_what_am_i",
            "sce_what_am_i",
            Language::Python,
            "what_am_i",
            "kinds.what_am_i",
            0xab,
        );
        assert_eq!(guard.extern_check, "");
        assert_eq!(
            guard.include_stmt,
            "from kinds import what_am_i as sce_what_am_i\n\
             from kinds.what_am_i import SCE_DOCUMENT_DIGEST as _sce_document_digest_what_am_i\n\
             if _sce_document_digest_what_am_i != 0x00000000000000ab:\n    \
             raise ImportError(\n        \
             \"kinds.what_am_i is not the unit of what_am_i this unit was generated against: \"\n        \
             f\"its SCE_DOCUMENT_DIGEST is {_sce_document_digest_what_am_i:#018x}, not \
             0x00000000000000ab; \"\n        \
             \"generate both from one revision of what_am_i (docs/adr/0174)\"\n    \
             )\n\
             del _sce_document_digest_what_am_i"
        );
    }

    #[test]
    fn a_swift_path_is_one_module() {
        for good in ["Kinds", "kinds", "_Kinds", "Kinds2"] {
            assert_eq!(swift_module_fault(good), None, "{good}");
        }
        for bad in [
            "",
            "Kinds.WhatAmI",
            "Kinds/what_am_i",
            "2Kinds",
            "class",
            "_",
        ] {
            assert!(swift_module_fault(bad).is_some(), "{bad}");
        }
    }

    #[test]
    fn a_swift_import_is_held_to_the_digest_of_its_document_by_a_declaration_it_imports() {
        let guard = guarded(
            "import Kinds",
            "WhatAmI",
            Language::Swift,
            "what_am_i",
            "Kinds",
            0xab,
        );
        assert_eq!(guard.include_stmt, "import Kinds");
        assert_eq!(
            guard.extern_check,
            "// Kinds holds the unit of what_am_i this unit was generated against only\n\
             // while it declares SceDocumentDigest_WhatAmI_00000000000000ab: the import below \
             fails otherwise.\n\
             // Generate both from one revision of what_am_i (docs/adr/0174).\n\
             import enum Kinds.SceDocumentDigest_WhatAmI_00000000000000ab"
        );
    }

    #[test]
    fn a_kotlin_path_is_the_package_its_document_is_generated_in() {
        assert_eq!(
            kotlin_package_fault("what_am_i", "com.sce.generated.what_am_i"),
            None
        );
        assert_eq!(
            kotlin_package_fault("WhatAmI", "com.sce.generated.what_am_i"),
            None
        );
        for bad in [
            "com.example.what_am_i",
            "com.sce.generated",
            "com.sce.generated.what_am_i.*",
            "",
        ] {
            let why = kotlin_package_fault("what_am_i", bad)
                .unwrap_or_else(|| panic!("{bad} is taken as the package of what_am_i"));
            assert!(why.contains("com.sce.generated.what_am_i"), "{why}");
        }
        let elsewhere = externs(&[("what_am_i", "com.example.what_am_i")]);
        let Err(GenerateError::ExternPathMalformed { language, .. }) =
            check(&elsewhere, Language::Kotlin)
        else {
            panic!("a package the document is not generated in is taken");
        };
        assert_eq!(language, "kotlin");
    }

    #[test]
    fn a_kotlin_import_is_held_to_the_digest_of_its_document_by_a_name_it_imports() {
        let guard = guarded(
            "import com.sce.generated.what_am_i.*",
            "WhatAmI",
            Language::Kotlin,
            "what_am_i",
            "com.sce.generated.what_am_i",
            0xab,
        );
        assert_eq!(
            guard.extern_check,
            "// com.sce.generated.what_am_i is the unit of what_am_i this unit was generated \
             against only while\n\
             // it declares SCE_DOCUMENT_DIGEST_00000000000000ab: the import below is unresolved \
             otherwise.\n\
             // Generate both from one revision of what_am_i (docs/adr/0174).\n\
             import com.sce.generated.what_am_i.SCE_DOCUMENT_DIGEST_00000000000000ab"
        );
        assert_eq!(
            guard.include_stmt,
            format!(
                "import com.sce.generated.what_am_i.*\n{}",
                guard.extern_check
            )
        );
    }

    fn unit(name: &str, kind: UnitKind, role: Role, imported: bool) -> Unit {
        Unit {
            document: format!("{name}.scxml"),
            identity: format!("{name}.scxml"),
            name: name.to_string(),
            kind,
            seam: false,
            role,
            reached_from: Vec::new(),
            reads: Vec::new(),
            imported,
            instance: None,
        }
    }

    /// A walk of `is_first`, which imports `what_am_i`.
    fn walked() -> Vec<Unit> {
        vec![
            unit("is_first", UnitKind::Forge, Role::Named, false),
            unit("what_am_i", UnitKind::Forge, Role::Imported, true),
        ]
    }

    #[test]
    fn a_name_the_set_imports_is_taken() {
        let named = externs(&[("what_am_i", "::codecs::what_am_i")]);
        assert!(check_set(&named, &walked()).is_ok());
    }

    #[test]
    fn a_name_no_document_of_the_set_imports_is_refused() {
        let named = externs(&[("who_am_i", "::codecs::who_am_i")]);
        let Err(GenerateError::ExternUnused { document, imported }) = check_set(&named, &walked())
        else {
            panic!("a name nothing imports is taken");
        };
        assert_eq!(document, "who_am_i");
        assert_eq!(imported, vec!["what_am_i".to_string()]);
        // The document generated is no import of the set, so it is not one either.
        let named = externs(&[("is_first", "::codecs::is_first")]);
        assert!(matches!(
            check_set(&named, &walked()),
            Err(GenerateError::ExternUnused { .. })
        ));
    }

    #[test]
    fn a_statechart_is_never_named_by_its_path() {
        let units = vec![
            unit("host", UnitKind::Forge, Role::Named, false),
            unit("door", UnitKind::Statechart, Role::Imported, true),
        ];
        let named = externs(&[("door", "::machines::door")]);
        let Err(GenerateError::ExternNotImportable { document, kind }) = check_set(&named, &units)
        else {
            panic!("a statechart is taken as an extern unit");
        };
        assert_eq!((document.as_str(), kind.as_str()), ("door", "statechart"));
    }

    #[test]
    fn only_an_imported_forge_unit_the_mapping_names_is_left_to_its_path() {
        let named = externs(&[
            ("what_am_i", "::codecs::what_am_i"),
            ("is_first", "::x::is_first"),
        ]);
        let units = walked();
        assert!(written_elsewhere(&named, &units[1]));
        // Named by the caller: generated as asked.
        assert!(!written_elsewhere(&named, &units[0]));
        assert!(!written_elsewhere(&BTreeMap::new(), &units[1]));
        let chart = unit("what_am_i", UnitKind::Statechart, Role::Imported, true);
        assert!(!written_elsewhere(&named, &chart));
    }

    #[test]
    fn a_unit_of_the_test_profile_refuses_a_mapping_by_name_past_its_lanes() {
        let GenerateError::UnsupportedFeature { detail, .. } =
            test_profile_refused(ForgeKind::TestTemplate, "job_request", Language::Kotlin)
        else {
            panic!("a test template's refusal is no refusal of a feature");
        };
        assert!(
            detail.contains("'job_request'")
                && detail.contains("test-template")
                && detail.contains("on the rust lane alone, not yet on the kotlin lane"),
            "{detail}"
        );
    }

    #[test]
    fn a_statechart_refuses_a_mapping_by_name_past_its_lanes() {
        let GenerateError::UnsupportedFeature { detail, .. } = statechart_refused(Language::Go)
        else {
            panic!("a statechart's refusal is no refusal of a feature");
        };
        assert!(
            detail.contains("statechart")
                && detail.contains("on the cpp and rust lanes alone, not yet on the go lane")
                && detail.contains(RECORD),
            "{detail}"
        );
    }

    #[test]
    fn the_units_resolve_an_identity_and_hold_each_unit_to_its_digest() {
        let mut units = ExternUnits::default();
        assert!(units.is_empty());
        assert!(units.options_for("mood").externs.is_empty());
        units.units.insert(
            "mood".to_string(),
            ExternUnit {
                path: "::kinds::mood".to_string(),
                digest: 0xab,
            },
        );
        assert!(!units.is_empty());
        assert_eq!(
            units.options_for("Mood").externs,
            BTreeMap::from([("Mood".to_string(), "::kinds::mood".to_string())])
        );
        assert!(units.options_for("frame").externs.is_empty());
        assert_eq!(
            units.rust_checks(),
            vec![rust_check("mood", "::kinds::mood", 0xab)]
        );
    }

    #[test]
    fn a_cpp_check_is_the_assertion_a_guarded_include_writes() {
        let check = c_family_check(Language::Cpp, "what_am_i", "codecs/what_am_i.h", 0xab);
        assert!(
            check.starts_with(
                "static_assert(SCE_DOCUMENT_DIGEST_WHAT_AM_I == 0x00000000000000abULL"
            ),
            "{check}"
        );
        let guarded = guarded(
            "#include \"codecs/what_am_i.h\"",
            "SCE::Generated::WhatAmI",
            Language::Cpp,
            "what_am_i",
            "codecs/what_am_i.h",
            0xab,
        );
        assert_eq!(
            guarded.include_stmt,
            format!("#include \"codecs/what_am_i.h\"\n{check}")
        );
        assert!(
            c_family_check(Language::C11, "what_am_i", "codecs/what_am_i.h", 0xab)
                .starts_with("_Static_assert(")
        );
    }

    #[test]
    fn a_rust_import_is_held_to_the_digest_of_its_document() {
        let line = guarded(
            "use ::codecs::what_am_i;",
            "what_am_i",
            Language::Rust,
            "what_am_i",
            "::codecs::what_am_i",
            0xab,
        );
        assert_eq!(line.extern_check, "");
        let line = line.include_stmt;
        assert!(line.starts_with("use ::codecs::what_am_i;\n"), "{line}");
        assert!(
            line.contains("::codecs::what_am_i::SCE_DOCUMENT_DIGEST == 0x00000000000000ab"),
            "{line}"
        );
        assert!(
            line.contains("generate both from one revision of what_am_i"),
            "{line}"
        );
    }
}
