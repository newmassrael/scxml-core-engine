// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The imports of a models manifest (docs/adr/0220): modules another
//! manifest declares, which a model of this one extends, instantiates or
//! refines, read from that manifest and judged by it, never here.
//!
//! An import names a manifest by a path relative to the importing manifest's
//! directory, as every path of a models manifest is (docs/adr/0146, D1), and
//! the modules it takes from it by name (D1). Each module taken is one that
//! manifest declares as a model, so one its own judgement judges (D2); every
//! module it reads, beside that manifest or taken by that manifest's own
//! imports, comes with it. A run of the importing manifest is given them
//! beside its own modules, and its judgement assumes them as their manifest
//! judges them: the report says so, module by module, with the digest of
//! what was assumed.
//!
//! The digest (D3) is of content alone: each module taken, its declaration
//! by its own manifest, and the text of every module that comes with it. The
//! importing manifest records it beside the counts it records, and
//! `--record` writes both, so a change on the other side changes the key,
//! and a manifest whose counts were measured over other modules is refused
//! before any tool runs (`formal/import-changed`).
//!
//! Every file is read through `crate::confine` (D5): a caller that confines
//! the judge to a folder confines its imports with it, and an import outside
//! the folder is answered as a file that is not there. A module is found by
//! its name beside the manifest that declares it, never by listing a folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::discharge::KeyInputs;
use super::document_model::SEMANTICS_MODULES;
use super::models::{self, Manifest, Model, Report};
use super::symbolic;
use super::tla_lex;
use super::FormalError;
use crate::confine;

/// One import of a models manifest, as
/// `schemas/sce-formal-models.v1.schema.json` describes it. A key the judge
/// does not know is kept in `other` and refused by [`declared`].
#[derive(Debug, Clone, Deserialize)]
pub struct Import {
    /// The manifest the modules are taken from, by a path relative to the
    /// importing manifest's directory.
    pub manifest: String,
    /// The modules taken, each one that manifest declares as a model.
    #[serde(default)]
    pub modules: Vec<String>,
    /// The digest of what is taken, as `--record` wrote it (D3).
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// A file the judge read: where it read it, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The path it was read at: the directory of the manifest it was read
    /// for, as the judge was given it, joined with the file's name.
    pub path: PathBuf,
    pub text: String,
}

/// One import as it was resolved: what it takes and its digest.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The path the import names, as it names it.
    pub manifest: String,
    /// The declaration of each module taken, by its own manifest.
    pub models: Vec<Model>,
    /// Each module a run is given for the import, by file name, with where
    /// it was read: each module taken and each it reads, but a module of the
    /// semantics, which the judge stages into every run itself.
    pub files: BTreeMap<String, Source>,
    /// Each manifest read to resolve it: the one it names, then those its
    /// own imports name, in turn.
    pub manifests: Vec<Source>,
    /// The digest of what it takes (D3).
    pub digest: String,
    /// The digest the importing manifest records of it.
    pub recorded: Option<String>,
}

/// What a models manifest imports, resolved; nothing for one that imports
/// nothing.
#[derive(Debug, Clone, Default)]
pub struct Imported {
    pub imports: Vec<Resolved>,
}

impl Imported {
    /// Every module a run is given beside the manifest's own, each once, by
    /// file name and text.
    pub fn files(&self) -> Vec<(String, String)> {
        self.brought()
            .into_iter()
            .map(|(name, source)| (name.to_string(), source.text.clone()))
            .collect()
    }

    /// Every module a run is given beside the manifest's own, each once, by
    /// file name, with where it was read.
    pub fn brought(&self) -> BTreeMap<&str, &Source> {
        let mut files: BTreeMap<&str, &Source> = BTreeMap::new();
        for resolved in &self.imports {
            for (name, source) in &resolved.files {
                files.entry(name.as_str()).or_insert(source);
            }
        }
        files
    }

    /// Every manifest read to resolve the imports, each as often as an
    /// import reads it.
    pub fn manifests(&self) -> impl Iterator<Item = &Source> {
        self.imports.iter().flat_map(|resolved| &resolved.manifests)
    }

    /// The declaration of `module` by the manifest it is imported from,
    /// where an import takes it.
    pub fn declaration(&self, module: &str) -> Option<&Model> {
        self.imports
            .iter()
            .flat_map(|resolved| &resolved.models)
            .find(|model| model.module == module)
    }

    /// Each module the imports take, with the path of the manifest it is
    /// taken from, as the import names it.
    pub fn taken(&self) -> impl Iterator<Item = (&str, &str)> {
        self.imports.iter().flat_map(|resolved| {
            resolved
                .models
                .iter()
                .map(move |model| (model.module.as_str(), resolved.manifest.as_str()))
        })
    }

    /// Whether a module the imports bring extends or instantiates a
    /// standard module of Apalache's, which TLC is given from the pinned
    /// Apalache ([`models::extends_apalache`]).
    pub fn extends_apalache(&self) -> bool {
        self.imports
            .iter()
            .flat_map(|resolved| resolved.files.values())
            .map(|source| source.text.as_str())
            .any(models::extends_apalache)
    }

    /// What a judgement of the importing manifest assumes, one line for
    /// each module taken (D2): that its own manifest judges it, at the
    /// digest of what was taken.
    pub fn assumptions(&self) -> Vec<String> {
        self.imports
            .iter()
            .flat_map(|resolved| {
                resolved.models.iter().map(move |model| {
                    format!(
                        "assume {} of {}, sha256 {}: judged by that manifest, not here",
                        model.module, resolved.manifest, resolved.digest
                    )
                })
            })
            .collect()
    }

    /// The digest of each import, by the path it names, which `--record`
    /// writes ([`record_digests`]).
    pub fn digests(&self) -> Vec<(String, String)> {
        self.imports
            .iter()
            .map(|resolved| (resolved.manifest.clone(), resolved.digest.clone()))
            .collect()
    }

