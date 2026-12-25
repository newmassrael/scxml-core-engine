// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The units of the judgement of a models manifest (docs/adr/0226): each run
//! of TLC, run of an inductive invariant, Houdini entry and symbolic run the
//! judge makes, and the declaration it judges before them, each by its name,
//! with what the judge reads when it judges it and the key of that.
//!
//! What a unit reads is one account ([`Sources::reads`]): the modules its
//! modules read by `EXTENDS` and `INSTANCE` ([`tla_lex::closure`]), beside
//! the manifest or brought by its imports, and its configurations, beside the
//! modules the judge carries into every run. The judge stages each unit with
//! exactly that and judges it over that alone (`super::models::check`), so
//! no run reads what the account leaves out; `formal models --list` prints
//! the account and its key ([`listed`]), so the list is what the judge
//! reads, and `--unit` judges the units it names. The key is defined by
//! `schemas/sce-formal-unit-list.v1.schema.json` under the word
//! [`UNIT_KEY_SCHEME`], which changes whenever the definition does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::discharge::{sha256_hex, KeyInputs};
use super::imports::{self, Imported, Source};
use super::iteration::Reader;
use super::models::{self, Manifest, Report, UnitName, Units};
use super::properties::{
    Check, Documents, Guarantee, Judged, PropertiesModule, Spec, MACROSTEPS_END, SETTLES_AGAIN,
};
use super::verdicts::{self, Reads};
use super::{houdini, inductive, tla_lex, FormalError};

