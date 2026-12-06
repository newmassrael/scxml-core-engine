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
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::discharge::{sha256_hex, KeyInputs};
use super::imports::{self, Imported, Source};
use super::iteration::Reader;
use super::models::{self, Manifest, Report, UnitName, Units};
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
    /// declaration, and that each import is what it records.
    Declaration,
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
/// resolved, and refused by name, as every judgement of it resolves it.
pub fn listed(
    manifest_path: &Path,
    units: Units,
    report: &mut Report<'_>,
) -> Result<Vec<Listed>, FormalError> {
    let opened = models::opened(manifest_path, report)?;
    let sources = Sources::read(&opened.formal, &opened.imported);
    let judge = verdicts::tool_digest();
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
    manifest_path: &Path,
    units: Units,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    for listed in listed(manifest_path, units, report)? {
        let line = serde_json::to_string(&listed).map_err(|e| FormalError::ToolUnavailable {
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
    judge: &str,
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

/// The line of the unit `unit` of kind `kind`, weighing `weight`, whose
/// entry in the manifest is `entry`, which reads `read`, each file under
/// the name its key gives it, by the judge whose digest is `judge`
/// ([`verdicts::tool_digest`]). Its key is the sha256 of, in order: the
/// tag of the discharge store's keys and the field `unit` holding
/// [`UNIT_KEY_SCHEME`] (`KeyInputs::unit`), then the fields `kind`,
/// `unit`, `judge`, `entry` (the entry as JSON with the keys of each
/// object in their order and no space) and, for each file read, its name
/// holding the lowercase hex sha256 of its bytes; each field its name's
/// length, its name, its value's length and its value, each length as eight
/// bytes, big end first.
fn line_of(
    kind: Kind,
    unit: String,
    weight: u64,
    entry: &Value,
    read: &[(String, &Source)],
    judge: &str,
) -> Listed {
    let mut key = KeyInputs::unit(UNIT_KEY_SCHEME)
        .field("kind", kind.name().as_bytes())
        .field("unit", unit.as_bytes())
        .field("judge", judge.as_bytes())
        .field("entry", imports::canonical(entry).as_bytes());
    let mut inputs = Vec::new();
    for (name, source) in read {
        let sha256 = sha256_hex(source.text.as_bytes());
        key = key.field(name, sha256.as_bytes());
        inputs.push(Input {
            path: source.path.to_string_lossy().into_owned(),
            sha256,
        });
    }
    Listed {
        unit,
        kind: kind.name(),
        weight,
        inputs,
        key: key.key().as_str().to_string(),
        scheme: UNIT_KEY_SCHEME,
        generator: crate::GENERATOR_SOURCE_DIGEST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use crate::formal::WorkDir;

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
        listed(manifest, Units::All, &mut report).expect("a list")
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

    /// One field of a valid line of a list changed at a time, each refused by
    /// the schema. Turns red if the schema takes a key of another definition,
    /// a line without its key or its stamp, a key or a digest that is no
    /// lowercase sha256, a kind the judge has not, a unit with no module, or
    /// a field the judge does not write.
    #[test]
    fn the_unit_list_schema_rejects_what_the_judge_does_not_write() {
        let (_, validator) = list_schema();
        let list = list_of(&fixtures().join("formal_consumer/formal/models.json"));
        let valid = serde_json::to_value(&list[1]).expect("a line is JSON");
        assert!(
            schema_errors(&validator, &valid).is_empty(),
            "the control line must be valid, or a refusal below shows nothing"
        );
        type Mutation = (&'static str, fn(&mut Value));
        let cases: [Mutation; 8] = [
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
}