    /// Refuse the imports whose digest the manifest `manifest` records is
    /// not the one they give now (`formal/import-changed`; D3), each line
    /// sent to `report`. An import that records none is a problem of the
    /// declaration ([`declared`]), not a change.
    pub fn unchanged(&self, manifest: &str, report: &mut Report<'_>) -> Result<(), FormalError> {
        let findings: Vec<String> = self
            .imports
            .iter()
            .filter_map(|resolved| {
                let recorded = resolved.recorded.as_deref()?;
                (recorded != resolved.digest).then(|| {
                    format!(
                        "{}: sha256 {} recorded, and its modules now give {}",
                        resolved.manifest,
                        short(recorded),
                        short(&resolved.digest)
                    )
                })
            })
            .collect();
        if findings.is_empty() {
            return Ok(());
        }
        for finding in &findings {
            (report.out)(&format!("FAIL {finding}"));
        }
        Err(FormalError::ImportChanged {
            manifest: manifest.to_string(),
            findings,
        })
    }
}

/// The first twelve digits of a digest, as a finding shows it.
fn short(digest: &str) -> &str {
    digest.get(..12).unwrap_or(digest)
}

/// Resolve every import of `manifest`, the manifest at `path`: each manifest
/// it names read, with what that one imports in turn, and each module it
/// takes with every module that module reads.
///
/// An import refused is refused by name (D4): one that resolves to no
/// manifest the judge may read, an import that leads back to a manifest on
/// the way to it, one that takes a module its manifest does not declare, and
/// a name held by an imported module and by another. The first of those
/// kinds found, in that order, is the judgement's failure, with every finding
/// of that kind, each line sent to `report`: a path that resolves comes before
/// what it holds, and what it holds before what it clashes with.
pub fn resolve(
    path: &Path,
    manifest: &Manifest,
    report: &mut Report<'_>,
) -> Result<Imported, FormalError> {
    if manifest.imports.is_empty() {
        return Ok(Imported::default());
    }
    let shown = path.display().to_string();
    let mut resolver = Resolver::default();
    let way = vec![(identity(path), shown.clone())];
    let imports: Vec<Resolved> = manifest
        .imports
        .iter()
        .filter_map(|import| resolver.import(path, &shown, import, &way))
        .collect();
    resolver.gathered(path, &shown, manifest, &imports);
    match resolver.failure(&shown) {
        Some((failure, findings)) => {
            for finding in &findings {
                (report.out)(&format!("FAIL {finding}"));
            }
            Err(failure)
        }
        None => Ok(Imported { imports }),
    }
}

/// What the imports of a judgement ran into, by kind, each finding once.
#[derive(Debug, Default)]
struct Resolver {
    unresolved: Vec<String>,
    cycle: Vec<String>,
    undeclared: Vec<String>,
    clash: Vec<String>,
}

/// Add `finding` to `findings` where it is not there: a manifest two
/// imports reach is resolved twice, and says the same thing each time.
fn found(findings: &mut Vec<String>, finding: String) {
    if !findings.contains(&finding) {
        findings.push(finding);
    }
}

/// A manifest on the way to an import: what the file system says it is,
/// and the path a finding names it by.
type OnTheWay = (PathBuf, String);

/// How the findings of one kind leave as the judgement's failure.
type Failure = fn(String, Vec<String>) -> FormalError;

impl Resolver {
    /// The failure of the first kind with findings, in the order of
    /// [`resolve`], and its findings.
    fn failure(self, manifest: &str) -> Option<(FormalError, Vec<String>)> {
        let kinds: [(Vec<String>, Failure); 4] = [
            (
                self.unresolved,
                |manifest: String, findings: Vec<String>| FormalError::ImportUnresolved {
                    manifest,
                    findings,
                },
            ),
            (self.cycle, |manifest: String, findings: Vec<String>| {
                FormalError::ImportCycle { manifest, findings }
            }),
            (
                self.undeclared,
                |manifest: String, findings: Vec<String>| FormalError::ImportUndeclared {
                    manifest,
                    findings,
                },
            ),
            (self.clash, |manifest: String, findings: Vec<String>| {
                FormalError::ImportClash { manifest, findings }
            }),
        ];
        let (findings, failure) = kinds
            .into_iter()
            .find(|(findings, _)| !findings.is_empty())?;
        Some((failure(manifest.to_string(), findings.clone()), findings))
    }