/// The word that names the definition of a unit's key, which every line of
/// a list of units carries and `schemas/sce-formal-unit-list.v1.schema.json` fixes:
/// a new definition is a new word, so a key kept under the old one is never
/// read as one of the new.
pub const UNIT_KEY_SCHEME: &str = "sce-formal-unit-key.1";

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-formal-unit-list.v1.schema.json` repeats.
pub const UNIT_LIST_SCHEMA_STATUS: &str = "pre-release";

/// What the unit of a manifest's declaration is named, after the manifest's
/// file name.
const DECLARATION: &str = "declaration";

/// What the unit of a judgement of properties that says what it says of the
/// machine itself is named, after the properties module's name.
const MACHINE: &str = "machine";

/// What a judgement of properties that takes its declaration alone
/// (`formal properties --unit <file>/declaration`) says once the documents
/// are read and written as a model.
pub const PROPERTIES_DECLARED: &str = "every property is written as declared";

/// What a unit is, as a line of the list names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A run of TLC, with the runs over its graph, alone and of the promise
    /// it makes.
    Run,
    /// A run of an inductive invariant, by Apalache (docs/adr/0115, D3).
    Inductive,
    /// A Houdini entry, by Apalache (docs/adr/0156, D9).
    Houdini,
    /// A symbolic run, by Apalache (docs/adr/0156, D17).
    Symbolic,
    /// What every judgement of the manifest judges before any unit, over
    /// every file beside it and every file its imports read: its
    /// declaration, and that each import is what it records. Of a
    /// judgement of properties, the documents, read and written as a model.
    Declaration,
    /// Of a judgement of the properties of one machine, what it says of the
    /// machine itself (docs/adr/0230, D6): the bounds its search reaches,
    /// that every macrostep ends, that it settles again and keeps within the
    /// capacities declared.
    Machine,
    /// One guarantee of the properties of one machine.
    Guarantee,
    /// One invariant of the machine's own state (docs/adr/0115, D16).
    Invariant,
    /// One implementation of a seam, of a seams manifest (docs/adr/0238, D3):
    /// its body held to its seam's contracts, and each of its mutants refused.
    Implementation,
}

impl Kind {
    /// The kind's name, as a line of the list spells it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Run => "run",
            Kind::Inductive => "inductive",
            Kind::Houdini => "houdini",
            Kind::Symbolic => "symbolic",
            Kind::Declaration => DECLARATION,
            Kind::Machine => MACHINE,
            Kind::Guarantee => "guarantee",
            Kind::Invariant => "invariant",
            Kind::Implementation => "implementation",
        }
    }
}

/// Where the declaration of a unit stands in the entry of its model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The run at its place among the model's runs.
    Run(usize),
    /// The run at the second place among those of the inductive invariant
    /// at the first.
    Inductive(usize, usize),
    /// The Houdini entry at its place.
    Houdini(usize),
    /// The symbolic run at its place.
    Symbolic(usize),
}

impl Place {
    /// What the unit declared here is.
    pub fn kind(self) -> Kind {
        match self {
            Place::Run(_) => Kind::Run,
            Place::Inductive(..) => Kind::Inductive,
            Place::Houdini(_) => Kind::Houdini,
            Place::Symbolic(_) => Kind::Symbolic,
        }
    }
}

/// One unit of a manifest's judgement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Its model's module, and the run's configuration or the unit's name.
    pub name: UnitName,
    /// What it weighs in a plan of shards ([`models::shard_runs`]).
    pub weight: u64,
    /// The place of its model among the manifest's.
    pub model: usize,
    pub place: Place,
    /// The modules the judge reads it from, each with what it reads in turn.
    pub roots: Vec<String>,
    /// The configurations the judge reads it under, by file name.
    pub configs: Vec<String>,
}

impl Unit {
    /// Its name as `--list` prints it and `--unit` takes it.
    pub fn shown(&self) -> String {
        shown(&self.name)
    }
}

/// `name` as `--list` prints it and `--unit` takes it: `<module>/<unit>`.
pub fn shown(name: &UnitName) -> String {
    format!("{}/{}", name.0, name.1)
}

/// The name of the unit of the declaration of the manifest at
/// `manifest_path`: its file's name, which no module's name can be, and
/// `declaration`.
pub fn declaration_name(manifest_path: &Path) -> UnitName {
    let file = manifest_path.file_name().map_or_else(
        || manifest_path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    (file, DECLARATION.to_string())
}

/// Every unit of `manifest` a judgement of `units` takes, in the order the
/// judge judges them, model by model: each with its weight
/// ([`models::shard_runs`] says how a unit is weighed), where its
/// declaration stands, and the modules and configurations it is read from.
pub fn units_of(manifest: &Manifest, units: Units) -> Vec<Unit> {
    let mut taken: Vec<Unit> = Vec::new();
    for (model_at, model) in manifest.models.iter().enumerate() {
        let unit = |place: Place, name: String, weight: u64, root: &str, config: &str| Unit {
            name: (model.module.clone(), name),
            weight,
            model: model_at,
            place,
            roots: vec![root.to_string()],
            configs: vec![config.to_string()],
        };
        if units.takes_runs() {
            for (at, run) in model.runs.iter().enumerate() {
                let mut weight = 1;
                if run.holds() {
                    weight = (run.recorded_states().unwrap_or(0) / 1000).max(1);
                    weight *=
                        1 + u64::from(run.promise.is_some()) + u64::from(run.possible.is_some());
                }
                taken.push(unit(
                    Place::Run(at),
                    run.config.clone(),
                    weight,
                    &model.module,
                    &run.config,
                ));
            }
            for (stated_at, stated) in model.inductive.iter().enumerate() {
                for (at, run) in stated.runs.iter().enumerate() {
                    taken.push(unit(
                        Place::Inductive(stated_at, at),
                        inductive::unit_name(&stated.invariant, &run.config),
                        inductive::obligations(run).len().max(1) as u64,
                        &model.module,
                        &run.config,
                    ));
                }
            }
            for (at, entry) in model.houdini.iter().enumerate() {
                let module = entry.module_of(model);
                taken.push(unit(
                    Place::Houdini(at),
                    houdini::unit_name(module, &entry.config),
                    entry.weight(),
                    module,
                    &entry.config,
                ));
            }
        }
        if units.takes_symbolic() {
            for (at, symbolic_run) in model.symbolic.iter().enumerate() {
                taken.push(unit(
                    Place::Symbolic(at),
                    symbolic_run.unit(),
                    1,
                    symbolic_run.module(model),
                    symbolic_run.config(),
                ));
            }
        }
    }
    taken
}

/// Every file a unit of a manifest may be staged with, each by the name it
/// is staged under, with where it was read: each module and configuration
/// beside the manifest, the files its declaration is judged over
/// ([`models::files_with`]), and each module its imports bring; and every
/// module a run may read, as [`tla_lex`] reads it, the modules the judge
/// carries into every run among them, in place of a copy beside the
/// manifest, which the judge refuses where it is not the same
/// (`super::semantics_problems`).
pub struct Sources {
    files: BTreeMap<String, Source>,
    modules: BTreeMap<String, tla_lex::Module>,
}

impl Sources {
    /// The files beside the manifest in `formal`, and those `imported`
    /// brings, each read once.
    pub fn read(formal: &Path, imported: &Imported) -> Self {
        let mut files: BTreeMap<String, Source> = BTreeMap::new();
        for extension in ["tla", "cfg"] {
            for path in models::files_with(formal, extension) {
                let Some(name) = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                else {
                    continue;
                };
                let text = models::read(&path);
                files.insert(name, Source { path, text });
            }
        }
        for (name, source) in imported.brought() {
            files
                .entry(name.to_string())
                .or_insert_with(|| source.clone());
        }
        let mut modules: BTreeMap<String, tla_lex::Module> = files
            .iter()
            .filter_map(|(name, source)| {
                let module = name.strip_suffix(".tla")?;
                Some((module.to_string(), tla_lex::read(&source.text)))
            })
            .collect();
        // A unit is judged by the checkers, TLC and Apalache, so a module of
        // the semantics is read as they read it.
        for (module, text) in super::carried_modules(Reader::Checker) {
            modules.insert(module.to_string(), tla_lex::read(text));
        }
        Self { files, modules }
    }

    /// What the judge reads when it judges `unit`: each module its roots
    /// read, by `EXTENDS` and `INSTANCE`, that the judge does not carry,
    /// and each of its configurations, by the name each is staged under,
    /// with whether TLC is given Apalache's standard modules ([`Reads`]), as
    /// it is where a module read, carried or not, extends one.
    pub fn reads(&self, unit: &Unit) -> UnitReads<'_> {
        let carried = super::carried_modules(Reader::Checker);
        let mut read: Vec<String> = Vec::new();
        for root in &unit.roots {
            for module in tla_lex::closure(root, &self.modules) {
                if !read.contains(&module) {
                    read.push(module);
                }
            }
        }
        let mut modules: Vec<(String, &str)> = Vec::new();
        let mut files: Vec<(&str, &Source)> = Vec::new();
        let mut carried_extend_apalache = false;
        for module in read {
            if let Some((_, text)) = carried.iter().find(|(name, _)| *name == module) {
                carried_extend_apalache |= models::extends_apalache(text);
                continue;
            }
            if let Some((file, source)) = self.files.get_key_value(&format!("{module}.tla")) {
                modules.push((module, source.text.as_str()));
                files.push((file.as_str(), source));
            }
        }
        let mut configs: Vec<(&str, &str)> = Vec::new();
        for config in &unit.configs {
            let Some((file, source)) = self.files.get_key_value(config.as_str()) else {
                continue;
            };
            if configs.iter().any(|(staged, _)| *staged == file.as_str()) {
                continue;
            }
            configs.push((file.as_str(), source.text.as_str()));
            files.push((file.as_str(), source));
        }
        files.sort_by(|a, b| a.0.cmp(b.0));
        UnitReads {
            reads: Reads::of(modules, carried_extend_apalache),
            configs,
            files,
        }
    }
}

/// What the judge reads when it judges one unit ([`Sources::reads`]): the
/// modules it is staged with, the configurations it is read under, and each
/// of them by the name it is staged under, with where it was read.
pub struct UnitReads<'a> {
    reads: Reads<'a>,
    configs: Vec<(&'a str, &'a str)>,
    files: Vec<(&'a str, &'a Source)>,
}

impl UnitReads<'_> {
    /// Write what the unit reads into `dir`, each file by the name it is
    /// staged under, and nothing else: the judge judges the unit over `dir`
    /// alone, and each run of it is staged with the modules there beside
    /// those the judge carries (`super::stage_modules`).
    pub fn stage(&self, dir: &Path) -> Result<(), FormalError> {
        self.reads.stage(dir)?;
        for (file, text) in &self.configs {
            verdicts::stage_file(dir, file, text)?;
        }
        Ok(())
    }

    /// Whether a module the unit reads extends a standard module of
    /// Apalache's, so TLC is given the pinned Apalache's.
    pub fn apalache(&self) -> bool {
        self.reads.apalache
    }
}

/// One file a unit reads, as a line of the list names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Input {
    /// Where the judge read it: the directory of the manifest it was read
    /// for, as the judge was given that manifest, joined with its name.
    pub path: String,
    /// The lowercase hex sha256 of its bytes.
    pub sha256: String,
}

/// A package of a registry the body of an implementation is built from, as the
/// lock of its workspace holds it (`super::seams::inputs`): no file of the tree,
/// and held by the lock, which is one of the unit's inputs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    /// Where cargo takes it from, as the lock spells it.
    pub source: String,
    /// The lowercase hex sha256 of its archive, the lock's `checksum`; None for a
    /// source that has none, a repository of Git's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// One line of a list of units (`schemas/sce-formal-unit-list.v1.schema.json`): a
/// unit by its name, what it is and weighs, what the judge reads when it
/// judges it, and the key of that under the definition [`UNIT_KEY_SCHEME`]
/// names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub unit: String,
    pub kind: &'static str,
    pub weight: u64,
    pub inputs: Vec<Input>,
    /// The packages of a registry the unit is built from, of a seams manifest's
    /// Rust implementation alone. The key holds the lock that holds each.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<Package>,
    pub key: String,
    pub scheme: &'static str,
    /// The digest of the sources of the generator that listed it, which
    /// names the producer of the line (`SCE_WIRE_CONTRACTS.md`, policy 2);
    /// the key holds it as part of the judge's digest.
    pub generator: &'static str,
}

/// The list of the units of the judgement of the manifest at
/// `manifest_path` that `units` takes (`formal models --list`): the unit of its
/// declaration, then each unit in the order the judge judges them, each
/// with what the judge reads when it judges it and its key ([`Listed`]).
/// Nothing is judged and no tool is admitted; what the manifest imports is
/// resolved, and refused by name, as every judgement of it resolves it. The
/// lines are of the generator whose sources have the digest `generator`.
pub fn listed(
    generator: &'static str,
    manifest_path: &Path,
    units: Units,
    report: &mut Report<'_>,
) -> Result<Vec<Listed>, FormalError> {
    let opened = models::opened(manifest_path, report)?;
    let sources = Sources::read(&opened.formal, &opened.imported);
    let judge = Judge::of_models(generator);
    let mut listed = vec![declaration_listed(manifest_path, &opened, &sources, &judge)];
    for unit in units_of(&opened.manifest, units) {
        let read = sources.reads(&unit);
        let files: Vec<(String, &Source)> = read
            .files
            .iter()
            .map(|(file, source)| (format!("file {file}"), *source))
            .collect();
        listed.push(line_of(
            unit.place.kind(),
            unit.shown(),
            unit.weight,
            &opened.value["models"][unit.model],
            &files,
            &judge,
        ));
    }
    Ok(listed)
}

/// Write the list of the units of the judgement of the manifest at
/// `manifest_path` that `units` takes ([`listed`]) to `report`, one JSON
/// line per unit.
pub fn list(
    generator: &'static str,
    manifest_path: &Path,
    units: Units,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let listed = listed(generator, manifest_path, units, report)?;
    write_lines(&listed, report)
}

/// Write each of `listed` to `report`, one JSON line each.
pub(super) fn write_lines(listed: &[Listed], report: &mut Report<'_>) -> Result<(), FormalError> {
    for listed in listed {
        let line = serde_json::to_string(listed).map_err(|e| FormalError::ToolUnavailable {
            tool: "the list of units".to_string(),
            detail: format!("cannot write the line of {}: {e}", listed.unit),
        })?;
        (report.out)(&line);
    }
    Ok(())
}

/// The line of the unit of the declaration of `opened`, the manifest at
/// `manifest_path`: of the manifest whole, and of every file the
/// declaration and the check of what the imports record read, each module
/// and configuration beside the manifest, each module its imports bring and
/// each manifest they read.
fn declaration_listed(
    manifest_path: &Path,
    opened: &models::Opened,
    sources: &Sources,
    judge: &Judge,
) -> Listed {
    let mut files: Vec<(String, &Source)> = sources
        .files
        .iter()
        .map(|(file, source)| (format!("file {file}"), source))
        .collect();
    let mut manifests: Vec<&Source> = opened.imported.manifests().collect();
    manifests.sort_by(|a, b| a.path.cmp(&b.path));
    manifests.dedup_by(|a, b| a.path == b.path);
    files.extend(
        manifests
            .into_iter()
            .map(|source| (format!("manifest {}", source.path.display()), source)),
    );
    line_of(
        Kind::Declaration,
        shown(&declaration_name(manifest_path)),
        1,
        &opened.value,
        &files,
        judge,
    )
}

/// [`line()`] of a unit that reads `read`, each a text under the name its key
/// gives it.
fn line_of(
    kind: Kind,
    unit: String,
    weight: u64,
    entry: &Value,
    read: &[(String, &Source)],
    judge: &Judge,
) -> Listed {
    let read: Vec<Held<'_>> = read
        .iter()
        .map(|(name, source)| Held {
            name: name.clone(),
            path: source.path.to_string_lossy().into_owned(),
            bytes: source.text.as_bytes(),
        })
        .collect();
    line(kind, unit, weight, entry, &read, judge)
}

/// One file a unit reads: the name its key gives it, where it was read, and
/// its bytes.
pub(super) struct Held<'a> {
    pub name: String,
    pub path: String,
    pub bytes: &'a [u8],
}

/// The judge that lists a unit.
pub(super) struct Judge {
    /// The digest of the sources of the generator it is part of, which the
    /// line names ([`Listed::generator`]).
    pub generator: &'static str,
    /// Its own digest, which a unit's key holds: of that generator and of the
    /// tools it judges with.
    pub digest: String,
}

impl Judge {
    /// The judge of models and of properties ([`verdicts::tool_digest`]) of
    /// the generator whose sources have the digest `generator`.
    fn of_models(generator: &'static str) -> Self {
        Self {
            generator,
            digest: verdicts::tool_digest(generator),
        }
    }
}

/// The line of the unit `unit` of kind `kind`, weighing `weight`, whose
/// entry in the manifest is `entry`, which reads `read`, by `judge`
/// ([`Judge::of_models`], and of a seams manifest
/// `super::seams::judge_of`). Its key is the sha256 of, in order: the
/// tag of the discharge store's keys and the field `unit` holding
/// [`UNIT_KEY_SCHEME`] (`KeyInputs::unit`), then the fields `kind`,
/// `unit`, `judge`, `entry` (the entry as JSON with the keys of each
/// object in their order and no space) and, for each file read, its name
/// holding the lowercase hex sha256 of its bytes; each field its name's
/// length, its name, its value's length and its value, each length as eight
/// bytes, big end first.
pub(super) fn line(
    kind: Kind,
    unit: String,
    weight: u64,
    entry: &Value,
    read: &[Held<'_>],
    judge: &Judge,
) -> Listed {
    let mut key = KeyInputs::unit(UNIT_KEY_SCHEME)
        .field("kind", kind.name().as_bytes())
        .field("unit", unit.as_bytes())
        .field("judge", judge.digest.as_bytes())
        .field("entry", imports::canonical(entry).as_bytes());
    let mut inputs = Vec::new();
    for file in read {
        let sha256 = sha256_hex(file.bytes);
        key = key.field(&file.name, sha256.as_bytes());
        inputs.push(Input {
            path: file.path.clone(),
            sha256,
        });
    }
    Listed {
        unit,
        kind: kind.name(),
        weight,
        inputs,
        packages: Vec::new(),
        key: key.key().as_str().to_string(),
        scheme: UNIT_KEY_SCHEME,
        generator: judge.generator,
    }
}

/// One unit of a judgement of the properties of one machine
/// (docs/adr/0230, D6): what the judgement says of the machine itself, or of
/// one guarantee or one invariant of its own state, by its name.
struct PropertiesUnit<'w> {
    name: String,
    kind: Kind,
    /// The guarantee or the invariant it judges; none of the machine's.
    guarantee: Option<&'w Guarantee>,
}

/// Every unit of a judgement of `written`, the properties module of one
/// machine, after the unit of its documents' declaration, in the order the
/// judge says them: the machine's own, named `<module>/machine`; then each
/// guarantee and each invariant of the machine's own state, named
/// `<module>/<req>`.
fn properties_units(written: &PropertiesModule) -> Vec<PropertiesUnit<'_>> {
    let named = |req: &str| format!("{}/{req}", written.module);
    let mut taken = vec![PropertiesUnit {
        name: named(MACHINE),
        kind: Kind::Machine,
        guarantee: None,
    }];
    for (kind, guarantees) in [
        (Kind::Guarantee, &written.guarantees),
        (Kind::Invariant, &written.invariants),
    ] {
        taken.extend(guarantees.iter().map(|guarantee| PropertiesUnit {
            name: named(&guarantee.req),
            kind,
            guarantee: Some(guarantee),
        }));
    }
    taken
}

/// The name of the unit of the declaration of `documents`: their properties
/// document's file name, and `declaration` ([`declaration_name`]).
fn properties_declaration(documents: &Documents) -> String {
    shown(&declaration_name(&documents.properties.path))
}

/// The list of the units of a judgement of `written`, the properties module
/// `documents` are written as (`formal properties --list`): the unit of the
/// documents' declaration, then each unit in the order the judge says them
/// ([`properties_units`]), each with what the judge reads when it judges it
/// and its key ([`line_of`]). Nothing is judged and no tool is admitted.
///
/// The declaration reads each document. A unit of the machine or of a
/// guarantee reads each module its runs are staged with, the properties
/// module holding the definitions those runs read
/// ([`PropertiesModule::text_read_by`]), and the configuration of each run
/// it plans: of the machine, the graph of the states, which decides the
/// bounds the search reaches, every macrostep ending, settling again where
/// the environment waits, and each capacity declared; of a guarantee, the
/// graph where it is a check of the states, its own run otherwise, and the
/// runs of its parts made stronger and of its witness.
///
/// The lines are of the generator whose sources have the digest `generator`.
pub fn properties_listed(
    generator: &'static str,
    documents: &Documents,
    written: &PropertiesModule,
) -> Vec<Listed> {
    let judge = Judge::of_models(generator);
    let mut read: Vec<(String, Source)> = vec![
        document("machine", &documents.machine.path, &documents.machine.text),
        document(
            "properties",
            &documents.properties.path,
            &documents.properties.text,
        ),
        document(
            "exploration",
            &documents.exploration.path,
            &documents.exploration.text,
        ),
    ];
    for observer in &documents.observers {
        read.push(document(
            &format!("observer {}", observer.id),
            &observer.document.path,
            &observer.document.text,
        ));
    }
    if let Some(promise) = &documents.promise {
        let beside = promise.path.parent().unwrap_or(Path::new(""));
        for (module, text) in &promise.modules {
            read.push(document(
                "promise",
                &beside.join(format!("{module}.tla")),
                text,
            ));
        }
    }
    for child in &documents.children {
        if let Some(read_child) = &child.document {
            read.push(document(
                &format!("child {}", child.id),
                &read_child.path,
                &read_child.text,
            ));
        }
    }
    let read: Vec<(String, &Source)> = read
        .iter()
        .map(|(name, source)| (name.clone(), source))
        .collect();
    let mut listed = vec![line_of(
        Kind::Declaration,
        properties_declaration(documents),
        1,
        &Value::Null,
        &read,
        &judge,
    )];
    for unit in properties_units(written) {
        let (entry, operators, configs) = match unit.guarantee {
            None => machine_reads(written),
            Some(guarantee) => guarantee_reads(written, guarantee),
        };
        let mut roots: Vec<&str> = operators.iter().map(String::as_str).collect();
        roots.extend(configs.iter().map(|(_, _, text)| text.as_str()));
        let modules = written.modules();
        for (module, text) in &modules {
            if *module != written.module {
                roots.push(*text);
            }
        }
        let properties = written.text_read_by(&roots);
        let mut sources: Vec<(String, Source)> = modules
            .iter()
            .map(|(module, text)| {
                let text = if *module == written.module {
                    properties.clone()
                } else {
                    (*text).to_string()
                };
                (
                    format!("file {module}.tla"),
                    Source {
                        path: PathBuf::from(format!("{module}.tla")),
                        text,
                    },
                )
            })
            .collect();
        sources.extend(configs.into_iter().map(|(run, file, text)| {
            let named = format!("{file} [{run}]");
            (
                format!("file {named}"),
                Source {
                    path: PathBuf::from(named),
                    text,
                },
            )
        }));
        let read: Vec<(String, &Source)> = sources
            .iter()
            .map(|(name, source)| (name.clone(), source))
            .collect();
        listed.push(line_of(unit.kind, unit.name, 1, &entry, &read, &judge));
    }
    listed
}

/// A document read at `path` whose text is `text`, read as `role`, as the
/// key of a unit names it: by its role and its file's name, where it is read
/// from no part of the name.
fn document(role: &str, path: &Path, text: &str) -> (String, Source) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    (
        format!("file {role} {name}"),
        Source {
            path: path.to_path_buf(),
            text: text.to_string(),
        },
    )
}

/// What a unit reads beside the modules: its entry, the operators it states,
/// and the configuration of each run it plans, by what the run checks, the
/// file it is written as, and its text.
type UnitRuns = (Value, Vec<String>, Vec<(String, String, String)>);

/// What the unit of the machine `written` is of reads ([`UnitRuns`]).
fn machine_reads(written: &PropertiesModule) -> UnitRuns {
    let module = &written.module;
    let mut configs = vec![
        (
            "the graph of the states".to_string(),
            format!("{module}Possible.cfg"),
            written.config(Spec::Possible, Check::Nothing),
        ),
        (
            MACROSTEPS_END.to_string(),
            format!("{module}.cfg"),
            written.config(Spec::Live, Check::Property(MACROSTEPS_END)),
        ),
    ];
    if written.arrives_settled {
        configs.push((
            SETTLES_AGAIN.to_string(),
            format!("{module}.cfg"),
            written.config(Spec::Live, Check::Property(SETTLES_AGAIN)),
        ));
    }
    for capacity in written
        .capacities
        .iter()
        .filter(|capacity| capacity.declared)
    {
        let invariant = capacity.queue.invariant();
        configs.push((
            invariant.to_string(),
            format!("{module}.cfg"),
            written.config(Spec::Safe, Check::Invariant(invariant)),
        ));
    }
    let entry = serde_json::json!({
        "most": written.most,
        "arrives_settled": written.arrives_settled,
    });
    (entry, Vec::new(), configs)
}

/// What the unit of `guarantee`, of `written`, reads ([`UnitRuns`]).
fn guarantee_reads(written: &PropertiesModule, guarantee: &Guarantee) -> UnitRuns {
    let module = &written.module;
    let mut operators = vec![guarantee.operator.clone()];
    operators.extend(guarantee.witness.iter().cloned());
    operators.extend(guarantee.from.iter().cloned());
    for stronger in &guarantee.strengthened {
        operators.push(stronger.operator.clone());
        operators.extend(stronger.from.iter().cloned());
    }
    let alone = |spec: Spec, operator: &str, property: bool| {
        let check = if property {
            Check::Property(operator)
        } else {
            Check::Invariant(operator)
        };
        (
            operator.to_string(),
            format!("{module}.cfg"),
            written.config(spec, check),
        )
    };
    let graph = || {
        (
            "the graph of the states".to_string(),
            format!("{module}Possible.cfg"),
            written.config(Spec::Possible, Check::Nothing),
        )
    };
    let mut configs = Vec::new();
    match guarantee.judged {
        Judged::Invariant => {
            configs.push(graph());
            configs.push(alone(Spec::Safe, guarantee.operator.as_str(), false));
        }
        Judged::Possible => {
            configs.push(graph());
            if let Some(witness) = &guarantee.witness {
                configs.push(alone(Spec::Safe, witness.as_str(), false));
            }
        }
        Judged::Temporal | Judged::Refinement => {
            let spec = if guarantee.judged == Judged::Temporal {
                Spec::Live
            } else {
                Spec::Refine
            };
            configs.push(alone(spec, guarantee.operator.as_str(), true));
            for stronger in &guarantee.strengthened {
                configs.push(alone(spec, stronger.operator.as_str(), true));
            }
        }
        Judged::Noninterference => {
            if let Some(composed) = &written.composed {
                configs.push((
                    guarantee.operator.clone(),
                    format!("{}.cfg", composed.environment),
                    written.composed_config(&guarantee.operator),
                ));
            }
        }
    }
    let entry = serde_json::json!({
        "req": guarantee.req,
        "form": guarantee.form,
        "operator": guarantee.operator,
    });
    (entry, operators, configs)
}

/// Write the list of the units of a judgement of `written`, the properties
/// module `documents` are written as ([`properties_listed`]), to `report`,
/// one JSON line per unit.
pub fn properties_list(
    generator: &'static str,
    documents: &Documents,
    written: &PropertiesModule,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    write_lines(&properties_listed(generator, documents, written), report)
}

/// What a judgement of `written`, the properties module `documents` are
/// written as, takes of the units `named` names (`formal properties
/// --unit`; docs/adr/0230, D6).
pub enum Taken {
    /// The declaration alone: the documents were read and written as a
    /// model, and no run is made.
    Declaration,
    /// The module with the guarantees and the invariants named alone. The
    /// machine's own unit is judged with any other, since every verdict is
    /// said within the bounds its search reaches.
    Module(Box<PropertiesModule>),
}