    /// Resolve `import` of the manifest at `from`, which a finding names
    /// `from_label`, past the manifests `way` names; none where it resolves
    /// to no manifest.
    fn import(
        &mut self,
        from: &Path,
        from_label: &str,
        import: &Import,
        way: &[OnTheWay],
    ) -> Option<Resolved> {
        let label = format!("{from_label} imports {}", import.manifest);
        let named = Path::new(&import.manifest);
        if named.is_absolute() {
            found(
                &mut self.unresolved,
                format!("{label}: a path is relative to the manifest that names it"),
            );
            return None;
        }
        let path = directory_of(from).join(named);
        let text = match confine::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                found(&mut self.unresolved, format!("{label}: not read: {e}"));
                return None;
            }
        };
        let identity = identity(&path);
        if let Some(at) = way.iter().position(|(on, _)| *on == identity) {
            let mut names: Vec<&str> = way[at..].iter().map(|(_, name)| name.as_str()).collect();
            names.push(&import.manifest);
            found(&mut self.cycle, circle(&names));
            return None;
        }
        let value: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(e) => {
                found(
                    &mut self.unresolved,
                    format!("{label}: not a models manifest: {e}"),
                );
                return None;
            }
        };
        let theirs: Manifest = match serde_json::from_value(value.clone()) {
            Ok(theirs) => theirs,
            Err(e) => {
                found(
                    &mut self.unresolved,
                    format!("{label}: not a models manifest: {e}"),
                );
                return None;
            }
        };
        if theirs.v != Some(Value::from(1)) {
            let given = theirs
                .v
                .as_ref()
                .map_or("none".to_string(), Value::to_string);
            found(
                &mut self.unresolved,
                format!("{label}: a manifest of version {given}, and this judge reads version 1"),
            );
            return None;
        }
        let mut onward = way.to_vec();
        onward.push((identity, import.manifest.clone()));
        let nested: Vec<Resolved> = theirs
            .imports
            .iter()
            .filter_map(|nested| self.import(&path, &import.manifest, nested, &onward))
            .collect();
        let library = self.gathered(&path, &import.manifest, &theirs, &nested);
        let mut names: Vec<&String> = import.modules.iter().collect();
        names.sort();
        names.dedup();
        let mut models = Vec::new();
        let mut declarations: Vec<(&str, Value)> = Vec::new();
        let mut files = BTreeMap::new();
        for name in names {
            let Some(at) = theirs.models.iter().position(|model| &model.module == name) else {
                found(
                    &mut self.undeclared,
                    format!("{label}: takes {name}, which it does not declare"),
                );
                continue;
            };
            models.push(theirs.models[at].clone());
            declarations.push((name.as_str(), value["models"][at].clone()));
            self.read_module(name, directory_of(&path), &library, &label, &mut files);
        }
        let manifests = std::iter::once(Source { path, text })
            .chain(nested.into_iter().flat_map(|nested| nested.manifests))
            .collect();
        Some(Resolved {
            manifest: import.manifest.clone(),
            models,
            digest: digest(&declarations, &files),
            files,
            manifests,
            recorded: import.sha256.clone(),
        })
    }

    /// Every module the imports `resolved` of `manifest`, the manifest at
    /// `path` that a finding names `label`, bring, each once by its file name.
    /// A name two of them bring with other texts, one a module beside the
    /// manifest holds, or one of a module the manifest declares is a clash.
    fn gathered(
        &mut self,
        path: &Path,
        label: &str,
        manifest: &Manifest,
        resolved: &[Resolved],
    ) -> BTreeMap<String, Source> {
        let dir = directory_of(path);
        let mut brought: BTreeMap<String, (String, Source)> = BTreeMap::new();
        for import in resolved {
            for (name, source) in &import.files {
                if let Some((by, held)) = brought.get(name) {
                    if held.text != source.text {
                        found(
                            &mut self.clash,
                            format!(
                                "{name}: brought by {by} and by {}, with other texts",
                                import.manifest
                            ),
                        );
                    }
                    continue;
                }
                if confine::exists(&dir.join(name)) {
                    found(
                        &mut self.clash,
                        format!("{name}: brought by {}, and beside {label}", import.manifest),
                    );
                }
                brought.insert(name.clone(), (import.manifest.clone(), source.clone()));
            }
        }
        for module in declared_modules(manifest) {
            if let Some((by, _)) = brought.get(&format!("{module}.tla")) {
                found(
                    &mut self.clash,
                    format!("{module}: declared by {label}, and brought by {by}"),
                );
            }
        }
        brought
            .into_iter()
            .map(|(name, (_, source))| (name, source))
            .collect()
    }

    /// Read `name` and every module it reads by `EXTENDS` and `INSTANCE` into
    /// `files`: each beside its manifest in `dir` first, else among the modules
    /// that manifest's own imports bring (`library`). A module found in
    /// neither is a standard module of the tool, and is left out, as
    /// `tla_lex::closure` leaves it out; so is a module of the semantics,
    /// which the judge stages into every run. `name` itself, which its
    /// manifest declares, has a text, or the import does not resolve.
    fn read_module(
        &mut self,
        name: &str,
        dir: &Path,
        library: &BTreeMap<String, Source>,
        label: &str,
        files: &mut BTreeMap<String, Source>,
    ) {
        let mut waiting = vec![name.to_string()];
        while let Some(module) = waiting.pop() {
            let file = format!("{module}.tla");
            if files.contains_key(&file) || is_semantics(&module) {
                continue;
            }
            let beside = dir.join(&file);
            let source = if confine::exists(&beside) {
                match confine::read_to_string(&beside) {
                    Ok(text) => Source { path: beside, text },
                    Err(e) => {
                        found(
                            &mut self.unresolved,
                            format!("{label}: {file} not read: {e}"),
                        );
                        continue;
                    }
                }
            } else if let Some(source) = library.get(&file) {
                source.clone()
            } else {
                if module == name {
                    found(
                        &mut self.unresolved,
                        format!("{label}: declares {name}, and has no {file} beside it"),
                    );
                }
                continue;
            };
            let read = tla_lex::read(&source.text);
            waiting.extend(read.extends.into_iter().chain(read.instances));
            files.insert(file, source);
        }
    }
}

/// Whether `module` is a module of the semantics the judge carries.
fn is_semantics(module: &str) -> bool {
    SEMANTICS_MODULES
        .iter()
        .any(|(semantic, _)| *semantic == module)
}

/// The modules `manifest` declares: each model's, and each a symbolic run
/// names in its place.
fn declared_modules(manifest: &Manifest) -> BTreeSet<&str> {
    manifest
        .models
        .iter()
        .flat_map(|model| std::iter::once(model.module.as_str()).chain(symbolic::modules(model)))
        .collect()
}

/// A circle of imports, said manifest by manifest: the first imports the
/// second, which imports the next, to the last, which is the first again.
fn circle(names: &[&str]) -> String {
    let rest: Vec<String> = names
        .iter()
        .skip(2)
        .map(|name| format!(", which imports {name}"))
        .collect();
    format!(
        "{} imports {}{}",
        names.first().copied().unwrap_or_default(),
        names.get(1).copied().unwrap_or_default(),
        rest.concat()
    )
}

/// What the file system says the manifest at `path` is, so that two paths
/// to one manifest are one: its canonical path, or the path as written
/// where it has none.
fn identity(path: &Path) -> PathBuf {
    confine::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The directory of the manifest at `path`, which its paths are read
/// relative to.
fn directory_of(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// The digest of what an import takes (D3): each module's declaration by
/// its own manifest, by the module's name, and the text of every module
/// that comes with them, by its file name, each a field of its own
/// (`KeyInputs::import`). A declaration is read as JSON with the keys of
/// each object in order and no space, so a manifest written again with
/// other spacing or another order of keys gives the same digest; a path is
/// no part of it, so a manifest moved gives the same digest too.
pub fn digest(declarations: &[(&str, Value)], files: &BTreeMap<String, Source>) -> String {
    let mut sorted: Vec<&(&str, Value)> = declarations.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut inputs = KeyInputs::import();
    for (name, declaration) in sorted {
        inputs = inputs.field(&format!("module {name}"), canonical(declaration).as_bytes());
    }
    for (name, source) in files {
        inputs = inputs.field(&format!("file {name}"), source.text.as_bytes());
    }
    inputs.key().as_str().to_string()
}

/// `value` as JSON with the keys of each object in their order and no space.
pub(super) fn canonical(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut fields: Vec<(&String, &Value)> = map.iter().collect();
            fields.sort_by(|a, b| a.0.cmp(b.0));
            let written: Vec<String> = fields
                .into_iter()
                .map(|(key, value)| format!("{}:{}", Value::from(key.as_str()), canonical(value)))
                .collect();
            format!("{{{}}}", written.join(","))
        }
        Value::Array(items) => {
            let written: Vec<String> = items.iter().map(canonical).collect();
            format!("[{}]", written.join(","))
        }
        other => other.to_string(),
    }
}

/// Whether `digest` is a digest as `--record` writes one: 64 lowercase
/// hexadecimal digits.
fn is_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// What is wrong with the imports `manifest` declares, each as one line
/// (`formal/declaration`): an import with a key the judge does not know, one
/// that takes no module or one module twice, a manifest imported twice, a
/// module two imports take, an import that records no digest, where
/// `records` reads it, or one that is none, and a module imported that no
/// module of the manifest reads or refines, since an import is there to be
/// read or refined (D1). `beside` is each module beside the manifest, as
/// `tla_lex` reads it. A judgement that writes the digests (`--record`)
/// writes one absent.
pub(crate) fn declared(
    manifest: &Manifest,
    imported: &Imported,
    beside: &BTreeMap<String, tla_lex::Module>,
    records: models::Records,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut paths: BTreeSet<&str> = BTreeSet::new();
    let mut taken: BTreeMap<&str, &str> = BTreeMap::new();
    for import in &manifest.imports {
        let named = import.manifest.as_str();
        if !paths.insert(named) {
            problems.push(format!("import {named}: declared twice"));
        }
        if !import.other.is_empty() {
            let unknown: BTreeSet<String> = import.other.keys().cloned().collect();
            problems.push(format!(
                "import {named}: unknown keys {}",
                models::listed(&unknown)
            ));
        }
        if import.modules.is_empty() {
            problems.push(format!("import {named}: takes no module"));
        }
        let mut once: BTreeSet<&str> = BTreeSet::new();
        for module in &import.modules {
            if !once.insert(module.as_str()) {
                problems.push(format!("import {named}: takes {module} twice"));
                continue;
            }
            match taken.insert(module.as_str(), named) {
                Some(by) if by != named => {
                    problems.push(format!("{module}: imported from {by} and from {named}"));
                }
                _ => {}
            }
        }
        match import.sha256.as_deref() {
            None if records == models::Records::Written => {}
            None => problems.push(format!(
                "import {named}: records no digest of what it takes: run formal models \
                 --record and read the diff"
            )),
            Some(digest) if !is_digest(digest) => problems.push(format!(
                "import {named}: sha256 {digest:?} is no digest of 64 lowercase hexadecimal \
                 digits"
            )),
            Some(_) => {}
        }
    }
    let mut texts = beside.clone();
    for (name, text) in imported.files() {
        if let Some(stem) = name.strip_suffix(".tla") {
            texts
                .entry(stem.to_string())
                .or_insert_with(|| tla_lex::read(&text));
        }
    }
    let reached: BTreeSet<String> = declared_modules(manifest)
        .into_iter()
        .flat_map(|module| tla_lex::closure(module, &texts))
        .collect();
    for (module, from) in imported.taken() {
        let refined = manifest
            .models
            .iter()
            .any(|model| model.refines.as_deref() == Some(module));
        if !refined && !reached.contains(module) {
            problems.push(format!(
                "{module}: imported from {from}, and no module of the manifest reads or \
                 refines it"
            ));
        }
    }
    problems
}

/// `text` with the digest of each import `digests` names, by the path it
/// names, set to the one given, and nothing else of it moved: replaced where
/// the import records one, and written after its path where it records none.
/// What is written is read back and must be the manifest with those digests.
pub fn record_digests(text: &str, digests: &[(String, String)]) -> Result<String, String> {
    let mut written = text.to_string();
    let mut expected: Value =
        serde_json::from_str(text).map_err(|e| format!("not a models manifest: {e}"))?;
    for (manifest, digest) in digests {
        let imports = expected.get_mut("imports").and_then(Value::as_array_mut);
        for import in imports.into_iter().flatten() {
            if import["manifest"] == manifest.as_str() {
                import["sha256"] = Value::from(digest.as_str());
            }
        }
        let named = format!("\"manifest\": {}", Value::from(manifest.as_str()));
        let places: Vec<usize> = written.match_indices(&named).map(|(at, _)| at).collect();
        if places.is_empty() {
            return Err(format!("{manifest}: named nowhere in the manifest's text"));
        }
        let fitting: Vec<String> = places
            .iter()
            .filter_map(|at| with_digest(&written, *at, &named, digest))
            .filter(|edited| {
                serde_json::from_str::<Value>(edited).is_ok_and(|read| read == expected)
            })
            .collect();
        written = match <[String; 1]>::try_from(fitting) {
            Ok([edited]) => edited,
            Err(fitting) => {
                return Err(format!(
                    "{manifest}: {} places of its {} in the manifest's text take its digest",
                    fitting.len(),
                    places.len()
                ))
            }
        };
    }
    Ok(written)
}