/// What a judgement of `written` takes of the units `named` names
/// ([`Taken`]); a name of no unit of it is refused as a problem of the
/// declaration, naming it.
pub fn properties_taken(
    documents: &Documents,
    written: &PropertiesModule,
    named: &[String],
) -> Result<Taken, FormalError> {
    let declaration = properties_declaration(documents);
    let units = properties_units(written);
    let unknown: Vec<&str> = named
        .iter()
        .map(String::as_str)
        .filter(|name| *name != declaration && !units.iter().any(|unit| unit.name == *name))
        .collect();
    if !unknown.is_empty() {
        return Err(FormalError::Declaration {
            manifest: documents.properties.path.display().to_string(),
            problems: vec![format!(
                "--unit {}: no unit this judgement takes is named so; formal properties --list \
                 names each",
                unknown.join(", ")
            )],
        });
    }
    if named.iter().all(|name| *name == declaration) {
        return Ok(Taken::Declaration);
    }
    let reqs: Vec<&str> = units
        .iter()
        .filter(|unit| named.contains(&unit.name))
        .filter_map(|unit| unit.guarantee.map(|guarantee| guarantee.req.as_str()))
        .collect();
    let mut taken = written.clone();
    taken
        .guarantees
        .retain(|guarantee| reqs.contains(&guarantee.req.as_str()));
    taken
        .invariants
        .retain(|invariant| reqs.contains(&invariant.req.as_str()));
    Ok(Taken::Module(Box::new(taken)))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use crate::formal::WorkDir;

    /// The generator the lists of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
    }

    /// The list of the units of the manifest at `manifest`, every unit
    /// taken.
    fn list_of(manifest: &Path) -> Vec<Listed> {
        let mut out = |_: &str| {};
        let mut detail = |_: &str| {};
        let mut report = Report {
            out: &mut out,
            detail: &mut detail,
        };
        listed(WRITER, manifest, Units::All, &mut report).expect("a list")
    }

    /// The file names in `dir`, each with the sha256 of its bytes.
    fn staged(dir: &Path) -> BTreeMap<String, String> {
        std::fs::read_dir(dir)
            .expect("the staging directory")
            .map(|entry| {
                let path = entry.expect("an entry").path();
                let bytes = std::fs::read(&path).expect("a staged file");
                (
                    path.file_name()
                        .expect("a file name")
                        .to_string_lossy()
                        .into_owned(),
                    sha256_hex(&bytes),
                )
            })
            .collect()
    }

    /// The inputs of `line`, each by its file name, with its sha256.
    fn named(line: &Listed) -> BTreeMap<String, String> {
        line.inputs
            .iter()
            .map(|input| {
                let name = Path::new(&input.path)
                    .file_name()
                    .expect("a file name")
                    .to_string_lossy()
                    .into_owned();
                (name, input.sha256.clone())
            })
            .collect()
    }

    /// Each unit of the manifest at `manifest` staged as the judge stages it
    /// before it judges it ([`UnitReads::stage`]): its name, with what its
    /// staging directory holds.
    fn staged_units(manifest: &Path) -> Vec<(String, BTreeMap<String, String>)> {
        let mut out = |_: &str| {};
        let mut detail = |_: &str| {};
        let mut report = Report {
            out: &mut out,
            detail: &mut detail,
        };
        let opened = models::opened(manifest, &mut report).expect("opened");
        let sources = Sources::read(&opened.formal, &opened.imported);
        units_of(&opened.manifest, Units::All)
            .iter()
            .map(|unit| {
                let dir = WorkDir::new("test-units").expect("a working directory");
                sources.reads(unit).stage(dir.path()).expect("staged");
                (unit.shown(), staged(dir.path()))
            })
            .collect()
    }

    /// docs/adr/0226: what a list says a unit reads is what the judge stages
    /// for it, file for file and byte for byte, read back from the staging
    /// directory, of the consumer fixture and of the manifest of the imports
    /// fixture that imports a module of another, whose staged module is
    /// read from beside the manifest that declares it. Each input is the file
    /// it names, as it is. Turns red if the list and the staging take their
    /// account of a unit from two places that disagree, a run is staged with
    /// a file beside the manifest it does not read, or the module an import
    /// brings is staged from elsewhere than the list names.
    #[test]
    fn a_list_names_what_the_judge_stages_for_each_unit() {
        let consumer = fixtures().join("formal_consumer/formal/models.json");
        let importer = fixtures().join("formal_imports/consumer/formal/models.json");
        for manifest in [&consumer, &importer] {
            let list = list_of(manifest);
            let units = staged_units(manifest);
            assert_eq!(list.len(), units.len() + 1, "{}", manifest.display());
            assert_eq!(list[0].kind, Kind::Declaration.name());
            for (line, (unit, files)) in list[1..].iter().zip(&units) {
                assert_eq!(&line.unit, unit);
                assert_eq!(&named(line), files, "{unit}");
                for input in &line.inputs {
                    let bytes = std::fs::read(&input.path).expect("an input is a file");
                    assert_eq!(sha256_hex(&bytes), input.sha256, "{}", input.path);
                }
            }
        }
        let units: BTreeMap<String, BTreeMap<String, String>> =
            staged_units(&consumer).into_iter().collect();
        let names = |unit: &str| -> Vec<String> { units[unit].keys().cloned().collect() };
        assert_eq!(names("Counter/Counter.cfg"), ["Counter.cfg", "Counter.tla"]);
        assert_eq!(
            names("Counter/Counter_without_bound_rises.cfg"),
            ["Counter.tla", "Counter_without_bound_rises.cfg"]
        );
        let client = list_of(&importer)
            .into_iter()
            .find(|line| line.unit == "Client/Client.cfg")
            .expect("the client's run");
        let service = client
            .inputs
            .iter()
            .find(|input| input.path.ends_with("Service.tla"))
            .expect("the imported module is read");
        assert_eq!(
            std::fs::canonicalize(&service.path).expect("the imported module"),
            std::fs::canonicalize(fixtures().join("formal_imports/service/formal/Service.tla"))
                .expect("the service's module"),
            "the module is read from beside the manifest that declares it"
        );
    }

    /// The key of each line of the list of the manifest at `manifest`, by
    /// its unit.
    fn keys(manifest: &Path) -> BTreeMap<String, String> {
        list_of(manifest)
            .into_iter()
            .map(|line| (line.unit, line.key))
            .collect()
    }

    /// The units whose key differs between `before` and `after`.
    fn moved(
        before: &BTreeMap<String, String>,
        after: &BTreeMap<String, String>,
    ) -> BTreeSet<String> {
        assert_eq!(
            before.keys().collect::<Vec<_>>(),
            after.keys().collect::<Vec<_>>()
        );
        before
            .iter()
            .filter(|(unit, key)| after[*unit] != **key)
            .map(|(unit, _)| unit.clone())
            .collect()
    }

    /// A manifest of two models in a directory of its own, `A` reading the
    /// module `Shared` and `B` reading none.
    fn two_models() -> WorkDir {
        let dir = WorkDir::new("test-units").expect("a working directory");
        let put = |name: &str, text: &str| {
            std::fs::write(dir.path().join(name), text).expect("written");
        };
        put(
            "A.tla",
            "---- MODULE A ----\nEXTENDS Shared\nSpec == TRUE\n====\n",
        );
        put(
            "Shared.tla",
            "---- MODULE Shared ----\nSafe == TRUE\n====\n",
        );
        put(
            "B.tla",
            "---- MODULE B ----\nEXTENDS Naturals\nSpec == TRUE\n====\n",
        );
        put("A.cfg", "SPECIFICATION Spec\n");
        put("B.cfg", "SPECIFICATION Spec\n");
        put(
            "models.json",
            r#"{"v": 1, "models": [
                {"module": "A", "runs": [{"config": "A.cfg", "expect": "holds", "states": 1}]},
                {"module": "B", "runs": [{"config": "B.cfg", "expect": "holds", "states": 1}]}
            ]}"#,
        );
        dir
    }

    /// docs/adr/0226: one byte changed of a file moves the key of each unit
    /// that reads it and of the declaration, which reads every file, and of
    /// no other unit; one byte changed of a model's entry in the manifest
    /// moves the keys of that model's units and of the declaration alone.
    /// Turns red if the key of a unit is of a file it does not read or of
    /// the whole manifest, or misses a file it reads (a module it reads
    /// through another, its configuration) or its entry.
    #[test]
    fn a_byte_changed_moves_only_the_keys_of_the_units_that_read_it() {
        let dir = two_models();
        let manifest = dir.path().join("models.json");
        let declaration = shown(&declaration_name(&manifest));
        let before = keys(&manifest);
        assert_eq!(before.len(), 3, "{before:?}");
        for (file, readers) in [
            ("Shared.tla", vec!["A/A.cfg"]),
            ("A.tla", vec!["A/A.cfg"]),
            ("A.cfg", vec!["A/A.cfg"]),
            ("B.tla", vec!["B/B.cfg"]),
            ("B.cfg", vec!["B/B.cfg"]),
            ("models.json", vec!["B/B.cfg"]),
        ] {
            let path = dir.path().join(file);
            let text = std::fs::read_to_string(&path).expect("the file");
            let changed = if file == "models.json" {
                let at = text.rfind("\"states\": 1").expect("B's count");
                format!("{}2{}", &text[..at + 10], &text[at + 11..])
            } else {
                format!("{text} ")
            };
            assert_eq!(
                changed.len(),
                text.len() + usize::from(file != "models.json")
            );
            std::fs::write(&path, changed).expect("written");
            let after = keys(&manifest);
            let expected: BTreeSet<String> = readers
                .iter()
                .map(|unit| unit.to_string())
                .chain([declaration.clone()])
                .collect();
            assert_eq!(moved(&before, &after), expected, "{file}");
            std::fs::write(path, text).expect("restored");
            assert_eq!(keys(&manifest), before, "{file} restored");
        }
    }

    /// docs/adr/0226: the declaration is judged over every file the imports
    /// read, so one byte changed of the manifest an import names moves its
    /// key, and of no unit; one of the module it brings moves the key of
    /// each unit that reads it too. Turns red if an imported manifest is not
    /// an input of the declaration, or an imported module of no unit that
    /// reads it.
    #[test]
    fn what_an_import_reads_moves_the_keys_of_what_reads_it() {
        let root = WorkDir::new("test-units").expect("a working directory");
        for side in ["service", "consumer"] {
            let from = fixtures().join("formal_imports").join(side).join("formal");
            let to = root.path().join(side).join("formal");
            std::fs::create_dir_all(&to).expect("a directory");
            for entry in std::fs::read_dir(&from).expect("the fixture") {
                let path = entry.expect("an entry").path();
                let name = path.file_name().expect("a file name").to_owned();
                std::fs::copy(path, to.join(name)).expect("copied");
            }
        }
        let manifest = root.path().join("consumer/formal/models.json");
        let declaration = shown(&declaration_name(&manifest));
        let before = keys(&manifest);
        let readers: BTreeSet<String> = list_of(&manifest)
            .into_iter()
            .filter(|line| {
                line.inputs
                    .iter()
                    .any(|input| input.path.ends_with("Service.tla"))
            })
            .map(|line| line.unit)
            .collect();
        assert!(readers.contains(&declaration), "{readers:?}");
        assert!(
            readers.len() > 1,
            "a unit reads the imported module: {readers:?}"
        );
        for (file, expected) in [
            (
                "service/formal/models.json",
                BTreeSet::from([declaration.clone()]),
            ),
            ("service/formal/Service.tla", readers),
        ] {
            let path = root.path().join(file);
            let text = std::fs::read_to_string(&path).expect("the file");
            std::fs::write(&path, format!("{text} ")).expect("written");
            assert_eq!(moved(&before, &keys(&manifest)), expected, "{file}");
            std::fs::write(path, text).expect("restored");
        }
    }

    /// The schema of a list of units, compiled as draft-07.
    fn list_schema() -> (Value, jsonschema::JSONSchema) {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../schemas/sce-formal-unit-list.v1.schema.json"
        ))
        .expect("the schema is JSON");
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the schema of a list of units compiles");
        (schema, validator)
    }

    /// What the schema of a list of units finds wrong with `value`.
    fn schema_errors(validator: &jsonschema::JSONSchema, value: &Value) -> Vec<String> {
        match validator.validate(value) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    /// docs/adr/0226: every line of the list of each models manifest of the
    /// fixtures validates against the wire schema and carries the word of
    /// the definition of its key, which the schema fixes; the status of the
    /// surface is the schema's. Turns red if a line is written in another
    /// shape than the schema says, without the word, or the word or the
    /// status moves on one side alone.
    #[test]
    fn every_line_of_a_unit_list_validates_against_the_wire_schema() {
        let (schema, validator) = list_schema();
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(UNIT_LIST_SCHEMA_STATUS)
        );
        assert_eq!(
            schema["properties"]["scheme"]["const"],
            Value::from(UNIT_KEY_SCHEME)
        );
        for manifest in [
            "formal_consumer/formal/models.json",
            "formal_imports/service/formal/models.json",
            "formal_imports/consumer/formal/models.json",
            "formal_houdini/formal/models.json",
        ] {
            let list = list_of(&fixtures().join(manifest));
            assert!(list.len() > 1, "{manifest}: a unit beside the declaration");
            for line in list {
                let value = serde_json::to_value(&line).expect("a line is JSON");
                assert_eq!(value["scheme"], Value::from(UNIT_KEY_SCHEME));
                let found = schema_errors(&validator, &value);
                assert!(found.is_empty(), "{manifest} {}: {found:?}", line.unit);
            }
        }
    }

    /// The same of the units of docs/formal/seams.json, whose lines the judge
    /// of seams writes by the same writer (docs/adr/0238, D3): a line for the
    /// declaration and one for each implementation it declares. Turns red if
    /// the schema takes no unit of the kind `implementation`.
    #[test]
    fn every_unit_of_the_seams_of_this_repository_validates_against_the_wire_schema() {
        let (_, validator) = list_schema();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let manifest = root.join("docs/formal/seams.json");
        let units = crate::formal::seams::units(WRITER, &manifest, &root, &[]).expect("a list");
        for line in &units {
            let value = serde_json::to_value(line).expect("a line is JSON");
            let found = schema_errors(&validator, &value);
            assert!(found.is_empty(), "{}: {found:?}", line.unit);
            assert_eq!(line.generator, WRITER, "{}", line.unit);
        }
        assert_eq!(units[0].kind, Kind::Declaration.name());
        assert!(
            units.len() > 1
                && units[1..]
                    .iter()
                    .all(|line| line.kind == Kind::Implementation.name()),
            "each other unit is an implementation"
        );
        assert!(
            units.iter().any(|line| !line.packages.is_empty()),
            "a Rust body is built from packages of a registry"
        );
    }

    /// One field of a valid line of a list changed at a time, each refused by
    /// the schema. Turns red if the schema takes a key of another definition,
    /// a line without its key or its stamp, a key or a digest that is no
    /// lowercase sha256, a kind the judge has not, a unit with no module, a
    /// package of no source or of a short digest, a list of no packages, or a
    /// field the judge does not write.
    #[test]
    fn the_unit_list_schema_rejects_what_the_judge_does_not_write() {
        let (_, validator) = list_schema();
        let list = list_of(&fixtures().join("formal_consumer/formal/models.json"));
        let valid = serde_json::to_value(Listed {
            packages: vec![Package {
                name: "itoa".to_string(),
                version: "1.0.18".to_string(),
                source: "registry+https://github.com/rust-lang/crates.io-index".to_string(),
                sha256: Some("0".repeat(64)),
            }],
            ..list[1].clone()
        })
        .expect("a line is JSON");
        assert!(
            schema_errors(&validator, &valid).is_empty(),
            "the control line must be valid, or a refusal below shows nothing"
        );
        type Mutation = (&'static str, fn(&mut Value));
        let cases: [Mutation; 11] = [
            ("a package of no source", |line| {
                line["packages"][0]
                    .as_object_mut()
                    .expect("an object")
                    .remove("source");
            }),
            ("a package of a short digest", |line| {
                line["packages"][0]["sha256"] = Value::from("00");
            }),
            ("a list of no packages", |line| {
                line["packages"] = Value::Array(Vec::new());
            }),
            ("a key of another definition", |line| {
                line["scheme"] = Value::from("sce-formal-unit-key.0");
            }),
            ("no key", |line| {
                line.as_object_mut().expect("an object").remove("key");
            }),
            ("a key in capitals", |line| {
                let key = line["key"].as_str().expect("a key").to_uppercase();
                line["key"] = Value::from(key);
            }),
            ("a stamp of a crate version", |line| {
                line["generator"] = Value::from("0.1.0");
            }),
            ("a kind the judge has not", |line| {
                line["kind"] = Value::from("proof");
            }),
            ("a unit with no module", |line| {
                line["unit"] = Value::from("Counter.cfg");
            }),
            ("an input of a short digest", |line| {
                line["inputs"][0]["sha256"] = Value::from("00");
            }),
            ("a field the judge does not write", |line| {
                line["verdict"] = Value::from("holds");
            }),
        ];
        for (what, mutate) in cases {
            let mut line = valid.clone();
            mutate(&mut line);
            assert!(
                !schema_errors(&validator, &line).is_empty(),
                "the schema accepts a line with {what}"
            );
        }
    }

    /// The turnstile's properties, with the documents they read, copied into
    /// a directory of their own, where a test may write them otherwise.
    fn turnstile_copy() -> WorkDir {
        let dir = WorkDir::new("test-units").expect("a working directory");
        for name in [
            "turnstile.scxml",
            "since_coin.scxml",
            "turnstile_properties.scxml",
            "turnstile_exploration.scxml",
        ] {
            std::fs::copy(
                fixtures().join("formal_properties").join(name),
                dir.path().join(name),
            )
            .expect("copied");
        }
        dir
    }

    /// The documents of the turnstile's properties in `dir`, and the module
    /// written of them.
    fn turnstile_in(dir: &Path) -> (Documents, PropertiesModule) {
        let documents = crate::formal::properties::read(
            &dir.join("turnstile_properties.scxml"),
            &dir.join("turnstile_exploration.scxml"),
            crate::formal::document_model::Reading::default(),
        )
        .expect("the turnstile's documents");
        let written = crate::formal::properties::write(&documents).expect("a module");
        (documents, written)
    }

    /// The key of each unit of the judgement of the turnstile's properties in
    /// `dir`, by its name.
    fn properties_keys(dir: &Path) -> BTreeMap<String, String> {
        let (documents, written) = turnstile_in(dir);
        properties_listed(WRITER, &documents, &written)
            .into_iter()
            .map(|line| (line.unit, line.key))
            .collect()
    }

    /// docs/adr/0230, D6: the list of a judgement of the properties of one
    /// machine names the declaration of its documents first, then the
    /// machine's own unit, then each guarantee by its `sce:req`, each line of
    /// a kind the schema has and valid against it. Turns red if a unit is
    /// left out or named otherwise than `--unit` takes it, or a line of a
    /// judgement of properties is written in a shape the schema refuses.
    #[test]
    fn a_list_of_properties_names_each_unit_and_validates_against_the_schema() {
        let dir = turnstile_copy();
        let (documents, written) = turnstile_in(dir.path());
        let list = properties_listed(WRITER, &documents, &written);
        let module = &written.module;
        let names: Vec<&str> = list.iter().map(|line| line.unit.as_str()).collect();
        let mut expected = vec![
            "turnstile_properties.scxml/declaration".to_string(),
            format!("{module}/machine"),
        ];
        expected.extend((1..=5).map(|n| format!("{module}/TURN-{n}")));
        assert_eq!(names, expected);
        let kinds: Vec<&str> = list.iter().map(|line| line.kind).collect();
        assert_eq!(
            kinds,
            [
                "declaration",
                "machine",
                "guarantee",
                "guarantee",
                "guarantee",
                "guarantee",
                "guarantee"
            ]
        );
        let (_, validator) = list_schema();
        for line in &list {
            let value = serde_json::to_value(line).expect("a line is JSON");
            let found = schema_errors(&validator, &value);
            assert!(found.is_empty(), "{}: {found:?}", line.unit);
        }
        let mut out = Vec::new();
        let mut write = |line: &str| out.push(line.to_string());
        let mut detail = |_: &str| {};
        let mut report = Report {
            out: &mut write,
            detail: &mut detail,
        };
        properties_list(WRITER, &documents, &written, &mut report).expect("listed");
        assert_eq!(out.len(), list.len(), "one JSON line per unit");
    }

    /// docs/adr/0230, D6: a guarantee written otherwise moves the key of its
    /// own unit and of the declaration, whose inputs are the documents, and
    /// of no other unit; the bound of the search, which every run reads,
    /// moves every unit's. Turns red if a unit's key holds the whole
    /// properties module in place of the definitions its runs read, or
    /// leaves out what every run reads.
    #[test]
    fn a_guarantee_written_otherwise_moves_its_own_key_alone() {
        let dir = turnstile_copy();
        let before = properties_keys(dir.path());
        let module = turnstile_in(dir.path()).1.module;
        let properties = dir.path().join("turnstile_properties.scxml");
        let text = std::fs::read_to_string(&properties).expect("the properties");
        let otherwise = text.replace(
            r#"req="TURN-4" cond="In('locked')""#,
            r#"req="TURN-4" cond="!In('unlocked')""#,
        );
        assert_ne!(otherwise, text, "the guarantee is written otherwise");
        std::fs::write(&properties, otherwise).expect("written");
        assert_eq!(
            moved(&before, &properties_keys(dir.path())),
            BTreeSet::from([
                "turnstile_properties.scxml/declaration".to_string(),
                format!("{module}/TURN-4"),
            ])
        );
        std::fs::write(&properties, text).expect("restored");
        assert_eq!(properties_keys(dir.path()), before, "restored, unmoved");
        let exploration = dir.path().join("turnstile_exploration.scxml");
        let bound = std::fs::read_to_string(&exploration).expect("the exploration");
        std::fs::write(&exploration, bound.replace(r#"most="4""#, r#"most="3""#)).expect("written");
        let after = properties_keys(dir.path());
        assert_eq!(
            moved(&before, &after),
            before.keys().cloned().collect::<BTreeSet<_>>(),
            "the bound of the search moves every unit"
        );
    }

    /// docs/adr/0230, D6: `--unit` takes the guarantees it names and the
    /// machine's own unit with them; the declaration alone judges nothing;
    /// a name of no unit is refused as a problem of the declaration, named.
    /// Turns red if a unit not named is judged, one named is left out, or an
    /// unknown name is judged as no unit at all.
    #[test]
    fn a_unit_of_properties_takes_the_guarantees_it_names() {
        let dir = turnstile_copy();
        let (documents, written) = turnstile_in(dir.path());
        let module = &written.module;
        let named = |names: &[String]| properties_taken(&documents, &written, names);
        match named(&[format!("{module}/TURN-4"), format!("{module}/TURN-1")]) {
            Ok(Taken::Module(taken)) => {
                let reqs: Vec<&str> = taken
                    .guarantees
                    .iter()
                    .map(|guarantee| guarantee.req.as_str())
                    .collect();
                assert_eq!(reqs, ["TURN-1", "TURN-4"], "in the document's order");
                assert!(taken.invariants.is_empty());
                assert_eq!(taken.text, written.text, "the module is written alike");
            }
            Ok(Taken::Declaration) => panic!("two guarantees are taken"),
            Err(refused) => panic!("refused: {refused}"),
        }
        match named(&[format!("{module}/machine")]) {
            Ok(Taken::Module(taken)) => assert!(taken.guarantees.is_empty()),
            Ok(Taken::Declaration) => panic!("the machine's unit is judged"),
            Err(refused) => panic!("refused: {refused}"),
        }
        assert!(matches!(
            named(&["turnstile_properties.scxml/declaration".to_string()]),
            Ok(Taken::Declaration)
        ));
        match named(&[format!("{module}/TURN-9")]) {
            Err(FormalError::Declaration { problems, .. }) => {
                assert_eq!(problems.len(), 1);
                assert!(
                    problems[0].contains(&format!("{module}/TURN-9")),
                    "{problems:?}"
                );
            }
            Err(other) => panic!("refused otherwise: {other}"),
            Ok(_) => panic!("an unknown unit is taken"),
        }
    }
}