/// `text` with the digest of the import whose path, `named`, is at byte
/// `at` set to `digest`: replaced where its object records one, and written
/// after the path where it records none, on a line of its own where the path
/// stands on one; none where the object does not open or close.
fn with_digest(text: &str, at: usize, named: &str, digest: &str) -> Option<String> {
    let start = text[..at].rfind('{')?;
    let end = at + text[at..].find('}')?;
    let field = "\"sha256\": \"";
    let mut written = text.to_string();
    if let Some(held) = text[start..end].find(field) {
        let value_at = start + held + field.len();
        let close = value_at + text[value_at..].find('"')?;
        written.replace_range(value_at..close, digest);
    } else {
        let line_start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let indent = &text[line_start..at];
        let separator = if indent.trim().is_empty() {
            format!(",\n{indent}")
        } else {
            ", ".to_string()
        };
        written.insert_str(
            at + named.len(),
            &format!("{separator}\"sha256\": \"{digest}\""),
        );
    }
    Some(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::confine::Root;
    use crate::formal::WorkDir;
    use serde_json::json;

    /// Two folders of manifests under one directory, written as a test
    /// needs them: what each test resolves is a manifest of its own.
    struct Tree {
        dir: WorkDir,
    }

    impl Tree {
        fn new() -> Self {
            Self {
                dir: WorkDir::new("test-imports").expect("a working directory"),
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().join(name)
        }

        fn put(&self, name: &str, text: &str) {
            let path = self.path(name);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            std::fs::write(path, text).expect("written");
        }

        /// A manifest at `name` that declares `modules`, each a model of
        /// one holding run, and imports `imports`.
        fn manifest(&self, name: &str, modules: &[&str], imports: Value) -> Manifest {
            let models: Vec<Value> = modules
                .iter()
                .map(|module| {
                    json!({
                        "module": module, "no_progress": "a model of one step",
                        "runs": [{"config": format!("{module}.cfg"), "expect": "holds", "states": 4}],
                    })
                })
                .collect();
            let value = json!({"v": 1, "models": models, "imports": imports});
            self.put(
                name,
                &serde_json::to_string_pretty(&value).expect("written"),
            );
            serde_json::from_value(value).expect("a manifest")
        }

        /// The service: a manifest that declares Svc, which reads Helper and
        /// a module of the semantics, beside a module nothing reads.
        fn service(&self) {
            self.manifest("service/models.json", &["Svc"], json!([]));
            self.put(
                "service/Svc.tla",
                "---- MODULE Svc ----\nEXTENDS Naturals, Helper, Values\n====\n",
            );
            self.put("service/Helper.tla", "---- MODULE Helper ----\n====\n");
            self.put("service/Unread.tla", "---- MODULE Unread ----\n====\n");
        }

        /// The consumer's manifest, which declares Client and imports
        /// `imports`; Client.tla reads Svc.
        fn consumer(&self, imports: Value) -> Manifest {
            self.put(
                "consumer/Client.tla",
                "---- MODULE Client ----\nS == INSTANCE Svc\n====\n",
            );
            self.manifest("consumer/models.json", &["Client"], imports)
        }

        fn resolved(&self, manifest: &Manifest) -> (Result<Imported, FormalError>, Vec<String>) {
            let mut lines = Vec::new();
            let resolved = {
                let mut out = |line: &str| lines.push(line.to_string());
                let mut detail = |_: &str| {};
                resolve(
                    &self.path("consumer/models.json"),
                    manifest,
                    &mut Report {
                        out: &mut out,
                        detail: &mut detail,
                    },
                )
            };
            (resolved, lines)
        }
    }

    fn import_of(modules: &[&str]) -> Value {
        json!([{"manifest": "../service/models.json", "modules": modules}])
    }

    fn findings(failure: FormalError) -> Vec<String> {
        match failure {
            FormalError::ImportUnresolved { findings, .. }
            | FormalError::ImportUndeclared { findings, .. }
            | FormalError::ImportClash { findings, .. }
            | FormalError::ImportCycle { findings, .. }
            | FormalError::ImportChanged { findings, .. } => findings,
            other => panic!("not a refusal of an import: {other}"),
        }
    }

    /// Turns red if a module taken does not bring every module it reads, or
    /// brings one it does not read, a standard module or one of the
    /// semantics, which the judge stages itself.
    #[test]
    fn a_module_taken_brings_what_it_reads_and_nothing_else() {
        let tree = Tree::new();
        tree.service();
        let manifest = tree.consumer(import_of(&["Svc"]));
        let (resolved, lines) = tree.resolved(&manifest);
        let imported = resolved.expect("resolved");
        let names: Vec<String> = imported.files().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["Helper.tla", "Svc.tla"]);
        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(
            imported.taken().collect::<Vec<_>>(),
            [("Svc", "../service/models.json")]
        );
        assert!(imported.declaration("Svc").is_some());
        assert!(imported.declaration("Helper").is_none());
        let assumed = imported.assumptions();
        assert_eq!(assumed.len(), 1);
        assert!(
            assumed[0].starts_with("assume Svc of ../service/models.json, sha256 "),
            "{assumed:?}"
        );
    }

    /// Turns red if a module a taken module reads by way of its own
    /// manifest's import is not brought with it.
    #[test]
    fn a_module_brought_by_an_import_of_the_import_comes_too() {
        let tree = Tree::new();
        tree.manifest("base/models.json", &["Base"], json!([]));
        tree.put("base/Base.tla", "---- MODULE Base ----\n====\n");
        tree.manifest(
            "service/models.json",
            &["Svc"],
            json!([{"manifest": "../base/models.json", "modules": ["Base"]}]),
        );
        tree.put(
            "service/Svc.tla",
            "---- MODULE Svc ----\nEXTENDS Base\n====\n",
        );
        let manifest = tree.consumer(import_of(&["Svc"]));
        let imported = tree.resolved(&manifest).0.expect("resolved");
        let names: Vec<String> = imported.files().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["Base.tla", "Svc.tla"]);
    }

    /// Turns red if a manifest that is not there is resolved, or refused by
    /// another name than `formal/import-unresolved`.
    #[test]
    fn an_import_of_no_manifest_is_unresolved() {
        let tree = Tree::new();
        let manifest = tree.consumer(import_of(&["Svc"]));
        let (resolved, lines) = tree.resolved(&manifest);
        let failure = resolved.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportUnresolved { .. }),
            "{failure}"
        );
        let found = findings(failure);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].contains("imports ../service/models.json: not read"),
            "{found:?}"
        );
        assert_eq!(lines, [format!("FAIL {}", found[0])]);
    }

    /// Turns red if a manifest named by an absolute path is read.
    #[test]
    fn an_import_by_an_absolute_path_is_unresolved() {
        let tree = Tree::new();
        tree.service();
        let absolute = tree.path("service/models.json").display().to_string();
        let manifest = tree.consumer(json!([{"manifest": absolute, "modules": ["Svc"]}]));
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        let found = findings(failure);
        assert!(found[0].ends_with("a path is relative to the manifest that names it"));
    }

    /// Turns red if a manifest outside the folder a caller confines the
    /// judge to is read (D5).
    #[test]
    fn an_import_outside_the_confined_folder_is_not_there() {
        let tree = Tree::new();
        tree.service();
        let manifest = tree.consumer(import_of(&["Svc"]));
        let inside = std::fs::canonicalize(tree.path("consumer")).expect("a folder");
        let (resolved, _) =
            crate::confine::within_for_test(Root::Within(inside), || tree.resolved(&manifest));
        let failure = resolved.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportUnresolved { .. }),
            "{failure}"
        );
        assert!(findings(failure)[0].contains("not read"));
    }

    /// Turns red if a module the imported manifest does not declare is
    /// taken, even where its file is there.
    #[test]
    fn a_module_the_manifest_does_not_declare_is_refused() {
        let tree = Tree::new();
        tree.service();
        let manifest = tree.consumer(import_of(&["Svc", "Helper"]));
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportUndeclared { .. }),
            "{failure}"
        );
        let shown = tree.path("consumer/models.json").display().to_string();
        assert_eq!(
            findings(failure),
            [format!(
                "{shown} imports ../service/models.json: takes Helper, which it does not declare"
            )]
        );
    }

    /// Turns red if a module an import brings may stand beside a module of
    /// the same name that the importing manifest holds.
    #[test]
    fn a_module_brought_and_held_beside_the_manifest_clashes() {
        let tree = Tree::new();
        tree.service();
        tree.put(
            "consumer/Helper.tla",
            "---- MODULE Helper ----\nX == 1\n====\n",
        );
        let manifest = tree.consumer(import_of(&["Svc"]));
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportClash { .. }),
            "{failure}"
        );
        let found = findings(failure);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].starts_with("Helper.tla: brought by ../service/models.json, and beside "),
            "{found:?}"
        );
    }

    /// Turns red if two imports may bring one name with two texts, or if
    /// one module two imports bring alike is refused.
    #[test]
    fn two_imports_clash_only_where_their_texts_differ() {
        let tree = Tree::new();
        tree.service();
        tree.manifest("other/models.json", &["Other"], json!([]));
        tree.put(
            "other/Other.tla",
            "---- MODULE Other ----\nEXTENDS Helper\n====\n",
        );
        tree.put("other/Helper.tla", "---- MODULE Helper ----\n====\n");
        tree.put(
            "consumer/Client.tla",
            "---- MODULE Client ----\nEXTENDS Svc, Other\n====\n",
        );
        let imports = json!([
            {"manifest": "../service/models.json", "modules": ["Svc"]},
            {"manifest": "../other/models.json", "modules": ["Other"]},
        ]);
        let manifest = tree.manifest("consumer/models.json", &["Client"], imports);
        assert!(
            tree.resolved(&manifest).0.is_ok(),
            "one text twice is one module"
        );
        tree.put(
            "other/Helper.tla",
            "---- MODULE Helper ----\nY == 2\n====\n",
        );
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportClash { .. }),
            "{failure}"
        );
        assert_eq!(
            findings(failure),
            [
                "Helper.tla: brought by ../service/models.json and by ../other/models.json, \
              with other texts"
            ]
        );
    }

    /// Turns red if a module the importing manifest declares may be
    /// brought by an import too.
    #[test]
    fn a_module_declared_and_brought_clashes() {
        let tree = Tree::new();
        tree.service();
        tree.put("consumer/Svc.tla", "---- MODULE Svc ----\n====\n");
        let manifest = tree.manifest("consumer/models.json", &["Svc"], import_of(&["Svc"]));
        let found = findings(tree.resolved(&manifest).0.expect_err("refused"));
        assert!(
            found.iter().any(|f| f.starts_with("Svc: declared by ")
                && f.ends_with("and brought by ../service/models.json")),
            "{found:?}"
        );
    }

    /// Turns red if an import that leads back to the importing manifest is
    /// followed, or refused by another name than `formal/import-cycle`.
    #[test]
    fn an_import_that_leads_back_is_a_cycle() {
        let tree = Tree::new();
        tree.manifest(
            "service/models.json",
            &["Svc"],
            json!([{"manifest": "../consumer/models.json", "modules": ["Client"]}]),
        );
        tree.put("service/Svc.tla", "---- MODULE Svc ----\n====\n");
        let manifest = tree.consumer(import_of(&["Svc"]));
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportCycle { .. }),
            "{failure}"
        );
        let shown = tree.path("consumer/models.json").display().to_string();
        assert_eq!(
            findings(failure),
            [format!(
                "{shown} imports ../service/models.json, which imports ../consumer/models.json"
            )]
        );
    }

    /// Turns red if a path that does not resolve is not said before a
    /// module that is not declared: the first kind found is the failure.
    #[test]
    fn a_path_that_does_not_resolve_is_said_first() {
        let tree = Tree::new();
        tree.service();
        let imports = json!([
            {"manifest": "../service/models.json", "modules": ["Nothing"]},
            {"manifest": "../absent/models.json", "modules": ["Absent"]},
        ]);
        let manifest = tree.consumer(imports);
        let failure = tree.resolved(&manifest).0.expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportUnresolved { .. }),
            "{failure}"
        );
    }

    fn digest_of(tree: &Tree, manifest: &Manifest) -> String {
        tree.resolved(manifest).0.expect("resolved").imports[0]
            .digest
            .clone()
    }

    /// Turns red if the digest is not of the declaration and of the text of
    /// every module brought, or if spacing or the order of keys moves it.
    #[test]
    fn the_digest_is_of_the_declaration_and_every_text_brought() {
        let tree = Tree::new();
        tree.service();
        let manifest = tree.consumer(import_of(&["Svc"]));
        let first = digest_of(&tree, &manifest);
        assert!(is_digest(&first), "{first}");
        let service = tree.path("service/models.json");
        let text = std::fs::read_to_string(&service).expect("the service's manifest");
        let value: Value = serde_json::from_str(&text).expect("a manifest");
        tree.put(
            "service/models.json",
            &serde_json::to_string(&value).expect("written"),
        );
        assert_eq!(digest_of(&tree, &manifest), first, "spacing is no content");
        tree.put(
            "service/Unread.tla",
            "---- MODULE Unread ----\nZ == 3\n====\n",
        );
        assert_eq!(
            digest_of(&tree, &manifest),
            first,
            "a module not read is not taken"
        );
        tree.put(
            "service/Helper.tla",
            "---- MODULE Helper ----\nW == 4\n====\n",
        );
        let helper = digest_of(&tree, &manifest);
        assert_ne!(helper, first, "a module read is taken");
        tree.put(
            "service/models.json",
            &text.replace("\"states\": 4", "\"states\": 5"),
        );
        assert_ne!(
            digest_of(&tree, &manifest),
            helper,
            "the declaration is taken"
        );
    }

    /// Turns red if a field of the digest is fed another way: the value is
    /// what an independent reading of D3 gives for one module and its
    /// declaration (sha256 over the domain of the discharge key, the field
    /// `import` = `models`, then each field as its name's length, its name,
    /// its value's length and its value, lengths as eight bytes, big end
    /// first).
    #[test]
    fn the_digest_of_one_module_is_pinned() {
        let declaration = json!({
            "module": "Svc", "parts": {"Gate": "TRUE"},
            "runs": [{"config": "Svc.cfg", "expect": "holds", "states": 4}],
        });
        let files = BTreeMap::from([(
            "Svc.tla".to_string(),
            Source {
                path: PathBuf::from("Svc.tla"),
                text: "---- MODULE Svc ----\n====\n".to_string(),
            },
        )]);
        assert_eq!(
            digest(&[("Svc", declaration)], &files),
            "cacf8a236184f6bbe183cdf5e7fdb62cb493cd4b509421a28dcdade71d09cbcb"
        );
    }

    /// Turns red if an import whose recorded digest is not the one it gives
    /// now passes, or if one that records the one it gives is refused.
    #[test]
    fn an_import_changed_since_its_digest_was_recorded_is_refused() {
        let tree = Tree::new();
        tree.service();
        let manifest = tree.consumer(import_of(&["Svc"]));
        let mut imported = tree.resolved(&manifest).0.expect("resolved");
        let mut lines = Vec::new();
        let mut out = |line: &str| lines.push(line.to_string());
        let mut detail = |_: &str| {};
        let mut report = Report {
            out: &mut out,
            detail: &mut detail,
        };
        imported.imports[0].recorded = Some(imported.imports[0].digest.clone());
        assert!(imported.unchanged("models.json", &mut report).is_ok());
        imported.imports[0].recorded = Some("0".repeat(64));
        let failure = imported
            .unchanged("models.json", &mut report)
            .expect_err("refused");
        assert!(
            matches!(failure, FormalError::ImportChanged { .. }),
            "{failure}"
        );
        let found = findings(failure);
        assert!(
            found[0].starts_with("../service/models.json: sha256 000000000000 recorded"),
            "{found:?}"
        );
        assert_eq!(lines.len(), 1);
    }

    fn problems(manifest: Value, imported: &Imported) -> Vec<String> {
        problems_as(manifest, imported, models::Records::Read)
    }

    fn problems_as(manifest: Value, imported: &Imported, records: models::Records) -> Vec<String> {
        let manifest: Manifest = serde_json::from_value(manifest).expect("a manifest");
        let beside = BTreeMap::from([(
            "Client".to_string(),
            tla_lex::read("---- MODULE Client ----\nS == INSTANCE Svc\n====\n"),
        )]);
        declared(&manifest, imported, &beside, records)
    }

    fn client(imports: Value) -> Value {
        json!({"v": 1, "models": [{"module": "Client"}], "imports": imports})
    }

    fn svc_imported() -> Imported {
        Imported {
            imports: vec![Resolved {
                manifest: "../service/models.json".to_string(),
                models: vec![serde_json::from_value(json!({"module": "Svc"})).expect("a model")],
                files: BTreeMap::from([(
                    "Svc.tla".to_string(),
                    Source {
                        path: PathBuf::from("../service/Svc.tla"),
                        text: "---- MODULE Svc ----\n====\n".to_string(),
                    },
                )]),
                manifests: Vec::new(),
                digest: "a".repeat(64),
                recorded: Some("a".repeat(64)),
            }],
        }
    }

    /// Turns red if a well-formed import read by a module of the manifest
    /// is a problem of its declaration.
    #[test]
    fn an_import_read_by_a_module_of_the_manifest_is_declared() {
        let digest = "a".repeat(64);
        let imports =
            json!([{"manifest": "../service/models.json", "modules": ["Svc"], "sha256": digest}]);
        assert_eq!(
            problems(client(imports), &svc_imported()),
            Vec::<String>::new()
        );
    }

    /// Turns red if an ill-formed import is not refused by its declaration.
    #[test]
    fn an_ill_formed_import_is_a_problem_of_the_declaration() {
        let found = problems(
            client(json!([
                {"manifest": "../service/models.json", "modules": ["Svc", "Svc"], "sha256": "ABC", "path": "x"},
                {"manifest": "../service/models.json", "modules": []},
            ])),
            &svc_imported(),
        );
        for expected in [
            "import ../service/models.json: declared twice",
            "import ../service/models.json: unknown keys",
            "import ../service/models.json: takes no module",
            "import ../service/models.json: takes Svc twice",
            "is no digest of 64 lowercase hexadecimal digits",
            "records no digest of what it takes",
        ] {
            assert!(
                found.iter().any(|f| f.contains(expected)),
                "{expected}: {found:?}"
            );
        }
    }

    /// A judgement that writes the digests (`--record`) writes one an import
    /// does not record, and still refuses what no record answers. Turns red if
    /// it refuses the digest it writes, or lets an import that takes no module
    /// through, or one that reads the digests lets an absent one through.
    #[test]
    fn a_judgement_that_writes_the_digests_refuses_every_other_problem() {
        let unrecorded = json!([{"manifest": "../service/models.json", "modules": ["Svc"]}]);
        let absent = "import ../service/models.json: records no digest of what it takes: run \
                      formal models --record and read the diff";
        assert!(
            problems(client(unrecorded.clone()), &svc_imported()).contains(&absent.to_string()),
            "a judgement that reads the digests refuses one absent"
        );
        assert_eq!(
            problems_as(
                client(unrecorded),
                &svc_imported(),
                models::Records::Written
            ),
            Vec::<String>::new()
        );
        let empty = json!([{"manifest": "../service/models.json", "modules": []}]);
        assert!(
            problems_as(client(empty), &svc_imported(), models::Records::Written)
                .contains(&"import ../service/models.json: takes no module".to_string()),
            "a judgement that writes the digests still refuses an import of no module"
        );
    }

    /// Turns red if one module taken by two imports is not refused.
    #[test]
    fn a_module_two_imports_take_is_a_problem_of_the_declaration() {
        let digest = "a".repeat(64);
        let found = problems(
            client(json!([
                {"manifest": "../service/models.json", "modules": ["Svc"], "sha256": digest},
                {"manifest": "../copy/models.json", "modules": ["Svc"], "sha256": digest},
            ])),
            &svc_imported(),
        );
        assert!(
            found.contains(
                &"Svc: imported from ../service/models.json and from ../copy/models.json"
                    .to_string()
            ),
            "{found:?}"
        );
    }

    /// Turns red if a module imported that nothing of the manifest reads or
    /// refines passes, or one only refined is refused.
    #[test]
    fn a_module_imported_and_unused_is_a_problem_of_the_declaration() {
        let digest = "a".repeat(64);
        let imports =
            json!([{"manifest": "../service/models.json", "modules": ["Svc"], "sha256": digest}]);
        let mut unused = client(imports);
        unused["models"][0]["module"] = json!("Lone");
        let found = problems(unused.clone(), &svc_imported());
        assert_eq!(
            found,
            [
                "Svc: imported from ../service/models.json, and no module of the manifest reads \
              or refines it"
            ]
        );
        unused["models"][0]["refines"] = json!("Svc");
        assert_eq!(problems(unused, &svc_imported()), Vec::<String>::new());
    }

    /// Turns red if a digest recorded is not set in place, or anything else
    /// of the text moves.
    #[test]
    fn record_digests_writes_each_digest_in_place() {
        let text = "{\n  \"v\": 1,\n  \"imports\": [\n    {\n      \"manifest\": \"../a/models.json\",\n      \"modules\": [\"A\"]\n    },\n    {\"manifest\": \"../b/models.json\", \"modules\": [\"B\"], \"sha256\": \"old\"}\n  ],\n  \"models\": []\n}\n";
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let written = record_digests(
            text,
            &[
                ("../a/models.json".to_string(), a.clone()),
                ("../b/models.json".to_string(), b.clone()),
            ],
        )
        .expect("written");
        assert_eq!(
            written,
            text.replace(
                "\"manifest\": \"../a/models.json\",",
                &format!("\"manifest\": \"../a/models.json\",\n      \"sha256\": \"{a}\",")
            )
            .replace("\"sha256\": \"old\"", &format!("\"sha256\": \"{b}\""))
        );
        assert_eq!(
            record_digests(&written, &[("../a/models.json".to_string(), a)]).expect("written"),
            written
        );
    }

    /// Turns red if a digest is recorded for a manifest the text does not
    /// import.
    #[test]
    fn record_digests_refuses_an_import_it_cannot_find() {
        let refused = record_digests(
            "{\"v\": 1, \"models\": []}",
            &[("../x.json".to_string(), "c".repeat(64))],
        );
        assert!(refused.expect_err("refused").contains("named nowhere"));
    }
}
